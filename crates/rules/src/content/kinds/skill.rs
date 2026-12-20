//! Skills: the roster's tree, kinds, parents and linked characteristics.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::{CharId, PageId, SkillId};
use crate::units::{Dec, Mult, Pts};

/// What sort of skill it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum SkillKind {
    /// A skill with actions of its own.
    #[default]
    Main,
    /// A tool's skill, raised by using the tool.
    Tool,
    /// A fighting skill.
    Combat,
    /// A skill raised by others, with no actions.
    Passive,
}

/// A skill as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSkill {
    /// Its id.
    pub id: String,
    /// What sort of skill it is.
    pub kind: SkillKind,
    /// The skill above it in the tree.
    #[serde(default)]
    pub parent: Option<String>,
    /// The share of its gain its parent gets (none if not written).
    #[serde(default)]
    pub parent_share: Option<Dec<Mult>>,
    /// The share of its gain each characteristic gets.
    #[serde(default)]
    pub chars: Vec<(String, Dec<Mult>)>,
    /// What a new character has (1 if not written).
    #[serde(default)]
    pub start: Option<Dec<Pts>>,
    /// The share of a success's gain a failure gives (all if not written).
    #[serde(default)]
    pub fail_gain: Option<Dec<Mult>>,
    /// The page that shows it.
    #[serde(default)]
    pub page: Option<String>,
    /// Its icon id.
    pub icon: String,
    /// The build phase its actions arrive in.
    #[serde(default)]
    pub phase: u8,
}

/// A skill, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillDef {
    /// Its id.
    pub id: String,
    /// What sort of skill it is.
    pub kind: SkillKind,
    /// The skill above it in the tree.
    pub parent: Option<SkillId>,
    /// The share of its gain its parent gets.
    pub parent_share: Mult,
    /// The share of its pre-tool gain each characteristic gets.
    pub chars: Vec<(CharId, Mult)>,
    /// What a new character has.
    pub start: Pts,
    /// The share of a success's gain a failure gives: 0 gives none.
    pub fail_gain: Mult,
    /// The page that shows it.
    pub page: Option<PageId>,
    /// Its icon id.
    pub icon: String,
    /// The build phase its actions arrive in.
    pub phase: u8,
}

/// Builds `raw`.
pub fn resolve(raw: &RawSkill, at: &Origin, cx: &mut Cx) -> SkillDef {
    SkillDef {
        id: raw.id.clone(),
        kind: raw.kind,
        parent: cx.opt(at, raw.parent.as_ref(), Cx::skill),
        parent_share: Cx::or(raw.parent_share.as_ref(), Mult::ZERO),
        chars: raw
            .chars
            .iter()
            .map(|(c, share)| (cx.char(at, c), share.0))
            .collect(),
        start: Cx::or(raw.start.as_ref(), Pts::ONE),
        fail_gain: Cx::or(raw.fail_gain.as_ref(), Mult::ONE),
        page: cx.opt(at, raw.page.as_ref(), Cx::page),
        icon: raw.icon.clone(),
        phase: raw.phase,
    }
}
