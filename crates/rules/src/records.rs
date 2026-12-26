//! What the character has ever done, counted (ticket 0309): the things that
//! came in by its own work and kills, the kills by creature, and named
//! deeds. Screens, tales and unlocks read it; no other system keeps such a
//! count of its own.
//!
//! Bought things and gifts don't count: whoever gives a thing the character
//! got by itself calls [`got`]. What no item, kill or skill shows is a deed:
//! `records::did(world, "animal_born")`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::ids::{CreatureId, ItemId};
use crate::save::dto::{Loader, SavePart};
use crate::state::World;
use crate::units::Ql;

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
}

impl SavePart for Records {
    type Dto = RecordsDto;

    fn to_dto(&self, content: &Content) -> RecordsDto {
        let things = self.things.iter().map(|(item, had)| {
            let row = HadDto {
                count: had.count,
                best: had.best.0,
            };
            (content.items.names.name(*item).to_owned(), row)
        });
        let wares = self.wares.iter();
        let wares = wares.map(|item| content.items.names.name(*item).to_owned());
        let kills = self.kills.iter();
        let kills = kills.map(|(c, n)| (content.creatures.names.name(*c).to_owned(), *n));
        RecordsDto {
            things: things.collect(),
            kills: kills.collect(),
            deeds: self.deeds.clone(),
            wares: wares.collect(),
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
                    let had = records.things.entry(item).or_default();
                    had.count = had.count.saturating_add(row.count);
                    had.best = had.best.max(Ql(row.best));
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
