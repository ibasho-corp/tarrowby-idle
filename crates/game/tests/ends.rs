//! When work stops, told ahead (ticket 0708), beside the same work done, over the
//! game's own content: every recipe, load, building and road that uses something up.
//! And what goes on when it does (ticket 0741): the last gathering, after anything.

#![expect(clippy::print_stdout, reason = "`--nocapture` shows how near it comes")]

use std::sync::Arc;

use game::fmt::Fmt;
use game::pages::{source, upgrade};
use game::shell::guide;
use game::shell::intent::{ModalOpen, PageRef, page_view};
use game::shell::modal;
use game::shell::state::UiState;
use game::skin::widget;
use game::text::Text;
use game::view::{HoverRef, ModalBody, PageView};
use rules::away::cap_seconds;
use rules::combat::FightCmd;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Need, Req};
use rules::event::StopReason;
use rules::farm::FarmCmd;
use rules::grove::GroveCmd;
use rules::hunt::uniques::Here;
use rules::improve;
use rules::projects::ProjectCmd;
use rules::ranch::{Animal, RanchCmd};
use rules::roads::Laid;
use rules::state::{Activity, Rarity, Until};
use rules::veins::Vein;
use rules::work::{
    self,
    ends::{ends, ends_now, is_round, load_ends},
};
use rules::{
    ActionId, AnimalId, Coins, Command, Content, Event, InstanceId, ItemId, Pts, Ql, Refusal, Sim,
};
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
    // An upgrade is of the grade that stands, a build of the one after it.
    let raised = def.upgrades.map(|(p, _)| p);
    for (id, project) in content.projects.iter() {
        let own = def
            .project
            .or(raised)
            .and_then(|p| content.projects.get(p).station.as_ref());
        let same = own.zip(project.station.as_ref());
        let before = same.is_none_or(|(own, its)| own.of != its.of || its.grade < own.grade);
        if (before && Some(id) != def.project) || Some(id) == raised {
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

/// Whether its work goes on without what only speeds it up.
fn goes_without(sim: &Sim) -> bool {
    let doing = sim.world.activity.action();
    doing.is_some_and(|action| sim.world.activity.goes_without(action))
}

/// How long `sim` works from now, till it stops or [`goes_without`], and how many
/// attempts that is.
fn played(mut sim: Sim, most: u64) -> Option<(u64, u64)> {
    let before = sim.world.stats.completions;
    let from = sim.world.now;
    let step = u32::try_from((most / 150).clamp(1, 36_000)).unwrap_or(1);
    let mut took = None;
    while sim.world.now.0 - from.0 < most * 4 + 600 {
        let events = sim.apply(&Command::Advance { steps: step }).ok()?;
        let over = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
        let over = over || goes_without(&sim);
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
    check_in((over, times), |_| {}, 1)
}

/// The same after `change` has been made to each game, for one piece of work of `each`;
/// one that can't begin in it is passed over.
fn check_in((over, times): (u32, u64), change: fn(&mut Sim), each: u32) -> Told {
    let content = content();
    let mut told = Told::default();
    for (action, def) in content.actions.iter() {
        if def.inputs.is_empty() && def.project.is_none() || def.kind == ActionKind::Burn {
            continue;
        }
        if u32::from(action.0) % each != 0 {
            continue;
        }
        let Some(mut sim) = ready(&content, action, over, times) else {
            continue;
        };
        change(&mut sim);
        let until = match def.project {
            Some(_) => Until::Due,
            None => Until::Forever,
        };
        let start = Command::Start {
            action,
            target: None,
            until,
        };
        let Some(says) = ends(&sim, (action, None, until), &[]) else {
            // Improving has a target, and what a round of what is due does is no work here.
            let begins = def.kind != ActionKind::Improve && sim.check(&start).is_ok();
            assert!(!begins, "{} ends untold", def.id);
            continue;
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
    assert!(
        missed > 3 || !game::has_private_files(),
        "{missed} dishes missed"
    );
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

/// A load goes on as long as is told, and loads itself again as often: every load there
/// is (ticket 0742).
#[test]
fn what_is_told_of_a_load_is_how_long_it_takes() {
    let content = content();
    let (mut loads, mut again) = (0, 0);
    for (action, def) in content.actions.iter() {
        let Some(station) = def.station.filter(|_| def.kind == ActionKind::Burn) else {
            continue;
        };
        let name = &def.id;
        let mut sim = ready(&content, action, 0, 40).unwrap_or_else(|| panic!("{name}"));
        let load = Command::Project(ProjectCmd::Load { action, units: 0 });
        let says = load_ends(&sim, action).unwrap_or_else(|| panic!("{name}: nothing told"));
        sim.apply(&load).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(load_ends(&sim, action), Some(says.clone()), "{name}");
        let going = |sim: &Sim| {
            let rooms = sim.world.projects.rooms.get(&station);
            let mut all = rooms.into_iter().flat_map(|r| r.loads.iter().flatten());
            all.any(|load| !load.done)
        };
        // It burns to the last step told, and no longer.
        let mut left = says.steps - 1;
        while left > 0 {
            let steps = left.min(36_000);
            left -= steps;
            let steps = u32::try_from(steps).unwrap_or(u32::MAX);
            sim.apply(&Command::Advance { steps })
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        assert!(going(&sim), "{name}: {says:?}");
        sim.apply(&Command::Advance { steps: 1 })
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(!going(&sim), "{name}: {says:?}");
        loads += 1;
        again += u32::from(says.attempts > 1);
    }
    assert!(
        (loads > 5 && again > 0) || !game::has_private_files(),
        "{loads} loads, {again} again"
    );
}

/// The gathering everything here goes back to: it takes no tool.
const GATHERING: &str = "pick_nettles";

/// `ready` for `action`, with the animals, the plots, the trees and the vein it is for,
/// after some gathering. Work that is none of these is started as any other is.
fn set_up(content: &Arc<Content>, action: ActionId) -> Sim {
    let def = content.actions.get(action);
    let mut sim = ready(content, action, 90, 40).unwrap_or_else(|| panic!("{}", def.id));
    for skill in &mut sim.world.skills {
        *skill = Pts::points(99);
    }
    sim.world.bank.slots = 4_000;
    sim.world.coins = Coins(1 << 40);
    if def.vein.is_some() {
        let (cap, left, size) = (ql(50), 40, 40);
        sim.world.veins.open.insert(
            action,
            Vein {
                cap,
                left,
                size,
                pure: false,
            },
        );
    }
    if let Some((road, grade)) = content.road_of(action) {
        // The grades before it are laid.
        let grades = content.roads.get(road).grades.iter();
        let laid = Laid {
            stretches: grades.take(grade).map(|g| g.stretches).sum(),
            ..Laid::default()
        };
        sim.world.roads.laid.insert(road, laid);
    }
    let mut commands = Vec::new();
    if def.herd.is_some() || def.kind == ActionKind::Tend {
        for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
            sim.world.bank.put(item, Rarity::Common, 600, ql(30));
        }
        let of = def.herd.as_ref().and_then(|h| h.of.first().copied());
        let sold = || content.species.iter().find(|(_, s)| s.sold);
        let species = of.or_else(|| sold().map(|(id, _)| id));
        let species = species.unwrap_or_else(|| panic!("no animals"));
        if sim.apply(&Command::Ranch(RanchCmd::BuildPen)).is_ok() {
            // Some are never sold.
            let need = def.herd.as_ref().map_or(0, |h| u32::from(h.need));
            for n in 0..need.max(2) {
                let female = n % 2 == 0 || need > 2;
                let animal = Animal {
                    home: 0,
                    female,
                    genes: [50; 3],
                    ..Animal::beast(species, 50)
                };
                sim.world.ranch.animals.insert(AnimalId(1_000 + n), animal);
            }
        }
        let garden = def.id == "work_garden";
        let mut crops = content.crops.iter();
        let crop = crops.find(|(_, d)| d.garden == garden).map(|(id, _)| id);
        for plot in 0..32 {
            commands.push(Command::Farm(FarmCmd::Plan { plot, crop }));
        }
        let wood = content.actions.iter().find(|(_, d)| d.tree.is_some());
        let wood = wood.map(|(id, _)| id);
        commands.push(Command::Grove(GroveCmd::Wish { place: 0, wood }));
        // The stores fill.
        commands.push(Command::Advance { steps: 24 * HOUR });
    }
    for command in commands {
        // What this work has no use for may be refused: whether it can begin tells.
        let _ = sim.apply(&command);
    }
    gather(&mut sim);
    sim
}

const HOUR: u32 = 216_000;

/// The nettles are picked for a while.
fn gather(sim: &mut Sim) {
    let action = sim.content.actions.names.get(GATHERING);
    let start = Command::Start {
        action: action.unwrap_or_else(|| panic!("no {GATHERING}")),
        target: None,
        until: Until::Forever,
    };
    for command in [start, Command::Advance { steps: 1_200 }] {
        sim.apply(&command).unwrap_or_else(|e| panic!("{e:?}"));
    }
}

/// `sim`, whose work or fight `what` ends by itself, some hours on: it must gather, and
/// the same time away must come to the same.
fn must_gather(sim: Sim, what: &str) {
    let gathers = |sim: &Sim| {
        let doing = sim.world.activity.action();
        doing.is_some_and(|a| sim.content.actions.get(a).id == GATHERING)
    };
    let (mut live, mut minutes) = (sim.clone(), 0);
    while !gathers(&live) {
        assert!(minutes < 600, "{what}: {:?}", live.world.activity);
        live.apply(&Command::Advance { steps: 3_600 })
            .unwrap_or_else(|e| panic!("{what}: {e:?}"));
        minutes += 1;
    }
    let mut away = sim;
    let seconds = u64::from(minutes) * 60;
    for command in [
        Command::Away { seconds },
        Command::CatchUp {
            steps: minutes * 3_600,
        },
    ] {
        away.apply(&command)
            .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    }
    assert!(gathers(&away), "{what}, away: {:?}", away.world.activity);
    assert_eq!(away.world.bank, live.world.bank, "{what}");
}

/// The rule of ticket 0741, over the whole content: whatever can end by itself goes
/// back to the last gathering, live and away. New work is started here like the rest,
/// so it fails this by itself where it doesn't follow the rule, or can't be begun.
#[test]
fn whatever_ends_goes_back_to_gathering() {
    // What is gone back to, the nettles, is in the private files.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let (mut endless, mut ended) = (Vec::new(), 0);
    for (action, def) in content.actions.iter() {
        // Beside the work, and planted: neither is started.
        if matches!(def.kind, ActionKind::Burn | ActionKind::Grow) || def.id == GATHERING {
            continue;
        }
        let mut sim = set_up(&content, action);
        let mut target = None;
        if def.kind == ActionKind::Improve {
            let made = content.items.iter().filter(|(_, d)| !d.stack);
            for (item, _) in made {
                give(&mut sim, item, 1, ql(5));
            }
            for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
                give(&mut sim, item, 200, ql(60));
            }
            let start = |target| Command::Start {
                action,
                target,
                until: Until::Forever,
            };
            let mut things = sim.world.bank.instances.entries().map(|(id, ..)| id);
            target = things.find(|&id| sim.check(&start(Some(id))).is_ok());
        }
        let begin = |until| Command::Start {
            action,
            target,
            until,
        };
        let cares = def.kind == ActionKind::Tend && def.herd.as_ref().is_some_and(|h| !h.rounds);
        let counts = match def.project {
            Some(_) => vec![Until::Due],
            // Care of one animal after another is never asked for as one.
            None if cares => vec![Until::Count(2)],
            None => vec![Until::Count(2), Until::Due],
        };
        for until in counts {
            let mut sim = sim.clone();
            if let Err(why) = sim.apply(&begin(until)) {
                panic!("{} can't be begun here: {why:?}", def.id);
            }
            must_gather(sim, &format!("{} {until:?}", def.id));
        }
        ended += 1;
        // All it could use is gone, its tools too.
        let tool = def.tool.as_ref().is_some_and(|t| t.need == Need::Required);
        let uses = tool || !def.inputs.is_empty() || def.project.is_some();
        if !uses {
            endless.push(def.id.as_str());
            continue;
        }
        let until = def.project.map_or(Until::Forever, |_| Until::Due);
        sim.apply(&begin(until))
            .unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
        sim.world.bank.stacks.clear();
        sim.world.bank.instances.clear();
        sim.world.equipped.clear();
        must_gather(sim, &format!("{} with nothing left", def.id));
    }
    println!("{ended} ended, only the player ends {endless:?}");
    let all = content.actions.iter();
    let (gathers, others): (Vec<_>, Vec<_>) = all.partition(|(_, def)| def.gathers());
    println!("{} are gathering", gathers.len());
    for (_, def) in &gathers {
        let needs = !def.inputs.is_empty() && def.without.is_none();
        assert!(!needs && def.project.is_none(), "{}", def.id);
    }
    // Bait only helps, so a water that takes it is gathering too.
    let is = |all: &[(ActionId, &ActionDef)], id: &str| all.iter().any(|(_, d)| d.id == id);
    assert!(is(&gathers, "fish_mill_pond") && is(&gathers, "fish_deep_lake"));
    assert!(is(&gathers, "mine_rock") && is(&others, "milk_cow"));
}

/// Gathering that something only speeds up goes on without it when it runs out, and is
/// gone back to without it, live and away.
#[test]
fn gathering_out_of_what_speeds_it_up_goes_on_without() {
    let content = content();
    let mut waters = 0;
    for (action, def) in content.actions.iter().filter(|(_, d)| d.without.is_some()) {
        waters += 1;
        let mut sim = set_up(&content, action);
        let start = |action, until| Command::Start {
            action,
            target: None,
            until,
        };
        let run = |sim: &mut Sim, command: &Command| {
            let done = sim.apply(command);
            done.unwrap_or_else(|e| panic!("{}: {e:?}", def.id))
        };
        let there = |sim: &Sim| sim.world.activity.action() == Some(action);
        run(&mut sim, &start(action, Until::Forever));
        assert!(!goes_without(&sim), "{}", def.id);
        // A craft that is over goes back to it, and what it takes is left alone.
        let mut craft = sim.clone();
        let (saw, made) = content
            .actions
            .find("saw_plank_birch")
            .unwrap_or_else(|| panic!("no planks"));
        for input in &made.inputs {
            if let Input::Item { item, count, .. } = input {
                give(&mut craft, *item, u64::from(*count) * 4, ql(40));
            }
        }
        run(&mut craft, &start(saw, Until::Count(2)));
        for (mut live, what) in [(sim, "out"), (craft, "back")] {
            let mut away = live.clone();
            let bait = |sim: &Sim| {
                let stacks = sim.world.bank.stacks.iter();
                let own = stacks.filter(|(key, _)| def.uses_up(&content, key.item));
                own.map(|(_, stack)| stack.count).sum::<u64>()
            };
            let had = bait(&live);
            let events = run(&mut live, &Command::Advance { steps: 2 * HOUR });
            assert!(there(&live) && goes_without(&live), "{} {what}", def.id);
            let stopped = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
            assert!(!stopped || what == "back", "{} {what}", def.id);
            // Some waters give small fish that would be bait.
            assert!(what == "out" || bait(&live) >= had, "{} {what}", def.id);
            run(&mut away, &Command::Away { seconds: 7_200 });
            run(&mut away, &Command::CatchUp { steps: 2 * HOUR });
            assert_eq!(away.world.activity, live.world.activity, "{}", def.id);
            assert_eq!(away.world.bank, live.world.bank, "{} {what}", def.id);
        }
    }
    assert!(waters == 5 || !game::has_private_files(), "{waters}");
}

/// The same for every fight there is: its weapon gone, it is given up.
#[test]
fn every_fight_given_up_goes_back_to_gathering() {
    // What is gone back to, the nettles, is in the private files.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let (saw, _) = content
        .actions
        .iter()
        .next()
        .unwrap_or_else(|| panic!("none"));
    for (area, def) in content.areas.iter() {
        let beasts = def.beasts.iter().map(|&(creature, _)| Some(creature));
        for creature in beasts.chain([None]) {
            let mut sim = set_up(&content, saw);
            for (item, d) in content.items.iter() {
                if d.equip.is_some() {
                    give(&mut sim, item, 1, ql(50));
                }
            }
            if let Some(creature) = creature {
                let leaves_at = sim.world.now.plus(u64::from(24 * HOUR));
                sim.world.hunt.uniques.here = Some(Here {
                    creature,
                    area,
                    leaves_at,
                });
            }
            let engage = Command::Fight(FightCmd::Engage { area, creature });
            if let Err(why) = sim.apply(&engage) {
                panic!("{} can't be fought in here: {why:?}", def.id);
            }
            sim.world.bank.instances.clear();
            sim.world.equipped.clear();
            must_gather(sim, &format!("{} {creature:?}", def.id));
        }
    }
}

/// The page of `action`, opened as a link to it does, the pointer on its card.
fn opened(sim: &Sim, action: ActionId, text: &Text<'_>) -> UiState {
    let def = sim.content.actions.get(action);
    let place = source::place_of_work(sim, action);
    let place = place.unwrap_or_else(|| panic!("{} is on no page", def.id));
    let mut ui = UiState::on(PageRef::Bank);
    guide::go_to(&mut ui, sim, &place);
    if let PageView::Cards(page) = page_view(&ui.page, text, sim, &ui) {
        let card = page.cards.iter().position(|card| card.action == def.id);
        ui.hover = card.map(|n| HoverRef {
            widget: widget::CARD.0,
            item: u32::try_from(n).unwrap_or(u32::MAX),
        });
    }
    ui
}

/// All the page of `ui` says, and what the bar at the top says of when the work ends
/// and what goes on then.
fn told(sim: &Sim, ui: &mut UiState, text: &Text<'_>, fmt: &Fmt) -> (String, [String; 2]) {
    let page = game::pages::ends::page(sim, ui, text, fmt);
    let said = serde_json::to_string(&page).unwrap_or_else(|e| panic!("{e}"));
    let when = ui.ends.strip(sim, text, fmt).map(|ends| ends.text);
    let then = ui.ends.then(sim, text);
    (said, [when.unwrap_or_default(), then.unwrap_or_default()])
}

/// Whether `said` has a time at which something ends (`Runs out in 2h 14m`).
fn has_time(said: &str) -> bool {
    [
        "Runs out in ",
        " runs out in ",
        "Done in ",
        "Stops in ",
        "Bank full in ",
    ]
    .iter()
    .any(|words| said.contains(words))
}

/// What comes after all work here.
const THEN: &str = "Then back to: Nettles";

/// The rule of ticket 0750, over the whole content: work that can end says when, and
/// what goes on then, on its page before it begins, there and in the bar at the top
/// while it goes on. New work is in here by itself.
#[test]
fn whatever_ends_says_when_and_what_comes_then() {
    // What is gone back to, the nettles, is in the private files.
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let (mut timed, mut rounds, mut endless) = (0, 0, Vec::new());
    for (action, def) in content.actions.iter() {
        // Beside the work, planted, and on a thing: the last has a test of its own.
        let other = [ActionKind::Burn, ActionKind::Grow, ActionKind::Improve];
        if other.contains(&def.kind) || def.id == GATHERING {
            continue;
        }
        let mut sim = set_up(&content, action);
        let round = is_round(&content, action);
        let until = match def.project {
            None if !round => Until::Forever,
            _ => Until::Due,
        };
        let id = &def.id;
        let ends = ends(&sim, (action, None, until), &[]);
        let mut ui = opened(&sim, action, &text);
        let (before, _) = told(&sim, &mut ui, &text, &fmt);
        let start = Command::Start {
            action,
            target: None,
            until,
        };
        sim.apply(&start).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        ui.ends.forget();
        let (during, [when, then]) = told(&sim, &mut ui, &text, &fmt);
        match ends {
            // It goes on without what runs out, and says so once that is used.
            Some(ends) if ends.goes_on => {
                assert!(has_time(&during) && has_time(&when), "{id}: {when}");
                assert!(then.is_empty(), "{id}: {then}");
            }
            Some(_) => {
                for (at, said) in [("before", &before), ("at work", &during)] {
                    assert!(has_time(said), "{id}, {at}, says no time: {said}");
                    assert!(said.contains(THEN), "{id}, {at}, says no then: {said}");
                }
                assert!(has_time(&when) && then == THEN, "{id}: {when}, {then}");
                timed += 1;
            }
            None if round => {
                assert!(before.contains(THEN) && during.contains(THEN), "{id}");
                assert_eq!(when, text.get("ends.round"), "{id}");
                assert_eq!(then, THEN, "{id}");
                rounds += 1;
            }
            None => {
                let uses = !def.inputs.is_empty() && def.without.is_none();
                assert!(!uses && def.project.is_none(), "{id} ends untold");
                assert!(!during.contains(THEN) && then.is_empty(), "{id}: {then}");
                endless.push(id.as_str());
            }
        }
    }
    println!(
        "{timed} say when, {rounds} are rounds, {} never end",
        endless.len()
    );
    assert!(timed > 60 && rounds > 0, "{timed} {rounds}");
}

/// The same for upgrading, whose page has a forecast of its own.
#[test]
fn an_upgrade_says_what_comes_then() {
    // What is gone back to, the nettles, is in the private files.
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let mut done = 0;
    let improves = content.actions.iter();
    for (action, def) in improves.filter(|(_, def)| def.kind == ActionKind::Improve) {
        let mut sim = set_up(&content, action);
        for (item, def) in content.items.iter() {
            let (n, at) = if def.stack { (200, 60) } else { (1, 5) };
            give(&mut sim, item, n, ql(at));
        }
        let start = |target| Command::Start {
            action,
            target,
            until: Until::QlAtLeast(ql(90)),
        };
        let things = sim.world.bank.instances.entries().map(|(id, ..)| id);
        let things: Vec<_> = things.collect();
        let mut can = things.into_iter();
        let Some(thing) = can.find(|&id| sim.check(&start(Some(id))).is_ok()) else {
            continue;
        };
        let mut ui = UiState::on(PageRef::Bank);
        upgrade::go(&mut ui, &sim, thing);
        let mut said = |sim: &Sim| {
            upgrade::settle(sim, &mut ui);
            ui.ends.forget();
            told(sim, &mut ui, &text, &fmt)
        };
        let (before, _) = said(&sim);
        assert!(before.contains(THEN), "{}: {before}", def.id);
        sim.apply(&start(Some(thing)))
            .unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
        let (during, [when, then]) = said(&sim);
        assert!(during.contains(THEN), "{}: {during}", def.id);
        assert!(has_time(&when) && then == THEN, "{}: {when}", def.id);
        done += 1;
    }
    assert!(done > 0, "nothing could be upgraded");
}

/// The report of a time away in which work went on says when it ends and what comes
/// then; of a round, what it waits for.
#[test]
fn the_report_of_a_time_away_says_when_and_what_comes_then() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let cells = shuyi::prelude::Rect::new(0, 0, 100, 40);
    let region = game::shell::layout::Region::new(cells, (8, 16));
    let butcher = content.actions.iter();
    let butcher = butcher.filter(|(_, def)| def.kind == ActionKind::Butcher);
    let kept = text.get("away.kept_on");
    for (action, def) in butcher {
        let mut sim = set_up(&content, action);
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        let mut events = Vec::new();
        for command in [
            start,
            Command::Away { seconds: 10 },
            Command::CatchUp { steps: 600 },
        ] {
            let came = sim.apply(&command);
            events.extend(came.unwrap_or_else(|e| panic!("{}: {e:?}", def.id)));
        }
        let report = events.into_iter().find_map(|event| match event {
            Event::AwayOver(report) => Some(report),
            _ => None,
        });
        let mut ui = UiState::on(PageRef::Bank);
        ui.open(ModalOpen::Away(
            report.unwrap_or_else(|| panic!("no report")),
        ));
        ui.ends.settle(&sim);
        let shown = modal::shown(&sim, &ui, &region, &text, &fmt);
        let Some(ModalBody::Away(away)) = shown.map(|shown| shown.body) else {
            panic!("no report");
        };
        let at = away.summary.iter().position(|line| line.starts_with(&kept));
        let at = at.unwrap_or_else(|| panic!("{}: {:?}", def.id, away.summary));
        assert!(
            has_time(&away.summary[at]),
            "{}: {:?}",
            def.id,
            away.summary
        );
        assert_eq!(away.summary[at + 1], THEN, "{}", def.id);
    }
}

/// Fills the bank to its last slot, so that no new kind has room, and the hold with as
/// many kinds as it takes.
fn fill_up(sim: &mut Sim) {
    let content = Arc::clone(&sim.content);
    sim.world.bank.slots = 0;
    let stacks = content.items.iter().filter(|(_, def)| def.stack);
    // The dearest wait in the hold: what comes after them is thrown away first.
    let mut stacks: Vec<ItemId> = stacks.map(|(item, _)| item).collect();
    stacks.sort_by_key(|&item| content.items.get(item).value);
    for item in stacks {
        let bank = &mut sim.world.bank;
        if bank.free(&content) > 0 {
            bank.put(item, Rarity::Common, 1, ql(1));
        } else if bank.hold.len() < usize::from(content.tuning.start.hold_kinds)
            && bank.stacks_of(item).next().is_none()
        {
            let mut other = bank.clone();
            other.stacks.clear();
            other.put(item, Rarity::Common, 1_000, ql(90));
            let kept = other.stacks_of(item).next();
            let kept = kept.map(|(key, stack)| (key, stack.clone()));
            bank.hold.extend(kept);
        }
    }
    assert_eq!(sim.world.bank.free(&content), 0);
}

/// No gathering ends with a full bank, its hold full too: what it brings goes to the hold
/// or is thrown away, or can't be begun where it waits in its place. So none may be told to
/// (ticket 0764).
#[test]
fn a_full_bank_ends_no_gathering_and_none_is_told_to() {
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let full = text.get("ends.bank_full");
    let full = full.split('{').next().unwrap_or_default();
    let (mut gone_on, mut refused) = (0, Vec::new());
    for (action, def) in content.actions.iter().filter(|(_, def)| def.gathers()) {
        let mut sim = set_up(&content, action);
        fill_up(&mut sim);
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        if let Err(why) = sim.apply(&start) {
            assert_eq!(why, Refusal::BankFull, "{}", def.id);
            assert!(def.leaves(), "{}", def.id);
            refused.push(def.id.as_str());
            continue;
        }
        let says = ends_now(&sim);
        assert!(says.is_none_or(|ends| ends.goes_on), "{}", def.id);
        let mut ui = opened(&sim, action, &text);
        let (page, bar) = told(&sim, &mut ui, &text, &fmt);
        assert!(!page.contains(full) && !bar[0].contains(full), "{}", def.id);
        let events = sim.apply(&Command::Advance { steps: HOUR });
        let events = events.unwrap_or_else(|e| panic!("{}: {e:?}", def.id));
        let stopped = events.iter().find(|e| matches!(e, Event::Stopped { .. }));
        assert_eq!(stopped, None, "{}", def.id);
        // An empty vein is left for its rock, and one that is found is mined.
        let now = sim.world.activity.action().map(|a| content.actions.get(a));
        assert!(now.is_some_and(ActionDef::gathers), "{}: {now:?}", def.id);
        gone_on += 1;
    }
    println!("{gone_on} go on, {refused:?} wait for room");
    assert!(gone_on > 30, "{gone_on}");
}

/// Making things ends when it is told to with a full bank as well.
#[test]
fn what_is_told_with_a_full_bank_is_what_the_work_takes() {
    let mut told = check_in((20, 300), fill_up, 8);
    let (mid, most) = told.spread("a full bank");
    assert!(
        mid <= 15 && most <= 45,
        "half within {mid}, nine tenths within {most}"
    );
}

/// How long what speeds gathering up lasts is told right, on the page and in the bar, and
/// it goes on without it just then (ticket 0764).
#[test]
fn bait_runs_out_when_it_is_told_to() {
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    for (action, def) in content.actions.iter().filter(|(_, d)| d.without.is_some()) {
        for units in [30, 400] {
            let id = &def.id;
            let mut sim = ready(&content, action, 10, units).unwrap_or_else(|| panic!("{id}"));
            let start = Command::Start {
                action,
                target: None,
                until: Until::Forever,
            };
            let before = ends(&sim, (action, None, Until::Forever), &[]);
            sim.apply(&start).unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let says = ends_now(&sim).unwrap_or_else(|| panic!("{id}: nothing told"));
            assert!(says.goes_on, "{id}: {says:?}");
            assert_eq!(before.as_ref(), Some(&says), "{id}");
            let time = fmt.duration_steps(says.steps);
            let mut ui = opened(&sim, action, &text);
            let (page, [when, then]) = told(&sim, &mut ui, &text, &fmt);
            assert!(
                when.ends_with(&format!(" runs out in {time}")),
                "{id}: {when}"
            );
            assert!(page.contains(&when), "{id}: {when}");
            assert_eq!(then, "", "{id}");
            let mut took = 0;
            for seed in 0..SEEDS {
                let mut sim = sim.clone();
                sim.world.rng = Sim::new(Arc::clone(&content), 77 + seed).world.rng;
                let (steps, _) = played(sim, says.steps).unwrap_or_else(|| panic!("{id}"));
                took += steps;
            }
            let off = off(says.steps * SEEDS, took);
            println!("{id} {units}: {off} thousandths, {says:?}");
            assert!(
                off.abs() <= if units < 100 { 120 } else { 60 },
                "{id}: {off}"
            );
        }
    }
}

/// The one of each way of upgrading there is: a thing of each kind of work and profile,
/// and every station (for none).
fn upgrades(content: &Arc<Content>) -> Vec<(ActionId, Option<ItemId>)> {
    let mut out = Vec::new();
    for (action, def) in content.actions.iter() {
        if def.kind != ActionKind::Improve {
            continue;
        }
        if def.upgrades.is_some() {
            out.push((action, None));
            continue;
        }
        let mut profiles = Vec::new();
        for (item, _) in content.items.iter() {
            let own = improve::action_for(content, item) == Some(action);
            let profile = improve::profile(content, def, item).filter(|_| own);
            if let Some(profile) = profile.filter(|p| !p.steps.is_empty())
                && !profiles.contains(&profile)
            {
                profiles.push(profile);
                out.push((action, Some(item)));
            }
        }
    }
    out
}

/// A character who can upgrade by `action`, with `units` of each material, the thing of
/// `item` or the station of `action` at quality 20, and the nettles picked before.
fn upgrader(
    content: &Arc<Content>,
    (action, item): (ActionId, Option<ItemId>),
    units: u64,
) -> (Sim, Option<InstanceId>) {
    let mut sim = set_up(content, action);
    let def = content.actions.get(action);
    let asks = def.requires.iter().filter_map(|r| match r {
        Req::Skill(_, at) => Some(at.0 / Pts::SCALE),
        _ => None,
    });
    let level = asks.max().unwrap_or(0).clamp(50, 89) + 10;
    for skill in &mut sim.world.skills {
        *skill = Pts::points(level);
    }
    for (tool, own) in content.items.iter() {
        if own.tool.is_some() && !tool_less(content, tool) {
            give(&mut sim, tool, 1, ql(40));
        }
    }
    sim.world.bank.stacks.clear();
    for (stuff, own) in content.items.iter() {
        if own.stack && units > 0 {
            give(&mut sim, stuff, units, ql(50));
        }
    }
    if let Some((station, _)) = def.upgrades {
        sim.world.projects.built.insert(station, ql(20));
    }
    let thing = item.map(|item| {
        let before: Vec<_> = sim
            .world
            .bank
            .instances
            .entries()
            .map(|(id, ..)| id)
            .collect();
        give(&mut sim, item, 1, ql(20));
        let mut now = sim.world.bank.instances.entries().map(|(id, ..)| id);
        let new = now.find(|id| !before.contains(id));
        new.unwrap_or_else(|| panic!("no {}", content.items.get(item).id))
    });
    (sim, thing)
}

/// The Upgrade tab on what `action` upgrades.
fn upgrade_page(sim: &Sim, (action, thing): (ActionId, Option<InstanceId>)) -> UiState {
    let mut ui = UiState::on(PageRef::Bank);
    if let Some(thing) = thing {
        upgrade::go(&mut ui, sim, thing);
    } else {
        let id = &sim.content.actions.get(action).id;
        let place = source::place_of_work(sim, action);
        guide::go_to(&mut ui, sim, &place.unwrap_or_else(|| panic!("{id}")));
        ui.upgrade.station = Some(action);
    }
    ui
}

/// Upgrading, over all there is to upgrade: the page and the bar say the time it takes,
/// live and away, and what comes after it, whether its aim, its limit or its material ends
/// it (ticket 0764).
#[test]
fn what_is_told_of_an_upgrade_is_what_it_takes() {
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let all = upgrades(&content);
    let stations = all.iter().filter(|(_, item)| item.is_none()).count();
    println!("{} ways to upgrade, {stations} of them stations", all.len());
    assert!(stations > 5 && all.len() > stations + 5);
    // With plenty, to each aim of the page; with little, till it is gone.
    let cases = [
        (100_000, upgrade::Aim::Five),
        (100_000, upgrade::Aim::Limit),
        (40, upgrade::Aim::On),
    ];
    let mut bad = Vec::new();
    for (units, aim) in cases {
        // The longest have enough luck of their own.
        let seeds = if aim == upgrade::Aim::Limit { 1 } else { SEEDS };
        let mut all_told = Told::default();
        for (n, &(action, item)) in (0_u64..).zip(&all) {
            let luck = 1_000 * (n + 1);
            let (sim, thing) = upgrader(&content, (action, item), units);
            let mut ui = upgrade_page(&sim, (action, thing));
            ui.upgrade.aim = aim;
            let id = item.map_or(&content.actions.get(action).id, |i| {
                &content.items.get(i).id
            });
            let name = format!("{id} {aim:?}");
            let mut look = |sim: &Sim| {
                upgrade::settle(sim, &mut ui);
                ui.ends.forget();
                let PageView::Upgrade(page) = game::pages::ends::page(sim, &mut ui, &text, &fmt)
                else {
                    panic!("{name}: no Upgrade page");
                };
                let detail = page.detail.unwrap_or_else(|| panic!("{name}: no detail"));
                (detail, told(sim, &mut ui, &text, &fmt).1)
            };
            let (detail, _) = look(&sim);
            let start = detail.start.clone();
            let Some(start @ Command::Start { until, .. }) = start else {
                panic!("{name}: {:?}", detail.foot);
            };
            assert!(detail.foot.button.enabled, "{name}: {:?}", detail.foot);
            let says = ends(&sim, (action, thing, until), &[]);
            let says = says.unwrap_or_else(|| panic!("{name} ends untold"));
            let time = fmt.duration_steps(says.steps);
            let foot = &detail.foot;
            let said = foot.first.contains(&time) || foot.second.contains(&time);
            assert!(said, "{name}: {time}, {foot:?}");
            assert_eq!(foot.then.as_deref(), Some(THEN), "{name}");

            let mut begun = sim.clone();
            begun
                .apply(&start)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let (detail, [when, then]) = look(&begun);
            assert!(when.contains(&time), "{name}: {time}, {when}");
            assert_eq!(
                (then.as_str(), detail.foot.then.as_deref()),
                (THEN, Some(THEN)),
                "{name}"
            );
            let (mut steps, mut why) = (0, None);
            for seed in 0..seeds {
                let mut sim = begun.clone();
                sim.world.rng = Sim::new(Arc::clone(&content), luck + seed).world.rng;
                let (took, stopped) = till_gathering(sim, says.steps, (seed == 0, &name));
                steps += took;
                why = Some(stopped);
            }
            if why.as_ref() != Some(&says.why) {
                bad.push(format!("{name}: told {:?}, was {why:?}", says.why));
            }
            let took = steps / seeds;
            let name = format!("{name} {says:?}, took {took}");
            all_told.off.push((off(says.steps, took), name));
        }
        let (mid, most) = all_told.spread(&format!("{units} units, {aim:?}"));
        if mid > 15 || most > 45 {
            bad.push(format!(
                "{aim:?}: half within {mid}, nine tenths within {most}"
            ));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// How long `sim` works till it gathers again, about `most`, and why it stopped; it must
/// `away` too.
fn till_gathering(sim: Sim, most: u64, (away, what): (bool, &str)) -> (u64, StopReason) {
    let from = sim.world.now;
    let gathers = |sim: &Sim| {
        let doing = sim.world.activity.action();
        doing.is_some_and(|a| sim.content.actions.get(a).id == GATHERING)
    };
    let step = u32::try_from((most / 200).clamp(1, 36_000)).unwrap_or(1);
    let mut live = sim.clone();
    let mut why = None;
    while !gathers(&live) {
        let took = live.world.now.0 - from.0;
        assert!(took < most * 4 + 600, "{what}: told {most}, not over");
        let events = live.apply(&Command::Advance { steps: step });
        for event in events.unwrap_or_else(|e| panic!("{what}: {e:?}")) {
            if let Event::Stopped { why: said } = event {
                why = why.or(Some(said));
            }
        }
    }
    let took = live.world.now.0 - from.0;
    let why = why.unwrap_or_else(|| panic!("{what}: no reason"));
    if !away {
        return (took, why);
    }
    let mut away = sim;
    // As many times away as it takes: each has its most.
    let mut left = took.div_ceil(60);
    while left > 0 {
        let seconds = left.min(cap_seconds(&away));
        left -= seconds;
        let steps = u32::try_from(seconds * 60).unwrap_or(u32::MAX);
        for command in [Command::Away { seconds }, Command::CatchUp { steps }] {
            let done = away.apply(&command);
            done.unwrap_or_else(|e| panic!("{what}: {e:?}"));
        }
    }
    assert!(gathers(&away), "{what}, away: {:?}", away.world.activity);
    (took, why)
}

/// Whatever was gathered last, "Then back to" names what really comes after some other
/// work, live and away: an empty vein's rock, a water without its bait (ticket 0764).
#[test]
fn what_is_said_to_come_then_is_what_comes() {
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let craft = content.actions.find("saw_plank_birch");
    let (craft, made) = craft.unwrap_or_else(|| panic!("no planks"));
    let start = |action, until| Command::Start {
        action,
        target: None,
        until,
    };
    let mut looked = 0;
    for (action, def) in content.actions.iter().filter(|(_, def)| def.gathers()) {
        // As it is, and with what it uses gone and its vein empty.
        for bare in [false, true] {
            let what = format!("{} {}", def.id, if bare { "bare" } else { "whole" });
            let mut sim = set_up(&content, action);
            sim.apply(&start(action, Until::Forever))
                .unwrap_or_else(|e| panic!("{what}: {e:?}"));
            sim.apply(&Command::Advance { steps: 600 })
                .unwrap_or_else(|e| panic!("{what}: {e:?}"));
            for input in &made.inputs {
                if let Input::Item { item, count, .. } = input {
                    give(&mut sim, *item, u64::from(*count) * 40, ql(40));
                }
            }
            if bare {
                if let Some(vein) = sim.world.veins.open.get_mut(&action) {
                    vein.left = 0;
                }
                let gone = |item| def.uses_up(&content, item);
                sim.world.bank.stacks.retain(|key, _| !gone(key.item));
            }
            let before = work::then(&sim, Some((craft, Until::Count(2))));
            sim.apply(&start(craft, Until::Count(2)))
                .unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let during = work::then(&sim, None);
            let mut away = sim.clone();
            let mut seconds = 0;
            while sim.world.activity.action() == Some(craft) {
                assert!(seconds < 600, "{what}: never over");
                sim.apply(&Command::Advance { steps: 60 })
                    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
                seconds += 1;
            }
            let steps = seconds * 60;
            let seconds = u64::from(seconds);
            for command in [Command::Away { seconds }, Command::CatchUp { steps }] {
                away.apply(&command)
                    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
            }
            let name = |of: Option<ActionId>| of.map(|a| content.actions.get(a).id.as_str());
            let came = name(sim.world.activity.action());
            for (at, said) in [("before", before), ("at work", during)] {
                let said = name(said.and_then(|next| next.action()));
                assert_eq!(said, came, "{what}, {at}");
            }
            assert_eq!(name(away.world.activity.action()), came, "{what}, away");
            looked += 1;
        }
    }
    println!("{looked} ways back");
    assert!(looked > 60, "{looked}");
}

/// The most passes one forecast may plan: each is dear, and a page waits for it.
const MOST_RECKONED: u32 = 70;

/// A forecast plans few passes however many it tells of (ticket 0764); that it is right is
/// tested above.
#[test]
fn a_forecast_of_an_upgrade_plans_few_passes() {
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let (mut most, mut longest) = (0, 0);
    for (action, item) in upgrades(&content) {
        for (units, from) in [(100_000, 3), (100_000, 20), (300, 20), (300, 50)] {
            let (mut sim, thing) = upgrader(&content, (action, item), units);
            if let Some(thing) = thing.and_then(|id| sim.world.bank.instances.get_mut(&id)) {
                (thing.ql, thing.best) = (ql(from), ql(from));
            }
            if let Some((station, _)) = content.actions.get(action).upgrades {
                sim.world.projects.built.insert(station, ql(from));
            }
            let limit = improve::limit(&content, &sim.world, action);
            for until in [Until::QlAtLeast(limit), Until::Forever] {
                let Some(says) = improve::forecast(&sim, action, thing, until) else {
                    continue;
                };
                let id = &content.actions.get(action).id;
                assert!(says.reckoned <= MOST_RECKONED, "{id}: {says:?}");
                assert!(says.reckoned <= says.passes, "{id}: {says:?}");
                most = most.max(says.reckoned);
                longest = longest.max(says.passes);
            }
        }
    }
    println!("at most {most} planned, for up to {longest} passes");
    assert!(longest > 1_000, "{longest}");
}

/// The Upgrade tab and the bar work a forecast out when something it rests on changes, not
/// in each frame (ticket 0764).
#[test]
fn a_forecast_is_not_worked_out_in_every_frame() {
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    // A few of them: every frame builds the page.
    for (action, item) in upgrades(&content).into_iter().step_by(4) {
        let (mut sim, thing) = upgrader(&content, (action, item), 100_000);
        let mut ui = upgrade_page(&sim, (action, thing));
        let id = &content.actions.get(action).id;
        let frames = |sim: &mut Sim, ui: &mut UiState, n: u32| {
            let before = (ui.upgrade.worked_out, ui.ends.worked_out);
            let done = sim.world.stats.completions;
            for _ in 0..n {
                sim.apply(&Command::Advance { steps: 3 })
                    .unwrap_or_else(|e| panic!("{id}: {e:?}"));
                upgrade::settle(sim, ui);
                game::pages::ends::page(sim, ui, &text, &fmt);
            }
            (
                ui.upgrade.worked_out - before.0,
                ui.ends.worked_out - before.1,
                u32::try_from(sim.world.stats.completions - done).unwrap_or(u32::MAX),
            )
        };
        // The nettles are picked, which teaches a little, and the tab is only looked at.
        let (tab, _, done) = frames(&mut sim, &mut ui, 100);
        assert!(tab <= done + 2, "{id}: {tab} for {done} attempts");
        ui.upgrade.aim = upgrade::Aim::On;
        upgrade::settle(&sim, &mut ui);
        let page = game::pages::ends::page(&sim, &mut ui, &text, &fmt);
        let PageView::Upgrade(page) = page else {
            panic!("{id}: no Upgrade page");
        };
        let start = page.detail.and_then(|detail| detail.start);
        let start = start.unwrap_or_else(|| panic!("{id}: no start"));
        sim.apply(&start)
            .unwrap_or_else(|e| panic!("{id}: {start:?} {e:?}, {thing:?}"));
        let (tab, bar, done) = frames(&mut sim, &mut ui, 500);
        // Once for each attempt, which changes the pass and the skill; the bar each 20
        // seconds, and with a level.
        assert!(
            tab <= done + 2 && done < 20,
            "{id}: {tab} for {done} attempts"
        );
        assert!(bar <= 5, "{id}: {bar} in 500 frames");
    }
}

/// Something that changes a game, and its name.
type Change = (&'static str, fn(&mut Sim));

/// What the Upgrade tab says is never old: after any change it is what a tab opened then
/// says (ticket 0764).
#[test]
fn a_forecast_kept_is_never_an_old_one() {
    if !game::has_private_files() {
        return;
    }
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = content();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let changes: [Change; 5] = [
        ("better tools", |sim| {
            let content = Arc::clone(&sim.content);
            for (item, def) in content.items.iter().filter(|(_, d)| d.tool.is_some()) {
                if def.value.0 > 0 {
                    give(sim, item, 1, ql(80));
                }
            }
        }),
        ("a higher skill", |sim| {
            for skill in &mut sim.world.skills {
                *skill = Pts(skill.0 + 1);
            }
        }),
        ("a level more", |sim| {
            for skill in &mut sim.world.skills {
                *skill = Pts(skill.0 + Pts::SCALE);
            }
        }),
        ("better material", |sim| {
            let content = Arc::clone(&sim.content);
            for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
                give(sim, item, 500, ql(90));
            }
        }),
        ("little material", |sim| {
            let content = Arc::clone(&sim.content);
            sim.world.bank.stacks.clear();
            for (item, _) in content.items.iter().filter(|(_, d)| d.stack) {
                give(sim, item, 60, ql(50));
            }
        }),
    ];
    for (action, item) in upgrades(&content) {
        let (mut sim, thing) = upgrader(&content, (action, item), 5_000);
        let mut ui = upgrade_page(&sim, (action, thing));
        let id = &content.actions.get(action).id;
        let said = |sim: &Sim, ui: &mut UiState| {
            upgrade::settle(sim, ui);
            match game::pages::ends::page(sim, ui, &text, &fmt) {
                PageView::Upgrade(page) => page.detail.map(|detail| detail.foot),
                _ => None,
            }
        };
        let look = |sim: &Sim, ui: &mut UiState, what: &str| {
            let kept = said(sim, ui).unwrap_or_else(|| panic!("{id}: nothing said"));
            let mut anew = upgrade_page(sim, (action, thing));
            anew.upgrade.aim = ui.upgrade.aim;
            assert_eq!(Some(&kept), said(sim, &mut anew).as_ref(), "{id}, {what}");
            kept
        };
        let mut last = look(&sim, &mut ui, "at first");
        for (what, change) in changes {
            change(&mut sim);
            let now = look(&sim, &mut ui, what);
            assert!(
                now != last || what == "a higher skill",
                "{id}: {what} is nothing"
            );
            last = now;
        }
        for aim in [upgrade::Aim::Five, upgrade::Aim::Ten, upgrade::Aim::On] {
            ui.upgrade.aim = aim;
            let now = look(&sim, &mut ui, "another aim");
            assert_ne!(now, last, "{id}: {aim:?}");
            last = now;
        }
    }
}
