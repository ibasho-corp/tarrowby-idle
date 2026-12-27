//! Goblin camps (`docs/design/combat.md` §14, ticket 0332): found now and
//! then while hunting, cleared one defender after another, and chests for who
//! clears them.
//!
//! ```text
//! hunting     the clock runs, rests in too; at its end a camp is found where
//!             the fight is, and takes the place of one that still waits
//! before_foe  the character goes in by itself, if the chief costs it no more
//!             than DARES of the flee line; else it is asked again before the next foe
//! in the camp the clock stands still; each defender that falls stays fallen
//! cleared     the chests are the player's, and what went on before goes on
//! given up    beaten back TRIES times with no kill between or MOST times in
//!             all: back to the hunt, and in again when asked, or by itself
//!             once the chief costs it clearly less (`dares`)
//! ```
//!
//! A click ([`CampCmd::Clear`]) sends the character there from whatever it
//! does. From a hunt in the same place that hunt goes on after it; from any
//! other work the camp is an errand, which goes back to it
//! (`crate::work::is_errand`).
//!
//! All the luck of the camp of number `n` (the wait before it, its strength,
//! its defenders) is of the stream `camp.<n>`: it touches no other luck, and a
//! save read again finds the same camp. What is in a chest is drawn as it is
//! opened (`crate::caskets`).

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;
use shuyi_core::timer::Countdown;

use crate::caskets;
use crate::combat::{self, Fight};
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::creature::Role;
use crate::event::{Event, Sink};
use crate::ids::{AreaId, CasketId, CreatureId, ItemId, PrefixId};
use crate::luck::{pick_weighted, span};
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, World, is_default};
use crate::units::{Dec, Pts, Steps};
use crate::work;

/// How often in a row the character is beaten back before it gives a camp up.
pub const TRIES: u8 = 3;
/// How often in all.
pub const MOST: u8 = 6;
/// The most a kill of the chief may cost, in percent of the flee line, for the
/// character to go into a camp by itself. It is asked before every foe, so one
/// that grows goes in just under it: at 66 it clears nearly every camp, at 80
/// it gave up a third of the hardest.
pub const DARES: u64 = 66;
/// The most it may cost for the character to go back by itself into a camp that
/// beat it...
pub const AGAIN: u64 = 50;
/// ... and in percent of what it cost then: each try is at better odds than the
/// last, so the tries end.
const LESS: u64 = 75;
/// What the strongest camps have beside the most defenders of their place.
const MORE: u8 = 3;

/// What the player asks of a camp.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampCmd {
    /// Goes into the camp that waits, whatever was given up before.
    Clear,
    /// Goes into camps by itself as they are found, or not.
    ByItself(bool),
    /// Opens the chests held, until none is left or the bank has no room.
    OpenAll,
}

/// What happened with a camp.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum CampEvent {
    /// One was found.
    Found {
        /// Where.
        area: AreaId,
        /// How strong it is.
        grade: PrefixId,
        /// It took the place of one that waited.
        replaced: bool,
        /// That one had been too strong: where it was, and how strong.
        strong: Option<(AreaId, PrefixId)>,
    },
    /// Its last defender fell.
    Cleared {
        /// Where.
        area: AreaId,
        /// How strong it was.
        grade: PrefixId,
        /// The chests it gave.
        chests: u8,
    },
    /// One of its chests held something found only there.
    Prize {
        /// What.
        item: ItemId,
    },
    /// It was too strong: back to the hunt.
    GivenUp {
        /// Where.
        area: AreaId,
        /// How strong it is.
        grade: PrefixId,
    },
}

/// The camps of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camps {
    /// How many were ever found: also the number of the luck's stream.
    pub found: u32,
    /// The fighting time to the next; of length 0 while it isn't drawn yet.
    pub next: Countdown,
    /// The camp there is.
    pub camp: Option<Camp>,
    /// How many were cleared.
    pub cleared: u32,
    /// The player goes into camps by hand only.
    pub stay_out: bool,
}

