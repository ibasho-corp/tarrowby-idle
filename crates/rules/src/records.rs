//! What the character has ever done, counted (ticket 0309): the things that
//! came in by its own work and kills, the kills by creature, and named
//! deeds. Screens, tales and unlocks read it; no other system keeps such a
//! count of its own. Diaries are to give credit from it (ticket 0779).
//!
//! Bought things and gifts don't count: whoever gives a thing the character
//! got by itself calls [`got`]. What no item, kill or skill shows is a deed:
//! `records::did(world, BORN)`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::ids::{CasketId, CreatureId, ItemId};
use crate::save::dto::{Loader, SavePart};
use crate::state::World;
use crate::units::Ql;

/// The deed of a fight won with [`HURT`] wounds or more.
pub const WON_HURT: &str = "won_hurt";
/// The deed of a tree of the player's own grove felled.
pub const GROVE_FELLED: &str = "grove_felled";
/// The deed of a young animal born on the ranch.
pub const BORN: &str = "animal_born";

/// The wounds from which a fight won is one [`WON_HURT`].
pub const HURT: Ql = Ql(85 * Ql::SCALE);

/// How many of an item came in, and the best of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Had {
    /// How many units.
    pub count: u64,
    /// The best quality one came in at.
    pub best: Ql,
}

/// This system's part of the world. A world saved before it starts at 0.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Records {
    /// What came in by work and kills, by item.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub things: BTreeMap<ItemId, Had>,
    /// Kills, by creature.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kills: BTreeMap<CreatureId, u64>,
    /// How many times each named deed was done.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub deeds: BTreeMap<String, u32>,
    /// The wares that work has used ([`crate::work::ware`]): the player was
    /// told of each at its first use.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub wares: BTreeSet<ItemId>,
    /// Treasure caskets and the chests of camps opened, by kind. All of them
    /// together, from before this too, are `Caskets::opened`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub opened: BTreeMap<CasketId, u32>,
    /// Trails of maps finished, by the casket the map was in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trails: BTreeMap<CasketId, u32>,
    /// The best quality upgrading brought one to, by item.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub upgraded: BTreeMap<ItemId, Ql>,
}

/// Counts `count` units of `item` of quality `ql` that came in.
pub(crate) fn got(world: &mut World, item: ItemId, count: u64, ql: Ql) {
    let had = world.records.things.entry(item).or_default();
    had.count = had.count.saturating_add(count);
    had.best = had.best.max(ql);
}

/// Counts a kill of `creature`.
pub(crate) fn killed(world: &mut World, creature: CreatureId) {
    let kills = world.records.kills.entry(creature).or_default();
    *kills = kills.saturating_add(1);
}

/// Counts a casket or a camp's chest of kind `casket` that was opened.
pub(crate) fn opened(world: &mut World, casket: CasketId) {
    let times = world.records.opened.entry(casket).or_default();
    *times = times.saturating_add(1);
}

/// Counts a finished trail, whose map was in a `casket`.
pub(crate) fn followed(world: &mut World, casket: CasketId) {
    let times = world.records.trails.entry(casket).or_default();
    *times = times.saturating_add(1);
}

/// Upgrading brought an `item` to `ql`.
pub(crate) fn upgraded(world: &mut World, item: ItemId, ql: Ql) {
    let best = world.records.upgraded.entry(item).or_default();
    *best = (*best).max(ql);
}

/// Counts the deed `name`, once more.
pub fn did(world: &mut World, name: &str) {
    if let Some(times) = world.records.deeds.get_mut(name) {
        *times = times.saturating_add(1);
    } else {
        world.records.deeds.insert(name.to_owned(), 1);
    }
}

/// How many times the deed `name` was done.
#[must_use]
pub fn times(world: &World, name: &str) -> u32 {
    world.records.deeds.get(name).copied().unwrap_or(0)
}

/// An item's count, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HadDto {
    /// How many units.
    pub count: u64,
    /// The best quality, in ten-thousandths.
    pub best: u32,
    /// The best quality upgrading brought one to, 0 for none: in this row, as the
    /// item's name alone is most of a row. One that only came by a shop has the
    /// rest at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub upgraded: u32,
}

/// Whether there is none of it.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes it so")]
fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The records, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordsDto {
    /// What came in, by item id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub things: BTreeMap<String, HadDto>,
    /// Kills, by creature id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kills: BTreeMap<String, u64>,
    /// Deeds, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub deeds: BTreeMap<String, u32>,
    /// The wares that work has used, by item id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wares: Vec<String>,
    /// Caskets and chests opened, by casket id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub opened: BTreeMap<String, u32>,
    /// Trails finished, by casket id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub trails: BTreeMap<String, u32>,
}

impl SavePart for Records {
    type Dto = RecordsDto;

    fn to_dto(&self, content: &Content) -> RecordsDto {
        let item = |id: ItemId| content.items.names.name(id).to_owned();
        let things = self.things.iter().map(|(id, had)| {
            let row = HadDto {
                count: had.count,
                best: had.best.0,
                upgraded: 0,
            };
            (item(*id), row)
        });
        let mut things: BTreeMap<String, HadDto> = things.collect();
        for (id, ql) in &self.upgraded {
            things.entry(item(*id)).or_default().upgraded = ql.0;
        }
        let wares = self.wares.iter();
        let wares = wares.map(|item| content.items.names.name(*item).to_owned());
        let kills = self.kills.iter();
        let kills = kills.map(|(c, n)| (content.creatures.names.name(*c).to_owned(), *n));
        let casket = |id: CasketId| content.caskets.names.name(id).to_owned();
        let caskets =
            |of: &BTreeMap<CasketId, u32>| of.iter().map(|(id, n)| (casket(*id), *n)).collect();
        RecordsDto {
            things,
            kills: kills.collect(),
            deeds: self.deeds.clone(),
            wares: wares.collect(),
            opened: caskets(&self.opened),
            trails: caskets(&self.trails),
        }
    }

    fn from_dto(dto: RecordsDto, load: &mut Loader<'_>) -> Records {
        let mut records = Records {
            deeds: dto.deeds,
            ..Records::default()
        };
        for (name, row) in dto.things {
            match load.item(&name) {
                Some(item) => {
                    if row.upgraded > 0 {
                        let best = records.upgraded.entry(item).or_default();
                        *best = (*best).max(Ql(row.upgraded));
                    }
                    if row.upgraded == 0 || (row.count, row.best) != (0, 0) {
                        let had = records.things.entry(item).or_default();
                        had.count = had.count.saturating_add(row.count);
                        had.best = had.best.max(Ql(row.best));
                    }
                }
                None => load.orphan(format!("thing:{name}"), &row),
            }
        }
        for name in dto.wares {
            match load.item(&name) {
                Some(item) => {
                    records.wares.insert(item);
                }
                None => load.orphan(format!("ware:{name}"), &true),
            }
        }
        let names = &load.content.caskets.names;
        for (kind, from, to) in [
            ("opened", dto.opened, &mut records.opened),
            ("followed", dto.trails, &mut records.trails),
        ] {
            for (name, n) in from {
                match names.get(&name) {
                    Some(id) => {
                        to.insert(id, n);
                    }
                    None => load.orphan(format!("{kind}:{name}"), &n),
                }
            }
        }
        for (name, n) in dto.kills {
            match load.creature(&name) {
                Some(creature) => {
                    let kills = records.kills.entry(creature).or_default();
                    *kills = kills.saturating_add(n);
                }
                None => load.orphan(format!("kills:{name}"), &n),
            }
        }
        records
    }
}
