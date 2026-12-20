//! Loot tables.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A loot table as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawLoot {}

/// A loot table, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootDef {}