/// A camp. Its defenders are written down as it is found, so an update of the
/// content never changes one half cleared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camp {
    /// Where it is.
    pub area: AreaId,
    /// How strong it is: what every defender comes with.
    pub grade: PrefixId,
    /// Its defenders in the order they come, the chief last.
    pub foes: Vec<CreatureId>,
    /// How many of them have fallen.
    pub fallen: u8,
    /// The chests it gives.
    pub chests: u8,
    /// How often the character was beaten back here.
    pub beaten: u8,
    /// The character is out of it: the player had it leave, or it was too
    /// strong.
    pub given_up: bool,
    /// What a kill of the chief cost the character as the camp was too strong
    /// for it, in percent of the flee line; 0 while it wasn't. With `given_up`
    /// and 0 the player left it: the character goes in only when asked.
    pub too_strong: u32,
}

impl Camp {
    /// Whether it beat the character, and the player hasn't sent it back since.
    #[must_use]
    pub fn beat_you(&self) -> bool {
        self.given_up && self.too_strong > 0
    }

    /// How many defenders stand.
    #[must_use]
    pub fn left(&self) -> usize {
        self.foes.len().saturating_sub(self.fallen.into())
    }

    /// The last of them.
    #[must_use]
    pub fn chief(&self) -> Option<CreatureId> {
        self.foes.last().copied()
    }
}

/// A place's camp as its area writes it:
/// `camp: (count: (4, 6), foes: [("thicket_goblin_fighter", 3)], chief: "..", chests: ("..", "..", ".."))`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCamp {
    /// The least and the most defenders, the chief in.
    pub count: (u8, u8),
    /// Its creatures but the chief, and how often each comes.
    pub foes: Vec<(String, u32)>,
    /// The chief.
    pub chief: String,
    /// The casket a chest of it is, by the camp's strength.
    pub chests: (String, String, String),
}

/// A place's camp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampDef {
    /// The least and the most defenders, the chief in.
    pub count: (u8, u8),
    /// Its creatures but the chief, and how often each comes.
    pub foes: Vec<(CreatureId, u32)>,
    /// The chief.
    pub chief: CreatureId,
    /// The casket a chest of it is, in the order of [`CampsTuning::grades`].
    pub chests: [CasketId; 3],
}

/// Builds `raw`.
pub fn resolve(raw: &RawCamp, at: &Origin, cx: &mut Cx) -> CampDef {
    let (least, most) = (usize::from(raw.count.0), usize::from(raw.count.1));
    if least > most || least <= raw.foes.len() || raw.foes.iter().any(|(_, w)| *w == 0) {
        let why = "a camp has room for one of each of its creatures and the chief, \
                   each with a weight, and `count` is the least, then the most";
        cx.error(at, Some("camp"), why);
    }
    let foes = raw.foes.iter().map(|(c, w)| (cx.creature(at, c), *w));
    CampDef {
        count: raw.count,
        foes: foes.collect(),
        chief: cx.creature(at, &raw.chief),
        chests: [&raw.chests.0, &raw.chests.1, &raw.chests.2].map(|c| cx.casket(at, c)),
    }
}

/// The camps' numbers as content writes them: each has a default.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RawCamps {
    /// The level of Fighting they start at.
    pub from: Dec<Pts>,
    /// The least and the most fighting time to the first.
    pub first: (Dec<Steps>, Dec<Steps>),
    /// The same to every later one.
    pub wait: (Dec<Steps>, Dec<Steps>),
    /// How strong they are, the weakest first: a prefix, how often it comes,
    /// and its chests.
    pub grades: Vec<(String, u32, u8)>,
}

impl Default for RawCamps {
    fn default() -> RawCamps {
        let hours = |h: u64| Dec(Steps::secs(h * 3_600));
        RawCamps {
            from: Dec(Pts::points(5)),
            first: (hours(1), hours(2)),
            wait: (hours(3), hours(7)),
            grades: Vec::new(),
        }
    }
}

