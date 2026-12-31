//! What upgrading a station comes to with the game's own content (ticket 0746): every
//! station that is built can be upgraded, a step costs less than building it again, the
//! best a grade gets costs about its own material once more, and the next grade stays
//! better. And how the work goes: a pass, a save, what ends it, and what can't be upgraded.

use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, Input, Req};
use rules::ids::ProjectId;
use rules::improve::{self, Forecast, Stuff};
use rules::mods::Op;
use rules::save::{SaveMeta, from_text, to_text};
use rules::state::Activity;
use rules::state::{Rarity, Until};
use rules::units::{Chance, Ql};
use rules::{ActionId, Command, Content, Event, ItemId, Pts, Refusal, Sim, StopReason, projects};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};

fn content() -> Arc<Content> {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The grades that are built, each with the actions that build and upgrade it.
fn grades(content: &Content) -> Vec<(ProjectId, ActionId, ActionId)> {
    let builds = content.actions.iter();
    let builds = builds.filter_map(|(build, def)| Some((def.project?, build)));
    let stations = builds.filter(|(p, _)| content.projects.get(*p).station.is_some());
    let all = stations.map(|(p, build)| {
        let id = &content.projects.get(p).id;
        let up = improve::action_of(content, p);
        (
            p,
            build,
            up.unwrap_or_else(|| panic!("{id} can't be upgraded")),
        )
    });
    all.collect()
}

/// A mason of `skill` with tools and any amount of what `p` takes, all of quality `goods`.
fn mason(content: &Arc<Content>, p: ProjectId, skill: u32, goods: u32) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    let (masonry, _) = there(content.skills.find("masonry"));
    sim.world.skills[usize::from(masonry.0)] = Pts::points(skill);
    // What a first station asks of another skill.
    for (_, build, _) in grades(content) {
        for req in &content.actions.get(build).requires {
            if let Req::Skill(id, level) = req {
                let own = &mut sim.world.skills[usize::from(id.0)];
                *own = if *id == masonry {
                    *own
                } else {
                    (*own).max(*level)
                };
            }
        }
    }
    sim.world.bank.slots = 900;
    for held in sim.world.bank.instances.values_mut() {
        (held.ql, held.best) = (ql(goods), ql(goods));
    }
    for id in ["stone_chisel", "hammer"] {
        let (item, _) = there(content.items.find(id));
        sim.world.grant(content, item, 1, ql(goods));
    }
    for part in &content.projects.get(p).parts {
        for input in &part.inputs {
            let item = first_of(content, input);
            sim.world.bank.put(item, Rarity::Common, 900_000, ql(goods));
        }
    }
    sim
}

fn first_of(content: &Content, input: &Input) -> ItemId {
    match input {
        Input::Item { item, .. } => *item,
        Input::Tag { tag, .. } => *there(content.items_with_tag[tag].first()),
    }
}

/// What a grade comes to for a mason of some skill, with materials and tools about as good.
#[derive(Debug)]
struct Row {
    /// The quality it is built at, on average.
    built: Ql,
    /// The time to build it, in steps, and the units of its main material.
    build: (u64, u64),
    /// Upgrading it from the quality asked to the one asked, or to the best.
    up: Forecast,
    /// The units of its main material that takes.
    units: u64,
    /// The skill an hour of building and of upgrading teaches.
    taught: (u64, u64),
}

/// The Masonry `build` asks for.
fn level_of(build: &ActionDef) -> u32 {
    let needs = build.requires.iter().map(|req| match req {
        Req::Skill(id, level) if *id == build.skill => level.0 / Pts::points(1).0,
        _ => 0,
    });
    needs.max().unwrap_or(0).max(1)
}

