//! The ranch (ticket 0355): pens of animals, each one somebody, and a den
//! of tamed beasts.
//!
//! An animal gives by itself while the character does anything else, live
//! or away. Nothing of that is a clock: a pen keeps the moment it was last
//! settled, its trough and each animal's stores as they were then, and what
//! they are now is worked out from `World.now` ([`herd`]), so any slicing of
//! time gives the same world. The clocks here are few: the next birth, a
//! tamed animal coming home ([`breed`]), and the strike of the beast beside
//! the character ([`beside`]).
//!
//! No animal starves, falls ill, ages, runs off or dies. An empty trough ends
//! the bonus of feed and nothing else; a birth with no room waits. An animal
//! leaves only when the player lets it go, and one that is kept can't.
//!
//! | File | Holds |
//! |---|---|
//! | [`herd`] | stores, feed, condition: what an animal is and has now |
//! | [`breed`] | pairs, births, buying's and taming's draws |
//! | [`work`] | what an action needs of the herd and gives it, the rounds |
//! | [`coats`] | what a rare coat is worth, and what a whole set gives |
//! | [`beside`] | the beast's strikes and its bond, the harness |
//! | [`bot`] | what a bot does here |

pub mod beside;
pub mod bot;
pub mod breed;
pub mod coats;
pub mod herd;
mod save;
pub mod work;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;
use shuyi_core::timer::Countdown;

pub use save::RanchDto;
pub(crate) use save::adopt;

use crate::allow::{self, Taker};
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::animal::SpeciesDef;
use crate::event::{Event, Sink};
use crate::ids::{ActionId, AnimalId, ItemId, SkillId, SpeciesId, TagId, TraitId};
use crate::mods::{Modifier, RawModifier};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Pick, StackKey, World, is_default};
use crate::time::Hooks;
use crate::units::{Coins, Curve, Dec, Mult, Pts, Steps, Worth};

/// Where a tamed beast lives: the den, no pen.
pub const DEN: u8 = u8::MAX;
/// How much a purchase raises the price of the next of its kind.
const DEARER: Mult = Mult(11_000);
/// The most a kind's price rises to.
const DEAREST: Mult = Mult(30_000);

/// The text key of a refusal: no pen is left to build.
pub const REFUSED_NO_MORE_PENS: &str = "refused.no_more_pens";
/// The pen is as wide as they get.
pub const REFUSED_WIDE: &str = "refused.pen_wide";
/// The pen is full, or holds another kind.
pub const REFUSED_NO_PLACE: &str = "refused.no_place";
/// It isn't sold.
pub const REFUSED_NOT_SOLD: &str = "refused.nobody_sells";
/// It is kept, carrying, in harness or beside the character.
pub const REFUSED_STAYS: &str = "refused.animal_stays";
/// Every trough is full.
pub const REFUSED_FED: &str = "refused.fed";
/// The two can't be paired.
pub const REFUSED_NO_PAIR: &str = "refused.no_pair";
/// It can't go in harness, or along.
pub const REFUSED_NOT_THAT_ONE: &str = "refused.not_that_animal";

/// What the player asks of the ranch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RanchCmd {
    /// Builds the next pen.
    BuildPen,
    /// Makes a pen wider.
    Widen {
        /// The pen.
        pen: u8,
    },
    /// Buys an animal into a pen.
    Buy {
        /// The pen.
        pen: u8,
        /// The kind.
        species: SpeciesId,
        /// Whether it is a female.
        female: bool,
    },
    /// Sells an animal; a beast is let go for nothing.
    Sell {
        /// The animal.
        animal: AnimalId,
    },
    /// Moves an animal to another pen.
    Move {
        /// The animal.
        animal: AnimalId,
        /// Where to.
        pen: u8,
    },
    /// Marks an animal to be kept, or no longer.
    Keep {
        /// The animal.
        animal: AnimalId,
        /// Whether it is kept.
        on: bool,
    },
    /// Fills a trough, or all of them.
    Feed {
        /// The pen; every one if none is said.
        pen: Option<u8>,
    },
    /// Pairs two animals.
    Pair {
        /// The female.
        mother: AnimalId,
        /// The male.
        father: AnimalId,
    },
    /// Puts an animal in harness, or takes out the one that is.
    Harness {
        /// The animal; none to take it out.
        animal: Option<AnimalId>,
    },
    /// Takes a beast along to fights, or leaves it at home.
    Beside {
        /// The beast; none to leave it.
        animal: Option<AnimalId>,
    },
}

