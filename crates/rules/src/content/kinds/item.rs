//! Items (with their tool, equipment and food parts) and enchants.
//! Declared by ticket 0201; filled by ticket 0203 (enchants: their system's ticket).

use serde::Deserialize;

/// A item as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawItem {}

/// A item, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDef {}

/// A enchant as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawEnchant {}

/// A enchant, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnchantDef {}
