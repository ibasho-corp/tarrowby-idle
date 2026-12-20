//! Tuning: the numbers every system reads, one part per system, each in
//! its system's file. The core and start parts live here. Declared by
//! ticket 0201; filled by ticket 0203 and each system's ticket.

use serde::Deserialize;

use crate::body::BodyTuning;
use crate::combat::CombatTuning;
use crate::farm::FarmTuning;
use crate::ranch::RanchTuning;
use crate::rarity::RarityTuning;
use crate::tracks::FaithTuning;

/// Every tuning part of the built content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tuning {
    /// The action engine's curves and constants.
    pub core: CoreTuning,
    /// Stamina, hunger, nutrition, healing.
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

/// The action engine's curves and constants (chance, gain, speed, quality,
/// improving, prices, the offline cap).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct CoreTuning {}

/// What a new world starts with: skills, characteristics, bank, tools,
/// coins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct StartTuning {}

/// One tuning part as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawTuning {
    /// The core part.
    Core(CoreTuning),
    /// The body part.
    Body(BodyTuning),
    /// The rarity part.
    Rarity(RarityTuning),
    /// The combat part.
    Combat(CombatTuning),
    /// The faith part.
    Faith(FaithTuning),
    /// The farm part.
    Farm(FarmTuning),
    /// The ranch part.
    Ranch(RanchTuning),
    /// The start part.
    Start(StartTuning),
}
