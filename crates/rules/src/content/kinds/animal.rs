//! Animal species and the traits animals are born with: the ranch's pens
//! and its den of tamed beasts. Declared by ticket 0201; filled by ticket
//! 0355.

use serde::Deserialize;

use super::creature::DmgKind;
use crate::content::cx::{Cx, Origin};
use crate::ids::ItemId;
use crate::mods::{Modifier, Op, RawModifier, Target};
use crate::units::{Coins, Dec, Mult, Pts, Ql, Steps};

/// Which animals a trait is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Suits {
    /// Every animal of the pens.
    #[default]
    Pens,
    /// Those that give something.
    Givers,
    /// Those that go in harness.
    Harness,
    /// Tamed beasts.
    Beasts,
}

/// What an animal gives by itself, as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawProduct {
    /// The item.
    pub item: String,
    /// How long one unit takes.
    pub every: Dec<Steps>,
    /// Whether only females give it.
    #[serde(default)]
    pub female: bool,
}

/// How a beast fights beside the character, as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawBeast {
    /// The time between two strikes.
    pub every: Dec<Steps>,
    /// The least and the most wounds of a strike.
    pub damage: (Dec<Ql>, Dec<Ql>),
    /// The kind of blow.
    pub kind: DmgKind,
    /// The effective skill it strikes with above its tamer's and its own.
    #[serde(default)]
    pub edge: Option<Dec<Pts>>,
}

/// What owning each coat of a kind gives for good, as a content file writes
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum RawSet {
    /// This much more of what the kind does: of all it gives, or for a beast
    /// harder blows.
    More(Dec<Mult>),
    /// These modifiers, for a kind that gives nothing by itself.
    Mods(Vec<RawModifier>),
}

/// An animal species as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSpecies {
    /// Its id.
    pub id: String,
    /// Its place in lists (smaller first).
    pub sort: u16,
    /// The skill level it is kept (or tamed) from: what the shop of an empty
    /// pen asks of Ranching.
    pub level: Dec<Pts>,
    /// What a female and a male cost (0 for a beast).
    #[serde(default)]
    pub price: Option<(Dec<Coins>, Dec<Coins>)>,
    /// Whether it can be bought.
    #[serde(default)]
    pub sold: bool,
    /// The trust that brings a wild one home (0: none comes).
    #[serde(default)]
    pub trust: u32,
    /// How long it carries its young.
    #[serde(default)]
    pub carries: Option<Dec<Steps>>,
    /// How long its young take to grow up.
    #[serde(default)]
    pub grows: Option<Dec<Steps>>,
    /// The fewest and most young at a birth.
    #[serde(default)]
    pub young: Option<(u8, u8)>,
    /// Whether its young hatch from eggs.
    #[serde(default)]
    pub hatches: bool,
    /// The share of its price a sale brings, where it isn't the tuning's.
    #[serde(default)]
    pub sale: Option<Dec<Mult>>,
    /// What it eats, in twelfths of an appetite: 0 for one that is never fed.
    #[serde(default)]
    pub eats: u8,
    /// What it gives by itself.
    #[serde(default)]
    pub gives: Vec<RawProduct>,
    /// Whether a grown one can go in harness.
    #[serde(default)]
    pub pulls: bool,
    /// How it fights: a beast of the den, never in a pen.
    #[serde(default)]
    pub beast: Option<RawBeast>,
    /// What owning each of its coats gives.
    #[serde(default)]
    pub set: Option<RawSet>,
}

/// What an animal gives by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    /// The item.
    pub item: ItemId,
    /// The steps one unit takes (at least 1).
    pub every: u32,
    /// Whether only females give it.
    pub female: bool,
}

/// How a beast fights beside the character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeastDef {
    /// The steps between two strikes (at least 1).
    pub every: u32,
    /// The least and the most wounds of a strike.
    pub damage: (Ql, Ql),
    /// The kind of blow.
    pub kind: DmgKind,
    /// The effective skill it strikes with above its tamer's and its own.
    pub edge: Pts,
}

/// An animal species, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeciesDef {
    /// Its id.
    pub id: String,
    /// Its place in lists.
    pub sort: u16,
    /// The skill level it is kept (or tamed) from.
    pub level: Pts,
    /// What a female and a male cost.
    pub price: (Coins, Coins),
    /// Whether it can be bought.
    pub sold: bool,
    /// The trust that brings a wild one home (0: none comes).
    pub trust: u32,
    /// The steps it carries its young.
    pub carries: u32,
    /// The steps its young take to grow up.
    pub grows: u32,
    /// The fewest and most young at a birth.
    pub young: (u8, u8),
    /// Whether its young hatch from eggs.
    pub hatches: bool,
    /// The share of its price a sale brings, where it isn't the tuning's.
    pub sale: Option<Mult>,
    /// What it eats, in twelfths of an appetite.
    pub eats: u8,
    /// What it gives by itself (at most [`MOST_PRODUCTS`]).
    pub gives: Vec<Product>,
    /// Whether a grown one can go in harness.
    pub pulls: bool,
    /// How it fights, for a beast of the den.
    pub beast: Option<BeastDef>,
    /// What owning each of its coats gives.
    pub set: Vec<Modifier>,
}

