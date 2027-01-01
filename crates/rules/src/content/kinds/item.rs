//! Items (with their tool, equipment and food parts) and enchants.
//! Declared by ticket 0201; filled by ticket 0203 (enchants: their system's ticket).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::creature::{DmgKind, Zone};
use crate::content::cx::{Cx, Origin};
use crate::draughts::{self, DraughtDef, RawDraught};
use crate::ids::{CreatureId, ImproveId, ItemId, MaterialId, SkillId, SlotId, TagId, ToolKind};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Dec, Grams, Mult, Pts, Ql, Steps, Worth};

/// An item's tool part as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTool {
    /// The kind of tool it is.
    pub kind: String,
    /// The skill using it raises: a weapon's, used as a tool.
    #[serde(default)]
    pub skill: Option<String>,
}

/// An item's tool part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolDef {
    /// The kind of tool it is.
    pub kind: ToolKind,
    /// The skill using it raises: a weapon's, used as a tool.
    pub skill: Option<SkillId>,
}

/// A weapon as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawWeapon {
    /// The fighting skill it uses.
    pub skill: String,
    /// Its least and most damage.
    pub damage: (Dec<Ql>, Dec<Ql>),
    /// The kind of damage it does.
    pub kind: DmgKind,
    /// Its swing time.
    pub swing: Dec<Steps>,
    /// Its metal's share of the damage (1 if not written).
    #[serde(default)]
    pub mult: Option<Dec<Mult>>,
    /// It takes both hands: no shield blocks beside it.
    #[serde(default)]
    pub two_handed: bool,
}

/// A weapon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponDef {
    /// The fighting skill it uses.
    pub skill: SkillId,
    /// Its least and most damage.
    pub damage: (Ql, Ql),
    /// The kind of damage it does.
    pub kind: DmgKind,
    /// Its swing time, in steps.
    pub swing: u32,
    /// It takes both hands: no shield blocks beside it.
    pub two_handed: bool,
}

/// What an item shoots, as content writes it: a bow has a `skill` and a `draw`,
/// an arrow only its damage.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawShoots {
    /// The skill a shot with it uses and raises.
    #[serde(default)]
    pub skill: Option<String>,
    /// Its least and most damage: a shot does the bow's and the arrow's.
    pub damage: (Dec<Ql>, Dec<Ql>),
    /// How long it takes to draw.
    #[serde(default)]
    pub draw: Option<Dec<Steps>>,
}

/// What an item shoots (`crate::combat::volley`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShootsDef {
    /// The skill a shot with it uses and raises: a bow's.
    pub skill: Option<SkillId>,
    /// Its least and most damage.
    pub damage: (Ql, Ql),
    /// How long it takes to draw, in steps: a bow; none: an arrow.
    pub draw: Option<u32>,
}

/// What a trap does to the foe it is set for, as content writes it: at quality 50.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawTrap {
    /// Wounds it by this share of its health.
    Takes(Dec<Mult>),
    /// Makes each of its swings take this share longer.
    Slows(Dec<Mult>),
    /// Makes so many of its first swings miss.
    Misses(u32),
}

/// What a trap does (`crate::combat::trap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapDef {
    /// Wounds the foe by this share of its health.
    Takes(Mult),
    /// What that comes to for one foe: no item's, but what one did.
    Wounds(Ql),
    /// Makes each of its swings take this share longer.
    Slows(Mult),
    /// Makes so many of its first swings miss.
    Misses(u32),
}

/// Armour as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawArmour {
    /// The body zone it covers.
    pub zone: Zone,
    /// The share of each kind of damage it takes away, written for a whole
    /// set at quality 50 (`crate::gear::armour`).
    #[serde(default)]
    pub reduce: BTreeMap<DmgKind, Dec<Mult>>,
    /// Its metal's share of that (1 if not written).
    #[serde(default)]
    pub mult: Option<Dec<Mult>>,
    /// How much slower a whole set makes the character swing.
    #[serde(default)]
    pub slows: Option<Dec<Mult>>,
    /// The set it is a piece of, one of the tuning's `sets`.
    #[serde(default)]
    pub set: Option<String>,
}

