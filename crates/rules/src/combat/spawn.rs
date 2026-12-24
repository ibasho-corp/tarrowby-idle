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
    let def = content.creatures.get(creature);
    let mut weights = Vec::with_capacity(def.prefixes.len() + 1);
    weights.push(content.tuning.combat.plain_weight);
    weights.extend(def.prefixes.iter().map(|&p| content.prefixes.get(p).weight));
    let prefix = match pick_weighted(d[1], &weights) {
        None | Some(0) => None,
        Some(i) => def.prefixes.get(i - 1).copied(),
    };
    Some((creature, prefix))
}

/// The next foe comes: both swing clocks start from their full lengths.
/// `false` (nothing drawn, nothing changed) when the character has no
/// weapon left to swing.
pub(crate) fn next(
    content: &Content,
    world: &mut World,
    fight: &mut Fight,
    sink: &mut dyn Sink,
) -> bool {
    let Some(steps) = swing::character_steps(content, world) else {
        return false;
    };
    let d = draws::<SPAWN_DRAWS>(&mut world.rng.world).0;
    // Validation keeps every area's weights above 0: a pick never fails.
    let Some((creature, prefix)) = pick(content, fight, d) else {
        return false;
    };
    let foe_steps = content.creatures.get(creature).swing.max(1);
    let wounds = if fight.beast(content) == Some(creature) {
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
    fight.volley = volley::open(content, world);
    sink.push(Event::Combat(CombatEvent::Spawned { creature, prefix }));
    true
}
