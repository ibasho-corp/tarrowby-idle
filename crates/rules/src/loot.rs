//! What a loot table gives (`docs/architecture.md` §8, §9.2, §10.5): a
//! kill's drops, and what a walk, a dig or a cast finds (an action's
//! `extra`), into the bank. A corpse is a drop as any other, which
//! `crate::butchery` cuts up.
//!
//! A table rolls `rolls` times, each drawing exactly
//! [`LOOT_DRAWS_PER_ROLL`] from `rng.loot`, used or not: `d[0]` picks a row
//! by weight against the `nothing` weight, `d[1]` its count (and its
//! quality when the row gives a range). The `always` rows are given on
//! every time, their counts from the first roll's `d[1]`. A prefix's
//! `loot_bonus` divides the `nothing` weight: a hardy foe (1.1) drops a
//! little more often, a sickly one (0.9) a little less.

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::loot::{LootDef, LootRow};
use crate::event::{Event, Sink};
use crate::ids::{ItemId, LootId};
use crate::luck::{LOOT_DRAWS_PER_ROLL, draws, pick_weighted, span};
use crate::records;
use crate::state::{Instance, Rarity, StackKey, World};
use crate::units::{Chance, Mult, Ql, mul_div};

/// One drop: an item, how many, at what quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    /// The item.
    pub item: ItemId,
    /// How many.
    pub count: u64,
    /// Their quality.
    pub ql: Ql,
    /// The best quality it could have come at: a lucky one's.
    pub top: Ql,
}

/// The weight of a roll of `table` that gives nothing, with loot bonus `bonus`.
pub(crate) fn nothing(table: &LootDef, bonus: Mult) -> u64 {
    mul_div(
        u64::from(table.nothing),
        u64::from(Mult::SCALE),
        u64::from(bonus.0.max(1)),
    )
}

/// The drops `table` gives for the draws `rolls` (one pair per roll), with
/// loot bonus `bonus`, a row with no quality range at `drop_ql`.
#[must_use]
pub fn drops(
    table: &LootDef,
    bonus: Mult,
    drop_ql: Ql,
    rolls: &[[u32; LOOT_DRAWS_PER_ROLL]],
) -> Vec<Drop> {
    drops_between(table, bonus, (drop_ql, drop_ql), rolls)
}

/// [`drops`], a row with no quality range between `drop_ql`'s two, by its
/// count's draw.
fn drops_between(
    table: &LootDef,
    bonus: Mult,
    drop_ql: (Ql, Ql),
    rolls: &[[u32; LOOT_DRAWS_PER_ROLL]],
) -> Vec<Drop> {
    let nothing = nothing(table, bonus);
    let mut weights = Vec::with_capacity(table.entries.len() + 1);
    weights.push(u32::try_from(nothing).unwrap_or(u32::MAX));
    weights.extend(table.entries.iter().map(|r| r.weight));
    let mut out = Vec::new();
    let give = |out: &mut Vec<Drop>, row: &LootRow, x: u32| {
        let count = span(x, u64::from(row.count.0), u64::from(row.count.1));
        let (lo, top) = row.ql.unwrap_or(drop_ql);
        let ql = span(x, u64::from(lo.0), u64::from(top.0));
        let ql = Ql(u32::try_from(ql).unwrap_or(u32::MAX));
        if count > 0 {
            out.push(Drop {
                item: row.item,
                count,
                ql: ql.clamp(Ql::MIN_MADE, Ql::MAX),
                top: top.clamp(Ql::MIN_MADE, Ql::MAX),
            });
        }
    };
    for d in rolls {
        if let Some(i) = pick_weighted(d[0], &weights)
            && i > 0
            && let Some(row) = table.entries.get(i - 1)
        {
            give(&mut out, row, d[1]);
        }
    }
    let first = rolls.first().map_or(0, |d| d[1]);
    for row in &table.always {
        give(&mut out, row, first);
    }
    out
}

/// What `table` can give, each item once with its chance to come at least
/// once from all the rolls: the surest first.
#[must_use]
pub fn odds(table: &LootDef) -> Vec<(ItemId, Chance)> {
    let one = u64::from(Chance::ONE.0);
    let rows = table.entries.iter();
    let total = rows.fold(u64::from(table.nothing), |sum, r| sum + u64::from(r.weight));
    let mut out: Vec<(ItemId, Chance)> = Vec::new();
    for row in table.always.iter().chain(&table.entries) {
        if out.iter().any(|(item, _)| *item == row.item) {
            continue;
        }
        let always = table.always.iter().any(|r| r.item == row.item);
        let same = table.entries.iter().filter(|r| r.item == row.item);
        let weight: u64 = same.map(|r| u64::from(r.weight)).sum();
        let missed = if always || total == 0 {
            0
        } else {
            (0..table.rolls).fold(one, |left, _| mul_div(left, total - weight, total))
        };
        let chance = Chance(u32::try_from(one - missed).unwrap_or(u32::MAX));
        if always || weight > 0 {
            out.push((row.item, chance));
        }
    }
    out.sort_by_key(|&(_, chance)| std::cmp::Reverse(chance));
    out
}

