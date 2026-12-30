//! Effective skill and the success chance (`docs/architecture.md` §9.3).
//!
//! ```text
//! eff    = skill + parent / parent_divisor + tool skill / tool_skill_divisor
//!        (or skill x its kind's share in tool_practice, with a hand tool)
//!        + tool_bonus(tool's QL) + char_bonus(primary characteristic)
//!        + fam_bonus(familiarity level) + the lasting bonuses (`mods`)
//! margin = eff - difficulty                        (millionths of a point)
//! chance = success(margin) + characteristics (Reason), clamped to [1%, 99%];
//!          certain when it never fails
//! ```
//!
//! The parts are kept apart so a tooltip can list them, and so the gain a
//! parent, a characteristic and a tool skill get can be worked out without
//! the tool's help (Wurm: tool bonuses don't carry to the parent).

use crate::body;
use crate::content::Content;
use crate::content::kinds::action::ActionDef;
use crate::content::kinds::tuning::CoreTuning;
use crate::ids::{InstanceId, SkillId, ToolKind};
use crate::mods::{self, Modifier, Target, char_mods, fold};
use crate::state::{Bank, World};
use crate::units::{Chance, Pts, Ql};

/// The lowest chance an attempt that can fail has: 1%.
pub const CHANCE_MIN: Chance = Chance(10_000_000);
/// The highest chance an attempt that can fail has: 99%.
pub const CHANCE_MAX: Chance = Chance(990_000_000);

/// The tool an attempt uses: its instance and quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolInHand {
    /// The instance.
    pub instance: InstanceId,
    /// Its quality.
    pub ql: Ql,
    /// Its kind.
    pub kind: Option<ToolKind>,
    /// Its tool skill, if it has one.
    pub skill: Option<SkillId>,
}

/// The parts of an effective skill, each in points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// The skill itself.
    pub skill: Pts,
    /// Its parent's level over `parent_divisor`.
    pub parent: Pts,
    /// The tool skill's level over `tool_skill_divisor`; with a hand tool, which
    /// has none, its practice: a share of the skill.
    pub tool_skill: Pts,
    /// `tool_bonus` of the tool's quality.
    pub tool: Pts,
    /// `char_bonus` of the skill's primary characteristic.
    pub char: Pts,
    /// `fam_bonus` of the action's familiarity level.
    pub familiarity: Pts,
    /// What lasting bonuses add (`Target::Effective`: a station).
    pub help: Pts,
}

impl Parts {
    /// The parts of `def`'s effective skill in `world`, with `tool` in
    /// hand and familiarity at `fam_level`.
    #[must_use]
    pub fn of(
        content: &Content,
        world: &World,
        def: &ActionDef,
        tool: Option<ToolInHand>,
        fam_level: Pts,
    ) -> Parts {
        let help = mods::for_work(content, world, def);
        Parts::with(content, world, (def, help), tool, fam_level)
    }

