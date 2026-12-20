//! Equipping and unequipping, slots and the stats gear gives.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds the tool part (§9.5): which
//! owned tool an action uses and how well a damaged tool works. Slots and
//! `GearCmd` come with the gear ticket.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Sink;
use crate::ids::{InstanceId, ToolKind};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, Instance};
use crate::units::Ql;

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GearCmd {}

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here; its ticket refuses with `Refusal::NotYet` until it lands.
pub(crate) fn apply(_sim: &mut Sim, cmd: &GearCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}

/// How well `instance` works: its quality times `damage_penalty` of its
/// damage, floored once.
#[must_use]
pub fn effective_ql(content: &Content, instance: &Instance) -> Ql {
    let penalty = content
        .tuning
        .core
        .damage_penalty
        .at(i64::from(instance.damage.0));
    let ql = penalty.apply(u64::from(instance.ql.0));
    Ql(u32::try_from(ql).unwrap_or(u32::MAX)).min(Ql::MAX)
}

/// The tool of `kind` an action uses: of the owned, unbroken instances
/// whose item is a tool of that kind, the highest effective quality, then
/// the lowest `InstanceId`. Says the instance and its effective quality.
#[must_use]
pub fn best_tool(content: &Content, bank: &Bank, kind: ToolKind) -> Option<(InstanceId, Ql)> {
    let mut best: Option<(InstanceId, Ql)> = None;
    for (id, instance) in &bank.instances {
        let is_kind = content
            .items
            .get(instance.item)
            .tool
            .as_ref()
            .is_some_and(|t| t.kind == kind);
        if !is_kind || instance.damage >= Ql::MAX {
            continue;
        }
        let ql = effective_ql(content, instance);
        // Instances come in ascending id order: only a strictly better one
        // replaces the one found first.
        if best.is_none_or(|(_, b)| ql > b) {
            best = Some((*id, ql));
        }
    }
    best
}
