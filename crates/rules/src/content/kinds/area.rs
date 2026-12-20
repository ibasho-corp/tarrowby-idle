//! Combat areas and their foes.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use super::action::{RawReq, Req};
use crate::content::cx::{Cx, Origin};
use crate::ids::CreatureId;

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
    /// Its icon id.
    pub icon: String,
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
        icon: raw.icon.clone(),
    }
}
