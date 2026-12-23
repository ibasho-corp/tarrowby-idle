//! Picking the tool, and speed (`docs/architecture.md` §9.5).
//!
//! The tool picked is `gear::best_tool` (the highest quality,
//! then the lowest `InstanceId`). Without one, a `Required` tool refuses
//! and a `Helps` tool's action runs as with a tool of quality 0.
//!
//! ```text
//! steps   = max(min_time, time x speed(eff) x tool_speed(tool QL) x fam_speed
//!                         x characteristics (Quickness))                         one floor
//! ```
//!
//! Gain is linear in the attempt's steps, so speed raises items per hour,
//! not skill per hour (Wurm).

use crate::body;
use crate::combat;
use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::tuning::CoreTuning;
use crate::mods::Target;
use crate::state::World;
use crate::units::{Mult, Pts, Ql, apply_mults};

/// The length of one attempt of `def`, in steps: its time times the speed
/// of effective skill `eff`, of a tool of quality `tool_ql` (0
/// without one), of familiarity `fam_level` and `quick` (what the
/// characteristics make of it, [`quickness`]), floored once; never below
/// its `min_time` or 1 step (§4.4, invariant 4).
#[must_use]
pub fn steps(
    core: &CoreTuning,
    def: &ActionDef,
    eff: Pts,
    tool_ql: Ql,
    fam_level: Pts,
    quick: Mult,
) -> u32 {
    let speeds: [Mult; 4] = [
        core.speed.at(i64::from(eff.0)),
        core.tool_speed.at(i64::from(tool_ql.0)),
        super::familiarity::speed(core, fam_level),
        quick,
    ];
    let steps = apply_mults(u64::from(def.time), &speeds);
    u32::try_from(steps)
        .unwrap_or(u32::MAX)
        .max(def.min_time)
        .max(1)
}

/// What the characteristics (`Target::Speed`: Quickness) and the meal
/// multiply `def`'s time by.
#[must_use]
pub fn quickness(content: &Content, world: &World, def: &ActionDef) -> Mult {
    let by = combat::fold(
        combat::char_mods(content, world),
        |t| matches!(t, Target::Speed(sel) if sel.reaches(content, def)),
        i64::from(Mult::SCALE),
    );
    let by = Mult(u32::try_from(by).unwrap_or(u32::MAX));
    let less = body::gives(content, world).speed;
    let fed = Mult(Mult::SCALE.saturating_sub(less.0));
    Mult(u32::try_from(fed.apply(u64::from(by.0))).unwrap_or(u32::MAX))
}
