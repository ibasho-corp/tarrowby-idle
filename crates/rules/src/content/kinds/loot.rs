//! Loot tables.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::ItemId;
use crate::units::{Dec, Ql};

fn one() -> u32 {
    1
}

fn one_one() -> (u32, u32) {
    (1, 1)
}

/// A loot row as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawLootRow {
    /// The item.
    pub item: String,
    /// How often it is drawn against the others (1 if not written).
    #[serde(default = "one")]
    pub weight: u32,
    /// The fewest and most given ((1, 1) if not written).
    #[serde(default = "one_one")]
    pub count: (u32, u32),
    /// Its lowest and highest quality.
    #[serde(default)]
    pub ql: Option<(Dec<Ql>, Dec<Ql>)>,
}

/// One row of a loot table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootRow {
    /// The item.
    pub item: ItemId,
    /// How often it is drawn against the others.
    pub weight: u32,
    /// The fewest and most given.
    pub count: (u32, u32),
    /// Its lowest and highest quality.
    pub ql: Option<(Ql, Ql)>,
}

/// A loot table as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawLoot {
    /// Its id (a template's, with `{m}`, before expansion).
    pub id: String,
    /// The materials a template row is written over.
    #[serde(default)]
    pub over: Vec<String>,
    /// How many draws it makes (1 if not written).
    #[serde(default)]
    pub rolls: Option<u8>,
    /// The weight of drawing nothing.
    #[serde(default)]
    pub nothing: u32,
    /// The rows drawn from.
    #[serde(default)]
    pub entries: Vec<RawLootRow>,
    /// The rows always given.
    #[serde(default)]
    pub always: Vec<RawLootRow>,
}

/// A loot table, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootDef {
    /// Its id.
    pub id: String,
    /// How many draws it makes.
    pub rolls: u8,
    /// The weight of drawing nothing.
    pub nothing: u32,
    /// The rows drawn from.
    pub entries: Vec<LootRow>,
    /// The rows always given.
    pub always: Vec<LootRow>,
}

fn rows(raw: &[RawLootRow], at: &Origin, cx: &mut Cx) -> Vec<LootRow> {
    raw.iter()
        .map(|r| LootRow {
            item: cx.item(at, &r.item),
            weight: r.weight,
            count: cx.range(at, "count", r.count),
            ql: r.ql.map(|(lo, hi)| cx.range(at, "ql", (lo.0, hi.0))),
        })
        .collect()
}

/// Builds `raw`; a table whose draws can give nothing at all is a problem.
pub fn resolve(raw: &RawLoot, at: &Origin, cx: &mut Cx) -> LootDef {
    let entries = rows(&raw.entries, at, cx);
    let total = entries
        .iter()
        .fold(u64::from(raw.nothing), |sum, r| sum + u64::from(r.weight));
    if !entries.is_empty() && total == 0 {
        cx.error(at, None, format!("loot `{}`: every weight is 0", raw.id));
    }
    LootDef {
        id: raw.id.clone(),
        rolls: raw.rolls.unwrap_or(1),
        nothing: raw.nothing,
        entries,
        always: rows(&raw.always, at, cx),
    }
}
