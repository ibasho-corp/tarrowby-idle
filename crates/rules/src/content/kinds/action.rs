//! Actions: what a skill's cards and recipes do, with their requirements,
//! tools, inputs and outputs. Declared by ticket 0201; ticket 0203 adds
//! the kinds of action (pages' tabs and modifiers name them).

use serde::Deserialize;

use crate::ids::{ItemId, ProjectId, SkillId, TrackId};
use crate::units::Pts;

/// What an action does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum ActionKind {
    /// Takes from the land: outputs only.
    #[default]
    Gather,
    /// Turns inputs into outputs.
    Make,
    /// Raises an item's quality.
    Improve,
    /// Takes an item's damage away.
    Repair,
    /// Puts power on an item.
    Enchant,
    /// Rests.
    Rest,
    /// Cuts up a corpse.
    Butcher,
    /// Adds to a project.
    Build,
    /// Looks after plots or animals.
    Tend,
    /// Prays.
    Pray,
    /// Meditates.
    Meditate,
    /// Practises a skill.
    Practice,
}

/// An action as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawAction {}

/// An action, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionDef {}

/// A requirement to start an action, enter an area or buy an offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Req {
    /// A skill at this level or above.
    Skill(SkillId, Pts),
    /// A built station.
    Station(ProjectId),
    /// A track at this level or above.
    Track(TrackId, u8),
    /// An item owned.
    Item(ItemId),
    /// A bought upgrade, by its content id.
    Upgrade(String),
}