/// Armour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmourDef {
    /// The body zone it covers.
    pub zone: Zone,
    /// The share of each kind of damage it takes away, a whole set's at
    /// quality 50.
    pub reduce: BTreeMap<DmgKind, Mult>,
    /// How much slower a whole set makes the character swing.
    pub slows: Mult,
    /// The set it is a piece of, by its id.
    pub set: Option<String>,
}

/// How many times a worn thing's `mods` count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Counts {
    /// Once, whatever its quality.
    #[default]
    Once,
    /// Once, and once more for each so many whole points of quality:
    /// `Every(10)` is 1 at quality 0, 11 at 100.
    Every(u32),
    /// Once for each whole point of its quality.
    Points,
}

impl Counts {
    /// The times at quality `ql`.
    #[must_use]
    pub fn at(self, ql: Ql) -> i64 {
        let whole = ql.0 / Ql::SCALE;
        match self {
            Counts::Once => 1,
            Counts::Every(points) => 1 + i64::from(whole / points.max(1)),
            Counts::Points => i64::from(whole),
        }
    }
}

/// What an item does at home while it is owned, as content writes it:
/// `home: (spot: "chest", holds: 4)`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawHome {
    /// Its spot: of a spot, only the best thing owned counts (`crate::home`).
    pub spot: String,
    /// What it gives, for each ten points of its quality, and more for a rare
    /// one (`crate::home::times`).
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// The bank slots it adds, whatever its quality. Not for what stacks.
    #[serde(default)]
    pub holds: u16,
}

/// What an item does at home while it is owned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeDef {
    /// Its spot.
    pub spot: String,
    /// What it gives, for each ten points of its quality.
    pub mods: Vec<Modifier>,
    /// The bank slots it adds.
    pub holds: u16,
}

/// An item's equipment part as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawEquip {
    /// The slot it is worn or held in.
    pub slot: String,
    /// A second slot it fits as well (a ring's other hand).
    #[serde(default)]
    pub also: Option<String>,
    /// What it gives while worn.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
    /// How many times that counts, by its quality.
    #[serde(default)]
    pub counts: Counts,
    /// Its weapon part.
    #[serde(default)]
    pub weapon: Option<RawWeapon>,
    /// Its armour part.
    #[serde(default)]
    pub armour: Option<RawArmour>,
    /// For a shield, the skill that blocks with it.
    #[serde(default)]
    pub shield: Option<String>,
}

/// An item's equipment part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquipDef {
    /// The slot it is worn or held in.
    pub slot: SlotId,
    /// A second slot it fits as well.
    pub also: Option<SlotId>,
    /// What it gives while worn.
    pub mods: Vec<Modifier>,
    /// How many times that counts, by its quality.
    pub counts: Counts,
    /// Its weapon part.
    pub weapon: Option<WeaponDef>,
    /// Its armour part.
    pub armour: Option<ArmourDef>,
    /// For a shield, the skill that blocks with it.
    pub shield: Option<SkillId>,
}

/// An item's food part as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFood {
    /// How long a meal of it lasts.
    pub lasts: Dec<Steps>,
    /// How many ingredients went in: 0 for what is eaten as it grows.
    #[serde(default)]
    pub complexity: u8,
    /// Its carbs, 0 to 100%.
    #[serde(default)]
    pub carbs: Option<Dec<Mult>>,
    /// Its protein.
    #[serde(default)]
    pub protein: Option<Dec<Mult>>,
    /// Its fat.
    #[serde(default)]
    pub fat: Option<Dec<Mult>>,
    /// Its vitamins.
    #[serde(default)]
    pub vitamins: Option<Dec<Mult>>,
}

/// An item's food part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoodDef {
    /// How long a meal of it lasts, in steps.
    pub lasts: u32,
    /// How many ingredients went in: 0 for what is eaten as it grows.
    pub complexity: u8,
    /// Its carbs, a share of a full one's.
    pub carbs: Mult,
    /// Its protein.
    pub protein: Mult,
    /// Its fat.
    pub fat: Mult,
    /// Its vitamins.
    pub vitamins: Mult,
}

/// How an item burns in a hearth (`crate::fires`), as content writes it:
/// `fuel: (heat: "10%", burns: "8m")`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFuel {
    /// How much faster it makes work beside it.
    pub heat: Dec<Mult>,
    /// How long a unit of quality 50 lasts.
    pub burns: Dec<Steps>,
}