/// What upgrading `p` by `up` to `to`, or to the best there is, comes to for this very
/// skill: pass by pass, what one teaches forgotten before the next.
fn at_this_skill(sim: &Sim, (p, up): (ProjectId, ActionId), to: Option<Ql>) -> Forecast {
    let mut sim = sim.clone();
    let limit = improve::limit(&sim.content, &sim.world, up);
    let goal = to.unwrap_or(limit).min(limit);
    let one = Until::Count(u32::try_from(improve::steps(&sim, up, None).len()).unwrap_or(1));
    let mut all = Forecast {
        reaches: sim.world.projects.built[&p],
        ..Forecast::default()
    };
    while all.reaches < goal {
        let pass = there(improve::forecast(&sim, up, None, one));
        assert!(pass.reaches > all.reaches && pass.runs_out.is_none());
        sim.world.projects.built.insert(p, pass.reaches);
        all.reaches = pass.reaches;
        all.passes += pass.passes;
        all.steps += pass.steps;
        for (what, n) in pass.uses {
            match all.uses.iter_mut().find(|(own, _)| *own == what) {
                Some((_, units)) => *units += n,
                None => all.uses.push((what, n)),
            }
        }
    }
    all
}

/// What `p` comes to at `skill`, upgraded from `from`, or from what it is built at there,
/// to `to`, or to the best there is.
fn row(
    content: &Arc<Content>,
    (p, build, up): (ProjectId, ActionId, ActionId),
    skill: u32,
    (from, to): (Option<Ql>, Option<Ql>),
) -> Row {
    let mut sim = mason(content, p, skill, skill.clamp(10, 95));
    let def = content.projects.get(p);
    let plan = there(sim.plan(build, None).ok());
    assert!(plan.missing.is_empty(), "{}: {:?}", def.id, plan.missing);
    let main = there(def.parts.first().and_then(|p| p.inputs.first()));
    let (Input::Item { count, .. } | Input::Tag { count, .. }) = *main;
    let pieces = u64::from(def.pieces());
    // A miss costs its time.
    let time = pieces * u64::from(plan.steps) * u64::from(Chance::ONE.0);
    let laid = Ql(u32::midpoint(plan.ql.0.0, plan.ql.1.0));
    sim.world.projects.built.insert(p, from.unwrap_or(laid));
    let steps = improve::steps(&sim, up, None);
    let far = at_this_skill(&sim, (p, up), to);
    let whole: u64 = steps.iter().map(|p| u64::from(p.steps)).sum();
    let taught = steps
        .iter()
        .map(|p| u64::from(p.gain_per_hour.0) * u64::from(p.steps));
    let used = far.uses.iter().map(|&(what, n)| {
        assert_eq!(what, Stuff::Item(first_of(content, main)), "{}", def.id);
        n
    });
    Row {
        built: laid,
        build: (
            time / u64::from(plan.chance.0).max(1),
            pieces * u64::from(count),
        ),
        units: used.sum(),
        up: far.clone(),
        taught: (
            plan.gain_per_hour.0.into(),
            taught.sum::<u64>() / whole.max(1),
        ),
    }
}

/// `docs/design/stations.md` §2 has the forges' rows of the table a failure shows.
#[test]
fn the_best_of_a_grade_costs_about_what_building_it_does() {
    let content = content();
    let all = grades(&content);
    assert_ne!(all.len(), 0);
    let minutes = |steps: u64| steps / 3_600;
    let mut table = String::new();
    for grade in all {
        let id = &content.projects.get(grade.0).id;
        let level = level_of(content.actions.get(grade.1));
        let later = (level + 20).min(100);
        let [first, second] = [level, later].map(|skill| {
            let r = row(&content, grade, skill, (None, None));
            let line = format!(
                "\n{id} at {skill}: quality {} to {}, {} against {} units, {} against {} minutes, \
                 skill an hour {} against {}",
                r.built.0 / Ql::SCALE,
                r.up.reaches.0 / Ql::SCALE,
                r.units,
                r.build.1,
                minutes(r.up.steps),
                minutes(r.build.0),
                r.taught.1,
                r.taught.0,
            );
            table.push_str(&line);
            r
        });
        // As good as it would be built again now: for less.
        let same = row(
            &content,
            grade,
            later,
            (Some(first.built), Some(second.built)),
        );
        let line = format!(
            "; to what it is built at then: {} units, {} minutes",
            same.units,
            minutes(same.up.steps)
        );
        table.push_str(&line);
        assert!(same.units * 10 <= same.build.1 * 8, "{id}: {table}");
        // To the best: about what building it takes, and a few times that much later.
        assert!(first.units * 2 >= first.build.1, "{id}: {table}");
        assert!(first.units <= first.build.1 * 5 / 2, "{id}: {table}");
        assert!(second.units <= second.build.1 * 4, "{id}: {table}");
        assert!(first.taught.1 <= first.taught.0 * 5 / 4, "{id}: {table}");
        assert!(first.taught.1 * 5 >= first.taught.0 * 2, "{id}: {table}");
    }
}

