//! Wares (tickets 0690 and 0710): the bowl, jar, jug or crucible that work is better
//! with (`ActionDef::ware`). Work uses the best one in the bank and makes better
//! things with it. It is never used up, so one is enough for good, for every unit of a
//! load too, and a locked or a rare one is used like any other. With none held nothing
//! changes: no work asks for one, stops for one or waits for one.
//!
//! ```text
//! quality  what is made + ware.ql(quality of the ware) + a rare tool's tool_ql, at most 100
//! ```
//!
//! An attempt's ware is in its plan ([`Plan::ware`](super::Plan::ware)). Nothing is
//! drawn for one. The first of its item ever used is told of (`WareUsed`).

use std::cmp::Reverse;

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::event::{Event, Sink};
use crate::ids::ItemId;
use crate::rarity::gives;
use crate::state::{Bank, Pick, Rarity, StackKey, World};
use crate::units::Ql;

/// The ware a try uses, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarePlan {
    /// The stack it is of; its best unit is used.
    pub key: StackKey,
    /// Its quality.
    pub ql: Ql,
    /// The quality it adds to what is made.
    pub adds: Ql,
}

/// The unit of `item` that work uses: the one that adds most, then the best, then
/// that of the lowest key.
#[must_use]
pub fn pick(content: &Content, bank: &Bank, item: ItemId) -> Option<WarePlan> {
    let held = bank.stacks_of(item).filter_map(|(key, stack)| {
        let ql = stack.peek(1, Pick::Best)?;
        let adds = adds(content, key.rarity, ql);
        Some(WarePlan { key, ql, adds })
    });
    held.max_by_key(|ware| (ware.adds, ware.ql, Reverse(ware.key)))
}

/// The quality a ware of quality `ql` and `rarity` adds: a rare one as much more as a
/// rare tool does.
#[must_use]
pub fn adds(content: &Content, rarity: Rarity, ql: Ql) -> Ql {
    let (_, rare) = gives::tool(content, rarity);
    let own = content.tuning.core.ware.ql.at(ql.0.into());
    own.add_capped(rare)
}

/// The ware a try of `def` uses now, if it is better with one and one is held.
#[must_use]
pub fn plan(content: &Content, bank: &Bank, def: &ActionDef) -> Option<WarePlan> {
    pick(content, bank, def.ware?)
}

/// Whether what `def` makes has its room in `bank` at `better` quality as it
/// has at `ql`: where the player keeps the two in stacks of their own, there is
/// room for both. Without it no ware is used, so that none fills the bank. `freed`
/// is asked only of a full bank: the slots that will be free by then.
pub(crate) fn fits(
    content: &Content,
    bank: &Bank,
    def: &ActionDef,
    (ql, better): (Ql, Ql),
    freed: impl FnOnce() -> u64,
) -> bool {
    let mut new = 0;
    for out in &def.outputs {
        let tiers = [ql, better].map(|q| bank.tier_of(out.item, q));
        if tiers[0] == tiers[1] || content.in_pantry(out.item) {
            continue;
        }
        let keys = tiers.map(|tier| StackKey {
            item: out.item,
            rarity: Rarity::Common,
            tier,
        });
        new += keys
            .iter()
            .filter(|key| bank.stack(**key).is_none())
            .count() as u64;
    }
    bank.has_room_for_instances(content, new)
        || bank.has_room_for_instances(content, new.saturating_sub(freed()))
}

/// A try used `ware`, which is kept: the first of its item is told of.
pub(crate) fn used(world: &mut World, ware: &WarePlan, sink: &mut dyn Sink) {
    let item = ware.key.item;
    if world.records.wares.insert(item) {
        sink.push(Event::WareUsed { item });
    }
}
