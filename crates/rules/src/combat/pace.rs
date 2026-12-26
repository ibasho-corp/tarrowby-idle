//! How fast a fight teaches: the time until a skill's next level at the foe
//! fought now, for the page's bar (ticket 0330). An average, drawn from nothing:
//!
//! ```text
//! a kill   = the swings its health takes x a swing, a tamed beast's strikes beside
//!          + the wait for the next foe, or the cut of its corpse if longer
//!          + the rest that heals what it cost beyond what heals meanwhile
//! an hour  = the gains of those swings, and of the blocks meanwhile / a kill
//! ```
//!
//! [`an_hour`] is the same for any foe, fought or not: the skill an hour of it
//! brings (ticket 0671). Arrows are left out.

use shuyi_core::timer::Countdown;

use super::{Fight, Foe, health, swing};
use crate::body;
use crate::butchery;
use crate::content::Content;
use crate::hunt;
use crate::ids::{CreatureId, PrefixId, SkillId};
use crate::lessons;
use crate::medicine;
use crate::ranch;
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

/// What the tamed beast beside the character deals `foe` a step on average, in the
/// same parts; 0 with none.
pub(super) fn beside(content: &Content, world: &World, foe: &Foe) -> u128 {
    let Some((_, animal, def)) = ranch::beside::beast(content, world) else {
        return 0;
    };
    let guard = super::guard_of(content, foe, def.kind);
    let strike = ranch::beside::strike_of(content, world, (animal, def), guard);
    let mean = u128::from(strike.damage.0.0) + u128::from(strike.damage.1.0);
    let hits = u128::from(strike.hit.0.min(Chance::ONE.0));
    mean * DEALT / 2 * hits / u128::from(Chance::ONE.0) / u128::from(strike.every.max(1))
}

/// A foe that is met: which, the prefix it always comes with (with none, those it
/// comes with now and then count as often as they do), and how often.
pub type Met = (CreatureId, Option<PrefixId>, u64);

/// The steps of a kill of `foe`, whole, on average, what heals after it included,
/// and those of them the character swings for, as `mine`.
fn kill(sim: &Sim, foe: &Foe, mine: &swing::Swing) -> Option<(u64, u64)> {
    let (content, world) = (&*sim.content, &sim.world);
    let health = health(content, foe);
    let its = swing::foe(content, world, foe);
    // What a swing and the strikes beside it do.
    let beside = beside(content, world, foe) * u128::from(mine.steps);
    let hurts = (dealt(content, mine) + beside).max(1);
    let life = u128::from(health.0) * DEALT;
    // The last swing deals more than was left: half a swing on average.
    let half = u128::from(mine.steps) / 2;
    let swings = (life * u128::from(mine.steps) / hurts + half).max(mine.steps.into());
    let respawn = content.creatures.get(foe.creature).respawn;
    let wait = u128::from(butchery::waits(sim, foe.creature, respawn));
    let cost = dealt(content, &its) * swings / u128::from(its.steps.max(1));
    let by = u128::from(content.tuning.body.heal_by.0) * DEALT;
    let every = |resting| u128::from(body::heal_every_when(content, world, resting).max(1));
    let healed = by * (swings + wait) / every(false);
    let rest = cost.saturating_sub(healed) * every(true) / by.max(1);
    let all = u64::try_from(swings + wait + rest).ok()?;
    Some((all, u64::try_from(swings).ok()?))
}

/// The longest a great beast takes that isn't too strong: a night.
const LONGEST: Steps = Steps::secs(12 * 60 * 60);

/// Wounds a step are tiny numbers: [`to_beat`] counts them in millionths.
const FINE: u128 = 1_000_000;