/// The camps' numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CampsTuning {
    /// The level of Fighting they start at.
    pub from: Pts,
    /// The least and the most fighting time to the first.
    pub first: (Steps, Steps),
    /// The same to every later one.
    pub wait: (Steps, Steps),
    /// How strong they are, the weakest first: a prefix, how often it comes,
    /// and its chests.
    pub grades: Vec<(PrefixId, u32, u8)>,
}

/// Builds `raw`.
pub fn resolve_tuning(raw: &RawCamps, at: &Origin, cx: &mut Cx) -> CampsTuning {
    let grades = raw.grades.iter();
    CampsTuning {
        from: raw.from.0,
        first: cx.range(at, "first", (raw.first.0.0, raw.first.1.0)),
        wait: cx.range(at, "wait", (raw.wait.0.0, raw.wait.1.0)),
        grades: grades
            .map(|(p, weight, chests)| (cx.prefix(at, p), *weight, *chests))
            .collect(),
    }
}

/// Applies `cmd`.
///
/// # Errors
///
/// `Clear`: `Unknown` with no camp, else as a fight in its place. `OpenAll`:
/// `Unknown` with no chest, `BankFull` with no room for what the first holds.
pub(crate) fn apply(sim: &mut Sim, cmd: &CampCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        CampCmd::Clear => clear(sim, sink),
        CampCmd::ByItself(on) => {
            sim.world.hunt.camps.stay_out = !on;
            Ok(())
        }
        CampCmd::OpenAll => open_all(sim, sink),
    }
}

/// Whether the character fights in a camp, or lies dead in one.
#[must_use]
pub fn is_in(world: &World) -> bool {
    let fight = match &world.activity {
        Activity::Fighting(fight) => Some(fight),
        Activity::Dead { fight, .. } => fight.as_ref(),
        Activity::Working(_) | Activity::Idle => None,
    };
    fight.is_some_and(|f| f.camp)
}

/// Whether the character can be sent into the camp there is.
///
/// # Errors
///
/// As [`CampCmd::Clear`]'s.
pub fn can_clear(sim: &Sim) -> Result<(), Refusal> {
    let camp = sim.world.hunt.camps.camp.as_ref();
    let area = camp.ok_or(Refusal::Unknown)?.area;
    combat::engageable(sim, area, None)
}

/// Goes into the camp there is, now.
fn clear(sim: &mut Sim, sink: &mut dyn Sink) -> Result<(), Refusal> {
    can_clear(sim)?;
    let camp = sim.world.hunt.camps.camp.as_ref();
    let area = camp.ok_or(Refusal::Unknown)?.area;
    let here = match &sim.world.activity {
        Activity::Fighting(fight) if fight.camp => return Ok(()),
        Activity::Fighting(fight) if fight.area == area && !after_beast(sim, fight) => {
            Some(fight.pick)
        }
        _ => None,
    };
    let waiting = if here.is_some() {
        Vec::new()
    } else {
        work::back_now(sim, |_| false)
    };
    if let Some(camp) = &mut sim.world.hunt.camps.camp {
        again(camp);
    }
    let mut fight = Fight::new(area, here.flatten());
    fight.camp = true;
    combat::begin(sim, fight, waiting, sink)
}

/// The character goes into `camp` with all its tries.
fn again(camp: &mut Camp) {
    (camp.given_up, camp.too_strong, camp.beaten) = (false, 0, 0);
}

/// Goes on with `fight`, which was in a camp when an errand took its place;
/// with the camp gone, with its hunt if it is the `last` that waited: else the
/// camp was an errand too, and is over.
pub(crate) fn back_in(
    sim: &mut Sim,
    (fight, last): (&Fight, bool),
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    combat::engageable(sim, fight.area, None)?;
    let camp = sim.world.hunt.camps.camp.as_ref();
    let mut again = Fight::new(fight.area, fight.pick);
    again.cut = fight.cut;
    again.camp = camp.is_some_and(|c| c.area == fight.area && !c.given_up);
    if !again.camp && !last {
        return Err(Refusal::Rule(work::REFUSED_NOTHING_DUE));
    }
    combat::begin(sim, again, Vec::new(), sink)
}

