//! Tuning: the numbers every system reads, one part per system, each in
//! its system's file. The core and start parts live here. Declared by
//! ticket 0201; ticket 0203 fills the core and start parts.

use serde::{Deserialize, Deserializer};

use crate::body::BodyTuning;
use crate::combat::{CombatTuning, RawCombat};
use crate::content::cx::{Cx, Origin};
use crate::farm::FarmTuning;
use crate::ids::{CharId, ItemId, ProjectId, SkillId};
use crate::ranch::RanchTuning;
use crate::rarity::RarityTuning;
use crate::tracks::FaithTuning;
use crate::units::{Chance, Coins, Curve, Dec, Mult, Pts, Ql, Scaled, Steps};

/// Every tuning part of the built content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tuning {
    /// The action engine's curves and constants.
    pub core: CoreTuning,
    /// Healing.
    pub body: BodyTuning,
    /// Sparks and rarity tiers.
    pub rarity: RarityTuning,
    /// Swings, wounds, fleeing.
    pub combat: CombatTuning,
    /// Faith, favor and prayer.
    pub faith: FaithTuning,
    /// Plots and growth.
    pub farm: FarmTuning,
    /// Pens and breeding.
    pub ranch: RanchTuning,
    /// What a new world starts with.
    pub start: StartTuning,
}

/// A unit read as content writes it ([`Dec`]), for a field of a built
/// struct that content writes directly.
fn dec<'de, D: Deserializer<'de>, T: Scaled>(d: D) -> Result<T, D::Error> {
    Dec::<T>::deserialize(d).map(|v| v.0)
}

/// A duration (`"12h"`) as whole seconds, rounded up.
fn seconds<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    dec::<D, Steps>(d).map(|s| s.0.div_ceil(Steps::PER_SECOND))
}

/// The sweet spot: a whole multiplier of the skill, in hundredths, and an
/// offset (`(77, "23")`).
fn sweet<'de, D: Deserializer<'de>>(d: D) -> Result<(u32, Pts), D::Error> {
    <(u32, Dec<Pts>)>::deserialize(d).map(|(k, p)| (k, p.0))
}

/// The action engine's curves and constants (chance, gain, speed, quality,
/// improving, prices, the offline cap). Content writes every field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoreTuning {
    /// Success chance by margin (effective skill minus difficulty).
    pub success: Curve<Pts, Chance>,
    /// Gain by success chance: most near even odds.
    pub chance_factor: Curve<Chance, Mult>,
    /// Gain as the skill nears 100.
    pub headroom: Curve<Pts, Mult>,
    /// Attempt time by effective skill.
    pub speed: Curve<Pts, Mult>,
    /// Effective-skill bonus by tool quality.
    pub tool_bonus: Curve<Ql, Pts>,
    /// Attempt time by tool quality.
    pub tool_speed: Curve<Ql, Mult>,
    /// Gathering's target quality by effective skill.
    pub ql_from_skill: Curve<Pts, Ql>,
    /// Making's highest quality by effective skill.
    pub ql_cap_make: Curve<Pts, Ql>,
    /// Effective-skill bonus by a linked characteristic.
    pub char_bonus: Curve<Pts, Pts>,
    /// Familiarity level by completions (as whole points).
    pub fam_level: Curve<Pts, Pts>,
    /// Effective-skill bonus by familiarity.
    pub fam_bonus: Curve<Pts, Pts>,
    /// Attempt time by familiarity.
    pub fam_speed: Curve<Pts, Mult>,
    /// The lowest quality share by familiarity.
    pub fam_floor: Curve<Pts, Mult>,
    /// Tool wear by its quality.
    pub wear_by_ql: Curve<Ql, Mult>,
    /// Tool effect by its damage.
    pub damage_penalty: Curve<Ql, Mult>,
    /// What a parent skill's level is divided by in a child's check.
    pub parent_divisor: u32,
    /// What a tool skill's level is divided by in a check.
    pub tool_skill_divisor: u32,
    /// The share of gain a tool skill gets.
    #[serde(deserialize_with = "dec")]
    pub tool_skill_share: Mult,
    /// A characteristic's gain as it rises.
    pub char_headroom: Curve<Pts, Mult>,
    /// The most one attempt gains.
    #[serde(deserialize_with = "dec")]
    pub gain_cap: Pts,
    /// Improving's difficulty by the item's quality.
    pub improve_difficulty: Curve<Ql, Pts>,
    /// Improving's highest quality by effective skill.
    pub improve_cap: Curve<Pts, Ql>,
    /// Quality one improving step adds by effective skill.
    pub improve_step: Curve<Pts, Ql>,
    /// An item at or above `skill × .0 / 100 + .1` improves in the sweet spot.
    #[serde(deserialize_with = "sweet")]
    pub sweet_spot: (u32, Pts),
    /// Gain in the sweet spot.
    #[serde(deserialize_with = "dec")]
    pub sweet_mult: Mult,
    /// Damage a failed improving step does.
    #[serde(deserialize_with = "dec")]
    pub fail_damage: Ql,
    /// The chance a failure is critical.
    #[serde(deserialize_with = "dec")]
    pub crit_fail: Chance,
    /// Quality a critical failure takes.
    #[serde(deserialize_with = "dec")]
    pub crit_loss: Ql,
    /// The most away time that counts, in seconds.
    #[serde(deserialize_with = "seconds")]
    pub offline_cap: u64,
    /// Price by quality.
    pub price_by_ql: Curve<Ql, Mult>,
    /// The share of the price selling gives.
    #[serde(deserialize_with = "dec")]
    pub sell_ratio: Mult,
}

