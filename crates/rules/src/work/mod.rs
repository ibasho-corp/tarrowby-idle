//! The activity system (`docs/architecture.md` §9): starting and stopping
//! actions, and one completion in a fixed order.
//!
//! Every skill trains through this one engine. An attempt's numbers come
//! from [`Plan`] (`Sim::plan`), the same code the UI's cards read; when an
//! attempt's `Countdown` runs out, [`complete`] rolls it in the twelve
//! steps of §9.2. The formulas live in `check` (effective skill, chance),
//! `gain`, `quality`, `tools` (speed) and `familiarity`.

pub mod check;
pub mod ends;
pub mod familiarity;
pub mod gain;
pub mod pay;
pub mod plan;
pub mod quality;
pub mod tools;
pub mod ware;

pub use plan::{Plan, Source, Take};

use std::borrow::Cow;
use std::sync::Arc;

use shuyi_core::timer::Countdown;

use crate::autosell;
use crate::body;
use crate::buffs;
use crate::butchery;
use crate::combat::{self, FightCmd};
use crate::command::{Command, Holding};
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Output};
use crate::event::{Event, Sink, StopReason};
use crate::farm;
use crate::fires;
use crate::gear;
use crate::grove;
use crate::hold;
use crate::hunt::uniques::Here;
use crate::hunt::{self, camps};
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::improve;
use crate::kitchen;
use crate::loot::{self, Drop};
use crate::luck::{WORK_DRAWS, draws, ppb_hit, span};
use crate::projects;
use crate::ranch;
use crate::rarity::{self, How, Picked, RareCmd, pass};
use crate::records;
use crate::refusal::Refusal;
use crate::roads;
use crate::sim::Sim;
use crate::state::{Activity, Instance, Lot, Rarity, StackKey, Until, Work, World};
use crate::time::Hooks;
use crate::wardrobe;

use crate::units::{Coins, Mult, Pts, Ql, mul_div};
use crate::{caskets, trail, veins};

use gain::{Gains, Lesson};

/// The activity's clocks in the time loop: the attempt being worked, the
/// time until a dead character is back.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// The text key of an errand refused because nothing of it is due.
pub const REFUSED_NOTHING_DUE: &str = "refused.nothing_due";
/// The text key of a stop because a requirement, station or target the
/// action needs went away while it ran.
pub const STOPPED_REQUIREMENT: &str = "stopped.requirement_lost";
/// The text key of a stop because the vein had less than was asked for.
pub const STOPPED_VEIN_EMPTY: &str = "stopped.vein_empty";
/// The text key of a stop because what an errand would go back to is done.
pub const STOPPED_NOTHING_LEFT: &str = "stopped.nothing_left";

/// Steps until the activity's timer runs out (0: now); never for idle.
/// A fight's clocks are the combat system's (`combat::next_due`).
fn next_due(sim: &Sim) -> u64 {
    match &sim.world.activity {
        Activity::Working(w) => u64::from(w.timer.remaining()),
        Activity::Dead { timer, .. } => u64::from(timer.remaining()),
        Activity::Fighting(fight) => combat::next_due(fight),
        Activity::Idle => u64::MAX,
    }
}

/// Moves the activity's timer `n` steps (`n` is at most its `next_due`,
/// so it never passes 0 unseen).
fn elapse(sim: &mut Sim, n: u64) {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    match &mut sim.world.activity {
        Activity::Working(w) => {
            w.timer.advance(n);
        }
        Activity::Dead { timer, .. } => {
            timer.advance(n);
        }
        Activity::Fighting(fight) => combat::elapse(fight, n),
        Activity::Idle => {}
    }
}

/// What ran out: an attempt completes; a fight's swing or spawn fires; a
/// dead character is back, in the fight it fell in or idle.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    match std::mem::take(&mut sim.world.activity) {
        working @ Activity::Working(_) => {
            sim.world.activity = working;
            complete(sim, sink);
        }
        Activity::Dead { fight, .. } => {
            if let Some(fight) = fight {
                combat::rise(sim, fight, sink);
            } else if !sim.world.take_waiting().is_empty() {
                ended(sim, sink);
            }
        }
        Activity::Idle => {}
        fighting @ Activity::Fighting(_) => {
            sim.world.activity = fighting;
            combat::fire(sim, sink);
        }
    }
}

/// Whether `action` can be started now (`target` for the actions that
/// work on an item) to go on `until` then, changing nothing: the first of its
/// plan's `missing`.
pub(crate) fn startable(
    sim: &Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
) -> Result<(), Refusal> {
    if action.0 >= sim.content.actions.len() {
        return Err(Refusal::Unknown);
    }
    if !kitchen::knows(&sim.content, &sim.world, action) {
        return Err(Refusal::Rule(kitchen::NOT_LEARNED));
    }
    ready(sim, (action, target, until), &[])
}