/// The steps the character as it is takes to beat `creature`, a great beast,
/// from the wounds it has now, rests and the dressings it holds included; `None`
/// when it can't: the beast heals about as much in a rest as a bout does to it, so
/// that it would take over [`LONGEST`], or there is no weapon.
///
/// ```text
/// a bout     = the wounds from the end of a rest to the flee line, at its pace
/// a rest     = the same wounds healed, while the beast heals 1% a minute
/// all        = bouts and the rests between them until its health is gone
/// dressings  = make the pace slower while they last (`medicine::dressings`):
///              with too few for all of it, that share of the way is so
/// ```
#[must_use]
pub fn to_beat(sim: &Sim, creature: CreatureId) -> Option<u64> {
    let (content, world) = (&*sim.content, &sim.world);
    let foe = Foe {
        creature,
        prefix: None,
        wounds: hunt::wounds(content, world, creature),
        swing: Countdown::new(1),
    };
    let (mine, ..) = swing::character(content, world, &foe)?;
    let its = swing::foe(content, world, &foe);
    let by = u128::from(content.tuning.body.heal_by.0) * FINE;
    let heals = by / u128::from(body::heal_every_when(content, world, false).max(1));
    let hurt = (dealt(content, &its) / u128::from(its.steps.max(1))).saturating_sub(heals);
    let without = bouts(sim, &foe, &mine, hurt);
    let (mended, busy, held) = medicine::dressings(content, world);
    let mended = u128::from(mended.0) * FINE / u128::from(busy.max(1));
    let with = (held > 0).then(|| bouts(sim, &foe, &mine, hurt.saturating_sub(mended)));
    let all = match (with.flatten(), without) {
        (Some((with, fought)), without) => {
            // No more go on than the wounds call for.
            let used = fought * mended.min(hurt) / mended.max(1) / u128::from(busy.max(1));
            let part = used.saturating_sub(held.into());
            match without {
                _ if part == 0 => with,
                Some((without, _)) => (with * u128::from(held) + without * part) / used.max(1),
                None => return None,
            }
        }
        (None, without) => without?.0,
    };
    let all = u64::try_from(all).ok()?;
    (all <= LONGEST.0).then_some(all)
}

/// The steps the character swinging as `mine` takes to beat `foe` when it gets
/// `hurt` wounds a step, and those of them it fights; `None` when a rest heals
/// the foe as much as a bout hurts it.
fn bouts(sim: &Sim, foe: &Foe, mine: &swing::Swing, hurt: u128) -> Option<(u128, u128)> {
    let (content, world) = (&*sim.content, &sim.world);
    let health = u128::from(health(content, foe).0);
    let left = health.saturating_sub(foe.wounds.0.into());
    // What a step of a swing does.
    let hurts = dealt(content, mine) / u128::from(mine.steps.max(1)) + beside(content, world, foe);
    let tuning = &content.tuning.combat;
    let line = u128::from(tuning.flee_at.0.saturating_sub(tuning.return_at.0)) * FINE;
    let bout = line / hurt.max(1);
    let whole = left * FINE / hurts.max(1);
    if whole <= bout {
        return Some((whole, whole));
    }
    let by = u128::from(content.tuning.body.heal_by.0) * FINE;
    let every = u128::from(body::heal_every_when(content, world, true).max(1));
    let rest = line * every / by.max(1);
    let minute = u128::from(Steps::secs(60).0);
    let heals = health * u128::from(hunt::HEALS.0) * FINE / u128::from(Mult::SCALE);
    let harm = bout * hurts;
    let net = harm.checked_sub(heals * rest / minute).filter(|&n| n > 0)?;
    // The first bout does its whole harm, each one after what is left of it.
    let more = (left * FINE).saturating_sub(harm);
    Some((bout + more * (bout + rest) / net, bout + more * bout / net))
}

/// The creatures `fight` meets, by weight.
fn foes(content: &Content, fight: &Fight) -> Vec<Met> {
    if let Some(one) = fight.pick {
        return vec![(one, None, 1)];
    }
    let foes = content.areas.get(fight.area).foes.iter();
    foes.map(|&(c, weight)| (c, None, weight.into())).collect()
}

/// `met` split into the foe plain and with each prefix it may come with, as often as
/// [`super::spawn::pick`] draws them.
fn as_they_come(content: &Content, (creature, always, weight): Met) -> Vec<Met> {
    if always.is_some() {
        return vec![(creature, always, weight.saturating_mul(1_000))];
    }
    let prefixes = content.creatures.get(creature).prefixes.iter();
    let prefixes = prefixes.map(|&p| (Some(p), u64::from(content.prefixes.get(p).weight)));
    let plain = (None, u64::from(content.tuning.combat.plain_weight));
    let all: Vec<_> = std::iter::once(plain).chain(prefixes).collect();
    let whole: u64 = all.iter().map(|&(_, often)| often).sum();
    // In thousandths, so that foes with more prefixes come no more often.
    let share = |often: u64| (often * 1_000).checked_div(whole).unwrap_or(1_000);
    let met = |(prefix, often)| (creature, prefix, weight.saturating_mul(share(often)));
    all.into_iter().map(met).collect()
}

