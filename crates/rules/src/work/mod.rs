//! The activity system (`docs/architecture.md` §9): starting and stopping
//! actions, and one completion in a fixed order.
//!
//! Ticket 0204 makes time do something: `Start` checks the action can run
//! and starts an attempt's `Countdown`; when it runs out, a stand-in
//! [`complete`] consumes the inputs and gives the outputs at the action's
//! source cap (or the inputs' quality), then starts the next attempt.
//! There is no chance, gain, tool wear or speed yet: ticket 0205 replaces
//! `complete` with the twelve steps of §9.2.

pub mod check;
pub mod familiarity;
pub mod gain;
pub mod plan;
pub mod quality;
pub mod tools;

use shuyi_core::timer::Countdown;

use crate::content::kinds::action::{ActionDef, ActionKind, Input, Need};
use crate::event::{Event, Sink, StopReason};
use crate::ids::{ActionId, InstanceId, ItemId, TagId, ToolKind};
use crate::luck::{WORK_DRAWS, draws, ppb_hit, span};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Activity, Bank, Rarity, StackKey, Until, Work};
use crate::time::Hooks;
use crate::units::Ql;

/// The activity's clocks in the time loop: the attempt being worked, the
/// rest being caught, the time until a dead character is back.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Steps until the activity's timer runs out (0: now); never for idle.
/// A fight's clocks come with ticket 0208.
fn next_due(sim: &Sim) -> u64 {
    match &sim.world.activity {
        Activity::Working(w) => u64::from(w.timer.remaining()),
        Activity::Resting { timer, .. } | Activity::Dead { timer } => u64::from(timer.remaining()),
        Activity::Idle | Activity::Fighting(_) => u64::MAX,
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
        Activity::Idle | Activity::Fighting(_) => {}
    }
}

/// What ran out: an attempt completes, a rest resumes what it paused, a
/// dead character is back, idle.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    match std::mem::take(&mut sim.world.activity) {
        working @ Activity::Working(_) => {
            sim.world.activity = working;
            complete(sim, sink);
        }
        Activity::Resting { then, .. } => sim.world.activity = *then,
        Activity::Dead { .. } | Activity::Idle => {}
        fighting @ Activity::Fighting(_) => sim.world.activity = fighting,
    }
}

/// Why an attempt can't run now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blocked {
    /// No tool of the kind it requires.
    NoTool(ToolKind),
    /// An input is missing.
    NoInputs(ItemId),
    /// Its outputs don't fit.
    BankFull,
}

impl Blocked {
    fn refusal(self) -> Refusal {
        match self {
            Blocked::NoTool(k) => Refusal::NoTool(k),
            Blocked::NoInputs(i) => Refusal::NoInputs(i),
            Blocked::BankFull => Refusal::BankFull,
        }
    }

    fn stop(self) -> StopReason {
        match self {
            Blocked::NoTool(k) => StopReason::NoTool(k),
            Blocked::NoInputs(i) => StopReason::OutOfInputs(i),
            Blocked::BankFull => StopReason::BankFull,
        }
    }
}

/// One attempt, ready to complete: the bank with its inputs taken, what
/// was taken, and the outputs' quality.
struct Ready {
    bank: Bank,
    used: Vec<(StackKey, u64)>,
    ql: Ql,
}

/// The length of one attempt of `def`: its time, at least its least time
/// and at least 1 step (§4.4, invariant 4). Ticket 0205 adds speed.
fn attempt_steps(def: &ActionDef) -> u32 {
    def.time.max(def.min_time).max(1)
}

/// The item a missing tag input names: the tag's first item.
fn item_of_tag(sim: &Sim, tag: TagId) -> ItemId {
    sim.content
        .items_with_tag
        .get(&tag)
        .and_then(|items| items.first())
        .copied()
        .unwrap_or(ItemId(0))
}

/// Whether one attempt of `action` can run now, and if so the bank after
/// its inputs are taken (on a copy: nothing changes here). The room check
/// counts every output at its most, whatever its chance.
fn prepare(sim: &Sim, action: ActionId, def: &ActionDef) -> Result<Ready, Blocked> {
    let content = &sim.content;
    if let Some(tool) = &def.tool
        && tool.need == Need::Required
        && sim.world.bank.best_tool(content, tool.kind).is_none()
    {
        return Err(Blocked::NoTool(tool.kind));
    }
    let mut bank = sim.world.bank.clone();
    let mut used = Vec::with_capacity(def.inputs.len());
    let (mut ql_sum, mut units) = (0u64, 0u64);
    for input in &def.inputs {
        let (key, count) = match *input {
            Input::Item {
                item,
                count,
                min_ql,
            } => (
                bank.pick_item(item, u64::from(count), min_ql)
                    .ok_or(Blocked::NoInputs(item))?,
                u64::from(count),
            ),
            Input::Tag { tag, count, min_ql } => {
                let pin = sim.world.settings.pin(action, tag);
                (
                    bank.pick_tag(content, tag, u64::from(count), min_ql, pin)
                        .ok_or_else(|| Blocked::NoInputs(item_of_tag(sim, tag)))?,
                    u64::from(count),
                )
            }
        };
        let ql = bank.take(key, count);
        ql_sum = ql_sum.saturating_add(count.saturating_mul(u64::from(ql.0)));
        units = units.saturating_add(count);
        used.push((key, count));
    }
    let made_from = ql_sum
        .checked_div(units)
        .map_or(Ql::MIN_MADE, |q| Ql(u32::try_from(q).unwrap_or(u32::MAX)));
    let ql = def
        .source_cap
        .unwrap_or(made_from)
        .clamp(Ql::MIN_MADE, Ql::MAX);
    // Room: each new stack and each instance takes a slot.
    let mut new_slots = 0u64;
    let mut new_keys: Vec<StackKey> = Vec::new();
    for out in &def.outputs {
        if content.items.get(out.item).stack {
            let key = StackKey {
                item: out.item,
                rarity: Rarity::Common,
                tier: bank.tier_of(out.item, ql),
            };
            if !bank.stacks.contains_key(&key) && !new_keys.contains(&key) {
                new_keys.push(key);
                new_slots += 1;
            }
        } else {
            new_slots = new_slots.saturating_add(u64::from(out.count.0.max(out.count.1)));
        }
    }
    if !bank.has_room_for_instances(new_slots) {
        return Err(Blocked::BankFull);
    }
    Ok(Ready { bank, used, ql })
}

