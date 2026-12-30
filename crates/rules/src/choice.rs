//! What the player chose of the bank, to sell or to turn into bundles in one go
//! (ticket 0735; `docs/design/economy.md` §2, *Choosing many*).
//!
//! A choice is a list of slots, each with the qualities meant and how many there were. It
//! holds no rule of its own on prices or bundles: each [`Share`] of it is sold and
//! bundled by the bank's functions, and what a page says of it is worked out by the very
//! same ones.
//!
//! - What is locked or in use is left out, also when it became so after it was chosen.
//! - No more goes of a thing than was chosen: work may have brought more since.
//! - What is worth less than a copper apiece isn't sold but in bundles: a sale makes as many
//!   as there can be and sells them at once, for what [`bundle`]'s would bring. The rest
//!   stays loose.
//! - What is worth nothing at all stays: a choice never sells anything for 0.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::bank_cmd::{
    BankCmd, Tray, copies_in, in_use, pay, sale_at, sell_tray, sell_units, sold,
};
use crate::bundle::{self, Offer};
use crate::command::Holding;
use crate::event::{Discard, Sink};
use crate::ids::{InstanceId, ItemId};
use crate::in_use::InUse;
use crate::mods;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::singles::FIRST_COPY;
use crate::state::{Activity, StackKey, Way};
use crate::trade::Sale;
use crate::units::{Coins, Mult, Ql};
use crate::work::Source;

/// A slot of the bank that was chosen, or some of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    /// The stack, or the item and rarity of a tray of plain copies or of bundles; a thing
    /// that lies by itself.
    pub what: Holding,
    /// Whether the bundles of it are meant.
    pub packed: bool,
    /// Units below this quality stay. Bundles go whatever they hold.
    pub from: Ql,
    /// Units at or above this stay.
    pub to: Ql,
    /// How many go at most; of bundles how many of those.
    pub count: u64,
}

/// Why a slot can't be chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kept {
    /// The player locked it.
    Locked,
    /// It is worn, worked on or used for anything.
    InUse,
    /// It is never sold, as a wishbone.
    NeverSold,
}

/// Why `what`, or with `packed` its bundles, can't be chosen, if so. A tray of plain
/// copies always can: the one in use isn't in it.
#[must_use]
pub fn kept(sim: &Sim, used: &InUse<'_>, what: Holding, packed: bool) -> Option<Kept> {
    let bank = &sim.world.bank;
    let (item, locked, busy) = match what {
        Holding::Stack(key) => {
            let locked = bank.stack(key).is_some_and(|stack| stack.locked);
            (key.item, locked, !packed && used.uses(what))
        }
        Holding::Instance(id) => {
            let own = bank.instances.get(&id)?;
            let busy = in_use(&sim.world, id) || used.uses(what);
            (own.item, own.locked, busy)
        }
    };
    if locked {
        Some(Kept::Locked)
    } else if busy {
        Some(Kept::InUse)
    } else {
        (!sold(&sim.content, item)).then_some(Kept::NeverSold)
    }
}

/// `sale`, or none of it when it pays nothing.
fn paying(sale: Sale) -> Sale {
    if sale.pays == Coins(0) {
        Sale::default()
    } else {
        sale
    }
}

/// `offer`, if there is enough for a bundle.
fn whole(offer: Offer) -> Option<Offer> {
    (offer.most() > 0).then_some(offer)
}

/// What of a choice sells together: a stack, some bundles, or the single things of one
/// item and rarity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    /// The stack; of the others their item and rarity.
    pub key: StackKey,
    part: Part,
}

/// So many of the plain copies that a way takes, and things of their own.
type Things = (Option<(Way, u64)>, Vec<InstanceId>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    /// So many bundles.
    Bundles(u64),
    /// So many units of the stack.
    Units(Way, u64),
    /// So many of the plain copies, and things of their own.
    Things(Things),
}