/// What happened on the ranch. What came in is a `Got`, as from any work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum RanchEvent {
    /// A pen was built.
    Built {
        /// The pen.
        pen: u8,
    },
    /// Two animals were paired.
    Paired {
        /// The female.
        mother: AnimalId,
    },
    /// An animal was born.
    Born {
        /// The animal.
        animal: AnimalId,
    },
    /// A tamed animal came home.
    Joined {
        /// The animal.
        animal: AnimalId,
    },
    /// A coat of a kind was owned for the first time.
    Coat {
        /// The kind.
        species: SpeciesId,
        /// The coat.
        coat: u8,
        /// Whether it was the last its set lacked.
        whole: bool,
    },
    /// The beast beside the character struck.
    Struck {
        /// Whether it hit.
        hit: bool,
        /// The wounds it dealt.
        damage: crate::units::Ql,
    },
}

/// A pen: what its animals eat from, and when it was last settled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pen {
    /// Whether it was made wider.
    pub wide: bool,
    /// The feed in its trough at `at` ([`herd::PER_HOUR`]).
    pub trough: u64,
    /// The moment (`World.now`) its trough and its animals' stores are of.
    pub at: u64,
}

/// Young on their way: the father's part was taken at the pairing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Litter {
    /// The moment they are born.
    pub due: u64,
    /// How many are still to come.
    pub young: u8,
    /// The father's genes.
    pub genes: [u8; 3],
    /// The father's coat.
    pub coat: u8,
    /// The father's traits.
    pub traits: Vec<TraitId>,
    /// How long they will take to grow up, before their own traits.
    pub grows: u32,
}

/// Yield, fineness and vigor: an animal's three numbers, 1 to 100.
pub const YIELD: usize = 0;
/// How good what it gives can be.
pub const FINENESS: usize = 1;
/// How soon its young are born and grown; for a beast, its strength.
pub const VIGOR: usize = 2;

/// An animal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Animal {
    /// Its kind.
    pub species: SpeciesId,
    /// Its pen, or [`DEN`].
    pub home: u8,
    /// Its name: a place in the content's list of them.
    pub name: u8,
    /// Whether it is a female.
    pub female: bool,
    /// Its coat, 0 the plainest.
    pub coat: u8,
    /// Its yield, fineness and vigor.
    pub genes: [u8; 3],
    /// Its traits, in the content's order.
    pub traits: Vec<TraitId>,
    /// The moment it is grown.
    pub grown: u64,
    /// Its condition ([`herd::POINT`] a point) and the moment that is of.
    pub condition: (u64, u64),
    /// What each product's store holds, as of its pen's `at`.
    pub stores: [u64; 2],
    /// The young it carries.
    pub carrying: Option<Litter>,
    /// Whether the player keeps it.
    pub keep: bool,
    /// Its strikes beside the character, in quarters of one.
    pub bond: u32,
}

impl Animal {
    /// A plain beast of the den with this vigor, new to the character.
    #[must_use]
    pub const fn beast(species: SpeciesId, vigor: u8) -> Animal {
        Animal {
            species,
            home: DEN,
            name: 0,
            female: true,
            coat: 0,
            genes: [0, 0, vigor],
            traits: Vec::new(),
            grown: 0,
            condition: (herd::FRESH, 0),
            stores: [0; 2],
            carrying: None,
            keep: false,
            bond: 0,
        }
    }
}

/// What was owned of a kind: the herd book's line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The coats, a bit each.
    pub coats: u8,
    /// The best of each gene.
    pub best: [u8; 3],
}

/// The ranch's part of the world. Each field is left out of the hash and the
/// save while it is empty, so a world without a ranch is as before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranch {
    /// The ranch's own luck, made at its first draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rng: Option<SimRng>,
    /// The pens, in the order they were built.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pens: Vec<Pen>,
    /// Every animal, the den's too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub animals: BTreeMap<AnimalId, Animal>,
    /// The next animal's number.
    #[serde(default, skip_serializing_if = "is_default")]
    pub next: u32,
    /// The trust won of each kind towards its next animal.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trust: BTreeMap<SpeciesId, u32>,
    /// How many of each kind were bought.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bought: BTreeMap<SpeciesId, u32>,
    /// The herd book.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub book: BTreeMap<SpeciesId, Seen>,
    /// The beast that goes along to fights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<AnimalId>,
    /// Its next strike: runs only while a foe stands.
    #[serde(default = "no_strike", skip_serializing_if = "is_no_strike")]
    pub strike: Countdown,
    /// The animal in harness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<AnimalId>,
}

fn no_strike() -> Countdown {
    Countdown::new(1)
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for one")]
fn is_no_strike(strike: &Countdown) -> bool {
    *strike == no_strike()
}

impl Default for Ranch {
    fn default() -> Ranch {
        Ranch {
            rng: None,
            pens: Vec::new(),
            animals: BTreeMap::new(),
            next: 0,
            trust: BTreeMap::new(),
            bought: BTreeMap::new(),
            book: BTreeMap::new(),
            beside: None,
            strike: no_strike(),
            harness: None,
        }
    }
}

/// What a pen asks, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPen {
    /// The Ranching level.
    pub level: Dec<Pts>,
    /// Planks.
    pub planks: u32,
    /// Nails.
    pub nails: u32,
    /// Shafts.
    pub shafts: u32,
}

