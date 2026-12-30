//! Skill gain per attempt, its parent, characteristics and tool skill
//! (`docs/architecture.md` §9.3).
//!
//! ```text
//! gain = base_gain x steps / 600            linear in attempt time (Wurmpedia)
//!      x chance_factor(chance)              most near even odds (Wurmpedia)
//!      x headroom(skill)
//!      x outgrown(skill - what it is done on)  what is far below teaches little ([`Lesson`])
//!      x (success ? 1 : fail_gain)          0 for skills with no gain on failure
//!      x the meal x Rested                  (`body::gain_mults`)
//! gain = min(gain, gain_cap)                one product, one floor
//! ```
//!
//! The parent gains `pre_tool x parent_share`, each characteristic
//! `pre_tool x share x char_headroom(char)`, the tool skill
//! `pre_tool x tool_skill_share`, where `pre_tool` is the same product at
//! the chance the attempt has without the tool's help (Wurm: tool bonuses
//! don't carry to the parent). Each skill's lessons multiply what it gains last,
//! wherever it comes from ([`lessons::more`]). A parent or a tool skill that has outgrown the
//! target more than the action's skill has gains by its own level.

use crate::content::Content;
use crate::content::kinds::tuning::CoreTuning;
use crate::event::{Event, Sink};
use crate::ids::{CharId, SkillId};
use crate::lessons;
use crate::state::World;
use crate::units::{Chance, Mult, Pts, Steps, apply_mults, mul_div};

use super::plan::{Plan, per_hour};

/// The steps `base_gain` is written for: ten seconds of attempt.
pub const BASE_STEPS: u64 = 600;

/// What an attempt is made on, for how much there is still to learn from it.
/// Everything that teaches says which it is, so what is far below a skill
/// teaches it little wherever it is met: the one place of the taper.
/// There is no lesson without a level and no default: a new thing that teaches
/// doesn't build until it says one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    /// A foe that is a match for a fighter of this level.
    Foe(Pts),
    /// Work of this difficulty.
    Work(Pts),
}

impl Lesson {
    /// The share of a full lesson `skill` still gets from it.
    #[must_use]
    pub fn share(self, core: &CoreTuning, skill: Pts) -> Mult {
        let over = |level: Pts| i64::from(skill.0) - i64::from(level.0);
        match self {
            Lesson::Foe(level) => core.outgrown_foe.at(over(level)),
            Lesson::Work(level) => core.outgrown_work.at(over(level)),
        }
    }

    /// `gain`, which was learned at the level `own`, as another skill at `other`
    /// gets it, a parent or a tool's: less when that has outgrown it further.
    pub(crate) fn for_other(self, core: &CoreTuning, (own, other): (Pts, Pts), gain: Pts) -> Pts {
        let [own, its] = [own, other].map(|skill| self.share(core, skill).0.max(1));
        if its >= own {
            return gain;
        }
        let by = mul_div(gain.0.into(), its.into(), own.into());
        Pts(u32::try_from(by).unwrap_or(u32::MAX))
    }
}

/// What one attempt gains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gains {
    /// The action's skill.
    pub skill: Pts,
    /// The same without the tool's help: what the parent, the
    /// characteristics and the tool skill take their shares of.
    pub pre_tool: Pts,
    /// What it was made on.
    pub lesson: Lesson,
}

/// The inputs of one gain: the action's numbers and the skill's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Basis {
    /// The action's gain per ten seconds of attempt.
    pub base_gain: Pts,
    /// The attempt's length.
    pub steps: u32,
    /// The skill's level now.
    pub skill: Pts,
    /// The share a failure gives (`fail_gain` of the action, else of the
    /// skill).
    pub fail_gain: Mult,
    /// What it is made on.
    pub lesson: Lesson,
}

/// The gain of one attempt on `basis` at `chance`, a success or not, with
/// the extra multipliers `mods` (the meal and Rested): [`uncapped`], then
/// capped at `gain_cap`.
#[must_use]
pub fn per_attempt(
    core: &CoreTuning,
    basis: &Basis,
    chance: Chance,
    success: bool,
    mods: &[Mult],
) -> Pts {
    uncapped(core, basis, chance, success, mods).min(core.gain_cap)
}