/// What a share, or a whole choice, comes to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Takes {
    /// How many units were chosen, with those in bundles.
    pub units: u64,
    /// Those that a sale takes, also in bundles it makes, and what they pay.
    pub sale: Sale,
    /// How many are worth nothing: no number of them makes a bundle.
    pub worthless: u64,
    /// How many bundles can be made of it.
    pub bundles: u64,
    /// How many units go in them.
    pub bundled: u64,
    /// What those bundles would sell for.
    pub bundles_pay: Coins,
}

impl Takes {
    /// Adds what another share comes to.
    pub fn add(&mut self, more: Takes) {
        self.units += more.units;
        self.worthless += more.worthless;
        self.sale.count += more.sale.count;
        self.sale.pays.0 = self.sale.pays.0.saturating_add(more.sale.pays.0);
        self.bundles += more.bundles;
        self.bundled += more.bundled;
        self.bundles_pay.0 = self.bundles_pay.0.saturating_add(more.bundles_pay.0);
    }
}

/// The shares of `chosen` without what is locked, in use or never sold. A slot named
/// twice counts once.
#[must_use]
pub fn shares(sim: &Sim, used: &InUse<'_>, chosen: &[Chosen]) -> Vec<Share> {
    let bank = &sim.world.bank;
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    let mut things: BTreeMap<StackKey, Things> = BTreeMap::new();
    for one in chosen {
        let new = seen.insert((one.what, one.packed));
        if !new || one.count == 0 || kept(sim, used, one.what, one.packed).is_some() {
            continue;
        }
        let way = Way {
            best_first: false,
            from: one.from,
            to: one.to,
        };
        let mut push = |key, part| all.push(Share { key, part });
        match one.what {
            Holding::Stack(key) if one.packed => {
                let count = one.count.min(bank.bundled(key).0);
                if count > 0 {
                    push(key, Part::Bundles(count));
                }
            }
            Holding::Stack(key) if bank.stack(key).is_some() => {
                push(key, Part::Units(way, one.count));
            }
            Holding::Stack(key) => {
                if bank.instances.copies_of(key.item, key.rarity).is_some() {
                    let key = StackKey { tier: 0, ..key };
                    let own = things.entry(key).or_default();
                    own.0.get_or_insert((way, one.count));
                }
            }
            // A plain copy is chosen with its tray, by the item and rarity.
            Holding::Instance(id) if id.0 >= FIRST_COPY => {}
            // One thing has no bundles: named so too, it would sell twice.
            Holding::Instance(_) if one.packed => {}
            Holding::Instance(id) => {
                if let Some(own) = bank.instances.get(&id).filter(|own| way.holds(own.ql)) {
                    let key = StackKey {
                        rarity: own.rarity,
                        ..StackKey::common(own.item)
                    };
                    things.entry(key).or_default().1.push(id);
                }
            }
        }
    }
    all.extend(things.into_iter().map(|(key, own)| Share {
        key,
        part: Part::Things(own),
    }));
    all
}

impl Share {
    /// Whether it is of bundles.
    #[must_use]
    pub fn is_packed(&self) -> bool {
        matches!(self.part, Part::Bundles(_))
    }

    /// Its things of their own.
    #[must_use]
    pub fn own(&self) -> &[InstanceId] {
        match &self.part {
            Part::Things((_, own)) => own,
            _ => &[],
        }
    }

    /// How it takes the units of a stack.
    const fn way(&self) -> Option<Way> {
        match self.part {
            Part::Units(way, _) => Some(way),
            _ => None,
        }
    }

    /// Its single things, the worst first.
    fn tray(&self, sim: &Sim, used: &InUse<'_>) -> Option<Tray> {
        let Part::Things((some, own)) = &self.part else {
            return None;
        };
        let mut held = Vec::new();
        if let &Some((way, mut left)) = some {
            held = copies_in(sim, used, self.key, way);
            held.retain_mut(|(_, _, n)| {
                *n = left.min(*n);
                left -= *n;
                *n > 0
            });
        }
        if !own.is_empty() {
            let things = own.iter().filter_map(|id| {
                let thing = sim.world.bank.instances.get(id)?;
                Some((*id, thing.ql, 1))
            });
            held.extend(things);
            held.sort_unstable_by_key(|&(id, ql, _)| (ql, id));
        }
        Some(Tray::with(sim, self.key, held))
    }