/// The chance `table` gives anything at all.
#[must_use]
pub fn any_chance(table: &LootDef) -> Chance {
    let one = u64::from(Chance::ONE.0);
    let rows = table.entries.iter();
    let total = rows.fold(u64::from(table.nothing), |sum, r| sum + u64::from(r.weight));
    if !table.always.is_empty() {
        return Chance::ONE;
    }
    if total == 0 {
        return Chance::ZERO;
    }
    let nothing = u64::from(table.nothing);
    let missed = (0..table.rolls).fold(one, |left, _| mul_div(left, nothing, total));
    Chance(u32::try_from(one - missed).unwrap_or(u32::MAX))
}

/// The chance a job of `def` that works at `chance` brings something: work
/// that only finds may find nothing.
#[must_use]
pub fn job_chance(content: &Content, def: &ActionDef, chance: Chance) -> Chance {
    let table = def.extra.filter(|_| def.only_finds());
    table.map_or(chance, |table| {
        let any = any_chance(content.loot.get(table));
        let both = mul_div(chance.0.into(), any.0.into(), Chance::ONE.0.into());
        Chance(u32::try_from(both).unwrap_or(u32::MAX))
    })
}

/// The units `table` gives on average, times 1,000, of the rows that `fits` says
/// have room.
pub fn average_milli(table: &LootDef, fits: impl Fn(&LootRow) -> bool) -> u64 {
    let units = |r: &LootRow| {
        let units = (u64::from(r.count.0) + u64::from(r.count.1)) * 500;
        if fits(r) { units } else { 0 }
    };
    let rows = table.entries.iter();
    let total = rows.fold(u64::from(table.nothing), |sum, r| sum + u64::from(r.weight));
    let drawn: u64 = table
        .entries
        .iter()
        .map(|r| units(r) * u64::from(r.weight))
        .sum();
    let always: u64 = table.always.iter().map(units).sum();
    always
        + (drawn * u64::from(table.rolls))
            .checked_div(total)
            .unwrap_or(0)
}

/// Rolls table `loot` with its bonus and the quality of a row that gives
/// none, and [`bring`]s its drops.
pub fn roll(
    content: &Content,
    world: &mut World,
    loot: LootId,
    with: (Mult, Ql),
    sink: &mut dyn Sink,
) {
    let (bonus, ql) = with;
    let drops = rolled(content, world, loot, bonus, (ql, ql));
    bring(content, world, drops, false, sink);
}

/// What table `loot` gives now, still to be brought in.
pub(crate) fn rolled(
    content: &Content,
    world: &mut World,
    loot: LootId,
    bonus: Mult,
    ql: (Ql, Ql),
) -> Vec<Drop> {
    let table = content.loot.get(loot);
    let rolls: Vec<[u32; LOOT_DRAWS_PER_ROLL]> = (0..table.rolls)
        .map(|_| draws::<LOOT_DRAWS_PER_ROLL>(&mut world.rng.loot).0)
        .collect();
    drops_between(table, bonus, ql, &rolls)
}

/// Whether the bank has room for all of `drop`.
pub(crate) fn has_room(content: &Content, world: &World, drop: &Drop) -> bool {
    let bank = &world.bank;
    if !content.items.get(drop.item).stack {
        return true;
    }
    let key = StackKey {
        item: drop.item,
        rarity: Rarity::Common,
        tier: bank.tier_of(drop.item, drop.ql),
    };
    bank.has_room_for(content, key)
}

/// Puts `drops` in the bank (`Got` for stacks, `Made` for instances). One with
/// no room is `LeftBehind`, and the others come in. Where they are `kept`, a great
/// beast's, all come in room or not, and what doesn't stack, its trophy, comes
/// locked: nothing of it is left behind, and no trophy is sold unasked.
pub(crate) fn bring(
    content: &Content,
    world: &mut World,
    drops: Vec<Drop>,
    kept: bool,
    sink: &mut dyn Sink,
) {
    for drop in drops {
        if !kept && !has_room(content, world, &drop) {
            let Drop { item, count, .. } = drop;
            sink.push(Event::LeftBehind { item, count });
            continue;
        }
        if content.items.get(drop.item).stack {
            let key = world
                .bank
                .put(drop.item, Rarity::Common, drop.count, drop.ql);
            world.stats.got = world.stats.got.saturating_add(drop.count);
            records::got(world, drop.item, drop.count, drop.ql);
            sink.push(Event::Got {
                key,
                count: drop.count,
                ql: drop.ql,
            });
        } else {
            for _ in 0..drop.count {
                let instance = world.new_instance();
                let mut thing = Instance::new(drop.item, drop.ql);
                thing.locked = kept;
                world.bank.instances.insert(instance, thing);
                world.stats.made = world.stats.made.saturating_add(1);
                records::got(world, drop.item, 1, drop.ql);
                sink.push(Event::Made {
                    instance,
                    item: drop.item,
                    ql: drop.ql,
                });
            }
        }
    }
}
