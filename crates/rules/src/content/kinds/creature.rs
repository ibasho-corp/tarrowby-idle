//! Creatures and their prefixes, with the kinds of damage and the body
//! zones combat and modifiers name. Declared by ticket 0201; ticket 0203
//! adds the kinds of damage and the zones.

use serde::Deserialize;

/// A kind of damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum DmgKind {
    /// Blunt.
    #[default]
    Crush,
    /// Cutting.
    Slash,
    /// Piercing.
    Pierce,
    /// Teeth.
    Bite,
    /// Fire.
    Burn,
    /// Frost.
    Cold,
    /// Acid.
    Acid,
}

/// A body zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Zone {
    /// Head and shoulders.
    High,
    /// Body and arms.
    #[default]
    Mid,
    /// Legs and feet.
    Low,
}

/// A creature as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawCreature {}

/// A creature, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreatureDef {}

/// A creature prefix as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawPrefix {}

/// A creature prefix, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrefixDef {}
