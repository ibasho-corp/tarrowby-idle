//! What each ordinary trail of Tracking (ticket 0790) pays at a level, beside the other
//! gathering skills and the hunt of its animal: for `tests/trails.rs`, which holds it, and
//! `--example worth -- trails`, which prints it.
//!
//! ```text
//! raw    = the hides of an hour sold as they are, and the small finds
//! worked = the dearest of: raw, all scraped, all tanned; the hours of that work count too
//! hunt   = hides of a corpse / (the time of a kill + the time to cut it up)
//! ```
//!
//! The hunt is of the trail's own animal, or where that one leaves no such hide, of the
//! animal of the latest place open at the level that does.

use std::sync::Arc;

use rules::content::kinds::action::ActionKind;
use rules::rarity::sure::is_sure;
use rules::{Content, CreatureId, ItemId, Pts, Ql};

use super::{Row, Worked, cost, drawn, kill, measure, opens, sale_between, worked};

/// The skills a trail is measured against.
pub const OTHERS: [&str; 5] = ["woodcutting", "mining", "digging", "foraging", "fishing"];

/// An ordinary trail at a level.
pub struct Trail {
    pub id: String,
    pub opens: u32,
    pub level: u32,
    /// Hides an hour.
    pub hides: f64,
    /// Copper an hour.
    pub raw: f64,
    pub worked: f64,
    /// The animal hunted, and its hides of the same kind an hour.
    pub hunt: (String, f64),
    /// The most an hour any hunt open at the level brings.
    pub best_hunt: f64,
    /// The best of each of [`OTHERS`], copper an hour.
    pub others: [f64; 5],
}

impl Trail {
    /// The middle one of the other skills.
    pub fn middle(&self) -> f64 {
        let mut all = self.others;
        all.sort_by(f64::total_cmp);
        all[2]
    }
}

fn gives(row: &Row, item: ItemId) -> f64 {
    let all = row.gives.iter().filter(|g| g.0 == item);
    all.map(|g| g.1).sum()
}

/// The most copper (in hundredths) `n` of `item` bring when worked on, with `brought` and
/// `hours` so far, as an hour's worth: it follows scraping and tanning, as far as they pay.
fn best_worked(at: &Worked, item: ItemId, n: f64, (rest, hours): (f64, f64), raw: f64) -> f64 {
    let content = &at.sim.content;
    let mut best = (raw + rest) / hours;
    for row in &at.rows {
        let def = content.actions.get(row.action);
        let skins = def.id.starts_with("scrape_") || def.id.starts_with("tan_");
        let Some(own) = row.uses.iter().position(|(any, _)| any.contains(&item)) else {
            continue;
        };
        let Some(&(made, each)) = row.gives.first().filter(|_| skins) else {
            continue;
        };
        let mut uses = row.uses.clone();
        let (_, each_try) = uses.remove(own);
        let Some(more) = cost(0.0, &uses, &at.of, at.hour) else {
            continue;
        };
        let tries = n / each_try;
        let hours = hours + tries * (row.hours + more.hours);
        let rest = rest - tries * more.money;
        let next = best_worked(at, made, tries * each, (rest, hours), tries * row.brings);
        best = best.max(next);
    }
    best
}

/// How many of `item` an hour of hunting `foe` and cutting it up brings at `level`.
fn hunted(at: &Worked, foe: CreatureId, item: ItemId, level: u32) -> f64 {
    let content = &at.sim.content;
    let loot = content.loot.get(content.creatures.get(foe).loot);
    let each = drawn(loot).filter_map(|(left, n)| {
        let mut cuts = at.rows.iter();
        let cut = cuts.find(|row| {
            let butchers = content.actions.get(row.action).kind == ActionKind::Butcher;
            butchers && row.uses.iter().any(|(any, _)| any.contains(&left.item))
        })?;
        Some(n * gives(cut, item) / (kill(level) / 3_600.0 + cut.hours))
    });
    each.sum()
}

