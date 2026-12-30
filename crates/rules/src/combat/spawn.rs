//! The next foe (`docs/architecture.md` §10.5): its creature by the area's
//! weights (or the one the fight is for), its prefix by weight against
//! the tuning's `plain_weight`. A spawn draws exactly
//! [`SPAWN_DRAWS`] from `rng.world`, used or not: `d[0]` the creature,
//! `d[1]` the prefix.

use shuyi_core::timer::Countdown;

use super::{CombatEvent, Fight, Foe, swing, volley};
use crate::buffs;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::hunt;
use crate::ids::{CreatureId, PrefixId};
use crate::luck::{SPAWN_DRAWS, draws, pick_weighted};
use crate::state::World;
use crate::units::Wounds;

/// The creature and prefix the draws `d` pick for `fight`.
#[must_use]
pub fn pick(
    content: &Content,
    fight: &Fight,
    d: [u32; SPAWN_DRAWS],
) -> Option<(CreatureId, Option<PrefixId>)> {
    let creature = if let Some(c) = fight.pick {
        c
    } else {
        let foes = &content.areas.get(fight.area).foes;
        let weights: Vec<u32> = foes.iter().map(|&(_, w)| w).collect();
        foes.get(pick_weighted(d[0], &weights)?)?.0
    };
    Some((creature, prefix(content, creature, d[1])))
}

/// How `creature` may come, plain first and then with each of its prefixes, and
/// how often against the others.
pub fn kinds(
    content: &Content,
    creature: CreatureId,
) -> impl Iterator<Item = (Option<PrefixId>, u32)> + '_ {
    let prefixes = content.creatures.get(creature).prefixes.iter();
    let prefixes = prefixes.map(|&p| (Some(p), content.prefixes.get(p).weight));
    std::iter::once((None, content.tuning.combat.plain_weight)).chain(prefixes)
}

/// The prefix `creature` comes with by raw draw `x`.
#[must_use]
pub fn prefix(content: &Content, creature: CreatureId, x: u32) -> Option<PrefixId> {
    let weights: Vec<u32> = kinds(content, creature).map(|(_, w)| w).collect();
    kinds(content, creature).nth(pick_weighted(x, &weights)?)?.0
}

/// The next foe comes, `rested` if a rest is just over: both swing clocks start
/// from their full lengths. A great beast that is hurt is met with arrows only
/// after a rest, so that leaving it and coming back never wears it down for
/// nothing.
/// `false` (nothing drawn, nothing changed) when the character has no
/// weapon left to swing.
pub(crate) fn next(
    content: &Content,
    world: &mut World,
    (fight, rested): (&mut Fight, bool),
    sink: &mut dyn Sink,
) -> bool {
    let Some(steps) = swing::character_steps(content, world) else {
        return false;
    };
    let d = draws::<SPAWN_DRAWS>(&mut world.rng.world).0;
    // Validation keeps every area's weights above 0: a pick never fails.
    let defender = hunt::camps::defender(world, fight);
    let Some((creature, prefix)) = defender.or_else(|| pick(content, fight, d)) else {
        return false;
    };
    let foe_steps = swing::foe_steps(content, (creature, prefix));
    let beast = fight.is_beast(content, creature);
    let wounds = if beast {
        hunt::wounds(content, world, creature)
    } else {
        Wounds::ZERO
    };
    fight.foe = Some(Foe {
        creature,
        prefix,
        wounds,
        swing: Countdown::new(foe_steps),
    });
    fight.swing = Countdown::new(steps);
    buffs::settle(world);
    fight.volley = if beast && !rested && wounds > Wounds::ZERO {
        None
    } else {
        volley::open(content, world)
    };
    sink.push(Event::Combat(CombatEvent::Spawned { creature, prefix }));
    true
}
