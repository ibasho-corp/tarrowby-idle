//! Wares (ticket 0690): the bowl, jar, jug or crucible that work is better with
//! (`ActionDef::ware`). Work takes the best plain unlocked one in the bank,
//! makes better things with it and keeps it; now and then one breaks. With none
//! held nothing changes, and nothing is drawn: no work asks for one, stops for
//! one or waits for one.
//!
//! ```text
//! quality  what is made + ware.ql(quality of the ware), at most 100
//! breaks   ware.breaks(quality of the ware), at each try, worked or not
//! ```
//!
//! An attempt's ware is in its plan ([`Plan::ware`](super::Plan::ware)) and
//! breaks after the inputs are used up. A load takes one for each unit when it
//! is done (`crate::projects`): one that didn't break is there for the next.
//! Each ware used draws one number from `rng.world`. The first of its item ever used
//! is told of (`WareUsed`): the player may want to lock the others.

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::tuning::WareTuning;
use crate::event::{Event, Sink};
use crate::ids::ItemId;
use crate::luck::ppb_hit;
use crate::state::{Bank, Pick, Rarity, StackKey, World};
use crate::units::{Chance, Ql};

/// The ware a try uses, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarePlan {
    /// The stack it is of; its best unit is used.
    pub key: StackKey,
    /// Its quality.
    pub ql: Ql,
    /// The quality it adds to what is made.
    pub adds: Ql,
    /// Its chance to break.
    pub breaks: Chance,
}

/// The unit of `item` that work uses: the best of the plain stacks that aren't
/// locked.
#[must_use]
pub fn pick(bank: &Bank, item: ItemId) -> Option<(StackKey, Ql)> {
    let (key, way) = bank.pick_item_as(item, (1, None), Pick::Best)?;
    Some((key, bank.peek(key, 1, way)))
}

/// The quality a ware of quality `ql` adds.
#[must_use]
pub fn adds(tuning: &WareTuning, ql: Ql) -> Ql {
    tuning.ql.at(ql.0.into())
}

/// The chance that a ware of quality `ql` breaks at a try.
#[must_use]
pub fn breaks(tuning: &WareTuning, ql: Ql) -> Chance {
    tuning.breaks.at(ql.0.into())
}

/// The ware a try of `def` uses now, if it is better with one and one is held.
#[must_use]
pub fn plan(content: &Content, bank: &Bank, def: &ActionDef) -> Option<WarePlan> {
    let (key, ql) = pick(bank, def.ware?)?;
    let tuning = &content.tuning.core.ware;
    Some(WarePlan {
        key,
        ql,
        adds: adds(tuning, ql),
        breaks: breaks(tuning, ql),
    })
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

/// The try that used `ware` is over: it breaks or not.
pub(crate) fn used(world: &mut World, ware: &WarePlan, sink: &mut dyn Sink) {
    let item = ware.key.item;
    if world.records.wares.insert(item) {
        sink.push(Event::WareUsed { item });
    }
    if !ppb_hit(world.rng.world.next_u32(), ware.breaks) {
        return;
    }
    world.bank.take(ware.key, 1);
    let last = pick(&world.bank, item).is_none();
    sink.push(Event::WareBroke { item, last });
}
