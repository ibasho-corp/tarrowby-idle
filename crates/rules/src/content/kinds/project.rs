//! Projects and stations: parts, modifiers, fuel.
//! Declared by ticket 0201; filled by the projects ticket.

use serde::Deserialize;

/// A project as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawProject {
    /// Its id (ticket 0203 gives it, so references resolve; the rest is its system's ticket's).
    pub id: String,
}

/// A project, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectDef {
    /// Its id.
    pub id: String,
}