/// The player has the character leave the fight it is in: a camp it was in is
/// given up, or it would go in again before the next foe.
pub(crate) fn left(world: &mut World) {
    if is_in(world)
        && let Some(camp) = &mut world.hunt.camps.camp
    {
        (camp.given_up, camp.too_strong) = (true, 0);
    }
}

/// Whether `fight` is for a great beast: no camp takes the character off one.
fn after_beast(sim: &Sim, fight: &Fight) -> bool {
    let beast = |c| fight.is_beast(&sim.content, c);
    fight.pick.is_some_and(beast)
}

/// The place the character hunts in, if a camp may be found there now: it
/// fights, in no camp, and is good enough for one.
fn hunts_in(sim: &Sim) -> Option<AreaId> {
    let Activity::Fighting(fight) = &sim.world.activity else {
        return None;
    };
    let tuning = &sim.content.tuning.hunt.camps;
    let has_one = sim.content.areas.get(fight.area).camp.is_some();
    let may = !fight.camp
        && has_one
        && !tuning.grades.is_empty()
        && combat::fights_at(&sim.content, &sim.world, tuning.from);
    may.then_some(fight.area)
}

/// Steps until a camp is found: only hunting brings one. Now while the wait
/// for it isn't drawn yet.
pub(crate) fn next_due(sim: &Sim) -> u64 {
    match hunts_in(sim) {
        Some(_) => sim.world.hunt.camps.next.remaining().into(),
        None => u64::MAX,
    }
}

/// Moves the clock `n` steps, while the character hunts.
pub(crate) fn elapse(sim: &mut Sim, n: u64) {
    if hunts_in(sim).is_some() {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        sim.world.hunt.camps.next.advance(n);
    }
}

/// The luck of the camp of number `n`; its first draw is the wait before it.
fn luck(world: &World, n: u32) -> SimRng {
    SimRng::stream(world.seed, &format!("camp.{n}"))
}

/// Draws the wait for the next camp if there is none; else it is found.
pub(crate) fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    let Some(area) = hunts_in(sim) else {
        return;
    };
    if sim.world.hunt.camps.next.length() == 0 {
        let wait = wait(&sim.content, &sim.world);
        sim.world.hunt.camps.next = Countdown::new(wait);
    } else {
        find(sim, area, None, sink);
    }
}

/// The wait for the next camp, in steps.
fn wait(content: &Content, world: &World) -> u32 {
    let (tuning, n) = (&content.tuning.hunt.camps, world.hunt.camps.found);
    let (least, most) = if n == 0 { tuning.first } else { tuning.wait };
    let steps = span(luck(world, n).next_u32(), least.0, most.0);
    Steps(steps).clamp_u32().max(1)
}

/// The next camp is found in `area`, of the strength `grade` (0 the weakest)
/// or, with none said, of one drawn: the first ever is a small one.
fn find(sim: &mut Sim, area: AreaId, grade: Option<usize>, sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    let world = &mut sim.world;
    let n = world.hunt.camps.found;
    let mut luck = luck(world, n);
    let (_wait, strong) = (luck.next_u32(), luck.next_u32());
    let grades = &content.tuning.hunt.camps.grades;
    let weights: Vec<u32> = grades.iter().map(|&(_, weight, _)| weight).collect();
    let drawn = || pick_weighted(strong, &weights).filter(|_| n > 0);
    let at = grade.or_else(drawn).unwrap_or(0);
    let camps = &mut world.hunt.camps;
    (camps.found, camps.next) = (n.saturating_add(1), Countdown::default());
    let def = content.areas.get(area).camp.as_ref();
    let (Some(def), Some(&(grade, _, chests))) = (def, grades.get(at)) else {
        return;
    };
    let replaced = camps.camp.is_some();
    let strong = camps.camp.as_ref().filter(|c| c.beat_you());
    let strong = strong.map(|c| (c.area, c.grade));
    camps.camp = Some(Camp {
        area,
        grade,
        foes: defenders(&content, def, at, &mut luck),
        fallen: 0,
        chests,
        beaten: 0,
        given_up: false,
        too_strong: 0,
    });
    sink.push(Event::Camp(CampEvent::Found {
        area,
        grade,
        replaced,
        strong,
    }));
}

