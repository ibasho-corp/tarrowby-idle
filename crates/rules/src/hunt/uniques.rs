//! Great beasts (tickets 0331 and 0333): each has a name, and more health than
//! one bout takes. One at a time turns up in a place of its own
//! (`AreaDef::beasts`) and waits for the player: the character never goes for
//! one by itself.
//!
//! ```text
//! wait     6 to 18 hours to the first, then 24 to 60 after the last is gone
//! comes    one the character's Fighting is high enough for, of those not seen
//!          for the longest ([`Beast::last`])
//! stays    72 hours of game time, never less than 12 after its last bout, and
//!          as long as it is fought
//! ```
//!
//! The wait and the beast of visit `n` are drawn from a stream of their own,
//! `beast.<n>`, so a save loaded again finds the same one and no other luck moves.
//!
//! It keeps the wounds it had when it last struck ([`hurt`]), so leaving a fight
//! before it strikes gains nothing. While the character rests it heals [`HEALS`]
//! of its health a minute; left for over [`FORGETS`] it is whole again. Beaten, it
//! pays its prize, and the first win gives what its creature's `mods` say for
//! good.
//!
//! It is beaten within [`UniquesTuning::rounds`] or not at all: a character beaten
//! back so often has lost ([`round_lost`]). The beast is whole again then and stays
//! its time, and the character goes back to what it did before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use shuyi_core::SimRng;

use crate::combat::{self, CombatEvent};
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::{AreaId, CreatureId};
use crate::luck::{draws, pick_weighted, span};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{Activity, World, is_default};
use crate::units::{Coins, Dec, Mult, Pts, Steps, Wounds, mul_div};

/// The share of its health a beast heals a minute.
pub(crate) const HEALS: Mult = Mult(100);
/// How long it keeps its wounds once left.
const FORGETS: Steps = Steps::secs(60 * 60);

/// What is known of a great beast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beast {
    /// How often it was beaten.
    pub beaten: u32,
    /// Its wounds as it last struck.
    pub wounds: Wounds,
    /// When that was.
    pub left_at: Steps,
    /// The number of its last visit ([`Uniques::shown`]); 0 for none.
    #[serde(default, skip_serializing_if = "is_default")]
    pub last: u32,
    /// How often it has beaten the character back since it was whole
    /// ([`rounds`]).
    #[serde(default, skip_serializing_if = "is_default")]
    pub rounds: u8,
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
    /// When it moves on, if it isn't fought later than that ([`leaves_at`]).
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
    /// It beat the character back once too often.
    Lost {
        /// The beast.
        beast: CreatureId,
        /// Where.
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
    /// How often it beats the character back before the fight is lost.
    pub rounds: u8,
}

impl Default for UniquesTuning {
    fn default() -> UniquesTuning {
        let hours = |h: u64| Dec(Steps::secs(h * 3_600));
        UniquesTuning {
            first: (hours(6), hours(18)),
            wait: (hours(24), hours(60)),
            stays: hours(72),
            stays_hurt: hours(12),
            rounds: 10,
        }
    }
}

/// The great beast the character is at: the foe standing, or the one the fight
/// is for, rests and death included.
#[must_use]
pub fn fought(content: &Content, world: &World) -> Option<(AreaId, CreatureId)> {
    let fight = match &world.activity {
        Activity::Fighting(fight) => fight,
        Activity::Dead { fight, .. } => fight.as_ref()?,
        _ => return None,
    };
    let foe = fight.foe.as_ref().map(|foe| foe.creature);
    let mut at = foe.into_iter().chain(fight.pick);
    at.find(|&c| is_beast(content, fight.area, c))
        .map(|c| (fight.area, c))
}

