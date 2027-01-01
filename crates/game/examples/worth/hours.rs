//! What an hour of work earns from the ground up, for the example `worth` and for the
//! tests that hold a price to it. An estimate: `worth.rs` says how it counts.

use std::collections::BTreeMap;

use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::units::{Mult, Pts};
use rules::{Content, ItemId};

/// Hundredths of a copper a minute is worth at quality 50, by level.
const FAIR: [(f64, f64); 8] = [
    (1.0, 60.0),
    (5.0, 70.0),
    (10.0, 80.0),
    (20.0, 100.0),
    (35.0, 160.0),
    (50.0, 290.0),
    (70.0, 510.0),
    (90.0, 920.0),
];
/// The band of made goods, as shares of the fair worth.
pub const MADE: (f64, f64) = (0.5, 1.7);
/// The chance and the pace of work at a level that suits it.
const HITS: f64 = 0.75;
const PACE: f64 = 0.85;

pub fn fair(level: f64) -> f64 {
    let after = FAIR.iter().position(|&(l, _)| level <= l);
    match after {
        None => FAIR[FAIR.len() - 1].1,
        Some(0) => FAIR[0].1,
        Some(n) => {
            let (low, high) = (FAIR[n - 1], FAIR[n]);
            low.1 + (high.1 - low.1) * (level - low.0) / (high.0 - low.0)
        }
    }
}

/// The level of its own skill `def` asks for.
pub fn level(def: &ActionDef) -> f64 {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, at) if *skill == def.skill => Some(at.0),
        _ => None,
    });
    f64::from(own.max().unwrap_or(0)) / f64::from(Pts::SCALE)
}

fn value(content: &Content, item: ItemId) -> f64 {
    f64::from(u32::try_from(content.items.get(item).value.0).unwrap_or(u32::MAX))
}

/// What a success of `def` gives on average: units of each item.
fn gives(content: &Content, def: &ActionDef) -> Vec<(ItemId, f64)> {
    let half = |c: (u32, u32)| f64::from(c.0 + c.1) / 2.0;
    let mut out: Vec<(ItemId, f64)> = def
        .outputs
        .iter()
        .map(|o| (o.item, half(o.count) * f64::from(o.chance.0) / 1e9))
        .collect();
    if let Some(table) = def.extra.map(|t| content.loot.get(t)) {
        let all: u32 = table.nothing + table.entries.iter().map(|r| r.weight).sum::<u32>();
        let each = f64::from(table.rolls) / f64::from(all.max(1));
        out.extend(table.always.iter().map(|r| (r.item, half(r.count))));
        let rows = table.entries.iter();
        out.extend(rows.map(|r| (r.item, half(r.count) * each * f64::from(r.weight))));
    }
    out
}

/// What a thing is worth that sells for what a success of `def` pays on average.
fn paid(content: &Content, def: &ActionDef) -> f64 {
    let share = f64::from(content.tuning.core.sell_ratio.0) / f64::from(Mult::SCALE);
    let both = def.pays.map_or(0, |(least, most)| least.0 + most.0);
    f64::from(u32::try_from(both).unwrap_or(u32::MAX)) / 2.0 / share
}

/// The minutes an attempt of `def` takes with all it uses, by the minutes
/// each item takes; `None` while one of them has none.
fn minutes(content: &Content, def: &ActionDef, of: &BTreeMap<ItemId, f64>) -> Option<f64> {
    let used: Option<f64> = def
        .inputs
        .iter()
        .map(|input| match input {
            Input::Item { item, count, .. } => Some(of.get(item)? * f64::from(*count)),
            Input::Tag { tag, count, .. } => {
                let fits = content.items_with_tag.get(tag).into_iter().flatten();
                // What is only used when asked for sets no price.
                let fits = fits.filter(|i| !content.items.get(**i).asked.contains(tag));
                let least = fits.filter_map(|i| of.get(i)).copied().reduce(f64::min);
                Some(least? * f64::from(*count))
            }
        })
        .sum();
    // What burns by itself takes no one's time.
    let own = match def.kind {
        ActionKind::Burn => 0.0,
        _ => f64::from(def.time) * PACE / 3_600.0,
    };
    Some(own + used?)
}

/// The least minutes a unit of each item takes; what only a fight gives counts
/// as fairly priced.
pub fn all_minutes(content: &Content) -> BTreeMap<ItemId, f64> {
    let mut of = BTreeMap::new();
    for (_, creature) in content.creatures.iter() {
        let table = content.loot.get(creature.loot);
        for row in table.always.iter().chain(&table.entries) {
            of.insert(row.item, value(content, row.item) / fair(20.0));
        }
    }
    for _ in 0..24 {
        for (_, def) in content.actions.iter() {
            let made = gives(content, def);
            let Some(took) = minutes(content, def, &of) else {
                continue;
            };
            let hits = if def.never_fails { 1.0 } else { HITS };
            let whole: f64 = made
                .iter()
                .map(|&(i, n)| value(content, i).max(0.5) * n)
                .sum();
            for &(item, n) in made.iter().filter(|&&(_, n)| n > 0.0) {
                // Of several things, each takes its share by worth.
                let share = value(content, item).max(0.5) * n / whole;
                let each = took / hits * share / n;
                let least = of.entry(item).or_insert(each);
                *least = least.min(each);
            }
        }
    }
    of
}

/// What an attempt takes and gives.
pub struct Hour {
    /// Its minutes, with those of all it uses.
    pub took: f64,
    /// What a success is worth at quality 50, in hundredths of a copper.
    pub worth: f64,
    /// What a minute earns, as a share of the fair worth of its level.
    pub share: f64,
}

/// The [`Hour`] of `def`, by the minutes each item takes ([`all_minutes`]); `None` for
/// what gives nothing or takes what nothing gives.
pub fn hour(content: &Content, def: &ActionDef, of: &BTreeMap<ItemId, f64>) -> Option<Hour> {
    let made = gives(content, def);
    let goods: f64 = made.iter().map(|&(i, n)| value(content, i) * n).sum();
    let worth = goods + paid(content, def);
    let took = minutes(content, def, of).filter(|_| worth > 0.0)?;
    let hits = if def.never_fails { 1.0 } else { HITS };
    let share = worth * hits / took / fair(level(def));
    Some(Hour { took, worth, share })
}