/// What an hour of play spent on `foes` teaches `skill`, in raw points; `None`
/// with no weapon.
fn hourly(sim: &Sim, foes: &[Met], skill: SkillId) -> Option<u128> {
    let (content, world) = (&*sim.content, &sim.world);
    let mut steps = 0u64;
    let mut taught = 0u128;
    let foes = foes.iter().flat_map(|&met| as_they_come(content, met));
    for (creature, prefix, weight) in foes {
        let foe = Foe {
            creature,
            prefix,
            wounds: Wounds::ZERO,
            swing: Countdown::new(1),
        };
        let (mine, _, held) = swing::character(content, world, &foe)?;
        let at = (held, creature);
        let (all, swinging) = kill(sim, &foe, &mine)?;
        steps = steps.saturating_add(all.saturating_mul(weight));
        let its = swing::foe(content, world, &foe);
        let swinging = u128::from(swinging.saturating_mul(weight));
        taught +=
            a_swing(content, world, &mine, at, skill) * swinging / u128::from(mine.steps.max(1));
        taught += a_block(content, world, &its, creature, skill) * swinging
            / u128::from(its.steps.max(1));
    }
    // Per hour first: a swing's gain is a small number.
    let hour = u128::from(3_600 * Steps::PER_SECOND);
    let bare = taught * hour / u128::from(steps.max(1)) / PARTS;
    Some(lessons::with(content, world, skill, bare))
}

/// The Fighting an hour of play spent on `foes` brings the character as it is
/// now; `None` with no weapon to fight with, or no foes.
#[must_use]
pub fn an_hour(sim: &Sim, foes: &[Met]) -> Option<Pts> {
    let fighting = sim.content.tuning.combat.fighting?;
    let hour = hourly(sim, foes, fighting).filter(|_| !foes.is_empty())?;
    Some(Pts(u32::try_from(hour).unwrap_or(u32::MAX)))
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
    let hourly = hourly(sim, &foes(content, fight), skill)?;
    let now = world.skill(skill);
    let next = now.whole().checked_add(1).filter(|&n| n <= 100)?;
    let left = u128::from(Pts::points(next.into()).0 - now.0);
    let hour = u128::from(3_600 * Steps::PER_SECOND);
    let time = (left * hour).checked_div(hourly)?;
    Some((next, u64::try_from(time).ok()?))
}

/// The parts of a raw point [`a_swing`] counts in: a strong character's swing
/// brings one or two of them.
const PARTS: u128 = 1_000;

/// What an attempt at `chance` on `basis`, a success or not, brings `skill` when it
/// trains `own` (`gain::award`), in raw points.
fn brings(
    content: &Content,
    world: &World,
    (own, basis): (SkillId, &Basis),
    (chance, success): (Chance, bool),
    skill: SkillId,
) -> u64 {
    let core = &content.tuning.core;
    let def = content.skills.get(own);
    if own != skill && def.parent != Some(skill) {
        return 0;
    }
    let fed = body::gain_mults(content, world);
    let gain = gain::per_attempt(core, basis, chance, success, &fed);
    if own == skill {
        return gain.0.into();
    }
    let levels = (world.skill(own), world.skill(skill));
    let its = basis.lesson.for_other(core, levels, gain);
    gain::share(def.parent_share, its).0.into()
}

/// What one swing `mine` teaches `skill` on average, in [`PARTS`] of a raw point:
/// `taught` is the skill of the weapon and the creature swung at.
fn a_swing(
    content: &Content,
    world: &World,
    mine: &swing::Swing,
    taught: (SkillId, CreatureId),
    skill: SkillId,
) -> u128 {
    let one = Chance::ONE.0;
    let hit = mine.hit.0.min(one);
    let of = |(own, base_gain)| {
        let basis = Basis {
            base_gain,
            steps: mine.steps,
            skill: world.skill(own),
            fail_gain: content.skills.get(own).fail_gain,
            lesson: content.creatures.get(taught.1).lesson(),
        };
        let gain = |won| {
            u128::from(brings(
                content,
                world,
                (own, &basis),
                (mine.hit, won),
                skill,
            ))
        };
        gain(true) * u128::from(hit) + gain(false) * u128::from(one - hit)
    };
    let all: u128 = swing::trains(content, world, taught).map(of).sum();
    all * PARTS / u128::from(one)
}

/// What one swing `its` of `creature` at the character teaches `skill` on average,
/// in the same parts: the shield's gain, when it blocks.
fn a_block(
    content: &Content,
    world: &World,
    its: &swing::Swing,
    creature: CreatureId,
    skill: SkillId,
) -> u128 {
    let Some((own, chance)) = swing::block(content, world) else {
        return 0;
    };
    let basis = Basis {
        base_gain: content.tuning.combat.block_gain,
        steps: its.steps,
        skill: world.skill(own),
        fail_gain: Mult::ZERO,
        lesson: content.creatures.get(creature).lesson(),
    };
    let gain = brings(content, world, (own, &basis), (chance, true), skill);
    let one = u128::from(Chance::ONE.0);
    let blocked = u128::from(its.hit.0) * u128::from(its.block.0) / one;
    u128::from(gain) * PARTS * blocked / one
}
