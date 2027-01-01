//! Tuning: the numbers every system reads, one part per system, each in
//! its system's file. The core and start parts live here. Declared by
//! ticket 0201; ticket 0203 fills the core and start parts.

use serde::{Deserialize, Deserializer};

use crate::body::BodyTuning;
use crate::combat::{CombatTuning, RawCombat};
use crate::content::cx::{Cx, Origin};
use crate::farm::{FarmTuning, RawFarm};
use crate::hunt::{HuntTuning, RawHunt};
use crate::ids::{CharId, ItemId, ProjectId, SkillId};
use crate::medicine::{MedicineTuning, RawMedicine};
use crate::pets::{PetsTuning, RawPets};
use crate::ranch::{RanchTuning, RawRanch};
use crate::rarity::RarityTuning;
use crate::tracks::FaithTuning;
use crate::units::{Chance, Coins, Curve, Dec, Mult, Pts, Ql, Scaled, Steps, Worth};
use crate::veins::{RawSeams, SeamTuning};

/// Every tuning part of the built content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tuning {
    /// The action engine's curves and constants.
    pub core: CoreTuning,
    /// Healing.
    pub body: BodyTuning,
    /// Lucky moments and what the tiers give.
    pub rarity: RarityTuning,
    /// Swings, wounds, fleeing.
    pub combat: CombatTuning,
    /// Faith, favor and prayer.
    pub faith: FaithTuning,
    /// Plots and growth.
    pub farm: FarmTuning,
    /// Pens and breeding.
    pub ranch: RanchTuning,
    /// When pets come, and what they give.
    pub pets: PetsTuning,
    /// Fires in hearths.
    pub fires: FireTuning,
    /// What a new world starts with.
    pub start: StartTuning,
    /// The medicine bag's.
    pub medicine: MedicineTuning,
    /// Camps and great beasts.
    pub hunt: HuntTuning,
    /// Pure seams.
    pub seams: SeamTuning,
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

/// A duration as steps, at least 1.
fn length<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    dec::<D, Steps>(d).map(|s| s.clamp_u32().max(1))
}

/// All of it, whatever the level.
fn whole() -> Curve<Pts, Mult> {
    Curve::flat(i64::from(Mult::SCALE))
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
    /// The share of its lesson a foe still gives by how far the skill is above
    /// the level the foe is a match for (all of it if not written).
    #[serde(default = "whole")]
    pub outgrown_foe: Curve<Pts, Mult>,
    /// The same for work, by how far the skill is above its difficulty.
    #[serde(default = "whole")]
    pub outgrown_work: Curve<Pts, Mult>,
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
    /// What a ware does for the work that uses it.
    pub ware: WareTuning,
    /// The use after which a thing loses a little quality, in steps.
    #[serde(deserialize_with = "length")]
    pub wear_every: u32,
    /// The share of its quality it loses then.
    #[serde(deserialize_with = "dec")]
    pub wear_share: Mult,
    /// What a parent skill's level is divided by in a child's check.
    pub parent_divisor: u32,
    /// What a tool skill's level is divided by in a check.
    pub tool_skill_divisor: u32,
    /// The share of gain a tool skill gets.
    #[serde(deserialize_with = "dec")]
    pub tool_skill_share: Mult,
    /// What practice with each kind of hand tool is worth.
    pub tool_practice: Vec<PracticeTuning>,
    /// A characteristic's gain as it rises.
    pub char_headroom: Curve<Pts, Mult>,
    /// The most one attempt gains.
    #[serde(deserialize_with = "dec")]
    pub gain_cap: Pts,
    /// The highest quality an item can be upgraded to, by effective skill
    /// without a tool's help.
    pub upgrade_limit: Curve<Pts, Ql>,
    /// An upgrade step's difficulty by the item's quality.
    pub upgrade_difficulty: Curve<Ql, Pts>,
    /// The quality one pass adds by the item's quality, every step good.
    pub upgrade_gain: Curve<Ql, Ql>,
    /// The share of it by how far the item is below the limit.
    pub upgrade_room: Curve<Ql, Mult>,
    /// The share of it by how far the tool's or the material's quality is
    /// above the item's.
    pub upgrade_help: Curve<Ql, Mult>,
    /// What a pass with no miss multiplies its quality by.
    #[serde(deserialize_with = "dec")]
    pub clean_bonus: Mult,
    /// The lost quality one unit of material brings back at most.
    #[serde(deserialize_with = "dec")]
    pub restore_by: Ql,
    /// How long that takes, in steps.
    #[serde(deserialize_with = "length")]
    pub restore_time: u32,
    /// The lost quality at which the character restores what it uses.
    #[serde(deserialize_with = "dec")]
    pub upkeep_from: Ql,
    /// The most away time that counts, in seconds.
    #[serde(deserialize_with = "seconds")]
    pub offline_cap: u64,
    /// Price by quality.
    pub price_by_ql: Curve<Ql, Mult>,
    /// The share of the price selling gives.
    #[serde(deserialize_with = "dec")]
    pub sell_ratio: Mult,
}

