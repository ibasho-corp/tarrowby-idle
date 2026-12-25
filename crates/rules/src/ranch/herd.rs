//! What the animals have now: their stores, their feed, their condition.
//!
//! ```text
//! fed       = trough / what the pen eats in a step                  steps, floored
//! effective = 2 x grown steps + grown steps that were fed           fed is half as much again
//! store     = min(24 h x 2, store + effective)
//! units     = store x gives(yield) x traits x coats / (2 x a unit's steps)  one floor
//! ```
//!
//! Every sum is of whole steps with no rounding on the way, and
//! `min(cap, min(cap, a) + b) = min(cap, a + b)`, so settling a pen at any
//! moment, or at none, comes to the same.

use crate::content::Content;
use crate::ids::{AnimalId, ItemId};
use crate::state::World;
use crate::units::{Mult, Pts, Ql};

use super::{Animal, DEN, FINENESS, YIELD, coats, kind, of_home};

/// The feed one appetite eats in a step: a trough counts in twelfths of an
/// appetite and in hundredths of a trait's share.
pub const PER_STEP: u64 = 12 * 100;
/// The feed one appetite eats in an hour.
pub const PER_HOUR: u64 = PER_STEP * 216_000;
/// A point of condition: it falls by one each 96 minutes, and a trait's share
/// is in hundredths.
pub const POINT: u64 = 96 * 60 * 60 * 100;
/// The condition of an animal that comes, and the least it falls to.
pub const FRESH: u64 = 60 * POINT;
/// The least a condition falls to.
pub const LEAST: u64 = 40 * POINT;
/// The condition both of a pair need.
pub const TO_PAIR: u8 = 50;

/// `100 +` the shares of `animal`'s traits that `of` reads, never below 0.
pub(crate) fn share(
    content: &Content,
    animal: &Animal,
    of: impl Fn(&crate::content::kinds::animal::TraitDef) -> i32,
) -> u64 {
    let traits = animal.traits.iter();
    let sum: i32 = traits.map(|&t| of(content.traits.get(t))).sum();
    u64::try_from(100 + sum).unwrap_or(0)
}

/// Whether `animal` is grown.
#[must_use]
pub fn is_grown(world: &World, animal: &Animal) -> bool {
    world.now.0 >= animal.grown
}

/// What `animal` eats in a step ([`PER_STEP`] for one appetite).
#[must_use]
pub fn eats(content: &Content, animal: &Animal) -> u64 {
    u64::from(kind(content, animal).eats) * share(content, animal, |t| t.eats)
}

/// What every animal of pen `pen` eats in a step.
#[must_use]
pub fn pen_eats(content: &Content, world: &World, pen: u8) -> u64 {
    of_home(world, pen).map(|(_, a)| eats(content, a)).sum()
}

/// The steps since pen `pen` was settled, and how many of them, from the
/// first, its animals were fed.
fn since(content: &Content, world: &World, pen: u8) -> (u64, u64, u64) {
    let Some(place) = world.ranch.pens.get(usize::from(pen)) else {
        return (0, 0, 0);
    };
    let passed = world.now.0.saturating_sub(place.at);
    let eaten = pen_eats(content, world, pen);
    let fed = place.trough.checked_div(eaten).unwrap_or(0).min(passed);
    (passed, fed, eaten)
}

/// The feed left in the trough of `pen`.
#[must_use]
pub fn trough(content: &Content, world: &World, pen: u8) -> u64 {
    let (_, fed, eaten) = since(content, world, pen);
    let place = world.ranch.pens.get(usize::from(pen));
    place.map_or(0, |p| p.trough.saturating_sub(fed * eaten))
}

/// The steps the trough of `pen` still lasts; none where nothing eats.
#[must_use]
pub fn fed_for(content: &Content, world: &World, pen: u8) -> Option<u64> {
    trough(content, world, pen).checked_div(pen_eats(content, world, pen))
}

