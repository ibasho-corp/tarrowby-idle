//! Bank commands (`docs/architecture.md` §7.3, §10.1; ticket 0406):
//! selling, selling everything below a quality, locking, splitting a
//! stack at a quality line; and what an item sells for.
//!
//! A unit is worth `ItemDef.value × price_by_ql(ql) × sell_ratio × the bonuses to
//! prices` (`mods::prices`); a worn instance's `ql` is what it has now. What is sold
//! together is added up and pays whole copper ([`crate::trade`]). What is worth less than a
//! copper apiece sells only in the bundles it is turned into first ([`crate::bundle`]):
//! every sale here leaves it. Single things of one kind and rarity sell together as a
//! stack's units do, whatever their quality ([`like`]). A locked stack or instance never sells,
//! nor does an instance being worn or worked on. Every sale says what went
//! (`Event::Sold`) and what it paid (`Event::Coins`).
//!
//! A rare thing sells for its tier's multiple of that (`rarity::worth`), in
//! the same floor.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bundle::{self, REFUSED_LOOSE};
use crate::caskets;
use crate::choice::{self, Chosen};
use crate::command::Holding;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::hold;
use crate::ids::{CasketId, InstanceId, ItemId};
use crate::in_use::InUse;
use crate::mods;
use crate::rarity;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::bundles::first;
use crate::state::{Activity, Instance, Lot, Pick, Rarity, StackKey, Way, World};
use crate::trade::{self, Goods, Sale};
use crate::units::{Coins, Mult, Ql, Worth};

/// What the player asks of the bank.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BankCmd {
    /// Sells `count` units of a stack (at most all that sell by themselves), the worst
    /// first; or an instance and the worst others like it, `count` in all.
    Sell {
        /// The stack or instance.
        what: Holding,
        /// How many units.
        count: u64,
    },
    /// Sells `count` units of a stack, or of the plain copies of one item and rarity
    /// (at most what `pick` may take): of one quality band, or the best or the worst
    /// first.
    SellOf {
        /// The stack; of plain copies, their item and rarity.
        key: StackKey,
        /// Which of its units.
        pick: Pick,
        /// How many.
        count: u64,
    },
    /// Sells, of what sells by itself, of every unlocked stack the bands whose average quality is
    /// below `below`, and every unlocked instance whose best is: a good tool that is worn
    /// isn't a poor one, and a rare thing sells only by itself. Of `item` only, or of every item with `None`.
    SellBelow {
        /// The item, or every item.
        item: Option<ItemId>,
        /// The quality line: what is below it sells.
        below: Ql,
    },
    /// Turns the worst of a stack, or of the single things like one, into `count`
    /// bundles (at most all that can be made).
    Bundle {
        /// The stack, or any one of the things.
        what: Holding,
        /// How many bundles.
        count: u64,
    },
    /// Turns units of a stack, or plain copies of one item and rarity, into `count`
    /// bundles (at most all that can be made), only those `pick` may take: of one
    /// quality band, or the best or the worst first.
    BundleOf {
        /// The stack; of plain copies, their item and rarity.
        key: StackKey,
        /// Which of its units.
        pick: Pick,
        /// How many bundles.
        count: u64,
    },
    /// Sells `count` bundles (at most all of them).
    SellBundles {
        /// The stack they are of; of single things, their item and rarity.
        key: StackKey,
        /// How many bundles.
        count: u64,
    },
    /// Breaks `count` bundles (at most all of them) up into what is in them.
    BreakUp {
        /// The stack they are of, as in `SellBundles`.
        key: StackKey,
        /// How many bundles.
        count: u64,
    },
    /// Locks a stack or an instance (never sold; a locked stack keeps its
    /// slot when empty), or unlocks it.
    Lock {
        /// The stack or instance.
        what: Holding,
        /// Locked or not.
        on: bool,
    },
    /// Sets `item`'s split: units coming in below `below` go to a stack of
    /// their own (tier 1). `None` clears it and puts each tier-1 stack
    /// back into its tier-0 stack. The units already in a stack stay where
    /// they are.
    Split {
        /// The item.
        item: ItemId,
        /// The quality line, or `None` to clear it.
        below: Option<Ql>,
    },
    /// Opens one treasure casket (`crate::caskets`).
    Open(CasketId),
    /// Sells all that was chosen and sells by itself, bundles too: never what is locked
    /// or in use by now, nor more of a thing than was chosen of it ([`crate::choice`]).
    SellMany(Vec<Chosen>),
    /// Turns all that was chosen and sells only in bundles into as many as it makes, each
    /// thing into its own, as `SellMany` takes them.
    BundleMany(Vec<Chosen>),
    /// Takes all of a kind from the hold into the bank ([`crate::hold`]).
    Take(StackKey),
    /// Takes every kind that has room from the hold, the oldest first.
    TakeAll,
    /// Throws away, of each of these kinds in the hold, so many units (at most all of
    /// them), the worst first: what the player was shown, not what came since.
    Throw(Vec<(StackKey, u64)>),
}