/// [`startable`], known or not: a dish is cooked once to learn it.
fn ready(
    sim: &Sim,
    (action, target, until): (ActionId, Option<InstanceId>, Until),
    rare: &[(Holding, u32)],
) -> Result<(), Refusal> {
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    match sim.content.actions.get(action).kind {
        ActionKind::Burn => return Err(Refusal::Rule(projects::REFUSED_LOAD_IT)),
        ActionKind::Grow => return Err(Refusal::Rule(grove::REFUSED_PLANT_IT)),
        _ => {}
    }
    let plan = sim.plan_job((action, target, until), rare)?;
    match plan.missing.into_iter().next() {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

/// Whether `work` is an errand, which goes back to what it took the place of
/// when it is over: one asked for as such ([`Until::Due`]: a round of what is
/// due, one thing made, a dish cooked to learn it), or one that only brings a worn thing back
/// to its best.
#[must_use]
pub fn errand(world: &World, work: &Work) -> bool {
    work.until == Until::Due || improve::catches_up(world, work)
}

/// Whether `activity` is an [`errand`], or a fight that may be one: a camp the
/// player sent the character to (`crate::hunt::camps`), the great beast that is
/// here, or a death in either.
#[must_use]
pub fn is_errand(world: &World, activity: &Activity) -> bool {
    match activity {
        Activity::Working(work) => errand(world, work),
        Activity::Fighting(fight) => {
            let beast = |h: Here| (h.area, Some(h.creature)) == (fight.area, fight.pick);
            fight.camp || world.hunt.uniques.here.is_some_and(beast)
        }
        Activity::Dead { fight, .. } => fight.is_some(),
        Activity::Idle => false,
    }
}

/// Whether the character does something that may end by itself. One that died for
/// good, or whose player took it out of the fight then, isn't: [`fire`] knows.
pub(crate) const fn is_busy(world: &World) -> bool {
    !matches!(
        world.activity,
        Activity::Idle | Activity::Dead { fight: None, .. }
    )
}

/// The gathering under way, and until when: what the player set going, before a vein
/// it turned up or an errand meanwhile.
pub(crate) fn left_by(sim: &Sim) -> Option<(ActionId, Until)> {
    let world = &sim.world;
    let mut all = world.waiting().rev().chain([&world.activity]);
    all.find_map(|a| match a {
        Activity::Working(w) if sim.content.actions.get(w.action).gathers() => {
            Some((w.action, w.until))
        }
        _ => None,
    })
}

/// Notes the gathering that was under way (`left`, by [`left_by`]) if a command put
/// something else in its place.
pub(crate) fn note_left(sim: &mut Sim, left: Option<(ActionId, Until)>) {
    if left.is_some() && left_by(sim) != left {
        sim.world.gathering = left.map(|(action, _)| action);
    }
}

/// The gathering under way, as [`left_by`] has it, if more of it was asked for than the
/// attempt that ends now brings: so many that are done, or an errand, are over for good.
pub(crate) fn unfinished(sim: &Sim) -> Option<ActionId> {
    let (action, until) = left_by(sim)?;
    let more = match (until, &sim.world.activity) {
        (Until::Count(n), Activity::Working(w)) if w.action == action => {
            w.done.saturating_add(1) < n
        }
        (Until::Forever | Until::Count(_), _) => true,
        _ => false,
    };
    more.then_some(action)
}

/// Notes the gathering that was under way (`left`, by [`unfinished`]) if it stopped by
/// itself, and no other goes on. Only once [`ended`] had its say: it goes back to the one
/// before, never at once to the one that just stopped.
pub(crate) fn note_ended(sim: &mut Sim, left: Option<ActionId>) {
    if left.is_some() && left_by(sim).is_none() {
        sim.world.gathering = left;
    }
}

/// Gathering of `action` with no end, which uses nothing up.
fn gather(content: &Content, action: ActionId) -> Activity {
    Activity::Working(Work {
        action,
        target: None,
        timer: Countdown::new(1),
        until: Until::Forever,
        done: 0,
        step: None,
        upkeep: 0,
        rare: Picked::new(),
        without: content.actions.get(action).without.is_some(),
    })
}

/// The last gathering that was left or stopped by itself, to go on with no end.
pub(crate) fn gathering(sim: &Sim) -> Option<Activity> {
    let last = sim.world.gathering?;
    Some(gather(&sim.content, last))
}

/// What the character did ended by itself, whatever it was and why, and nothing
/// waited for it: it goes back to the last gathering that was left for something
/// else or stopped before ([`note_ended`]), if that can go on. This is the one rule for all endings
/// (`docs/design/actions-and-time.md`): the time loop and `Sim::run` ask for it when
/// the character has become idle, so no work has to.
pub(crate) fn ended(sim: &mut Sim, sink: &mut dyn Sink) {
    let Some(work) = gathering(sim) else {
        return;
    };
    if go_back(sim, vec![work], sink).is_ok()
        && let Some(to) = sim.world.activity.action()
    {
        sink.push(Event::WentBack { to });
    }
}

/// What the character goes on with once the `job` begun now is over, or for none what
/// it does now: what an errand took the place of, else the last gathering, if it can
/// go on. None for gathering with no end.
#[must_use]
pub fn then(sim: &Sim, job: Option<(ActionId, Until)>) -> Option<Activity> {
    let world = &sim.world;
    let (doing, waits, last) = match (job, &world.activity) {
        (Some(job), _) => {
            let errand = job.1 == Until::Due;
            let waits = errand.then(|| back_now(sim, |a| a.action() == Some(job.0)));
            let left = left_by(sim).filter(|&left| left != job);
            let left = left.map(|(action, _)| action);
            (Some(job), waits, left.or(world.gathering))
        }
        (None, Activity::Idle) => return None,
        (None, now) => {
            let doing = match now {
                Activity::Working(work) => Some((work.action, work.until)),
                _ => None,
            };
            let waits = world.waiting().cloned().collect();
            (doing, Some(waits), world.gathering)
        }
    };
    if let Some(next) = waits.and_then(|all| all.into_iter().next()) {
        return Some(next);
    }
    let gathers = |a| sim.content.actions.get(a).gathers();
    if doing.is_some_and(|(action, until)| until == Until::Forever && gathers(action)) {
        return None;
    }
    let last = last?;
    let can = sim.plan(last, None).is_ok_and(|p| p.missing.is_empty());
    // With its vein empty, the rock.
    let to = if can {
        last
    } else {
        veins::face(&sim.content, last)?
    };
    Some(gather(&sim.content, to))
}

/// Whether something may wait for what the character does to be over: an errand, or
/// being dead.
pub(crate) fn is_waited_for(world: &World) -> bool {
    matches!(world.activity, Activity::Dead { .. }) || is_errand(world, &world.activity)
}

/// The most that waits for errands to be over.
const MOST_WAITING: usize = 8;

/// What an errand begun now goes back to, the next first: what is being done,
/// then what that would itself have gone back to. Left out are what can't go on
/// and the `same` errand asked for again.
pub(crate) fn back_now(sim: &Sim, same: impl Fn(&Activity) -> bool) -> Vec<Activity> {
    let world = &sim.world;
    let now = std::iter::once(&world.activity);
    let mut all: Vec<Activity> = now
        .chain(world.waiting())
        .filter(|a| again(sim, a).is_some() && !(is_errand(world, a) && same(a)))
        .cloned()
        .collect();
    // The last is what was set going first: it stays.
    while all.len() > MOST_WAITING {
        all.remove(all.len() - 2);
    }
    all
}

/// Whether an errand of this kind makes one: it is over once an attempt works, and a
/// miss tries again. Building goes on until the project is finished, and a round of
/// plots, trees or animals while its plan finds something due
/// ([`REFUSED_NOTHING_DUE`] ends it), as mining does while its vein has ore.
pub(crate) const fn one_is_all(def: &ActionDef) -> bool {
    !matches!(def.kind, ActionKind::Build | ActionKind::Tend) && def.vein.is_none()
}

/// The command that goes on with `activity`, for what is left of it: its work
/// from a fresh attempt, its fight from a new foe: with the great beast it was for
/// gone, from any of the place's, as after a win. None for a dish being learned,
/// which is done once, and for what is no work.
#[must_use]
pub fn again(sim: &Sim, activity: &Activity) -> Option<Command> {
    match activity {
        Activity::Working(work) => {
            let until = match work.until {
                Until::Count(n) => Until::Count(n.saturating_sub(work.done)),
                until => until,
            };
            let (action, target) = (work.action, work.target);
            if !work.rare.is_empty() {
                let with = work.rare.clone();
                return Some(Command::Rare(RareCmd::Use { action, with }));
            }
            let start = Command::Start {
                action,
                target,
                until,
            };
            kitchen::knows(&sim.content, &sim.world, action).then_some(start)
        }
        Activity::Fighting(fight) => Some(Command::Fight(FightCmd::Engage {
            area: fight.area,
            creature: fight.pick.filter(|&c| {
                let beast = hunt::fightable(&sim.content, &sim.world, (fight.area, c));
                beast.is_none_or(|here| here.is_ok())
            }),
        })),
        Activity::Idle | Activity::Dead { .. } => None,
    }
}

/// `Command::Start`: replaces what the character is doing with `action`,
/// its first attempt started.
/// `Until::Count(0)`, or a quality the target has already, starts nothing
/// and stops at once. An [`errand`] goes back to what it took the place of
/// when it is over; one asked for during another, to that one first.
pub(crate) fn start(
    sim: &mut Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    startable(sim, action, target, until)?;
    begin(sim, action, target, until, sink)
}

/// [`start`] of an action the player needn't know.
pub(crate) fn begin(
    sim: &mut Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    begin_with(sim, (action, target, until), Picked::new(), sink)
}

/// [`begin`] with the rare units picked for it.
pub(crate) fn begin_with(
    sim: &mut Sim,
    (action, target, until): (ActionId, Option<InstanceId>, Until),
    rare: Picked,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    ready(sim, (action, target, until), &rare)?;
    let there = |q| improve::quality(sim, action, target).is_some_and(|ql| ql >= q);
    if until == Until::Count(0) || matches!(until, Until::QlAtLeast(q) if there(q)) {
        let content = Arc::clone(&sim.content);
        combat::leave(&content, &mut sim.world, sink);
        sim.world.wait(Vec::new());
        let was = std::mem::take(&mut sim.world.activity).action();
        rarity::lose(&mut sim.world, was, sink);
        let why = StopReason::UntilMet;
        sink.push(Event::Stopped { why });
        return Ok(());
    }
    // What was chosen is remembered.
    let target = target.map(|id| sim.world.own(id));
    let mut rare = rare;
    for (what, _) in &mut rare {
        if let Holding::Instance(id) = what {
            *id = sim.world.own(*id);
        }
    }
    fires::stoke(sim, (action, target, until), &rare, sink);
    farm::pass_by(sim, action, until, sink);
    // Begun anew it uses what there is, whatever the work before did.
    let without = sim.world.activity.go_without(false);
    let plan = sim.plan_job((action, target, until), &rare)?;
    sim.world.activity.go_without(without);
    let work = Work {
        action,
        target,
        timer: Countdown::new(plan.steps),
        until,
        done: 0,
        step: plan.upgrade.map(|u| u.uses),
        upkeep: 0,
        rare,
        without: plan.without,
    };
    // What was under way before had its own luck.
    rarity::take_lucky(&mut sim.world);
    let content = Arc::clone(&sim.content);
    let waiting = if errand(&sim.world, &work) {
        back_now(
            sim,
            |a| matches!(a, Activity::Working(w) if (w.action, w.target) == (action, target)),
        )
    } else {
        Vec::new()
    };
    sim.world.wait(waiting);
    combat::leave(&content, &mut sim.world, sink);
    sim.world.activity = Activity::Working(work);
    buffs::settle(&mut sim.world);
    body::top_up(sim, sink);
    Ok(())
}

/// `Command::Stop`: back to idle, an errand too (already idle: nothing to do). A dead
/// character can't stop being dead.
pub(crate) fn stop(sim: &mut Sim, sink: &mut dyn Sink) -> Result<(), Refusal> {
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    let content = Arc::clone(&sim.content);
    combat::leave(&content, &mut sim.world, sink);
    sim.world.activity = Activity::Idle;
    sim.world.wait(Vec::new());
    rarity::take_lucky(&mut sim.world);
    Ok(())
}

/// The activity stops by itself, for `why`, and the next thing that can go on
/// does: what waits for it if it was an errand, the next first; then, for work at
/// a rock face, whatever the rock still offers ([`dig_on`]). Only with none of
/// these is the character idle, and then a [`Event::Stopped`] says why, and
/// [`ended`] takes it back to gathering. What
/// kept a thing from its best, or a dish from being cooked, is said in any
/// case. The work queue's next order
/// starts here once it lands (ticket T42).
fn halt(sim: &mut Sim, why: StopReason, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    combat::leave(&content, &mut sim.world, sink);
    let waiting = sim.world.take_waiting();
    let was = std::mem::take(&mut sim.world.activity);
    rarity::lose(&mut sim.world, was.action(), sink);
    let Activity::Working(work) = &was else {
        return sink.push(Event::Stopped { why });
    };
    if why != StopReason::UntilMet
        && let Some(&(what, _)) = work.rare.first()
        && let Some(item) = pass::item_of(&sim.world.bank, what)
    {
        let tier = pass::tier_of(&sim.world.bank, what);
        let why = why.clone();
        sink.push(Event::RareLeft { item, tier, why });
    }
    // An ore with no room is left in its vein, which is told as such.
    let ore = content.actions.get(work.action).vein.is_some();
    let left = ore && why == StopReason::BankFull;
    if left {
        veins::passed(&mut sim.world, work.action, false, sink);
    }
    let mut said = false;
    if !waiting.is_empty() && why != StopReason::UntilMet && !left {
        let held = work.target.and_then(|t| sim.world.bank.instances.get(&t));
        match (&why, held) {
            (StopReason::OutOfAny(tag) | StopReason::NoneAllowed(_, tag, _), Some(held)) => {
                let (item, tag) = (held.item, *tag);
                sink.push(Event::CantRestore { item, tag });
            }
            (_, Some(_)) => {}
            (_, None) => {
                sink.push(Event::Stopped { why: why.clone() });
                said = true;
            }
        }
    }
    let mut last = why;
    let errand = !waiting.is_empty();
    match go_back(sim, waiting, sink) {
        Ok(()) => return,
        Err(Some(why)) => (last, said) = (why, false),
        Err(None) => {}
    }
    let counted = matches!(work.until, Until::Count(n) if work.done >= n);
    if !errand && !counted {
        // So many were asked for, and the vein has no more.
        let short = matches!(work.until, Until::Count(_)) && veins::is_dry(sim, work.action);
        if short {
            last = StopReason::Rule(Cow::Borrowed(STOPPED_VEIN_EMPTY));
            sink.push(Event::Stopped { why: last.clone() });
            said = true;
        }
        match dig_on(sim, &was, sink) {
            Some(Ok(())) => return,
            Some(Err(refusal)) if last == StopReason::UntilMet || short => {
                last = stop_of(&refusal);
                said = false;
            }
            _ => {}
        }
    }
    if !said {
        // The errand's own end is no news beside what it did; this is.
        if errand && last == StopReason::UntilMet {
            last = StopReason::Rule(Cow::Borrowed(STOPPED_NOTHING_LEFT));
        }
        sink.push(Event::Stopped { why: last });
    }
}

/// The fight under way was an errand and is over: what waited for it goes on.
/// With nothing that can, that is said and the last gathering does ([`ended`]); with
/// none, the hunt goes on where it was.
pub(crate) fn fight_over(sim: &mut Sim, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    combat::leave(&content, &mut sim.world, sink);
    let waiting = sim.world.take_waiting();
    let was = std::mem::take(&mut sim.world.activity);
    rarity::lose(&mut sim.world, None, sink);
    let Err(why) = go_back(sim, waiting, sink) else {
        return;
    };
    let why = why.unwrap_or(StopReason::Rule(Cow::Borrowed(STOPPED_NOTHING_LEFT)));
    sink.push(Event::Stopped { why });
    ended(sim, sink);
    if sim.world.activity.is_idle()
        && let Some(Command::Fight(hunt)) = again(sim, &was)
        && let Err(why) = combat::apply(sim, &hunt, sink)
    {
        let why = stop_of(&why);
        sink.push(Event::Stopped { why });
    }
}

/// Goes on with the first of `waiting` that can; else says why the last one
/// can't, if it isn't that it was done already.
fn go_back(
    sim: &mut Sim,
    waiting: Vec<Activity>,
    sink: &mut dyn Sink,
) -> Result<(), Option<StopReason>> {
    let mut waiting = std::collections::VecDeque::from(waiting);
    let mut last = None;
    while let Some(next) = waiting.pop_front() {
        match resume(sim, &next, waiting.is_empty(), sink) {
            // It was done already: the one after it goes on.
            Ok(()) if sim.world.activity.is_idle() => {}
            Ok(()) => {
                let mut all = sim.world.take_waiting();
                if is_errand(&sim.world, &sim.world.activity) {
                    all.extend(waiting);
                }
                sim.world.wait(all);
                return Ok(());
            }
            Err(refusal) => {
                let why = stop_of(&refusal);
                if why != StopReason::UntilMet {
                    last = Some(why);
                }
            }
        }
    }
    Err(last)
}

/// Goes on with `next`, which waited for an errand to be over; else, if it is
/// the `last` that did and work at a rock face, with what the rock offers
/// ([`dig_on`]). Says why neither can be.
fn resume(sim: &mut Sim, next: &Activity, last: bool, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let begun = match again(sim, next) {
        Some(Command::Start {
            action,
            target,
            until,
        }) => begin(sim, action, target, until, sink).and_then(|()| match next {
            Activity::Working(work) if work.without => go_without(sim),
            _ => Ok(()),
        }),
        Some(Command::Fight(fight)) => match next {
            Activity::Fighting(in_camp) if in_camp.camp => {
                camps::back_in(sim, (in_camp, last), sink)
            }
            _ => combat::apply(sim, &fight, sink),
        },
        Some(Command::Rare(rare)) => rarity::apply(sim, &rare, sink),
        _ => Err(Refusal::Rule(REFUSED_NOTHING_DUE)),
    };
    let Err(why) = begun else {
        return Ok(());
    };
    if !last {
        return Err(why);
    }
    match dig_on(sim, next, sink) {
        Some(Ok(())) => Ok(()),
        // An open vein keeps a search from going on, but not the work.
        Some(Err(other)) if stop_of(&why) == StopReason::UntilMet => Err(other),
        _ => Err(why),
    }
}

/// The work just begun again uses none of its inputs, as before.
fn go_without(sim: &mut Sim) -> Result<(), Refusal> {
    sim.world.activity.go_without(true);
    let Activity::Working(work) = &sim.world.activity else {
        return Ok(());
    };
    let job = (work.action, work.target, work.until);
    let steps = sim.plan_job(job, &[])?.steps;
    if let Activity::Working(work) = &mut sim.world.activity {
        work.timer = Countdown::new(steps);
    }
    Ok(())
}

/// What goes on at the rock when `was`, work there, can't: the veins it may turn
/// to, which go back to it (a search's own vein, those a rock face has open);
/// else the rock face; else any vein open there the bank has room for. None for
/// work elsewhere.
fn dig_on(sim: &mut Sim, was: &Activity, sink: &mut dyn Sink) -> Option<Result<(), Refusal>> {
    let action = was.action()?;
    let face = veins::face(&sim.content, action)?;
    if turn(sim, (action, Until::Due), sink) {
        sim.world.wait(vec![was.clone()]);
        return Some(Ok(()));
    }
    let begun = begin(sim, face, None, Until::Forever, sink);
    if begun.is_err() && action != face && turn(sim, (face, Until::Forever), sink) {
        return Some(Ok(()));
    }
    Some(begun)
}

/// Mines `until` then the first vein that work of `action` may turn to and the
/// bank has room for: with none for the hardest ore, an easier one may have
/// some. Says whether there is one.
fn turn(sim: &mut Sim, (action, until): (ActionId, Until), sink: &mut dyn Sink) -> bool {
    for vein in veins::turn_to(sim, action) {
        match begin(sim, vein, None, until, sink) {
            Ok(()) => {
                veins::passed(&mut sim.world, vein, true, sink);
                return true;
            }
            Err(Refusal::BankFull) => veins::passed(&mut sim.world, vein, false, sink),
            Err(_) => {}
        }
    }
    false
}

/// Why work stops when its next attempt can't run.
#[must_use]
pub fn stop_of(refusal: &Refusal) -> StopReason {
    match *refusal {
        Refusal::NoTool(kind) => StopReason::NoTool(kind),
        Refusal::NoInputs(item) => StopReason::OutOfInputs(item),
        Refusal::NoneOf(tag) => StopReason::OutOfAny(tag),
        Refusal::NoInputsIn(item, band) => StopReason::OutOfInputsIn(item, band),
        Refusal::NoneIn(tag, band) => StopReason::OutOfAnyIn(tag, band),
        Refusal::NoneAllowed(taker, tag, off) => StopReason::NoneAllowed(taker, tag, off),
        Refusal::NoFuel(tag, off) => StopReason::OutOfFuel(tag, off),
        Refusal::BankFull => StopReason::BankFull,
        Refusal::Rule(combat::REFUSED_NO_WEAPON) => {
            StopReason::Rule(Cow::Borrowed(combat::STOPPED_NO_WEAPON))
        }
        Refusal::Rule(improve::REFUSED_AT_LIMIT) => improve::at_limit(),
        // As good as it was, and nothing makes it better.
        // An errand with nothing left to do, a project with no piece left.
        Refusal::Rule(
            improve::REFUSED_NOT_UPGRADABLE
            | REFUSED_NOTHING_DUE
            | projects::REFUSED_BUILT
            | roads::REFUSED_DONE
            | veins::REFUSED_NO_VEIN
            | veins::REFUSED_OPEN,
        ) => StopReason::UntilMet,
        _ => StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
    }
}

/// One completion of the action being worked: [`once`], then step 11 of
/// §9.2: `until` met stops; so does work that only finds, with no room for
/// one; else the tool is kept up if it is due, and a fresh plan stops work
/// that can't go on or starts the next attempt.
pub(crate) fn complete(sim: &mut Sim, sink: &mut dyn Sink) {
    let Activity::Working(work) = &sim.world.activity else {
        return;
    };
    let job = Job {
        action: work.action,
        target: work.target,
        until: work.until,
    };
    // Keeping its tool up, at its front, taught its own skill.
    let length = work.timer.length().saturating_sub(work.upkeep);
    match once(sim, job, Some(length), sink) {
        Ok(done) => {
            // A meal cooked, if there was none.
            body::top_up(sim, sink);
            next(sim, done, sink);
        }
        Err(why) => halt(sim, why, sink),
    }
}

/// What an attempt is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    /// The action.
    pub action: ActionId,
    /// The item it works on.
    pub target: Option<InstanceId>,
    /// When its work stops.
    pub until: Until,
}

/// An attempt done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Once {
    /// The plan it was rolled with.
    pub plan: Plan,
    /// Why its work stops after it, if it does.
    pub stop: Option<StopReason>,
    /// The tool and the work clothes that wore at it.
    pub wore: Vec<InstanceId>,
}