    /// [`Parts::of`] with the bonuses `help`.
    pub(crate) fn with<'a>(
        content: &Content,
        world: &World,
        (def, help): (&ActionDef, impl Iterator<Item = (&'a Modifier, i64)>),
        tool: Option<ToolInHand>,
        fam_level: Pts,
    ) -> Parts {
        let core = &content.tuning.core;
        let skill_def = content.skills.get(def.skill);
        let skill = world.skill(def.skill);
        let divided = |skill: Option<SkillId>, by: u32| {
            skill.map_or(Pts::ZERO, |s| {
                Pts(world.skill(s).0.checked_div(by).unwrap_or(0))
            })
        };
        let char = skill_def.chars.first().map_or(Pts::ZERO, |&(ch, _)| {
            core.char_bonus.at(i64::from(world.char(ch).0))
        });
        let help = fold(
            help,
            |t| matches!(t, Target::Effective(sel) if sel.reaches(content, def)),
            0,
        );
        Parts {
            skill,
            parent: divided(skill_def.parent, core.parent_divisor),
            tool_skill: match tool.filter(|t| t.skill.is_none()) {
                Some(hand) => practice(content, hand, skill),
                None => divided(tool.and_then(|t| t.skill), core.tool_skill_divisor),
            },
            tool: tool.map_or(Pts::ZERO, |t| tool_bonus(core, t.ql)),
            char,
            familiarity: super::familiarity::bonus(core, fam_level),
            help: Pts(u32::try_from(help).unwrap_or(u32::MAX)),
        }
    }

    /// The effective skill: every part summed.
    #[must_use]
    pub fn eff(&self) -> Pts {
        sum(&[
            self.skill,
            self.parent,
            self.tool_skill,
            self.tool,
            self.char,
            self.familiarity,
            self.help,
        ])
    }

    /// The effective skill without the tool's two parts and the lasting help.
    #[must_use]
    pub fn pre_tool(&self) -> Pts {
        sum(&[self.skill, self.parent, self.char, self.familiarity])
    }
}

/// Points summed without the 100 cap: an effective skill may pass 100
/// (every curve is flat past its last point).
fn sum(parts: &[Pts]) -> Pts {
    Pts(parts.iter().fold(0u32, |a, p| a.saturating_add(p.0)))
}

/// The effective-skill bonus of a tool of quality `ql`.
#[must_use]
pub fn tool_bonus(core: &CoreTuning, ql: Ql) -> Pts {
    core.tool_bonus.at(i64::from(ql.0))
}

/// What practice with `hand` adds to work at `skill`: nothing for a tool of a kind that
/// isn't in `tool_practice`.
fn practice(content: &Content, hand: ToolInHand, skill: Pts) -> Pts {
    let kind = hand.kind.map(|kind| content.tool_kinds.name(kind));
    let mut own = content.tuning.core.tool_practice.iter();
    let own = own.find(|own| Some(own.kind.as_str()) == kind);
    own.map_or(Pts::ZERO, |own| super::gain::share(own.share, skill))
}

/// The tool in hand for `instance`: its quality, kind and tool skill.
#[must_use]
pub fn in_hand(content: &Content, bank: &Bank, instance: InstanceId, ql: Ql) -> ToolInHand {
    let held = bank.instances.get(&instance);
    let tool = held.and_then(|i| content.items.get(i.item).tool.as_ref());
    ToolInHand {
        instance,
        ql,
        kind: tool.map(|t| t.kind),
        skill: tool.and_then(|t| t.skill),
    }
}

/// The margin of effective skill `eff` over `difficulty`, in millionths of
/// a point (negative below).
#[must_use]
pub fn margin(eff: Pts, difficulty: Pts) -> i64 {
    eff.diff(difficulty)
}

/// The chance of `def` at `margin` in `world`: [`chance`], with what the
/// characteristics add (`Target::Chance`: Reason) before the clamp.
#[must_use]
pub fn chance_of(content: &Content, world: &World, def: &ActionDef, margin: i64) -> Chance {
    let base = chance(&content.tuning.core, margin, def.never_fails);
    if def.never_fails {
        return base;
    }
    let with = fold(
        char_mods(content, world),
        |t| matches!(t, Target::Chance(sel) if sel.reaches(content, def)),
        i64::from(base.0),
    );
    Chance(u32::try_from(with).unwrap_or(u32::MAX)).clamp(CHANCE_MIN, CHANCE_MAX)
}

/// `chance` with what the meal and the lasting bonuses add, up to
/// [`CHANCE_MAX`]. Skill is gained as at the chance without them: most is
/// gained near even odds, and help never costs any.
#[must_use]
pub(crate) fn fed<'a>(
    content: &Content,
    world: &World,
    (def, help): (&ActionDef, impl Iterator<Item = (&'a Modifier, i64)>),
    chance: Chance,
) -> Chance {
    if def.never_fails {
        return chance;
    }
    let more = body::gives(content, world).chance;
    let with = fold(
        help,
        |t| matches!(t, Target::Chance(sel) if sel.reaches(content, def)),
        i64::from(chance.0.saturating_add(more.0)),
    );
    Chance(u32::try_from(with).unwrap_or(u32::MAX)).clamp(CHANCE_MIN, CHANCE_MAX)
}

/// The chance of success at `margin`: `success(margin)` clamped to
/// [1%, 99%], or certain for an action that never fails.
#[must_use]
pub fn chance(core: &CoreTuning, margin: i64, never_fails: bool) -> Chance {
    if never_fails {
        return Chance::ONE;
    }
    core.success.at(margin).clamp(CHANCE_MIN, CHANCE_MAX)
}