/// The ranch's tuning, as content writes it (`tuning/ranch.ron`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawRanch {
    /// The skill of all of it.
    pub skill: String,
    /// The action of the rounds.
    pub rounds: String,
    /// What pens are built of: any planks, the nails, any shafts.
    pub built_of: (String, String, String),
    /// What each pen asks, in order.
    pub pens: Vec<RawPen>,
    /// The places of a pen, and of a wide one.
    pub places: (u8, u8),
    /// The places of the den: at the start, and one more at each level.
    pub den: (u8, Vec<Dec<Pts>>),
    /// What animals eat, plainest first, and how long a unit feeds one
    /// appetite.
    pub feeds: Vec<(String, Dec<Steps>)>,
    /// How long a full trough lasts.
    pub trough: Dec<Steps>,
    /// How long a store takes to fill, without feed.
    pub store: Dec<Steps>,
    /// How much an animal gives by its yield.
    pub gives: Curve<Pts, Mult>,
    /// The highest gene a newborn has, by Ranching.
    pub limit: Curve<Pts, Pts>,
    /// The Ranching levels of a second trait and each one after.
    pub traits: Vec<Dec<Pts>>,
    /// The weights of the coats, plainest first.
    pub coats: [u32; 4],
    /// What a sale is multiplied by for each coat.
    pub coat_prices: [Dec<Mult>; 4],
    /// The genes of an animal bought, of a wild one, and a wild one's vigor.
    pub genes: [(u8, u8); 3],
    /// How many names there are.
    pub names: u8,
    /// The names, by their places, that only a female has, and only a male; the
    /// others go to either.
    #[serde(default)]
    pub names_of: (Vec<u8>, Vec<u8>),
    /// The share of a grown animal's price a sale gives, by a gene sum of 50.
    pub sale: Dec<Mult>,
    /// What the sale of a well-bred animal is multiplied by, by Ranching.
    pub bred: Curve<Pts, Mult>,
    /// What a hundredth of a percent in harness is.
    pub harness: Vec<RawModifier>,
    /// A strike's Ranching gained per ten seconds.
    pub strike_gain: Dec<Pts>,
    /// The bond by strikes.
    pub bond: Curve<Pts, Pts>,
}

/// What a pen asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PenCost {
    /// The Ranching level.
    pub level: Pts,
    /// Planks.
    pub planks: u32,
    /// Nails.
    pub nails: u32,
    /// Shafts.
    pub shafts: u32,
}

/// The ranch's tuning, built. Its default is a content with no ranch: no pen
/// can be built, so nothing of it is ever read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RanchTuning {
    /// The skill of all of it.
    pub skill: SkillId,
    /// The action of the rounds.
    pub rounds: Option<ActionId>,
    /// What pens are built of: any planks, the nails, any shafts.
    pub built_of: Option<(TagId, ItemId, TagId)>,
    /// What each pen asks, in order.
    pub pens: Vec<PenCost>,
    /// The places of a pen, and of a wide one.
    pub places: (u8, u8),
    /// The places of the den, and the levels of one more.
    pub den: (u8, Vec<Pts>),
    /// What animals eat, plainest first, and the steps a unit feeds one
    /// appetite.
    pub feeds: Vec<(ItemId, u32)>,
    /// The steps a full trough lasts.
    pub trough: u32,
    /// The steps a store takes to fill, without feed.
    pub store: u32,
    /// How much an animal gives by its yield.
    pub gives: Curve<Pts, Mult>,
    /// The highest gene a newborn has, by Ranching.
    pub limit: Curve<Pts, Pts>,
    /// The Ranching levels of a second trait and each one after.
    pub traits: Vec<Pts>,
    /// The weights of the coats, plainest first.
    pub coats: [u32; 4],
    /// What a sale is multiplied by for each coat ([`coats::price`]).
    pub coat_prices: [Mult; 4],
    /// The genes of an animal bought, of a wild one, and a wild one's vigor.
    pub genes: [(u8, u8); 3],
    /// How many names there are.
    pub names: u8,
    /// The names, by their places, that only a female has, and only a male; the
    /// others go to either.
    pub names_of: (Vec<u8>, Vec<u8>),
    /// The share of a grown animal's price a sale gives, by a gene sum of 50.
    pub sale: Mult,
    /// What the sale of a well-bred animal is multiplied by, by Ranching
    /// ([`bred_price`]).
    pub bred: Curve<Pts, Mult>,
    /// What a hundredth of a percent in harness is.
    pub harness: Vec<Modifier>,
    /// A strike's Ranching gained per ten seconds.
    pub strike_gain: Pts,
    /// The bond by strikes.
    pub bond: Curve<Pts, Pts>,
}