/// Whether `action` can be started now (`target` for the actions that
/// work on an item), changing nothing.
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
    let def = sim.content.actions.get(action);
    if matches!(
        def.kind,
        ActionKind::Improve | ActionKind::Repair | ActionKind::Enchant
    ) {
        // Working on an item comes with its system (tickets 0205, T19).
        return Err(Refusal::NotYet);
    }
    if let Some(t) = target
        && !sim.world.bank.instances.contains_key(&t)
    {
        return Err(Refusal::NoTarget);
    }
    if let Some(req) = sim.first_unmet(&def.requires) {
        return Err(Refusal::Locked(req.clone()));
    }
    if let Some(p) = def.station
        && !sim.has_station(p)
    {
        return Err(Refusal::NoStation(p));
    }
    prepare(sim, action, def)
        .map(|_| ())
        .map_err(Blocked::refusal)
}

/// `Command::Start`: replaces what the character is doing with `action`,
/// its first attempt started. `Until::Count(0)` starts nothing and stops
/// at once.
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
    let def = sim.content.actions.get(action);
    sim.world.activity = Activity::Working(Work {
        action,
        target,
        timer: Countdown::new(attempt_steps(def)),
        until,
        done: 0,
        step: None,
    });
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
/// starts here once it lands; until then, idle.
fn halt(sim: &mut Sim, why: StopReason, sink: &mut dyn Sink) {
    sim.world.activity = Activity::Idle;
    sink.push(Event::Stopped { why });
}

/// One completion of the action being worked: the stand-in of ticket 0204,
/// in §9.2's order without chance, gain, wear or costs.
///
/// 1. Can it run (tool, inputs, room)? If not, stop before any draw.
/// 2. Draw the completion's fixed six from `rng.work`.
/// 3. Consume the inputs; give each output (when `d[5]` hits its chance,
///    `d[1]` picking its count) at the source cap, else the inputs'
///    average quality, else the least made quality.
/// 4. Count it; stop when `until` is met or the next attempt can't run
///    (a threshold, checked right after the event: §4.4, invariant 3);
///    else start the next attempt.
pub(crate) fn complete(sim: &mut Sim, sink: &mut dyn Sink) {
    let Some(action) = sim.world.activity.action() else {
        return;
    };
    let content = sim.content.clone();
    let def = content.actions.get(action);
    let ready = match prepare(sim, action, def) {
        Ok(ready) => ready,
        Err(blocked) => return halt(sim, blocked.stop(), sink),
    };
    let d = draws::<WORK_DRAWS>(&mut sim.world.rng.work).0;
    let world = &mut sim.world;
    world.bank = ready.bank;
    for (key, count) in ready.used {
        sink.push(Event::Used { key, count });
    }
    for out in &def.outputs {
        if !ppb_hit(d[5], out.chance) {
            continue;
        }
        let n = span(d[1], u64::from(out.count.0), u64::from(out.count.1));
        if content.items.get(out.item).stack {
            if n == 0 {
                continue;
            }
            let key = world.bank.put(out.item, Rarity::Common, n, ready.ql);
            world.stats.got = world.stats.got.saturating_add(n);
            sink.push(Event::Got {
                key,
                count: n,
                ql: ready.ql,
            });
        } else {
            for _ in 0..n {
                let instance = world.new_instance();
                world
                    .bank
                    .instances
                    .insert(instance, crate::state::Instance::new(out.item, ready.ql));
                world.stats.made = world.stats.made.saturating_add(1);
                sink.push(Event::Made {
                    instance,
                    item: out.item,
                    ql: ready.ql,
                });
            }
        }
    }
    world.stats.completions = world.stats.completions.saturating_add(1);
    sink.push(Event::Completed {
        action,
        success: true,
    });
    let Activity::Working(work) = &mut world.activity else {
        return;
    };
    work.done = work.done.saturating_add(1);
    if let Until::Count(n) = work.until
        && work.done >= n
    {
        return halt(sim, StopReason::UntilMet, sink);
    }
    if let Err(blocked) = prepare(sim, action, def) {
        return halt(sim, blocked.stop(), sink);
    }
    if let Activity::Working(work) = &mut sim.world.activity {
        work.timer = Countdown::new(attempt_steps(def));
    }
}