/// When a defender of `role` comes: who stands before the others, then who
/// heals them, and the heavy ones last.
const fn rank(role: Option<Role>) -> u8 {
    match role {
        Some(Role::Shield) => 0,
        Some(Role::Healer) => 1,
        Some(Role::Fighter | Role::Thrower | Role::Poisoner) | None => 2,
        Some(Role::Brute) => 3,
        Some(Role::Chief) => 4,
    }
}

/// The defenders of a camp of `def` and strength `at`: one of each of its
/// creatures, the rest by weight, in the order of their roles ([`rank`]) and the
/// chief last.
fn defenders(content: &Content, def: &CampDef, at: usize, luck: &mut SimRng) -> Vec<CreatureId> {
    let count = match at {
        0 => def.count.0,
        1 => def.count.1,
        _ => def.count.1.saturating_add(MORE),
    };
    let weights: Vec<u32> = def.foes.iter().map(|&(_, weight)| weight).collect();
    let mut foes: Vec<CreatureId> = def.foes.iter().map(|&(c, _)| c).collect();
    while foes.len() + 1 < usize::from(count) {
        let Some(at) = pick_weighted(luck.next_u32(), &weights) else {
            break;
        };
        foes.push(def.foes[at].0);
    }
    foes.sort_by_key(|&c| rank(content.creatures.get(c).role));
    foes.push(def.chief);
    foes
}

/// Whether the character would go into the camp that waits by itself when it
/// is where the camp is: the player lets it and didn't have it leave, and the
/// chief is not too much for it ([`DARES`]; [`AGAIN`] and [`LESS`] for a camp that
/// beat it).
#[must_use]
pub fn dares(sim: &Sim) -> bool {
    let camps = &sim.world.hunt.camps;
    let Some(camp) = &camps.camp else {
        return false;
    };
    let most = match u64::from(camp.too_strong) {
        _ if !camp.given_up => DARES,
        // The player left it.
        0 => return false,
        then => AGAIN.min(then * LESS / 100),
    };
    !camps.stay_out && chiefs_cost(sim, camp).is_some_and(|cost| cost <= most)
}

/// What a kill of the chief of `camp` costs the character, in percent of the
/// flee line.
fn chiefs_cost(sim: &Sim, camp: &Camp) -> Option<u64> {
    combat::cost(sim, camp.chief()?, Some(camp.grade))
}

/// A foe is about to come in `fight`, the last one done: the character goes
/// into the camp that waits where it is, unless it is after a great beast.
pub(crate) fn before_foe(sim: &mut Sim, fight: &mut Fight, _sink: &mut dyn Sink) {
    let camp = sim.world.hunt.camps.camp.as_ref();
    let here = camp.is_some_and(|c| c.area == fight.area);
    if fight.camp {
        // A save may have come back without it.
        fight.camp = here;
    } else if here && !after_beast(sim, fight) && dares(sim) {
        (fight.camp, fight.beaten) = (true, 0);
        if let Some(camp) = sim.world.hunt.camps.camp.as_mut().filter(|c| c.given_up) {
            again(camp);
        }
    }
}

/// The defender that comes next in `fight`, if it is in a camp; the draws of
/// a spawn are taken either way.
#[must_use]
pub fn defender(world: &World, fight: &Fight) -> Option<(CreatureId, Option<PrefixId>)> {
    let camp = world.hunt.camps.camp.as_ref().filter(|_| fight.camp)?;
    let foe = camp.foes.get(usize::from(camp.fallen))?;
    Some((*foe, Some(camp.grade)))
}

