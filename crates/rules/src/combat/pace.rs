//! How fast a fight teaches: the time until a skill's next level at the foe
//! fought now, for the page's bar (ticket 0330). An average, drawn from nothing:
//!
//! ```text
//! a kill   = the swings its health takes x a swing
//!          + the wait for the next foe
//!          + the rest that heals what it cost beyond what heals meanwhile
//! an hour  = the gains of those swings / a kill
//! ```
//!
//! Arrows, crits of the foe's prefix and corpses cut on the way are left out.

use shuyi_core::timer::Countdown;

use super::{Fight, Foe, focus, health, swing};
use crate::body;
use crate::content::Content;
use crate::ids::{CreatureId, SkillId};
use crate::sim::Sim;
use crate::state::{Activity, World};
use crate::units::{Chance, Mult, Pts, Steps, Wounds, apply_mults};
use crate::work::gain::{self, Basis};

/// The parts of a ten-thousandth of a wound [`dealt`] counts in.
pub(super) const DEALT: u128 = 1_000_000;

/// What `s` deals on average, in parts of a ten-thousandth of a wound ([`DEALT`]).
pub(super) fn dealt(content: &Content, s: &swing::Swing) -> u128 {
    let of = |ql: crate::units::Ql| u128::from(apply_mults(u64::from(ql.0), &s.mults));
    let one = u128::from(Chance::ONE.0);
    let hits = u128::from(s.hit.0) * u128::from(Chance::ONE.0.saturating_sub(s.block.0)) / one;
    let more = content
        .tuning
        .combat
        .crit_mult
        .0
        .saturating_sub(Mult::SCALE);
    let crit = one + u128::from(s.crit.0) * u128::from(more) / u128::from(Mult::SCALE);
    let mean = (of(s.damage.0) + of(s.damage.1)) * DEALT / 2;
    mean * hits / one * crit / one
}

/// The steps of a kill of `creature` on average, what heals after it included,
/// and those of them the character swings for.
fn kill(content: &Content, world: &World, creature: CreatureId) -> Option<(u64, u64)> {
    let foe = Foe {
        creature,
        prefix: None,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let (mine, ..) = swing::character(content, world, &foe)?;
    let health = health(content, &foe);
    let mine = focus::average(content, mine, health);
    let its = swing::foe(content, world, &foe);
    let hurts = dealt(content, &mine).max(1);
    let life = u128::from(health.0) * DEALT;
    // The last swing deals more than was left: half a swing on average.
    let half = u128::from(mine.steps) / 2;
    let swings = (life * u128::from(mine.steps) / hurts + half).max(mine.steps.into());
    let wait = u128::from(content.creatures.get(creature).respawn);
    let cost = dealt(content, &its) * swings / u128::from(its.steps.max(1));
    let by = u128::from(content.tuning.body.heal_by.0) * DEALT;
    let every = |resting| u128::from(body::heal_every_when(content, world, resting).max(1));
    let healed = by * (swings + wait) / every(false);
    let rest = cost.saturating_sub(healed) * every(true) / by.max(1);
    let all = u64::try_from(swings + wait + rest).ok()?;
    Some((all, u64::try_from(swings).ok()?))
}

/// The creatures `fight` meets, by weight.
fn foes(content: &Content, fight: &Fight) -> Vec<(CreatureId, u64)> {
    if let Some(one) = fight.pick {
        return vec![(one, 1)];
    }
    let foes = content.areas.get(fight.area).foes.iter();
    foes.map(|&(c, weight)| (c, weight.into())).collect()
}

/// The steps of play until `skill` reaches its next whole level in the fight
/// under way, with that level; `None` outside a fight, and when the fight's
/// swings don't teach it.
#[must_use]
pub fn to_next(sim: &Sim, skill: SkillId) -> Option<(u8, u64)> {
    let (content, world) = (&*sim.content, &sim.world);
    let Activity::Fighting(fight) = &world.activity else {
        return None;
    };
    let mut steps = 0u64;
    let mut taught = 0u128;
    for (creature, weight) in foes(content, fight) {
        let foe = Foe {
            creature,
            prefix: None,
            wounds: Wounds::ZERO,
            swing: Countdown::new(1),
        };
        let (mine, _, held) = swing::character(content, world, &foe)?;
        let alone = mine.hit;
        let mine = focus::average(content, mine, health(content, &foe));
        let at = (held, creature);
        let (all, swinging) = kill(content, world, creature)?;
        steps = steps.saturating_add(all.saturating_mul(weight));
        let swings = u128::from(swinging.saturating_mul(weight));
        taught += u128::from(a_swing(content, world, (&mine, alone), at, skill)) * swings
            / u128::from(mine.steps.max(1));
    }
    let now = world.skill(skill);
    let next = now.whole().checked_add(1).filter(|&n| n <= 100)?;
    let left = u128::from(Pts::points(next.into()).0 - now.0);
    // Per hour first: a swing's gain is a small number.
    let hour = u128::from(3_600 * Steps::PER_SECOND);
    let hourly = taught * hour / u128::from(steps.max(1));
    let time = (left * hour).checked_div(hourly)?;
    Some((next, u64::try_from(time).ok()?))
}

/// What one swing `mine` teaches `skill` on average, by its chance to hit without
/// focus `alone`: `taught` is the skill of the weapon and the creature swung at.
fn a_swing(
    content: &Content,
    world: &World,
    (mine, alone): (&swing::Swing, Chance),
    taught: (SkillId, CreatureId),
    skill: SkillId,
) -> u32 {
    let core = &content.tuning.core;
    let fed = body::gain_mults(content, world);
    let mut sum = 0u32;
    for (own, base_gain) in swing::trains(content, world, taught) {
        let def = content.skills.get(own);
        let part = if own == skill {
            Mult::ONE
        } else if def.parent == Some(skill) {
            def.parent_share
        } else {
            continue;
        };
        let basis = Basis {
            base_gain,
            steps: mine.steps,
            skill: world.skill(own),
            fail_gain: def.fail_gain,
        };
        let gain = |hit| gain::per_attempt(core, &basis, alone, hit, &fed).0;
        let (won, lost) = (u64::from(gain(true)), u64::from(gain(false)));
        let one = u64::from(Chance::ONE.0);
        let hit = u64::from(mine.hit.0).min(one);
        let mean = (won * hit + lost * (one - hit)) / one;
        sum = sum.saturating_add(u32::try_from(part.apply(mean)).unwrap_or(u32::MAX));
    }
    sum
}
