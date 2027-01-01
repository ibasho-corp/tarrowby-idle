//! How a fight with a great beast is likely to end, told before it begins
//! (ticket 0621). It is drawn from nothing: the same numbers the swings roll with,
//! taken as many small blows.
//!
//! ```text
//! a round    = the wounds from the end of a rest to the flee line, at the
//!              beast's pace; the character does D to it meanwhile, on average
//!              (the first is from the wounds it has now)
//! a rest     = the beast heals H
//! to win     = its health is gone within the k rounds it may win:
//!              k x D - (k - 1) x H >= what it has left
//! odds       = the chance of that, D spread as so many blows are
//! ```
//!
//! D has the strikes of a tamed beast beside the character in it, and no arrows. The
//! traps set count, a round each ([`trap::round`]): the wounds of one add to D, the rest
//! make a round last longer. [`bare`] is without them.

use shuyi_core::timer::Countdown;

use super::{Foe, flees_from, health, pace, swing, trap};
use crate::body;
use crate::content::Content;
use crate::gear;
use crate::hunt;
use crate::ids::CreatureId;
use crate::medicine;
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Mult, Ql, Steps, apply_mults};

/// Wounds a step are tiny numbers: they are counted in millionths.
const FINE: u128 = 1_000_000;
/// The chance in percent that a sum of many blows is at least what is needed, by
/// how many hundredths of its spread the average is above that.
const NORMAL: [(i64, i64); 15] = [
    (-300, 0),
    (-233, 1),
    (-164, 5),
    (-128, 10),
    (-84, 20),
    (-52, 30),
    (-25, 40),
    (0, 50),
    (25, 60),
    (52, 70),
    (84, 80),
    (128, 90),
    (164, 95),
    (233, 99),
    (300, 100),
];
/// From these odds on nothing more is needed.
pub const SURE: u8 = 95;
/// How many dressings [`Help::Dressings`] stands for.
const BAG: u64 = 40;
/// What a whole set of armor lets through of a blow, about.
const SET: Mult = Mult(6_000);

/// What would better the odds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Help {
    /// Armor that takes more off its kind of blow.
    Armor,
    /// A better weapon.
    Weapon,
    /// A shield, or a better one.
    Shield,
    /// A meal with protein.
    Meal,
    /// Dressings in the bag.
    Dressings,
}

impl Help {
    /// Every one.
    pub const ALL: [Help; 5] = [
        Help::Armor,
        Help::Weapon,
        Help::Shield,
        Help::Meal,
        Help::Dressings,
    ];
}

/// How the fight stands: all that decides it.
struct Terms {
    /// The wounds it has left, in ten-thousandths.
    left: u128,
    /// The wounds the character does it a step, in millionths of those.
    does: u128,
    /// The wounds it does the character a step, healing taken off, the same.
    hurts: u128,
    /// How much one blow differs from the next, squared, a step: the
    /// character's, and its own.
    spread: [u128; 2],
    /// What it heals in a rest.
    heals: u128,
    /// The wounds from the end of a rest to the flee line.
    line: u128,
    /// Those from what the character has now, for the first round.
    first: u128,
    /// The rounds it may still win.
    rounds: u128,
    /// The wounds a trap does it a round.
    trap: u128,
}

/// The spread of `s`'s blows squared, a step, in ten-thousandths of a wound.
fn spread(content: &Content, s: &swing::Swing) -> u128 {
    let of = |ql: Ql| u128::from(apply_mults(u64::from(ql.0), &s.mults));
    let one = u128::from(crate::units::Chance::ONE.0);
    let (least, most) = (of(s.damage.0), of(s.damage.1));
    let hits = u128::from(s.hit.0) * u128::from(s.block.0).abs_diff(one) / one;
    let crit = u128::from(content.tuning.combat.crit_mult.0);
    let scale = u128::from(Mult::SCALE);
    let more = (crit * crit / scale).saturating_sub(scale);
    let crit = scale + more * u128::from(s.crit.0) / one;
    let square = (least * least + least * most + most * most) / 3;
    let square = square * hits / one * crit / scale;
    let mean = pace::dealt(content, s) / pace::DEALT;
    square.saturating_sub(mean * mean) / u128::from(s.steps.max(1))
}

