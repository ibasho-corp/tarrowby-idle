//! Treasure caskets and the trails they start (`crate::caskets`, ticket 0388).

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::{ActionId, CasketId, LootId, SkillId};
use crate::units::{Chance, Coins, Dec, Mult, Pts, Steps};

/// A casket as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawCasket {
    /// Its id: its name is the text `casket.<id>`.
    pub id: String,
    /// Its icon.
    pub icon: String,
    /// The skill whose gathering turns it up, and from what level of the
    /// work: the best casket the work reaches. None: only a trail ends at it.
    #[serde(default)]
    pub from: Option<(String, Dec<Pts>)>,
    /// How much work brings one, on average.
    pub every: Dec<Steps>,
    /// The least and the most money in it.
    pub coins: (Dec<Coins>, Dec<Coins>),
    /// What else is in it.
    pub loot: String,
    /// The chance of one roll of a table of its own: what is found only in it.
    #[serde(default)]
    pub only: Option<(Dec<Chance>, String)>,
    /// The chance that it holds a piece of a map.
    #[serde(default)]
    pub map: Option<Dec<Chance>>,
    /// The least and the most steps of its trail, the last one a dig.
    #[serde(default)]
    pub steps: (u8, u8),
    /// The casket its trail ends at.
    #[serde(default)]
    pub ends: Option<String>,
}

/// A casket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CasketDef {
    /// Its id.
    pub id: String,
    /// Its icon.
    pub icon: String,
    /// The skill whose gathering turns it up, and from what level.
    pub from: Option<(SkillId, Pts)>,
    /// How much work brings one, on average, in steps (1 or more).
    pub every: u64,
    /// The least and the most money in it.
    pub coins: (Coins, Coins),
    /// What else is in it.
    pub loot: LootId,
    /// The chance of one roll of a table of its own: what is found only in it.
    pub only: Option<(Chance, LootId)>,
    /// The chance that it holds a piece of a map.
    pub map: Chance,
    /// The least and the most steps of its trail.
    pub steps: (u8, u8),
    /// The casket its trail ends at.
    pub ends: Option<CasketId>,
}

/// Built from `raw`.
pub fn resolve(raw: &RawCasket, at: &Origin, cx: &mut Cx) -> CasketDef {
    let map = raw.map.map_or(Chance::ZERO, |c| c.0);
    let trail = map > Chance::ZERO;
    if trail != raw.ends.is_some() || (trail && raw.steps.0 < 1) {
        cx.error(
            at,
            Some("map"),
            format!(
                "casket `{}`: one with a `map` has `steps` from 1 and what the trail `ends` at",
                raw.id
            ),
        );
    }
    CasketDef {
        id: raw.id.clone(),
        icon: raw.icon.clone(),
        from: raw
            .from
            .as_ref()
            .map(|(skill, level)| (cx.skill(at, skill), level.0)),
        every: raw.every.0.0.max(1),
        coins: cx.range(at, "coins", (raw.coins.0.0, raw.coins.1.0)),
        loot: cx.loot(at, &raw.loot),
        only: raw
            .only
            .as_ref()
            .map(|(c, table)| (c.0, cx.loot(at, table))),
        map,
        steps: cx.range(at, "steps", raw.steps),
        ends: cx.opt(at, raw.ends.as_ref(), Cx::casket),
    }
}

/// A vein as an ore's action writes it:
/// `vein: (of: "mine_rock", ease: "80%", size: ("50", "70"))`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawVein {
    /// The rock face it is uncovered at.
    pub of: String,
    /// How easily it is found, as a share of the face's chance.
    pub ease: Dec<Mult>,
    /// The least and the most ore in the first one, as text, so that a
    /// material can fill them in.
    pub size: (String, String),
}

/// `raw`, written at `at`, built.
pub fn resolve_vein(raw: &RawVein, at: &Origin, cx: &mut Cx) -> VeinDef {
    let mut ore = |text: &str| {
        text.parse::<u32>().unwrap_or_else(|_| {
            let message = format!("a vein's `size`: `{text}` is no whole number");
            cx.error(at, Some("size"), message);
            1
        })
    };
    let size = (ore(&raw.size.0), ore(&raw.size.1));
    VeinDef {
        of: cx.action(at, &raw.of),
        ease: raw.ease.0.0 / (Mult::SCALE / 100),
        size: cx.range(at, "size", size),
    }
}

/// A vein.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VeinDef {
    /// The rock face it is uncovered at.
    pub of: ActionId,
    /// How easily it is found, in percent.
    pub ease: u32,
    /// The least and the most ore in the first one.
    pub size: (u32, u32),
}
