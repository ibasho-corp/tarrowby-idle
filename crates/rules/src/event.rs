//! Events: what happened, for the screens, the away report and the bots
//! (`docs/architecture.md` §7.4). The state never reads a sink. Every
//! variant is declared here from the start; ticket 0204 adds coalescing.

use serde::Serialize;

use crate::away::AwayReport;
use crate::ids::{ActionId, CharId, InstanceId, ItemId, SkillId, ToolKind};
use crate::state::{ImproveStep, Rarity, StackKey};
use crate::units::{Pts, Ql};
use crate::{combat, farm, projects, ranch, tracks};

/// What happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Event {
    /// An attempt of an action ended.
    Completed {
        /// The action.
        action: ActionId,
        /// Whether it succeeded.
        success: bool,
    },
    /// A skill gained points.
    Gained {
        /// The skill.
        skill: SkillId,
        /// By how much.
        by: Pts,
    },
    /// A characteristic gained points.
    CharGained {
        /// The characteristic.
        ch: CharId,
        /// By how much.
        by: Pts,
    },
    /// A skill crossed a whole level.
    Whole {
        /// The skill.
        skill: SkillId,
        /// The level reached.
        level: u8,
    },
    /// Stacked items came into the bank.
    Got {
        /// The stack.
        key: StackKey,
        /// How many.
        count: u64,
        /// Their quality.
        ql: Ql,
    },
    /// An instance was made.
    Made {
        /// The instance.
        instance: InstanceId,
        /// Its item.
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
    /// Stacked items were used.
    Used {
        /// The stack.
        key: StackKey,
        /// How many.
        count: u64,
    },
    /// An instance was improved.
    Improved {
        /// The instance.
        instance: InstanceId,
        /// Its new quality.
        ql: Ql,
        /// What it asks for next.
        next: Option<ImproveStep>,
    },
    /// An instance took damage.
    Damaged {
        /// The instance.
        instance: InstanceId,
        /// Its damage now.
        damage: Ql,
    },
    /// An instance broke.
    Broke {
        /// Its item.
        item: ItemId,
    },
    /// A spark window opened or closed.
    Spark {
        /// Whether it opened.
        open: bool,
    },
    /// A rare (or better) item came out.
    Rarity {
        /// Its rarity.
        tier: Rarity,
        /// The item.
        item: ItemId,
    },
    /// The character ate.
    Ate {
        /// The food.
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
    /// The activity stopped by itself.
    Stopped {
        /// Why.
        why: StopReason,
    },
    /// Money changed.
    Coins {
        /// By how much, in the smallest coin.
        delta: i64,
    },
    /// Something in a fight.
    Combat(combat::CombatEvent),
    /// Something about a project.
    Project(projects::ProjectEvent),
    /// Something on the farm.
    Farm(farm::FarmEvent),
    /// Something on the ranch.
    Ranch(ranch::RanchEvent),
    /// Something on a track.
    Track(tracks::TrackEvent),
    /// An away run was caught up.
    AwayOver(Box<AwayReport>),
}

/// Why an activity stopped by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum StopReason {
    /// An input ran out.
    OutOfInputs(ItemId),
    /// No tool of the kind is owned.
    NoTool(ToolKind),
    /// The tool broke and no other of its kind is owned.
    ToolBroke(ItemId),
    /// Its `Until` was met.
    UntilMet,
    /// The bank has no room.
    BankFull,
    /// The character died.
    Died,
    /// A system's own reason: its text key.
    Rule(&'static str),
}

/// Where events go: the live screens' list or an away report.
pub trait Sink {
    /// Takes one event.
    fn push(&mut self, e: Event);
}

/// The live sink: keeps at most `cap` events, counting the rest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VecSink {
    /// The events kept, in order.
    pub events: Vec<Event>,
    /// The most it keeps; 0 keeps every one.
    pub cap: u16,
    /// How many it dropped past `cap`.
    pub dropped: u32,
}

impl Sink for VecSink {
    fn push(&mut self, e: Event) {
        if self.cap == 0 || self.events.len() < usize::from(self.cap) {
            self.events.push(e);
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }
}
