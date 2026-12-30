//! Bank commands (`docs/architecture.md` §7.3, §10.1; ticket 0406):
//! selling, selling everything below a quality, locking, splitting a
//! stack at a quality line; and what an item sells for.
//!
//! A sale pays `ItemDef.value × price_by_ql(ql) × sell_ratio × the bonuses to
//! prices` (`mods::prices`), with one floor at the end (`apply_mults`); a worn
//! instance's `ql` is what it has now. A locked stack or instance never sells,
//! nor does an instance being worn or worked on. Every sale says what went
//! (`Event::Sold`) and what it paid (`Event::Coins`).
//!
//! A rare thing sells for its tier's multiple of that (`rarity::worth`), in
//! the same floor.

use serde::{Deserialize, Serialize};

use crate::caskets;
use crate::command::Holding;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::{CasketId, InstanceId, ItemId};
use crate::in_use::{InUse, Role};
use crate::mods;
use crate::rarity;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Activity, Lot, Pick, Rarity, StackKey, World};
use crate::units::{Coins, Mult, Ql};

/// What the player asks of the bank.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BankCmd {
    /// Sells `count` units of a stack (at most all of them), the worst first, or an
    /// instance (`count` is then ignored).
    Sell {
        /// The stack or instance.
        what: Holding,
        /// How many units of a stack.
        count: u64,
    },
    /// Sells `count` units of a stack (at most what `pick` may take): of one
    /// quality band, or the best or the worst first.
    SellOf {
        /// The stack.
        key: StackKey,
        /// Which of its units.
        pick: Pick,
        /// How many.
        count: u64,
    },
    /// Sells, of every unlocked stack, the bands whose average quality is
    /// below `below`, and every unlocked instance whose best is: a good tool that is worn
    /// isn't a poor one, and a rare thing sells only by itself. Of `item` only, or of every item with `None`.
    SellBelow {
        /// The item, or every item.
        item: Option<ItemId>,
        /// The quality line: what is below it sells.
        below: Ql,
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
}

/// What `count` common units of `item` at quality `ql` sell for: the item's value ×
/// the price by quality × the sell ratio, floored once.
#[must_use]
pub fn sale_value(content: &Content, item: ItemId, ql: Ql, count: u64) -> Coins {
    rarity::worth(content, item, Rarity::Common, ql, count)
}

/// What the single thing `id` sells for now, the bonuses to prices with it.
#[must_use]
pub fn sale_one(content: &Content, world: &World, id: InstanceId) -> Coins {
    sale_one_at(content, world, id, mods::prices(content, world))
}

/// [`sale_one`] at `better` times the price: `mods::prices`, asked for once where
/// many things are priced.
#[must_use]
pub fn sale_one_at(content: &Content, world: &World, id: InstanceId, better: Mult) -> Coins {
    world.bank.instances.get(&id).map_or(Coins(0), |i| {
        rarity::sells_for(content, (i.item, i.rarity), i.ql, 1, better)
    })
}

/// What `lots` of `item` sell for together at `better` times the price: each
/// lot at its own quality, floored once.
#[must_use]
pub fn lots_value(
    content: &Content,
    (item, rarity): (ItemId, Rarity),
    lots: &[Lot],
    better: Mult,
) -> Coins {
    // A thousandth of a coin each, so many small lots lose nothing.
    const PARTS: u64 = 1_000;
    let part = |lot: &Lot| {
        let count = lot.count.saturating_mul(PARTS);
        rarity::sells_for(content, (item, rarity), lot.ql(), count, better).0
    };
    Coins(lots.iter().map(part).fold(0, u64::saturating_add) / PARTS)
}

/// The most units of the stack of `key` a sale as `pick` says would take, up
/// to `count`, and what they would sell for.
#[must_use]
pub fn sale_of(sim: &Sim, key: StackKey, pick: Pick, count: u64) -> (u64, Coins) {
    let better = mods::prices(&sim.content, &sim.world);
    sale_of_at(sim, key, (pick, count), better)
}

/// [`sale_of`] at `better` times the price, as [`sale_one_at`].
#[must_use]
pub fn sale_of_at(
    sim: &Sim,
    key: StackKey,
    (pick, count): (Pick, u64),
    better: Mult,
) -> (u64, Coins) {
    let Some(mut stack) = sim.world.bank.stack(key).copied() else {
        return (0, Coins(0));
    };
    let lots = stack.take_lots(count, pick);
    let n = lots.iter().map(|lot| lot.count).sum();
    let paid = lots_value(&sim.content, (key.item, key.rarity), &lots, better);
    (n, paid)
}

/// Whether instance `id` can't go: it is worn, or the item the activity works on, or the
/// one catching up goes back to. What it is used for besides, and whether the
/// game picked it, says [`InUse`].
#[must_use]
pub fn in_use(world: &World, id: InstanceId) -> bool {
    fn target(activity: &Activity) -> Option<InstanceId> {
        match activity {
            Activity::Working(work) => work.target,
            _ => None,
        }
    }
    let mut worked = std::iter::once(&world.activity).chain(world.waiting());
    world.equipped.values().any(|&worn| worn == id) || worked.any(|a| target(a) == Some(id))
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
            let paid = sell_of(sim, key, pick, count, sink)?;
            pay(sim, paid, sink);
            Ok(())
        }
        BankCmd::SellBelow { item, below } => sell_below(sim, item, below, sink),
        BankCmd::Lock { what, on } => {
            let bank = &mut sim.world.bank;
            let locked = match what {
                Holding::Stack(key) => bank.stacks.get_mut(&key).map(|s| &mut s.locked),
                Holding::Instance(id) => bank.instances.get_mut(&id).map(|i| &mut i.locked),
            };
            *locked.ok_or(Refusal::Unknown)? = on;
            // An empty stack was kept only for its lock.
            if let Holding::Stack(key) = what
                && !on
                && bank.count(key) == 0
            {
                bank.stacks.remove(&key);
            }
            Ok(())
        }
        BankCmd::Open(casket) => caskets::open(sim, casket, sink),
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

