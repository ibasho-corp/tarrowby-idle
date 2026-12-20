//! Away time (`docs/architecture.md` §4.2, §10.7): `Away` opens a run capped
//! by the rules, `CatchUp` simulates it in slices, and the report folds what
//! happened.
//!
//! Declared by ticket 0201 as a stub (§3); filled by its system's ticket.

use serde::{Deserialize, Serialize};

use crate::event::{Event, Sink};
use crate::refusal::Refusal;
use crate::sim::Sim;

/// An open away run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayRun {}

/// What happened while away, folded into counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwayReport {}

impl Sink for AwayReport {
    fn push(&mut self, _e: Event) {}
}

/// `Command::Away`: not yet.
pub(crate) fn away(_sim: &mut Sim, _seconds: u64, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}

/// `Command::CatchUp`: not yet.
pub(crate) fn catch_up(_sim: &mut Sim, _steps: u32, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}