/// How an item burns in a hearth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelDef {
    /// How much faster it makes work beside it.
    pub heat: Mult,
    /// How long a unit of quality 50 lasts, in steps (1 or more).
    pub burns: u32,
}

/// What a cure is for (`crate::medicine`).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, Deserialize,
)]
pub enum CureKind {
    /// Takes wounds away at once.
    Dressing,
    /// Makes wounds heal faster for a while.
    Salve,
    /// Helps in a fight for a while.
    Tonic,
}

/// An item's cure part as content writes it:
/// `cure: (kind: Dressing, level: "3", heals: "10")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCure {
    /// What it is for.
    pub kind: CureKind,
    /// How hard it is to use well.
    pub level: Dec<Pts>,
    /// The wounds it takes away at quality 50, by a skill of 40.
    #[serde(default)]
    pub heals: Option<Dec<Ql>>,
    /// How long what it gives lasts.
    #[serde(default)]
    pub lasts: Option<Dec<Steps>>,
    /// What it gives while it lasts, each a hundredth of what it does at
    /// quality 50 (`crate::medicine::times`).
    #[serde(default)]
    pub mods: Vec<RawModifier>,
}

/// An item's cure part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CureDef {
    /// What it is for.
    pub kind: CureKind,
    /// How hard it is to use well.
    pub level: Pts,
    /// The wounds it takes away at quality 50, by a skill of 40.
    pub heals: Ql,
    /// How long what it gives lasts, in steps (0 for a dressing).
    pub lasts: u32,
    /// What it gives while it lasts, a hundredth of it each.
    pub mods: Vec<Modifier>,
}

/// An item as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawItem {
    /// Its id (a template's, with `{m}`, before expansion).
    pub id: String,
    /// The materials a template row is written over (after expansion, its
    /// copy's one material).
    #[serde(default)]
    pub over: Vec<String>,
    /// Whether its units stack in the bank (else each is an instance).
    #[serde(default)]
    pub stack: bool,
    /// Its tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// More tags it has, whose takers use it only where the player says so
    /// (`crate::allow`): charcoal as any fuel.
    #[serde(default)]
    pub asked: Vec<String>,
    /// Its material.
    #[serde(default)]
    pub material: Option<String>,
    /// Its weight.
    pub weight: Dec<Grams>,
    /// Its value at quality 50.
    pub value: Dec<Worth>,
    /// Its icon id.
    pub icon: String,
    /// Its tool part.
    #[serde(default)]
    pub tool: Option<RawTool>,
    /// Its equipment part.
    #[serde(default)]
    pub equip: Option<RawEquip>,
    /// Its food part.
    #[serde(default)]
    pub food: Option<RawFood>,
    /// Its cure part.
    #[serde(default)]
    pub cure: Option<RawCure>,
    /// How it is improved: its profile and the skill.
    #[serde(default)]
    pub improve: Option<(String, String)>,
    /// The creature it is the corpse of.
    #[serde(default)]
    pub corpse_of: Option<String>,
    /// The part whose rarity the finished item keeps.
    #[serde(default)]
    pub keeps_rarity_of: Option<String>,
    /// The kinds of material one unit of it stands for in a recipe that makes a
    /// single thing, which then comes out Rare or better (`crate::rarity::sure`):
    /// `sure_for: ["lump", "links"]`. It must stack.
    #[serde(default)]
    pub sure_for: Vec<String>,
    /// What a Rare one's price is multiplied by, for a thing slow to make
    /// (the tuning's if not written; the higher tiers keep their distance).
    #[serde(default)]
    pub rare_sells: Option<u32>,
    /// What it does at home while it is owned.
    #[serde(default)]
    pub home: Option<RawHome>,
    /// How it burns in a hearth, if not as a log does.
    #[serde(default)]
    pub fuel: Option<RawFuel>,
    /// How it shoots, for a bow and an arrow.
    #[serde(default)]
    pub shoots: Option<RawShoots>,
    /// What it does as a trap.
    #[serde(default)]
    pub trap: Option<RawTrap>,
    /// What drinking it does for a skill, for a blood draught.
    #[serde(default)]
    pub draught: Option<RawDraught>,
}