/// The most things one kind of animal gives.
pub const MOST_PRODUCTS: usize = 2;
/// The coats a kind comes in, plainest first.
pub const COATS: u8 = 4;

/// Builds `raw`: at most two products, and what lives in a pen carries and
/// grows for some time.
pub fn resolve(raw: &RawSpecies, at: &Origin, cx: &mut Cx) -> SpeciesDef {
    let mut wrong = |message: &str| {
        cx.error(at, None, format!("species `{}` {message}", raw.id));
    };
    if raw.gives.len() > MOST_PRODUCTS {
        wrong("gives more than two things");
    }
    let bred = raw.carries.is_some() && raw.grows.is_some() && raw.young.is_some();
    if raw.beast.is_none() && !bred {
        wrong("lives in a pen: give it `carries`, `grows` and `young`");
    }
    if raw.beast.is_some() && (bred || raw.sold || !raw.gives.is_empty()) {
        wrong("is a beast of the den: it is not sold, bred or milked");
    }
    if matches!(raw.set, Some(RawSet::More(_))) && raw.beast.is_none() && raw.gives.is_empty() {
        wrong("gives nothing its set could give more of: write the set as `Mods`");
    }
    let steps = |d: Option<&Dec<Steps>>| d.map_or(0, |d| d.0.clamp_u32());
    let price = raw.price.as_ref();
    let own = cx.species(at, &raw.id);
    let set = match &raw.set {
        None => Vec::new(),
        Some(RawSet::More(more)) => vec![Modifier {
            target: if raw.beast.is_some() {
                Target::Strikes(own)
            } else {
                Target::Gives(own)
            },
            op: Op::Pct(i32::try_from(more.0.0).unwrap_or(i32::MAX)),
        }],
        Some(RawSet::Mods(mods)) => cx.mods(at, mods),
    };
    SpeciesDef {
        id: raw.id.clone(),
        sort: raw.sort,
        level: raw.level.0,
        price: price.map_or((Coins(0), Coins(0)), |p| (p.0.0, p.1.0)),
        sold: raw.sold,
        trust: raw.trust,
        carries: steps(raw.carries.as_ref()),
        grows: steps(raw.grows.as_ref()),
        young: cx.range(at, "young", raw.young.unwrap_or((0, 0))),
        hatches: raw.hatches,
        sale: raw.sale.as_ref().map(|s| s.0),
        eats: raw.eats,
        gives: raw
            .gives
            .iter()
            .map(|p| Product {
                item: cx.item(at, &p.item),
                every: p.every.0.clamp_u32().max(1),
                female: p.female,
            })
            .collect(),
        pulls: raw.pulls,
        beast: raw.beast.as_ref().map(|b| BeastDef {
            every: b.every.0.clamp_u32().max(1),
            damage: cx.range(at, "damage", (b.damage.0.0, b.damage.1.0)),
            kind: b.kind,
            edge: Cx::or(b.edge.as_ref(), Pts::ZERO),
        }),
        set,
    }
}

/// A trait an animal may be born with, as a content file writes it. Shares
/// are whole percents.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RawTrait {
    /// Its id.
    pub id: String,
    /// Its place: an animal with more traits than places keeps the first.
    pub sort: u16,
    /// How likely it is to come, against the others.
    pub weight: u32,
    /// Which animals it is for.
    pub suits: Suits,
    /// Whether it is one to breed out.
    pub fault: bool,
    /// More (or less) of what it gives.
    pub gives: i32,
    /// Points on the best quality of what it gives.
    pub fine: u8,
    /// How much more its stores hold.
    pub holds: i32,
    /// More (or less) feed eaten.
    pub eats: i32,
    /// How much faster (or slower) its condition falls.
    pub falls: i32,
    /// How much longer (or shorter) it takes to grow up.
    pub grows: i32,
    /// The chance of one more young at a birth.
    pub twins: u8,
    /// Tenths of a percent more speed in harness.
    pub pulls: u16,
    /// Harder strikes.
    pub strikes: i32,
    /// A faster bond.
    pub bonds: i32,
}

/// A trait, built.
pub type TraitDef = RawTrait;

/// Builds `raw`: no share takes away all of a thing.
pub fn resolve_trait(raw: &RawTrait, at: &Origin, cx: &mut Cx) -> TraitDef {
    let shares = [
        raw.gives,
        raw.holds,
        raw.eats,
        raw.falls,
        raw.grows,
        raw.strikes,
        raw.bonds,
    ];
    if shares.iter().any(|s| !(-90..=900).contains(s)) {
        let message = format!("trait `{}` has a share under -90 or over 900", raw.id);
        cx.error(at, None, message);
    }
    raw.clone()
}
