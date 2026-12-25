//! Combat areas and their foes.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use super::action::{RawReq, Req};
use crate::content::cx::{Cx, Origin};
use crate::hunt::camps::{self, CampDef, RawCamp};
use crate::ids::CreatureId;
use crate::units::{Dec, Pts, Ql};

/// A combat area as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawArea {
    /// Its id.
    pub id: String,
    /// What entering it needs.
    #[serde(default)]
    pub requires: Vec<RawReq>,
    /// Its creatures and how often each comes.
    pub foes: Vec<(String, u32)>,
    /// The lowest and highest quality of a drop whose loot row gives none
    /// (the combat tuning's `drop_ql` if not written).
    #[serde(default)]
    pub ql: Option<(Dec<Ql>, Dec<Ql>)>,
    /// Its great beast, and the kills in the area that open it.
    #[serde(default)]
    pub beast: Option<(String, u32)>,
    /// The great beasts that may turn up in it, and the level of Fighting
    /// each does from (ticket 0333, which takes `beast` out).
    #[serde(default)]
    pub beasts: Vec<(String, Dec<Pts>)>,
    /// The goblin camp that may be found in it.
    #[serde(default)]
    pub camp: Option<RawCamp>,
    /// Its icon id.
    pub icon: String,
}

/// A combat area, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AreaDef {
    /// Its id.
    pub id: String,
    /// What entering it needs.
    pub requires: Vec<Req>,
    /// Its creatures and how often each comes.
    pub foes: Vec<(CreatureId, u32)>,
    /// The quality of a drop whose loot row gives none.
    pub ql: Option<(Ql, Ql)>,
    /// Its great beast, and the kills in the area that open it.
    pub beast: Option<(CreatureId, u32)>,
    /// The great beasts that may turn up in it, and the level of Fighting
    /// each does from.
    pub beasts: Vec<(CreatureId, Pts)>,
    /// The goblin camp that may be found in it.
    pub camp: Option<CampDef>,
    /// Its icon id.
    pub icon: String,
}

impl AreaDef {
    /// The level of skill it asks for: 0 for one open from the start.
    #[must_use]
    pub fn level(&self) -> Pts {
        let mut asks = self.requires.iter();
        let level = asks.find_map(|r| match r {
            Req::Skill(_, level) => Some(*level),
            _ => None,
        });
        level.unwrap_or(Pts::ZERO)
    }
}

/// Builds `raw`; an area with no foe that can come is a problem.
pub fn resolve(raw: &RawArea, at: &Origin, cx: &mut Cx) -> AreaDef {
    if raw.foes.iter().all(|(_, weight)| *weight == 0) {
        cx.error(
            at,
            None,
            format!("area `{}` has no foe that can come", raw.id),
        );
    }
    AreaDef {
        id: raw.id.clone(),
        requires: cx.reqs(at, &raw.requires),
        foes: raw
            .foes
            .iter()
            .map(|(c, w)| (cx.creature(at, c), *w))
            .collect(),
        ql: raw.ql.map(|(lo, hi)| cx.range(at, "ql", (lo.0, hi.0))),
        beast: raw.beast.as_ref().map(|(c, n)| (cx.creature(at, c), *n)),
        beasts: raw
            .beasts
            .iter()
            .map(|(c, from)| (cx.creature(at, c), from.0))
            .collect(),
        camp: raw.camp.as_ref().map(|c| camps::resolve(c, at, cx)),
        icon: raw.icon.clone(),
    }
}