/// What is left of a gain at `skill`: less the higher it is, and never nothing
/// below 100, where the curve comes to less than a multiplier can say.
#[must_use]
pub fn headroom(core: &CoreTuning, skill: Pts) -> Mult {
    let left = core.headroom.at(i64::from(skill.0));
    if skill < Pts::MAX {
        left.max(Mult(1))
    } else {
        left
    }
}

/// [`per_attempt`] past the cap: one product, one floor. What teaches at all
/// never teaches nothing.
#[must_use]
pub fn uncapped(
    core: &CoreTuning,
    basis: &Basis,
    chance: Chance,
    success: bool,
    mods: &[Mult],
) -> Pts {
    let mut mults = Vec::with_capacity(3 + mods.len());
    mults.push(core.chance_factor.at(i64::from(chance.0)));
    mults.push(headroom(core, basis.skill));
    if !success {
        mults.push(basis.fail_gain);
    }
    mults.extend_from_slice(mods);
    let x = u64::from(basis.base_gain.0).saturating_mul(u64::from(basis.steps));
    let least = u64::from(x > 0 && mults.iter().all(|&m| m > Mult::ZERO));
    let share = basis.lesson.share(core, basis.skill);
    if share != Mult::ONE {
        mults.push(share);
    }
    // One floor: flooring the exact product, then dividing by a whole
    // number, is the floor of the whole quotient.
    let gain = apply_mults(x, &mults) / BASE_STEPS;
    Pts(u32::try_from(gain.max(least)).unwrap_or(u32::MAX))
}

/// The gain-rating pips of an attempt, 1 to 5: `chance_factor x
/// headroom x what there is to learn from it`, from 0 (one pip) to x1.0 (five).
#[must_use]
pub fn stars(core: &CoreTuning, chance: Chance, skill: Pts, lesson: Lesson) -> u8 {
    let factor = core.chance_factor.at(i64::from(chance.0));
    let headroom = headroom(core, skill);
    let product = apply_mults(
        u64::from(Mult::SCALE),
        &[factor, headroom, lesson.share(core, skill)],
    );
    let pips = 1 + product.saturating_mul(4) / u64::from(Mult::SCALE);
    u8::try_from(pips.min(5)).unwrap_or(5)
}

/// Gives one attempt's `gains` (§9.2 step 8): the action's `skill`, then
/// its parent, its characteristics and the tool skill `tool` their shares
/// of `gains.pre_tool`. `Gained`, `CharGained` and `Whole` for each that
/// rose.
pub(crate) fn award(
    content: &Content,
    world: &mut World,
    skill: SkillId,
    tool: Option<SkillId>,
    gains: Gains,
    sink: &mut dyn Sink,
) {
    let core = &content.tuning.core;
    let def = content.skills.get(skill);
    let level = world.skill(skill);
    raise(content, world, skill, gains.skill, sink);
    if let Some(parent) = def.parent {
        let levels = (level, world.skill(parent));
        let its = gains.lesson.for_other(core, levels, gains.pre_tool);
        raise(content, world, parent, share(def.parent_share, its), sink);
    }
    raise_chars(content, world, &def.chars, gains.pre_tool, sink);
    if let Some(tool) = tool {
        let levels = (level, world.skill(tool));
        let its = gains.lesson.for_other(core, levels, gains.pre_tool);
        raise(
            content,
            world,
            tool,
            share(core.tool_skill_share, its),
            sink,
        );
    }
}

/// What an hour of attempts of `plan` teaches `skill`: the action's own, its
/// parent or the tool's skill ([`award`]), with that skill's lessons; 0 for
/// any other.
#[must_use]
pub fn hourly(content: &Content, world: &World, plan: &Plan, skill: SkillId) -> Pts {
    let core = &content.tuning.core;
    let own = content.actions.get(plan.action).skill;
    let levels = (world.skill(own), world.skill(skill));
    let lesson = Lesson::Work(plan.difficulty);
    let its = |gain| lesson.for_other(core, levels, gain);
    let shared = (its(plan.pre_tool.0), its(plan.pre_tool.1));
    let mut won = Pts::ZERO;
    let mut lost = Pts::ZERO;
    let mut add = |gains: (Pts, Pts), part: Mult| {
        won = Pts(won.0.saturating_add(share(part, gains.0).0));
        lost = Pts(lost.0.saturating_add(share(part, gains.1).0));
    };
    if own == skill {
        add((plan.gain, plan.gain_fail), Mult::ONE);
    }
    let def = content.skills.get(own);
    if def.parent == Some(skill) {
        add(shared, def.parent_share);
    }
    if plan.tool_skill == Some(skill) {
        add(shared, core.tool_skill_share);
    }
    let bare = per_hour(plan.chance, won, lost, plan.steps);
    lessons::hourly(content, world, skill, bare)
}