/// When the great beast that is `here` moves on: not within a while of its
/// last bout.
#[must_use]
pub fn leaves_at(content: &Content, world: &World, here: &Here) -> Steps {
    let stays = content.tuning.hunt.uniques.stays_hurt.0;
    let known = world.hunt.beasts.get(&here.creature);
    let bout = known.filter(|b| b.left_at > Steps(0));
    let bout = bout.map_or(Steps(0), |b| b.left_at.plus(stays.0));
    here.leaves_at.max(bout)
}

/// The great beasts that may turn up now: the character's Fighting is high
/// enough, and their place is open.
fn may_come(sim: &Sim) -> impl Iterator<Item = (AreaId, CreatureId)> + '_ {
    let fighting = sim.content.tuning.combat.fighting;
    let level = fighting.map_or(Pts::ZERO, |s| sim.world.skill(s));
    let all = sim.content.areas.iter();
    let open = all.filter(move |(_, def)| {
        def.beasts.iter().any(|&(_, from)| level >= from)
            && sim.first_unmet(&def.requires).is_none()
    });
    open.flat_map(move |(area, def)| {
        let able = def.beasts.iter().filter(move |&&(_, from)| level >= from);
        able.map(move |&(creature, _)| (area, creature))
    })
}

/// Steps until a great beast comes or goes. Due at once: a wait to draw, and
/// a fight an older save has under way with one that isn't here.
pub(crate) fn next_due(sim: &Sim) -> u64 {
    let world = &sim.world;
    let Uniques { next_at, here, .. } = &world.hunt.uniques;
    let until = |at: Steps| at.0.saturating_sub(world.now.0);
    let fought = fought(&sim.content, world).is_some();
    match here {
        Some(here) if !fought => until(leaves_at(&sim.content, world, here)),
        None if fought => 0,
        None if *next_at > Steps(0) => until(*next_at),
        None if may_come(sim).next().is_some() => 0,
        // As long as it is fought, or none may come yet.
        _ => u64::MAX,
    }
}

/// Nothing to move: a great beast comes and goes at fixed moments.
pub(crate) fn elapse(_sim: &mut Sim, _n: u64) {}

/// The wait and the choice of the next visit, as raw draws.
fn luck(world: &World) -> [u32; 2] {
    let next = world.hunt.uniques.shown.saturating_add(1);
    draws(&mut SimRng::stream(world.seed, &format!("beast.{next}"))).0
}

/// A great beast comes or goes, or the wait for the next one is drawn.
pub(crate) fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    if let Some(here) = sim.world.hunt.uniques.here.take() {
        let (beast, area) = (here.creature, here.area);
        sim.world.hunt.uniques.next_at = Steps(0);
        sink.push(Event::Beast(BeastEvent::Left { beast, area }));
        return;
    }
    if let Some((area, creature)) = fought(&sim.content, &sim.world) {
        comes(sim, (area, creature), sink);
        return;
    }
    let [wait, which] = luck(&sim.world);
    if sim.world.hunt.uniques.next_at == Steps(0) {
        let tuning = &sim.content.tuning.hunt.uniques;
        let first = sim.world.hunt.uniques.shown == 0;
        let (least, most) = if first { tuning.first } else { tuning.wait };
        let wait = span(wait, least.0.0, most.0.0).max(1);
        sim.world.hunt.uniques.next_at = sim.world.now.plus(wait);
        return;
    }
    let last = |c: CreatureId| sim.world.hunt.beasts.get(&c).map_or(0, |b| b.last);
    let all: Vec<_> = may_come(sim).collect();
    // The half that was seen the longest ago, and all seen no later.
    let mut seen: Vec<u32> = all.iter().map(|&(_, c)| last(c)).collect();
    seen.sort_unstable();
    let half = seen.get(all.len().div_ceil(2).saturating_sub(1)).copied();
    let weights: Vec<u32> = all
        .iter()
        .map(|&(_, c)| u32::from(half.is_some_and(|half| last(c) <= half)))
        .collect();
    match pick_weighted(which, &weights).and_then(|n| all.get(n)) {
        Some(&at) => comes(sim, at, sink),
        // Content that asks for more than it did: the wait starts over.
        None => sim.world.hunt.uniques.next_at = Steps(0),
    }
}