impl RanchTuning {
    /// Whether the name at `place` is one, and fits a `female` or a male.
    #[must_use]
    pub fn name_fits(&self, place: u8, female: bool) -> bool {
        let (females, males) = &self.names_of;
        let others = if female { males } else { females };
        place < self.names && !others.contains(&place)
    }

    /// The names that fit a `female` or a male, by their places.
    pub fn names_for(&self, female: bool) -> impl Iterator<Item = u8> {
        (0..self.names).filter(move |&place| self.name_fits(place, female))
    }
}

/// Builds `raw`.
pub fn resolve_tuning(raw: &RawRanch, at: &Origin, cx: &mut Cx) -> RanchTuning {
    let (planks, nails, shafts) = &raw.built_of;
    let points = |all: &[Dec<Pts>]| all.iter().map(|p| p.0).collect::<Vec<_>>();
    if raw.pens.len() >= usize::from(DEN) {
        cx.error(at, Some("pens"), "too many pens");
    }
    if raw.places.0 == 0 || raw.places.0 > raw.places.1 {
        cx.error(at, Some("places"), "a wide pen holds more than a pen does");
    }
    let (females, males) = &raw.names_of;
    let mut own = females.iter().chain(males);
    if own.any(|&n| n >= raw.names) || females.iter().any(|n| males.contains(n)) {
        let why = "a name is one there is, and is a female's or a male's, not both";
        cx.error(at, Some("names_of"), why);
    }
    RanchTuning {
        skill: cx.skill(at, &raw.skill),
        rounds: Some(cx.action(at, &raw.rounds)),
        built_of: Some((cx.tag(at, planks), cx.item(at, nails), cx.tag(at, shafts))),
        pens: raw
            .pens
            .iter()
            .map(|p| PenCost {
                level: p.level.0,
                planks: p.planks,
                nails: p.nails,
                shafts: p.shafts,
            })
            .collect(),
        places: raw.places,
        den: (raw.den.0, points(&raw.den.1)),
        feeds: raw
            .feeds
            .iter()
            .map(|(item, lasts)| (cx.item(at, item), lasts.0.clamp_u32().max(1)))
            .collect(),
        trough: raw.trough.0.clamp_u32(),
        store: raw.store.0.clamp_u32(),
        gives: raw.gives.clone(),
        limit: raw.limit.clone(),
        traits: points(&raw.traits),
        coats: raw.coats,
        coat_prices: raw.coat_prices.map(|price| price.0),
        genes: raw.genes.map(|range| cx.range(at, "genes", range)),
        names: raw.names.max(1),
        names_of: raw.names_of.clone(),
        sale: raw.sale.0,
        bred: raw.bred.clone(),
        harness: cx.mods(at, &raw.harness),
        strike_gain: raw.strike_gain.0,
        bond: raw.bond.clone(),
    }
}

/// The kind of `animal`.
pub(crate) fn kind<'a>(content: &'a Content, animal: &Animal) -> &'a SpeciesDef {
    content.species.get(animal.species)
}

/// The animals of pen (or den) `home`, in the order they came.
pub fn of_home(world: &World, home: u8) -> impl Iterator<Item = (AnimalId, &Animal)> {
    let all = world.ranch.animals.iter();
    all.filter(move |(_, a)| a.home == home)
        .map(|(id, a)| (*id, a))
}

/// The kind pen `pen` holds: its first animal's; none while it is empty.
#[must_use]
pub fn holds(world: &World, pen: u8) -> Option<SpeciesId> {
    of_home(world, pen).next().map(|(_, a)| a.species)
}

/// The places of pen `pen`, or of the den.
#[must_use]
pub fn places(content: &Content, world: &World, home: u8) -> usize {
    let t = &content.tuning.ranch;
    if home == DEN {
        let skill = world.skill(t.skill);
        let more = t.den.1.iter().filter(|&&at| skill >= at).count();
        return usize::from(t.den.0) + more;
    }
    let pen = world.ranch.pens.get(usize::from(home));
    pen.map_or(0, |pen| {
        usize::from(if pen.wide { t.places.1 } else { t.places.0 })
    })
}

/// Whether one more `species` fits in `home`: a pen holds one kind, a beast
/// lives in the den alone.
#[must_use]
pub fn fits(content: &Content, world: &World, home: u8, species: SpeciesId) -> bool {
    let beast = content.species.get(species).beast.is_some();
    let own = home == DEN || holds(world, home).is_none_or(|s| s == species);
    beast == (home == DEN) && own && of_home(world, home).count() < places(content, world, home)
}

/// Every pen's number.
pub fn pens(world: &World) -> impl Iterator<Item = u8> + use<> {
    0..u8::try_from(world.ranch.pens.len()).unwrap_or(DEN)
}

