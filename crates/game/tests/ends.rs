//! When work stops, told ahead (ticket 0708), beside the same work done, over the
//! game's own content: every recipe, load, building and road that uses something up.

#![expect(clippy::print_stdout, reason = "`--nocapture` shows how near it comes")]

use std::sync::Arc;

use rules::content::kinds::action::{ActionKind, Input, Req};
use rules::event::StopReason;
use rules::state::{Activity, Until};
use rules::work::ends::{ends, ends_now};
use rules::{ActionId, Command, Content, Event, ItemId, Pts, Ql, Sim};
use shuyi::core::TurnRules;

/// The seeds each piece of work is done with.
const SEEDS: u64 = 4;

fn content() -> Arc<Content> {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.game.own.clone()
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// Some of `item`, single things too.
fn give(sim: &mut Sim, item: ItemId, n: u64, at: Ql) {
    let content = Arc::clone(&sim.content);
    sim.world
        .grant(&content, item, u32::try_from(n).unwrap_or(u32::MAX), at);
}

/// A player `over` the level `action` opens at, with a tool of each kind, all that
/// stands before it, and what `times` attempts of it take; `None` where that isn't
/// enough to begin.
fn ready(content: &Arc<Content>, action: ActionId, over: u32, times: u64) -> Option<Sim> {
    let mut sim = Sim::new(Arc::clone(content), 5);
    let def = content.actions.get(action);
    sim.world.bank.slots = 400;
    for skill in &mut sim.world.skills {
        *skill = Pts::points(3);
    }
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, at) => Some((*skill, *at)),
        _ => None,
    });
    let level = own.clone().map(|(_, at)| at.0 / Pts::SCALE).max();
    let level = (level.unwrap_or(0) + over).clamp(1, 99);
    for skill in own.map(|(skill, _)| skill).chain([def.skill]) {
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    }
    for (id, project) in content.projects.iter() {
        let own = def
            .project
            .and_then(|p| content.projects.get(p).station.as_ref());
        let same = own.zip(project.station.as_ref());
        let before = same.is_none_or(|(own, its)| own.of != its.of || its.grade < own.grade);
        if before && Some(id) != def.project {
            sim.world.projects.built.insert(id, ql(50));
        }
    }
    let mut kinds = std::collections::BTreeSet::new();
    for (item, tool) in content.items.iter() {
        if let Some(tool) = &tool.tool
            && !tool_less(content, item)
            && kinds.insert(tool.kind)
        {
            give(&mut sim, item, 1, ql(30));
        }
    }
    if def.hidden {
        sim.world.kitchen.learned.insert(action);
    }
    let parts = def.project.map(|p| &content.projects.get(p).parts);
    let parts = parts.into_iter().flatten().flat_map(|p| &p.inputs);
    for input in def.inputs.iter().chain(parts) {
        let (item, count) = match input {
            Input::Item { item, count, .. } => (*item, *count),
            Input::Tag { tag, count, .. } => {
                let of = content.items_with_tag.get(tag)?;
                let stacks = of.iter().filter(|&&i| content.items.get(i).stack);
                (*stacks.min().or_else(|| of.iter().min())?, *count)
            }
        };
        let n = u64::from(count) * times;
        let stack = content.items.get(item).stack;
        give(
            &mut sim,
            item,
            if stack { n } else { n.clamp(1, 60) },
            ql(40),
        );
    }
    Some(sim)
}

/// A rare or basic tool, which stands for none here.
fn tool_less(content: &Content, item: ItemId) -> bool {
    content.items.get(item).value.0 == 0
}

/// How long `sim` works from now, and how many attempts that is.
fn played(mut sim: Sim, most: u64) -> Option<(u64, u64)> {
    let before = sim.world.stats.completions;
    let from = sim.world.now;
    let step = u32::try_from((most / 150).clamp(1, 36_000)).unwrap_or(1);
    let mut took = None;
    while sim.world.now.0 - from.0 < most * 4 + 600 {
        let events = sim.apply(&Command::Advance { steps: step }).ok()?;
        let over = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
        if over || !matches!(sim.world.activity, Activity::Working(_)) {
            took = Some(sim.world.now.0 - from.0);
            break;
        }
    }
    Some((took?, sim.world.stats.completions - before))
}

/// How far `says` is from `took`, in thousandths of it.
fn off(says: u64, took: u64) -> i64 {
    let (says, took) = (
        i64::try_from(says).unwrap_or(0),
        i64::try_from(took.max(1)).unwrap_or(1),
    );
    (says - took) * 1_000 / took
}

