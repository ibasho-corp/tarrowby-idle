//! Ids (`docs/architecture.md` §6). Dense ids are valid only for one built
//! `Content` and are never saved (saves hold string ids). Ticket 0203
//! adds `Names` and `Table`.

use serde::{Deserialize, Serialize};

/// Declares dense id newtypes over `u16`.
macro_rules! dense_id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(
                Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
            )]
            #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
            #[serde(transparent)]
            pub struct $name(pub u16);
        )*
    };
}

dense_id! {
    /// A skill.
    SkillId,
    /// A characteristic.
    CharId,
    /// A sidebar group.
    GroupId,
    /// A sidebar page.
    PageId,
    /// A material.
    MaterialId,
    /// An item tag.
    TagId,
    /// An item.
    ItemId,
    /// An action.
    ActionId,
    /// A kind of tool (felling, saw, hammer).
    ToolKind,
    /// An equipment slot.
    SlotId,
    /// An improve profile.
    ImproveId,
    /// A loot table.
    LootId,
    /// A creature.
    CreatureId,
    /// A combat area.
    AreaId,
    /// A shop.
    ShopId,
    /// A project or station.
    ProjectId,
    /// A track (deity, priesthood, meditation path).
    TrackId,
    /// A crop.
    CropId,
    /// An animal species.
    SpeciesId,
    /// A cooking recipe.
    RecipeId,
    /// An enchant.
    EnchantId,
    /// A buff.
    BuffId,
    /// A creature prefix.
    PrefixId,
}

/// An item instance (a tool, weapon, armour piece, corpse), numbered from
/// the world's `next_instance`, so deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct InstanceId(pub u32);