/// Where one more `species` goes: `first`, if it fits there; another pen of
/// its kind; an empty one, if `empty` ones will do.
pub(crate) fn place_for(
    content: &Content,
    world: &World,
    species: SpeciesId,
    first: Option<u8>,
    empty: bool,
) -> Option<u8> {
    if content.species.get(species).beast.is_some() {
        return fits(content, world, DEN, species).then_some(DEN);
    }
    let fits = |home: &u8| fits(content, world, *home, species);
    let own = |home: &u8| holds(world, *home) == Some(species);
    let mut same = first.into_iter().chain(pens(world).filter(own));
    same.find(fits)
        .or_else(|| pens(world).filter(|_| empty).find(fits))
}

/// What the next pen asks; none when every pen is built.
#[must_use]
pub fn next_pen(content: &Content, world: &World) -> Option<PenCost> {
    let pens = &content.tuning.ranch.pens;
    pens.get(world.ranch.pens.len()).copied()
}

/// What `female` or male `species` costs now: a tenth more for each of its
/// kind bought before, up to three times its price.
#[must_use]
pub fn price(content: &Content, world: &World, species: SpeciesId, female: bool) -> Coins {
    let (f, m) = content.species.get(species).price;
    let base = if female { f } else { m };
    let bought = world.ranch.bought.get(&species).copied().unwrap_or(0);
    let mut dearer = Mult::ONE;
    for _ in 0..bought {
        dearer = dearer.then(DEARER).min(DEAREST);
        if dearer == DEAREST {
            break;
        }
    }
    rounded(Worth(dearer.apply(base.0)))
}

/// `worth` as a round price: to the nearest copper, and from a silver up to the next
/// five copper.
fn rounded(worth: Worth) -> Coins {
    let near = worth.copper_near();
    if near.0 < 100 {
        return near;
    }
    Coins(worth.copper_up().0.div_ceil(5) * 5)
}

/// How far over the best numbers of a bought animal the sum of an animal's own
/// has to be for all that Ranching adds to its price: an average of 50, where
/// the best bought has 35.
const WELL_BRED: u64 = 45;

/// What Ranching multiplies the sale of `animal` by: all of the tuning's for a
/// well-bred one, nothing for one with the numbers of a bought one, and a part
/// between. So no level makes it pay to buy an animal and sell it again.
#[must_use]
pub fn bred_price(content: &Content, world: &World, animal: &Animal) -> Mult {
    let t = &content.tuning.ranch;
    let sum: u64 = animal.genes.iter().map(|&g| u64::from(g)).sum();
    let bought = 3 * u64::from(t.genes[0].1);
    let over = sum.saturating_sub(bought).min(WELL_BRED);
    let most = t.bred.at(i64::from(world.skill(t.skill).0));
    let more = u64::from(most.0.saturating_sub(Mult::SCALE)) * over / WELL_BRED;
    Mult(Mult::SCALE.saturating_add(u32::try_from(more).unwrap_or(u32::MAX)))
}

/// What `animal` sells for, however many were sold before: a share of its
/// kind's price by its numbers and its coat, more by Ranching if it is well
/// bred ([`bred_price`]), half of it while it is young. A beast is let go for
/// nothing.
#[must_use]
pub fn sale(content: &Content, world: &World, animal: &Animal) -> Coins {
    let (f, m) = kind(content, animal).price;
    let base = if animal.female { f } else { m };
    let sum: u64 = animal.genes.iter().map(|&g| u64::from(g)).sum();
    let share = kind(content, animal).sale;
    let share = share.unwrap_or(content.tuning.ranch.sale);
    let coat = coats::price(content, animal.coat);
    let whole = coat.apply(share.apply(base.0 * (50 + sum)) / 100);
    let whole = bred_price(content, world, animal).apply(whole);
    let worth = Worth(if herd::is_grown(world, animal) {
        whole
    } else {
        whole / 2
    });
    worth.copper_near()
}

/// Whether `id` can be sold or let go: not one that is kept, carrying, in
/// harness or beside the character.
#[must_use]
pub fn can_go(world: &World, id: AnimalId) -> bool {
    let ranch = &world.ranch;
    let free = |a: &Animal| !a.keep && a.carrying.is_none();
    ranch.animals.get(&id).is_some_and(free)
        && ranch.harness != Some(id)
        && ranch.beside != Some(id)
}

/// How many units the bank could give of what `wanted` accepts, the locked
/// and the rare stacks aside; and those stacks, the plainest first.
fn stock(
    content: &Content,
    world: &World,
    wanted: impl Fn(ItemId) -> bool,
) -> (u64, Vec<StackKey>) {
    let held = world.bank.stacks.iter();
    let mut held: Vec<_> = held
        .filter(|(key, s)| key.is_plain() && !s.locked && s.count > 0 && wanted(key.item))
        .map(|(key, s)| ((content.items.get(key.item).value, s.ql(), *key), s.count))
        .collect();
    held.sort_unstable();
    let count = held.iter().map(|(_, n)| n).sum();
    (count, held.into_iter().map(|((.., key), _)| key).collect())
}

