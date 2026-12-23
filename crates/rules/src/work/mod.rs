//! The activity system (`docs/architecture.md` §9): starting and stopping
//! actions, and one completion in a fixed order.
//!
//! Every skill trains through this one engine. An attempt's numbers come
//! from [`Plan`] (`Sim::plan`), the same code the UI's cards read; when an
//! attempt's `Countdown` runs out, [`complete`] rolls it in the twelve
//! steps of §9.2. The formulas live in `check` (effective skill, chance),
//! `gain`, `quality`, `tools` (speed, wear) and `familiarity`.

pub mod check;
pub mod familiarity;
pub mod gain;
pub mod plan;
pub mod quality;
pub mod tools;

pub use plan::{Plan, Source, Take};

use std::borrow::Cow;
use std::sync::Arc;

use shuyi_core::timer::Countdown;

use crate::body;
use crate::combat;
use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::event::{Event, Sink, StopReason};
use crate::gear;
use crate::ids::{ActionId, InstanceId};
use crate::improve;
use crate::kitchen;
use crate::loot;
use crate::luck::{WORK_DRAWS, draws, ppb_hit, span};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Activity, Instance, Rarity, StackKey, Until, Work, World};
use crate::time::Hooks;

use crate::units::{Mult, Pts, mul_div};

use gain::Gains;

/// The activity's clocks in the time loop: the attempt being worked, the
/// time until a dead character is back.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// The text key of a stop because a requirement, station or target the
/// action needs went away while it ran.
pub const STOPPED_REQUIREMENT: &str = "stopped.requirement_lost";

/// Steps until the activity's timer runs out (0: now); never for idle.
/// A fight's clocks are the combat system's (`combat::next_due`).
fn next_due(sim: &Sim) -> u64 {
    match &sim.world.activity {
        Activity::Working(w) => u64::from(w.timer.remaining()),
        Activity::Dead { timer } => u64::from(timer.remaining()),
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
        Activity::Dead { timer } => {
            timer.advance(n);
        }
        Activity::Fighting(fight) => combat::elapse(fight, n),
        Activity::Idle => {}
    }
}

/// What ran out: an attempt completes; a fight's swing or spawn fires; a
/// dead character is back, idle.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    match std::mem::take(&mut sim.world.activity) {
        working @ Activity::Working(_) => {
            sim.world.activity = working;
            complete(sim, sink);
        }
        Activity::Dead { .. } | Activity::Idle => {}
        fighting @ Activity::Fighting(_) => {
            sim.world.activity = fighting;
            combat::fire(sim, sink);
        }
    }
}

/// Whether `action` can be started now (`target` for the actions that
/// work on an item), changing nothing: the first of its plan's `missing`.
pub(crate) fn startable(
    sim: &Sim,
    action: ActionId,
    target: Option<InstanceId>,
) -> Result<(), Refusal> {
    if action.0 >= sim.content.actions.len() {
        return Err(Refusal::Unknown);
    }
    if !kitchen::knows(&sim.content, &sim.world, action) {
        return Err(Refusal::Rule(kitchen::NOT_LEARNED));
    }
    ready(sim, action, target)
}

/// [`startable`], known or not: a dish is cooked once to learn it.
fn ready(sim: &Sim, action: ActionId, target: Option<InstanceId>) -> Result<(), Refusal> {
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    let plan = sim.plan(action, target)?;
    match plan.missing.into_iter().next() {
        Some(refusal) => Err(refusal),
        None => Ok(()),
    }
}

/// `Command::Start`: replaces what the character is doing with `action`,
/// its first attempt started.
/// `Until::Count(0)` starts nothing and stops at once.
pub(crate) fn start(
    sim: &mut Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    startable(sim, action, target)?;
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
    ready(sim, action, target)?;
    if until == Until::Count(0) {
        halt(sim, StopReason::UntilMet, sink);
        return Ok(());
    }
    let plan = sim.plan(action, target)?;
    sim.world.activity = Activity::Working(Work {
        action,
        target,
        timer: Countdown::new(plan.steps),
        until,
        done: 0,
        step: None,
        upkeep: 0,
    });
    body::top_up(sim, sink);
    Ok(())
}

