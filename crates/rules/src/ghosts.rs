//! Ghost hunting: haunted places, the pack, what is known of each ghost.
//!
//! Declared by ticket 0309 as a compiling stub, so that every system has its
//! file, its place in the world and its clock before any is built; filled by
//! ticket 0228.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::Sink;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GhostCmd {}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ghosts {}

/// What happened in this system: nothing yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the events"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum GhostEvent {}

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here.
pub(crate) fn apply(_sim: &mut Sim, cmd: &GhostCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhostsDto {}

impl SavePart for Ghosts {
    type Dto = GhostsDto;

    fn to_dto(&self, _content: &Content) -> GhostsDto {
        GhostsDto {}
    }

    fn from_dto(_dto: GhostsDto, _load: &mut Loader<'_>) -> Ghosts {
        Ghosts {}
    }
}
