//! The only loop that moves time (`docs/architecture.md` §4.4): from event
//! to event, every system's clocks elapsing together, simultaneous events
//! firing in the fixed `ORDER`. Declared by ticket 0201 with every system's
//! hooks idle; ticket 0204 owns it.

use crate::event::Sink;
use crate::sim::Sim;
use crate::units::Steps;
use crate::{body, buffs, farm, projects, ranch, rarity, tracks, work};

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
pub(crate) const ORDER: [Hooks; 8] = [
    buffs::HOOKS,
    body::HOOKS,
    rarity::HOOKS,
    projects::HOOKS,
    farm::HOOKS,
    ranch::HOOKS,
    tracks::HOOKS,
    // The activity: work, fight, rest, dead.
    work::HOOKS,
];

/// Simulates `left` steps, event to event.
pub(crate) fn advance_by(sim: &mut Sim, mut left: u64, sink: &mut dyn Sink) {
    while left > 0 {
        let due = ORDER
            .iter()
            .map(|h| (h.next_due)(sim))
            .min()
            .unwrap_or(u64::MAX)
            .max(1);
        let step = due.min(left);
        for h in &ORDER {
            (h.elapse)(sim, step);
        }
        sim.world.now = Steps(sim.world.now.0.saturating_add(step));
        left -= step;
        let mut guard = 0u8;
        while let Some(h) = ORDER.iter().find(|h| (h.next_due)(sim) == 0) {
            (h.fire)(sim, sink);
            guard += 1;
            debug_assert!(guard < 64, "a clock restarted at length 0");
            if guard >= 64 {
                break;
            }
        }
    }
}
