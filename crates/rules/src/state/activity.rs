//! What the character is doing (`docs/architecture.md` §7.2). Declared by
//! ticket 0201; ticket 0204 adds working, fighting and dead.
//!
//! One activity at a time, and it changes only at a firing or a command
//! (§4.4, invariant 6), so a system's clocks may read it while elapsing.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::combat;
use crate::ids::{ActionId, InstanceId, TagId, ToolKind};
use crate::rarity::Picked;
use crate::units::Ql;

/// What the character is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    /// Nothing.
    #[default]
    Idle,
    /// Repeating an action.
    Working(Work),
    /// Fighting in an area (ticket 0208 fills the fight).
    Fighting(Box<combat::Fight>),
    /// Dead: back when the timer runs out.
    Dead {
        /// Until the character is back.
        timer: Countdown,
        /// The fight it goes back to; none and it is idle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fight: Option<Box<combat::Fight>>,
    },
}

impl Activity {
    /// Whether it is nothing.
    #[must_use]
    pub const fn is_idle(&self) -> bool {
        matches!(self, Activity::Idle)
    }

    /// The action being worked, if any.
    #[must_use]
    pub fn action(&self) -> Option<ActionId> {
        match self {
            Activity::Working(w) => Some(w.action),
            _ => None,
        }
    }

    /// Whether it is work of `action` that uses none of its inputs ([`Work::without`]).
    #[must_use]
    pub fn goes_without(&self, action: ActionId) -> bool {
        matches!(self, Activity::Working(w) if w.action == action && w.without)
    }

    /// Sets whether its work uses none of its inputs, and says whether it did.
    pub(crate) const fn go_without(&mut self, without: bool) -> bool {
        match self {
            Activity::Working(w) => std::mem::replace(&mut w.without, without),
            _ => false,
        }
    }
}

/// An action being repeated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    /// The action.
    pub action: ActionId,
    /// The item it works on (improve, enchant).
    pub target: Option<InstanceId>,
    /// This attempt: its length was fixed when it started (§4.4,
    /// invariant 5), and is never 0 (invariant 4).
    pub timer: Countdown,
    /// When it stops by itself.
    pub until: Until,
    /// Attempts completed since it started.
    pub done: u32,
    /// Improving: what this attempt uses.
    pub step: Option<ImproveStep>,
    /// The steps at the front of this attempt spent keeping up what it uses.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub upkeep: u32,
    /// The rare units the player picked for it: it is done until it works
    /// once (`crate::rarity::pass`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rare: Picked,
    /// It uses none of its inputs, which only speed it up
    /// ([`crate::content::kinds::action::ActionDef::without`]): they ran out, there were none when it
    /// was begun, or the character came back to it by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without: bool,
}

/// For what a world is hashed without while it is 0.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for one")]
pub(crate) const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// When a started action stops by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Until {
    /// Never: until inputs, tools or room run out, or the player stops it.
    Forever,
    /// After this many completions (0: none, it stops at once).
    Count(u32),
    /// Once the improved item reaches this quality (an action with no
    /// target never meets it).
    QlAtLeast(Ql),
    /// An errand: until nothing of it is due (one made, for most work: Make 1),
    /// then back to what it took the place of (`crate::work::is_errand`).
    Due,
}

/// What an item being improved asks for next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImproveStep {
    /// An owned tool of this kind.
    Tool(ToolKind),
    /// One unit of a stack with this tag.
    Material(TagId),
    /// What the action itself takes.
    Inputs,
}
