//! How fast a fight teaches: the time until a skill's next level at the foe
//! fought now, for the page's bar (ticket 0330). An average, drawn from nothing:
//!
//! ```text
//! a kill   = the swings its health takes x a swing, a tamed beast's strikes beside
//!          + the wait for the next foe, or the cut of its corpse if longer
//!          + its share of the rest at the line: a fight goes from 20 wounds up to
//!            it, less what heals meanwhile, and a rest back down (`rest_of`)
//! an hour  = the gains of those swings, and of the blocks meanwhile / a kill
//! ```
//!
//! [`an_hour`] is the same for any foe, fought or not: the skill an hour of it
//! brings (ticket 0671). Arrows are left out. A trap set counts for the foes it is used
//! for, as long as the traps last (ticket 0737): a spike's wounds are none the character
//! has to deal, a jaw's swings are fewer, and a net's hit nobody and are never blocked.

use shuyi_core::timer::Countdown;

use super::{Fight, Foe, flees_from, health, swing, trap};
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
use crate::units::{Chance, Mult, Pts, Ql, Steps, Wounds, apply_mults};
use crate::work::gain::{self, Basis};

/// The parts of a ten-thousandth of a wound [`dealt`] counts in.
pub(super) const DEALT: u128 = 1_000_000;

/// What `s` deals on average, in parts of a ten-thousandth of a wound ([`DEALT`]).
pub(super) fn dealt(content: &Content, s: &swing::Swing) -> u128 {
    let of = |ql: Ql| u128::from(apply_mults(u64::from(ql.0), &s.mults));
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

/// A kill on average, the traps for it counted or not.
struct Kill {
    /// Its steps, what heals after it included.
    all: u64,
    /// Those of them the character swings for.
    swinging: u64,
    /// The foe's swing, as the trap makes it.
    its: swing::Swing,
    /// The swings of it a net makes miss, in hundredths.
    misses: u128,
    /// The traps it uses up.
    traps: u64,
}

/// A kill of `foe`, whole, by a character that swings as `mine`, with the traps set if
/// `traps`.
fn kill(sim: &Sim, foe: &Foe, mine: &swing::Swing, traps: bool) -> Option<Kill> {
    let whole = kill_in(sim, foe, mine, (trap::Round::default(), 1))?;
    if !traps {
        return Some(whole.0);
    }
    // A great beast takes many rounds, each with a trap of its own.
    let rounds = match hunt::uniques::home(&sim.content, foe.creature) {
        Some(_) => {
            let line = u128::from(sim.content.tuning.combat.flee_at.0.max(1)) * DEALT;
            let most = u64::from(sim.content.tuning.hunt.uniques.rounds.max(1));
            u64::try_from(whole.1.div_ceil(line)).map_or(most, |n| n.clamp(1, most))
        }
        None => 1,
    };
    let trap = trap::round(sim, (foe.creature, foe.prefix), rounds);
    if trap.is_none() {
        return Some(whole.0);
    }
    Some(kill_in(sim, foe, mine, (trap, rounds))?.0)
}

/// [`kill`] with what `trap` does in each of `rounds`, and the wounds it costs.
fn kill_in(
    sim: &Sim,
    foe: &Foe,
    mine: &swing::Swing,
    (trap, rounds): (trap::Round, u64),
) -> Option<(Kill, u128)> {
    let (content, world) = (&*sim.content, &sim.world);
    let health = health(content, foe);
    let its = trap.slowed(swing::foe(content, world, foe));
    // What a swing and the strikes beside it do.
    let beside = beside(content, world, foe) * u128::from(mine.steps);
    let hurts = (dealt(content, mine) + beside).max(1);
    let spikes = trap.wounds * u128::from(rounds);
    let life = u128::from(health.0).saturating_sub(spikes) * DEALT;
    // The last swing deals more than was left: half a swing on average.
    let half = u128::from(mine.steps) / 2;
    let swings = (life * u128::from(mine.steps) / hurts + half).max(mine.steps.into());
    let respawn = content.creatures.get(foe.creature).respawn;
    let wait = u128::from(butchery::waits(sim, foe.creature, respawn));
    let misses = trap.misses * u128::from(rounds);
    let blow = dealt(content, &its);
    let cost = blow * swings / u128::from(its.steps.max(1));
    let cost = cost.saturating_sub(blow * misses / 100);
    let rest = rest_of(content, world, (foe.creature, &its), (cost, swings + wait));
    let kill = Kill {
        all: u64::try_from(swings + wait + rest).ok()?,
        swinging: u64::try_from(swings).ok()?,
        its,
        misses,
        traps: if trap.is_none() { 0 } else { rounds },
    };
    Some((kill, cost))
}

/// What heals a step outside a rest, on average on the way `from` a line down `to` where
/// a rest ends, in [`DEALT`] parts.
pub(super) fn heals(content: &Content, world: &World, (from, to): (Ql, Ql)) -> u128 {
    let steps = body::heals_in(content, world, false, (from, to));
    u128::from(from.sub_floor(to).0) * DEALT / u128::from(steps.max(1))
}

/// The steps of rest a kill calls for that costs `cost` wounds and takes `steps`: a rest,
/// or the fall in its place, spread over the kills between two of them. None where they
/// heal as fast as they come.
fn rest_of(
    content: &Content,
    world: &World,
    (creature, its): (CreatureId, &swing::Swing),
    (cost, steps): (u128, u128),
) -> u128 {
    let tuning = &content.tuning.combat;
    let line = flees_from(content, world, Some(creature));
    // The last blow goes past the line by half of it on average, and the character
    // falls as often as it goes past all there is.
    let blow = apply_mults(
        u64::from(its.damage.0.0.midpoint(its.damage.1.0)),
        &its.mults,
    );
    let blow = u32::try_from(blow).unwrap_or(u32::MAX).max(1);
    let most = Ql(line.0.saturating_add(blow / 2)).min(Ql::MAX);
    let falls = u128::from(blow.saturating_sub(Ql::MAX.sub_floor(line).0));
    let by = u128::from(content.tuning.body.heal_by.0) * DEALT;
    let a_step = cost / steps.max(1);
    let mut fought = 0;
    for (part, every) in body::stretches(content, world, false, (most, tuning.return_at)) {
        let net = a_step.saturating_sub(by / u128::from(every));
        if net == 0 {
            return 0;
        }
        fought += u128::from(part.0) * DEALT / net;
    }
    let rest = |from| {
        u128::from(body::heals_in(
            content,
            world,
            true,
            (from, tuning.return_at),
        ))
    };
    let fallen = u128::from(tuning.death) + rest(tuning.wounds_after_death);
    let blow = u128::from(blow);
    let each = (rest(most) * (blow - falls) + fallen * falls) / blow;
    each * steps / fought.max(1)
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
/// traps      = one a bout ([`trap::round`]): wounds more, or a bout that lasts longer
/// ```
#[must_use]
pub fn to_beat(sim: &Sim, creature: CreatureId) -> Option<u64> {
    let rounds = sim.content.tuning.hunt.uniques.rounds;
    beaten_in(
        sim,
        creature,
        trap::round(sim, (creature, None), rounds.into()),
    )
}

/// [`to_beat`] with no trap counted, as [`super::odds::bare`].
#[must_use]
pub fn to_beat_bare(sim: &Sim, creature: CreatureId) -> Option<u64> {
    beaten_in(sim, creature, trap::Round::default())
}

/// [`to_beat`], each bout with what `trap` does.
fn beaten_in(sim: &Sim, creature: CreatureId, trap: trap::Round) -> Option<u64> {
    let (content, world) = (&*sim.content, &sim.world);
    let foe = Foe {
        creature,
        prefix: None,
        wounds: hunt::wounds(content, world, creature),
        swing: Countdown::new(1),
    };
    let (mine, ..) = swing::character(content, world, &foe)?;
    let mut its = swing::foe(content, world, &foe);
    its.steps += u32::try_from(trap.slows.apply(its.steps.into())).unwrap_or(0);
    let trapped = (trap.wounds, dealt(content, &its) * trap.misses / 100);
    let line = flees_from(content, world, Some(creature));
    let heals = heals(content, world, (line, content.tuning.combat.return_at));
    let hurt = (dealt(content, &its) / u128::from(its.steps.max(1))).saturating_sub(heals);
    let without = bouts(sim, (&foe, trapped), &mine, hurt);
    let (mended, busy, held) = medicine::dressings(content, world);
    let mended = u128::from(mended.0) * FINE / u128::from(busy.max(1));
    let with = (held > 0).then(|| bouts(sim, (&foe, trapped), &mine, hurt.saturating_sub(mended)));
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
/// the foe as much as a bout hurts it. A trap does the foe `spikes` wounds a bout, and
/// keeps `kept` of its own off, in millionths.
fn bouts(
    sim: &Sim,
    (foe, (spikes, kept)): (&Foe, (u128, u128)),
    mine: &swing::Swing,
    hurt: u128,
) -> Option<(u128, u128)> {
    let (content, world) = (&*sim.content, &sim.world);
    let health = u128::from(health(content, foe).0);
    let left = health.saturating_sub(foe.wounds.0.into());
    // What a step of a swing does.
    let hurts = dealt(content, mine) / u128::from(mine.steps.max(1)) + beside(content, world, foe);
    let tuning = &content.tuning.combat;
    let from = flees_from(content, world, Some(foe.creature));
    let line = u128::from(from.sub_floor(tuning.return_at).0) * FINE;
    let bout = (line + kept) / hurt.max(1);
    let whole = left.saturating_sub(spikes) * FINE / hurts.max(1);
    if whole <= bout {
        return Some((whole, whole));
    }
    let rest = u128::from(body::heals_in(
        content,
        world,
        true,
        (from, tuning.return_at),
    ));
    let minute = u128::from(Steps::secs(60).0);
    let heals = health * u128::from(hunt::HEALS.0) * FINE / u128::from(Mult::SCALE);
    let harm = bout * hurts + spikes * FINE;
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
    let kinds = super::spawn::kinds(content, creature);
    let all: Vec<_> = kinds.map(|(p, often)| (p, u64::from(often))).collect();
    let whole: u64 = all.iter().map(|&(_, often)| often).sum();
    // In thousandths, so that foes with more prefixes come no more often.
    let share = |often: u64| (often * 1_000).checked_div(whole).unwrap_or(1_000);
    let met = |(prefix, often)| (creature, prefix, weight.saturating_mul(share(often)));
    all.into_iter().map(met).collect()
}

/// The steps of an hour.
const HOUR: u128 = 3_600 * Steps::PER_SECOND as u128;

/// What time spent on some foes teaches a skill, in raw points an hour.
struct Taught {
    /// While there are traps for them.
    first: u128,
    /// How many steps that is.
    lasts: u128,
    /// With none left.
    then: u128,
}

impl Taught {
    /// The points that `steps` bring.
    fn after(&self, steps: u128) -> u128 {
        let first = steps.min(self.lasts);
        (self.first * first + self.then * (steps - first)) / HOUR
    }

    /// The steps until `points` are had; `None` if they never are.
    fn until(&self, points: u128) -> Option<u128> {
        let first = self.after(self.lasts);
        if self.lasts > 0 && points <= first {
            return (points * HOUR).checked_div(self.first);
        }
        let more = ((points - first) * HOUR).checked_div(self.then)?;
        Some(self.lasts + more)
    }
}

/// What play spent on `foes` teaches `skill`; `None` with no weapon.
fn taught(sim: &Sim, foes: &[Met], skill: SkillId) -> Option<Taught> {
    let (then, _) = hourly(sim, foes, skill, false)?;
    let left = trap::left(&sim.world);
    let trapped = (left > 0).then(|| hourly(sim, foes, skill, true));
    let (first, each) = trapped.flatten().unwrap_or((then, None));
    Some(Taught {
        first,
        lasts: each.map_or(0, |each| u128::from(left) * each),
        then,
    })
}

/// What an hour of play spent on `foes` teaches `skill`, in raw points, with the traps
/// set if `traps`, and the steps from one trap used up to the next; `None` with no
/// weapon.
fn hourly(sim: &Sim, foes: &[Met], skill: SkillId, traps: bool) -> Option<(u128, Option<u128>)> {
    let (content, world) = (&*sim.content, &sim.world);
    let mut steps = 0u64;
    let mut used = 0u64;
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
        let kill = kill(sim, &foe, &mine, traps)?;
        steps = steps.saturating_add(kill.all.saturating_mul(weight));
        used = used.saturating_add(kill.traps.saturating_mul(weight));
        let its = &kill.its;
        let swinging = u128::from(kill.swinging.saturating_mul(weight));
        taught +=
            a_swing(content, world, &mine, at, skill) * swinging / u128::from(mine.steps.max(1));
        let block = a_block(content, world, its, creature, skill);
        let blocks = block * swinging / u128::from(its.steps.max(1));
        taught += blocks.saturating_sub(block * kill.misses * u128::from(weight) / 100);
    }
    // Per hour first: a swing's gain is a small number.
    let bare = taught * HOUR / u128::from(steps.max(1)) / PARTS;
    let each = u128::from(steps).checked_div(used.into());
    Some((lessons::with(content, world, skill, bare), each))
}

/// The Fighting an hour of play spent on `foes` brings the character as it is
/// now; `None` with no weapon to fight with, or no foes.
#[must_use]
pub fn an_hour(sim: &Sim, foes: &[Met]) -> Option<Pts> {
    let fighting = sim.content.tuning.combat.fighting?;
    let taught = taught(sim, foes, fighting).filter(|_| !foes.is_empty())?;
    Some(Pts(u32::try_from(taught.after(HOUR)).unwrap_or(u32::MAX)))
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
    let taught = taught(sim, &foes(content, fight), skill)?;
    let now = world.skill(skill);
    let next = now.whole().checked_add(1).filter(|&n| n <= 100)?;
    let left = u128::from(Pts::points(next.into()).0 - now.0);
    Some((next, u64::try_from(taught.until(left)?).ok()?))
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
    let all: u128 = swing::trains(content, taught).map(of).sum();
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
