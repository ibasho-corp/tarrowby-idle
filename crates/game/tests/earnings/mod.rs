//! What an hour of work earns at each level, from scratch, and how far apart the
//! best works may lie (`docs/design/economy.md` §2): for `tests/prices.rs`, which holds
//! it, and `--example worth -- spread`, which prints it.
//!
//! A character of one level has every skill at that level, and tools, stations
//! and materials of that quality. The game's own rules say each action's chance, time and quality.
//! An hour counts the time to gather and make everything used. Left out: pets, lessons,
//! meals, practice with a recipe, rare things. A corpse takes the time of a kill ([`KILL`]);
//! butchering is no work of its own here, nor is what burns by itself, the farm or the ranch.
//! What a trail ends in counts as the thing it makes Rare for certain ([`sure`]).
//! Worths are in hundredths of a copper unless a name says copper.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::loot::{LootDef, LootRow};
use rules::content::kinds::shop::Give;
use rules::units::{Chance, Mult};
use rules::veins::{CAP_MOST, Vein};
use rules::{ActionId, CasketId, Content, ItemId, Pts, Ql, Sim, caskets};
use serde::Deserialize;

pub mod sure;
pub mod trail;

/// The seconds a kill takes a fighter of each level, as fights played out by hand gave them.
const KILL: [(u32, f64); 7] = [
    (10, 25.0),
    (20, 55.0),
    (30, 50.0),
    (45, 45.0),
    (60, 60.0),
    (75, 50.0),
    (90, 30.0),
];
/// Steps an hour has.
const HOUR: f64 = 216_000.0;

/// The part of `balance/targets.ron` that is about this.
#[derive(Deserialize)]
struct Targets {
    spread: Limits,
}

/// How far apart the best work of each skill may lie, at each of the levels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    levels: Vec<u32>,
    /// The best against the second, fifth and tenth, and the second against the third, at most.
    first_to_second: f64,
    second_to_third: f64,
    first_to_fifth: f64,
    first_to_tenth: f64,
    /// The best against the best gathering, at most.
    first_to_gathering: f64,
    /// The best against any skill, at most, but for those in `low`.
    first_to_any: f64,
    /// Skills that may earn less, from a level on, and why.
    low: Vec<Low>,
    /// What a great beast pays, in hours of the best work of its level.
    beast: (f64, f64),
    /// The dearest use of a sure material, as a share of the best work, at most.
    sure: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Low {
    skill: String,
    from: u32,
    /// The first level at which it may no longer.
    #[serde(default)]
    until: Option<u32>,
    why: String,
}

/// The best action of a skill.
#[derive(Clone)]
pub struct Earner {
    pub skill: String,
    pub action: String,
    /// Copper an hour, from scratch.
    pub copper: f64,
    gathers: bool,
}

/// A level's skills, the one that earns most first.
pub struct Ranking {
    pub level: u32,
    pub best: Vec<Earner>,
    /// The best gathering, which need not be the best action of its skill.
    pub gathering: Option<Earner>,
    /// Every action, the one that earns most first.
    pub all: Vec<Earner>,
}

/// A great beast, and the copper it pays: its prize and all it leaves.
pub struct Beast {
    pub id: String,
    pub level: u32,
    pub prize: f64,
    pub loot: f64,
    /// The best work of its level, copper an hour.
    pub hour: f64,
}

pub fn limits() -> Limits {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../balance/targets.ron");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let targets: Targets = ron::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    targets.spread
}

fn real(n: u64) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

fn odds(chance: Chance) -> f64 {
    f64::from(chance.0) / f64::from(Chance::ONE.0)
}

fn middle((low, high): (u32, u32)) -> f64 {
    f64::from(low + high) / 2.0
}

/// What one of `item` sells for, before any rounding.
fn sale(content: &Content, item: ItemId, ql: Ql) -> f64 {
    let core = &content.tuning.core;
    let one = f64::from(Mult::SCALE);
    let by = f64::from(core.price_by_ql.at(ql.0.into()).0) / one;
    real(content.items.get(item).value.0) * by * f64::from(core.sell_ratio.0) / one
}