/// One attempt of `job` that took `length` steps (its plan's, if not given),
/// whatever the character is doing, in §9.2's fixed order; or why it can't
/// be, changing nothing:
///
/// 1. Plan the attempt that just ended (tool and takes as they are now).
/// 2. Inputs, tool and room present, and what was chosen for a dish not known
///    yet? If not, stop before any draw.
/// 3. Draw the completion's fixed six from `rng.work` (`success`, `ql`,
///    `rarity`, `again`, `output`, `count`), used or not.
/// 4. Success: never fails (nor does bringing a thing back to its best), or `d[0]` hits the plan's chance.
/// 5. Consume the inputs (rare units only on success, and then always): all on success, `fail_consumes` of each
///    (floored) on failure; none on a success whose `d[3]`, read from its
///    top, hits the plan's `refund`. The ware used stays ([`ware`]).
/// 6. On success, the outputs: each when `d[4]` hits its chance, its
///    count from `d[5]`, all at the quality `d[1]` rolls in the plan's
///    range, twice what stacks when `d[3]` hits the plan's `double`; then its
///    `extra` table's finds at the same quality, from `rng.loot`. A `Build`
///    of a project sets a piece of it instead, one of a road lays its load
///    (`roads::lay`), the grove's round does its job (`grove::work`), so does a
///    job on a plot (`farm::done`), and an upgrade works on its item
///    (`improve::apply`), a miss too.
///    An attempt at a rock face may uncover a vein, a search finds one
///    (`veins::turned`), a success on a trail finds a sign (`trail::sign`), and one may turn up a casket (`caskets::worked`).
/// 7. Rarity: of a lucky job that worked, one thing takes the tier `d[2]`
///    rolls (`crate::rarity`): the dearest that came, or the thing upgraded.
/// 8. Gain: the skill, its parent, characteristics and tool skill.
/// 9. Familiarity `+1`, except for bringing a thing back to its best; a recipe
///    not known until now is learned.
/// 10. The tool and the work clothes wear, by the attempt's length
///     (`gear::wear`).
pub(crate) fn once(
    sim: &mut Sim,
    job: Job,
    length: Option<u32>,
    sink: &mut dyn Sink,
) -> Result<Once, StopReason> {
    // 1. (Start refused an id the plan refuses: never here.)
    let rares = match &sim.world.activity {
        Activity::Working(work) if work.action == job.action => &work.rare[..],
        _ => &[],
    };
    let plan = sim
        .plan_job((job.action, job.target, job.until), rares)
        .map_err(|why| stop_of(&why))?;
    once_as(sim, (job, plan), length, sink)
}

