//! Tracks: deity, priesthood and meditation paths with their levels.
//! Declared by ticket 0201; filled by the tracks ticket.

use serde::Deserialize;

/// A track as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawTrack {}

/// A track, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackDef {}
