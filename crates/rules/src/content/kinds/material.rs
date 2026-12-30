//! Materials: class, tier, difficulty and value.
//! Declared by ticket 0201; filled by ticket 0203.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::mods::{Modifier, Op, RawModifier, Sel, Target};
use crate::units::dec::format_scaled;
use crate::units::{Dec, Mult, Pts, Ql, Scaled};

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
    /// What a tool made of it gives; nothing where it isn't said.
    #[serde(default)]
    pub tool: Option<RawToolGives>,
}

/// What a tool of a material gives, as a content file writes it:
/// `tool: (counts: "6", mods: [(target: Speed(All), op: Pct("-5%"))])`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawToolGives {
    /// The quality it is worth when the game picks a tool.
    #[serde(default)]
    pub counts: Dec<Ql>,
    /// Whether it is a free tool's: the game takes any other before it.
    #[serde(default)]
    pub rough: bool,
    /// What it does.
    pub mods: Vec<RawModifier>,
}

/// What a tool of a material gives (`crate::gear::metal`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolGives {
    /// The quality it is worth when the game picks a tool.
    pub counts: Ql,
    /// Whether it is a free tool's: the game takes any other before it.
    pub rough: bool,
    /// What it does.
    pub mods: Vec<Modifier>,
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
    /// What a tool made of it gives.
    pub tool: Option<ToolGives>,
}

/// Whether a tool's metal can give `m`: a share of time, of a second one or of
/// wear, or an amount of chance or quality. Quality and wear are asked for with
/// no action at hand, so they hold for all.
fn can_give(m: &Modifier) -> bool {
    match (&m.target, m.op) {
        (Target::Speed(_) | Target::Double(_), Op::Pct(_))
        | (Target::Chance(_) | Target::Ql(Sel::All), Op::Add(_)) => true,
        (Target::Wear(Sel::All), Op::Pct(by)) => by > -10_000,
        _ => false,
    }
}

/// Builds `raw`.
pub fn resolve(raw: &RawMaterial, at: &Origin, cx: &mut Cx) -> MaterialDef {
    let tool = raw.tool.as_ref().map(|gives| ToolGives {
        counts: gives.counts.0,
        rough: gives.rough,
        mods: cx.mods(at, &gives.mods),
    });
    if tool.as_ref().is_some_and(|g| !g.mods.iter().all(can_give)) {
        let message = format!(
            "material `{}`: a tool's metal gives a share (`Pct`) of `Speed` or `Double`, an \
             amount (`Add`) of `Chance` or `Ql(All)`, or a share of `Wear(All)` above -100%",
            raw.id
        );
        cx.error(at, Some("tool"), message);
    }
    MaterialDef {
        id: raw.id.clone(),
        class: raw.class,
        tier: raw.tier,
        difficulty: raw.difficulty.0,
        improve_difficulty: raw.improve_difficulty.0,
        value: raw.value.0,
        ink: raw.ink.clone(),
        tool,
    }
}
