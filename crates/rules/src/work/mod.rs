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

use crate::combat;
use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::event::{Event, Sink, StopReason};
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::luck::{WORK_DRAWS, draws, ppb_hit, span};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Activity, Instance, Rarity, StackKey, Until, Work, World};
use crate::time::Hooks;
use crate::units::Ql;

use gain::Gains;

/// The activity's clocks in the time loop: the attempt being worked, the
/// rest being caught, the time until a dead character is back.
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
        Activity::Resting { timer, .. } | Activity::Dead { timer } => u64::from(timer.remaining()),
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
        Activity::Resting { timer, .. } | Activity::Dead { timer } => {
            timer.advance(n);
        }
        Activity::Fighting(fight) => combat::elapse(fight, n),
        Activity::Idle => {}
    }
}

/// What ran out: an attempt completes; a fight's swing or spawn fires; a
/// rest ends with stamina full and resumes what it paused; a dead
/// character is back, idle.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    match std::mem::take(&mut sim.world.activity) {
        working @ Activity::Working(_) => {
            sim.world.activity = working;
            complete(sim, sink);
        }
        Activity::Resting { then, .. } => {
            sim.world.body.stamina = Ql::MAX;
            sim.world.activity = *then;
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
/// its first attempt started (after a rest, with no stamina left).
/// `Until::Count(0)` starts nothing and stops at once.
pub(crate) fn start(
    sim: &mut Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    startable(sim, action, target)?;
    if until == Until::Count(0) {
        halt(sim, StopReason::UntilMet, sink);
        return Ok(());
    }
    let plan = sim.plan(action, target)?;
    let work = Activity::Working(Work {
        action,
        target,
        timer: Countdown::new(plan.steps),
        until,
        done: 0,
        step: None,
    });
    sim.world.activity = rest_first(&sim.content, &sim.world, work);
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

/// `work`, or with no stamina left a rest first and then `work` (the
/// threshold "rest at 0 stamina", checked right after the cost that
/// reached it: §4.4, invariant 3).
fn rest_first(content: &Content, world: &World, work: Activity) -> Activity {
    if world.body.stamina > Ql::ZERO {
        return work;
    }
    Activity::Resting {
        timer: Countdown::new(content.tuning.body.rest.max(1)),
        then: Box::new(work),
    }
}

/// Why work stops when its next attempt can't run: a missing tool after
/// a break says the tool broke.
fn stop_of(refusal: &Refusal, broke: Option<ItemId>) -> StopReason {
    match *refusal {
        Refusal::NoTool(kind) => broke.map_or(StopReason::NoTool(kind), StopReason::ToolBroke),
        Refusal::NoInputs(item) => StopReason::OutOfInputs(item),
        Refusal::BankFull => StopReason::BankFull,
        _ => StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
    }
}

/// One completion of the action being worked, in §9.2's fixed order:
///
/// 1. Plan the attempt that just ended (tool and takes as they are now).
/// 2. Inputs, tool and room present? If not, stop before any draw.
/// 3. Draw the completion's fixed six from `rng.work` (`success`, `ql`,
///    `rarity`, `fail_kind`, `output`, `count`), used or not.
/// 4. Success: never fails, or `d[0]` hits the plan's chance.
/// 5. Consume the inputs: all on success, `fail_consumes` of each
///    (floored) on failure.
/// 6. On success, the outputs: each when `d[4]` hits its chance, its
///    count from `d[5]`, all at the quality `d[1]` rolls in the plan's
///    range. (Extra loot and effects come with their systems.)
/// 7. Rarity: a spark's roll from `d[2]` (ticket T40; nothing yet).
/// 8. Gain: the skill, its parent, characteristics and tool skill.
/// 9. Familiarity `+1`.
/// 10. Tool wear; at 100 damage the tool breaks.
/// 11. Stamina and hunger costs.
/// 12. Next: `until` met stops; else a fresh plan, which stops work that
///     can't go on (a broken tool with no other of its kind says
///     `ToolBroke`) or starts the next attempt, after a rest when stamina
///     ran out.
pub(crate) fn complete(sim: &mut Sim, sink: &mut dyn Sink) {
    let Activity::Working(work) = &sim.world.activity else {
        return;
    };
    let (action, target) = (work.action, work.target);
    let content = Arc::clone(&sim.content);
    let def = content.actions.get(action);
    // 1. (Start refused an id the plan refuses: never here.)
    let Ok(plan) = sim.plan(action, target) else {
        sim.world.activity = Activity::Idle;
        return;
    };
    // 2.
    if let Some(refusal) = plan.missing.first() {
        return halt(sim, stop_of(refusal, None), sink);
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
    if success {
        give(&content, world, def, &plan, d, sink);
    }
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
    gain::award(&content, world, def.skill, plan.tool_skill, gains, sink);
    // 9.
    familiarity::add(world, action);
    // 10.
    let broke = match (plan.tool, &def.tool) {
        (Some(tool), Some(used)) => {
            tools::wear_out(&content.tuning.core, world, tool, used.wear, sink)
        }
        _ => None,
    };
    // 11.
    world.body.stamina = world.body.stamina.sub_floor(def.stamina);
    world.body.hunger = world.body.hunger.add_capped(def.hunger);
    // 12.
    next(sim, action, broke, sink);
}

/// Step 5: uses up `n` units of one input. Of instances a failure takes
/// the worst: they are picked best first.
fn use_up(world: &mut World, from: &Source, n: u64, sink: &mut dyn Sink) {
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
/// for each at its most).
fn give(
    content: &Content,
    world: &mut World,
    def: &ActionDef,
    plan: &Plan,
    d: [u32; WORK_DRAWS],
    sink: &mut dyn Sink,
) {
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
}

/// Step 12: count the completion; stop when `until` is met or the next
/// attempt can't run; else start it, after a rest when stamina ran out.
fn next(sim: &mut Sim, action: ActionId, broke: Option<ItemId>, sink: &mut dyn Sink) {
    let Activity::Working(work) = &mut sim.world.activity else {
        return;
    };
    work.done = work.done.saturating_add(1);
    if let Until::Count(n) = work.until
        && work.done >= n
    {
        return halt(sim, StopReason::UntilMet, sink);
    }
    let target = work.target;
    let Ok(plan) = sim.plan(action, target) else {
        return halt(
            sim,
            StopReason::Rule(Cow::Borrowed(STOPPED_REQUIREMENT)),
            sink,
        );
    };
    if let Some(refusal) = plan.missing.first() {
        return halt(sim, stop_of(refusal, broke), sink);
    }
    let Activity::Working(mut work) = std::mem::take(&mut sim.world.activity) else {
        return;
    };
    work.timer = Countdown::new(plan.steps);
    sim.world.activity = rest_first(&sim.content, &sim.world, Activity::Working(work));
}
