//! Items (with their tool, equipment and food parts) and enchants.
//! Declared by ticket 0201; filled by ticket 0203 (enchants: their system's ticket).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::creature::{DmgKind, Zone};
use crate::content::cx::{Cx, Origin};
use crate::ids::{CreatureId, ImproveId, ItemId, MaterialId, SkillId, SlotId, TagId, ToolKind};
use crate::mods::{Modifier, RawModifier};
use crate::units::{Coins, Dec, Grams, Mult, Ql, Steps};

/// An item's tool part as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTool {
    /// The kind of tool it is.
    pub kind: String,
    /// The tool skill using it raises.
    #[serde(default)]
    pub skill: Option<String>,
}

/// An item's tool part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolDef {
    /// The kind of tool it is.
    pub kind: ToolKind,
    /// The tool skill using it raises.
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
}

/// Armour as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawArmour {
    /// The body zone it covers.
    pub zone: Zone,
    /// The share of each kind of damage it takes away.
    #[serde(default)]
    pub reduce: BTreeMap<DmgKind, Dec<Mult>>,
}

/// Armour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmourDef {
    /// The body zone it covers.
    pub zone: Zone,
    /// The share of each kind of damage it takes away.
    pub reduce: BTreeMap<DmgKind, Mult>,
}

/// An item's equipment part as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawEquip {
    /// The slot it is worn or held in.
    pub slot: String,
    /// What it gives while worn.
    #[serde(default)]
    pub mods: Vec<RawModifier>,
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
    /// What it gives while worn.
    pub mods: Vec<Modifier>,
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
    /// Its material.
    #[serde(default)]
    pub material: Option<String>,
    /// Its weight.
    pub weight: Dec<Grams>,
    /// Its value at quality 50.
    pub value: Dec<Coins>,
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
    /// How it is improved: its profile and the skill.
    #[serde(default)]
    pub improve: Option<(String, String)>,
    /// The creature it is the corpse of.
    #[serde(default)]
    pub corpse_of: Option<String>,
    /// The part whose rarity the finished item keeps.
    #[serde(default)]
    pub keeps_rarity_of: Option<String>,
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
    /// Its material.
    pub material: Option<MaterialId>,
    /// Its weight.
    pub weight: Grams,
    /// Its value at quality 50.
    pub value: Coins,
    /// Its icon id.
    pub icon: String,
    /// Its tool part.
    pub tool: Option<ToolDef>,
    /// Its equipment part.
    pub equip: Option<EquipDef>,
    /// Its food part.
    pub food: Option<FoodDef>,
    /// How it is improved: its profile and the skill.
    pub improve: Option<(ImproveId, SkillId)>,
    /// The creature it is the corpse of.
    pub corpse_of: Option<CreatureId>,
    /// The part whose rarity the finished item keeps.
    pub keeps_rarity_of: Option<ItemId>,
}

impl ItemDef {
    /// The skill a fight with it raises: a weapon's, or a shield's.
    #[must_use]
    pub fn fights_with(&self) -> Option<SkillId> {
        let equip = self.equip.as_ref()?;
        equip.weapon.as_ref().map(|w| w.skill).or(equip.shield)
    }
}

/// Builds `raw`.
pub fn resolve(raw: &RawItem, at: &Origin, cx: &mut Cx) -> ItemDef {
    let tool = raw.tool.as_ref().map(|t| ToolDef {
        kind: cx.tool_kind(at, &t.kind),
        skill: cx.opt(at, t.skill.as_ref(), Cx::skill),
    });
    let equip = raw.equip.as_ref().map(|e| EquipDef {
        slot: cx.slot(at, &e.slot),
        mods: cx.mods(at, &e.mods),
        weapon: e.weapon.as_ref().map(|w| WeaponDef {
            skill: cx.skill(at, &w.skill),
            damage: cx.range(at, "damage", (w.damage.0.0, w.damage.1.0)),
            kind: w.kind,
            swing: u32::try_from(w.swing.0.0).unwrap_or(u32::MAX),
        }),
        armour: e.armour.as_ref().map(|a| ArmourDef {
            zone: a.zone,
            reduce: a.reduce.iter().map(|(k, m)| (*k, m.0)).collect(),
        }),
        shield: cx.opt(at, e.shield.as_ref(), Cx::skill),
    });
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
    ItemDef {
        id: raw.id.clone(),
        stack: raw.stack,
        tags: raw.tags.iter().map(|t| cx.tag(at, t)).collect(),
        material: cx.opt(at, raw.material.as_ref(), Cx::material),
        weight: raw.weight.0,
        value: raw.value.0,
        icon: raw.icon.clone(),
        tool,
        equip,
        food,
        improve: raw
            .improve
            .as_ref()
            .map(|(profile, skill)| (cx.improve(at, profile), cx.skill(at, skill))),
        corpse_of: cx.opt(at, raw.corpse_of.as_ref(), Cx::creature),
        keeps_rarity_of: cx.opt(at, raw.keeps_rarity_of.as_ref(), Cx::item),
    }
}

/// A enchant as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawEnchant {}

/// A enchant, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnchantDef {}
