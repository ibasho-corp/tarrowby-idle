//! Materials: class, tier, difficulty and value.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A material as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawMaterial {}

/// A material, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaterialDef {}
