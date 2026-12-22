//! Modifiers (`docs/architecture.md` §10.2): one fold of every bonus
//! (characteristics, gear, rarity, enchants, buffs, stations, tracks,
//! familiarity), with the breakdown a tooltip shows.
//!
//! Declared by ticket 0201 as a stub that folds nothing (§3, §10.2). Ticket
//! 0203 adds the shape content writes a modifier in ([`Modifier`]: a
//! characteristic's points, gear and prefixes carry them); the fold is its
//! system's ticket.

use serde::Deserialize;

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::creature::DmgKind;
use crate::ids::{GroupId, SkillId};
use crate::sim::Sim;
use crate::units::dec::{parse_duration, parse_signed};
use crate::units::{DecError, Steps};

/// Which actions a modifier reaches. Content writes skills and groups by
/// their string ids (`Sel<String, String>`); the built one holds dense ids.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Sel<S = SkillId, G = GroupId> {
    /// Every action.
    All,
    /// One skill's actions.
    Skill(S),
    /// The actions of a sidebar group's skills.
    Group(G),
    /// One kind of action.
    Kind(ActionKind),
}

impl Sel {
    /// Whether it reaches the action `def`.
    #[must_use]
    pub fn reaches(&self, content: &Content, def: &ActionDef) -> bool {
        match *self {
            Sel::All => true,
            Sel::Skill(skill) => skill == def.skill,
            Sel::Group(group) => content
                .skills
                .get(def.skill)
                .page
                .is_some_and(|page| content.pages.get(page).group == group),
            Sel::Kind(kind) => kind == def.kind,
        }
    }
}

/// What a modifier changes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Target<S = Sel> {
    /// Effective skill.
    Effective(S),
    /// Success chance.
    Chance(S),
    /// Skill gained.
    Gain(S),
    /// Skill gained before the headroom.
    GainBase(S),
    /// Attempt time.
    Speed(S),
    /// Quality made.
    Ql(S),
    /// Chance of an input given back.
    Refund(S),
    /// Chance of a doubled output.
    Double(S),
    /// Tool wear.
    Wear(S),
    /// Forbids a kind of action.
    Blocks(ActionKind),
    /// Nutrition.
    Nutrition,
    /// How much away time counts.
    OfflineCap,
    /// Time between sparks.
    RarityGap,
    /// Damage dealt.
    Damage,
    /// Chance to hit.
    Accuracy,
    /// Chance to dodge or parry.
    Defense,
    /// Damage taken of one kind.
    Armour(DmgKind),
    /// Swing time.
    SwingSpeed,
    /// Most favor.
    FavorMax,
    /// Favor regained.
    FavorRegen,
}

/// How a modifier changes its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Adds this, at the target's scale ([`Target::add_digits`]).
    Add(i64),
    /// Multiplies by one plus this, in ten-thousandths: 500 is +5%.
    Pct(i32),
    /// Forbids it.
    Block,
}

/// How content writes an [`Op`]: `Add("0.1")`, `Pct("-0.2%")`, `Block`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawOp {
    /// A signed amount at the target's scale (a duration for time targets).
    Add(String),
    /// A signed share: `"5%"`, `"0.05"`.
    Pct(String),
    /// Forbids it.
    Block,
}

/// One modifier: a target and how it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modifier {
    /// What it changes.
    pub target: Target,
    /// How.
    pub op: Op,
}

/// A modifier as content writes it: `(target: Damage, op: Pct("0.5%"))`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawModifier {
    /// What it changes, skills and groups by string id.
    pub target: Target<Sel<String, String>>,
    /// How.
    pub op: RawOp,
}

impl<S> Target<S> {
    /// The decimal places an `Add` to it is written at; `None` for a
    /// duration (written `"1h"`) or a target nothing adds to.
    #[must_use]
    pub fn add_digits(&self) -> Option<u32> {
        match self {
            Target::Effective(_)
            | Target::Gain(_)
            | Target::GainBase(_)
            | Target::Accuracy
            | Target::Defense => Some(6),
            Target::Chance(_) => Some(9),
            Target::OfflineCap | Target::RarityGap | Target::Blocks(_) => None,
            _ => Some(4),
        }
    }

    /// The same target with its selection mapped by `f`.
    pub fn map<T, E>(self, f: impl FnOnce(S) -> Result<T, E>) -> Result<Target<T>, E> {
        Ok(match self {
            Target::Effective(s) => Target::Effective(f(s)?),
            Target::Chance(s) => Target::Chance(f(s)?),
            Target::Gain(s) => Target::Gain(f(s)?),
            Target::GainBase(s) => Target::GainBase(f(s)?),
            Target::Speed(s) => Target::Speed(f(s)?),
            Target::Ql(s) => Target::Ql(f(s)?),
            Target::Refund(s) => Target::Refund(f(s)?),
            Target::Double(s) => Target::Double(f(s)?),
            Target::Wear(s) => Target::Wear(f(s)?),
            Target::Blocks(k) => Target::Blocks(k),
            Target::Nutrition => Target::Nutrition,
            Target::OfflineCap => Target::OfflineCap,
            Target::RarityGap => Target::RarityGap,
            Target::Damage => Target::Damage,
            Target::Accuracy => Target::Accuracy,
            Target::Defense => Target::Defense,
            Target::Armour(k) => Target::Armour(k),
            Target::SwingSpeed => Target::SwingSpeed,
            Target::FavorMax => Target::FavorMax,
            Target::FavorRegen => Target::FavorRegen,
        })
    }
}

impl RawOp {
    /// The op for `target`, its amount read at the target's scale.
    pub fn resolve<S>(&self, target: &Target<S>) -> Result<Op, DecError> {
        match self {
            RawOp::Block => Ok(Op::Block),
            RawOp::Pct(text) => {
                let raw = parse_signed(text, 4)?;
                i32::try_from(raw)
                    .map(Op::Pct)
                    .map_err(|_| DecError::OutOfRange)
            }
            RawOp::Add(text) => {
                if let Some(digits) = target.add_digits() {
                    return parse_signed(text, digits).map(Op::Add);
                }
                let (sign, body) = match text.trim().strip_prefix('-') {
                    Some(body) => (-1, body),
                    None => (1, text.trim()),
                };
                let steps = Steps(u64::from(parse_duration(body)?));
                Ok(Op::Add(sign * i64::try_from(steps.0).unwrap_or(i64::MAX)))
            }
        }
    }
}

/// Every modifier in force: none until its ticket lands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mods {}

impl Mods {
    /// The modifiers in force in `sim`: none yet, so every value is its base.
    #[must_use]
    pub fn of(_sim: &Sim) -> Mods {
        Mods {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops_read_at_the_targets_scale() {
        let pct = RawOp::Pct("0.5%".into());
        assert_eq!(pct.resolve(&Target::<Sel>::Damage), Ok(Op::Pct(50)));
        let add = RawOp::Add("0.1".into());
        assert_eq!(add.resolve(&Target::<Sel>::Defense), Ok(Op::Add(100_000)));
        assert_eq!(add.resolve(&Target::<Sel>::Nutrition), Ok(Op::Add(1_000)));
        let time = RawOp::Add("-1m".into());
        assert_eq!(
            time.resolve(&Target::<Sel>::OfflineCap),
            Ok(Op::Add(-3_600))
        );
        assert_eq!(RawOp::Block.resolve(&Target::<Sel>::Damage), Ok(Op::Block));
    }
}
