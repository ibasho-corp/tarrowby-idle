//! What a fighter comes back for (ticket 0331): great beasts ([`uniques`]),
//! goblin camps ([`camps`]) and the fighting style.
//!
//! The parts share the save (`World.hunt`), one place in the time loop
//! ([`HOOKS`]), one tuning part, and the places where the fight asks them:
//!
//! ```text
//! before_foe   a foe is about to come       goes into a camp found
//! defender     which foe it is              the camp's, not the place's
//! killed       a foe died                   the camp's next, a great beast's prize
//! ```

pub mod camps;
pub mod uniques;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::combat::threat::Threat;
use crate::combat::trap::Traps;
use crate::combat::{Fight, FightMode, LINES};
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::event::Sink;
use crate::ids::CreatureId;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{World, is_default};
use crate::time::Hooks;

pub use uniques::{Beast, BeastDto, is_beast, rounds, wounds};
pub(crate) use uniques::{HEALS, fightable, hurt, mods, round_lost};

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunt {
    /// The great beasts fought.
    pub beasts: BTreeMap<CreatureId, Beast>,
    /// How the character fights.
    pub style: FightMode,
    /// The wounds the player said to step back at (`combat::flee_at`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub step_back: Option<u8>,
    /// The trap set, and for which foes.
    #[serde(default, skip_serializing_if = "is_default")]
    pub traps: Traps,
    /// The goblin camps.
    #[serde(default, skip_serializing_if = "is_default")]
    pub camps: camps::Camps,
    /// The great beast that is about, and when the next one comes.
    #[serde(default, skip_serializing_if = "is_default")]
    pub uniques: uniques::Uniques,
}

/// This system's tuning part, as content writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RawHunt {
    /// Goblin camps.
    pub camps: camps::RawCamps,
    /// Great beasts.
    pub uniques: uniques::UniquesTuning,
}

/// This system's tuning part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HuntTuning {
    /// Goblin camps.
    pub camps: camps::CampsTuning,
    /// Great beasts.
    pub uniques: uniques::UniquesTuning,
}

/// Builds `raw`.
pub fn resolve_tuning(raw: &RawHunt, at: &Origin, cx: &mut Cx) -> HuntTuning {
    HuntTuning {
        camps: camps::resolve_tuning(&raw.camps, at, cx),
        uniques: raw.uniques.clone(),
    }
}

/// The clocks of all its parts, as one system of the time loop.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due: |sim| camps::next_due(sim).min(uniques::next_due(sim)),
    elapse: |sim, n| {
        camps::elapse(sim, n);
        uniques::elapse(sim, n);
    },
    fire: |sim, sink| {
        if camps::next_due(sim) == 0 {
            camps::fire(sim, sink);
        }
        if uniques::next_due(sim) == 0 {
            uniques::fire(sim, sink);
        }
    },
};

/// A foe is about to come in `fight`: it may be for a camp from here on.
pub(crate) fn before_foe(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) {
    camps::before_foe(sim, fight, sink);
}

/// `creature` died in `fight`, counted in the records already.
pub(crate) fn killed(
    content: &Content,
    world: &mut World,
    (fight, creature): (&mut Fight, CreatureId),
    sink: &mut dyn Sink,
) {
    camps::killed(content, world, (fight, creature), sink);
    uniques::killed(content, world, (fight.area, creature), sink);
}

/// What an away report tells of all its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// Of goblin camps.
    pub camps: camps::Told,
    /// Of great beasts that turned up.
    pub beasts: uniques::Told,
}

impl Told {
    /// Adds the report of the time right after this one's.
    pub fn join(&mut self, next: Told) {
        let Told { camps, beasts } = next;
        self.camps.join(&camps);
        self.beasts.join(&beasts);
    }
}

/// [`Told`], saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToldDto {
    /// Of goblin camps.
    pub camps: camps::ToldDto,
    /// Of great beasts that turned up.
    pub beasts: uniques::ToldDto,
}

impl SavePart for Told {
    type Dto = ToldDto;

    fn to_dto(&self, content: &Content) -> ToldDto {
        ToldDto {
            camps: self.camps.to_dto(content),
            beasts: self.beasts.to_dto(content),
        }
    }

    fn from_dto(dto: ToldDto, load: &mut Loader<'_>) -> Told {
        Told {
            camps: camps::Told::from_dto(dto.camps, load),
            beasts: uniques::Told::from_dto(dto.beasts, load),
        }
    }
}

/// Its part of the world, saved: string ids, every field `default`. A save
/// from before 2026-12-24 may hold a `board` and a `swap_at` too (the bounties,
/// since removed): they are passed over.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HuntDto {
    /// The great beasts fought, by creature id.
    pub beasts: BTreeMap<String, BeastDto>,
    /// The fighting style's name; empty for the first.
    pub style: String,
    /// The wounds the player said to step back at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_back: Option<u8>,
    /// The trap set, by item id; empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trap: String,
    /// The least threat it is set for, by name; empty for the least there is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trap_from: String,
    /// The goblin camps.
    #[serde(skip_serializing_if = "is_default")]
    pub camps: camps::CampsDto,
    /// The great beast that is about.
    #[serde(skip_serializing_if = "is_default")]
    pub uniques: uniques::UniquesDto,
}

/// Puts a row an earlier load didn't know back; `false` for a row of
/// another system.
pub(crate) fn adopt(dto: &mut HuntDto, kind: &str, id: &str, text: &str) -> bool {
    match kind {
        "beast" => uniques::adopt(&mut dto.beasts, id, text),
        "trap" => ron::from_str(text).is_ok_and(|item| {
            if dto.trap.is_empty() {
                dto.trap = item;
            }
            true
        }),
        "camp" => camps::adopt(&mut dto.camps, text),
        _ => false,
    }
}

impl SavePart for Hunt {
    type Dto = HuntDto;

    fn to_dto(&self, content: &Content) -> HuntDto {
        let style = self.style;
        HuntDto {
            beasts: uniques::beasts_dto(&self.beasts, content),
            style: if style == FightMode::Normal {
                String::new()
            } else {
                style.name().to_owned()
            },
            step_back: self.step_back,
            trap: (self.traps.item)
                .map_or_default(|item| content.items.names.name(item).to_owned()),
            trap_from: if self.traps.from == Threat::default() {
                String::new()
            } else {
                self.traps.from.name().to_owned()
            },
            camps: self.camps.to_dto(content),
            uniques: self.uniques.to_dto(content),
        }
    }

    fn from_dto(dto: HuntDto, load: &mut Loader<'_>) -> Hunt {
        let set = Some(&dto.trap).filter(|id| !id.is_empty());
        let item = set.and_then(|id| load.item(id));
        if item.is_none() && set.is_some() {
            load.orphan("trap:".to_owned(), &dto.trap);
        }
        Hunt {
            beasts: uniques::beasts_from(dto.beasts, load),
            style: FightMode::of(&dto.style).unwrap_or_default(),
            step_back: dto.step_back.filter(|at| LINES.contains(at)),
            traps: Traps {
                item: item.filter(|&item| load.content.items.get(item).trap.is_some()),
                from: Threat::named(&dto.trap_from).unwrap_or_default(),
            },
            camps: camps::Camps::from_dto(dto.camps, load),
            uniques: uniques::Uniques::from_dto(dto.uniques, load),
        }
    }
}
