//! The medicine bag: dressings, salves and tonics used by themselves.
//!
//! Declared by ticket 0309 as a compiling stub, so that every system has its
//! file, its place in the world and its clock before any is built; filled by
//! ticket 0340.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Sink;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::time::Hooks;

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MedicineCmd {}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Medicine {}

/// What happened in this system: nothing yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the events"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum MedicineEvent {}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here.
pub(crate) fn apply(
    _sim: &mut Sim,
    cmd: &MedicineCmd,
    _sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    match *cmd {}
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MedicineDto {}

impl SavePart for Medicine {
    type Dto = MedicineDto;

    fn to_dto(&self, _content: &Content) -> MedicineDto {
        MedicineDto {}
    }

    fn from_dto(_dto: MedicineDto, _load: &mut Loader<'_>) -> Medicine {
        Medicine {}
    }
}
