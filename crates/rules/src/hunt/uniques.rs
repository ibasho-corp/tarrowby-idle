//! Great beasts (ticket 0331), and the ground for ticket 0333, by which one of
//! them turns up somewhere now and then: [`Uniques`], its clock and its news
//! are here, and nothing turns up yet.
//!
//! An area's great beast opens after a number of kills there
//! ([`kills_in`]). It has more health than one bout takes, and keeps its
//! wounds while the character rests, healing [`HEALS`] of its health a
//! minute; left for over [`FORGETS`] it is whole again. Beaten, it pays its
//! prize and is away for [`AWAY`], and the first win gives what its
//! creature's `mods` say for good.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::combat::{self, CombatEvent};
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::{AreaId, CreatureId};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{World, is_default};
use crate::units::{Coins, Dec, Mult, Steps, Wounds, mul_div};

/// The share of its health a beast heals a minute.
const HEALS: Mult = Mult(100);
/// How long it keeps its wounds once left.
const FORGETS: Steps = Steps::secs(60 * 60);
/// How long it is away once beaten.
pub const AWAY: Steps = Steps::secs(20 * 60 * 60);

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
    /// The number of its last visit ([`Uniques::shown`]); 0 for none.
    #[serde(default, skip_serializing_if = "is_default")]
    pub last: u32,
}

/// The great beast that is about, and when the next one comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uniques {
    /// How many ever turned up: also the number of the luck's stream.
    pub shown: u32,
    /// When the next one comes; 0 while it isn't drawn yet.
    pub next_at: Steps,
    /// The one that is here.
    pub here: Option<Here>,
}

/// A great beast that turned up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Here {
    /// Which.
    pub creature: CreatureId,
    /// Where: a place may have more than one.
    pub area: AreaId,
    /// When it moves on.
    pub leaves_at: Steps,
}

/// What happened with a great beast that turns up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum BeastEvent {
    /// It turned up.
    Came {
        /// The beast.
        beast: CreatureId,
        /// Where.
        area: AreaId,
    },
    /// It moved on.
    Left {
        /// The beast.
        beast: CreatureId,
        /// Where it was.
        area: AreaId,
    },
}

/// The numbers of great beasts that turn up: each has a default.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UniquesTuning {
    /// The least and the most time to the first, once the player is strong
    /// enough for any.
    pub first: (Dec<Steps>, Dec<Steps>),
    /// The same after the last one is gone.
    pub wait: (Dec<Steps>, Dec<Steps>),
    /// How long one stays.
    pub stays: Dec<Steps>,
    /// How long it stays at least after a wound.
    pub stays_hurt: Dec<Steps>,
}

impl Default for UniquesTuning {
    fn default() -> UniquesTuning {
        let hours = |h: u64| Dec(Steps::secs(h * 3_600));
        UniquesTuning {
            first: (hours(6), hours(18)),
            wait: (hours(24), hours(60)),
            stays: hours(72),
            stays_hurt: hours(12),
        }
    }
}

/// Steps until a great beast comes or goes.
pub(crate) fn next_due(_sim: &Sim) -> u64 {
    u64::MAX
}

/// Nothing to move: a great beast comes and goes at fixed moments.
pub(crate) fn elapse(_sim: &mut Sim, _n: u64) {}

/// A great beast comes or goes.
pub(crate) fn fire(_sim: &mut Sim, _sink: &mut dyn Sink) {}

/// `creature` turns up now, for the tools.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(_sim: &mut Sim, _creature: CreatureId) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}

/// Whether `creature` is a great beast of `area`.
#[must_use]
pub fn is_beast(content: &Content, area: AreaId, creature: CreatureId) -> bool {
    let beast = content.areas.get(area).beast;
    beast.is_some_and(|(beast, _)| beast == creature)
}

/// Whether `creature` can be fought in `area` now, if it is a great beast
/// there; `None` if it isn't.
pub(crate) fn fightable(
    content: &Content,
    world: &World,
    (area, creature): (AreaId, CreatureId),
) -> Option<Result<(), Refusal>> {
    let (_, lair) = lair(content, world, area).filter(|&(beast, _)| beast == creature)?;
    Some(match lair {
        Lair::Open => Ok(()),
        Lair::Closed { .. } => Err(Refusal::Rule(combat::REFUSED_CLOSED)),
        Lair::Away(_) => Err(Refusal::Rule(combat::REFUSED_AWAY)),
    })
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
/// beast pays and goes away for a while, and the last kill its lair takes says that it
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
        let coins = content.creatures.get(beast).prize;
        if coins > Coins(0) {
            world.coins = Coins(world.coins.0.saturating_add(coins.0));
            let delta = i64::try_from(coins.0).unwrap_or(i64::MAX);
            sink.push(Event::Coins { delta });
        }
        sink.push(Event::Combat(CombatEvent::BeastBeaten { beast, coins }));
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
    /// The number of its last visit.
    #[serde(skip_serializing_if = "is_default")]
    pub last: u32,
}

