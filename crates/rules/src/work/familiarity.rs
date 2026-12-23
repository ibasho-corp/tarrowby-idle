//! Familiarity: per-action completions and what their level gives
//! (`docs/architecture.md` §9.7). Our per-action proficiency: it rises by
//! one completion at a time, success or not, except one that brings a worn
//! thing back to its best, and is never spent or pooled.

use crate::content::kinds::tuning::CoreTuning;
use crate::ids::ActionId;
use crate::state::World;
use crate::units::{Mult, Pts};

/// Completions of `action` so far.
#[must_use]
pub fn completions(world: &World, action: ActionId) -> u32 {
    world.familiarity.get(&action).copied().unwrap_or(0)
}

/// The familiarity level, 0 to 100, after `done` completions: `fam_level`
/// reads the completions as whole points.
#[must_use]
pub fn level(core: &CoreTuning, done: u32) -> Pts {
    let x = i64::from(done) * i64::from(Pts::SCALE);
    core.fam_level.at(x).min(Pts::MAX)
}

/// The effective-skill bonus at familiarity `level`.
#[must_use]
pub fn bonus(core: &CoreTuning, level: Pts) -> Pts {
    core.fam_bonus.at(i64::from(level.0))
}

/// The attempt-time multiplier at familiarity `level`.
#[must_use]
pub fn speed(core: &CoreTuning, level: Pts) -> Mult {
    core.fam_speed.at(i64::from(level.0))
}

/// The lowest quality share at familiarity `level`.
#[must_use]
pub fn floor(core: &CoreTuning, level: Pts) -> Mult {
    core.fam_floor.at(i64::from(level.0))
}

/// One more completion of `action` (§9.2 step 9).
pub(crate) fn add(world: &mut World, action: ActionId) {
    let done = world.familiarity.entry(action).or_insert(0);
    *done = done.saturating_add(1);
}
