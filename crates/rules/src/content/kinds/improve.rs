//! Improve profiles: the steps an item asks for as it is improved.
//! Declared by ticket 0201; ticket 0203 gives the shape (the system is
//! its own ticket's).

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::{TagId, ToolKind};
use crate::units::{Dec, Ql};

/// A step as content writes it: `Tool("hammer")`, `Material("lump")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawImproveStep {
    /// A kind of tool.
    Tool(String),
    /// An item with a tag, used up.
    Material(String),
}

/// One step an improvement may ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImproveStepDef {
    /// A kind of tool.
    Tool(ToolKind),
    /// An item with a tag, used up.
    Material(TagId),
}

/// A improve profile as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawImprove {
    /// Its id.
    pub id: String,
    /// The steps it asks for.
    pub steps: Vec<RawImproveStep>,
    /// How far above the material's quality an item can be improved.
    pub margin: Dec<Ql>,
}

/// A improve profile, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImproveDef {
    /// Its id.
    pub id: String,
    /// The steps it asks for.
    pub steps: Vec<ImproveStepDef>,
    /// How far above the material's quality an item can be improved.
    pub margin: Ql,
}

/// Builds `raw`.
pub fn resolve(raw: &RawImprove, at: &Origin, cx: &mut Cx) -> ImproveDef {
    ImproveDef {
        id: raw.id.clone(),
        steps: raw
            .steps
            .iter()
            .map(|s| match s {
                RawImproveStep::Tool(k) => ImproveStepDef::Tool(cx.tool_kind(at, k)),
                RawImproveStep::Material(t) => ImproveStepDef::Material(cx.tag(at, t)),
            })
            .collect(),
        margin: raw.margin.0,
    }
}