    /// The bundles that can be made of it, `tray` its single things; there may be too few
    /// for one. None of what is worth nothing.
    fn offer(&self, sim: &Sim, tray: Option<&Tray>) -> Option<Offer> {
        match (&self.part, tray) {
            (Part::Units(way, count), _) => bundle::offer_stack(sim, self.key, *way, *count),
            (Part::Things(..), Some(tray)) => bundle::offer_in(sim, tray),
            _ => None,
        }
    }

    /// The bundles that a sale makes beside the `dear` units that sell one by one, `offer`
    /// being all there can be: both together are no more than was chosen.
    fn beside(&self, sim: &Sim, dear: u64, offer: Offer) -> Option<Offer> {
        let offer = match self.part {
            Part::Units(way, count) if offer.loose > count - dear => {
                bundle::offer_stack(sim, self.key, way, count - dear)?
            }
            _ => offer,
        };
        whole(offer)
    }

    /// What it comes to at `better` times the price, which is what the game pays now
    /// ([`crate::mods::prices`]).
    #[must_use]
    pub fn takes(&self, sim: &Sim, used: &InUse<'_>, better: Mult) -> Takes {
        let tray = self.tray(sim, used);
        let (units, sale) = match (&self.part, &tray) {
            (Part::Bundles(count), _) => {
                let sale = bundle::sale_at(sim, self.key, *count, better);
                (sale.count, sale)
            }
            (Part::Units(way, count), _) => {
                let there = sim.world.bank.stack(self.key);
                let there = there.map_or(0, |stack| stack.count_of(*way));
                (
                    there.min(*count),
                    sale_at(sim, self.key, *way, *count, better),
                )
            }
            (_, Some(tray)) => (tray.count(), tray.sale_at(&sim.content, u64::MAX, better)),
            _ => return Takes::default(),
        };
        let mut takes = Takes {
            units,
            sale: paying(sale),
            ..Takes::default()
        };
        let dear = takes.sale.count;
        let Some(offer) = self.offer(sim, tray.as_ref()) else {
            takes.worthless = units - dear;
            return takes;
        };
        let pays = |offer: &Offer| offer.pays_at(&sim.content, offer.most(), better);
        let all = offer.loose;
        if offer.most() > 0 {
            takes.bundles = offer.most();
            takes.bundled = offer.most() * offer.size;
            takes.bundles_pay = pays(&offer);
        }
        if let Some(sold) = self.beside(sim, dear, offer) {
            takes.sale.count += sold.most() * sold.size;
            let paid = if sold.loose == all {
                takes.bundles_pay
            } else {
                pays(&sold)
            };
            takes.sale.pays.0 = takes.sale.pays.0.saturating_add(paid.0);
        }
        takes
    }
}

/// What all of `chosen` comes to.
#[must_use]
pub fn takes(sim: &Sim, chosen: &[Chosen]) -> Takes {
    let (used, better) = (InUse::of(sim), mods::prices(&sim.content, &sim.world));
    let mut all = Takes::default();
    for share in shares(sim, &used, chosen) {
        all.add(share.takes(sim, &used, better));
    }
    all
}