/// [`once`] with its plan, made just now.
pub(crate) fn once_as(
    sim: &mut Sim,
    (job, plan): (Job, Plan),
    length: Option<u32>,
    sink: &mut dyn Sink,
) -> Result<Once, StopReason> {
    let Job {
        action,
        target,
        until,
    } = job;
    let content = Arc::clone(&sim.content);
    // One done beside a fight has no part in its luck, nor in rare units.
    let own = match &sim.world.activity {
        Activity::Working(work) if work.action == action => Some(work.rare.clone()),
        _ => None,
    };
    let rares = own.as_deref().unwrap_or_default();
    // 2.
    if let Some(refusal) = plan.missing.first() {
        return Err(stop_of(refusal));
    }
    if let Some(item) = kitchen::chosen_gone(sim, &plan) {
        return Err(StopReason::OutOfInputs(item));
    }
    let def = content.actions.get(action);
    let length = length.unwrap_or(plan.steps);
    // 3.
    let d = draws::<WORK_DRAWS>(&mut sim.world.rng.work).0;
    // 4.
    let restores = plan.restore.is_some();
    let success = def.never_fails || restores || ppb_hit(d[0], plan.chance);
    let world = &mut sim.world;
    // 7. What a lucky job gives, or passes on: the better one.
    let lucky = own.is_some() && rarity::take_lucky(world);
    let used = !rares.is_empty();
    let x = used.then(|| world.rng.rarity.next_u32());
    let luck = (lucky && !restores).then_some(d[2]);
    let rare = rare_tier(&content, &plan, (luck, x)).filter(|_| success);
    let mut gave = false;
    // 5.
    spend(&content, world, &plan, (success, d[3]), sink);
    // 6.
    let mut sale: Vec<(ItemId, Rarity, Lot)> = Vec::new();
    let first = world.next_instance;
    let stop = if let Some(job) = plan.plot {
        gave = success && farm::done(&content, world, &plan, (job, d), rare, sink);
        None
    } else if plan.upgrade.is_some() || restores {
        let stop = improve::apply(&content, world, &plan, (target, until), success, sink);
        if let (Some((tier, _)), Some(id), Some(up)) = (rare, target, plan.upgrade) {
            rarity::raise(&content, world, (id, up.limit), tier, sink);
            gave = true;
        }
        let there = |q: Ql| world.bank.instances.get(&target?).map(|i| i.ql >= q);
        let met = matches!(until, Until::QlAtLeast(q) if gave && there(q) == Some(true));
        stop.or_else(|| met.then_some(StopReason::UntilMet))
    } else if let Some(project) = def.project {
        let ql = plan.made(d[1]);
        let built = success && projects::set_piece(&content, world, project, ql, sink);
        built.then_some(StopReason::UntilMet)
    } else if content.road_of(action).is_some() {
        if success {
            let ql = plan::weighted(&plan.takes).unwrap_or_default();
            roads::lay(&content, world, action, ql, sink);
        }
        None
    } else if plan.grove.is_some() {
        if success {
            grove::work(&content, world, (def, &plan), d[1], sink);
        }
        None
    } else {
        if success {
            (gave, sale) = give(&content, world, &plan, (d, rare), sink);
        }
        None
    };
    autosell::things(sim, action, first, sink);
    for (item, rarity, units) in sale {
        autosell::units(sim, action, (item, rarity), vec![units], sink);
    }
    veins::turned(sim, action, (success, d[4], plan.tool_ql), sink);
    if success {
        let found = (action, plan.made(d[1]));
        trail::sign(&content, &mut sim.world, found, sink);
        caskets::worked(sim, action, length, sink);
    }
    let world = &mut sim.world;
    if success && def.herd.is_some() {
        let ql = ranch::work::quality_of(&plan, d[1]);
        ranch::work::done(&content, world, def, ql, sink);
    }
    world.stats.completions = world.stats.completions.saturating_add(1);
    sink.push(Event::Completed { action, success });
    let none = (lucky && !gave, used && success && !gave);
    came_to_nothing(def, action, none, sink);
    // 8.
    learn(&content, world, &plan, (success, length), sink);
    // 9.
    let new = !kitchen::knows(&content, world, action);
    if !restores {
        familiarity::add(world, action);
    }
    if new {
        kitchen::learned(world, action, sink);
    }
    // 10.
    let wore = wears(&content, world, &plan, length, sink);
    let stop = stop.or_else(|| met(def, until, (success, used, new)));
    Ok(Once { plan, stop, wore })
}

