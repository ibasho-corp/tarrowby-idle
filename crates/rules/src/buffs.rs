//! Timed buffs and Rested, and their drain (`docs/architecture.md` §10.4).
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1).

use serde::{Deserialize, Serialize};

use crate::time::Hooks;

/// The buffs on the character, and Rested.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buffs {}

/// A buff as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawBuff {}

/// A buff, built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuffDef {}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;