/// Takes `n` units out of `from`, in order, which hold them.
fn take(world: &mut World, from: &[StackKey], mut n: u64, sink: &mut dyn Sink) {
    for &key in from {
        let count = world.bank.count(key).min(n);
        if count == 0 {
            continue;
        }
        world.bank.take(key, count);
        sink.push(Event::Used { key, count });
        n -= count;
    }
}

/// The three things a pen is built of and how many of each the bank has.
#[must_use]
pub fn building(content: &Content, world: &World, cost: PenCost) -> [(ItemId, u64, u64); 3] {
    let Some((planks, nails, shafts)) = content.tuning.ranch.built_of else {
        return [(ItemId(0), 1, 0); 3];
    };
    let any = |tag: TagId| {
        let items = allow::fits(content, tag).iter();
        let first = items.min_by_key(|i| (content.items.get(**i).value, **i));
        let rule = allow::rule(content, world, Taker::Pen, tag);
        (
            first.copied().unwrap_or(ItemId(0)),
            stock(content, world, |item| rule.may(item)).0,
        )
    };
    let (p, held_p) = any(planks);
    let (s, held_s) = any(shafts);
    let held_n = stock(content, world, |i| i == nails).0;
    [
        (p, u64::from(cost.planks), held_p),
        (nails, u64::from(cost.nails), held_n),
        (s, u64::from(cost.shafts), held_s),
    ]
}

/// Takes what a pen is built of out of the bank, if it is all there.
fn build_of(sim: &mut Sim, cost: PenCost, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let Some((planks, nails, shafts)) = content.tuning.ranch.built_of else {
        return Err(Refusal::Unknown);
    };
    if sim.world.skill(content.tuning.ranch.skill) < cost.level {
        let req = crate::content::kinds::action::Req::Skill;
        return Err(Refusal::Locked(req(content.tuning.ranch.skill, cost.level)));
    }
    let world = &mut sim.world;
    let any = |tag: TagId, world: &World| {
        let rule = allow::rule(&content, world, Taker::Pen, tag);
        let of = stock(&content, world, |item| rule.may(item));
        (of, rule.lacking(&world.bank, Pick::Best))
    };
    let mut spend = |stock: (u64, Vec<StackKey>), n: u32, lacks: Refusal, world: &mut World| {
        if stock.0 < u64::from(n) {
            return Err(lacks);
        }
        take(world, &stock.1, n.into(), sink);
        Ok(())
    };
    let (of, lacks) = any(planks, world);
    spend(of, cost.planks, lacks, world)?;
    let of = stock(&content, world, |i| i == nails);
    spend(of, cost.nails, Refusal::NoInputs(nails), world)?;
    let (of, lacks) = any(shafts, world);
    spend(of, cost.shafts, lacks, world)
}

/// The pen `pen`, if it is built.
fn there(world: &World, pen: u8) -> Result<(), Refusal> {
    let built = usize::from(pen) < world.ranch.pens.len();
    if built { Ok(()) } else { Err(Refusal::Unknown) }
}

/// Applies `cmd`; then whatever waited for room and has it now comes home.
pub(crate) fn apply(sim: &mut Sim, cmd: &RanchCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        RanchCmd::BuildPen => {
            let cost = next_pen(&sim.content, &sim.world);
            let cost = cost.ok_or(Refusal::Rule(REFUSED_NO_MORE_PENS))?;
            build_of(sim, cost, sink)?;
            let pen = u8::try_from(sim.world.ranch.pens.len()).unwrap_or(DEN);
            sim.world.ranch.pens.push(Pen {
                at: sim.world.now.0,
                ..Pen::default()
            });
            sink.push(Event::Ranch(RanchEvent::Built { pen }));
        }
        RanchCmd::Widen { pen } => {
            there(&sim.world, pen)?;
            if sim.world.ranch.pens[usize::from(pen)].wide {
                return Err(Refusal::Rule(REFUSED_WIDE));
            }
            let cost = sim.content.tuning.ranch.pens.get(usize::from(pen)).copied();
            build_of(sim, cost.unwrap_or_default(), sink)?;
            sim.world.ranch.pens[usize::from(pen)].wide = true;
        }
        RanchCmd::Buy {
            pen,
            species,
            female,
        } => buy(sim, pen, species, female, sink)?,
        RanchCmd::Sell { animal } => sell(sim, animal, sink)?,
        RanchCmd::Move { animal, pen } => {
            there(&sim.world, pen)?;
            let a = animal_of(&sim.world, animal)?;
            let (from, species) = (a.home, a.species);
            if from == pen || !fits(&sim.content, &sim.world, pen, species) {
                return Err(Refusal::Rule(REFUSED_NO_PLACE));
            }
            herd::settle(&sim.content, &mut sim.world, from);
            herd::settle(&sim.content, &mut sim.world, pen);
            if let Some(a) = sim.world.ranch.animals.get_mut(&animal) {
                a.home = pen;
            }
        }
        RanchCmd::Keep { animal, on } => {
            animal_of(&sim.world, animal)?;
            if let Some(a) = sim.world.ranch.animals.get_mut(&animal) {
                a.keep = on;
            }
        }
        RanchCmd::Feed { pen } => feed(sim, pen, sink)?,
        RanchCmd::Pair { mother, father } => breed::pair(sim, mother, father, sink)?,
        RanchCmd::Harness { animal } => beside::harness(sim, animal)?,
        RanchCmd::Beside { animal } => beside::take_along(sim, animal)?,
    }
    breed::land(sim, sink);
    Ok(())
}

