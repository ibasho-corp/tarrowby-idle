//! Bundles (`docs/design/economy.md` §2, ADR-0018, ticket 0719): what is worth less than
//! a copper apiece is turned into bundles in the bank, by a step of its own, and only
//! those sell. So nobody sells a heap by accident.
//!
//! - A bundle's size is settled when it is made, by what the poorest units going in
//!   are worth ([`crate::trade::Goods::bundle`]), and it keeps it.
//! - Bundles sold at once pay what all their units are worth at the sale, in whole
//!   copper, and one copper each at least.
//! - What is in a bundle is set aside ([`crate::state::Pile`]): work, meals, upkeep and
//!   the other sales don't see it. Breaking bundles up gives back the very same units.
//! - The worst go in first, or only those of one quality band ([`offer_of`]). Never what is locked, worn, worked on or in use, nor the best
//!   of a stack that helps at home.
//!
//! What is asked for is the stack, or any one of the single things of a kind and rarity:
//! those go together.

use crate::bank_cmd::{REFUSED_ITEM_LOCKED, REFUSED_NOT_SOLD, copies, free, pay, sold};
use crate::command::Holding;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::InstanceId;
use crate::in_use::{InUse, Role};
use crate::mods;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::bundles::first;
use crate::state::{Lot, Pick, Pile, Stack, StackKey};
use crate::trade::{Goods, Sale, cheap};
use crate::units::{Coins, Mult, Ql};

/// The text key of a bundling refused because there is too little for one.
// check-text: not player text, a text key
pub const REFUSED_TOO_FEW: &str = "refused.too_few_to_bundle";

/// The text key of a sale refused because the thing sells only in bundles.
// check-text: not player text, a text key
pub const REFUSED_LOOSE: &str = "refused.only_in_bundles";

/// What can be turned into bundles of a stack or of the single things like one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The stack; a single thing's item and rarity.
    pub key: StackKey,
    /// How many units go in one bundle.
    pub size: u64,
    /// How many units may go in, the worst first.
    pub loose: u64,
    /// The single things that may, in that order, with how many each is.
    singles: Vec<(InstanceId, u64)>,
    /// Those units.
    lots: Vec<Lot>,
}

impl Offer {
    /// The most bundles there can be.
    #[must_use]
    pub fn most(&self) -> u64 {
        self.loose / self.size
    }

    /// The single things that `bundles` of them take.
    #[must_use]
    pub fn takes(&self, bundles: u64) -> Vec<(InstanceId, u64)> {
        first(self.singles.clone(), bundles.saturating_mul(self.size))
    }

    /// The first `bundles`, set aside as they would be.
    fn pile(&self, sim: &Sim, bundles: u64) -> Pile {
        let mut pile = Pile {
            size: self.size,
            ..Pile::default()
        };
        if self.singles.is_empty() {
            let mut left = bundles.saturating_mul(self.size);
            for lot in &self.lots {
                let mut lot = *lot;
                let lot = lot.take(left);
                left -= lot.count;
                pile.put(lot);
            }
        } else {
            let mut bank = sim
                .world
                .bank
                .instances
                .only(std::iter::once(&self.key.item));
            pile.singles = bank.split(&self.takes(bundles));
        }
        pile
    }

    /// What `bundles` of them would sell for now.
    #[must_use]
    pub fn pays(&self, sim: &Sim, bundles: u64) -> Coins {
        let better = mods::prices(&sim.content, &sim.world);
        worth(
            &sim.content,
            self.key,
            &self.pile(sim, bundles),
            bundles,
            better,
        )
    }
}

/// The stack `what` is, or the item and rarity of the single thing.
#[must_use]
pub fn key_of(sim: &Sim, what: Holding) -> Option<StackKey> {
    match what {
        Holding::Stack(key) => Some(key),
        Holding::Instance(id) => sim.world.bank.instances.get(&id).map(|i| StackKey {
            item: i.item,
            rarity: i.rarity,
            tier: 0,
        }),
    }
}

/// What bundles can be made of `what`: none when nothing of it that may go is worth
/// less than a copper apiece. There may be too little of it for one ([`Offer::most`]).
#[must_use]
pub fn offer(sim: &Sim, what: Holding) -> Option<Offer> {
    offer_of(sim, what, Pick::Worst)
}

/// [`offer`] of the units of a stack that `pick` may take, in its order, or of the plain
/// copies of an item and rarity. Of a single thing and those like it the worst go first.
#[must_use]
pub fn offer_of(sim: &Sim, what: Holding, pick: Pick) -> Option<Offer> {
    let key = key_of(sim, what)?;
    let kind = (key.item, key.rarity);
    if !sold(&sim.content, key.item) {
        return None;
    }
    let poor = |ql: Ql| cheap(&sim.content, kind, ql);
    let mut singles = Vec::new();
    let lots: Vec<Lot> = match what {
        Holding::Stack(key) if sim.world.bank.stack(key).is_none() => {
            let mut all = copies(sim, key, pick);
            all.retain(|&(_, ql, _)| poor(ql));
            singles.extend(all.iter().map(|&(id, _, n)| (id, n)));
            all.iter().map(|&(_, ql, n)| Lot::of(n, ql)).collect()
        }
        Holding::Stack(key) => {
            let mut stack = *sim.world.bank.stack(key)?;
            if stack.locked {
                return None;
            }
            // The best one stays: a band under it may go whole.
            let kept = one_stays(&InUse::of(sim), key) && holds_best(&stack, pick);
            let most = stack.count_of(pick);
            stack.take_lots_of(most.saturating_sub(kept.into()), pick, poor)
        }
        Holding::Instance(_) => {
            let used = InUse::of(sim);
            let world = &sim.world;
            let all = world.bank.instances.of_with(key.item);
            let mut all: Vec<_> = all
                .filter(|(_, i, _)| i.rarity == key.rarity && !i.locked && poor(i.ql))
                .map(|(id, i, n)| (i.ql, id, free(world, &used, (id, n))))
                .filter(|&(_, _, n)| n > 0)
                .collect();
            all.sort_unstable();
            singles.extend(all.iter().map(|&(_, id, n)| (id, n)));
            all.iter().map(|&(ql, _, n)| Lot::of(n, ql)).collect()
        }
    };
    let goods = Goods::new(&sim.content, kind, Mult::ONE, lots.iter().copied());
    Some(Offer {
        key,
        size: goods.bundle()?,
        loose: goods.count(),
        singles,
        lots,
    })
}

