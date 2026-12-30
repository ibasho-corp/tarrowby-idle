//! What the content's goods are worth against the time they take, made from
//! the ground up by one pair of hands:
//!
//! ```text
//! cargo run -p tarrowby-idle --example worth                every line off the band
//! cargo run -p tarrowby-idle --example worth -- all         every action
//! cargo run -p tarrowby-idle --example worth -- smithing    one page or skill
//! ```
//!
//! An action's minutes are its own time at a skill that suits it, its misses,
//! and the minutes of everything it uses; its worth is what comes out at quality 50.
//! A bowl, jar, jug or crucible is never used up and costs nothing: a line that is over the
//! band only with one of quality 100 is marked `OFF with a ware`. The **fair** worth of a minute rises with the level
//! (`FAIR`), so that no craft beats its neighbours by far: made goods lie
//! within `MADE` times it, what is taken from the land within `TAKEN`. An
//! estimate, to find a price that is off; the pacing bots have the last word.
//! Every worth is in hundredths of a copper.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::ExitCode;

use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::state::Rarity;
use rules::units::{Mult, Pts};
use rules::work::ware;
use rules::{Content, ItemId, Ql};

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
const MADE: (f64, f64) = (0.5, 1.7);
/// The band of what is taken from the land.
const TAKEN: (f64, f64) = (0.2, 1.2);
/// The chance and the pace of work at a level that suits it.
const HITS: f64 = 0.75;
const PACE: f64 = 0.85;

fn fair(level: f64) -> f64 {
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
fn level(def: &ActionDef) -> f64 {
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

/// How many times as much what `def` makes at quality 50 is worth with the best ware.
fn bettered(content: &Content, def: &ActionDef) -> f64 {
    let core = &content.tuning.core;
    let price = |ql: Ql| f64::from(core.price_by_ql.at(ql.0.into()).0);
    let (plain, best) = (Ql(50 * Ql::SCALE), Ql(100 * Ql::SCALE));
    let adds = def.ware.map(|_| ware::adds(content, Rarity::Common, best));
    adds.map_or(1.0, |adds| price(plain.add_capped(adds)) / price(plain))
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
fn all_minutes(content: &Content) -> BTreeMap<ItemId, f64> {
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

fn main() -> ExitCode {
    let ask = std::env::args().nth(1);
    let whole = game::game();
    let content = match game::content_files::build(&whole.bundle()) {
        Ok(content) => content,
        Err(all) => {
            eprintln!("the content doesn't build: {} problems", all.len());
            for problem in &all {
                eprintln!("{problem}");
            }
            return ExitCode::FAILURE;
        }
    };
    let content = &content;
    let of = all_minutes(content);
    let mut rows = Vec::new();
    for (_, def) in content.actions.iter() {
        let skill = content.skills.get(def.skill);
        let page = skill.page.map_or("", |p| content.pages.get(p).id.as_str());
        let made = gives(content, def);
        let goods: f64 = made.iter().map(|&(i, n)| value(content, i) * n).sum();
        let worth = goods + paid(content, def);
        let Some(took) = minutes(content, def, &of).filter(|_| worth > 0.0) else {
            continue;
        };
        let hits = if def.never_fails { 1.0 } else { HITS };
        let share = worth * hits / took / fair(level(def));
        let band = if def.kind == ActionKind::Gather {
            TAKEN
        } else {
            MADE
        };
        let off = share < band.0 || share > band.1;
        let best = share * bettered(content, def) > band.1;
        let wanted = match ask.as_deref() {
            None => off || best,
            Some("all") => true,
            Some(name) => name == page || name == skill.id,
        };
        if wanted {
            let mark = match (off, best) {
                (true, _) => "OFF",
                (_, true) => "OFF with a ware",
                _ => "",
            };
            rows.push(format!(
                "{:<14} {:>3} {:<32} {:>7.1} min {:>9.0}c {:>6.2}x {mark}",
                skill.id,
                level(def),
                def.id,
                took,
                worth,
                share
            ));
        }
    }
    rows.sort();
    rows.push(format!("{} lines", rows.len()));
    let text = rows.join("\n");
    if writeln!(std::io::stdout(), "{text}").is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
