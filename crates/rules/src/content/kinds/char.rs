//! Characteristics and what each point above the base gives.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Dec, Pts};

/// A characteristic as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawChar {
    /// Its id.
    pub id: String,
    /// The label of the set it is in (`brawn`).
    pub group: String,
    /// What a new character has.
    pub start: Dec<Pts>,
    /// The points above which `per_point` applies.
    pub base: Dec<Pts>,
    /// What each whole point above `base` gives.
    #[serde(default)]
    pub per_point: Vec<RawModifier>,
}

/// A characteristic, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CharDef {
    /// Its id.
    pub id: String,
    /// The label of the set it is in.
    pub group: String,
    /// What a new character has.
    pub start: Pts,
    /// The points above which `per_point` applies.
    pub base: Pts,
    /// What each whole point above `base` gives.
    pub per_point: Vec<Modifier>,
}

/// Builds `raw`.
pub fn resolve(raw: &RawChar, at: &Origin, cx: &mut Cx) -> CharDef {
    CharDef {
        id: raw.id.clone(),
        group: raw.group.clone(),
        start: raw.start.0,
        base: raw.base.0,
        per_point: cx.mods(at, &raw.per_point),
    }
}
