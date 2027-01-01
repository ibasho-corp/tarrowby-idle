//! What an item sells for, as a table: by its quality, one at a time, ten at
//! once or in bundles. The sums are the bank's own (`rules::trade`).

use std::collections::BTreeSet;

use rules::ids::ItemId;
use rules::rarity::sure;
use rules::state::{Lot, Rarity};
use rules::trade::{Goods, cheap};
use rules::units::{Mult, Ql};
use rules::{Sim, bank_cmd, mods};
use serde::Serialize;

use crate::fmt::Fmt;
use crate::pages::bundles::many;
use crate::text::Text;

/// The qualities the table has a row for, beside the player's own.
const STEPS: [u32; 5] = [20, 40, 60, 80, 100];
/// The most rows there is room for: two for each step.
const MOST: usize = 2 * STEPS.len();
/// How many are sold at once where that pays more.
const AT_ONCE: u64 = 10;

/// A price: the skin paints the coin of `copper` beside it, as in the bank
/// (`Fact::coins`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PriceView {
    /// The price in words (`16c`).
    pub words: String,
    /// The same in copper.
    pub copper: u64,
}

/// A row of the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PriceRow {
    /// The quality.
    pub quality: String,
    /// How it is sold (`Bundle of 8`).
    pub method: String,
    /// What that pays.
    pub pays: PriceView,
    /// Whether it is of the best quality the player has.
    pub yours: bool,
    /// The quality, raw.
    pub ql: u32,
    /// How many are sold.
    pub count: u64,
    /// Whether they go in a bundle.
    pub bundle: bool,
}

/// What an item sells for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SellsView {
    /// The heading.
    pub title: String,
    /// What there is to say in place of the table; empty where it has rows.
    pub none: String,
    /// The headings of the columns.
    pub heads: [String; 3],
    /// What marks the rows of the player's own quality.
    pub yours: String,
    /// The rows, the worst quality first.
    pub rows: Vec<PriceRow>,
    /// The heading of the bundle size and the size at the player's own quality,
    /// where that sells in bundles; with none of it, from the least to the most.
    pub bundle: Option<(String, String)>,
}

/// The best quality of `item` the player has.
pub fn best(sim: &Sim, item: ItemId) -> Option<Ql> {
    let bank = &sim.world.bank;
    let stacks = bank.stacks_of(item).map(|(_, stack)| stack.ql());
    let singles = bank.instances.of(item);
    let bundles = bank.bundles.iter().filter(|(key, _)| key.item == item);
    let piles = bundles.flat_map(|(_, piles)| piles);
    let piles = piles.flat_map(|pile| pile.first(1)).map(|lot| lot.ql());
    stacks
        .chain(singles.map(|(_, held)| held.ql))
        .chain(piles)
        .max()
}

/// `count` of `item` of quality `ql`.
fn lot((count, ql): (u64, Ql)) -> [Lot; 1] {
    let ql_sum = u64::from(ql.0) * count;
    [Lot { count, ql_sum }]
}

/// `item` as the bank sells it: a sure material always lies there as a Rare unit.
fn kind(sim: &Sim, item: ItemId) -> (ItemId, Rarity) {
    (item, sure::lies_as(&sim.content, item, Rarity::Common))
}

/// How many of `item` of quality `ql` go in a bundle: no bonus to prices
/// changes it, as in the bank (`rules::bundle::offer`).
fn size(sim: &Sim, item: ItemId, ql: Ql) -> Option<u64> {
    let kind = kind(sim, item);
    Goods::new(&sim.content, kind, Mult::ONE, lot((1, ql))).bundle()
}

/// What `units` of `item` pay, sold at once, with `better` prices.
fn pays(sim: &Sim, item: ItemId, better: Mult, units: (u64, Ql)) -> u64 {
    let kind = kind(sim, item);
    Goods::new(&sim.content, kind, better, lot(units)).pays().0
}

/// The table of `item`.
pub fn sells(sim: &Sim, item: ItemId, text: &Text<'_>, fmt: &Fmt) -> SellsView {
    let mut view = SellsView {
        title: text.get("almanac.sells_for"),
        heads: [
            text.get("almanac.quality"),
            text.get("almanac.sale_method"),
            text.get("almanac.pays"),
        ],
        yours: text.get("almanac.yours"),
        ..SellsView::default()
    };
    let better = mods::prices(&sim.content, &sim.world);
    let own = best(sim, item);
    let steps = STEPS.map(|points| Ql(points * Ql::SCALE));
    let all: BTreeSet<Ql> = steps.into_iter().chain(own).collect();
    let kind = kind(sim, item);
    // A sure material is found one at a time, and told of so.
    let alone = sure::is_sure(&sim.content, item);
    if bank_cmd::sold(&sim.content, item) {
        for ql in all {
            let yours = own == Some(ql);
            // A step is whole; the player's own is said as the bank does.
            let quality = if yours {
                fmt.ql(ql.0)
            } else {
                (ql.0 / Ql::SCALE).to_string()
            };
            let mut row = |count: u64, bundle: bool| {
                let copper = pays(sim, item, better, (count, ql));
                let n = many(fmt, count);
                let method = match (bundle, count) {
                    (true, _) => text.ctx().text_with("almanac.bundle_of", &[("n", &n)]),
                    (false, 1) => text.get("almanac.single"),
                    (false, _) => text.ctx().text_with("almanac.at_once", &[("n", &n)]),
                };
                if copper > 0 {
                    view.rows.push(PriceRow {
                        quality: quality.clone(),
                        method,
                        pays: PriceView {
                            words: fmt.coins(copper),
                            copper,
                        },
                        yours,
                        ql: ql.0,
                        count,
                        bundle,
                    });
                }
                copper
            };
            if cheap(&sim.content, kind, ql) {
                if let Some(size) = size(sim, item, ql) {
                    row(size, true);
                }
                continue;
            }
            let one = row(1, false);
            if !alone && pays(sim, item, better, (AT_ONCE, ql)) > one * AT_ONCE {
                row(AT_ONCE, false);
            }
        }
    }
    if let Some(own) = own.filter(|_| view.rows.len() > MOST) {
        // The player's own quality stands in place of the step nearest it.
        let others = steps.iter().filter(|step| **step != own);
        let near = others.min_by_key(|step| step.0.abs_diff(own.0));
        view.rows.retain(|r| near.is_none_or(|near| r.ql != near.0));
    }
    if view.rows.is_empty() {
        view.none = text.get("almanac.not_sold");
    }
    // With one held only theirs count: one that sells by itself has no bundle.
    let of = view.rows.iter().filter(|r| r.yours || own.is_none());
    let sizes = of.filter(|r| r.bundle).map(|r| r.count);
    let span = sizes.clone().min().zip(sizes.max());
    view.bundle = span.map(|(least, most)| {
        let words = if least == most {
            many(fmt, most)
        } else {
            let of = [
                ("least", &many(fmt, least) as _),
                ("most", &many(fmt, most) as _),
            ];
            text.ctx().text_with("bundle.sizes", &of)
        };
        (text.get("almanac.bundle_size"), words)
    });
    view
}