/// The terms of a fight with `creature` as the character is, `with` what helps it
/// in reach, and with the traps set if `traps`; `None` with no weapon.
fn terms(sim: &Sim, creature: CreatureId, with: Option<Help>, traps: bool) -> Option<Terms> {
    let (content, world) = (&*sim.content, &sim.world);
    let foe = Foe {
        creature,
        prefix: None,
        wounds: hunt::wounds(content, world, creature),
        swing: Countdown::new(1),
    };
    let tuning = &content.tuning;
    let (mut mine, ..) = swing::character(content, world, &foe)?;
    let mut its = swing::foe(content, world, &foe);
    match with {
        Some(Help::Weapon) => mine.mults.push(sharper(content, world)),
        // To what a whole set of the level takes, by a fifth at least.
        Some(Help::Armor) => {
            let kind = content.creatures.get(creature).kind;
            let through = Mult::SCALE.saturating_sub(gear::armour(content, world, kind).0);
            let set = u64::from(SET.0) * u64::from(Mult::SCALE) / u64::from(through.max(1));
            let less = u32::try_from(set).unwrap_or(u32::MAX).min(8_000);
            its.mults.push(Mult(less));
        }
        Some(Help::Shield) => its.block.0 = its.block.0.saturating_add(100_000_000),
        _ => {}
    }
    let most = tuning.hunt.uniques.rounds.max(1);
    let rounds = most.saturating_sub(hunt::rounds(world, creature)).max(1);
    let trap = if traps {
        trap::round(sim, (creature, None), rounds.into())
    } else {
        trap::Round::default()
    };
    its.steps += u32::try_from(trap.slows.apply(its.steps.into())).unwrap_or(0);
    // The wounds a net keeps off make each round that much longer.
    let kept = pace::dealt(content, &its) * trap.misses / 100 / FINE;
    // The blow that ends a round goes past the line, by half of it on average.
    let past = apply_mults(
        u64::from(its.damage.0.0.midpoint(its.damage.1.0)),
        &its.mults,
    ) / 2;
    let from_line = flees_from(content, world, Some(creature));
    let from = |wounds: Ql| u64::from(from_line.sub_floor(wounds).0) + past;
    let first = u128::from(from(world.body.wounds)) + kept;
    let line = u128::from(from(tuning.combat.return_at));
    let rounds = u128::from(rounds);
    let hurts = pace::dealt(content, &its) / u128::from(its.steps.max(1));
    let healed = pace::heals(content, world, (from_line, tuning.combat.return_at));
    let hurts = hurts.saturating_sub(healed).max(1);
    let hurts = bandaged(sim, hurts, (line, rounds), with);
    let most = Ql(from_line.0.saturating_add(u32::try_from(past).unwrap_or(0)));
    let rests = body::heals_in(content, world, true, (most, tuning.combat.return_at));
    let line = line + kept;
    // A meal's protein heals in a rest what takes twice as long without.
    let meal = if with == Some(Help::Meal) { 2 } else { 1 };
    let rest = u128::from(rests) / meal;
    let whole = health(content, &foe);
    let minute = u128::from(Steps::secs(60).0);
    let heals = u128::from(whole.0) * u128::from(hunt::HEALS.0) * rest / minute;
    let left = u128::from(whole.0.saturating_sub(foe.wounds.0));
    let beside = pace::beside(content, world, &foe);
    Some(Terms {
        left,
        does: pace::dealt(content, &mine) / u128::from(mine.steps.max(1)) + beside,
        hurts,
        spread: [spread(content, &mine), spread(content, &its)],
        heals: heals / u128::from(Mult::SCALE),
        line,
        first,
        rounds,
        trap: trap.wounds,
    })
}

/// How much harder a weapon of the character's level hits than the one it holds: by
/// a fifth at least, which a better metal gives.
fn sharper(content: &Content, world: &World) -> Mult {
    let tuning = &content.tuning.combat;
    let level = tuning.fighting.map_or(0, |s| world.skill(s).whole());
    let own = Ql(u32::from(level).clamp(1, 90) * Ql::SCALE);
    let held = gear::weapon(content, world).map_or(own, |(_, ql)| ql);
    let hits = |ql: Ql| u64::from(tuning.ql_damage.at(i64::from(ql.0)).0);
    let by = hits(own) * u64::from(Mult::SCALE) / hits(held).max(1);
    Mult(u32::try_from(by).unwrap_or(u32::MAX).max(12_000))
}