/// The defenders that stand behind the one in front, in the camp there is.
#[must_use]
pub fn behind(world: &World) -> &[CreatureId] {
    let camp = world.hunt.camps.camp.as_ref();
    let behind = camp.and_then(|c| c.foes.get(usize::from(c.fallen) + 1..));
    behind.unwrap_or_default()
}

/// `creature` died in `fight`: in a camp it stays fallen, and the last one
/// leaves the chests.
pub(crate) fn killed(
    content: &Content,
    world: &mut World,
    (fight, _creature): (&mut Fight, CreatureId),
    sink: &mut dyn Sink,
) {
    let camps = &mut world.hunt.camps;
    let Some(camp) = camps.camp.as_mut().filter(|_| fight.camp) else {
        return;
    };
    camp.fallen = camp.fallen.saturating_add(1);
    if camp.left() > 0 {
        return;
    }
    fight.camp = false;
    let &mut Camp {
        area,
        grade,
        chests,
        ..
    } = camp;
    camps.camp = None;
    camps.cleared = camps.cleared.saturating_add(1);
    records::did(world, "camp");
    if let Some(chest) = chest_of(content, area, grade) {
        for _ in 0..chests {
            caskets::hold(world, chest, false, sink);
        }
    }
    sink.push(Event::Camp(CampEvent::Cleared {
        area,
        grade,
        chests,
    }));
}

/// The casket a chest is of a camp in `area` of strength `grade`.
#[must_use]
pub fn chest_of(content: &Content, area: AreaId, grade: PrefixId) -> Option<CasketId> {
    let mut grades = content.tuning.hunt.camps.grades.iter();
    let at = grades.position(|&(g, ..)| g == grade)?;
    let camp = content.areas.get(area).camp.as_ref()?;
    camp.chests.get(at).copied()
}

/// Whether `casket` is a camp's chest.
#[must_use]
pub fn is_chest(content: &Content, casket: CasketId) -> bool {
    let camps = content.areas.iter().filter_map(|(_, a)| a.camp.as_ref());
    camps.flat_map(|camp| camp.chests).any(|c| c == casket)
}

/// The chests held, the plainest first.
#[must_use]
pub fn chests(sim: &Sim) -> Vec<(CasketId, u32)> {
    let held = sim.world.veins.caskets.held.iter();
    let held = held.filter(|&(&id, _)| is_chest(&sim.content, id));
    let mut held: Vec<_> = held.map(|(&id, &n)| (id, n)).collect();
    // Those of one place by how strong the camp was.
    let strong = |chest: CasketId| {
        let camps = sim
            .content
            .areas
            .iter()
            .filter_map(|(_, a)| a.camp.as_ref());
        let mut at = camps.filter_map(|c| c.chests.iter().position(|&of| of == chest));
        at.next()
    };
    held.sort_by_key(|&(id, _)| (sim.content.caskets.get(id).coins, strong(id)));
    held
}

/// Opens the chests held, the plainest first, until none is left that the bank
/// has room for.
fn open_all(sim: &mut Sim, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let held = chests(sim);
    let &(first, _) = held.first().ok_or(Refusal::Unknown)?;
    let first = caskets::can_open(sim, first);
    let mut opened = 0u32;
    for (chest, count) in held {
        for _ in 0..count {
            if caskets::open(sim, chest, sink).is_err() {
                break;
            }
            opened += 1;
        }
    }
    if opened == 0 { first } else { Ok(()) }
}

