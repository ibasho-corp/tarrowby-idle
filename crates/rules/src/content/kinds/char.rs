//! Characteristics and what each point above the base gives.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A characteristic as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawChar {}

/// A characteristic, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CharDef {}
