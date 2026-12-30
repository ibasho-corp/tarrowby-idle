//! `Pack`: the one shape of every content file, each kind an optional list
//! (`docs/architecture.md` §11.1). Declared by ticket 0201; ticket 0203
//! reads it.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::kinds::action::RawAction;
use super::kinds::animal::{RawSpecies, RawTrait};
use super::kinds::area::RawArea;
use super::kinds::casket::RawCasket;
use super::kinds::char::RawChar;
use super::kinds::creature::{RawCreature, RawPrefix};
use super::kinds::crop::RawCrop;
use super::kinds::improve::RawImprove;
use super::kinds::item::{RawEnchant, RawItem};
use super::kinds::loot::RawLoot;
use super::kinds::material::RawMaterial;
use super::kinds::page::{RawGroup, RawPage};
use super::kinds::pet::RawPet;
use super::kinds::project::RawProject;
use super::kinds::recipe::RawRecipe;
use super::kinds::road::RawRoad;
use super::kinds::shop::RawShop;
use super::kinds::skill::RawSkill;
use super::kinds::track::RawTrack;
use super::kinds::tuning::RawTuning;
use crate::buffs::RawBuff;
use crate::units::{Dec, Worth};

/// One content file: every kind optional, merged with the others in path
/// order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pack {
    /// Characteristics.
    pub chars: Option<Vec<RawChar>>,
    /// Sidebar groups.
    pub groups: Option<Vec<RawGroup>>,
    /// Sidebar pages.
    pub pages: Option<Vec<RawPage>>,
    /// Skills.
    pub skills: Option<Vec<RawSkill>>,
    /// Materials.
    pub materials: Option<Vec<RawMaterial>>,
    /// Items.
    pub items: Option<Vec<RawItem>>,
    /// Actions.
    pub actions: Option<Vec<RawAction>>,
    /// Improve profiles.
    pub improve: Option<Vec<RawImprove>>,
    /// Loot tables.
    pub loot: Option<Vec<RawLoot>>,
    /// Creatures.
    pub creatures: Option<Vec<RawCreature>>,
    /// Combat areas.
    pub areas: Option<Vec<RawArea>>,
    /// Creature prefixes.
    pub prefixes: Option<Vec<RawPrefix>>,
    /// Shops.
    pub shops: Option<Vec<RawShop>>,
    /// Projects and stations.
    pub projects: Option<Vec<RawProject>>,
    /// Roads.
    pub roads: Option<Vec<RawRoad>>,
    /// Pets, each by its skill's id.
    pub pets: Option<Vec<RawPet>>,
    /// Tracks.
    pub tracks: Option<Vec<RawTrack>>,
    /// Crops.
    pub crops: Option<Vec<RawCrop>>,
    /// Animal species.
    pub species: Option<Vec<RawSpecies>>,
    /// What animals are born with.
    pub traits: Option<Vec<RawTrait>>,
    /// Cooking recipes.
    pub recipes: Option<Vec<RawRecipe>>,
    /// Enchants.
    pub enchants: Option<Vec<RawEnchant>>,
    /// Buffs.
    pub buffs: Option<Vec<RawBuff>>,
    /// Treasure caskets.
    pub caskets: Option<Vec<RawCasket>>,
    /// Tuning parts.
    pub tuning: Option<Vec<RawTuning>>,
    /// Renamed ids, so old saves still load.
    pub renames: Option<Vec<RawRename>>,
    /// Items cut from the game, so old saves are paid for them.
    pub gone: Option<Vec<RawGone>>,
    /// Content display text, English, by key.
    pub text: Option<BTreeMap<String, String>>,
}

/// One renamed id: `(kind: Item, from: "old", to: "new")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawRename {
    /// The kind of row renamed.
    pub kind: RenameKind,
    /// Its old id, which old saves hold.
    pub from: String,
    /// Its id now.
    pub to: String,
}

/// An item that is no more: `(item: "broom", value: "0.20c")`. A save that has
/// some is paid what they sold for; its name is the text `gone.<id>`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGone {
    /// The id it had.
    pub item: String,
    /// What one was worth.
    pub value: Dec<Worth>,
    /// Whether each was a thing of its own, not one of a stack.
    #[serde(default)]
    pub single: bool,
    /// The `rare_sells` it had.
    #[serde(default)]
    pub rare_sells: Option<u32>,
}

/// The kinds of row whose ids saves hold, so a rename keeps them loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum RenameKind {
    /// A skill.
    Skill,
    /// A characteristic.
    Char,
    /// A material.
    Material,
    /// An item.
    Item,
    /// An action.
    Action,
    /// A creature.
    Creature,
    /// An area.
    Area,
    /// A project.
    Project,
    /// A track.
    Track,
    /// A crop.
    Crop,
    /// A road.
    Road,
}