/// Says so when a lucky job, or the rare units used up for one that worked, gave nothing
/// rare.
fn came_to_nothing(
    def: &ActionDef,
    action: ActionId,
    (luck, passed): (bool, bool),
    sink: &mut dyn Sink,
) {
    if luck {
        sink.push(Event::LuckLost {
            action: Some(action),
        });
    }
    if passed && let Some(out) = def.outputs.first() {
        sink.push(Event::NotPassed { item: out.item });
    }
}

/// Why work done `until` then ends with an attempt that was a `success`, `used` rare
/// units, or was the first of a dish (`new`): Make 1 is done until it works once, a
/// dish cooked to learn it once at all.
fn met(
    def: &ActionDef,
    until: Until,
    (success, used, new): (bool, bool, bool),
) -> Option<StopReason> {
    let one = until == Until::Due && one_is_all(def) && (success || new);
    (one || used && success).then_some(StopReason::UntilMet)
}

/// Step 10: the tool and the work clothes of `plan` wear by `length`. Says them, by
/// the numbers they have from now on.
fn wears(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    length: u32,
    sink: &mut dyn Sink,
) -> Vec<InstanceId> {
    let clothes = wardrobe::worn(content, world, content.actions.get(plan.action));
    let used = plan.tool.into_iter().chain(clothes);
    used.map(|id| gear::wear(content, world, id, length, sink))
        .collect()
}

