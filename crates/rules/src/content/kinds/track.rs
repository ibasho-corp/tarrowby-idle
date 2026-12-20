//! Tracks: deity, priesthood and meditation paths with their levels.
//! Declared by ticket 0201; filled by the tracks ticket.

use serde::Deserialize;

/// A track as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTrack {
    /// Its id (ticket 0203 gives it, so references resolve; the rest is its system's ticket's).
    pub id: String,
}

/// A track, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackDef {
    /// Its id.
    pub id: String,
}
