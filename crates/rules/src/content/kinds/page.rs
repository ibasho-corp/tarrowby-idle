//! Sidebar groups and pages, with their layouts and tabs.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A sidebar group as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawGroup {}

/// A sidebar group, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupDef {}

/// A sidebar page as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawPage {}

/// A sidebar page, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageDef {}