/// Step 7: the tier a success of `plan` gives one thing, and how: by the draw
/// `luck` of a lucky job, or passed on by the draw `x` of one with rare units;
/// the better of the two.
fn rare_tier(
    content: &Content,
    plan: &Plan,
    (luck, x): (Option<u32>, Option<u32>),
) -> Option<(Rarity, How)> {
    let def = content.actions.get(plan.action);
    let luck = luck.map(|draw| {
        // A job on a plot always has something to give.
        let chance = match plan.plot {
            Some(_) => plan.chance,
            None => loot::job_chance(content, def, plan.chance),
        };
        (rarity::tier(content, chance, draw), How::Luck)
    });
    let passed = x.and_then(|x| Some((pass::roll(plan.rare.passes, x)?, How::Passed)));
    match (luck, passed) {
        (Some(luck), Some(passed)) if passed.0 > luck.0 => Some(passed),
        (luck, passed) => luck.or(passed),
    }
}

/// Step 5: uses up the inputs of `plan`, whose attempt was a `success` or not
/// and drew `again`; its ware stays.
fn spend(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    (success, again): (bool, u32),
    sink: &mut dyn Sink,
) {
    let def = content.actions.get(plan.action);
    let given_back = success && ppb_hit(!again, plan.refund);
    for take in &plan.takes {
        let count = u64::from(take.count);
        let n = match (success, given_back) {
            // Rare units are used up by the try that works, and only by it.
            _ if is_rare(world, &take.from) => count * u64::from(success),
            (_, true) => 0,
            (true, _) => count,
            (false, _) => def.fail_consumes.apply(count),
        };
        if n > 0 {
            use_up(world, take, n, sink);
        }
    }
    if let Some(ware) = &plan.ware {
        ware::used(world, ware, sink);
    }
}