/// What a check of much work came to.
#[derive(Default)]
struct Told {
    off: Vec<(i64, String)>,
}

impl Told {
    /// The middle and the ninth tenth of how far off it was, in thousandths.
    fn spread(&mut self, what: &str) -> (i64, i64) {
        self.off.sort_by_key(|(off, _)| off.abs());
        let at = |part: usize| self.off[(self.off.len() - 1) * part / 100].0.abs();
        let (mid, most) = (at(50), at(90));
        let mut signed: Vec<i64> = self.off.iter().map(|(off, _)| *off).collect();
        signed.sort_unstable();
        println!("the middle one {}", signed[signed.len() / 2]);
        println!(
            "{what}: {} pieces of work, half within {mid}, nine tenths within {most}, all within {} thousandths",
            self.off.len(),
            at(100)
        );
        for (off, name) in self.off.iter().rev().take(12) {
            println!("  {off:>6} {name}");
        }
        (mid, most)
    }
}

/// Every piece of work begun with enough for `times` attempts, told and done.
fn check(over: u32, times: u64) -> Told {
    let content = content();
    let mut told = Told::default();
    for (action, def) in content.actions.iter() {
        if def.inputs.is_empty() && def.project.is_none() || def.kind == ActionKind::Burn {
            continue;
        }
        let Some(sim) = ready(&content, action, over, times) else {
            continue;
        };
        let until = match def.project {
            Some(_) => Until::Due,
            None => Until::Forever,
        };
        let Some(says) = ends(&sim, (action, None, until), &[]) else {
            continue;
        };
        let start = Command::Start {
            action,
            target: None,
            until,
        };
        let (mut steps, mut attempts) = (0, 0);
        let mut done = 0;
        // Its own luck: the same rolls for all would lean all of it one way.
        let luck = 1_000 * (1 + u64::from(action.0));
        for seed in 0..SEEDS {
            let mut sim = sim.clone();
            sim.world.rng = Sim::new(Arc::clone(&content), luck + seed).world.rng;
            sim.apply(&start)
                .unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
            if let Some((took, all)) = played(sim, says.steps) {
                steps += took;
                attempts += all;
                done += 1;
            }
        }
        assert!(done > 0, "{}: {says:?}, and it never stopped", def.id);
        let name = format!(
            "{} {says:?}, took {} in {}",
            def.id,
            steps / done,
            attempts / done
        );
        told.off.push((off(says.steps * done, steps), name));
    }
    told
}

/// A dish not known yet is learned by one attempt, worked or not: that is what is told.
#[test]
fn a_dish_not_known_is_told_as_one_attempt() {
    let content = content();
    let mut missed = 0;
    for (action, def) in content.actions.iter() {
        if !def.hidden || def.inputs.is_empty() || def.kind == ActionKind::Burn {
            continue;
        }
        let Some(mut sim) = ready(&content, action, 0, 40) else {
            continue;
        };
        let start = Command::Start {
            action,
            target: None,
            until: Until::Due,
        };
        sim.apply(&start)
            .unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
        // As cooking what is put together leaves it: begun, and not known.
        sim.world.kitchen.learned.clear();
        let Some(says) = ends_now(&sim) else {
            panic!("{}: nothing is told", def.id);
        };
        let told = (says.attempts, &says.why);
        assert_eq!(told, (1, &StopReason::UntilMet), "{}: {says:?}", def.id);
        // It works to the last step of it, and no longer.
        let steps = u32::try_from(says.steps).unwrap_or(u32::MAX);
        for (steps, works) in [(steps - 1, true), (1, false)] {
            let events = sim.apply(&Command::Advance { steps });
            let events = events.unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
            let working = matches!(sim.world.activity, Activity::Working(_));
            assert_eq!(working, works, "{}: {says:?}", def.id);
            let miss = |e: &&Event| matches!(e, Event::Completed { success: false, .. });
            missed += events.iter().filter(miss).count();
        }
    }
    assert!(missed > 3, "{missed} dishes missed");
}

#[test]
fn what_is_told_is_what_the_work_takes() {
    for (over, times) in [(0, 150), (20, 400)] {
        let mut told = check(over, times);
        let (mid, most) = told.spread(&format!("{over} levels over, for {times}"));
        assert!(
            mid <= 15 && most <= 45,
            "half within {mid}, nine tenths within {most}"
        );
    }
}
