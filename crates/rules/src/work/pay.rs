//! What a patient pays (ticket 0697): coins, in the place of a thing to sell.
//!
//! An action's `pays` is the fewest and the most it brings at quality 50. The
//! quality of what was done and the bonuses to prices raise and lower it as
//! they do what goods sell for, and it is at least one coin.

use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::luck::{ppb_hit, span};
use crate::mods;
use crate::state::World;
use crate::units::{Chance, Coins, Mult, Ql, Steps, apply_mults, mul_div};
use crate::work::Plan;

/// The parts of a coin a sum is kept in until it is paid.
const PARTS: u64 = 1_000;

/// `coins` at quality `ql` and `better` times the price, in parts of a coin.
fn parts(content: &Content, coins: Coins, ql: Ql, better: Mult) -> u64 {
    let by_ql = content.tuning.core.price_by_ql.at(i64::from(ql.0));
    let parts = apply_mults(coins.0.saturating_mul(PARTS), &[by_ql, better]);
    parts.max(PARTS)
}

/// What a success of `def` at quality `ql` pays, by the raw draws for how much
/// and for the part of a coin left over: that is paid as often as it is large, so
/// small sums lose nothing. None for work that doesn't pay.
pub(crate) fn paid(
    content: &Content,
    world: &World,
    def: &ActionDef,
    ql: Ql,
    (much, rest): (u32, u32),
) -> Option<Coins> {
    let (least, most) = def.pays?;
    let coins = Coins(span(much, least.0, most.0));
    let parts = parts(content, coins, ql, mods::prices(content, world));
    let one = u64::from(Chance::ONE.0);
    let left = u32::try_from(parts % PARTS * (one / PARTS)).unwrap_or(0);
    Some(Coins(
        parts / PARTS + u64::from(ppb_hit(rest, Chance(left))),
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
    let least = parts(content, least, plan.ql.0, better) / PARTS;
    let most = parts(content, most, plan.ql.1, better).div_ceil(PARTS);
    Some((Coins(least), Coins(most)))
}

/// What an hour of `def`, whose plan is `plan`, pays on average.
#[must_use]
pub fn per_hour(content: &Content, world: &World, def: &ActionDef, plan: &Plan) -> Option<Coins> {
    let (least, most) = def.pays?;
    let better = mods::prices(content, world);
    let (lo, hi) = plan.ql;
    let middle = Ql(lo.0.midpoint(hi.0));
    let both = Coins(least.0.saturating_add(most.0));
    let at = |ql| parts(content, both, ql, better);
    // The price is no straight line: Simpson's rule, over the range and of the two.
    let twelve = at(lo) + 4 * at(middle) + at(hi);
    let one = u64::from(Chance::ONE.0);
    let hour = mul_div(
        twelve,
        3_600 * Steps::PER_SECOND,
        12 * PARTS * u64::from(plan.steps.max(1)),
    );
    let hour = mul_div(hour, plan.chance.0.into(), one);
    let twice = mul_div(hour, plan.double.0.into(), one);
    Some(Coins(hour.saturating_add(twice)))
}
