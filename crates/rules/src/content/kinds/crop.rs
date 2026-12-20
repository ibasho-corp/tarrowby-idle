//! Crops for the farm's plots.
//! Declared by ticket 0201; filled by the farm ticket.

use serde::Deserialize;

/// A crop as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawCrop {}

/// A crop, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CropDef {}