/// The steps of play until `skill` reaches its next whole level at `plans`,
/// attempts done one after the other round and round, with that level; `None`
/// when they don't teach it, or it is at its most. A skill teaches itself
/// less as it rises: the pace is that half way there.
#[must_use]
pub fn to_next(
    content: &Content,
    world: &World,
    plans: &[Plan],
    skill: SkillId,
) -> Option<(u8, u64)> {
    let now = world.skill(skill);
    let next = now.whole().checked_add(1).filter(|&n| n <= 100)?;
    let left = u64::from(Pts::points(next.into()).0 - now.0);
    let steps: u64 = plans.iter().map(|p| u64::from(p.steps)).sum();
    let taught = plans.iter().map(|p| {
        let hourly = u64::from(hourly(content, world, p, skill).0);
        hourly.saturating_mul(p.steps.into())
    });
    let mut hourly = taught.sum::<u64>().checked_div(steps)?;
    let own = plans
        .iter()
        .all(|p| content.actions.get(p.action).skill == skill);
    if own {
        let headroom = |at: Pts| u64::from(headroom(&content.tuning.core, at).0);
        let half = Pts(now.0.midpoint(Pts::points(next.into()).0));
        hourly = mul_div(hourly, headroom(half), headroom(now).max(1));
    }
    let hour = 3_600 * Steps::PER_SECOND;
    (hourly > 0).then(|| (next, mul_div(left, hour, hourly)))
}

/// `m` of `p`, floored.
pub(crate) fn share(m: Mult, p: Pts) -> Pts {
    Pts(u32::try_from(m.apply(u64::from(p.0))).unwrap_or(u32::MAX))
}

/// Raises `skill` by `by` and what its lessons add, wherever it was gained
/// (never past 100): `Gained` by what it rose, and
/// `Whole` when it crossed a whole point.
fn raise(content: &Content, world: &mut World, skill: SkillId, by: Pts, sink: &mut dyn Sink) {
    let more = lessons::share(content, world, skill);
    let Some(points) = world.skills.get_mut(usize::from(skill.0)) else {
        return;
    };
    let old = *points;
    *points = old.add_capped(lessons::more(old, by, more));
    let rose = points.0 - old.0;
    if rose == 0 {
        return;
    }
    sink.push(Event::Gained {
        skill,
        by: Pts(rose),
    });
    if points.whole() > old.whole() {
        sink.push(Event::Whole {
            skill,
            level: points.whole(),
        });
    }
}

/// Gives each of `chars` its share of a gain of `gain`.
pub(crate) fn raise_chars(
    content: &Content,
    world: &mut World,
    chars: &[(CharId, Mult)],
    gain: Pts,
    sink: &mut dyn Sink,
) {
    for &(ch, part) in chars {
        let headroom = &content.tuning.core.char_headroom;
        let headroom = headroom.at(i64::from(world.char(ch).0));
        let by = apply_mults(u64::from(gain.0), &[part, headroom]);
        raise_char(world, ch, Pts(u32::try_from(by).unwrap_or(u32::MAX)), sink);
    }
}

/// Raises characteristic `ch` by `by` (never past 100): `CharGained` by
/// what it rose.
fn raise_char(world: &mut World, ch: CharId, by: Pts, sink: &mut dyn Sink) {
    let Some(points) = world.chars.get_mut(usize::from(ch.0)) else {
        return;
    };
    let old = *points;
    *points = old.add_capped(by);
    let rose = points.0 - old.0;
    if rose > 0 {
        sink.push(Event::CharGained { ch, by: Pts(rose) });
    }
}
