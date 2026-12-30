//! Projects: what is built piece by piece, and the stations among them
//! (`crate::projects`, ticket 0309).

use serde::Deserialize;

use super::action::{ActionDef, Input, RawInput, RawReq, Req, resolve_inputs};
use crate::content::cx::{Cx, Origin};
use crate::ids::{ProjectId, SkillId};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Dec, Mult};

/// A part of a project as content writes it:
/// `(id: "walls", pieces: 24, inputs: [Tag(tag: "plank", count: 3)])`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPart {
    /// Its id, unique in the project: its name is the text `part.<id>`.
    pub id: String,
    /// How many pieces it has.
    pub pieces: u32,
    /// What each piece takes.
    pub inputs: Vec<RawInput>,
}

/// A part of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartDef {
    /// Its id.
    pub id: String,
    /// How many pieces it has (1 or more).
    pub pieces: u32,
    /// What each piece takes.
    pub inputs: Vec<Input>,
}

const fn first() -> u8 {
    1
}

const fn yes() -> bool {
    true
}

/// What a project is as a station, as content writes it:
/// `station: (of: "kiln", grade: 2, rooms: 1, room: 80)`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStation {
    /// The station it is a grade of, which work asks for: a project too.
    pub of: String,
    /// Its grade, from 1. The highest one built stands.
    #[serde(default = "first")]
    pub grade: u8,
    /// How many loads burn at once (`Burn` work).
    #[serde(default)]
    pub rooms: u8,
    /// The most units in a load.
    #[serde(default)]
    pub room: u32,
    /// What opens each room, from the first; one with none is open.
    #[serde(default)]
    pub opens: Vec<RawReq>,
    /// Whether a load done is loaded again by itself until the player says no.
    #[serde(default = "yes")]
    pub again: bool,
    /// The skills whose work it takes over from the station they name.
    #[serde(default)]
    pub serves: Vec<String>,
    /// The one tab whose work of theirs it takes over; none for all of it.
    #[serde(default)]
    pub serves_tab: Option<String>,
    /// What it gives the work done at it alone, `5 + quality / 20` times.
    #[serde(default)]
    pub helps: Vec<RawModifier>,
    /// The most a fire in it makes work there faster by; none has no hearth.
    #[serde(default)]
    pub heat: Option<Dec<Mult>>,
    /// Whether no work is done there without a fire. Said by the station
    /// itself, for all its grades.
    #[serde(default)]
    pub needs_fire: bool,
}

/// What a project is as a station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationDef {
    /// The station it is a grade of.
    pub of: ProjectId,
    /// Its grade, from 1.
    pub grade: u8,
    /// How many loads burn at once.
    pub rooms: u8,
    /// The most units in a load.
    pub room: u32,
    /// What opens each room, from the first.
    pub opens: Vec<Req>,
    /// Whether a load done is loaded again by itself at first.
    pub again: bool,
    /// The skills whose work it takes over.
    pub serves: Vec<SkillId>,
    /// The one tab whose work of theirs it takes over; none for all of it.
    pub serves_tab: Option<String>,
    /// What it gives the work done at it (`crate::fires`).
    pub helps: Vec<Modifier>,
    /// The most a fire in it makes work there faster by; 0 has no hearth.
    pub heat: Mult,
    /// Whether no work is done there without a fire (`fires::needs`).
    pub needs_fire: bool,
}

/// A project as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawProject {
    /// Its id.
    pub id: String,
    /// Its icon id (its page's, if not written).
    #[serde(default)]
    pub icon: Option<String>,
    /// What it is built of, in order; none for a station only given.
    #[serde(default)]
    pub parts: Vec<RawPart>,
    /// The bank slots it adds once built; a station's grade has the whole.
    #[serde(default)]
    pub slots: u16,
    /// What it gives once built, for each ten points of its quality; a
    /// station's `5 + quality / 20` times.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// What it is as a station.
    #[serde(default)]
    pub station: Option<RawStation>,
}

/// A project, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectDef {
    /// Its id.
    pub id: String,
    /// Its icon id.
    pub icon: Option<String>,
    /// What it is built of, in order.
    pub parts: Vec<PartDef>,
    /// The bank slots it adds once built.
    pub slots: u16,
    /// What it gives once built.
    pub mods: Vec<Modifier>,
    /// What it is as a station.
    pub station: Option<StationDef>,
}

impl StationDef {
    /// Whether it takes `def` over from the station that names.
    #[must_use]
    pub fn serves(&self, def: &ActionDef) -> bool {
        self.serves.contains(&def.skill)
            && (self.serves_tab.is_none() || self.serves_tab == def.tab)
    }
}

impl ProjectDef {
    /// How many pieces the whole has.
    #[must_use]
    pub fn pieces(&self) -> u32 {
        let parts = self.parts.iter();
        parts.fold(0u32, |sum, p| sum.saturating_add(p.pieces))
    }

    /// The part the piece after `done` of them belongs to, and how many of
    /// that part are set; `None` when all are.
    #[must_use]
    pub fn part_at(&self, done: u32) -> Option<(usize, u32)> {
        let mut left = done;
        for (at, part) in self.parts.iter().enumerate() {
            if left < part.pieces {
                return Some((at, left));
            }
            left -= part.pieces;
        }
        None
    }
}

/// Builds `raw`: a part has pieces and takes something, no two one id; a
/// station's grade starts at 1, and its rooms hold something.
pub fn resolve(raw: &RawProject, at: &Origin, cx: &mut Cx) -> ProjectDef {
    let mut parts: Vec<PartDef> = Vec::with_capacity(raw.parts.len());
    for part in &raw.parts {
        let twice = parts.iter().any(|p| p.id == part.id);
        if twice || part.pieces == 0 || part.inputs.is_empty() {
            cx.error(
                at,
                Some(&part.id),
                format!(
                    "project `{}`: part `{}` needs an id of its own, pieces and `inputs`",
                    raw.id, part.id
                ),
            );
        }
        parts.push(PartDef {
            id: part.id.clone(),
            pieces: part.pieces.max(1),
            inputs: resolve_inputs(&part.inputs, at, cx),
        });
    }
    let station = raw.station.as_ref().map(|s| StationDef {
        of: cx.project(at, &s.of),
        grade: s.grade,
        rooms: s.rooms,
        room: s.room,
        opens: cx.reqs(at, &s.opens),
        again: s.again,
        serves: s.serves.iter().map(|k| cx.skill(at, k)).collect(),
        serves_tab: s.serves_tab.clone(),
        helps: cx.mods(at, &s.helps),
        heat: Cx::or(s.heat.as_ref(), Mult::ZERO),
        needs_fire: s.needs_fire,
    });
    if let Some(s) = &raw.station
        && (s.grade == 0 || (s.rooms > 0) != (s.room > 0))
    {
        cx.error(
            at,
            Some("station"),
            format!(
                "project `{}`: a station's `grade` starts at 1, and `rooms` and `room` go together",
                raw.id
            ),
        );
    }
    ProjectDef {
        id: raw.id.clone(),
        icon: raw.icon.clone(),
        parts,
        slots: raw.slots,
        mods: cx.mods(at, &raw.mods),
        station,
    }
}