/// Puts a great beast an earlier load didn't know back.
pub(crate) fn adopt(beasts: &mut BTreeMap<String, BeastDto>, id: &str, text: &str) -> bool {
    let row = ron::from_str::<BeastDto>(text);
    row.is_ok_and(|beast| {
        beasts.entry(id.to_owned()).or_insert(beast);
        true
    })
}

/// The great beasts fought, saved.
pub(crate) fn beasts_dto(
    beasts: &BTreeMap<CreatureId, Beast>,
    content: &Content,
) -> BTreeMap<String, BeastDto> {
    let rows = beasts.iter().map(|(c, b)| {
        let row = BeastDto {
            beaten: b.beaten,
            wounds: b.wounds.0,
            left_at: b.left_at.0,
            back_at: b.back_at.0,
            last: b.last,
        };
        (content.creatures.names.name(*c).to_owned(), row)
    });
    rows.collect()
}

/// The great beasts fought, loaded.
pub(crate) fn beasts_from(
    dto: BTreeMap<String, BeastDto>,
    load: &mut Loader<'_>,
) -> BTreeMap<CreatureId, Beast> {
    let mut beasts = BTreeMap::new();
    for (name, b) in dto {
        let Some(creature) = load.creature(&name) else {
            load.orphan(format!("beast:{name}"), &b);
            continue;
        };
        let beast = Beast {
            beaten: b.beaten,
            wounds: Wounds(b.wounds),
            left_at: Steps(b.left_at),
            back_at: Steps(b.back_at),
            last: b.last,
        };
        beasts.insert(creature, beast);
    }
    beasts
}

/// What an away report tells of great beasts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// Those that turned up, as they came.
    pub came: Vec<CreatureId>,
}

impl Told {
    /// Notes `event`.
    pub fn note(&mut self, event: &BeastEvent) {
        if let BeastEvent::Came { beast, .. } = event {
            self.came.push(*beast);
        }
    }

    /// Adds the report of the time right after this one's.
    pub fn join(&mut self, next: &Told) {
        self.came.extend(&next.came);
    }
}

/// [`Told`], saved: a beast this content doesn't have is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToldDto {
    /// Those that turned up, by creature id.
    pub came: Vec<String>,
}

impl SavePart for Told {
    type Dto = ToldDto;

    fn to_dto(&self, content: &Content) -> ToldDto {
        let name = |c: &CreatureId| content.creatures.names.name(*c).to_owned();
        ToldDto {
            came: self.came.iter().map(name).collect(),
        }
    }

    fn from_dto(dto: ToldDto, load: &mut Loader<'_>) -> Told {
        let came = dto.came.iter().filter_map(|c| load.creature(c));
        Told {
            came: came.collect(),
        }
    }
}

/// [`Uniques`], saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UniquesDto {
    /// How many ever turned up.
    pub shown: u32,
    /// When the next one comes, in steps.
    pub next_at: u64,
    /// The one that is here: its creature id, its area id, and when it moves
    /// on, in steps.
    pub here: Option<(String, String, u64)>,
}

impl SavePart for Uniques {
    type Dto = UniquesDto;

    fn to_dto(&self, content: &Content) -> UniquesDto {
        UniquesDto {
            shown: self.shown,
            next_at: self.next_at.0,
            here: self.here.map(|h| {
                (
                    content.creatures.names.name(h.creature).to_owned(),
                    content.areas.names.name(h.area).to_owned(),
                    h.leaves_at.0,
                )
            }),
        }
    }

    /// A beast or a place this content doesn't have: it has moved on.
    fn from_dto(dto: UniquesDto, load: &mut Loader<'_>) -> Uniques {
        let here = dto.here.and_then(|(creature, area, leaves_at)| {
            Some(Here {
                creature: load.creature(&creature)?,
                area: load.area(&area)?,
                leaves_at: Steps(leaves_at),
            })
        });
        Uniques {
            shown: dto.shown,
            next_at: Steps(dto.next_at),
            here,
        }
    }
}