/// The animal `id`, if there is one.
pub(crate) fn animal_of(world: &World, id: AnimalId) -> Result<&Animal, Refusal> {
    world.ranch.animals.get(&id).ok_or(Refusal::Unknown)
}

fn buy(
    sim: &mut Sim,
    pen: u8,
    species: SpeciesId,
    female: bool,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    if species.0 >= content.species.len() {
        return Err(Refusal::Unknown);
    }
    there(&sim.world, pen)?;
    let def = content.species.get(species);
    if !def.sold {
        return Err(Refusal::Rule(REFUSED_NOT_SOLD));
    }
    let ranching = content.tuning.ranch.skill;
    if sim.world.skill(ranching) < def.level {
        let req = crate::content::kinds::action::Req::Skill(ranching, def.level);
        return Err(Refusal::Locked(req));
    }
    if !fits(&content, &sim.world, pen, species) {
        return Err(Refusal::Rule(REFUSED_NO_PLACE));
    }
    let need = price(&content, &sim.world, species, female);
    if sim.world.coins < need {
        return Err(Refusal::NotEnoughCoins { need });
    }
    let world = &mut sim.world;
    world.coins = Coins(world.coins.0 - need.0);
    let bought = world.ranch.bought.entry(species).or_insert(0);
    *bought = bought.saturating_add(1);
    sink.push(Event::Coins {
        delta: -i64::try_from(need.0).unwrap_or(i64::MAX),
    });
    let (animal, before) = breed::arrive(&content, world, species, Some(female), pen);
    coats::tell(world, animal, before, sink);
    Ok(())
}

fn sell(sim: &mut Sim, id: AnimalId, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    let animal = animal_of(world, id)?;
    if !can_go(world, id) {
        return Err(Refusal::Rule(REFUSED_STAYS));
    }
    let paid = sale(&content, world, animal);
    let home = animal.home;
    herd::settle(&content, world, home);
    world.ranch.animals.remove(&id);
    if paid.0 > 0 {
        world.coins = Coins(world.coins.0.saturating_add(paid.0));
        sink.push(Event::Coins {
            delta: i64::try_from(paid.0).unwrap_or(i64::MAX),
        });
    }
    Ok(())
}

/// The units of feed that would fill the troughs of `pens`, the plainest
/// first, and how many of all feed the bank has.
#[must_use]
pub fn to_fill(content: &Content, world: &World, pen: Option<u8>) -> (Vec<(StackKey, u64)>, u64) {
    let mut trial = world.ranch.pens.clone();
    let mut all = Vec::new();
    let mut held = feed_held(content, world);
    let whole = held.iter().map(|(_, n, _)| n).sum();
    let wanted = pens(world).filter(|&p| pen.is_none_or(|only| only == p));
    let wanted: Vec<u8> = wanted.collect();
    fill(content, world, &wanted, &mut trial, &mut held, &mut all);
    (all, whole)
}

/// How many units more of the plainest feed it takes, over all that is held, to
/// fill the trough of `pen`, or of every pen.
#[must_use]
pub fn feed_short(content: &Content, world: &World, pen: Option<u8>) -> u64 {
    let wanted = pens(world).filter(|&p| pen.is_none_or(|only| only == p));
    let whole = u64::from(content.tuning.ranch.trough);
    let lacks: u64 = wanted.map(|p| to_level(content, world, p, whole)).sum();
    let held = feed_held(content, world).into_iter();
    let held: u64 = held.map(|(_, n, worth)| n.saturating_mul(worth)).sum();
    let feed = content.tuning.ranch.feeds.first();
    let worth = feed.map_or(1, |&(_, lasts)| u64::from(lasts) * herd::PER_STEP);
    // What is left over by less than a unit a trough is full.
    lacks.saturating_sub(held) / worth.max(1)
}

/// What the trough of `pen` lacks to last `level` steps.
fn to_level(content: &Content, world: &World, pen: u8, level: u64) -> u64 {
    let eats = herd::pen_eats(content, world, pen);
    let want = eats.saturating_mul(level);
    want.saturating_sub(herd::trough(content, world, pen))
}