/// An item, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDef {
    /// Its id.
    pub id: String,
    /// Whether its units stack in the bank.
    pub stack: bool,
    /// Its tags.
    pub tags: Vec<TagId>,
    /// Those of its tags whose takers use it only where the player says so.
    pub asked: Vec<TagId>,
    /// Its material.
    pub material: Option<MaterialId>,
    /// Its weight.
    pub weight: Grams,
    /// Its value at quality 50.
    pub value: Worth,
    /// Its icon id.
    pub icon: String,
    /// Its tool part.
    pub tool: Option<ToolDef>,
    /// Its equipment part.
    pub equip: Option<EquipDef>,
    /// Its food part.
    pub food: Option<FoodDef>,
    /// Its cure part.
    pub cure: Option<CureDef>,
    /// How it is improved: its profile and the skill.
    pub improve: Option<(ImproveId, SkillId)>,
    /// The creature it is the corpse of.
    pub corpse_of: Option<CreatureId>,
    /// The part whose rarity the finished item keeps.
    pub keeps_rarity_of: Option<ItemId>,
    /// The kinds of material one unit of it stands for (`crate::rarity::sure`).
    pub sure_for: Vec<TagId>,
    /// What a Rare one's price is multiplied by, if not by the tuning's.
    pub rare_sells: Option<u32>,
    /// What it does at home while it is owned.
    pub home: Option<HomeDef>,
    /// How it burns in a hearth, if not as a log does.
    pub fuel: Option<FuelDef>,
    /// How it shoots, for a bow and an arrow.
    pub shoots: Option<ShootsDef>,
    /// What it does as a trap.
    pub trap: Option<TrapDef>,
    /// What drinking it does for a skill, for a blood draught.
    pub draught: Option<DraughtDef>,
}

impl ItemDef {
    /// The skill a fight with it raises: a weapon's, or a shield's.
    #[must_use]
    pub fn fights_with(&self) -> Option<SkillId> {
        let equip = self.equip.as_ref()?;
        equip.weapon.as_ref().map(|w| w.skill).or(equip.shield)
    }
}

/// How `raw` is worn or held.
fn resolve_equip(raw: &RawItem, at: &Origin, cx: &mut Cx) -> Option<EquipDef> {
    raw.equip.as_ref().map(|e| EquipDef {
        slot: cx.slot(at, &e.slot),
        also: e.also.as_ref().map(|s| cx.slot(at, s)),
        mods: cx.mods(at, &e.mods),
        counts: e.counts,
        weapon: e.weapon.as_ref().map(|w| WeaponDef {
            skill: cx.skill(at, &w.skill),
            damage: {
                let by = Cx::or(w.mult.as_ref(), Mult::ONE);
                let of = |ql: Ql| Ql(u32::try_from(by.apply(u64::from(ql.0))).unwrap_or(u32::MAX));
                cx.range(at, "damage", (of(w.damage.0.0), of(w.damage.1.0)))
            },
            kind: w.kind,
            swing: u32::try_from(w.swing.0.0).unwrap_or(u32::MAX),
            two_handed: w.two_handed,
        }),
        armour: e.armour.as_ref().map(|a| ArmourDef {
            zone: a.zone,
            reduce: {
                let by = Cx::or(a.mult.as_ref(), Mult::ONE);
                let of =
                    |m: Mult| Mult(u32::try_from(by.apply(u64::from(m.0))).unwrap_or(u32::MAX));
                a.reduce.iter().map(|(k, m)| (*k, of(m.0))).collect()
            },
            slows: Cx::or(a.slows.as_ref(), Mult::ZERO),
            set: a.set.clone(),
        }),
        shield: cx.opt(at, e.shield.as_ref(), Cx::skill),
    })
}

/// What `raw` cures, checked.
fn resolve_cure(raw: &RawItem, at: &Origin, cx: &mut Cx) -> Option<CureDef> {
    let cure = raw.cure.as_ref().map(|c| CureDef {
        kind: c.kind,
        level: c.level.0,
        heals: Cx::or(c.heals.as_ref(), Ql::ZERO),
        lasts: c.lasts.map_or(0, |s| s.0.clamp_u32()),
        mods: cx.mods(at, &c.mods),
    });
    if let Some(c) = &cure {
        let whole = match c.kind {
            CureKind::Dressing => c.heals > Ql::ZERO,
            CureKind::Salve | CureKind::Tonic => c.lasts > 0 && !c.mods.is_empty(),
        };
        if !raw.stack || !whole {
            let why = format!(
                "cure `{}` must stack; a dressing `heals`, and a salve or a tonic `lasts` and has `mods`",
                raw.id
            );
            cx.error(at, Some("cure"), why);
        }
    }
    cure
}

