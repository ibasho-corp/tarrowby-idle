//! Things that help at home while they are owned: a chair, a tool rack, a
//! chest (an item's `home` part, ticket 0309). Nothing is placed: of each
//! spot the best thing owned counts by itself, and its bonuses are one
//! source of [`crate::mods::lasting`].
//!
//! ```text
//! times = whole tens of quality       0 to 10, for its `mods`
//! holds : added to the bank's slots, whatever the quality; the spot `chest`
//!         counts its best eight, every other spot its best one
//! ```
//!
//! A thing that adds slots can be sold: the bank keeps all it has then and
//! takes nothing new until there is room.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::content::Content;
use crate::content::kinds::item::HomeDef;
use crate::ids::InstanceId;
use crate::mods::{Modifier, Op};
use crate::state::{Bank, World};
use crate::units::Ql;

/// The spot of which more than one thing holds.
// check-text: not player text, a spot's id
pub const CHEST: &str = "chest";
/// How many chests count.
pub const CHESTS: usize = 8;

/// How many times a thing of quality `ql` counts.
fn times(ql: Ql) -> i64 {
    i64::from(ql.0 / (10 * Ql::SCALE))
}

/// How much a thing of quality `ql` gives, to tell the best of a spot.
fn worth(def: &HomeDef, ql: Ql) -> i64 {
    let amounts = def.mods.iter().map(|m| match m.op {
        Op::Add(a) => a.saturating_abs(),
        Op::Pct(p) => i64::from(p).abs(),
        Op::Block => 0,
    });
    amounts.sum::<i64>().saturating_mul(times(ql))
}

/// What `bank` holds that does something at home.
fn owned<'a>(
    content: &'a Content,
    bank: &'a Bank,
) -> impl Iterator<Item = (InstanceId, &'a HomeDef, Ql)> + 'a {
    let held = bank.instances.iter();
    // Content with no items holds nothing (the bank's own tests).
    let held = held.filter(|(_, i)| i.item.0 < content.items.len());
    held.filter_map(|(id, i)| Some((*id, content.items.get(i.item).home.as_ref()?, i.ql)))
}

/// The thing that counts of each spot: the one that gives most, then the
/// best quality, then the oldest.
#[must_use]
pub fn best<'a>(
    content: &'a Content,
    bank: &'a Bank,
) -> BTreeMap<&'a str, (InstanceId, &'a HomeDef, Ql)> {
    let mut best: BTreeMap<&str, (InstanceId, &HomeDef, Ql)> = BTreeMap::new();
    for (id, def, ql) in owned(content, bank).filter(|(_, def, _)| !def.mods.is_empty()) {
        let spot = best.entry(def.spot.as_str()).or_insert((id, def, ql));
        if (worth(def, ql), ql) > (worth(spot.1, spot.2), spot.2) {
            *spot = (id, def, ql);
        }
    }
    best
}

/// What the things at home give, each modifier with its times.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let best = best(content, &world.bank).into_values();
    best.flat_map(|(_, def, ql)| def.mods.iter().map(move |m| (m, times(ql))))
}

/// The bank slots the things of `bank` add.
#[must_use]
pub fn holds(content: &Content, bank: &Bank) -> u16 {
    let mut spots: BTreeMap<&str, Vec<u16>> = BTreeMap::new();
    for (_, def, _) in owned(content, bank).filter(|(_, def, _)| def.holds > 0) {
        spots.entry(def.spot.as_str()).or_default().push(def.holds);
    }
    let of = |(spot, mut all): (&str, Vec<u16>)| {
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.iter()
            .take(counts(spot))
            .fold(0u16, |a, n| a.saturating_add(*n))
    };
    spots.into_iter().map(of).fold(0, u16::saturating_add)
}

/// How many things of `spot` count at once.
fn counts(spot: &str) -> usize {
    if spot == CHEST { CHESTS } else { 1 }
}

/// The things that stand in each spot, as many as count there: the one that
/// gives or holds most first, then the best quality, then the oldest.
#[must_use]
pub fn stand<'a>(content: &'a Content, bank: &'a Bank) -> BTreeMap<&'a str, Vec<InstanceId>> {
    let mut spots: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    for (id, def, ql) in owned(content, bank) {
        let rank = Reverse((worth(def, ql), def.holds, ql));
        spots.entry(&def.spot).or_default().push((rank, id));
    }
    let of = |(spot, mut all): (&'a str, Vec<_>)| {
        all.sort_unstable();
        let first = all.into_iter().take(counts(spot));
        (spot, first.map(|(_, id)| id).collect())
    };
    spots.into_iter().map(of).collect()
}