/// The character was beaten back in `fight`. In a camp that is counted here
/// and is no defeat of the hunt (`true`); else `false`.
pub(crate) fn beaten(sim: &mut Sim, fight: &mut Fight, sink: &mut dyn Sink) -> bool {
    let camp = sim.world.hunt.camps.camp.as_ref().filter(|_| fight.camp);
    let cost = camp
        .and_then(|camp| chiefs_cost(sim, camp))
        .unwrap_or(DARES);
    let Some(camp) = sim.world.hunt.camps.camp.as_mut().filter(|_| fight.camp) else {
        return false;
    };
    camp.beaten = camp.beaten.saturating_add(1);
    fight.beaten = fight.beaten.saturating_add(1);
    if fight.beaten >= TRIES || camp.beaten >= MOST {
        camp.given_up = true;
        camp.too_strong = u32::try_from(cost).unwrap_or(u32::MAX).max(1);
        (fight.camp, fight.beaten) = (false, 0);
        sink.push(Event::Camp(CampEvent::GivenUp {
            area: camp.area,
            grade: camp.grade,
        }));
    }
    true
}

/// For the tools: a camp of strength `what` (0 to 2) in the place fought in,
/// else in the last one open; 3 for one of each chest of that place.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(sim: &mut Sim, what: u8, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = std::sync::Arc::clone(&sim.content);
    let fought = match &sim.world.activity {
        Activity::Fighting(fight) => Some(fight.area),
        _ => None,
    };
    let open = |&(area, _): &(AreaId, _)| combat::engageable(sim, area, None).is_ok();
    let all = content.areas.iter().filter(|(_, a)| a.camp.is_some());
    let last = all.filter(open).max_by_key(|(_, a)| a.level());
    let area = fought.or(last.map(|(area, _)| area));
    let area = area.ok_or(Refusal::Unknown)?;
    if usize::from(what) < content.tuning.hunt.camps.grades.len() {
        find(sim, area, Some(what.into()), sink);
        return Ok(());
    }
    let found = &mut sim.world.hunt.camps.found;
    *found = (*found).max(1);
    let camp = content.areas.get(area).camp.as_ref();
    for chest in camp.ok_or(Refusal::Unknown)?.chests {
        caskets::hold(&mut sim.world, chest, false, sink);
    }
    Ok(())
}

/// What an away report tells of camps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// How many were found.
    pub found: u32,
    /// How many were cleared.
    pub cleared: u32,
    /// The last one that was too strong, while it is still there.
    pub too_strong: Option<(AreaId, PrefixId)>,
    /// The last one that was too strong and that a new one took the place of.
    pub gone: Option<(AreaId, PrefixId)>,
}

impl Told {
    /// Notes `event`.
    pub fn note(&mut self, event: &CampEvent) {
        match *event {
            CampEvent::Found { strong, .. } => {
                self.found = self.found.saturating_add(1);
                self.too_strong = None;
                self.gone = strong.or(self.gone);
            }
            CampEvent::Cleared { .. } => {
                self.cleared = self.cleared.saturating_add(1);
                self.too_strong = None;
            }
            CampEvent::GivenUp { area, grade } => self.too_strong = Some((area, grade)),
            // Chests are opened by the player.
            CampEvent::Prize { .. } => {}
        }
    }

    /// Adds the report of the time right after this one's.
    pub fn join(&mut self, next: &Told) {
        // What was cleared after may be the one that was too strong before, and
        // one found after took its place.
        if next.found > 0 || next.cleared > 0 || next.too_strong.is_some() {
            self.too_strong = next.too_strong;
        }
        self.gone = next.gone.or(self.gone);
        self.found = self.found.saturating_add(next.found);
        self.cleared = self.cleared.saturating_add(next.cleared);
    }
}

/// [`Told`], saved: a row whose id this content doesn't know is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToldDto {
    /// How many were found.
    pub found: u32,
    /// How many were cleared.
    pub cleared: u32,
    /// The area id and the prefix id of the one that was too strong.
    pub too_strong: Option<(String, String)>,
    /// The same of the one that was and is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<(String, String)>,
}

impl SavePart for Told {
    type Dto = ToldDto;

    fn to_dto(&self, content: &Content) -> ToldDto {
        let names = |(area, grade): (AreaId, PrefixId)| {
            (
                content.areas.names.name(area).to_owned(),
                content.prefixes.names.name(grade).to_owned(),
            )
        };
        ToldDto {
            found: self.found,
            cleared: self.cleared,
            too_strong: self.too_strong.map(names),
            gone: self.gone.map(names),
        }
    }