/// `Command::Stop`: back to idle (already idle: nothing to do). A dead
/// character can't stop being dead.
pub(crate) fn stop(sim: &mut Sim, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    if matches!(sim.world.activity, Activity::Dead { .. }) {
        return Err(Refusal::Busy);
    }
    sim.world.activity = Activity::Idle;
    Ok(())
}

/// The activity stops by itself, for `why`. The work queue's next order
/// starts here once it lands (ticket T42); until then, idle.
fn halt(sim: &mut Sim, why: StopReason, sink: &mut dyn Sink) {
    sim.world.activity = Activity::Idle;
    sink.push(Event::Stopped { why });
}

/// Why work stops when its next attempt can't run.
#[must_use]
pub fn stop_of(refusal: &Refusal) -> StopReason {
    match *refusal {
        Refusal::NoTool(kind) => StopReason::NoTool(kind),
        Refusal::NoInputs(item) => StopReason::OutOfInputs(item),
        Refusal::NoneOf(tag) => StopReason::OutOfAny(tag),
        Refusal::BankFull => StopReason::BankFull,
        _ => StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
    }
}

/// One completion of the action being worked, in §9.2's fixed order:
///
/// 1. Plan the attempt that just ended (tool and takes as they are now).
/// 2. Inputs, tool and room present, and what was chosen for a dish not known
///    yet? If not, stop before any draw.
/// 3. Draw the completion's fixed six from `rng.work` (`success`, `ql`,
///    `rarity`, `fail_kind`, `output`, `count`), used or not.
/// 4. Success: never fails, or `d[0]` hits the plan's chance.
/// 5. Consume the inputs: all on success, `fail_consumes` of each
///    (floored) on failure.
/// 6. On success, the outputs: each when `d[4]` hits its chance, its
///    count from `d[5]`, all at the quality `d[1]` rolls in the plan's
///    range; then its `extra` table's finds at the same quality, from
///    `rng.loot`. (Effects come with their systems.)
/// 7. Rarity: a spark's roll from `d[2]` (ticket T40; nothing yet).
/// 8. Gain: the skill, its parent, characteristics and tool skill.
/// 9. Familiarity `+1`; a recipe not known until now is learned.
/// 10. Tool wear, by the attempt's length (`gear::wear`).
/// 11. Next: `until` met stops; so does work that only finds, with no
///     room for one; else the tool is kept up if it is due, and a fresh plan
///     stops work that can't go on or starts the next attempt.
pub(crate) fn complete(sim: &mut Sim, sink: &mut dyn Sink) {
    let Activity::Working(work) = &sim.world.activity else {
        return;
    };
    let (action, target) = (work.action, work.target);
    // Keeping its tool up, at its front, taught its own skill.
    let length = work.timer.length().saturating_sub(work.upkeep);
    let content = Arc::clone(&sim.content);
    let def = content.actions.get(action);
    // 1. (Start refused an id the plan refuses: never here.)
    let Ok(plan) = sim.plan(action, target) else {
        sim.world.activity = Activity::Idle;
        return;
    };
    // 2.
    if let Some(refusal) = plan.missing.first() {
        return halt(sim, stop_of(refusal), sink);
    }
    if let Some(item) = kitchen::chosen_gone(sim, &plan) {
        return halt(sim, StopReason::OutOfInputs(item), sink);
    }
    // 3.
    let d = draws::<WORK_DRAWS>(&mut sim.world.rng.work).0;
    // 4.
    let success = def.never_fails || ppb_hit(d[0], plan.chance);
    let world = &mut sim.world;
    // 5.
    for take in &plan.takes {
        let count = u64::from(take.count);
        let n = if success {
            count
        } else {
            def.fail_consumes.apply(count)
        };
        if n > 0 {
            use_up(world, &take.from, n, sink);
        }
    }
    // 6.
    let room = !success || give(&content, world, def, &plan, d, sink);
    world.stats.completions = world.stats.completions.saturating_add(1);
    sink.push(Event::Completed { action, success });
    // 7. Rarity sparks: ticket T40 (`d[2]` is kept for it).
    // 8.
    let gains = if success {
        Gains {
            skill: plan.gain,
            pre_tool: plan.pre_tool.0,
        }
    } else {
        Gains {
            skill: plan.gain_fail,
            pre_tool: plan.pre_tool.1,
        }
    };
    // A meal eaten or ended since it started changed the next attempt's
    // length, not this one's: skill is gained for the time it took.
    let for_its_time = |p: Pts| {
        let by = mul_div(
            u64::from(p.0),
            u64::from(length),
            u64::from(plan.steps.max(1)),
        );
        Pts(u32::try_from(by).unwrap_or(u32::MAX))
    };
    let gains = Gains {
        skill: for_its_time(gains.skill),
        pre_tool: for_its_time(gains.pre_tool),
    };
    gain::award(&content, world, def.skill, plan.tool_skill, gains, sink);
    // 9.
    let new = !kitchen::knows(&content, world, action);
    familiarity::add(world, action);
    if new {
        kitchen::learned(world, action, sink);
    }
    // 10.
    if let Some(tool) = plan.tool {
        gear::wear(&content, world, tool, length, sink);
    }
    // A meal cooked, if there was none.
    body::top_up(sim, sink);
    // 11.
    next(sim, &plan, room, sink);
}