/// Step 8: what an attempt of `length` steps, a `success` or not, teaches; and
/// what the rare units used up do.
pub(crate) fn learn(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    (success, length): (bool, u32),
    sink: &mut dyn Sink,
) {
    let (skill, pre_tool) = if success {
        (plan.gain, plan.pre_tool.0)
    } else {
        (plan.gain_fail, plan.pre_tool.1)
    };
    // A meal eaten or ended since it started changed the next attempt's
    // length, not this one's: skill is gained for the time it took.
    let for_its_time = |p: Pts| {
        let of = u64::from(plan.steps.max(1));
        let by = mul_div(u64::from(p.0), u64::from(length), of);
        Pts(u32::try_from(by).unwrap_or(u32::MAX))
    };
    let gains = Gains {
        skill: for_its_time(skill),
        pre_tool: for_its_time(pre_tool),
        lesson: Lesson::Work(plan.difficulty),
    };
    let def = content.actions.get(plan.action);
    gain::award(content, world, def.skill, plan.tool_skill, gains, sink);
    fires::teach(content, world, def, gains, sink);
    if success {
        pass::teach(content, world, plan, plan.rare.lesson, sink);
    }
}

/// Whether an input's units are rare ones, which only the player picks.
fn is_rare(world: &World, from: &Source) -> bool {
    match from {
        Source::Stack(key) => !key.is_plain(),
        Source::Instances(ids) => ids.iter().any(|id| {
            let held = world.bank.instances.get(id);
            held.is_some_and(|i| i.rarity != Rarity::Common)
        }),
    }
}

/// Step 5: uses up `n` units of one input. Of instances a failure takes
/// the last it would.
pub(crate) fn use_up(world: &mut World, take: &Take, n: u64, sink: &mut dyn Sink) {
    match &take.from {
        Source::Stack(key) => {
            world.bank.take_as(*key, n, take.way);
            sink.push(Event::Used {
                key: *key,
                count: n,
            });
        }
        Source::Instances(ids) => {
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            for id in ids.iter().rev().take(n) {
                if let Some(instance) = world.bank.instances.remove(id) {
                    let key = StackKey {
                        rarity: instance.rarity,
                        ..StackKey::common(instance.item)
                    };
                    sink.push(Event::Used { key, count: 1 });
                }
            }
        }
    }
}

/// How many a success brings of `out` by the raw draws of its chance and its count,
/// before anything the player has betters it.
#[must_use]
pub fn brought(out: &Output, (chance, count): (u32, u32)) -> u64 {
    if !ppb_hit(chance, out.chance) {
        return 0;
    }
    span(count, u64::from(out.count.0), u64::from(out.count.1))
}