/// Whether the best unit of `stack` is among those that `pick` may take.
fn holds_best(stack: &Stack, pick: Pick) -> bool {
    let best = stack.bands().last().map(|(band, _)| band);
    best.is_some_and(|best| pick.bands().any(|band| band == best))
}

/// Whether a unit of the stack of `key` stands at home or is a ware laid out,
/// so that one stays.
pub(crate) fn one_stays(used: &InUse, key: StackKey) -> bool {
    let about = used.about(Holding::Stack(key));
    about
        .used
        .iter()
        .any(|role| matches!(role, Role::Home(_) | Role::Ware(_)))
}

/// What the `bundles` of `pile` pay at `better` times the price.
fn worth(content: &Content, key: StackKey, pile: &Pile, bundles: u64, better: Mult) -> Coins {
    let kind = (key.item, key.rarity);
    let units = pile.first(bundles.saturating_mul(pile.size));
    let paid = Goods::new(content, kind, better, units).pays();
    paid.max(Coins(bundles))
}

/// What selling the first `bundles` of `key` (at most all) would take and pay.
#[must_use]
pub fn sale(sim: &Sim, key: StackKey, bundles: u64) -> Sale {
    let better = mods::prices(&sim.content, &sim.world);
    let (mut left, mut sale) = (bundles, Sale::default());
    for pile in sim.world.bank.bundles.get(&key).into_iter().flatten() {
        let n = left.min(pile.bundles());
        left -= n;
        sale.count += n * pile.size;
        sale.pays.0 += worth(&sim.content, key, pile, n, better).0;
    }
    sale
}

/// Turns what `pick` takes first of `what` into `bundles` bundles.
pub(crate) fn make(sim: &mut Sim, what: Holding, pick: Pick, bundles: u64) -> Result<(), Refusal> {
    let key = key_of(sim, what).ok_or(Refusal::Unknown)?;
    let bank = &sim.world.bank;
    let locked = match what {
        Holding::Stack(key) => {
            let copies = bank.instances.copies_of(key.item, key.rarity);
            let stack = bank.stack(key);
            if stack.is_none() && copies.is_none() {
                return Err(Refusal::Unknown);
            }
            stack.is_some_and(|stack| stack.locked)
        }
        Holding::Instance(id) => bank.instances.get(&id).is_some_and(|i| i.locked),
    };
    if locked {
        return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
    }
    if !sold(&sim.content, key.item) {
        return Err(Refusal::Rule(REFUSED_NOT_SOLD));
    }
    let offer = offer_of(sim, what, pick).ok_or(Refusal::Rule(REFUSED_TOO_FEW))?;
    let bundles = bundles.min(offer.most());
    if bundles == 0 {
        return Err(Refusal::Rule(REFUSED_TOO_FEW));
    }
    let content = sim.content.clone();
    let bank = &mut sim.world.bank;
    let mut pile = Pile {
        size: offer.size,
        ..Pile::default()
    };
    if let Holding::Stack(key) = what
        && bank.stack(key).is_some()
    {
        let poor = |ql: Ql| cheap(&content, (key.item, key.rarity), ql);
        for lot in bank.take_lots_of(key, bundles * offer.size, pick, poor) {
            pile.put(lot);
        }
    }
    pile.singles = bank.instances.split(&offer.takes(bundles));
    bank.set_aside(key, pile);
    Ok(())
}

/// Whether there are bundles of `key` to sell or break up.
fn have(sim: &Sim, key: StackKey, bundles: u64) -> Result<(), Refusal> {
    if bundles == 0 || !sim.world.bank.bundles.contains_key(&key) {
        return Err(Refusal::Unknown);
    }
    Ok(())
}

/// Sells the first `bundles` of `key`, at most all.
pub(crate) fn sell(
    sim: &mut Sim,
    key: StackKey,
    bundles: u64,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    have(sim, key, bundles)?;
    // The lock is the stack's, and what is of it.
    if sim.world.bank.stack(key).is_some_and(|s| s.locked) {
        return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
    }
    let sale = sale(sim, key, bundles);
    let gone = sim.world.bank.take_bundles(key, bundles);
    let units = gone.iter().flat_map(|pile| pile.first(u64::MAX));
    let mut all = Lot::default();
    for lot in units {
        all.put(lot);
    }
    sink.push(Event::Sold {
        item: key.item,
        count: all.count,
        ql: all.ql(),
    });
    pay(sim, sale.pays, sink);
    Ok(())
}

/// Breaks the first `bundles` of `key` up, at most all.
pub(crate) fn break_up(sim: &mut Sim, key: StackKey, bundles: u64) -> Result<(), Refusal> {
    have(sim, key, bundles)?;
    let bank = &mut sim.world.bank;
    let piles = bank.take_bundles(key, bundles);
    bank.put_back(key, piles);
    Ok(())
}