/// The same, on average from the lowest to the highest quality.
fn sale_between(content: &Content, item: ItemId, (low, high): (Ql, Ql)) -> f64 {
    let at = |ql| sale(content, item, ql);
    (at(low) + 4.0 * at(Ql(u32::midpoint(low.0, high.0))) + at(high)) / 6.0
}

/// How many of each row a draw of `table` gives on average.
fn drawn(table: &LootDef) -> impl Iterator<Item = (&LootRow, f64)> {
    let all: u32 = table.nothing + table.entries.iter().map(|r| r.weight).sum::<u32>();
    let each = f64::from(table.rolls) / f64::from(all.max(1));
    let rows = table.entries.iter();
    let rows = rows.map(move |r| (r, middle(r.count) * each * f64::from(r.weight)));
    let always = table.always.iter().map(|r| (r, middle(r.count)));
    always.chain(rows)
}

/// The highest level of a skill `def` asks for.
fn opens(def: &ActionDef) -> u32 {
    let levels = def.requires.iter().map(|r| match r {
        Req::Skill(_, level) => level.0 / Pts::SCALE,
        _ => 0,
    });
    levels.max().unwrap_or(0)
}

/// A character of `level` with all it could have made and built by then.
fn world(content: &Arc<Content>, level: u32) -> Sim {
    let mut opened: BTreeMap<ItemId, u32> = BTreeMap::new();
    let made = content.actions.iter();
    let made = made.flat_map(|(_, d)| d.gives(content).map(|i| (i, opens(d))));
    let sold = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
    let sold = sold.filter_map(|offer| match offer.give {
        Give::Item { item, .. } => Some((item, 1)),
        _ => None,
    });
    for (item, at) in made.chain(sold) {
        let least = opened.entry(item).or_insert(at);
        *least = at.min(*least);
    }
    let mut sim = Sim::new(content.clone(), 7);
    let world = &mut sim.world;
    world.skills.fill(Pts::points(level));
    for points in &mut world.chars {
        points.0 += Pts::points(level / 4).0;
    }
    world.bank.slots = u16::MAX;
    let ql = Ql(level.clamp(5, 95) * Ql::SCALE);
    for (id, _) in content.projects.iter() {
        let builds = content.actions.iter().map(|(_, d)| d);
        let builds = builds.filter(|d| d.project == Some(id)).map(opens);
        if builds.min().is_some_and(|at| at <= level) {
            world.projects.built.insert(id, ql);
        }
    }
    for (item, def) in content.items.iter() {
        if opened.get(&item).is_some_and(|&at| at <= level) {
            let count = if def.stack { 5_000 } else { 4 };
            world.grant(content, item, count, ql);
        }
    }
    for (id, def) in content.actions.iter().filter(|(_, d)| d.vein.is_some()) {
        world.veins.found.insert(id, 5);
        if opens(def) <= level {
            let cap = def.source_cap.unwrap_or(CAP_MOST);
            let (left, size) = (9_000, 9_000);
            world.veins.open.insert(
                id,
                Vein {
                    cap,
                    left,
                    size,
                    pure: false,
                },
            );
        }
    }
    sim
}

/// An attempt of an action, on average.
struct Row {
    action: ActionId,
    /// Of its own work.
    hours: f64,
    gives: Vec<(ItemId, f64)>,
    /// What it brings, with its share of a treasure casket.
    brings: f64,
    uses: Vec<Uses>,
}

/// How many an attempt uses of any one of these.
type Uses = (Vec<ItemId>, f64);

fn casket(content: &Content, id: CasketId) -> f64 {
    let def = content.caskets.get(id);
    let q50 = (Ql(50 * Ql::SCALE), Ql(50 * Ql::SCALE));
    let things = drawn(content.loot.get(def.loot))
        .map(|(row, n)| n * sale_between(content, row.item, row.ql.unwrap_or(q50)));
    f64::midpoint(real(def.coins.0.0), real(def.coins.1.0)) + things.sum::<f64>()
}

