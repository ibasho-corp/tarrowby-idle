//! Shops and their offers.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use super::action::{RawReq, Req};
use crate::content::cx::{Cx, Origin};
use crate::ids::{ItemId, SkillId};
use crate::units::{Dec, Mult, Pts, Ql, Worth};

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
    /// A lesson in a skill ([`crate::lessons`]). No content writes one: a shop's
    /// `lessons` makes them.
    Lesson(SkillId),
}

/// An offer as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawOffer {
    /// What it gives.
    pub give: RawGive,
    /// Its first price.
    pub price: Dec<Worth>,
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
    /// Its first price; of an item the price of one.
    pub price: Worth,
    /// How many of an item one purchase gives ([`crate::shop::packs`]): as many as
    /// come to whole copper. One of all else.
    pub pack: u32,
    /// What each purchase multiplies the price by.
    pub growth: Mult,
    /// How many times it can be bought.
    pub limit: Option<u16>,
    /// What buying it needs.
    pub requires: Vec<Req>,
}

/// The lessons a shop teaches, one ladder for every skill, as content writes
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawLessons {
    /// The first one's price.
    pub price: Dec<Worth>,
    /// What each multiplies the next one's price by.
    pub growth: Dec<Mult>,
    /// How many there are of a skill.
    pub most: u16,
    /// The level a skill asks for first.
    pub level: Dec<Pts>,
    /// The share each adds to the skill gained.
    pub gain: Dec<Mult>,
}

/// The lessons a shop teaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LessonsDef {
    /// The first one's price.
    pub price: Worth,
    /// What each multiplies the next one's price by.
    pub growth: Mult,
    /// How many there are of a skill.
    pub most: u16,
    /// The level a skill asks for first.
    pub level: Pts,
    /// The share each adds to the skill gained.
    pub gain: Mult,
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
    #[serde(default)]
    pub offers: Vec<RawOffer>,
    /// The lessons it teaches in place of them: one shop's at most.
    #[serde(default)]
    pub lessons: Option<RawLessons>,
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
    /// The lessons it teaches, which [`crate::lessons`] makes its offers of.
    pub lessons: Option<LessonsDef>,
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
            pack: 1,
            growth: Cx::or(o.growth.as_ref(), Mult::ONE),
            limit: o.limit,
            requires: cx.reqs(at, &o.requires),
        })
        .collect();
    ShopDef {
        id: raw.id.clone(),
        sort: raw.sort,
        offers,
        lessons: raw.lessons.as_ref().map(|l| LessonsDef {
            price: l.price.0,
            growth: l.growth.0,
            most: l.most,
            level: l.level.0,
            gain: l.gain.0,
        }),
    }
}
