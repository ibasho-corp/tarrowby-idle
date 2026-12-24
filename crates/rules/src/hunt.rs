//! Great beasts, bounties and the fighting style: what a fighter comes back
//! for (ticket 0331). The board of bounties is `combat/board.rs`.
//!
//! An area's great beast opens after a number of kills there
//! ([`kills_in`]). It has more health than one bout takes, and keeps its
//! wounds while the character rests, healing [`HEALS`] of its health a
//! minute; left for over [`FORGETS`] it is whole again. Beaten, it pays its
//! bounty and is away for [`AWAY`], and the first win gives what its creature's `mods` say for
//! good.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub(crate) use crate::combat::board::HOOKS;
use crate::combat::board::{self, Slot, SlotDto};
use crate::combat::{CombatEvent, FightMode};
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::{AreaId, CreatureId};
use crate::mods::Modifier;
use crate::save::dto::{Loader, SavePart};
use crate::state::World;
use crate::units::{Mult, Steps, Wounds, mul_div};

/// The share of its health a beast heals a minute.
const HEALS: Mult = Mult(100);
/// How long it keeps its wounds once left.
const FORGETS: Steps = Steps::secs(60 * 60);
/// How long it is away once beaten.
pub const AWAY: Steps = Steps::secs(20 * 60 * 60);

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunt {
    /// The great beasts fought.
    pub beasts: BTreeMap<CreatureId, Beast>,
    /// The bounties: none until the character is asked for one.
    pub board: Vec<Slot>,
    /// When a bounty can be swapped again.
    pub swap_at: Steps,
    /// How the character fights.
    pub style: FightMode,
}

/// What is known of a great beast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beast {
    /// How often it was beaten.
    pub beaten: u32,
    /// Its wounds as it was last hurt.
    pub wounds: Wounds,
    /// When that was.
    pub left_at: Steps,
    /// When it is back after its last defeat.
    pub back_at: Steps,
}

/// Whether a great beast can be fought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lair {
    /// Not yet: after `of` kills in its area.
    Closed {
        /// The kills so far.
        kills: u64,
        /// The kills it takes.
        of: u32,
    },
    /// Beaten: back in this long.
    Away(Steps),
    /// Yes.
    Open,
}

/// The kills of `area`'s creatures so far.
#[must_use]
pub fn kills_in(content: &Content, world: &World, area: AreaId) -> u64 {
    let foes = content.areas.get(area).foes.iter();
    let kills = foes.map(|(c, _)| world.records.kills.get(c).copied().unwrap_or(0));
    kills.fold(0, u64::saturating_add)
}

/// The great beast of `area` and whether it can be fought now.
#[must_use]
pub fn lair(content: &Content, world: &World, area: AreaId) -> Option<(CreatureId, Lair)> {
    let (creature, of) = content.areas.get(area).beast?;
    let kills = kills_in(content, world, area);
    let known = world.hunt.beasts.get(&creature);
    let back_at = known.map_or(Steps(0), |b| b.back_at);
    let lair = if kills < u64::from(of) {
        Lair::Closed { kills, of }
    } else if world.now < back_at {
        Lair::Away(Steps(back_at.0 - world.now.0))
    } else {
        Lair::Open
    };
    Some((creature, lair))
}

/// The wounds `creature`, a great beast, has now.
#[must_use]
pub fn wounds(content: &Content, world: &World, creature: CreatureId) -> Wounds {
    let Some(beast) = world.hunt.beasts.get(&creature) else {
        return Wounds::ZERO;
    };
    let passed = world.now.0.saturating_sub(beast.left_at.0);
    if passed > FORGETS.0 {
        return Wounds::ZERO;
    }
    let minute = Steps::secs(60).0 * u64::from(Mult::SCALE);
    let health = u64::from(content.creatures.get(creature).wounds_max.0);
    let healed = mul_div(health * u64::from(HEALS.0), passed, minute);
    beast
        .wounds
        .less(Wounds(u32::try_from(healed).unwrap_or(u32::MAX)))
}

