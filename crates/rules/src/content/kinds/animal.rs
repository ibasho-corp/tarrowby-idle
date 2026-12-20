//! Animal species for the ranch's pens.
//! Declared by ticket 0201; filled by the ranch ticket.

use serde::Deserialize;

/// A animal species as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawSpecies {}

/// A animal species, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeciesDef {}