/// What `count` common units of `item` at quality `ql` are worth to the Trader: the
/// item's value × the price by quality × the sell ratio, floored once.
#[must_use]
pub fn sale_value(content: &Content, item: ItemId, ql: Ql, count: u64) -> Worth {
    rarity::worth(content, item, Rarity::Common, ql, count)
}

/// What the single thing `id` is worth now, the bonuses to prices with it.
#[must_use]
pub fn sale_one(content: &Content, world: &World, id: InstanceId) -> Worth {
    let better = mods::prices(content, world);
    world.bank.instances.get(&id).map_or(Worth(0), |i| {
        rarity::sells_for(content, (i.item, i.rarity), i.ql, 1, better)
    })
}

/// How many of the `count` things `id` stands for are free: not worn, worked on nor
/// used for anything. Of plain copies in use it is one that is.
pub(crate) fn free(world: &World, used: &InUse, (id, count): (InstanceId, u64)) -> u64 {
    let taken = used.taken(Holding::Instance(id));
    left_of(count, taken, in_use(world, id))
}

/// How many of `count` alike are free when `taken` are used and one may be `kept`.
fn left_of(count: u64, taken: u64, kept: bool) -> u64 {
    count - taken.max(kept.into()).min(count)
}

/// [`free`] of things of `item`: what they share is asked for once, for thousands of them.
pub(crate) fn free_of(
    world: &World,
    used: &InUse,
    item: ItemId,
) -> impl Fn((InstanceId, u64)) -> u64 + use<> {
    let taken = used.all_taken(item);
    let kept: Vec<InstanceId> = kept(world).collect();
    move |(id, count)| {
        let taken = taken.get(&Holding::Instance(id)).map_or(0, |&n| n);
        left_of(count, taken, kept.contains(&id))
    }
}

/// The single things that sell together with `id`, itself first, then the worst
/// first, each with how many it is: of its item and rarity, worth a copper each, and
/// not locked nor used for anything. None when it sells only in a bundle.
#[must_use]
pub fn like(sim: &Sim, id: InstanceId) -> Vec<(InstanceId, u64)> {
    let world = &sim.world;
    let loose = |i: &Instance| trade::cheap(&sim.content, (i.item, i.rarity), i.ql);
    let Some(own) = world.bank.instances.get(&id).filter(|own| !loose(own)) else {
        return Vec::new();
    };
    let others = world.bank.instances.of_with(own.item);
    let mut others: Vec<_> = others
        .filter(|(_, i, _)| i.rarity == own.rarity && !i.locked && !loose(i))
        .map(|(id, i, n)| (i.ql, id, n))
        .collect();
    others.sort_unstable();
    let free = free_of(world, &InUse::of(sim), own.item);
    let others = others.into_iter().map(|(_, other, n)| {
        let free = free((other, n));
        // One of it goes first.
        (other, free.saturating_sub(u64::from(other == id)))
    });
    let others = others.filter(|&(_, n)| n > 0);
    std::iter::once((id, 1)).chain(others).collect()
}

/// The plain copies of the item and rarity of `key` that `way` may take, in its order,
/// each with its quality and how many are free: not the one that is used for anything.
#[must_use]
pub fn copies(sim: &Sim, key: StackKey, way: impl Into<Way>) -> Vec<(InstanceId, Ql, u64)> {
    copies_in(sim, &InUse::of(sim), key, way.into())
}

/// [`copies`] with what is in use at hand, for many trays.
pub(crate) fn copies_in(
    sim: &Sim,
    used: &InUse<'_>,
    key: StackKey,
    way: Way,
) -> Vec<(InstanceId, Ql, u64)> {
    let held = sim.world.bank.instances.copies_of(key.item, key.rarity);
    let held = held.into_iter().flatten();
    let held = held.filter(|(_, copies)| way.holds(copies.thing.ql));
    let free = free_of(&sim.world, used, key.item);
    let held = held.map(|(&id, copies)| (id, copies.thing.ql, free((id, copies.count))));
    let mut held: Vec<_> = held.filter(|&(_, _, n)| n > 0).collect();
    if way.best_first {
        held.reverse();
    }
    held
}