/// Notes the wounds of `creature`, a great beast hurt just now.
pub(crate) fn hurt(world: &mut World, creature: CreatureId, wounds: Wounds) {
    let now = world.now;
    let beast = world.hunt.beasts.entry(creature).or_default();
    beast.wounds = wounds;
    beast.left_at = now;
}

/// A kill of `creature` in `area`, counted in the records already: a great
/// beast goes away for a while, and the last kill its lair takes says that it
/// can be fought.
pub(crate) fn killed(
    content: &Content,
    world: &mut World,
    (area, creature): (AreaId, CreatureId),
    sink: &mut dyn Sink,
) {
    let Some((beast, of)) = content.areas.get(area).beast else {
        return;
    };
    if creature == beast {
        let back_at = world.now.plus(AWAY.0);
        let known = world.hunt.beasts.entry(beast).or_default();
        known.beaten = known.beaten.saturating_add(1);
        known.wounds = Wounds::ZERO;
        known.back_at = back_at;
        let coins = content.creatures.get(beast).bounty;
        board::pay(world, beast, coins, sink);
    } else if kills_in(content, world, area) == u64::from(of) {
        sink.push(Event::Combat(CombatEvent::BeastOpened { beast }));
    }
}

/// What the great beasts beaten give, once each: a source of `mods::lasting`.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let beaten = world.hunt.beasts.iter().filter(|(_, b)| b.beaten > 0);
    beaten.flat_map(|(&c, _)| content.creatures.get(c).mods.iter().map(|m| (m, 1)))
}

/// A great beast, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeastDto {
    /// How often it was beaten.
    pub beaten: u32,
    /// Its wounds, in ten-thousandths.
    pub wounds: u32,
    /// When it was last hurt, in steps.
    pub left_at: u64,
    /// When it is back, in steps.
    pub back_at: u64,
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HuntDto {
    /// The great beasts fought, by creature id.
    pub beasts: BTreeMap<String, BeastDto>,
    /// The bounties.
    pub board: Vec<SlotDto>,
    /// When one can be swapped again, in steps.
    pub swap_at: u64,
    /// The fighting style's name; empty for the first.
    pub style: String,
}

/// Puts a great beast an earlier load didn't know back; `false` for a row of
/// another system.
pub(crate) fn adopt(dto: &mut HuntDto, kind: &str, id: &str, text: &str) -> bool {
    if kind != "beast" {
        return false;
    }
    let row = ron::from_str::<BeastDto>(text);
    row.is_ok_and(|beast| {
        dto.beasts.entry(id.to_owned()).or_insert(beast);
        true
    })
}

impl SavePart for Hunt {
    type Dto = HuntDto;

    fn to_dto(&self, content: &Content) -> HuntDto {
        let beasts = self.beasts.iter().map(|(c, b)| {
            let row = BeastDto {
                beaten: b.beaten,
                wounds: b.wounds.0,
                left_at: b.left_at.0,
                back_at: b.back_at.0,
            };
            (content.creatures.names.name(*c).to_owned(), row)
        });
        let style = self.style;
        HuntDto {
            beasts: beasts.collect(),
            board: self.board.iter().map(|s| s.to_dto(content)).collect(),
            swap_at: self.swap_at.0,
            style: if style == FightMode::Normal {
                String::new()
            } else {
                style.name().to_owned()
            },
        }
    }

    fn from_dto(dto: HuntDto, load: &mut Loader<'_>) -> Hunt {
        let mut beasts = BTreeMap::new();
        for (name, b) in dto.beasts {
            let Some(creature) = load.creature(&name) else {
                load.orphan(format!("beast:{name}"), &b);
                continue;
            };
            let beast = Beast {
                beaten: b.beaten,
                wounds: Wounds(b.wounds),
                left_at: Steps(b.left_at),
                back_at: Steps(b.back_at),
            };
            beasts.insert(creature, beast);
        }
        let board = dto.board.into_iter().map(|s| Slot::from_dto(s, load));
        Hunt {
            beasts,
            board: board.collect(),
            swap_at: Steps(dto.swap_at),
            style: FightMode::of(&dto.style).unwrap_or_default(),
        }
    }
}
