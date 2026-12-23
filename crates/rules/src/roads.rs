//! Roads: the stretches laid to each place, and what they give.
//!
//! Declared by ticket 0309 as a compiling stub, so that every system has its
//! file, its place in the world and its clock before any is built; filled by
//! ticket 0227.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::save::dto::{Loader, SavePart};

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roads {}

/// What happened in this system: nothing yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the events"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum RoadEvent {}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoadsDto {}

impl SavePart for Roads {
    type Dto = RoadsDto;

    fn to_dto(&self, _content: &Content) -> RoadsDto {
        RoadsDto {}
    }

    fn from_dto(_dto: RoadsDto, _load: &mut Loader<'_>) -> Roads {
        Roads {}
    }
}