/// The [`copies`] of a tray, by how they sell: all that a page says of them is worked out
/// from one look at them.
pub struct Tray {
    /// Their item and rarity.
    pub key: StackKey,
    /// Those that sell one by one.
    dear: Vec<(InstanceId, Ql, u64)>,
    /// Those that sell only in bundles.
    pub(crate) cheap: Vec<(InstanceId, Ql, u64)>,
}

impl Tray {
    /// Those of `key` that `way` may take, in its order.
    #[must_use]
    pub fn of(sim: &Sim, key: StackKey, way: impl Into<Way>) -> Tray {
        Tray::with(sim, key, copies(sim, key, way))
    }

    /// `held`, things of the item and rarity of `key`, in their order.
    pub(crate) fn with(sim: &Sim, key: StackKey, held: Vec<(InstanceId, Ql, u64)>) -> Tray {
        let cheap = trade::cheap_ones(&sim.content, (key.item, key.rarity));
        let (cheap, dear) = held.into_iter().partition(|&(_, ql, _)| cheap(ql));
        Tray { key, dear, cheap }
    }

    /// How many there are in all.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.dear.iter().map(|&(_, _, n)| n).sum::<u64>() + self.loose()
    }

    /// How many sell only in bundles.
    #[must_use]
    pub fn loose(&self) -> u64 {
        self.cheap.iter().map(|&(_, _, n)| n).sum()
    }

    /// The sale of up to `count` of those that sell one by one.
    #[must_use]
    pub fn sale(&self, sim: &Sim, count: u64) -> Sale {
        self.sale_at(&sim.content, count, mods::prices(&sim.content, &sim.world))
    }

    /// [`Tray::sale`] at `better` times the price.
    pub(crate) fn sale_at(&self, content: &Content, count: u64, better: Mult) -> Sale {
        let mut left = count;
        let lots = self.dear.iter().map_while(|&(_, ql, n)| {
            let n = n.min(left);
            left -= n;
            (n > 0).then(|| Lot::of(n, ql))
        });
        let goods = Goods::new(content, (self.key.item, self.key.rarity), better, lots);
        Sale {
            count: goods.count(),
            pays: goods.pays(),
        }
    }
}

/// What selling the single things `ids`, of one item and rarity, pays.
#[must_use]
pub fn sale_of_singles(sim: &Sim, ids: &[(InstanceId, u64)]) -> Coins {
    let held = |&(id, n): &(InstanceId, u64)| Some((sim.world.bank.instances.get(&id)?, n));
    let Some((one, _)) = ids.first().and_then(held) else {
        return Coins(0);
    };
    let lots = ids.iter().filter_map(held).map(|(i, n)| Lot::of(n, i.ql));
    let better = mods::prices(&sim.content, &sim.world);
    Goods::new(&sim.content, (one.item, one.rarity), better, lots).pays()
}

/// The sale of up to `count` units of the stack of `key`, or of the plain copies of its
/// item and rarity, as `way` takes them, of those that sell by themselves: how many go
/// and what they pay.
#[must_use]
pub fn sale_of(sim: &Sim, key: StackKey, way: impl Into<Way>, count: u64) -> Sale {
    let better = mods::prices(&sim.content, &sim.world);
    sale_at(sim, key, way.into(), count, better)
}

/// [`sale_of`] at `better` times the price.
pub(crate) fn sale_at(sim: &Sim, key: StackKey, way: Way, count: u64, better: Mult) -> Sale {
    let kind = (key.item, key.rarity);
    let stack = sim.world.bank.stack(key);
    if stack.is_none() {
        return Tray::of(sim, key, way).sale_at(&sim.content, count, better);
    }
    let cheap = trade::cheap_ones(&sim.content, kind);
    let may = |ql| !cheap(ql);
    let lots = stack.map(|s| s.first(count, way, may));
    let goods = Goods::new(&sim.content, kind, better, lots.unwrap_or_default());
    Sale {
        count: goods.count(),
        pays: goods.pays(),
    }
}

/// How many units of the stack of `key` sell only in bundles.
#[must_use]
pub fn loose(sim: &Sim, key: StackKey) -> u64 {
    loose_of(sim, key, Pick::Worst)
}

/// [`loose`] of the units `way` may take.
#[must_use]
pub fn loose_of(sim: &Sim, key: StackKey, way: impl Into<Way>) -> u64 {
    let way = way.into();
    let cheap = trade::cheap_ones(&sim.content, (key.item, key.rarity));
    if let Some(stack) = sim.world.bank.stack(key) {
        return stack.count_where(way, cheap);
    }
    Tray::of(sim, key, way).loose()
}

