//! The bank (`docs/architecture.md` §10.1): stacks by item, rarity and
//! tier, and item instances. Declared by ticket 0201; ticket 0204 fills it.

use serde::{Deserialize, Serialize};

use crate::ids::ItemId;

/// Every stack and instance the character owns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bank {}

/// Which stack: the item, its rarity and its tier (0, or 1 below the
/// player's split).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StackKey {
    /// The item.
    pub item: ItemId,
    /// Its rarity.
    pub rarity: Rarity,
    /// 0, or 1 for the part below the player's split.
    pub tier: u8,
}

/// An item's rarity.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Rarity {
    /// Common.
    #[default]
    Common,
    /// Rare.
    Rare,
    /// Supreme.
    Supreme,
    /// Fantastic.
    Fantastic,
}
