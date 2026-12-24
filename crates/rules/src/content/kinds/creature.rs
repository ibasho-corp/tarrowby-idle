//! Creatures and their prefixes, with the kinds of damage and the body
//! zones combat names. Declared by ticket 0201; filled by ticket 0203.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::{ItemId, LootId, PrefixId};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Coins, Dec, Mult, Pts, Ql, Steps, Wounds};

/// A kind of damage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum DmgKind {
    /// Blunt.
    #[default]
    Crush,
    /// Cutting.
    Slash,
    /// Piercing.
    Pierce,
    /// Teeth.
    Bite,
    /// Fire.
    Burn,
    /// Frost.
    Cold,
    /// Acid.
    Acid,
    /// Poison.
    Venom,
}

/// A body zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Zone {
    /// Head and shoulders.
    High,
    /// Body and arms.
    #[default]
    Mid,
    /// Legs and feet.
    Low,
}

/// A creature as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCreature {
    /// Its id.
    pub id: String,
    /// The wounds that kill it: a big creature's pass 100.
    pub wounds_max: Dec<Wounds>,
    /// Its attack skill.
    pub attack: Dec<Pts>,
    /// Its defense skill.
    pub defense: Dec<Pts>,
    /// Its swing time.
    pub swing: Dec<Steps>,
    /// Its least and most damage.
    pub damage: (Dec<Ql>, Dec<Ql>),
    /// The kind of damage it does.
    pub kind: DmgKind,
    /// The share of each kind of damage its hide takes away.
    #[serde(default)]
    pub armour: BTreeMap<DmgKind, Dec<Mult>>,
    /// The share of each kind of damage it takes more of.
    #[serde(default)]
    pub more: BTreeMap<DmgKind, Dec<Mult>>,
    /// The zone it is weak in.
    #[serde(default)]
    pub weak: Option<Zone>,
    /// Its loot table.
    pub loot: String,
    /// The corpse it leaves.
    #[serde(default)]
    pub corpse: Option<String>,
    /// How long until the next one comes.
    pub respawn: Dec<Steps>,
    /// The prefixes it may have.
    #[serde(default)]
    pub prefixes: Vec<String>,
    /// For an area's great beast: what beating it pays (nothing if not
    /// written). The private files still write it `bounty`, on every
    /// creature, as when there were bounties: that name is read too, and on a
    /// creature that is no great beast it does nothing. It goes from those
    /// files in a later pull request, and the alias with it.
    #[serde(default, alias = "bounty")]
    pub prize: Option<Dec<Coins>>,
    /// For an area's great beast: what beating it once gives for good.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// Its icon id.
    pub icon: String,
}

/// A creature, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatureDef {
    /// Its id.
    pub id: String,
    /// The wounds that kill it.
    pub wounds_max: Wounds,
    /// Its attack skill.
    pub attack: Pts,
    /// Its defense skill.
    pub defense: Pts,
    /// Its swing time, in steps.
    pub swing: u32,
    /// Its least and most damage.
    pub damage: (Ql, Ql),
    /// The kind of damage it does.
    pub kind: DmgKind,
    /// The share of each kind of damage its hide takes away.
    pub armour: BTreeMap<DmgKind, Mult>,
    /// The share of each kind of damage it takes more of.
    pub more: BTreeMap<DmgKind, Mult>,
    /// The zone it is weak in.
    pub weak: Option<Zone>,
    /// Its loot table.
    pub loot: LootId,
    /// The corpse it leaves.
    pub corpse: Option<ItemId>,
    /// How long until the next one comes, in steps.
    pub respawn: u32,
    /// The prefixes it may have.
    pub prefixes: Vec<PrefixId>,
    /// For an area's great beast: what beating it pays.
    pub prize: Coins,
    /// What beating it once gives for good.
    pub mods: Vec<Modifier>,
    /// Its icon id.
    pub icon: String,
}

fn steps(d: Dec<Steps>) -> u32 {
    u32::try_from(d.0.0).unwrap_or(u32::MAX)
}

/// Builds `raw`.
pub fn resolve(raw: &RawCreature, at: &Origin, cx: &mut Cx) -> CreatureDef {
    CreatureDef {
        id: raw.id.clone(),
        wounds_max: raw.wounds_max.0,
        attack: raw.attack.0,
        defense: raw.defense.0,
        swing: steps(raw.swing),
        damage: cx.range(at, "damage", (raw.damage.0.0, raw.damage.1.0)),
        kind: raw.kind,
        armour: raw.armour.iter().map(|(k, m)| (*k, m.0)).collect(),
        more: raw.more.iter().map(|(k, m)| (*k, m.0)).collect(),
        weak: raw.weak,
        loot: cx.loot(at, &raw.loot),
        corpse: cx.opt(at, raw.corpse.as_ref(), Cx::item),
        respawn: steps(raw.respawn),
        prefixes: raw.prefixes.iter().map(|p| cx.prefix(at, p)).collect(),
        prize: Cx::or(raw.prize.as_ref(), Coins(0)),
        mods: cx.mods(at, &raw.mods),
        icon: raw.icon.clone(),
    }
}

/// A creature prefix as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPrefix {
    /// Its id.
    pub id: String,
    /// How often it is drawn against the others.
    pub weight: u32,
    /// What it changes on the creature.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// Its loot against a plain one's (the same if not written).
    #[serde(default)]
    pub loot_bonus: Option<Dec<Mult>>,
    /// The wounds that kill it against a plain one's (the same if not
    /// written).
    #[serde(default)]
    pub health: Option<Dec<Mult>>,
    /// How many times its loot table is rolled (once if not written).
    #[serde(default)]
    pub rolls: Option<u8>,
    /// What it leaves beside its creature's loot.
    #[serde(default)]
    pub extra: Option<String>,
}

/// A creature prefix, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefixDef {
    /// Its id.
    pub id: String,
    /// How often it is drawn against the others.
    pub weight: u32,
    /// What it changes on the creature.
    pub mods: Vec<Modifier>,
    /// Its loot against a plain one's.
    pub loot_bonus: Mult,
    /// The wounds that kill it against a plain one's.
    pub health: Mult,
    /// How many times its loot table is rolled.
    pub rolls: u8,
    /// What it leaves beside its creature's loot.
    pub extra: Option<LootId>,
}

/// Builds `raw`.
pub fn resolve_prefix(raw: &RawPrefix, at: &Origin, cx: &mut Cx) -> PrefixDef {
    PrefixDef {
        id: raw.id.clone(),
        weight: raw.weight,
        mods: cx.mods(at, &raw.mods),
        loot_bonus: Cx::or(raw.loot_bonus.as_ref(), Mult::ONE),
        health: Cx::or(raw.health.as_ref(), Mult::ONE),
        rolls: raw.rolls.unwrap_or(1),
        extra: cx.opt(at, raw.extra.as_ref(), Cx::loot),
    }
}