/// Whether instance `id` can't go: it is worn, or the item the activity works on, or the
/// one catching up goes back to. What it is used for besides, and whether the
/// game picked it, says [`InUse`].
#[must_use]
pub fn in_use(world: &World, id: InstanceId) -> bool {
    kept(world).any(|own| own == id)
}

/// The instances that can't go ([`in_use`]).
fn kept(world: &World) -> impl Iterator<Item = InstanceId> {
    fn target(activity: &Activity) -> Option<InstanceId> {
        match activity {
            Activity::Working(work) => work.target,
            _ => None,
        }
    }
    let worked = std::iter::once(&world.activity).chain(world.waiting());
    let worn = world.equipped.values().copied();
    worn.chain(worked.filter_map(target))
}

/// Applies `cmd`. An id this world doesn't hold is `Unknown`; selling
/// nothing, or something locked or in use, is a `Rule` refusal.
pub(crate) fn apply(sim: &mut Sim, cmd: &BankCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        BankCmd::Sell { what, count } => {
            let paid = sell(sim, what, count, sink)?;
            pay(sim, paid, sink);
            Ok(())
        }
        BankCmd::SellOf { key, pick, count } => {
            let paid = sell_of(sim, key, pick.into(), count, sink)?;
            pay(sim, paid, sink);
            Ok(())
        }
        BankCmd::SellBelow { item, below } => sell_below(sim, item, below, sink),
        BankCmd::Lock { what, on } => {
            let locked = match what {
                Holding::Stack(key) => sim.world.bank.stacks.get_mut(&key).map(|s| &mut s.locked),
                Holding::Instance(id) => {
                    let id = sim.world.own(id);
                    let held = sim.world.bank.instances.get_mut(&id);
                    held.ok_or(Refusal::Unknown)?.locked = on;
                    return Ok(());
                }
            };
            *locked.ok_or(Refusal::Unknown)? = on;
            let bank = &mut sim.world.bank;
            // An empty stack was kept only for its lock.
            if let Holding::Stack(key) = what
                && !on
                && bank.count(key) == 0
            {
                bank.stacks.remove(&key);
            }
            Ok(())
        }
        BankCmd::Bundle { what, count } => bundle::make(sim, what, Pick::Worst, count),
        BankCmd::BundleOf { key, pick, count } => {
            bundle::make(sim, Holding::Stack(key), pick, count)
        }
        BankCmd::SellBundles { key, count } => bundle::sell(sim, key, count, sink),
        BankCmd::BreakUp { key, count } => bundle::break_up(sim, key, count),
        BankCmd::SellMany(ref chosen) => choice::sell(sim, chosen, sink),
        BankCmd::BundleMany(ref chosen) => choice::bundle(sim, chosen),
        BankCmd::Open(casket) => caskets::open(sim, casket, sink),
        BankCmd::Take(key) => hold::take(sim, key, sink),
        BankCmd::TakeAll => hold::take_all(sim, sink),
        BankCmd::Throw(ref kinds) => hold::throw(sim, kinds),
        BankCmd::Split { item, below } => {
            if item.0 >= sim.content.items.len() || !sim.content.items.get(item).stack {
                return Err(Refusal::Unknown);
            }
            let bank = &mut sim.world.bank;
            if let Some(line) = below {
                bank.splits.insert(item, line.clamp(Ql::MIN_MADE, Ql::MAX));
                return Ok(());
            }
            bank.splits.remove(&item);
            hold::unsplit(bank, item);
            let low: Vec<_> = bank
                .stacks
                .keys()
                .copied()
                .filter(|k| k.item == item && k.tier == 1)
                .collect();
            for key in low {
                let Some(stack) = bank.stacks.remove(&key) else {
                    continue;
                };
                bank.join(StackKey { tier: 0, ..key }, &stack);
            }
            let bundled = bank.bundles.keys().copied();
            let low: Vec<_> = bundled.filter(|k| k.item == item && k.tier == 1).collect();
            for key in low {
                for pile in bank.take_bundles(key, u64::MAX) {
                    bank.set_aside(StackKey { tier: 0, ..key }, pile);
                }
            }
            Ok(())
        }
    }
}

/// The text key of a sale refused because the thing is locked.
// check-text: not player text, a text key
pub const REFUSED_ITEM_LOCKED: &str = "refused.item_locked";