/// What a bowl, jar, jug or crucible does for the work that uses one
/// ([`crate::work::ware`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WareTuning {
    /// The quality it adds, by its own.
    pub ql: Curve<Ql, Ql>,
}

/// What practice with a kind of hand tool, which has no skill of its own, is worth.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeTuning {
    /// The kind of tool, by its id.
    pub kind: String,
    /// The share of the work's own skill it adds to a check.
    #[serde(deserialize_with = "dec")]
    pub share: Mult,
}

impl CoreTuning {
    /// The curves that must never turn back (each rises or falls the whole
    /// way), by name.
    #[must_use]
    pub fn monotonic(&self) -> [(&'static str, bool); 16] {
        [
            ("success", self.success.is_monotonic()),
            ("headroom", self.headroom.is_monotonic()),
            ("outgrown_foe", self.outgrown_foe.is_monotonic()),
            ("outgrown_work", self.outgrown_work.is_monotonic()),
            ("speed", self.speed.is_monotonic()),
            ("tool_bonus", self.tool_bonus.is_monotonic()),
            ("ql_from_skill", self.ql_from_skill.is_monotonic()),
            ("ql_cap_make", self.ql_cap_make.is_monotonic()),
            ("char_bonus", self.char_bonus.is_monotonic()),
            ("fam_level", self.fam_level.is_monotonic()),
            ("upgrade_limit", self.upgrade_limit.is_monotonic()),
            ("upgrade_difficulty", self.upgrade_difficulty.is_monotonic()),
            ("upgrade_room", self.upgrade_room.is_monotonic()),
            ("upgrade_help", self.upgrade_help.is_monotonic()),
            ("price_by_ql", self.price_by_ql.is_monotonic()),
            ("ware", self.ware.ql.is_monotonic()),
        ]
    }
}

/// Fires in hearths (`crate::fires`). With none of it nothing burns as a log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireTuning {
    /// The tag of what burns as a log does.
    pub tag: String,
    /// The tag of what a station that needs a fire burns unasked.
    #[serde(default)]
    pub basic: String,
    /// How much faster a log makes work beside it.
    #[serde(deserialize_with = "dec")]
    pub heat: Mult,
    /// How long a log of quality 50 lasts, in steps.
    #[serde(deserialize_with = "length")]
    pub burns: u32,
    /// The skill that makes fuel last, which work by a fire teaches.
    pub skill: Option<String>,
    /// The share of what that work teaches, before its tool's help.
    #[serde(deserialize_with = "dec")]
    pub share: Mult,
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
    pub coins: Option<Dec<Worth>>,
    /// Stations given, not built.
    #[serde(default)]
    pub stations: Vec<String>,
    /// Bank slots.
    #[serde(default)]
    pub bank_slots: Option<u16>,
    /// Kinds the hold has room for.
    #[serde(default)]
    pub hold_kinds: Option<u16>,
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
    /// Kinds the hold has room for ([`crate::hold`]).
    pub hold_kinds: u16,
}

/// Bank slots when the start part doesn't say.
pub const BANK_SLOTS: u16 = 24;

/// Kinds the hold has room for when the start part doesn't say.
pub const HOLD_KINDS: u16 = 10;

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
        coins: cx.whole(at, "coins", raw.coins.as_ref()),
        stations: raw.stations.iter().map(|p| cx.project(at, p)).collect(),
        bank_slots: raw.bank_slots.unwrap_or(BANK_SLOTS),
        hold_kinds: raw.hold_kinds.unwrap_or(HOLD_KINDS),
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
    Farm(Box<RawFarm>),
    /// The ranch part.
    Ranch(Box<RawRanch>),
    /// The pets part.
    Pets(RawPets),
    /// The start part.
    Start(RawStart),
    /// The part of fires.
    Fires(FireTuning),
    /// The medicine bag's.
    Medicine(RawMedicine),
    /// Camps and great beasts.
    Hunt(Box<RawHunt>),
    /// Pure seams.
    Seams(RawSeams),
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
            RawTuning::Pets(_) => "Pets",
            RawTuning::Start(_) => "Start",
            RawTuning::Fires(_) => "Fires",
            RawTuning::Medicine(_) => "Medicine",
            RawTuning::Hunt(_) => "Hunt",
            RawTuning::Seams(_) => "Seams",
        }
    }
}
