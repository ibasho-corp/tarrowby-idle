//! Materials: class, tier, difficulty and value.
//! Declared by ticket 0201; filled by ticket 0203.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::units::dec::format_scaled;
use crate::units::{Dec, Mult, Pts, Scaled};

/// What a material is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum MaterialClass {
    /// Wood.
    Wood,
    /// Metal.
    Metal,
    /// Stone.
    Stone,
    /// Clay.
    Clay,
    /// Cloth.
    Cloth,
    /// Hide.
    Hide,
    /// A plant.
    Plant,
    /// Food.
    Food,
    /// Anything else.
    #[default]
    Other,
}

/// A material as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMaterial {
    /// Its id.
    pub id: String,
    /// What it is.
    pub class: MaterialClass,
    /// Its tier, from 1.
    pub tier: u8,
    /// What it adds to an action's difficulty.
    pub difficulty: Dec<Pts>,
    /// What it adds to improving's difficulty.
    pub improve_difficulty: Dec<Pts>,
    /// Its value against the base.
    pub value: Dec<Mult>,
    /// The palette role it is drawn in.
    pub ink: String,
    /// Values templates fill with `{m.<name>}`, as text.
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
}

impl RawMaterial {
    /// Every value a template may fill: its fields, as written, and its
    /// `vars`.
    #[must_use]
    pub fn template_vars(&self) -> BTreeMap<String, String> {
        let mut vars = self.vars.clone();
        let mut put = |name: &str, value: String| {
            vars.entry(name.to_owned()).or_insert(value);
        };
        put("id", self.id.clone());
        put("tier", self.tier.to_string());
        put(
            "difficulty",
            format_scaled(self.difficulty.0.raw(), Pts::DIGITS),
        );
        let improve = format_scaled(self.improve_difficulty.0.raw(), Pts::DIGITS);
        put("improve_difficulty", improve);
        put("value", format_scaled(self.value.0.raw(), Mult::DIGITS));
        put("ink", self.ink.clone());
        vars
    }
}

/// A material, built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MaterialDef {
    /// Its id.
    pub id: String,
    /// What it is.
    pub class: MaterialClass,
    /// Its tier.
    pub tier: u8,
    /// What it adds to an action's difficulty.
    pub difficulty: Pts,
    /// What it adds to improving's difficulty.
    pub improve_difficulty: Pts,
    /// Its value against the base.
    pub value: Mult,
    /// The palette role it is drawn in.
    pub ink: String,
}

/// Builds `raw`.
pub fn resolve(raw: &RawMaterial, _at: &Origin, _cx: &mut Cx) -> MaterialDef {
    MaterialDef {
        id: raw.id.clone(),
        class: raw.class,
        tier: raw.tier,
        difficulty: raw.difficulty.0,
        improve_difficulty: raw.improve_difficulty.0,
        value: raw.value.0,
        ink: raw.ink.clone(),
    }
}
