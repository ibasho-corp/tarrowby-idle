//! Actions: what a skill's cards and recipes do, with their requirements,
//! tools, inputs and outputs. Declared by ticket 0201; filled by ticket
//! 0203.

use serde::Deserialize;

use crate::ids::{ItemId, ProjectId, SkillId, TrackId};
use crate::units::Pts;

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
