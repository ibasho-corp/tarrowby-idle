//! Improve profiles: the steps an item asks for as it is improved.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A improve profile as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawImprove {}

/// A improve profile, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImproveDef {}