/// Builds `raw`.
pub fn resolve(raw: &RawItem, at: &Origin, cx: &mut Cx) -> ItemDef {
    let tool = raw.tool.as_ref().map(|t| ToolDef {
        kind: cx.tool_kind(at, &t.kind),
        skill: cx.opt(at, t.skill.as_ref(), Cx::skill),
    });
    let equip = resolve_equip(raw, at, cx);
    let cure = resolve_cure(raw, at, cx);
    let share = |m: &Option<Dec<Mult>>| Cx::or(m.as_ref(), Mult::ZERO).min(Mult::ONE);
    let food = raw.food.as_ref().map(|f| FoodDef {
        lasts: f.lasts.0.clamp_u32().max(1),
        complexity: f.complexity,
        carbs: share(&f.carbs),
        protein: share(&f.protein),
        fat: share(&f.fat),
        vitamins: share(&f.vitamins),
    });
    if food.is_some() && !raw.stack {
        cx.error(at, Some("stack"), format!("food `{}` must stack", raw.id));
    }
    if raw.stack && raw.home.as_ref().is_some_and(|h| h.holds > 0) {
        let why = format!("`{}` adds bank slots at home: it must not stack", raw.id);
        cx.error(at, Some("holds"), why);
    }
    if let Some(s) = &raw.shoots
        && (s.skill.is_some() != s.draw.is_some() || raw.stack == s.draw.is_some())
    {
        cx.error(
            at,
            Some("shoots"),
            format!(
                "`{}` shoots: a bow has a `skill` and a `draw` and doesn't stack, an arrow has \
                 neither and stacks",
                raw.id
            ),
        );
    }
    if raw.trap.is_some() && !raw.stack {
        cx.error(at, Some("stack"), format!("trap `{}` must stack", raw.id));
    }
    ItemDef {
        id: raw.id.clone(),
        stack: raw.stack,
        tags: {
            let all = raw.tags.iter().chain(&raw.asked);
            all.map(|t| cx.tag(at, t)).collect()
        },
        asked: raw.asked.iter().map(|t| cx.tag(at, t)).collect(),
        material: cx.opt(at, raw.material.as_ref(), Cx::material),
        weight: raw.weight.0,
        value: raw.value.0,
        icon: raw.icon.clone(),
        tool,
        equip,
        food,
        cure,
        improve: raw
            .improve
            .as_ref()
            .map(|(profile, skill)| (cx.improve(at, profile), cx.skill(at, skill))),
        corpse_of: cx.opt(at, raw.corpse_of.as_ref(), Cx::creature),
        keeps_rarity_of: cx.opt(at, raw.keeps_rarity_of.as_ref(), Cx::item),
        sure_for: raw.sure_for.iter().map(|t| cx.tag(at, t)).collect(),
        rare_sells: raw.rare_sells,
        home: raw.home.as_ref().map(|h| HomeDef {
            spot: h.spot.clone(),
            mods: cx.mods(at, &h.mods),
            holds: h.holds,
        }),
        fuel: raw.fuel.map(|f| FuelDef {
            heat: f.heat.0,
            burns: f.burns.0.clamp_u32().max(1),
        }),
        shoots: raw.shoots.as_ref().map(|s| ShootsDef {
            skill: cx.opt(at, s.skill.as_ref(), Cx::skill),
            damage: cx.range(at, "damage", (s.damage.0.0, s.damage.1.0)),
            draw: s.draw.map(|d| d.0.clamp_u32().max(1)),
        }),
        trap: raw.trap.as_ref().map(|trap| match trap {
            RawTrap::Takes(share) => TrapDef::Takes(share.0),
            RawTrap::Slows(share) => TrapDef::Slows(share.0),
            RawTrap::Misses(n) => TrapDef::Misses(*n),
        }),
        draught: raw.draught.as_ref().map(|d| draughts::resolve(d, at, cx)),
    }
}

/// A enchant as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawEnchant {}

/// A enchant, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnchantDef {}