/// Fills the troughs of `wanted` in `pens` from `held`, noting what it takes:
/// full, or with too little for that, so that all of them last alike.
fn fill(
    content: &Content,
    world: &World,
    wanted: &[u8],
    pens: &mut [Pen],
    held: &mut [(StackKey, u64, u64)],
    taken: &mut Vec<(StackKey, u64)>,
) {
    let whole = u64::from(content.tuning.ranch.trough);
    let there = held.iter().map(|(_, n, worth)| n.saturating_mul(*worth));
    let there: u64 = there.sum();
    let lacks = |level: u64| -> u64 {
        let all = wanted
            .iter()
            .map(|&pen| to_level(content, world, pen, level));
        all.sum()
    };
    let (mut level, mut over) = (0, whole + 1);
    while over - level > 1 {
        let middle = u64::midpoint(level, over);
        if lacks(middle) <= there {
            level = middle;
        } else {
            over = middle;
        }
    }
    for &pen in wanted {
        if let Some(place) = pens.get_mut(usize::from(pen)) {
            place.trough = herd::trough(content, world, pen);
        }
        fill_one(content, world, pens, (pen, level), held, taken);
    }
    // Less than a unit a trough was left over: it goes in the first of them.
    if level < whole {
        for &pen in wanted {
            fill_one(content, world, pens, (pen, whole), held, taken);
        }
    }
}

/// The feed in the bank: each stack, its units and what one is worth in a
/// trough.
fn feed_held(content: &Content, world: &World) -> Vec<(StackKey, u64, u64)> {
    let feeds = &content.tuning.ranch.feeds;
    let rule = allow::hay(content).map(|hay| allow::rule(content, world, Taker::Trough, hay));
    let on = |item| rule.is_none_or(|rule| !rule.fits(item) || rule.may(item));
    let of = |&(item, lasts): &(ItemId, u32)| {
        let (_, keys) = stock(content, world, |i| i == item);
        let worth = u64::from(lasts) * herd::PER_STEP;
        keys.into_iter()
            .map(move |key| (key, world.bank.count(key), worth))
    };
    feeds
        .iter()
        .filter(|(item, _)| on(*item))
        .flat_map(of)
        .collect()
}

/// Fills the trough of `pen` in `pens` from `held` until it lasts `level` steps,
/// noting what it takes.
fn fill_one(
    content: &Content,
    world: &World,
    pens: &mut [Pen],
    (pen, level): (u8, u64),
    held: &mut [(StackKey, u64, u64)],
    taken: &mut Vec<(StackKey, u64)>,
) {
    let want = herd::pen_eats(content, world, pen).saturating_mul(level);
    let Some(place) = pens.get_mut(usize::from(pen)) else {
        return;
    };
    let mut lacks = want.saturating_sub(place.trough);
    for (key, left, worth) in held {
        // One that is nearly full takes no whole unit more.
        let n = (lacks / (*worth).max(1)).min(*left);
        if n == 0 {
            continue;
        }
        *left -= n;
        lacks -= n * *worth;
        place.trough += n * *worth;
        match taken.iter_mut().find(|(k, _)| k == key) {
            Some((_, count)) => *count += n,
            None => taken.push((*key, n)),
        }
    }
}

fn feed(sim: &mut Sim, pen: Option<u8>, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    if let Some(pen) = pen {
        there(&sim.world, pen)?;
    }
    let world = &mut sim.world;
    let wanted: Vec<u8> = pens(world)
        .filter(|&p| pen.is_none_or(|only| only == p))
        .collect();
    for &pen in &wanted {
        herd::settle(&content, world, pen);
    }
    let mut held = feed_held(&content, world);
    let (mut filled, mut taken) = (world.ranch.pens.clone(), Vec::new());
    fill(&content, world, &wanted, &mut filled, &mut held, &mut taken);
    if taken.is_empty() {
        let none = held.iter().all(|(_, n, _)| *n == 0);
        let first = content.tuning.ranch.feeds.first().filter(|_| none);
        return Err(first.map_or(Refusal::Rule(REFUSED_FED), |f| Refusal::NoInputs(f.0)));
    }
    world.ranch.pens = filled;
    for (key, n) in taken {
        take(world, &[key], n, sink);
    }
    Ok(())
}

/// The ranch's clocks in the time loop: births and arrivals, and the strike
/// of the beast beside the character.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse: beside::elapse,
    fire,
};

fn next_due(sim: &Sim) -> u64 {
    if sim.world.ranch.animals.is_empty() && sim.world.ranch.trust.is_empty() {
        return u64::MAX;
    }
    breed::next_due(sim).min(beside::next_due(sim))
}

fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    if breed::next_due(sim) == 0 {
        breed::land(sim, sink);
    } else if beside::next_due(sim) == 0 {
        beside::strike(sim, sink);
    }
}