/// The hours at the rock face that go into each load of the vein `def` works.
fn finding(sim: &Sim, def: &ActionDef, tool: Ql, level: u32) -> f64 {
    let content = &sim.content;
    let Some(vein) = &def.vein else { return 0.0 };
    let face = &content.actions.get(vein.of).face;
    let (Ok(plan), Some(face)) = (sim.plan(vein.of, None), face) else {
        return 0.0;
    };
    let help = 200.0 + 6.0 * f64::from(level) + f64::from(tool.0) / f64::from(Ql::SCALE);
    let found = odds(face.chance) * help * f64::from(vein.ease) / 20_000.0;
    let tries = odds(plan.chance) * found.clamp(1e-6, 1.0);
    f64::from(plan.steps) / HOUR / tries / middle(vein.size)
}

fn row(sim: &Sim, action: ActionId, def: &ActionDef, level: u32) -> Option<Row> {
    use ActionKind as K;
    let content = &sim.content;
    let work = matches!(def.kind, K::Gather | K::Make | K::Butcher | K::Burn);
    let apart = def.herd.is_some() || def.tree.is_some() || def.id.starts_with("work_");
    if !work || apart || opens(def) > level {
        return None;
    }
    let plan = sim.plan(action, None).ok()?;
    let burns = def.kind == K::Burn;
    let hits = if def.never_fails || burns {
        1.0
    } else {
        odds(plan.chance)
    };
    let own = if burns {
        0.0
    } else {
        f64::from(plan.steps) / HOUR
    };
    let n = hits * (1.0 + odds(plan.double));
    let outputs = def.outputs.iter();
    let outputs = outputs.map(|o| (o.item, n * middle(o.count) * odds(o.chance), plan.ql));
    let extra = def.extra.into_iter();
    let extra = extra.flat_map(|table| drawn(content.loot.get(table)));
    let extra = extra.map(|(row, each)| (row.item, n * each, row.ql.unwrap_or(plan.ql)));
    // A trail's ordinary hides, spread over its signs; a prime one counts as what it makes.
    let end = def.trail.into_iter();
    let end = end.filter(|(_, item, _)| !rules::rarity::sure::is_sure(content, *item));
    let end = end.map(|(signs, item, n)| {
        let each = f64::from(n) / f64::from(signs);
        (item, hits * each, plan.ql)
    });
    let gives: Vec<_> = outputs.chain(extra).chain(end).collect();
    let goods = gives
        .iter()
        .map(|&(i, n, ql)| n * sale_between(content, i, ql));
    let found = caskets::from_work(content, def).map_or(0.0, |id| {
        hits * odds(caskets::chance(content, id, plan.steps)) * casket(content, id)
    });
    let missed = f64::from(def.fail_consumes.0) / f64::from(Mult::SCALE);
    let share = hits * (1.0 - odds(plan.refund)) + (1.0 - hits) * missed;
    let inputs = def.inputs.iter().filter(|_| !plan.without);
    let uses = inputs.map(|input| match input {
        Input::Item { item, count, .. } => (vec![*item], f64::from(*count) * share),
        Input::Tag { tag, count, .. } => {
            let fits = content.items_with_tag.get(tag).into_iter().flatten();
            // What is only used when asked for sets no price.
            let fits = fits.filter(|i| !content.items.get(**i).asked.contains(tag));
            (fits.copied().collect(), f64::from(*count) * share)
        }
    });
    Some(Row {
        action,
        hours: own + finding(sim, def, plan.tool_ql, level) * hits,
        brings: goods.sum::<f64>() + found,
        uses: uses.collect(),
        gives: gives.into_iter().map(|(i, n, _)| (i, n)).collect(),
    })
}

/// What one of an item costs: hours of work and money.
#[derive(Clone, Copy)]
struct Cost {
    hours: f64,
    money: f64,
}

