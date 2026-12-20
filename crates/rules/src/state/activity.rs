//! What the character is doing (`docs/architecture.md` §7.2). Declared by
//! ticket 0201; ticket 0204 adds working, fighting, resting and dead.

use serde::{Deserialize, Serialize};

use crate::ids::{TagId, ToolKind};
use crate::units::Ql;

/// What the character is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    /// Nothing.
    #[default]
    Idle,
}

/// When a started action stops by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Until {
    /// Never: until inputs, tools or room run out, or the player stops it.
    Forever,
    /// After this many completions.
    Count(u32),
    /// Once the improved item reaches this quality.
    QlAtLeast(Ql),
}

/// What an item being improved asks for next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImproveStep {
    /// An owned tool of this kind.
    Tool(ToolKind),
    /// One unit of a stack with this tag.
    Material(TagId),
}