/// The text key of a sale refused because the thing is worth more than coins.
// check-text: not player text, a text key
pub const REFUSED_NOT_SOLD: &str = "refused.not_sold";

/// Whether `item` is sold at all: a wishbone is only used.
#[must_use]
pub fn sold(content: &Content, item: ItemId) -> bool {
    !crate::rarity::pass::is_wishbone(content, item)
}

/// Sells `count` of the plain copies of the item and rarity of `key` as `way` says, says
/// what they paid.
fn sell_copies(
    sim: &mut Sim,
    key: StackKey,
    way: Way,
    count: u64,
    sink: &mut dyn Sink,
) -> Result<Coins, Refusal> {
    let held = sim.world.bank.instances.copies_of(key.item, key.rarity);
    held.ok_or(Refusal::Unknown)?;
    if !sold(&sim.content, key.item) {
        return Err(Refusal::Rule(REFUSED_NOT_SOLD));
    }
    let tray = Tray::of(sim, key, way);
    if count == 0 || tray.dear.is_empty() {
        let only = count > 0 && !(tray.dear.is_empty() && tray.cheap.is_empty());
        return Err(Refusal::Rule(if only {
            REFUSED_LOOSE
        } else {
            "refused.nothing_to_sell"
        }));
    }
    let better = mods::prices(&sim.content, &sim.world);
    Ok(sell_tray(sim, &tray, count, better, sink))
}

/// Sells up to `count` of the things in `tray` that sell one by one, at `better` times the
/// price, says what they paid.
pub(crate) fn sell_tray(
    sim: &mut Sim,
    tray: &Tray,
    count: u64,
    better: Mult,
    sink: &mut dyn Sink,
) -> Coins {
    let sale = tray.sale_at(&sim.content, count, better);
    let (mut left, mut all) = (count, Lot::default());
    let mut ids = Vec::with_capacity(tray.dear.len());
    for &(id, ql, n) in &tray.dear {
        let n = n.min(left);
        left -= n;
        if n > 0 {
            all.put(Lot::of(n, ql));
            ids.push((id, n));
        }
    }
    sim.world.bank.instances.drop_all(&ids);
    if all.count > 0 {
        // One event for all: a tray may hold thousands of qualities.
        let (item, count, ql) = (tray.key.item, all.count, all.ql());
        sink.push(Event::Sold { item, count, ql });
    }
    sale.pays
}

/// Sells `count` units of the stack of `key` as `way` says, says what they
/// paid.
fn sell_of(
    sim: &mut Sim,
    key: StackKey,
    way: Way,
    count: u64,
    sink: &mut dyn Sink,
) -> Result<Coins, Refusal> {
    let Some(stack) = sim.world.bank.stack(key) else {
        return sell_copies(sim, key, way, count, sink);
    };
    if stack.locked {
        return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
    }
    if !sold(&sim.content, key.item) {
        return Err(Refusal::Rule(REFUSED_NOT_SOLD));
    }
    let better = mods::prices(&sim.content, &sim.world);
    let sale = sale_at(sim, key, way, count, better);
    if sale.count == 0 {
        // A band may have none, too.
        let only = count > 0 && stack.count_of(way) > 0;
        return Err(Refusal::Rule(if only {
            REFUSED_LOOSE
        } else {
            "refused.nothing_to_sell"
        }));
    }
    Ok(sell_units(sim, key, way, sale, sink))
}

/// Takes the units of `sale` out of the stack of `key`, those `way` takes first of what
/// sells one by one, says what they pay.
pub(crate) fn sell_units(
    sim: &mut Sim,
    key: StackKey,
    way: Way,
    sale: Sale,
    sink: &mut dyn Sink,
) -> Coins {
    let cheap = trade::cheap_ones(&sim.content, (key.item, key.rarity));
    let may = |ql| !cheap(ql);
    let mut units = Lot::default();
    for lot in sim.world.bank.take_lots_of(key, sale.count, way, may) {
        units.put(lot);
    }
    let ql = units.ql();
    sink.push(Event::Sold {
        item: key.item,
        count: sale.count,
        ql,
    });
    sale.pays
}

/// Sells `count` units of `what`, says what they paid.
fn sell(sim: &mut Sim, what: Holding, count: u64, sink: &mut dyn Sink) -> Result<Coins, Refusal> {
    match what {
        Holding::Stack(key) => sell_of(sim, key, Pick::Worst.into(), count, sink),
        Holding::Instance(id) => {
            let world = &sim.world;
            let instance = world.bank.instances.get(&id).ok_or(Refusal::Unknown)?;
            if instance.locked {
                return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
            }
            if in_use(world, id) {
                return Err(Refusal::Rule("refused.in_use"));
            }
            let ids = first(like(sim, id), count);
            if ids.is_empty() {
                return Err(Refusal::Rule(REFUSED_LOOSE));
            }
            Ok(sell_singles(sim, &ids, sink))
        }
    }
}