/// How much `p` helps with at quality `ql`: each of its effects, whatever its sign.
fn helps(content: &Content, p: ProjectId, ql: Ql) -> Vec<i64> {
    let def = content.projects.get(p);
    let station = there(def.station.as_ref());
    let own = station.helps.iter().chain(&def.mods);
    let size = |op: &Op| match *op {
        Op::Add(n) => n.abs(),
        Op::Pct(n) => i64::from(n).abs(),
        Op::Block => 0,
    };
    own.map(|m| size(&m.op) * projects::station_times(ql))
        .collect()
}

#[test]
fn the_next_grade_stays_better_than_the_best_of_this_one() {
    let content = content();
    let all = grades(&content);
    let of = |p: ProjectId| there(content.projects.get(p).station.as_ref());
    for &grade in &all {
        let next = |&&(p, ..): &&(ProjectId, ActionId, ActionId)| {
            of(p).of == of(grade.0).of && of(p).grade == of(grade.0).grade + 1
        };
        let Some(&next) = all.iter().find(next) else {
            continue;
        };
        for skill in level_of(content.actions.get(next.1))..=100 {
            let best = row(&content, grade, skill, (None, None));
            let built = row(&content, next, skill, (None, None)).built;
            let limit = helps(&content, grade.0, best.up.reaches);
            for (own, better) in limit.iter().zip(helps(&content, next.0, built)) {
                let id = &content.projects.get(grade.0).id;
                assert!(*own <= better, "{id} at {skill}: {own}, {better}");
            }
        }
    }
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

/// A mason with the stone forge at quality 20 and `units` of its material, who is set to
/// upgrade it `until` then after some gathering; with the grade and its upgrade.
fn at_the_forge(units: u64, until: Until) -> (Sim, ProjectId, ActionId) {
    let content = content();
    let (forge, _) = there(content.projects.find("forge_2"));
    let grade = grades(&content).into_iter().find(|(p, ..)| *p == forge);
    let (_, _, action) = there(grade);
    let mut sim = mason(&content, forge, 40, 40);
    sim.world.projects.built.insert(forge, ql(20));
    let item = first_of(&content, &content.actions.get(action).inputs[0]);
    sim.world.bank.stacks.retain(|key, _| key.item != item);
    if units > 0 {
        sim.world.bank.put(item, Rarity::Common, units, ql(40));
    }
    let (fell, _) = there(content.actions.find("fell_birch"));
    for (action, until) in [(fell, Until::Forever), (action, until)] {
        let started = sim.apply(&Command::Start {
            action,
            target: None,
            until,
        });
        done(started);
    }
    (sim, forge, action)
}

fn each(sim: &Sim, action: ActionId) -> u64 {
    match sim.content.actions.get(action).inputs[0] {
        Input::Item { count, .. } | Input::Tag { count, .. } => count.into(),
    }
}

/// Goes on to the end of the attempt under way.
fn attempt(sim: &mut Sim) -> Vec<Event> {
    let Activity::Working(work) = &sim.world.activity else {
        panic!("not working");
    };
    let steps = work.timer.remaining();
    done(sim.apply(&Command::Advance { steps }))
}

#[test]
fn a_pass_raises_a_station_once_at_its_end_and_waits_in_a_save() {
    let (mut sim, forge, action) = at_the_forge(1_000, Until::Forever);
    let of = improve::steps(&sim, action, None).len();
    assert_eq!(of, 5);
    let used = |sim: &Sim| {
        let item = first_of(&sim.content, &sim.content.actions.get(action).inputs[0]);
        1_000
            - sim
                .world
                .bank
                .stacks_of(item)
                .map(|(_, s)| s.count)
                .sum::<u64>()
    };
    for step in 1..of {
        attempt(&mut sim);
        assert_eq!(sim.world.projects.built[&forge], ql(20));
        assert_eq!(usize::from(sim.world.projects.passes[&forge].at), step);
        // The forge stands and works meanwhile.
        let stands = projects::grade(&sim.content, &sim.world, forge_of(&sim, forge));
        assert_eq!(stands.map(|(p, _)| p), Some(forge));
        let made = Made::new("t", ContentHash(0));
        let text = to_text(&sim, &made, &SaveMeta::default());
        let (back, ..) = done(from_text(sim.content.clone(), &text));
        assert_eq!(back.world.projects, sim.world.projects);
        assert_eq!(back.world.activity, sim.world.activity);
    }
    attempt(&mut sim);
    assert!(sim.world.projects.built[&forge] > ql(20));
    assert!(sim.world.projects.passes.is_empty());
    assert_eq!(used(&sim), each(&sim, action));
}

fn forge_of(sim: &Sim, p: ProjectId) -> ProjectId {
    there(sim.content.projects.get(p).station.as_ref()).of
}

/// Enough of any material for a pass.
const PER_PASS: u64 = 4;

#[test]
fn out_of_material_or_at_its_aim_it_goes_back_to_gathering_live_and_away() {
    for (passes, until) in [(3, Until::Forever), (900, Until::QlAtLeast(ql(25)))] {
        let units = passes * PER_PASS;
        let (sim, forge, action) = at_the_forge(units, until);
        let mut live = sim.clone();
        let mut gone = sim;
        let steps = 3_600 * 60;
        let events = done(live.apply(&Command::Advance { steps }));
        let why = events.iter().find_map(|e| match e {
            Event::Stopped { why } => Some(why.clone()),
            _ => None,
        });
        let item = first_of(&live.content, &live.content.actions.get(action).inputs[0]);
        let wanted = match until {
            Until::Forever => StopReason::OutOfInputs(item),
            _ => StopReason::UntilMet,
        };
        let fell = live.content.actions.find("fell_birch").map(|(id, _)| id);
        assert_eq!(live.world.activity.action(), fell, "{why:?}");
        assert!(live.world.projects.built[&forge] > ql(20));
        done(gone.apply(&Command::Away { seconds: 3_600 }));
        let over = done(gone.apply(&Command::CatchUp { steps }));
        let Some(Event::AwayOver(report)) = over.last() else {
            panic!("{over:?}");
        };
        let raised = report.raised[&forge];
        assert_eq!(raised, (ql(20), live.world.projects.built[&forge]));
        assert_eq!(report.went_back.first().map(|b| &b.why), Some(&wanted));
        assert_eq!(gone.world.projects, live.world.projects);
    }
}

#[test]
fn what_has_no_quality_or_is_under_a_better_grade_is_refused() {
    let (mut sim, forge, action) = at_the_forge(1_000, Until::Forever);
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    attempt(&mut sim);
    let content = sim.content.clone();
    sim.world.projects.built.clear();
    let refused = sim.apply(&start).err();
    assert_eq!(refused, Some(Refusal::NoStation(forge)));
    // Those given at the start have no action at all.
    for &given in &content.tuning.start.stations {
        assert_eq!(improve::action_of(&content, given), None);
    }
    let better = grades(&content).into_iter().find(|&(p, ..)| {
        let of = |p| there(content.projects.get(p).station.as_ref());
        of(p).of == of(forge).of && of(p).grade > of(forge).grade
    });
    if let Some((better, ..)) = better {
        for p in [forge, better] {
            sim.world.projects.built.insert(p, ql(20));
        }
        let refused = sim.apply(&start).err();
        let why = Refusal::Rule(projects::REFUSED_BETTER_STANDS);
        assert_eq!(refused, Some(why));
    }
}
