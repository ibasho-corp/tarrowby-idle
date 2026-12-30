//! Things that help at home while they are owned: a chair, a tool rack, a
//! chest (an item's `home` part, ticket 0309). Nothing is placed: of each
//! spot the best thing owned counts by itself, and its bonuses are one
//! source of [`crate::mods::lasting`]. A stack counts as one thing, its best
//! unit (ticket 0692), which it knows whatever poorer ones lie beside it
//! ([`stacks`], ticket 0702).
//!
//! ```text
//! times = whole tens of quality       0 to 10, for its `mods`
//!       + 1, 2 or 3                   Rare, Masterwork, Fabled (tuning `home`)
//! holds : added to the bank's slots, whatever the quality; the spot `chest`
//!         counts its best eight, every other spot its best one
//! ```
//!
//! A thing that adds slots can be sold: the bank keeps all it has then and
//! takes nothing new until there is room.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::item::HomeDef;
use crate::ids::ItemId;
use crate::mods::{Modifier, Op};
use crate::rarity::gives;
use crate::state::{Bank, Pick, Rarity, StackKey, World};
use crate::units::Ql;

/// The spot of which more than one thing holds.
// check-text: not player text, a spot's id
pub const CHEST: &str = "chest";
/// How many chests count.
pub const CHESTS: usize = 8;

/// Something the bank holds that does something at home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtHome<'a> {
    /// Which stack or single thing.
    pub what: Holding,
    /// Its item.
    pub item: ItemId,
    /// What it does there.
    pub def: &'a HomeDef,
    /// Its quality; of a stack, its best unit's.
    pub ql: Ql,
    /// Its rarity.
    pub rarity: Rarity,
    /// How many times its bonuses count.
    pub times: i64,
}

impl<'a> AtHome<'a> {
    /// What it gives, each modifier with its times.
    pub fn gives(self) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
        self.def.mods.iter().map(move |m| (m, self.times))
    }

    /// How much it gives, to tell the best of a spot.
    #[must_use]
    pub fn worth(&self) -> i64 {
        let amounts = self.def.mods.iter().map(|m| match m.op {
            Op::Add(a) => a.saturating_abs(),
            Op::Pct(p) => i64::from(p).abs(),
            Op::Block => 0,
        });
        amounts.sum::<i64>().saturating_mul(self.times)
    }
}

/// The items that stack and help at home.
#[must_use]
pub fn stacks(content: &Content) -> BTreeSet<ItemId> {
    let all = content.items.iter();
    let all = all.filter(|(_, def)| def.stack && def.home.is_some());
    all.map(|(id, _)| id).collect()
}

/// The items of which one unit of a stack counts, so that their stacks know their best
/// units: [`stacks`], and the wares of [`crate::work::ware`].
#[must_use]
pub fn best_known(content: &Content) -> BTreeSet<ItemId> {
    let mut all = stacks(content);
    all.extend(&content.wares);
    all
}

/// How many times what a thing of quality `ql` and of `tier` gives at home
/// counts.
#[must_use]
pub fn times(content: &Content, ql: Ql, tier: Rarity) -> i64 {
    i64::from(ql.0 / (10 * Ql::SCALE)) + i64::from(gives::home(content, tier))
}

/// What `bank` holds that does something at home: the stacks, then the single
/// things of `items`, in the order of `Singles::of_items`.
fn owned<'a>(
    content: &'a Content,
    bank: &'a Bank,
    items: &[ItemId],
) -> impl Iterator<Item = AtHome<'a>> + use<'a> {
    let at_home = |what, item: ItemId, rarity, ql: &dyn Fn() -> Option<Ql>| {
        // Content with no items holds nothing (the bank's own tests).
        if item.0 >= content.items.len() {
            return None;
        }
        let def = content.items.get(item).home.as_ref()?;
        let ql = ql()?;
        Some(AtHome {
            what,
            item,
            def,
            ql,
            rarity,
            times: times(content, ql, rarity),
        })
    };
    // A locked stack that is empty has no unit to look at.
    // Asked for each attempt and blow: a walk over every stack of a full bank would
    // be most of its cost.
    let stacks = bank.best_known.iter().flat_map(|&item| {
        let first = StackKey::common(item);
        let of = bank.stacks.range(first..);
        of.take_while(move |(key, _)| key.item == item)
    });
    let stacks = stacks.filter_map(move |(&key, stack)| {
        let best = || stack.peek(1, Pick::Best);
        at_home(Holding::Stack(key), key.item, key.rarity, &best)
    });
    // Of plain copies the best is said once: of what counts several times, so are those
    // that count, the best first.
    let single = bank.instances.of_items(items).into_iter();
    let single = single.flat_map(move |(id, held)| {
        let home = Some(held.item).filter(|item| item.0 < content.items.len());
        let home = home.and_then(|item| content.items.get(item).home.as_ref());
        let most = home.map_or(1, |home| counts(&home.spot));
        let copies = bank.instances.copies_of(held.item, held.rarity);
        let copies = copies.filter(|all| most > 1 && all.contains_key(&id));
        let alone = copies.is_none().then_some((id, held));
        let copies = copies.into_iter().flat_map(|all| all.iter().rev());
        let copies = copies.flat_map(move |(&id, own)| {
            let n = usize::try_from(own.count).unwrap_or(most).min(most);
            std::iter::repeat_n((id, &own.thing), n)
        });
        alone.into_iter().chain(copies.take(most))
    });
    let single = single.filter_map(move |(id, held)| {
        let ql = || Some(held.ql);
        at_home(Holding::Instance(id), held.item, held.rarity, &ql)
    });
    stacks.chain(single)
}

/// The thing that counts of each spot: the one that gives most, then the
/// best quality, then the first by `Singles::of_items`.
#[must_use]
pub fn best<'a>(content: &'a Content, bank: &'a Bank) -> BTreeMap<&'a str, AtHome<'a>> {
    let mut best: BTreeMap<&str, AtHome<'_>> = BTreeMap::new();
    let owned = owned(content, bank, &content.uses.helps);
    for thing in owned.filter(|thing| !thing.def.mods.is_empty()) {
        let spot = best.entry(thing.def.spot.as_str()).or_insert(thing);
        if (thing.worth(), thing.ql) > (spot.worth(), spot.ql) {
            *spot = thing;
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
    best.flat_map(AtHome::gives)
}

/// The bank slots the things of `bank` add.
#[must_use]
pub fn holds(content: &Content, bank: &Bank) -> u16 {
    let mut spots: BTreeMap<&str, Vec<u16>> = BTreeMap::new();
    for def in owned(content, bank, &content.uses.home).map(|thing| thing.def) {
        if def.holds > 0 {
            spots.entry(def.spot.as_str()).or_default().push(def.holds);
        }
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
/// gives or holds most first, then the best quality, then the first by
/// `Singles::of_items`.
#[must_use]
pub fn stand<'a>(content: &'a Content, bank: &'a Bank) -> BTreeMap<&'a str, Vec<AtHome<'a>>> {
    let mut spots: BTreeMap<&str, Vec<AtHome<'_>>> = BTreeMap::new();
    for thing in owned(content, bank, &content.uses.home) {
        spots.entry(&thing.def.spot).or_default().push(thing);
    }
    for (spot, all) in &mut spots {
        all.sort_by_key(|thing| {
            // Those that are alike stay in the order they came in.
            Reverse((thing.worth(), thing.def.holds, thing.ql))
        });
        all.truncate(counts(spot));
    }
    spots
}