impl Cost {
    /// As hours alone, with an hour's worth of about this level.
    fn all(self, hour: f64) -> f64 {
        self.hours + self.money / hour
    }
}

/// The seconds a kill takes at `level`.
fn kill(level: u32) -> f64 {
    let after = KILL.iter().position(|&(l, _)| level <= l);
    match after {
        Some(0) => KILL[0].1,
        None => KILL[KILL.len() - 1].1,
        Some(n) => {
            let (low, high) = (KILL[n - 1], KILL[n]);
            low.1 + (high.1 - low.1) * f64::from(level - low.0) / f64::from(high.0 - low.0)
        }
    }
}

/// What an attempt of `hours` costs with all it `uses`; none while nothing gives one of them.
fn cost(hours: f64, uses: &[Uses], of: &BTreeMap<ItemId, Cost>, hour: f64) -> Option<Cost> {
    let mut whole = Cost { hours, money: 0.0 };
    for (any, n) in uses {
        let known = any.iter().filter_map(|i| of.get(i));
        let least = known.min_by(|a, b| a.all(hour).total_cmp(&b.all(hour)))?;
        whole.hours += least.hours * n;
        whole.money += least.money * n;
    }
    Some(whole)
}

/// The least each item costs at `level`. What only a great beast, or a foe of a later place,
/// leaves has no cost: nobody works it all day.
fn costs(sim: &Sim, rows: &[Row], level: u32, hour: f64) -> BTreeMap<ItemId, Cost> {
    let content = &sim.content;
    let mut of = BTreeMap::new();
    for (_, shop) in content.shops.iter() {
        for offer in &shop.offers {
            if let Give::Item { item, .. } = offer.give
                && offer.requires.iter().all(|r| sim.met(r))
            {
                let money = real(offer.price.0);
                of.insert(item, Cost { hours: 0.0, money });
            }
        }
    }
    let open = content.areas.iter().map(|(_, area)| area);
    let open = open.filter(|area| area.level() <= Pts::points(level));
    let foes: BTreeSet<_> = open.flat_map(|a| a.foes.iter().map(|f| f.0)).collect();
    let made: BTreeSet<ItemId> = rows.iter().flat_map(|r| &r.gives).map(|g| g.0).collect();
    let ql = Ql(level * Ql::SCALE);
    for foe in foes {
        let creature = content.creatures.get(foe);
        for (row, _) in drawn(content.loot.get(creature.loot)) {
            if made.contains(&row.item) {
                continue;
            }
            let corpse = content.items.get(row.item).id.starts_with("corpse_");
            let (hours, money) = if corpse {
                (kill(level) / 3_600.0, 0.0)
            } else {
                (0.0, sale(content, row.item, ql))
            };
            of.entry(row.item).or_insert(Cost { hours, money });
        }
    }
    // Of several things made at once, each takes its share by worth.
    let share = |item| sale(content, item, Ql(50 * Ql::SCALE)).max(0.01);
    for _ in 0..30 {
        for row in rows {
            let Some(whole) = cost(row.hours, &row.uses, &of, hour) else {
                continue;
            };
            let worth: f64 = row.gives.iter().map(|&(i, n)| share(i) * n).sum();
            for &(item, _) in row.gives.iter().filter(|g| g.1 > 0.0) {
                let part = share(item) / worth;
                let one = Cost {
                    hours: whole.hours * part,
                    money: whole.money * part,
                };
                let least = of.entry(item).or_insert(one);
                if one.all(hour) < least.all(hour) {
                    *least = one;
                }
            }
        }
    }
    of
}

/// A level's character, all it can do, and what each thing costs it.
struct Worked {
    sim: Sim,
    rows: Vec<Row>,
    of: BTreeMap<ItemId, Cost>,
    /// About what an hour is worth, to weigh money against time.
    hour: f64,
}

