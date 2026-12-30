//! The only loop that moves time (`docs/architecture.md` §4.4): from event
//! to event, every system's clocks elapsing together, simultaneous events
//! firing in the fixed `ORDER`. Declared by ticket 0201 with every system's
//! hooks idle; ticket 0204 owns it.
//!
//! The invariants every system's hooks keep (each a review rule; together
//! they give the split law: any split of a span into `Advance`s gives the
//! same `state_hash` as one `Advance` of the whole):
//!
//! 1. Nothing changes between events, but for amounts that `elapse` lowers
//!    evenly. A rate is a `Countdown` that moves its value by one unit each
//!    time it runs out and starts again (healing), or such an amount, whose
//!    end `next_due` stops at (Rested). Either way, any split of the time
//!    gives the same result.
//! 2. Costs (wear) are paid at completions and swings, never per step.
//! 3. Thresholds (auto-eat, auto-heal, auto-flee, out of inputs) are checked right after the event that changed the
//!    value, never as a clock of their own.
//! 4. No clock restarts at 0: every attempt is at least 1 step, and
//!    validation refuses a duration of 0. (`advance_by` asserts it.)
//! 5. An attempt's length is fixed when it starts: a better tool equipped
//!    mid-attempt speeds the next one.
//! 6. `elapse` may read the activity (rarity counts only active steps):
//!    the activity changes only at a firing or a command, so it is
//!    constant inside a span. (`advance_by` asserts no clock is passed.)

use crate::event::Sink;
use crate::in_use::Ears;
use crate::sim::Sim;
use crate::units::Steps;
use crate::{
    body, buffs, draughts, farm, hunt, medicine, pets, projects, ranch, rarity, tales, tracks, work,
};

/// One system's clocks, as the time loop sees them.
#[derive(Clone, Copy)]
pub(crate) struct Hooks {
    /// Steps until this system's next event (>= 1), or `u64::MAX` when
    /// nothing is scheduled.
    pub next_due: fn(&Sim) -> u64,
    /// Moves this system's clocks `n` steps; nothing fires (`n <= next_due`).
    pub elapse: fn(&mut Sim, u64),
    /// Fires what is due now (its `next_due` is 0). May restart clocks,
    /// never at length 0.
    pub fire: fn(&mut Sim, &mut dyn Sink),
}

impl Hooks {
    /// A system with no clock: never due.
    pub const IDLE: Hooks = Hooks {
        next_due: never_due,
        elapse: no_elapse,
        fire: no_fire,
    };
}

fn never_due(_: &Sim) -> u64 {
    u64::MAX
}

fn no_elapse(_: &mut Sim, _: u64) {}

fn no_fire(_: &mut Sim, _: &mut dyn Sink) {}

/// The fixed firing order of simultaneous events. Part of the save
/// version: changing it changes replays.
pub(crate) const ORDER: [Hooks; 13] = [
    buffs::HOOKS,
    draughts::HOOKS,
    tales::HOOKS,
    body::HOOKS,
    rarity::HOOKS,
    pets::HOOKS,
    projects::HOOKS,
    farm::HOOKS,
    ranch::HOOKS,
    tracks::HOOKS,
    medicine::HOOKS,
    // Camps and great beasts.
    hunt::HOOKS,
    // The activity: work, fight, rest, dead.
    work::HOOKS,
];

/// Simulates `left` steps, event to event: each pass jumps to the nearest
/// event (or the end), elapses every clock by that much, then fires what
/// is due in `ORDER` until nothing is.
pub(crate) fn advance_by(sim: &mut Sim, mut left: u64, sink: &mut dyn Sink) {
    let mut sink = Ears::new(sim, sink);
    while left > 0 {
        let due = ORDER
            .iter()
            .map(|h| (h.next_due)(sim))
            .min()
            .unwrap_or(u64::MAX)
            .max(1);
        let step = due.min(left);
        #[cfg(debug_assertions)]
        let before: [u64; ORDER.len()] = std::array::from_fn(|i| (ORDER[i].next_due)(sim));
        for h in &ORDER {
            (h.elapse)(sim, step);
        }
        #[cfg(debug_assertions)]
        for (h, was) in ORDER.iter().zip(before) {
            // Invariant 6: elapsing never moves a clock past its event, and
            // never brings it nearer than the steps that passed.
            let now = (h.next_due)(sim);
            debug_assert!(
                was == u64::MAX || now.saturating_add(step) >= was,
                "a clock elapsed past its event: due in {was}, {step} passed, due in {now}"
            );
        }
        sim.world.now = Steps(sim.world.now.0.saturating_add(step));
        sink.now(sim.world.now);
        left -= step;
        sink.begin(sim);
        let mut guard = 0u8;
        while let Some(h) = ORDER.iter().find(|h| (h.next_due)(sim) == 0) {
            let (busy, left) = (work::is_busy(&sim.world), work::unfinished(sim));
            (h.fire)(sim, &mut sink);
            // The one place all that ends by itself passes through.
            if busy && sim.world.activity.is_idle() {
                work::ended(sim, &mut sink);
            }
            work::note_ended(sim, left);
            guard += 1;
            debug_assert!(guard < 64, "a clock restarted at length 0");
            if guard >= 64 {
                break;
            }
        }
        sink.end(sim);
        sim.world.gather();
        // Invariant 4: after the firings, every clock is at least a step
        // away.
        debug_assert!(
            ORDER.iter().all(|h| (h.next_due)(sim) >= 1),
            "a clock restarted at length 0"
        );
    }
}