/// Sells `count` units of the stack of `key` as `pick` says, says what they
/// paid.
fn sell_of(
    sim: &mut Sim,
    key: StackKey,
    pick: Pick,
    count: u64,
    sink: &mut dyn Sink,
) -> Result<Coins, Refusal> {
    let stack = sim.world.bank.stack(key).ok_or(Refusal::Unknown)?;
    if stack.locked {
        return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
    }
    if !sold(&sim.content, key.item) {
        return Err(Refusal::Rule(REFUSED_NOT_SOLD));
    }
    let (n, paid) = sale_of(sim, key, pick, count);
    if n == 0 {
        return Err(Refusal::Rule("refused.nothing_to_sell"));
    }
    let ql = sim.world.bank.take_as(key, n, pick).ql();
    sink.push(Event::Sold {
        item: key.item,
        count: n,
        ql,
    });
    Ok(paid)
}

/// Sells `what` (`count` units of a stack), says what it paid.
fn sell(sim: &mut Sim, what: Holding, count: u64, sink: &mut dyn Sink) -> Result<Coins, Refusal> {
    let content = sim.content.clone();
    match what {
        Holding::Stack(key) => sell_of(sim, key, Pick::Worst, count, sink),
        Holding::Instance(id) => {
            let world = &mut sim.world;
            let instance = world.bank.instances.get(&id).ok_or(Refusal::Unknown)?;
            if instance.locked {
                return Err(Refusal::Rule(REFUSED_ITEM_LOCKED));
            }
            if in_use(world, id) {
                return Err(Refusal::Rule("refused.in_use"));
            }
            let (item, ql) = (instance.item, instance.ql);
            let paid = sale_one(&content, world, id);
            world.bank.instances.remove(&id);
            sink.push(Event::Sold { item, count: 1, ql });
            Ok(paid)
        }
    }
}

/// Sells everything of `item` (or every item) below `below` that may be
/// sold, but never what is in use, nor a rare find: those are sold by
/// themselves, one question each. Of a stack in use at home or as a ware the best unit stays. Refused when that is nothing.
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
    let one_stays = |key| {
        let about = used.about(Holding::Stack(key));
        let kept = |role: &Role| matches!(role, Role::Home(_) | Role::Ware(_));
        about.used.iter().any(kept)
    };
    let poor: Vec<(StackKey, u64)> = stacks
        .filter(|(key, s)| !s.locked && sold(&sim.content, key.item))
        .map(|(key, stack)| {
            let most = stack.count.saturating_sub(u64::from(one_stays(*key)));
            (*key, stack.count_below(below).min(most))
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    let what = bank.instances.iter();
    let what = what.filter(|(_, i)| of_item(i.item) && i.rarity == Rarity::Common);
    let what = what.filter(|(id, i)| {
        let free = !i.locked && !in_use(&sim.world, **id);
        free && i.best < below && !used.uses(Holding::Instance(**id))
    });
    let what: Vec<Holding> = what.map(|(id, _)| Holding::Instance(*id)).collect();
    drop(used);
    if poor.is_empty() && what.is_empty() {
        return Err(Refusal::Rule("refused.nothing_to_sell"));
    }
    let mut paid = Coins(0);
    for (key, n) in poor {
        let part = sell_of(sim, key, Pick::Worst, n, sink)?;
        paid = Coins(paid.0.saturating_add(part.0));
    }
    for holding in what {
        paid = Coins(paid.0.saturating_add(sell(sim, holding, u64::MAX, sink)?.0));
    }
    pay(sim, paid, sink);
    Ok(())
}

/// Adds `paid` to the purse and says so.
fn pay(sim: &mut Sim, paid: Coins, sink: &mut dyn Sink) {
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
        let log = item(&sim, "log_birch"); // 2c at QL 50
        let c = &sim.content;
        // QL 50: x1.0, ratio 40%: 10 logs = 20c x 0.4 = 8c.
        assert_eq!(sale_value(c, log, Ql(500_000), 10), Coins(8));
        // QL 75: x2.5 -> 3 logs = 6c x 2.5 x 0.4 = 6c.
        assert_eq!(sale_value(c, log, Ql(750_000), 3), Coins(6));
        // QL 25: x0.55 -> 1 log = 2 x 0.55 x 0.4 = 0.44: floored to 0;
        // 100 of them 44c, not 100 x 0.
        assert_eq!(sale_value(c, log, Ql(250_000), 1), Coins(0));
        assert_eq!(sale_value(c, log, Ql(250_000), 100), Coins(44));
        // A hatchet (1s 20c) at QL 50: 120 x 0.4 = 48c.
        let hatchet = item(&sim, "hatchet");
        assert_eq!(sale_value(c, hatchet, Ql(500_000), 1), Coins(48));
    }

    #[test]
    fn selling_a_stack_pays_and_takes_the_units() {
        let mut sim = sim();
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
                Event::Coins { delta: 3 }, // 8 x 0.4 = 3.2
            ]
        );
        assert_eq!(sim.world.coins, Coins(coins.0 + 3));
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
        let mut sim = sim();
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
        let mut sim = sim();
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
        assert_eq!(sim.world.bank.used(&sim.content), 3, "kept for its lock");
        run(
            &mut sim,
            BankCmd::Lock {
                what: Holding::Stack(key),
                on: false,
            },
        )
        .unwrap();
        assert_eq!(sim.world.bank.used(&sim.content), 2);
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
        let mut sim = sim();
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