fn worked(content: &Arc<Content>, level: u32) -> Worked {
    let sim = world(content, level);
    let actions = content.actions.iter();
    let rows: Vec<Row> = actions
        .filter_map(|(id, def)| row(&sim, id, def, level))
        .collect();
    let hour = 300.0 * (f64::from(level) / 20.0).max(0.3).powf(1.9);
    let of = costs(&sim, &rows, level, hour);
    Worked {
        sim,
        rows,
        of,
        hour,
    }
}

/// The best action of each skill at `level`.
pub fn measure(content: &Arc<Content>, level: u32) -> Ranking {
    let at = worked(content, level);
    let sure: BTreeMap<_, _> = sure::dearest(&at, level, 1.0).into_iter().collect();
    let mut all = Vec::new();
    for row in &at.rows {
        let def = content.actions.get(row.action);
        if matches!(def.kind, ActionKind::Burn | ActionKind::Butcher) {
            continue;
        }
        let Some(cost) = cost(row.hours, &row.uses, &at.of, at.hour) else {
            continue;
        };
        let mut copper = (row.brings - cost.money) / cost.hours.max(1e-9) / 100.0;
        if let Some((_, leaves, _)) = def.trail
            && let Some(made) = sure.get(&leaves)
            && let Some(wait) = sure::trail(&at.sim, row.action)
        {
            copper += made.hour * made.wait / wait;
        }
        if copper > 0.0 {
            all.push(Earner {
                skill: content.skills.get(def.skill).id.clone(),
                action: def.id.clone(),
                copper,
                gathers: def.kind == ActionKind::Gather,
            });
        }
    }
    all.sort_by(|a, b| b.copper.total_cmp(&a.copper));
    let gathering = all.iter().find(|e| e.gathers).cloned();
    let mut best = all.clone();
    let mut seen = BTreeSet::new();
    best.retain(|e| seen.insert(e.skill.clone()));
    Ranking {
        level,
        best,
        gathering,
        all,
    }
}

pub fn levels(content: &Arc<Content>, limits: &Limits) -> Vec<Ranking> {
    let levels = limits.levels.iter();
    levels.map(|&level| measure(content, level)).collect()
}

/// Every great beast, with what it leaves at the quality of its level.
pub fn beasts(content: &Arc<Content>) -> Vec<Beast> {
    let areas = content.areas.iter();
    let all = areas.flat_map(|(_, area)| &area.beasts);
    all.map(|&(id, at)| {
        let def = content.creatures.get(id);
        let level = at.0 / Pts::SCALE;
        let ql = Ql(level * Ql::SCALE);
        let loot = drawn(content.loot.get(def.loot)).map(|(r, n)| n * sale(content, r.item, ql));
        Beast {
            id: def.id.clone(),
            level,
            prize: real(def.prize.0),
            loot: loot.sum::<f64>() / 100.0,
            hour: measure(content, level)
                .best
                .first()
                .map_or(0.0, |e| e.copper),
        }
    })
    .collect()
}