    fn from_dto(dto: ToldDto, load: &mut Loader<'_>) -> Told {
        let mut camp = |ids: Option<(String, String)>| {
            let (area, grade) = ids?;
            let grade = load.content.prefixes.names.get(&grade)?;
            Some((load.area(&area)?, grade))
        };
        Told {
            found: dto.found,
            cleared: dto.cleared,
            too_strong: camp(dto.too_strong),
            gone: camp(dto.gone),
        }
    }
}

/// The camps, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CampsDto {
    /// How many were ever found.
    pub found: u32,
    /// The fighting time to the next.
    pub next: TimerDto,
    /// The camp there is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camp: Option<CampDto>,
    /// How many were cleared.
    pub cleared: u32,
    /// The player goes in by hand only.
    #[serde(skip_serializing_if = "is_default")]
    pub stay_out: bool,
}

/// A camp, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CampDto {
    /// The area id.
    pub area: String,
    /// The prefix id of its strength.
    pub grade: String,
    /// Its defenders, by creature id.
    pub foes: Vec<String>,
    /// How many of them have fallen.
    pub fallen: u8,
    /// Its chests.
    pub chests: u8,
    /// How often the character was beaten back.
    pub beaten: u8,
    /// The character is out of it.
    pub given_up: bool,
    /// What its chief cost the character that it beat.
    #[serde(skip_serializing_if = "is_default")]
    pub too_strong: u32,
}

/// Puts a camp an earlier load couldn't place back, if there is none.
pub(crate) fn adopt(dto: &mut CampsDto, text: &str) -> bool {
    let camp = ron::from_str::<CampDto>(text);
    camp.is_ok_and(|camp| {
        let free = dto.camp.is_none();
        if free {
            dto.camp = Some(camp);
        }
        free
    })
}

/// `dto` back, a defender this content doesn't have left out; `None` when its
/// place or its strength is gone, or no defender is left standing.
fn camp_from(dto: &CampDto, load: &mut Loader<'_>) -> Option<Camp> {
    let area = load.area(&dto.area)?;
    let grade = load.content.prefixes.names.get(&dto.grade)?;
    let (mut foes, mut fallen) = (Vec::new(), 0);
    for (n, foe) in dto.foes.iter().enumerate() {
        if let Some(foe) = load.creature(foe) {
            foes.push(foe);
            fallen += u8::from(n < usize::from(dto.fallen));
        }
    }
    (usize::from(fallen) < foes.len()).then_some(Camp {
        area,
        grade,
        foes,
        fallen,
        chests: dto.chests,
        beaten: dto.beaten,
        given_up: dto.given_up,
        too_strong: dto.too_strong,
    })
}

impl SavePart for Camps {
    type Dto = CampsDto;

    fn to_dto(&self, content: &Content) -> CampsDto {
        let creature = |c: &CreatureId| content.creatures.names.name(*c).to_owned();
        CampsDto {
            found: self.found,
            next: TimerDto::of(self.next),
            camp: self.camp.as_ref().map(|c| CampDto {
                area: content.areas.names.name(c.area).to_owned(),
                grade: content.prefixes.names.name(c.grade).to_owned(),
                foes: c.foes.iter().map(creature).collect(),
                fallen: c.fallen,
                chests: c.chests,
                beaten: c.beaten,
                given_up: c.given_up,
                too_strong: c.too_strong,
            }),
            cleared: self.cleared,
            stay_out: self.stay_out,
        }
    }

    fn from_dto(dto: CampsDto, load: &mut Loader<'_>) -> Camps {
        let camp = dto.camp.and_then(|saved| {
            let camp = camp_from(&saved, load);
            if camp.is_none() {
                load.orphan(format!("camp:{}", saved.area), &saved);
            }
            camp
        });
        Camps {
            found: dto.found,
            next: dto.next.countdown(),
            camp,
            cleared: dto.cleared,
            stay_out: dto.stay_out,
        }
    }
}