/// `creature` is in `area` from now on.
fn comes(sim: &mut Sim, (area, creature): (AreaId, CreatureId), sink: &mut dyn Sink) {
    let leaves_at = sim
        .world
        .now
        .plus(sim.content.tuning.hunt.uniques.stays.0.0);
    let hunt = &mut sim.world.hunt;
    hunt.uniques.shown = hunt.uniques.shown.saturating_add(1);
    hunt.uniques.next_at = Steps(0);
    hunt.uniques.here = Some(Here {
        creature,
        area,
        leaves_at,
    });
    hunt.beasts.entry(creature).or_default().last = hunt.uniques.shown;
    sink.push(Event::Beast(BeastEvent::Came {
        beast: creature,
        area,
    }));
}

/// `creature` turns up now in place of any that is here, for the tools.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(
    sim: &mut Sim,
    creature: CreatureId,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let area = home(&sim.content, creature).ok_or(Refusal::Unknown)?;
    comes(sim, (area, creature), sink);
    Ok(())
}

/// Whether `creature` is a great beast of `area`.
#[must_use]
pub fn is_beast(content: &Content, area: AreaId, creature: CreatureId) -> bool {
    let beasts = &content.areas.get(area).beasts;
    beasts.iter().any(|&(beast, _)| beast == creature)
}

/// The place `creature` turns up in, if it is a great beast.
#[must_use]
pub fn home(content: &Content, creature: CreatureId) -> Option<AreaId> {
    let mut areas = content.areas.iter();
    let home = areas.find(|&(area, _)| is_beast(content, area, creature));
    home.map(|(area, _)| area)
}

/// Whether `creature` can be fought in `area` now, if it is a great beast
/// there; `None` if it isn't.
pub(crate) fn fightable(
    content: &Content,
    world: &World,
    (area, creature): (AreaId, CreatureId),
) -> Option<Result<(), Refusal>> {
    let here = |h: Here| (h.area, h.creature) == (area, creature);
    is_beast(content, area, creature).then(|| {
        if world.hunt.uniques.here.is_some_and(here) {
            Ok(())
        } else {
            Err(Refusal::Rule(combat::REFUSED_AWAY))
        }
    })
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

/// How many rounds `creature`, a great beast, has won since it was whole.
#[must_use]
pub fn rounds(world: &World, creature: CreatureId) -> u8 {
    let known = world.hunt.beasts.get(&creature);
    let fresh = |b: &&Beast| world.now.0.saturating_sub(b.left_at.0) <= FORGETS.0;
    known.filter(fresh).map_or(0, |b| b.rounds)
}

/// The great beast `beast` of `area` has just won a round: it beat the character
/// back, or was left standing. Says whether that was once too often: it is whole
/// again then.
pub(crate) fn round_lost(
    content: &Content,
    world: &mut World,
    (area, beast): (AreaId, CreatureId),
    sink: &mut dyn Sink,
) -> bool {
    let most = content.tuning.hunt.uniques.rounds.max(1);
    // One left before it struck has no fresh wounds to go by: it is kept as it is.
    let had = (rounds(world, beast), wounds(content, world, beast));
    let now = world.now;
    let known = world.hunt.beasts.entry(beast).or_default();
    (known.rounds, known.wounds) = (had.0.saturating_add(1), had.1);
    known.left_at = now;
    if known.rounds < most {
        return false;
    }
    (known.rounds, known.wounds) = (0, Wounds::ZERO);
    sink.push(Event::Beast(BeastEvent::Lost { beast, area }));
    true
}

/// Notes the wounds of `creature`, a great beast that struck just now: what it
/// has if it is left. What the character did since doesn't count then, so that
/// no quick blow and flight wears it down.
pub(crate) fn hurt(world: &mut World, creature: CreatureId, wounds: Wounds) {
    let now = world.now;
    let rounds = rounds(world, creature);
    let beast = world.hunt.beasts.entry(creature).or_default();
    beast.rounds = rounds;
    beast.wounds = wounds;
    beast.left_at = now;
}

/// A kill of `creature` in `area`, counted in the records already: a great
/// beast pays, and is gone.
pub(crate) fn killed(
    content: &Content,
    world: &mut World,
    (area, creature): (AreaId, CreatureId),
    sink: &mut dyn Sink,
) {
    if !is_beast(content, area, creature) {
        return;
    }
    let known = world.hunt.beasts.entry(creature).or_default();
    known.beaten = known.beaten.saturating_add(1);
    (known.rounds, known.wounds) = (0, Wounds::ZERO);
    world.hunt.uniques.here = None;
    world.hunt.uniques.next_at = Steps(0);
    let coins = content.creatures.get(creature).prize;
    if coins > Coins(0) {
        world.coins = Coins(world.coins.0.saturating_add(coins.0));
        let delta = i64::try_from(coins.0).unwrap_or(i64::MAX);
        sink.push(Event::Coins { delta });
    }
    let beast = creature;
    sink.push(Event::Combat(CombatEvent::BeastBeaten { beast, coins }));
}

/// What the great beasts beaten give, once each: a source of `mods::lasting`.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let beaten = world.hunt.beasts.iter().filter(|(_, b)| b.beaten > 0);
    beaten.flat_map(|(&c, _)| content.creatures.get(c).mods.iter().map(|m| (m, 1)))
}