/// Whether the work that runs goes on now and would lack something after `trial`, a
/// sale or a bundling of a choice.
#[must_use]
pub fn stops_work(sim: &Sim, trial: &BankCmd) -> bool {
    let (BankCmd::SellMany(chosen) | BankCmd::BundleMany(chosen)) = trial else {
        return false;
    };
    // What it takes next, if it can go on.
    let next = |sim: &Sim| -> Option<BTreeSet<ItemId>> {
        let Activity::Working(work) = &sim.world.activity else {
            return None;
        };
        let plan = sim.plan_job((work.action, work.target, work.until), &work.rare);
        let plan = plan.ok().filter(|plan| plan.missing.is_empty())?;
        let bank = &sim.world.bank;
        let mut items = BTreeSet::new();
        for take in &plan.takes {
            match &take.from {
                Source::Stack(key) => {
                    items.insert(key.item);
                }
                Source::Instances(ids) => {
                    let own = ids.iter().filter_map(|id| bank.instances.get(id));
                    items.extend(own.map(|own| own.item));
                }
            }
        }
        Some(items)
    };
    let Some(mut items) = next(sim) else {
        return false;
    };
    // Only that goes on trial, not a whole bank; then what it takes in its place.
    let (mut after, mut gone) = (sim.clone(), BTreeSet::new());
    loop {
        let bank = &after.world.bank;
        let of = |one: &&Chosen| match one.what {
            Holding::Stack(key) => items.contains(&key.item),
            Holding::Instance(id) => {
                let own = bank.instances.get(&id);
                own.is_some_and(|own| items.contains(&own.item))
            }
        };
        let some: Vec<Chosen> = chosen.iter().filter(of).copied().collect();
        let some = if matches!(trial, BankCmd::SellMany(_)) {
            BankCmd::SellMany(some)
        } else {
            BankCmd::BundleMany(some)
        };
        // Refused when nothing of it goes.
        if crate::bank_cmd::apply(&mut after, &some, &mut Discard).is_err() {
            return false;
        }
        let Some(now) = next(&after) else {
            return true;
        };
        gone.append(&mut items);
        items = now.difference(&gone).copied().collect();
        if items.is_empty() {
            return false;
        }
    }
}

/// Sells `chosen`.
pub(crate) fn sell(sim: &mut Sim, chosen: &[Chosen], sink: &mut dyn Sink) -> Result<(), Refusal> {
    let better = mods::prices(&sim.content, &sim.world);
    // Every tray is looked at before the first goes.
    let used = InUse::of(sim);
    let shares = shares(sim, &used, chosen);
    let shares: Vec<_> = shares
        .into_iter()
        .map(|own| (own.tray(sim, &used), own))
        .collect();
    drop(used);
    let mut paid = Coins(0);
    let mut add = |pays: Coins| paid.0 = paid.0.saturating_add(pays.0);
    for (tray, share) in shares {
        let (key, tray) = (share.key, tray.as_ref());
        if let Part::Bundles(count) = share.part {
            let sale = bundle::sale_at(sim, key, count, better);
            add(bundle::sell_off(sim, key, count, sale, sink));
            continue;
        }
        let dear = match (&share.part, tray) {
            (&Part::Units(way, count), _) => sale_at(sim, key, way, count, better),
            (_, Some(tray)) => tray.sale_at(&sim.content, u64::MAX, better),
            _ => continue,
        };
        let dear = paying(dear);
        // What is worth nothing stays, and what is too little for a bundle.
        let offer = share.offer(sim, tray);
        let offer = offer.and_then(|offer| share.beside(sim, dear.count, offer));
        let way = share.way();
        if dear.count > 0 {
            add(match (way, tray) {
                (Some(way), _) => sell_units(sim, key, way, dear, sink),
                (None, Some(tray)) => sell_tray(sim, tray, u64::MAX, better, sink),
                (None, None) => Coins(0),
            });
        }
        if let Some(offer) = offer {
            add(bundle::sell_new(sim, &offer, way, better, sink));
        }
    }
    // All that sells brings a copper at least.
    if paid == Coins(0) {
        return Err(Refusal::Rule("refused.nothing_to_sell"));
    }
    pay(sim, paid, sink);
    Ok(())
}

/// Turns `chosen` into bundles.
pub(crate) fn bundle(sim: &mut Sim, chosen: &[Chosen]) -> Result<(), Refusal> {
    let used = InUse::of(sim);
    let shares = shares(sim, &used, chosen).into_iter();
    let offers = shares.filter_map(|share| {
        let tray = share.tray(sim, &used);
        let offer = share.offer(sim, tray.as_ref()).and_then(whole)?;
        Some((offer, share.way()))
    });
    let offers: Vec<_> = offers.collect();
    drop(used);
    if offers.is_empty() {
        return Err(Refusal::Rule(bundle::REFUSED_TOO_FEW));
    }
    for (offer, way) in offers {
        bundle::set_aside(sim, &offer, way, offer.most());
    }
    Ok(())
}
