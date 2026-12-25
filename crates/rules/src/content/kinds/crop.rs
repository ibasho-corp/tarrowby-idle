//! Crops: what grows in a field, and what is planted in a garden bed
//! (`crate::farm`, ticket 0350).

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::farm::Season;
use crate::ids::{ItemId, ToolKind};
use crate::units::{Dec, Pts, Steps};

const fn once() -> u8 {
    1
}

/// A crop as a content file writes it:
/// `(id: "barley", level: "1", grow: "8h", care: 3, seed: 8, gives: (130, 170), family: "grain")`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCrop {
    /// Its id: the item it gives, unless `item` says another.
    pub id: String,
    /// The Farming it asks for.
    pub level: Dec<Pts>,
    /// How long it takes to be ripe.
    pub grow: Dec<Steps>,
    /// How many times it can be looked after while it grows.
    #[serde(default = "once")]
    pub care: u8,
    /// How many units are sown.
    pub seed: u32,
    /// The fewest and most a harvest gives, before care and soil.
    pub gives: (u32, u32),
    /// Its family on the wheel of rotation (the tuning's); a field's only.
    #[serde(default)]
    pub family: String,
    /// The seasons it grows well in (all, if not written).
    #[serde(default)]
    pub seasons: Vec<Season>,
    /// Whether it is planted in a garden bed, and stays.
    #[serde(default)]
    pub garden: bool,
    /// The tool that harvests it (hands, if not written).
    #[serde(default)]
    pub tool: Option<String>,
    /// What it gives.
    #[serde(default)]
    pub item: Option<String>,
    /// What is sown (what it gives, if not written).
    #[serde(default)]
    pub plant: Option<String>,
    /// How it looks: the name of a way of drawing it.
    #[serde(default)]
    pub form: String,
}

/// A crop, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropDef {
    /// Its id.
    pub id: String,
    /// The Farming it asks for.
    pub level: Pts,
    /// How long it takes to be ripe, in steps (1 or more).
    pub grow: u32,
    /// How many times it can be looked after while it grows.
    pub care: u8,
    /// How many units are sown (1 or more).
    pub seed: u32,
    /// The fewest and most a harvest gives, before care and soil.
    pub gives: (u32, u32),
    /// Its family on the wheel of rotation.
    pub family: String,
    /// The seasons it grows well in.
    pub seasons: Vec<Season>,
    /// Whether it is planted in a garden bed, and stays.
    pub garden: bool,
    /// The tool that harvests it.
    pub tool: Option<ToolKind>,
    /// What it gives.
    pub item: ItemId,
    /// What is sown.
    pub plant: ItemId,
    /// How it looks.
    pub form: String,
}

/// Builds `raw`; checks that a harvest gives back what was sown, that a field
/// crop has a family, and that both things stack.
pub fn resolve(raw: &RawCrop, at: &Origin, cx: &mut Cx) -> CropDef {
    let item = cx.item(at, raw.item.as_ref().unwrap_or(&raw.id));
    let plant = raw.plant.as_ref().map_or(item, |p| cx.item(at, p));
    let mut wrong = |near: &str, what: &str| {
        cx.error(at, Some(near), format!("crop `{}` {what}", raw.id));
    };
    if raw.seed == 0 || raw.grow.0.0 == 0 {
        wrong("seed", "needs a `seed` and a `grow` above 0");
    }
    if plant == item && raw.gives.0 <= raw.seed && !raw.garden {
        wrong("gives", "gives no more than is sown");
    }
    if raw.family.is_empty() && !raw.garden {
        wrong("family", "grows in a field: give it a `family`");
    }
    CropDef {
        id: raw.id.clone(),
        level: raw.level.0,
        grow: raw.grow.0.clamp_u32().max(1),
        care: raw.care,
        seed: raw.seed.max(1),
        gives: cx.range(at, "gives", raw.gives),
        family: raw.family.clone(),
        seasons: if raw.seasons.is_empty() {
            Season::ALL.to_vec()
        } else {
            raw.seasons.clone()
        },
        garden: raw.garden,
        tool: cx.opt(at, raw.tool.as_ref(), Cx::tool_kind),
        item,
        plant,
        form: raw.form.clone(),
    }
}