/// How many troughs were filled and are empty now.
#[must_use]
pub fn ran_empty(content: &Content, world: &World) -> usize {
    let pens = (0u8..).zip(&world.ranch.pens);
    pens.filter(|(at, p)| p.trough > 0 && trough(content, world, *at) == 0)
        .count()
}

/// The most the stores of `animal` hold.
fn cap(content: &Content, animal: &Animal) -> u64 {
    let store = u64::from(content.tuning.ranch.store);
    2 * store * share(content, animal, |t| t.holds) / 100
}

/// Whether `animal` gives its kind's product `n`.
#[must_use]
pub fn gives(content: &Content, animal: &Animal, n: usize) -> bool {
    let product = kind(content, animal).gives.get(n);
    product.is_some_and(|p| animal.female || !p.female)
}

/// What the stores of `animal` hold now.
#[must_use]
pub fn stores(content: &Content, world: &World, animal: &Animal) -> [u64; 2] {
    let mut now = animal.stores;
    if animal.home == DEN {
        return now;
    }
    let (passed, fed, _) = since(content, world, animal.home);
    let from = world.now.0.saturating_sub(passed);
    // The feed lasted from the start; the animal may have grown up later.
    let young = animal.grown.saturating_sub(from);
    let effective = 2 * passed.saturating_sub(young) + fed.saturating_sub(young);
    let cap = cap(content, animal);
    for (n, store) in now.iter_mut().enumerate() {
        if gives(content, animal, n) {
            *store = (*store + effective).min(cap);
        }
    }
    now
}

/// The two factors of a store's units: how much `animal` gives for what a
/// store counts, and what one unit takes.
fn rate(content: &Content, world: &World, animal: &Animal, n: usize) -> (u128, u128) {
    let product = kind(content, animal).gives.get(n);
    let every = u128::from(product.map_or(u32::MAX, |p| p.every));
    let by = content.tuning.ranch.gives.at(points(animal.genes[YIELD]));
    let more = share(content, animal, |t| t.gives);
    let set = coats::gives(content, world, animal.species);
    let scale = u128::from(Mult::SCALE);
    (
        u128::from(by.0) * u128::from(more) * u128::from(set.0),
        2 * every * scale * 100 * scale,
    )
}

/// A gene as a curve's point.
pub(crate) fn points(gene: u8) -> i64 {
    i64::from(gene) * i64::from(Pts::SCALE)
}

/// The whole units in store `n` of `animal` when it holds `store`.
fn units_of(content: &Content, world: &World, animal: &Animal, n: usize, store: u64) -> u64 {
    let (gives, each) = rate(content, world, animal, n);
    u64::try_from(u128::from(store) * gives / each).unwrap_or(u64::MAX)
}

/// The whole units waiting in store `n` of `animal`.
#[must_use]
pub fn ready(content: &Content, world: &World, animal: &Animal, n: usize) -> u64 {
    if !gives(content, animal, n) {
        return 0;
    }
    units_of(content, world, animal, n, stores(content, world, animal)[n])
}

/// The most units store `n` of `animal` holds.
#[must_use]
pub fn most(content: &Content, world: &World, animal: &Animal, n: usize) -> u64 {
    units_of(content, world, animal, n, cap(content, animal))
}

/// The units `animal` gives of product `n` in `steps`, fed the whole time.
#[must_use]
pub fn in_steps(content: &Content, world: &World, animal: &Animal, n: usize, steps: u64) -> u64 {
    units_of(content, world, animal, n, 3 * steps)
}

/// How many of `out_of` (a thousand, say) store `n` of `animal` is full by.
#[must_use]
pub fn full(content: &Content, world: &World, animal: &Animal, n: usize) -> u32 {
    let held = stores(content, world, animal)[n];
    let part = crate::units::mul_div(held, 1_000, cap(content, animal).max(1));
    u32::try_from(part).unwrap_or(1_000)
}

