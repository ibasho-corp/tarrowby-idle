//! Shops and their offers.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use super::action::{RawReq, Req};
use crate::content::cx::{Cx, Origin};
use crate::ids::ItemId;
use crate::units::{Coins, Dec, Mult, Ql};

/// What an offer gives, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawGive {
    /// An item at a quality.
    Item {
        /// The item.
        item: String,
        /// Its quality.
        ql: Dec<Ql>,
    },
    /// More bank slots.
    BankSlots(u16),
    /// An upgrade, by its id.
    Upgrade(String),
}

/// What an offer gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Give {
    /// An item at a quality.
    Item {
        /// The item.
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
    /// More bank slots.
    BankSlots(u16),
    /// An upgrade, by its id.
    Upgrade(String),
}

/// An offer as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawOffer {
    /// What it gives.
    pub give: RawGive,
    /// Its first price.
    pub price: Dec<Coins>,
    /// What each purchase multiplies the price by (the same if not written).
    #[serde(default)]
    pub growth: Option<Dec<Mult>>,
    /// How many times it can be bought.
    #[serde(default)]
    pub limit: Option<u16>,
    /// What buying it needs.
    #[serde(default)]
    pub requires: Vec<RawReq>,
}

/// One offer of a shop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// What it gives.
    pub give: Give,
    /// Its first price.
    pub price: Coins,
    /// What each purchase multiplies the price by.
    pub growth: Mult,
    /// How many times it can be bought.
    pub limit: Option<u16>,
    /// What buying it needs.
    pub requires: Vec<Req>,
}

/// A shop as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawShop {
    /// Its id.
    pub id: String,
    /// Its place among the shops (smaller first, then by id).
    #[serde(default)]
    pub sort: u16,
    /// Its offers.
    pub offers: Vec<RawOffer>,
}

/// A shop, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopDef {
    /// Its id.
    pub id: String,
    /// Its place among the shops.
    pub sort: u16,
    /// Its offers.
    pub offers: Vec<Offer>,
}

/// Builds `raw`.
pub fn resolve(raw: &RawShop, at: &Origin, cx: &mut Cx) -> ShopDef {
    let offers = raw
        .offers
        .iter()
        .map(|o| Offer {
            give: match &o.give {
                RawGive::Item { item, ql } => Give::Item {
                    item: cx.item(at, item),
                    ql: ql.0,
                },
                RawGive::BankSlots(n) => Give::BankSlots(*n),
                RawGive::Upgrade(u) => Give::Upgrade(u.clone()),
            },
            price: o.price.0,
            growth: Cx::or(o.growth.as_ref(), Mult::ONE),
            limit: o.limit,
            requires: cx.reqs(at, &o.requires),
        })
        .collect();
    ShopDef {
        id: raw.id.clone(),
        sort: raw.sort,
        offers,
    }
}