/// Sells the single things `ids`, of one item and rarity; says what they paid.
fn sell_singles(sim: &mut Sim, ids: &[(InstanceId, u64)], sink: &mut dyn Sink) -> Coins {
    let paid = sale_of_singles(sim, ids);
    let gone = sim.world.bank.instances.split(ids);
    // One event for all: a tray may hold thousands of qualities.
    let (mut item, mut all) = (None, Lot::default());
    for (_, sold, n) in gone.entries() {
        item = Some(sold.item);
        all.put(Lot::of(n, sold.ql));
    }
    if let Some(item) = item {
        let (count, ql) = (all.count, all.ql());
        sink.push(Event::Sold { item, count, ql });
    }
    paid
}

/// Sells everything of `item` (or every item) below `below` that may be
/// sold, but never what is in use, nor a rare find: those are sold by
/// themselves, one question each. Of a stack in use at home or as
/// a ware the best unit stays. What sells only in bundles stays, and so do the bundles. Refused when nothing sells.
fn sell_below(
    sim: &mut Sim,
    item: Option<ItemId>,
    below: Ql,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    if item.is_some_and(|i| i.0 >= sim.content.items.len()) {
        return Err(Refusal::Unknown);
    }
    let of_item = |i: ItemId| item.is_none_or(|want| want == i);
    let bank = &sim.world.bank;
    let stacks = bank.stacks.iter();
    let stacks = stacks.filter(|(k, _)| of_item(k.item) && k.rarity == Rarity::Common);
    let used = InUse::of(sim);
    let cheap = |kind, ql| trade::cheap(&sim.content, kind, ql);
    let poor: Vec<(StackKey, u64)> = stacks
        .filter(|(key, s)| !s.locked && sold(&sim.content, key.item))
        .map(|(key, stack)| {
            let cheap = trade::cheap_ones(&sim.content, (key.item, key.rarity));
            let dear = |ql| !cheap(ql);
            let kept = u64::from(bundle::one_stays(&used, *key));
            let most = stack.count_if(dear).saturating_sub(kept);
            (*key, stack.count_if(|ql| ql < below && dear(ql)).min(most))
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    let what = bank.instances.entries();
    let what = what.filter(|(_, i, _)| of_item(i.item) && i.rarity == Rarity::Common);
    let what = what
        .filter(|(_, i, _)| !i.locked && i.best < below && !cheap((i.item, i.rarity), i.ql))
        .map(|(id, i, n)| (id, i, free(&sim.world, &used, (id, n))))
        .filter(|&(_, _, n)| n > 0);
    // Those of one item together.
    let mut singles: BTreeMap<ItemId, Vec<(InstanceId, u64)>> = BTreeMap::new();
    for (id, i, n) in what {
        singles.entry(i.item).or_default().push((id, n));
    }
    drop(used);
    if poor.is_empty() && singles.is_empty() {
        return Err(Refusal::Rule("refused.nothing_to_sell"));
    }
    let mut paid = 0_u64;
    for (key, n) in poor {
        paid = paid.saturating_add(sell_of(sim, key, Pick::Worst.into(), n, sink)?.0);
    }
    for ids in singles.into_values() {
        paid = paid.saturating_add(sell_singles(sim, &ids, sink).0);
    }
    let paid = Coins(paid);
    pay(sim, paid, sink);
    Ok(())
}

/// Adds `paid` to the purse and says so.
pub(crate) fn pay(sim: &mut Sim, paid: Coins, sink: &mut dyn Sink) {
    sim.world.coins = Coins(sim.world.coins.0.saturating_add(paid.0));
    sink.push(Event::Coins {
        delta: i64::try_from(paid.0).unwrap_or(i64::MAX),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;
    use crate::event::VecSink;
    use crate::state::Instance;
    use shuyi_core::TurnRules;

    fn sim() -> Sim {
        Sim::new(fixtures::tiny(), 3)
    }

    /// A world whose logs and saws sell one by one.
    fn dear() -> Sim {
        Sim::new(fixtures::dear(&[]), 3)
    }

    fn item(sim: &Sim, name: &str) -> ItemId {
        match sim.content.items.find(name) {
            Some((id, _)) => id,
            None => panic!("no item {name}"),
        }
    }

    fn run(sim: &mut Sim, cmd: BankCmd) -> Result<Vec<Event>, Refusal> {
        sim.apply(&crate::Command::Bank(cmd))
    }

    #[test]
    fn the_sale_value_is_value_by_ql_by_ratio_floored_once() {
        let sim = sim();
        let log = item(&sim, "log_birch"); // 2 hundredths at QL 50
        let c = &sim.content;
        // QL 50: x1.0, ratio 40%: 10 logs = 20 x 0.4 = 8 hundredths.
        assert_eq!(sale_value(c, log, Ql(500_000), 10), Worth(8));
        // QL 75: x2.5 -> 3 logs = 6 x 2.5 x 0.4 = 6.
        assert_eq!(sale_value(c, log, Ql(750_000), 3), Worth(6));
        // QL 25: x0.55 -> 1 log = 2 x 0.55 x 0.4 = 0.44: floored to 0;
        // 100 of them 44, not 100 x 0.
        assert_eq!(sale_value(c, log, Ql(250_000), 1), Worth(0));
        assert_eq!(sale_value(c, log, Ql(250_000), 100), Worth(44));
        // A hatchet (1.20c) at QL 50: 120 x 0.4 = 48.
        let hatchet = item(&sim, "hatchet");
        assert_eq!(sale_value(c, hatchet, Ql(500_000), 1), Worth(48));
    }

    #[test]
    fn selling_a_stack_pays_and_takes_the_units() {
        let mut sim = dear();
        let log = item(&sim, "log_birch");
        let key = sim.world.bank.put(log, Rarity::Common, 10, Ql(500_000));
        let coins = sim.world.coins;
        let events = run(
            &mut sim,
            BankCmd::Sell {
                what: Holding::Stack(key),
                count: 4,
            },
        )
        .unwrap();
        assert_eq!(
            events,
            vec![
                Event::Sold {
                    item: log,
                    count: 4,
                    ql: Ql(500_000)
                },
                Event::Coins { delta: 14 }, // 4 x 9 x 0.4 = 14.4
            ]
        );
        assert_eq!(sim.world.coins, Coins(coins.0 + 14));
        assert_eq!(sim.world.bank.count(key), 6);
        // More than held sells what there is; the emptied stack goes.
        run(
            &mut sim,
            BankCmd::Sell {
                what: Holding::Stack(key),
                count: u64::MAX,
            },
        )
        .unwrap();
        assert_eq!(sim.world.bank.stack(key), None);
        assert_eq!(
            run(
                &mut sim,
                BankCmd::Sell {
                    what: Holding::Stack(key),
                    count: 1
                }
            ),
            Err(Refusal::Unknown)
        );
    }

    #[test]
    fn locked_and_worn_things_never_sell() {
        let mut sim = dear();
        let log = item(&sim, "log_birch");
        let key = sim.world.bank.put(log, Rarity::Common, 5, Ql(300_000));
        run(
            &mut sim,
            BankCmd::Lock {
                what: Holding::Stack(key),
                on: true,
            },
        )
        .unwrap();
        let before = sim.hash();
        assert_eq!(
            run(
                &mut sim,
                BankCmd::Sell {
                    what: Holding::Stack(key),
                    count: 1
                }
            ),
            Err(Refusal::Rule(REFUSED_ITEM_LOCKED))
        );
        // The logs are locked, and the two tools are the ones in use.
        let all = BankCmd::SellBelow {
            item: None,
            below: Ql::MAX,
        };
        let nothing = Err(Refusal::Rule("refused.nothing_to_sell"));
        assert_eq!(run(&mut sim, all.clone()), nothing);
        // A spare of one sells, and only it.
        let saw = item(&sim, "saw");
        let content = sim.content.clone();
        sim.world.grant(&content, saw, 1, Ql(200_000));
        let one = Event::Sold {
            item: saw,
            count: 1,
            ql: Ql(200_000),
        };
        // QL 20: x0.46. Saw 90 x 0.46 x 0.4 = 16.
        let sold = Ok(vec![one, Event::Coins { delta: 16 }]);
        assert_eq!(run(&mut sim, all), sold);
        assert_ne!(sim.hash(), before);
        assert_eq!(sim.world.bank.count(key), 5);
        // A worn instance stays.
        let id = sim.world.new_instance();
        let saw = item(&sim, "saw");
        sim.world
            .bank
            .instances
            .insert(id, Instance::new(saw, Ql(100_000)));
        let slot = sim.content.slots.ids().next().unwrap();
        sim.world.equipped.insert(slot, id);
        assert_eq!(
            run(
                &mut sim,
                BankCmd::Sell {
                    what: Holding::Instance(id),
                    count: 1
                }
            ),
            Err(Refusal::Rule("refused.in_use"))
        );
        assert_eq!(
            run(
                &mut sim,
                BankCmd::SellBelow {
                    item: Some(saw),
                    below: Ql::MAX
                }
            ),
            Err(Refusal::Rule("refused.nothing_to_sell"))
        );
    }

    #[test]
    fn sell_below_sells_only_below_the_line() {
        let mut sim = dear();
        let log = item(&sim, "log_birch");
        let oak = item(&sim, "log_oak");
        sim.world.bank.slots = 10;
        sim.world.bank.splits.insert(log, Ql(300_000));
        let low = sim.world.bank.put(log, Rarity::Common, 2, Ql(200_000));
        let rare = sim.world.bank.put(log, Rarity::Rare, 2, Ql(200_000));
        let high = sim.world.bank.put(log, Rarity::Common, 3, Ql(400_000));
        let other = sim.world.bank.put(oak, Rarity::Common, 3, Ql(100_000));
        let events = run(
            &mut sim,
            BankCmd::SellBelow {
                item: Some(log),
                below: Ql(400_000),
            },
        )
        .unwrap();
        assert_eq!(
            events[0],
            Event::Sold {
                item: log,
                count: 2,
                ql: Ql(200_000)
            }
        );
        assert_eq!(events.len(), 2);
        assert_eq!(sim.world.bank.count(low), 0);
        assert_eq!(sim.world.bank.count(high), 3, "at the line: kept");
        assert_eq!(sim.world.bank.count(rare), 2, "a rare find: kept");
        assert_eq!(sim.world.bank.count(other), 3, "another item: kept");
        // Every item: the oak goes, and the tools at QL 20 are in use.
        run(
            &mut sim,
            BankCmd::SellBelow {
                item: None,
                below: Ql(250_000),
            },
        )
        .unwrap();
        assert_eq!(sim.world.bank.count(other), 0);
        assert_eq!(sim.world.bank.instances.len(), 2);
    }

    #[test]
    fn an_unlocked_empty_stack_goes_and_splits_merge_back() {
        let mut sim = sim();
        let log = item(&sim, "log_birch");
        sim.world.bank.slots = 10;
        let key = sim.world.bank.put(log, Rarity::Common, 1, Ql(300_000));
        run(
            &mut sim,
            BankCmd::Lock {
                what: Holding::Stack(key),
                on: true,
            },
        )
        .unwrap();
        sim.world.bank.take(key, 1);
        assert_eq!(sim.world.bank.used(&sim.content), 1, "kept for its lock");
        run(
            &mut sim,
            BankCmd::Lock {
                what: Holding::Stack(key),
                on: false,
            },
        )
        .unwrap();
        assert_eq!(sim.world.bank.used(&sim.content), 0);
        run(
            &mut sim,
            BankCmd::Split {
                item: log,
                below: Some(Ql(300_000)),
            },
        )
        .unwrap();
        let low = sim.world.bank.put(log, Rarity::Common, 2, Ql(100_000));
        let high = sim.world.bank.put(log, Rarity::Common, 2, Ql(500_000));
        assert_eq!((low.tier, high.tier), (1, 0));
        run(
            &mut sim,
            BankCmd::Split {
                item: log,
                below: None,
            },
        )
        .unwrap();
        assert_eq!(sim.world.bank.count(low), 0);
        assert_eq!(sim.world.bank.count(high), 4);
        assert_eq!(sim.world.bank.stack(high).unwrap().ql(), Ql(300_000));
        let hatchet = item(&sim, "hatchet");
        assert_eq!(
            run(
                &mut sim,
                BankCmd::Split {
                    item: hatchet,
                    below: None
                }
            ),
            Err(Refusal::Unknown),
            "an instance item has no stack to split"
        );
    }

    #[test]
    fn a_sale_sends_its_events_to_any_sink() {
        let mut sim = dear();
        let log = item(&sim, "log_birch");
        let key = sim.world.bank.put(log, Rarity::Common, 10, Ql(500_000));
        let mut sink = VecSink::new(0);
        let cmd = crate::Command::Bank(BankCmd::Sell {
            what: Holding::Stack(key),
            count: 10,
        });
        sim.apply_to(&cmd, &mut sink).unwrap();
        assert_eq!(sink.events.len(), 2);
        assert_eq!(StackKey::common(log), key);
    }
}
