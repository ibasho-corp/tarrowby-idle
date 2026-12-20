//! Creatures and their prefixes.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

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