/// What passes a limit, in words that say what to change.
pub fn faults(limits: &Limits, levels: &[Ranking], beasts: &[Beast]) -> Vec<String> {
    let mut out = Vec::new();
    for at in levels {
        let level = at.level;
        let mut hold = |above: (&str, &Earner), below: (&str, &Earner), most: f64| {
            let ratio = above.1.copper / below.1.copper;
            if ratio > most {
                out.push(format!(
                    "level {level}: {} of {} ({}, {:.1}c an hour) earns {ratio:.2} times {} of {} \
                     ({}, {:.1}c an hour); at most {most:.2}. Make the first cheaper or slower, or \
                     the second dearer or quicker.",
                    above.1.action,
                    above.1.skill,
                    above.0,
                    above.1.copper,
                    below.1.action,
                    below.1.skill,
                    below.0,
                    below.1.copper,
                ));
            }
        };
        let steps = [
            (0, 1, "second", limits.first_to_second),
            (1, 2, "third", limits.second_to_third),
            (0, 4, "fifth", limits.first_to_fifth),
            (0, 9, "tenth", limits.first_to_tenth),
        ];
        for (above, below, place, most) in steps {
            if let (Some(a), Some(b)) = (at.best.get(above), at.best.get(below)) {
                let name = if above == 0 { "the best" } else { "the second" };
                hold((name, a), (place, b), most);
            }
        }
        let Some(first) = at.best.first() else {
            continue;
        };
        if let Some(gathering) = &at.gathering {
            let below = ("the best gathering", gathering);
            hold(("the best", first), below, limits.first_to_gathering);
        }
        for last in &at.best {
            let mut low = limits.low.iter();
            if !low.any(|l| {
                l.skill == last.skill && level >= l.from && l.until.is_none_or(|end| level < end)
            }) {
                let below = ("the best its skill has", last);
                hold(("the best", first), below, limits.first_to_any);
            }
        }
    }
    for beast in beasts {
        let hours = (beast.prize + beast.loot) / beast.hour;
        let (least, most) = limits.beast;
        if hours < least || hours > most {
            out.push(format!(
                "level {}: the great beast {} pays {:.0}c ({:.0}c prize, {:.0}c loot), {hours:.2} \
                 hours of the best work ({:.0}c an hour); from {least:.1} to {most:.1}. Change \
                 the worth of its trophy.",
                beast.level,
                beast.id,
                beast.prize + beast.loot,
                beast.prize,
                beast.loot,
                beast.hour,
            ));
        }
    }
    out
}

/// The whole of it as text, at `levels` or, of none, at those of the rule.
pub fn report(content: &Arc<Content>, only: Vec<u32>) -> String {
    let mut limits = limits();
    if !only.is_empty() {
        limits.levels = only;
    }
    let levels = levels(content, &limits);
    let beasts = beasts(content);
    let mut out = vec!["Copper an hour from scratch, the best action of each skill.".to_owned()];
    for at in &levels {
        let ratio = |a: usize, b: usize| {
            let both = at.best.get(a).zip(at.best.get(b));
            both.map_or(0.0, |(a, b)| a.copper / b.copper)
        };
        let gathering = at.gathering.as_ref().zip(at.best.first());
        out.push(format!(
            "\nLevel {}: 1st/2nd {:.2}, 2nd/3rd {:.2}, 1st/5th {:.2}, 1st/10th {:.2}, 1st/gathering {:.2}",
            at.level,
            ratio(0, 1),
            ratio(1, 2),
            ratio(0, 4),
            ratio(0, 9),
            gathering.map_or(0.0, |(g, first)| first.copper / g.copper),
        ));
        for (n, e) in at.best.iter().enumerate() {
            let place = n + 1;
            out.push(format!(
                "{place:>3} {:<16} {:<34} {:>8.1}c",
                e.skill, e.action, e.copper
            ));
        }
    }
    out.push("\nGreat beasts, in hours of the best work of their level.".to_owned());
    for b in &beasts {
        out.push(format!(
            "{:>3} {:<20} prize {:>5.0}c, loot {:>5.0}c, an hour {:>5.0}c: {:.2}, loot alone {:.2}",
            b.level,
            b.id,
            b.prize,
            b.loot,
            b.hour,
            (b.prize + b.loot) / b.hour,
            b.loot / b.hour,
        ));
    }
    out.push("\nMay earn less than the rest:".to_owned());
    let low = limits.low.iter();
    out.extend(low.map(|l| {
        let until = l.until.map_or(String::new(), |end| format!(" to {end}"));
        format!("{} from level {}{until}: {}", l.skill, l.from, l.why)
    }));
    let uses = sure::uses(content, &limits);
    out.push("\nSure materials: the hours for one, and its dearest use.".to_owned());
    out.extend(sure::lines(&uses));
    let mut faults = faults(&limits, &levels, &beasts);
    faults.extend(sure::faults(&limits, &uses));
    out.push(format!("\n{} past a limit", faults.len()));
    out.extend(faults);
    out.join("\n")
}
