//! The activity system (`docs/architecture.md` §9): starting and stopping
//! actions, and one completion in a fixed order.
//!
//! Declared by ticket 0201 as a stub (§3); filled by its system's ticket.

pub mod check;
pub mod familiarity;
pub mod gain;
pub mod plan;
pub mod quality;
pub mod tools;

use crate::event::Sink;
use crate::ids::{ActionId, InstanceId};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::Until;
use crate::time::Hooks;

/// The activity's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

/// `Command::Start`: not yet.
pub(crate) fn start(
    _sim: &mut Sim,
    _action: ActionId,
    _target: Option<InstanceId>,
    _until: Until,
    _sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}

/// `Command::Stop`: not yet.
pub(crate) fn stop(_sim: &mut Sim, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}
