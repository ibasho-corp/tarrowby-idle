//! Skills: the roster's tree, kinds, parents and linked characteristics.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

/// A skill as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawSkill {}

/// A skill, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillDef {}
