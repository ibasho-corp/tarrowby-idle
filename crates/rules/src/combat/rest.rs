//! Stepping back (`docs/design/combat.md` §7, ticket 0330): at the flee line
//! the character leaves the foe, heals, and goes on by itself.
//!
//! ```text
//! 70 wounds  (or the player's own, `super::flee_at`) the foe leaves, `Fight::resting`
//!            pieces of `Fight::between`: a corpse is cut if one can be
//!            (`crate::butchery`), else a wait for the next healing
//! 20 wounds  the next foe comes at once
//! ```
//!
//! Wounds heal faster in a rest, and faster still on a meal with protein, but
//! the slower the more there are (`body::heal_every`), so that a late rest is a
//! long one. A fall comes back with 90 of them, which is no quick way out of it. A foe too much for the character is given up:
//! [`TRIES`] times beaten back without a kill, it goes for the area's first
//! creature, beaten back by that one for the first of the place before it,
//! and beaten back by the very first of all it stops. A great beast keeps its
//! wounds between rounds, and has so many of them to win in
//! (`hunt::uniques::round_lost`): lost to it, the character goes back to what it
//! did before, else to an easier foe.

use shuyi_core::timer::Countdown;

use super::{CombatEvent, Fight, Foe};
use crate::body;
use crate::butchery;
use crate::event::{Event, Sink};
use crate::hunt;
use crate::medicine::{self, Moment};
use crate::sim::Sim;

/// The defeats after which a foe is given up.
pub const TRIES: u8 = 3;

/// Begins a rest: no foe stands, wounds heal faster from now on, and its
/// first piece starts: with what is left of the wait for a foe
/// (`World::next_foe`), so that leaving a rest and coming back cuts no corpse
/// sooner.
pub(crate) fn begin(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) {
    fight.foe = None;
    fight.resting = true;
    let content = std::sync::Arc::clone(&sim.content);
    medicine::tend(&content, &mut sim.world, Moment::Rest, sink);
    let every = body::heal_every_when(&sim.content, &sim.world, true);
    let heal = &mut sim.world.body.heal;
    if every < heal.remaining() {
        *heal = Countdown::new(every);
    }
    let wait = sim.world.next_foe.0.saturating_sub(sim.world.now.0);
    if wait > 0 {
        fight.between = Countdown::new(crate::units::Steps(wait).clamp_u32());
    } else {
        go_on(sim, fight, sink);
    }
}

/// The next piece of a rest: a corpse cut, or the wait for the next healing.
pub(crate) fn go_on(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) {
    let steps = match butchery::cut(sim, fight, sink) {
        0 => sim.world.body.heal.remaining(),
        cut => {
            sim.world.next_foe = sim.world.now.plus(cut.into());
            cut
        }
    };
    fight.between = Countdown::new(steps.max(1));
}

/// Counts that `foe` beat the character back in `fight`. After enough of
/// that the fight is for the area's first creature instead, or if that is
/// what beat it for the first of the open place before; `true` when there is
/// no easier one. A camp counts its own.
pub(crate) fn beaten(sim: &mut Sim, fight: &mut Fight, foe: &Foe, sink: &mut dyn Sink) -> bool {
    if hunt::camps::beaten(sim, fight, sink) {
        return false;
    }
    if fight.is_beast(&sim.content, foe.creature) {
        if !hunt::round_lost(
            &sim.content,
            &mut sim.world,
            (fight.area, foe.creature),
            sink,
        ) {
            return false;
        }
        if sim.world.waiting().next().is_some() {
            // The fight was an errand, and is over.
            (fight.pick, fight.beaten) = (None, 0);
            return false;
        }
    } else {
        fight.beaten = fight.beaten.saturating_add(1);
        if fight.beaten < TRIES {
            return false;
        }
    }
    let content = &sim.content;
    let first = |area| content.areas.get(area).foes.first().map(|&(c, _)| c);
    let here = first(fight.area).filter(|&first| first != foe.creature);
    let level = content.areas.get(fight.area).level();
    let open = content
        .areas
        .iter()
        .filter(|(_, def)| def.level() < level && sim.first_unmet(&def.requires).is_none());
    let before = || {
        open.max_by_key(|(_, def)| def.level())
            .map(|(area, _)| area)
    };
    let to = here.map(|c| (fight.area, c)).or_else(|| {
        let area = before()?;
        Some((area, first(area)?))
    });
    let Some((area, to)) = to else {
        return true;
    };
    fight.area = area;
    fight.pick = Some(to);
    fight.beaten = 0;
    let from = foe.creature;
    sink.push(Event::Combat(CombatEvent::Settled { from, to }));
    false
}