impl CoreTuning {
    /// The curves that must never turn back (each rises or falls the whole
    /// way), by name.
    #[must_use]
    pub fn monotonic(&self) -> [(&'static str, bool); 10] {
        [
            ("success", self.success.is_monotonic()),
            ("headroom", self.headroom.is_monotonic()),
            ("speed", self.speed.is_monotonic()),
            ("tool_bonus", self.tool_bonus.is_monotonic()),
            ("ql_from_skill", self.ql_from_skill.is_monotonic()),
            ("ql_cap_make", self.ql_cap_make.is_monotonic()),
            ("char_bonus", self.char_bonus.is_monotonic()),
            ("fam_level", self.fam_level.is_monotonic()),
            ("improve_cap", self.improve_cap.is_monotonic()),
            ("price_by_ql", self.price_by_ql.is_monotonic()),
        ]
    }
}

/// What a new world starts with, as content writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStart {
    /// Skills above their own start.
    #[serde(default)]
    pub skills: Vec<(String, Dec<Pts>)>,
    /// Characteristics above their own start.
    #[serde(default)]
    pub chars: Vec<(String, Dec<Pts>)>,
    /// Stacks in the bank: item, count, quality.
    #[serde(default)]
    pub bank: Vec<(String, u32, Dec<Ql>)>,
    /// Tools (instances): item, quality.
    #[serde(default)]
    pub tools: Vec<(String, Dec<Ql>)>,
    /// What is worn or held (instances): item, quality.
    #[serde(default)]
    pub worn: Vec<(String, Dec<Ql>)>,
    /// Money.
    #[serde(default)]
    pub coins: Option<Dec<Coins>>,
    /// Stations given, not built.
    #[serde(default)]
    pub stations: Vec<String>,
    /// Bank slots.
    #[serde(default)]
    pub bank_slots: Option<u16>,
}

/// What a new world starts with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartTuning {
    /// Skills above their own start.
    pub skills: Vec<(SkillId, Pts)>,
    /// Characteristics above their own start.
    pub chars: Vec<(CharId, Pts)>,
    /// Stacks in the bank: item, count, quality.
    pub bank: Vec<(ItemId, u32, Ql)>,
    /// Tools (instances): item, quality.
    pub tools: Vec<(ItemId, Ql)>,
    /// What is worn or held (instances): item, quality.
    pub worn: Vec<(ItemId, Ql)>,
    /// Money.
    pub coins: Coins,
    /// Stations given, not built.
    pub stations: Vec<ProjectId>,
    /// Bank slots.
    pub bank_slots: u16,
}

/// Bank slots when the start part doesn't say.
pub const BANK_SLOTS: u16 = 24;

/// Builds `raw`.
pub fn resolve_start(raw: &RawStart, at: &Origin, cx: &mut Cx) -> StartTuning {
    StartTuning {
        skills: raw
            .skills
            .iter()
            .map(|(s, p)| (cx.skill(at, s), p.0))
            .collect(),
        chars: raw
            .chars
            .iter()
            .map(|(c, p)| (cx.char(at, c), p.0))
            .collect(),
        bank: raw
            .bank
            .iter()
            .map(|(i, n, q)| (cx.item(at, i), *n, q.0))
            .collect(),
        tools: raw
            .tools
            .iter()
            .map(|(i, q)| (cx.item(at, i), q.0))
            .collect(),
        worn: raw
            .worn
            .iter()
            .map(|(i, q)| (cx.item(at, i), q.0))
            .collect(),
        coins: Cx::or(raw.coins.as_ref(), Coins(0)),
        stations: raw.stations.iter().map(|p| cx.project(at, p)).collect(),
        bank_slots: raw.bank_slots.unwrap_or(BANK_SLOTS),
    }
}

/// One tuning part as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawTuning {
    /// The core part.
    Core(Box<CoreTuning>),
    /// The body part.
    Body(BodyTuning),
    /// The rarity part.
    Rarity(RarityTuning),
    /// The combat part.
    Combat(RawCombat),
    /// The faith part.
    Faith(FaithTuning),
    /// The farm part.
    Farm(FarmTuning),
    /// The ranch part.
    Ranch(RanchTuning),
    /// The start part.
    Start(RawStart),
}

impl RawTuning {
    /// The part's name, for a problem of two of it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            RawTuning::Core(_) => "Core",
            RawTuning::Body(_) => "Body",
            RawTuning::Rarity(_) => "Rarity",
            RawTuning::Combat(_) => "Combat",
            RawTuning::Faith(_) => "Faith",
            RawTuning::Farm(_) => "Farm",
            RawTuning::Ranch(_) => "Ranch",
            RawTuning::Start(_) => "Start",
        }
    }
}