/// The animal hunted for the `item` of the trail `id`, and the most any hunt brings.
fn hunt(at: &Worked, id: &str, item: ItemId, level: u32) -> ((String, f64), f64) {
    let content = &at.sim.content;
    let own = id.strip_prefix("trail_").unwrap_or(id);
    let mut all: Vec<(bool, Pts, f64, String)> = Vec::new();
    for (_, area) in content.areas.iter() {
        for &(foe, ..) in &area.foes {
            let name = content.creatures.get(foe).id.clone();
            let is_own = name == own;
            let hides = hunted(at, foe, item, level);
            if hides > 0.0 && (is_own || area.level() <= Pts::points(level)) {
                all.push((is_own, area.level(), hides, name));
            }
        }
    }
    all.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
    let most = all.iter().map(|a| a.2).fold(0.0, f64::max);
    let own = all.pop();
    (own.map_or(("none".to_owned(), 0.0), |a| (a.3, a.2)), most)
}

/// Every ordinary trail open at `level`, the easiest first.
pub fn trails(content: &Arc<Content>, level: u32) -> Vec<Trail> {
    let at = worked(content, level);
    let all = measure(content, level);
    let others = OTHERS.map(|skill| {
        let best = all.best.iter().find(|e| e.skill == skill);
        best.map_or(0.0, |e| e.copper)
    });
    let mut out = Vec::new();
    for row in &at.rows {
        let def = content.actions.get(row.action);
        let Some((_, item, _)) = def.trail.filter(|t| !is_sure(content, t.1)) else {
            continue;
        };
        let hides = gives(row, item) / row.hours;
        let raw = row.brings / row.hours;
        let finds = finds(&at, row, item) / row.hours;
        let (hunt, best_hunt) = hunt(&at, &def.id, item, level);
        let best = best_worked(&at, item, hides, (finds, 1.0), raw - finds);
        out.push(Trail {
            id: def.id.clone(),
            opens: opens(def).max(1),
            level,
            hides,
            raw: raw / 100.0,
            worked: best / 100.0,
            hunt,
            best_hunt,
            others,
        });
    }
    out.sort_by_key(|t| t.opens);
    out
}

/// The levels the trails open at, and 8 above each.
fn usual(content: &Content) -> Vec<(u32, u32)> {
    let all = content.actions.iter().map(|(_, def)| def);
    let all = all.filter(|d| d.trail.is_some_and(|t| !is_sure(content, t.1)));
    let mut all: Vec<u32> = all.map(|d| opens(d).max(1)).collect();
    all.sort_unstable();
    let both = |at: u32| [(at, at), (at, at + 8)];
    all.into_iter().flat_map(both).collect()
}

/// What an attempt of `row` brings beside `item`.
fn finds(at: &Worked, row: &Row, item: ItemId) -> f64 {
    let content = &at.sim.content;
    let plan = at.sim.plan(row.action, None);
    let ql = plan.map_or(Ql::ZERO, |p| p.ql.0);
    row.brings - gives(row, item) * sale_between(content, item, (ql, ql))
}

/// The trails as a table: every one open at each of `levels`, or of none, each at the level
/// it opens and 8 above.
pub fn lines(content: &Arc<Content>, levels: &[u32]) -> String {
    let mut out = vec![format!(
        "| Trail | Level | Hides/h | Raw c/h | Worked c/h | {} | Middle | Raw/middle | Worked/middle | Hunt | Hides/h | Best hunt |",
        OTHERS.join(" | ")
    )];
    out.push(format!("|{}", " --- |".repeat(OTHERS.len() + 11)));
    let all: Vec<Trail> = if levels.is_empty() {
        let usual = usual(content).into_iter();
        let one = |(opens, level)| {
            let all = trails(content, level).into_iter();
            all.filter(move |t| t.opens == opens)
        };
        usual.flat_map(one).collect()
    } else {
        let all = levels.iter();
        all.flat_map(|&level| trails(content, level)).collect()
    };
    for t in all {
        let others: Vec<String> = t.others.iter().map(|c| format!("{c:.1}")).collect();
        out.push(format!(
            "| {} | {} | {:.1} | {:.1} | {:.1} | {} | {:.1} | {:.2} | {:.2} | {} | {:.1} | {:.1} |",
            t.id.trim_start_matches("trail_"),
            t.level,
            t.hides,
            t.raw,
            t.worked,
            others.join(" | "),
            t.middle(),
            t.raw / t.middle(),
            t.worked / t.middle(),
            t.hunt.0,
            t.hunt.1,
            t.best_hunt,
        ));
    }
    out.join("\n")
}
