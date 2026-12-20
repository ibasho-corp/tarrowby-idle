//! Bank commands: selling, selling below a quality, locking, splitting; coins.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1).

use serde::{Deserialize, Serialize};

use crate::event::Sink;
use crate::refusal::Refusal;
use crate::sim::Sim;

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BankCmd {}

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here; its ticket refuses with `Refusal::NotYet` until it lands.
pub(crate) fn apply(_sim: &mut Sim, cmd: &BankCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}
