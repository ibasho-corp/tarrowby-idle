//! What a patient pays (ticket 0697): coins, in the place of a thing to sell.
//!
//! An action's `pays` is the fewest and the most it brings at quality 50. The
//! quality of what was done and the bonuses to prices raise and lower it as
//! they do what goods sell for. It is often less than a copper, and what is paid is whole:
//! then a success pays one as often as that is, so nothing is lost over many.

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::luck::{ppb_hit, span};
use crate::mods;
use crate::state::World;
use crate::units::{Chance, Coins, Mult, Ql, Steps, Worth, apply_mults, mul_div};
use crate::work::Plan;

/// The parts of a hundredth of a copper a sum is kept in until it is paid.
const PARTS: u64 = 1_000;
/// The parts of a copper.
const COPPER: u64 = PARTS * Worth::SCALE;

/// `pays` at quality `ql` and `better` times the price, in parts of a copper.
fn parts(content: &Content, pays: Worth, ql: Ql, better: Mult) -> u64 {
    let by_ql = content.tuning.core.price_by_ql.at(i64::from(ql.0));
    apply_mults(pays.0.saturating_mul(PARTS), &[by_ql, better])
}

/// What a success of `def` at quality `ql` pays, by the raw draws for how much
/// and for the part of a copper left over: that is paid as often as it is large, so
/// small sums lose nothing. None for work that doesn't pay.
pub(crate) fn paid(
    content: &Content,
    world: &World,
    def: &ActionDef,
    ql: Ql,
    (much, rest): (u32, u32),
) -> Option<Coins> {
    let (least, most) = def.pays?;
    let pays = Worth(span(much, least.0, most.0));
    let parts = parts(content, pays, ql, mods::prices(content, world));
    let one = u64::from(Chance::ONE.0);
    let left = u32::try_from(parts % COPPER * (one / COPPER)).unwrap_or(0);
    Some(Coins(
        parts / COPPER + u64::from(ppb_hit(rest, Chance(left))),
    ))
}

/// The fewest and the most a success of `def`, whose plan is `plan`, pays now.
#[must_use]
pub fn range(
    content: &Content,
    world: &World,
    def: &ActionDef,
    plan: &Plan,
) -> Option<(Coins, Coins)> {
    let (least, most) = def.pays?;
    let better = mods::prices(content, world);
    let least = parts(content, least, plan.ql.0, better) / COPPER;
    let most = parts(content, most, plan.ql.1, better).div_ceil(COPPER);
    Some((Coins(least), Coins(most)))
}

/// Twelve times the parts of a copper a success of `def`, whose plan is `plan`, pays
/// on average.
fn twelve(content: &Content, world: &World, def: &ActionDef, plan: &Plan) -> Option<u64> {
    let (least, most) = def.pays?;
    let better = mods::prices(content, world);
    let (lo, hi) = plan.ql;
    let middle = Ql(lo.0.midpoint(hi.0));
    let both = Worth(least.0.saturating_add(most.0));
    let at = |ql| parts(content, both, ql, better);
    // The price is no straight line: Simpson's rule, over the range and of the two.
    Some(at(lo) + 4 * at(middle) + at(hi))
}

/// How many successes of `def`, whose plan is `plan`, pay a copper on average, where one
/// alone pays less: one for one at most is no news, so none then.
#[must_use]
pub fn for_a_copper(content: &Content, world: &World, def: &ActionDef, plan: &Plan) -> Option<u64> {
    let twelve = twelve(content, world, def, plan)?;
    let near = (12 * COPPER + twelve / 2).checked_div(twelve)?;
    (near > 1).then_some(near)
}

/// What an hour of `def`, whose plan is `plan`, pays on average.
#[must_use]
pub fn per_hour(content: &Content, world: &World, def: &ActionDef, plan: &Plan) -> Option<Coins> {
    let twelve = twelve(content, world, def, plan)?;
    let one = u64::from(Chance::ONE.0);
    let hour = mul_div(
        twelve,
        3_600 * Steps::PER_SECOND,
        12 * COPPER * u64::from(plan.steps.max(1)),
    );
    let hour = mul_div(hour, plan.chance.0.into(), one);
    let twice = mul_div(hour, plan.double.0.into(), one);
    Some(Coins(hour.saturating_add(twice)))
}
