//! Creatures and their prefixes, with the kinds of damage and the body
//! zones combat names. Declared by ticket 0201; filled by ticket 0203.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::{ItemId, LootId, PrefixId};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Chance, Coins, Dec, Mult, Pts, Ql, Steps, Worth, Wounds};
use crate::work::gain::Lesson;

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

/// What a creature does among a camp's defenders (`crate::combat::roles`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Role {
    /// Fights.
    Fighter,
    /// Throws from a tower.
    Thrower,
    /// Stands before the others and blocks.
    Shield,
    /// Heals the others while it stands.
    Healer,
    /// Slow and heavy: its critical hits stun.
    Brute,
    /// Quick, with a poisoned blade.
    Poisoner,
    /// Leads them, and comes last.
    Chief,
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
    /// written). Content from when there were bounties wrote it `bounty`, on
    /// every creature: that name is read too, and on a creature that is no
    /// great beast it does nothing.
    #[serde(default, alias = "bounty")]
    pub prize: Option<Dec<Worth>>,
    /// For an area's great beast: what beating it once gives for good.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// Its role among a camp's defenders.
    #[serde(default)]
    pub role: Option<Role>,
    /// The level of a fighter it is a match for: well past it, it teaches little
    /// (the middle of its attack and its defense if not written).
    #[serde(default)]
    pub match_for: Option<Dec<Pts>>,
    /// What it teaches Fighting itself, as a share of another's (the same if
    /// not written).
    #[serde(default)]
    pub teaches: Option<Dec<Mult>>,
    /// The chance it blocks a blow that hits (none if not written).
    #[serde(default)]
    pub block: Option<Dec<Chance>>,
    /// The share of its own health each foe in hand gets back at a swing
    /// while this one stands (none if not written).
    #[serde(default)]
    pub mends: Option<Dec<Mult>>,
    /// How much later the character's swing starts after its critical hit
    /// (none if not written).
    #[serde(default)]
    pub stuns: Option<Dec<Steps>>,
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
    /// Its role among a camp's defenders.
    pub role: Option<Role>,
    /// The level of a fighter it is a match for ([`Self::lesson`]).
    pub match_for: Pts,
    /// What it teaches Fighting itself, as a share of another's.
    pub teaches: Mult,
    /// The chance it blocks a blow that hits.
    pub block: Chance,
    /// The share of its own health each foe in hand gets back at a swing
    /// while this one stands.
    pub mends: Mult,
    /// How much later the character's swing starts after its critical hit,
    /// in steps.
    pub stuns: u32,
    /// Its icon id.
    pub icon: String,
}

impl CreatureDef {
    /// What there is to learn from it: every skill a fight with it trains goes
    /// by this one level.
    #[must_use]
    pub const fn lesson(&self) -> Lesson {
        Lesson::Foe(self.match_for)
    }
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
        prize: cx.whole(at, "prize", raw.prize.as_ref()),
        mods: cx.mods(at, &raw.mods),
        role: raw.role,
        match_for: Cx::or(
            raw.match_for.as_ref(),
            Pts(raw.attack.0.0.midpoint(raw.defense.0.0)),
        ),
        teaches: Cx::or(raw.teaches.as_ref(), Mult::ONE),
        block: Cx::or(raw.block.as_ref(), Chance::ZERO),
        mends: Cx::or(raw.mends.as_ref(), Mult::ZERO),
        stuns: raw.stuns.map_or(0, steps),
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
