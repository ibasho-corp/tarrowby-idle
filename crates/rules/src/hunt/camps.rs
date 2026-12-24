//! Goblin camps (tickets 0332 and 0312): found now and then while hunting,
//! defenders that stay fallen, and chests for who clears them.
//!
//! The ground only: the state, its save and every place the fight, the time
//! loop and the away report ask from are here, and nothing is ever found.
//! Ticket 0332 fills the functions.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::combat::Fight;
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::event::Sink;
use crate::ids::{AreaId, CasketId, CreatureId, PrefixId};
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart, TimerDto};
use crate::sim::Sim;
use crate::state::{World, is_default};
use crate::units::{Dec, Pts, Steps};

/// What the player asks of a camp.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampCmd {
    /// Goes into the camp that waits, whatever was given up before.
    Clear,
    /// Goes into camps by itself as they are found, or not.
    ByItself(bool),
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
    /// The character goes in again only when asked.
    pub given_up: bool,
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

/// Applies `cmd`: there is no camp to go to yet.
pub(crate) fn apply(_sim: &mut Sim, cmd: &CampCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match cmd {
        CampCmd::Clear | CampCmd::ByItself(_) => Err(Refusal::NotYet),
    }
}

/// Steps until a camp is found: only fighting brings one.
pub(crate) fn next_due(_sim: &Sim) -> u64 {
    u64::MAX
}

/// Moves the clock `n` steps, while the character fights.
pub(crate) fn elapse(_sim: &mut Sim, _n: u64) {}

/// A camp is found.
pub(crate) fn fire(_sim: &mut Sim, _sink: &mut dyn Sink) {}

/// A foe is about to come in `fight`, the last one done: the character may go
/// into the camp that waits.
pub(crate) fn before_foe(_sim: &mut Sim, _fight: &mut Fight, _sink: &mut dyn Sink) {}

/// The defender that comes next in `fight`, if it is in a camp; the draws of
/// a spawn are taken either way.
#[must_use]
pub fn defender(_world: &World, _fight: &Fight) -> Option<(CreatureId, Option<PrefixId>)> {
    None
}

/// `creature` died in `fight`: in a camp it stays fallen, and the last one
/// leaves the chests.
pub(crate) fn killed(
    _content: &Content,
    _world: &mut World,
    (_fight, _creature): (&mut Fight, CreatureId),
    _sink: &mut dyn Sink,
) {
}

/// The character was beaten back in `fight`. In a camp that is counted here
/// and is no defeat of the hunt (`true`); else `false`.
pub(crate) fn beaten(_world: &mut World, _fight: &mut Fight, _sink: &mut dyn Sink) -> bool {
    false
}

/// A camp of strength `grade` (0 to 2) in the place fought in, for the tools.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(_sim: &mut Sim, _grade: u8) -> Result<(), Refusal> {
    Err(Refusal::NotYet)
}

/// What an away report tells of camps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// How many were cleared.
    pub cleared: u32,
    /// The last one that was too strong, while it is still there.
    pub too_strong: Option<(AreaId, PrefixId)>,
}

impl Told {
    /// Notes `event`.
    pub fn note(&mut self, event: &CampEvent) {
        match *event {
            CampEvent::Found { .. } => self.too_strong = None,
            CampEvent::Cleared { .. } => {
                self.cleared = self.cleared.saturating_add(1);
                self.too_strong = None;
            }
            CampEvent::GivenUp { area, grade } => self.too_strong = Some((area, grade)),
        }
    }

    /// Adds the report of the time right after this one's.
    pub fn join(&mut self, next: &Told) {
        // What was cleared after may be the one that was too strong before.
        if next.cleared > 0 || next.too_strong.is_some() {
            self.too_strong = next.too_strong;
        }
        self.cleared = self.cleared.saturating_add(next.cleared);
    }
}

/// [`Told`], saved: a row whose id this content doesn't know is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToldDto {
    /// How many were cleared.
    pub cleared: u32,
    /// The area id and the prefix id of the one that was too strong.
    pub too_strong: Option<(String, String)>,
}

impl SavePart for Told {
    type Dto = ToldDto;

    fn to_dto(&self, content: &Content) -> ToldDto {
        ToldDto {
            cleared: self.cleared,
            too_strong: self.too_strong.map(|(area, grade)| {
                (
                    content.areas.names.name(area).to_owned(),
                    content.prefixes.names.name(grade).to_owned(),
                )
            }),
        }
    }

    fn from_dto(dto: ToldDto, load: &mut Loader<'_>) -> Told {
        let strong = dto.too_strong.and_then(|(area, grade)| {
            let grade = load.content.prefixes.names.get(&grade)?;
            Some((load.area(&area)?, grade))
        });
        Told {
            cleared: dto.cleared,
            too_strong: strong,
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
    /// The character goes in again only when asked.
    pub given_up: bool,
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
