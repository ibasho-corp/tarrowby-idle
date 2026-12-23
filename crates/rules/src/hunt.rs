//! Great beasts and bounties: what a fighter comes back for.
//!
//! Declared by ticket 0309 as a compiling stub, so that every system has its
//! file, its place in the world and its clock before any is built; filled by
//! ticket 0330.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::save::dto::{Loader, SavePart};
use crate::time::Hooks;

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunt {}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HuntDto {}

impl SavePart for Hunt {
    type Dto = HuntDto;

    fn to_dto(&self, _content: &Content) -> HuntDto {
        HuntDto {}
    }

    fn from_dto(_dto: HuntDto, _load: &mut Loader<'_>) -> Hunt {
        Hunt {}
    }
}