/// The `hurts` a step with the dressings held, or a bag of them, spread over as
/// many `rounds` from the `line` on as there may be.
fn bandaged(sim: &Sim, hurts: u128, (line, rounds): (u128, u128), with: Option<Help>) -> u128 {
    let (content, world) = (&*sim.content, &sim.world);
    let (mut heals, busy, mut held) = medicine::dressings(content, world);
    if with == Some(Help::Dressings) {
        held = held.max(BAG);
        // One of a middling kind.
        heals = heals.max(Ql(15 * Ql::SCALE));
    }
    let busy = u128::from(busy.max(1));
    let mends = u128::from(heals.0) * FINE / busy;
    if held == 0 || mends == 0 {
        return hurts;
    }
    let least = (hurts / 5).max(1);
    let bound = hurts.saturating_sub(mends).max(least);
    let wanted = line * FINE / bound * rounds / busy;
    let part = u128::from(held).min(wanted.max(1));
    (hurts - (hurts - bound) * part / wanted.max(1)).max(least)
}

impl Terms {
    /// How many hundredths of its spread the wounds done within the rounds there
    /// are lie above those needed, at best.
    fn margin(&self) -> i64 {
        let steps = self.line * FINE / self.hurts;
        let round = steps * self.does / FINE;
        // How often its health is gone: a round is as long as its blows are
        // few, so their spread counts by what is done meanwhile.
        let ratio = self.does * 1_000 / self.hurts;
        let [mine, its] = self.spread;
        let spread = steps * mine + steps * its / 1_000 * ratio / 1_000 * ratio;
        let of = |rounds: u128| {
            let done = round * (rounds - 1) + round * self.first / self.line.max(1);
            let done = done + self.trap * rounds;
            let needed = self.left + self.heals * (rounds - 1);
            let by = (spread * rounds).isqrt().max(1);
            let over = i64::try_from(done.abs_diff(needed) * 100 / by).unwrap_or(i64::MAX);
            if done < needed { -over } else { over }
        };
        (1..=self.rounds).map(of).max().unwrap_or(i64::MIN)
    }
}

/// The chance in percent a margin is.
fn percent(margin: i64) -> u8 {
    let mut points = NORMAL.windows(2);
    let between = points.find_map(|w| match *w {
        [(from, low), (to, high)] if margin < to => {
            let at = margin.max(from);
            Some(low + (high - low) * (at - from) / (to - from))
        }
        _ => None,
    });
    u8::try_from(between.unwrap_or(100)).unwrap_or(100)
}

/// The chance in percent that the character as it is beats `creature`, a great
/// beast, from the wounds and the rounds it has now; `None` with no weapon.
#[must_use]
pub fn odds(sim: &Sim, creature: CreatureId) -> Option<u8> {
    terms(sim, creature, None, true).map(|t| percent(t.margin()))
}

/// [`odds`] with no trap counted: what a foe's threat is told by, which says whether
/// one is used.
#[must_use]
pub fn bare(sim: &Sim, creature: CreatureId) -> Option<u8> {
    terms(sim, creature, None, false).map(|t| percent(t.margin()))
}

/// What would better the odds against `creature`, the most first: nothing once it
/// is as good as beaten, and nothing the character has the best of.
#[must_use]
pub fn helps(sim: &Sim, creature: CreatureId) -> Vec<Help> {
    let Some(now) = terms(sim, creature, None, true).map(|t| t.margin()) else {
        return Vec::new();
    };
    if percent(now) >= SURE {
        return Vec::new();
    }
    let lacks = |help: &Help| lacks(&sim.content, &sim.world, creature, *help);
    let better = Help::ALL.into_iter().filter(lacks).filter_map(|help| {
        let margin = terms(sim, creature, Some(help), true)?.margin();
        (margin > now).then_some((std::cmp::Reverse(margin), help))
    });
    let mut better: Vec<_> = better.collect();
    better.sort_unstable();
    better.into_iter().map(|(_, help)| help).collect()
}

/// Whether the character could have more of `help` against `creature`.
fn lacks(content: &Content, world: &World, creature: CreatureId, help: Help) -> bool {
    // As good as things get.
    let best = |held: Option<(_, Ql)>| held.is_some_and(|(_, ql)| ql >= Ql(90 * Ql::SCALE));
    match help {
        Help::Armor => {
            let kind = content.creatures.get(creature).kind;
            gear::armour(content, world, kind) < Mult(5_000)
        }
        Help::Weapon => !best(gear::weapon(content, world)),
        // Both hands on the weapon leave none for it.
        Help::Shield => !gear::both_hands(content, world) && !best(gear::shield(content, world)),
        Help::Meal => body::gives(content, world).damage == Mult::ZERO,
        Help::Dressings => medicine::dressings(content, world).2 < BAG,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_margin_is_a_chance_that_never_falls_as_it_grows() {
        let all: Vec<u8> = (-400..=400).map(percent).collect();
        assert!(all.is_sorted(), "{all:?}");
        assert_eq!((percent(-400), percent(0), percent(400)), (0, 50, 100));
    }
}