/// A great beast, saved. A save from before 2026-12-24 may say when it is
/// back, which is passed over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeastDto {
    /// How often it was beaten.
    pub beaten: u32,
    /// Its wounds, in ten-thousandths.
    pub wounds: u32,
    /// When it last struck, in steps.
    pub left_at: u64,
    /// The number of its last visit.
    #[serde(skip_serializing_if = "is_default")]
    pub last: u32,
    /// The rounds it has won since it was whole.
    #[serde(skip_serializing_if = "is_default")]
    pub rounds: u8,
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
            last: b.last,
            rounds: b.rounds,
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
            last: b.last,
            rounds: b.rounds,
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
    /// Those that moved on, as they left.
    pub left: Vec<CreatureId>,
    /// Those that beat the character.
    pub lost: Vec<CreatureId>,
}

impl Told {
    /// Notes `event`.
    pub fn note(&mut self, event: &BeastEvent) {
        match event {
            BeastEvent::Came { beast, .. } => self.came.push(*beast),
            BeastEvent::Left { beast, .. } => self.left.push(*beast),
            BeastEvent::Lost { beast, .. } => self.lost.push(*beast),
        }
    }

    /// Adds the report of the time right after this one's.
    pub fn join(&mut self, next: &Told) {
        self.came.extend(&next.came);
        self.left.extend(&next.left);
        self.lost.extend(&next.lost);
    }
}

/// [`Told`], saved: a beast this content doesn't have is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToldDto {
    /// Those that turned up, by creature id.
    pub came: Vec<String>,
    /// Those that moved on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// Those that beat the character.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<String>,
}

impl SavePart for Told {
    type Dto = ToldDto;

    fn to_dto(&self, content: &Content) -> ToldDto {
        let name = |c: &CreatureId| content.creatures.names.name(*c).to_owned();
        ToldDto {
            came: self.came.iter().map(name).collect(),
            left: self.left.iter().map(name).collect(),
            lost: self.lost.iter().map(name).collect(),
        }
    }

    fn from_dto(dto: ToldDto, load: &mut Loader<'_>) -> Told {
        let mut all =
            |ids: &[String]| -> Vec<_> { ids.iter().filter_map(|c| load.creature(c)).collect() };
        Told {
            came: all(&dto.came),
            left: all(&dto.left),
            lost: all(&dto.lost),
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
