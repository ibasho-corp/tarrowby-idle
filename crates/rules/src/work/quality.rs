//! The quality of what an action makes or gathers (`docs/architecture.md` §9.4).
//!
//! ```text
//! Gather:  target = min(source_cap, ql_from_skill(eff))
//! Make (and a piece built, a unit burnt, a corpse cut):
//!          target = min(ql_cap_make(eff), weighted input QL + tool term(tool QL))
//!          without the first where `ql_by: Inputs`: a patient's thanks
//! spread:  lo = max(ql_spread.0, fam_floor(level)), hi = ql_spread.1
//! ql     = clamp(target x span(d[1], lo, hi), 1, 100)            one floor
//!        + a rare tool's bonus, at most 100                      `Plan::made`
//! ```
//!
//! The tool term is the tool's `tool_bonus` read as quality (+10 points at
//! QL 100 is +10 QL): design `quality.md` §3's "tool bonus". A new item
//! starts below its potential on purpose; improving raises it.

use crate::content::kinds::action::{ActionDef, ActionKind, QlBy};
use crate::content::kinds::tuning::CoreTuning;
use crate::luck::span;
use crate::units::{Mult, Pts, Ql};

/// The quality a tool of quality `tool_ql` adds to what is made.
#[must_use]
pub fn tool_term(core: &CoreTuning, tool_ql: Ql) -> Ql {
    let points = super::check::tool_bonus(core, tool_ql);
    // Points have six decimals, quality four.
    Ql(points.0 / (Pts::SCALE / Ql::SCALE))
}

/// The quality one attempt of `def` aims at, at effective skill `eff`,
/// from inputs of weighted average quality `inputs` (none for an action
/// without inputs) with a tool of quality `tool_ql`.
#[must_use]
pub fn target(core: &CoreTuning, def: &ActionDef, eff: Pts, inputs: Option<Ql>, tool_ql: Ql) -> Ql {
    let eff = i64::from(eff.0);
    let from_inputs = matches!(
        def.kind,
        ActionKind::Make | ActionKind::Burn | ActionKind::Butcher
    );
    if from_inputs || def.project.is_some() {
        let allowed = core.ql_cap_make.at(eff);
        return inputs.map_or(allowed, |q| {
            let given = q.add_capped(tool_term(core, tool_ql));
            if def.ql_by == QlBy::Inputs {
                given
            } else {
                allowed.min(given)
            }
        });
    }
    let allowed = core.ql_from_skill.at(eff);
    def.source_cap.map_or(allowed, |cap| allowed.min(cap))
}

/// The shares of the target an attempt's quality falls between: the
/// action's spread, its low end raised to `fam_floor` of familiarity
/// `fam_level` (never above the high end).
#[must_use]
pub fn spread(core: &CoreTuning, def: &ActionDef, fam_level: Pts) -> (Mult, Mult) {
    let (lo, hi) = def.ql_spread;
    let lo = lo.max(super::familiarity::floor(core, fam_level)).min(hi);
    (lo, hi)
}

/// `share` of `target`, floored once, within the made range [1, 100].
#[must_use]
pub fn made(target: Ql, share: Mult) -> Ql {
    let ql = share.apply(u64::from(target.0));
    Ql(u32::try_from(ql).unwrap_or(u32::MAX)).clamp(Ql::MIN_MADE, Ql::MAX)
}

/// The lowest and highest quality an attempt aiming at `target` with
/// `spread` makes.
#[must_use]
pub fn range(target: Ql, spread: (Mult, Mult)) -> (Ql, Ql) {
    (made(target, spread.0), made(target, spread.1))
}

/// The quality made from one raw draw `x` (the completion's `d[1]`).
#[must_use]
pub fn roll(target: Ql, spread: (Mult, Mult), x: u32) -> Ql {
    let share = span(x, u64::from(spread.0.0), u64::from(spread.1.0));
    made(target, Mult(u32::try_from(share).unwrap_or(u32::MAX)))
}
