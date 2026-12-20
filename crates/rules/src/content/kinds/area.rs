//! Combat areas and their foes.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A combat area as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawArea {}

/// A combat area, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AreaDef {}
