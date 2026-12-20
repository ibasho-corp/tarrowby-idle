//! Rarity sparks: the clock between them and the tiers they give.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1).

use crate::time::Hooks;
use serde::{Deserialize, Serialize};

/// This system's part of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarityClock {}

/// This system's tuning part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RarityTuning {}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;