/// Step 5: uses up `n` units of one input. Of instances a failure takes
/// the worst: they are picked best first.
pub(crate) fn use_up(world: &mut World, from: &Source, n: u64, sink: &mut dyn Sink) {
    match from {
        Source::Stack(key) => {
            world.bank.take(*key, n);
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

/// Step 6: a success's outputs into the bank (the plan checked the room
/// for each at its most), then its finds; `false` when work that
/// only finds had no room for one.
fn give(
    content: &Content,
    world: &mut World,
    def: &ActionDef,
    plan: &Plan,
    d: [u32; WORK_DRAWS],
    sink: &mut dyn Sink,
) -> bool {
    let ql = quality::roll(plan.target, plan.spread, d[1]);
    for out in &def.outputs {
        if !ppb_hit(d[4], out.chance) {
            continue;
        }
        let n = span(d[5], u64::from(out.count.0), u64::from(out.count.1));
        if n == 0 {
            continue;
        }
        if content.items.get(out.item).stack {
            let key = world.bank.put(out.item, Rarity::Common, n, ql);
            world.stats.got = world.stats.got.saturating_add(n);
            sink.push(Event::Got { key, count: n, ql });
        } else {
            for _ in 0..n {
                let instance = world.new_instance();
                world
                    .bank
                    .instances
                    .insert(instance, Instance::new(out.item, ql));
                world.stats.made = world.stats.made.saturating_add(1);
                sink.push(Event::Made {
                    instance,
                    item: out.item,
                    ql,
                });
            }
        }
    }
    // Beside what it makes, a find with no room is passed by.
    let room = def
        .extra
        .is_none_or(|table| loot::roll(content, world, table, (Mult::ONE, ql), sink));
    room || !def.only_finds()
}

/// Step 11: count the completion; stop when `until` is met, a find had no
/// `room` or the next attempt can't run; else start it, after keeping up the
/// tool of `was`, the attempt that ended.
fn next(sim: &mut Sim, was: &Plan, room: bool, sink: &mut dyn Sink) {
    let Activity::Working(work) = &mut sim.world.activity else {
        return;
    };
    work.done = work.done.saturating_add(1);
    if let Until::Count(n) = work.until
        && work.done >= n
    {
        return halt(sim, StopReason::UntilMet, sink);
    }
    if !room {
        return halt(sim, StopReason::BankFull, sink);
    }
    let target = work.target;
    let upkeep = improve::upkeep(sim, was.tool, sink);
    let Ok(plan) = sim.plan(was.action, target) else {
        return halt(
            sim,
            StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
            sink,
        );
    };
    if let Some(refusal) = plan.missing.first() {
        return halt(sim, stop_of(refusal), sink);
    }
    let Activity::Working(mut work) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    work.timer = Countdown::new(plan.steps.saturating_add(upkeep));
    work.upkeep = upkeep;
    sim.world.activity = Activity::Working(work);
}
