//! The hold (`docs/design/economy.md` §3): what a full bank has no room for waits
//! here until the player takes it or throws it away.
//!
//! All that gathers, finds or harvests brings its goods in by [`bring_in`]: to the
//! bank if there is room, else here. It has a set number of kinds
//! (`StartTuning::hold_kinds`), any amount of each. With one kind too many, the kind
//! worth least as a whole is thrown away, the new one counted among them.
//! What can wait where it is (ore in its vein, a grown tree, a ripe crop, what an
//! animal gave) never does that: it is brought in only while [`takes`] says so.
//!
//! It is part of the [`Bank`], but nothing that asks what the bank holds looks here:
//! work, sales, bundles, recipes and the bots don't see it. The player's records
//! count its things when they are taken into the bank.

use std::collections::BTreeSet;

use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::ItemId;
use crate::mods;
use crate::rarity::{How, sure};
use crate::records;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, Lot, Pick, Rarity, Stack, StackKey, World};
use crate::trade::Goods;
use crate::units::{Ql, Worth};

/// Brings `count` common units of `item` (Rare ones of a sure material) at quality `ql` in: to the bank, or to the
/// hold if the bank has no room for them.
pub(crate) fn bring_in(
    content: &Content,
    world: &mut World,
    (item, ql): (ItemId, Ql),
    count: u64,
    sink: &mut dyn Sink,
) {
    let key = StackKey {
        tier: world.bank.tier_of(item, ql),
        rarity: sure::lies_as(content, item, Rarity::Common),
        ..StackKey::common(item)
    };
    if world.bank.has_room_for(content, key) {
        got(world, key, &[Lot::of(count, ql)], sink);
        if sure::is_sure(content, item) {
            sink.push(Event::Rarity {
                tier: key.rarity,
                item,
                instance: None,
                how: How::Sure,
            });
        }
        return;
    }
    let hold = &mut world.bank.hold;
    let at = hold.iter().position(|(held, _)| *held == key);
    let at = at.unwrap_or_else(|| {
        hold.push((key, Stack::default()));
        hold.len() - 1
    });
    hold[at].1.put_known(Lot::of(count, ql), ql);
    let mut stays = true;
    while world.bank.hold.len() > usize::from(content.tuning.start.hold_kinds) {
        let Some(least) = least(content, world) else {
            break;
        };
        let (gone, units) = world.bank.hold.remove(least);
        // Of the new kind itself, it is only said that it is gone.
        stays &= gone != key;
        let (item, count) = (gone.item, units.count);
        sink.push(Event::ThrownAway { item, count });
    }
    if stays {
        sink.push(Event::Held { item, count });
    }
}

/// Whether units of all of `keys` can come in, to the bank or to the hold, with
/// nothing thrown away for them.
pub(crate) fn takes(
    content: &Content,
    bank: &Bank,
    keys: impl IntoIterator<Item = StackKey>,
) -> bool {
    let keys = keys.into_iter();
    let new: BTreeSet<StackKey> = keys.filter(|key| !bank.has_place(content, *key)).collect();
    // The bank's free slots are filled first, whichever kinds come first.
    let over = new.len().saturating_sub(bank.free(content).into());
    let held = |key: &StackKey| bank.hold.iter().any(|(held, _)| held == key);
    let unheld = new.iter().filter(|key| !held(key)).count();
    let kinds = usize::from(content.tuning.start.hold_kinds);
    over.min(unheld) <= kinds.saturating_sub(bank.hold.len())
}

/// Puts `lots` of the kind of `key` in the bank, each in the stack its quality says,
/// and counts and tells what came.
fn got(world: &mut World, key: StackKey, lots: &[Lot], sink: &mut dyn Sink) {
    let mut came: Vec<(StackKey, Lot)> = Vec::new();
    for lot in lots {
        let tier = world.bank.tier_of(key.item, lot.ql());
        let key = StackKey { tier, ..key };
        world.bank.put_lot(key, *lot);
        world.stats.got = world.stats.got.saturating_add(lot.count);
        records::got(world, key.item, lot.count, lot.ql());
        match came.iter_mut().find(|(k, _)| *k == key) {
            Some((_, all)) => all.put(*lot),
            None => came.push((key, *lot)),
        }
    }
    for (key, all) in came {
        let (count, ql) = (all.count, all.ql());
        sink.push(Event::Got { key, count, ql });
    }
}

