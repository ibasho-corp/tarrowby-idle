//! Farm plots: sowing, tending, growing, harvesting.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1).

use serde::{Deserialize, Serialize};

use crate::event::Sink;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::time::Hooks;

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FarmCmd {}

/// This system's part of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farm {}

/// What happened in this system: nothing yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the events"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum FarmEvent {}

/// This system's tuning part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct FarmTuning {}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here; its ticket refuses with `Refusal::NotYet` until it lands.
pub(crate) fn apply(_sim: &mut Sim, cmd: &FarmCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}