/// Brings pen `pen` up to now: its trough and its animals' stores are of this
/// moment. Asked before anything about them changes.
pub(crate) fn settle(content: &Content, world: &mut World, pen: u8) {
    if usize::from(pen) >= world.ranch.pens.len() {
        return;
    }
    let left = trough(content, world, pen);
    let now: Vec<(AnimalId, [u64; 2])> = of_home(world, pen)
        .map(|(id, a)| (id, stores(content, world, a)))
        .collect();
    for (id, stores) in now {
        if let Some(a) = world.ranch.animals.get_mut(&id) {
            a.stores = stores;
        }
    }
    let place = &mut world.ranch.pens[usize::from(pen)];
    place.trough = left;
    place.at = world.now.0;
}

/// Empties store `n` of `id`, and says its whole units: the part of one that
/// is left stays.
pub(crate) fn empty(content: &Content, world: &mut World, id: AnimalId, n: usize) -> u64 {
    let Some(home) = world.ranch.animals.get(&id).map(|a| a.home) else {
        return 0;
    };
    settle(content, world, home);
    let animal = &world.ranch.animals[&id];
    let units = units_of(content, world, animal, n, animal.stores[n]);
    let (gives, each) = rate(content, world, animal, n);
    let used = (u128::from(units) * each).div_ceil(gives.max(1));
    let used = u64::try_from(used).unwrap_or(u64::MAX);
    if let Some(animal) = world.ranch.animals.get_mut(&id) {
        animal.stores[n] = animal.stores[n].saturating_sub(used);
    }
    units
}

/// The condition of `animal` now, in [`POINT`]s.
fn condition_raw(content: &Content, world: &World, animal: &Animal) -> u64 {
    let (was, at) = animal.condition;
    if animal.home == DEN {
        return was;
    }
    let passed = world.now.0.saturating_sub(at);
    let falls = passed.saturating_mul(share(content, animal, |t| t.falls));
    // One that is at the least already stays there.
    was.saturating_sub(falls).max(LEAST.min(was))
}

/// The condition of `animal` now, 0 to 100.
#[must_use]
pub fn condition(content: &Content, world: &World, animal: &Animal) -> u8 {
    let points = condition_raw(content, world, animal) / POINT;
    u8::try_from(points).unwrap_or(100)
}

/// Gives `id` `by` points of condition.
pub(crate) fn tend(content: &Content, world: &mut World, id: AnimalId, by: u8) {
    let now = world.now.0;
    let Some(animal) = world.ranch.animals.get(&id) else {
        return;
    };
    let is = condition_raw(content, world, animal);
    let is = (is + u64::from(by) * POINT).min(100 * POINT);
    if let Some(animal) = world.ranch.animals.get_mut(&id) {
        animal.condition = (is, now);
    }
}

/// The best quality anything `animal` gives can have: by its fineness and its
/// condition.
///
/// ```text
/// 25 + fineness x 0.60 + condition x 0.15 + its traits      at most 100
/// ```
#[must_use]
pub fn limit(content: &Content, world: &World, animal: &Animal) -> Ql {
    let fine = u32::from(animal.genes[FINENESS]);
    let condition = u32::from(condition(content, world, animal));
    let traits = animal.traits.iter();
    let more: u32 = traits.map(|&t| u32::from(content.traits.get(t).fine)).sum();
    let hundredths = 2_500 + fine * 60 + condition * 15 + more * 100;
    Ql(hundredths * (Ql::SCALE / 100)).min(Ql::MAX)
}

/// How full a store is, of a thousand, before it is worth going for: an hour
/// of it. With less left to do there is always an end to the rounds, however
/// many and however good the animals are.
const DUE: u32 = 1_000 / 24;

/// Every store with a whole unit in it that is [`DUE`]: whose, which, what it
/// is, how many, and how full it is.
pub fn waiting<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (AnimalId, usize, ItemId, u64, u32)> + 'a {
    let penned = world.ranch.animals.iter().filter(|(_, a)| a.home != DEN);
    penned.flat_map(move |(&id, a)| {
        let products = kind(content, a).gives.iter().enumerate();
        products.filter_map(move |(n, p)| {
            let units = ready(content, world, a, n);
            let full = full(content, world, a, n);
            (units > 0 && full >= DUE).then_some((id, n, p.item, units, full))
        })
    })
}
