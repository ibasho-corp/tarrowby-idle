//! Improve profiles: the steps of one pass over an item as its quality is
//! raised, and what brings back the quality use took (`crate::improve`).

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::TagId;
use crate::state::ImproveStep;

/// What a step uses, as content writes it: `Tool("saw")`, `Material("plank")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawImproveStep {
    /// A kind of tool, which wears.
    Tool(String),
    /// One item with a tag, used up.
    Material(String),
    /// What the action takes, all of it, used up.
    Inputs,
}

/// A step as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStep {
    /// Its id, whose name is the text `step.<id>`.
    pub id: String,
    /// What it uses.
    pub uses: RawImproveStep,
}

/// One step of a pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImproveStepDef {
    /// Its id.
    pub id: String,
    /// What it uses.
    pub uses: ImproveStep,
}

/// An improve profile as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawImprove {
    /// Its id.
    pub id: String,
    /// The steps of a pass, in order (none: such things only get back to
    /// their best).
    #[serde(default)]
    pub steps: Vec<RawStep>,
    /// The tag of what brings it back to its best.
    pub restore: String,
}

/// An improve profile, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImproveDef {
    /// Its id.
    pub id: String,
    /// The steps of a pass, in order (none: such things only get back to
    /// their best).
    pub steps: Vec<ImproveStepDef>,
    /// The tag of what brings it back to its best.
    pub restore: TagId,
}

/// Builds `raw`.
pub fn resolve(raw: &RawImprove, at: &Origin, cx: &mut Cx) -> ImproveDef {
    let mut step = |s: &RawStep| ImproveStepDef {
        id: s.id.clone(),
        uses: match &s.uses {
            RawImproveStep::Tool(kind) => ImproveStep::Tool(cx.tool_kind(at, kind)),
            RawImproveStep::Material(tag) => ImproveStep::Material(cx.tag(at, tag)),
            RawImproveStep::Inputs => ImproveStep::Inputs,
        },
    };
    let steps = raw.steps.iter().map(&mut step).collect();
    if raw.steps.len() > usize::from(u8::MAX) {
        cx.error(at, None, format!("profile `{}` has too many steps", raw.id));
    }
    ImproveDef {
        id: raw.id.clone(),
        steps,
        restore: cx.tag(at, &raw.restore),
    }
}