/// Step 6: what a success pays, its outputs into the bank (the plan checked the room
/// for each at its most, or what gathering has none for goes to the hold), then its
/// finds, then the one that is `rare`, room or not. Says whether something came
/// out rare, and the units that are to be sold instead ([`autosell`]).
fn give(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    (d, rare): ([u32; WORK_DRAWS], Option<(Rarity, How)>),
    sink: &mut dyn Sink,
) -> (bool, Vec<(ItemId, Rarity, Lot)>) {
    let def = content.actions.get(plan.action);
    let ql = plan.made(d[1]);
    let mut sale = Vec::new();
    let double = ppb_hit(d[3], plan.double);
    if let Some(coins) = pay::paid(content, world, def, ql, (d[5], d[4])) {
        let coins = Coins(coins.0.saturating_mul(if double { 2 } else { 1 }));
        world.coins = Coins(world.coins.0.saturating_add(coins.0));
        let action = plan.action;
        // Of a small pay only every few a copper.
        if coins.0 > 0 {
            sink.push(Event::Paid { action, coins });
        }
    }
    let mut made: Vec<Drop> = Vec::new();
    let mut lump = None;
    for out in &def.outputs {
        let n = brought(out, (d[4], d[5]));
        if n == 0 {
            continue;
        }
        let twice = double && content.items.get(out.item).stack;
        let mut n = if twice { n.saturating_mul(2) } else { n };
        if let Some(vein) = plan.vein {
            n = n.min(vein.left.into());
            let n = u32::try_from(n).unwrap_or(1);
            if veins::taken(world, plan.action, n, sink) {
                lump = content.tuning.seams.item;
            }
        }
        made.push(Drop {
            item: out.item,
            count: n,
            ql,
            top: plan.ql.1,
        });
    }
    let mut finds: Vec<Drop> = Vec::new();
    let times = if double && def.only_finds() { 2 } else { 1 };
    for table in std::iter::repeat_n(def.extra, times).flatten() {
        finds.extend(loot::rolled(content, world, table, Mult::ONE, (ql, ql)));
    }
    let best = rare.and_then(|(tier, how)| {
        // What is passed on goes to what was made of it.
        let drop = if how == How::Passed {
            rarity::dearest(content, &mut [&mut made])
        } else {
            rarity::dearest(content, &mut [&mut made, &mut finds])
        };
        Some((drop?, tier, how))
    });
    // A pure seam's lump has no part in the luck above.
    finds.extend(lump.map(|item| Drop {
        item,
        count: 1,
        ql,
        top: plan.ql.1,
    }));
    for out in made {
        let n = out.count;
        if content.items.get(out.item).stack {
            let kind = (out.item, Rarity::Common);
            // What is sold never needs room.
            let key = if autosell::sells(content, world, plan.action, kind, ql) {
                sale.push((out.item, Rarity::Common, Lot::of(n, ql)));
                StackKey::common(out.item)
            } else if def.gathers_on() {
                hold::bring_in(content, world, (out.item, ql), n, sink);
                continue;
            } else {
                world.bank.put(out.item, Rarity::Common, n, ql)
            };
            world.stats.got = world.stats.got.saturating_add(n);
            records::got(world, out.item, n, ql);
            sink.push(Event::Got { key, count: n, ql });
        } else {
            for _ in 0..n {
                let instance = world.new_instance();
                world
                    .bank
                    .instances
                    .insert(instance, Instance::new(out.item, ql));
                gear::take_up(content, world, instance);
                world.stats.made = world.stats.made.saturating_add(1);
                records::got(world, out.item, 1, ql);
                sink.push(Event::Made {
                    instance,
                    item: out.item,
                    ql,
                });
            }
        }
    }
    loot::bring(content, world, finds, false, sink);
    if let Some((drop, tier, how)) = best {
        let found = (drop.item, tier, drop.top);
        if autosell::sells_rare(content, world, plan.action, found) {
            autosell::rare(content, world, found, how, sink);
            sale.push((drop.item, tier, Lot::of(1, drop.top)));
        } else {
            rarity::add(content, world, found, how, sink);
        }
    }
    (best.is_some(), sale)
}

/// Step 11: count the completion; stop when `until` is met, for `stop` or
/// when the next attempt can't run; else start it, after keeping up the tool
/// and the work clothes of the attempt that is `done`. Butchering with no
/// end goes on with the next kind of corpse when one runs out, and laying a
/// road with another road.
fn next(sim: &mut Sim, done: Once, sink: &mut dyn Sink) {
    let Once {
        plan: was,
        stop,
        wore,
    } = done;
    let Activity::Working(work) = &mut sim.world.activity else {
        return;
    };
    work.done = work.done.saturating_add(1);
    if let Until::Count(n) = work.until
        && work.done >= n
    {
        return halt(sim, StopReason::UntilMet, sink);
    }
    if let Some(why) = stop {
        return halt(sim, why, sink);
    }
    let (target, until) = (work.target, work.until);
    let rare = work.rare.clone();
    // A vein found is mined, then this goes on. One left from before waits until
    // an ore never found yet turns up.
    if !veins::seeks_new(sim, was.action) && turn(sim, (was.action, Until::Due), sink) {
        return;
    }
    let content = Arc::clone(&sim.content);
    let upkeep = improve::upkeep(sim, wore, sink);
    let mut action = was.action;
    if sim.content.actions.get(action).kind == ActionKind::Butcher
        && until == Until::Forever
        && sim.plan(action, None).is_ok_and(|p| !p.missing.is_empty())
    {
        action = butchery::best(sim).unwrap_or(action);
    }
    // A grade laid to its end, or what it takes used up: another road.
    if until == Until::Forever && rare.is_empty() && content.road_of(action).is_some() {
        match roads::go_on(sim, action) {
            Ok(next) => action = next,
            Err(why) => return halt(sim, why, sink),
        }
    }
    fires::stoke(sim, (action, target, until), &rare, sink);
    farm::pass_by(sim, action, until, sink);
    let mut plan = sim.plan_job((action, target, until), &rare);
    if until == Until::Due
        && plan.as_ref().is_ok_and(|p| !p.missing.is_empty())
        && let Some(other) = farm::turn(sim, action)
    {
        // A round of the fields goes on in the garden, and back.
        action = other;
        plan = sim.plan_job((action, target, until), &rare);
    }
    let Ok(plan) = plan else {
        return halt(
            sim,
            StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
            sink,
        );
    };
    if let Some(refusal) = plan.missing.first() {
        return halt(sim, stop_of(refusal), sink);
    }
    if plan.without
        && let Some(last) = was.takes.last()
        && let Some(lacks) = plan::ran_out(sim, action)
    {
        sink.push(Event::WentWithout {
            item: last.item,
            why: stop_of(&lacks),
        });
    }
    let Activity::Working(mut work) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    work.action = action;
    work.timer = Countdown::new(plan.steps.saturating_add(upkeep));
    work.step = plan.upgrade.map(|u| u.uses);
    // What has run out is not taken up again by itself.
    work.without = plan.without;
    work.upkeep = upkeep;
    sim.world.activity = Activity::Working(work);
    buffs::settle(&mut sim.world);
}