/// The units of `stack`, by fine band; the best one known by itself.
fn lots(stack: &Stack) -> Vec<Lot> {
    stack.first(u64::MAX, Pick::Worst, |_| true)
}

/// What all of a kind in the hold would sell for.
#[must_use]
pub fn worth(content: &Content, world: &World, (key, units): &(StackKey, Stack)) -> Worth {
    let better = mods::prices(content, world);
    Goods::new(content, (key.item, key.rarity), better, lots(units)).worth()
}

/// The place in the hold of the kind that is worth least; of equal ones, the older.
fn least(content: &Content, world: &World) -> Option<usize> {
    let kinds = world.bank.hold.iter().enumerate();
    kinds
        .min_by_key(|(at, kind)| (worth(content, world, kind), *at))
        .map(|(at, _)| at)
}

/// Whether the bank has room for all of a kind that is in the hold.
#[must_use]
pub fn fits(content: &Content, bank: &Bank, (key, units): &(StackKey, Stack)) -> bool {
    bank.has_room_for_all(content, lots(units).into_iter().map(|lot| (*key, lot)))
}

/// Where in the hold the kind of `key` is.
fn find(sim: &Sim, key: StackKey) -> Result<usize, Refusal> {
    let mut hold = sim.world.bank.hold.iter();
    let at = hold.position(|(held, _)| *held == key);
    at.ok_or(Refusal::Unknown)
}

/// `BankCmd::Take`: all of one kind.
pub(crate) fn take(sim: &mut Sim, key: StackKey, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let at = find(sim, key)?;
    if !fits(&sim.content, &sim.world.bank, &sim.world.bank.hold[at]) {
        return Err(Refusal::BankFull);
    }
    let (key, units) = sim.world.bank.hold.remove(at);
    got(&mut sim.world, key, &lots(&units), sink);
    Ok(())
}

/// `BankCmd::TakeAll`: every kind that fits, the oldest first.
pub(crate) fn take_all(sim: &mut Sim, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let kinds: Vec<_> = sim.world.bank.hold.iter().map(|(key, _)| *key).collect();
    if kinds.is_empty() {
        return Err(Refusal::Unknown);
    }
    let mut took = false;
    for key in kinds {
        took |= take(sim, key, sink).is_ok();
    }
    if took { Ok(()) } else { Err(Refusal::BankFull) }
}

/// `BankCmd::Throw`: so many units of each of `kinds` are gone, the worst first. A kind
/// that isn't there any more is passed over.
pub(crate) fn throw(sim: &mut Sim, kinds: &[(StackKey, u64)]) -> Result<(), Refusal> {
    let mut threw = false;
    for &(key, count) in kinds {
        let Ok(at) = find(sim, key) else {
            continue;
        };
        let hold = &mut sim.world.bank.hold;
        threw |= !hold[at].1.take_lots(count, Pick::Worst).is_empty();
        if hold[at].1.count == 0 {
            hold.remove(at);
        }
    }
    if threw { Ok(()) } else { Err(Refusal::Unknown) }
}

/// The player's split of `item` is gone: its two kinds are one, in the older's place.
pub(crate) fn unsplit(bank: &mut Bank, item: ItemId) {
    let mut kinds = Vec::with_capacity(bank.hold.len());
    for (key, units) in std::mem::take(&mut bank.hold) {
        let key = if key.item == item {
            StackKey { tier: 0, ..key }
        } else {
            key
        };
        add(&mut kinds, key, &units);
    }
    bank.hold = kinds;
}

/// Adds `units` of `key` to the `hold`.
pub(crate) fn add(hold: &mut Vec<(StackKey, Stack)>, key: StackKey, units: &Stack) {
    match hold.iter_mut().find(|(held, _)| *held == key) {
        Some((_, stack)) => stack.join_known(units),
        None => hold.push((key, units.clone())),
    }
}
