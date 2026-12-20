//! Projects and stations: parts, modifiers, fuel.
//! Declared by ticket 0201; filled by the projects ticket.

use serde::Deserialize;

/// A project as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawProject {}

/// A project, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectDef {}
