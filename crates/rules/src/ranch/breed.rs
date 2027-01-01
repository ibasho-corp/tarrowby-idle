//! Animals that come: bought, tamed and born.
//!
//! ```text
//! gene      = average of the parents + a draw of -5 to 9            a gain is less near 100
//! at most     limit(Ranching), or the better parent's own
//! coat      45% the mother's, 45% the father's, 10% any
//! traits    each of a parent's 50%, one both have 85%, then 10% a new one
//! times     x (100 - 0.3 x the parents' average vigor)%, faster by `Growth`
//! ```
//!
//! A young one draws exactly [`BORN_DRAWS`] from the ranch's own luck, one
//! bought or tamed [`COME_DRAWS`], a pairing [`PAIR_DRAWS`], used or not.

use std::sync::Arc;

use shuyi_core::SimRng;

use crate::content::Content;
use crate::content::kinds::animal::Suits;
use crate::event::{Event, Sink};
use crate::ids::{AnimalId, SpeciesId, TraitId};
use crate::luck::{draws, pick_weighted, ppb_hit, span};
use crate::mods;
use crate::records;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Chance, Pts};

use super::{
    Animal, DEN, Litter, REFUSED_NO_PAIR, Ranch, RanchEvent, VIGOR, animal_of, coats, herd, holds,
    kind, of_home, pens, place_for, places,
};

/// Raw draws of a young one: its sex, its coat (2), its genes (3), the
/// parents' traits (8), a new one (2), its name, one spare.
pub const BORN_DRAWS: usize = 18;
/// Raw draws of an animal bought or tamed: its sex, its coat, its genes (3),
/// a trait (2), its name.
pub const COME_DRAWS: usize = 8;
/// Raw draws of a pairing: how many young, and one more.
pub const PAIR_DRAWS: usize = 2;

/// The lowest and the highest a gene moves from the parents' average.
const MOVES: (u64, u64) = (5, 9);
/// The chance of the coat of each parent.
const COAT_OF: Chance = Chance(450_000_000);
/// The chance a trait of one parent, and one of both, is passed on.
const PASSED: [Chance; 2] = [Chance(500_000_000), Chance(850_000_000)];
/// The chance of a new trait at a birth, and of one on an animal that comes.
const NEW_TRAIT: Chance = Chance(100_000_000);
const COMES_WITH: Chance = Chance(250_000_000);

/// `N` draws of the ranch's own luck.
pub(super) fn luck<const N: usize>(world: &mut World) -> [u32; N] {
    let seed = world.seed;
    let rng = world
        .ranch
        .rng
        .get_or_insert_with(|| SimRng::stream(seed, "ranch"));
    draws::<N>(rng).0
}

/// A gene in `lo..=hi` from draw `x`.
fn gene(x: u32, (lo, hi): (u8, u8)) -> u8 {
    u8::try_from(span(x, lo.into(), hi.into())).unwrap_or(hi)
}

/// Every trait's weight for `species`, 0 for those of `but`.
fn weights(content: &Content, species: SpeciesId, but: &[TraitId]) -> Vec<u32> {
    let def = content.species.get(species);
    let traits = content.traits.iter();
    traits
        .map(|(id, t)| {
            let suits = match t.suits {
                Suits::Pens => def.beast.is_none(),
                Suits::Givers => !def.gives.is_empty(),
                Suits::Harness => def.pulls,
                Suits::Beasts => def.beast.is_some(),
            };
            if suits && !but.contains(&id) {
                t.weight
            } else {
                0
            }
        })
        .collect()
}

/// A trait picked by draw `x`, if `species` can have one more.
fn a_trait(content: &Content, species: SpeciesId, but: &[TraitId], x: u32) -> Option<TraitId> {
    let at = pick_weighted(x, &weights(content, species, but))?;
    u16::try_from(at).ok().map(TraitId)
}

/// The places an animal born now has for traits.
#[must_use]
pub fn trait_places(content: &Content, world: &World) -> usize {
    let t = &content.tuning.ranch;
    let skill = world.skill(t.skill);
    1 + t.traits.iter().filter(|&&at| skill >= at).count()
}

/// A name that fits a `female` or a male, no other animal's while there is one,
/// from draw `x`.
fn name(content: &Content, ranch: &Ranch, female: bool, x: u32) -> u8 {
    let all: Vec<u8> = content.tuning.ranch.names_for(female).collect();
    let last = u64::try_from(all.len()).unwrap_or(1).max(1) - 1;
    let first = usize::try_from(span(x, 0, last)).unwrap_or(0);
    let taken = |n: &u8| ranch.animals.values().any(|a| a.name == *n);
    let round = || all.iter().cycle().skip(first).take(all.len()).copied();
    let free = round().find(|n| !taken(n));
    free.or_else(|| round().next()).unwrap_or(0)
}

/// Gives each animal of `ranch` whose name doesn't fit it, as one of an earlier
/// version may have, one that does: the same one each time the save is loaded.
pub(super) fn rename(content: &Content, ranch: &mut Ranch) {
    let t = &content.tuning.ranch;
    let own = ranch.animals.iter();
    let wrong = own.filter(|(_, a)| !t.name_fits(a.name, a.female));
    let wrong: Vec<(AnimalId, bool)> = wrong.map(|(id, a)| (*id, a.female)).collect();
    for (id, female) in wrong {
        // Spread over the list by the animal's number.
        let x = id.0.wrapping_add(1).wrapping_mul(2_654_435_769);
        let name = name(content, ranch, female, x);
        if let Some(animal) = ranch.animals.get_mut(&id) {
            animal.name = name;
        }
    }
}

/// Puts `animal` in its home: the book notes it. Says its number, and the
/// coats of its kind the book had before.
fn join(content: &Content, world: &mut World, animal: Animal) -> (AnimalId, u8) {
    herd::settle(content, world, animal.home);
    let ranch = &mut world.ranch;
    let line = ranch.book.entry(animal.species).or_default();
    let before = line.coats;
    line.coats |= 1 << animal.coat.min(7);
    for (best, own) in line.best.iter_mut().zip(animal.genes) {
        *best = own.max(*best);
    }
    let id = AnimalId(ranch.next);
    ranch.next = ranch.next.saturating_add(1);
    ranch.animals.insert(id, animal);
    (id, before)
}

/// A grown `species` comes to `home`, which has room for it: bought (its sex
/// chosen) or tamed. Says what [`join`] does.
pub(super) fn arrive(
    content: &Content,
    world: &mut World,
    species: SpeciesId,
    female: Option<bool>,
    home: u8,
) -> (AnimalId, u8) {
    let [sex, coat, a, b, c, with, which, called] = luck::<COME_DRAWS>(world);
    let t = &content.tuning.ranch;
    let [bought, wild, vigor] = t.genes;
    let genes = match (home == DEN, female.is_some()) {
        // A better tamer finds stronger beasts.
        (true, _) => {
            let more = world.skill(t.skill).whole() / 2;
            [0, 0, gene(c, (10, 40 + more))]
        }
        (false, true) => [gene(a, bought), gene(b, bought), gene(c, bought)],
        (false, false) => [gene(a, wild), gene(b, wild), gene(c, vigor)],
    };
    let traits = ppb_hit(with, COMES_WITH)
        .then(|| a_trait(content, species, &[], which))
        .flatten();
    let coat = pick_weighted(coat, &t.coats).unwrap_or(0);
    let female = female.unwrap_or(sex & 1 == 0);
    let animal = Animal {
        species,
        home,
        name: name(content, &world.ranch, female, called),
        female,
        coat: u8::try_from(coat).unwrap_or(0),
        genes,
        traits: traits.into_iter().collect(),
        grown: world.now.0,
        condition: (herd::FRESH, world.now.0),
        stores: [0; 2],
        carrying: None,
        keep: false,
        bond: 0,
    };
    join(content, world, animal)
}

/// The average of `a` and `b`, floored.
fn average(a: u8, b: u8) -> u8 {
    a.midpoint(b)
}

/// `steps` as short as parents of this average vigor make it, and as the
/// bonuses to growing do.
fn sooner(content: &Content, world: &World, steps: u32, vigor: u8) -> u32 {
    let own = u64::from(steps) * (1_000 - 3 * u64::from(vigor.min(100))) / 1_000;
    let own = u32::try_from(own).unwrap_or(u32::MAX);
    mods::faster_growth(content, world, own)
}

/// The highest gene an animal born now has, its parents' own aside.
#[must_use]
pub fn line_limit(content: &Content, world: &World) -> u8 {
    let t = &content.tuning.ranch;
    let limit = t.limit.at(i64::from(world.skill(t.skill).0));
    limit.whole().min(100)
}

/// A gene that moves `by` (0 the lowest) from the average of `a` and `b`.
fn child(a: u8, b: u8, by: u64, limit: u8) -> u8 {
    let mean = u64::from(average(a, b));
    let moved = if by <= MOVES.0 {
        (mean + by).saturating_sub(MOVES.0)
    } else {
        // Near 100 a line gains less.
        let room = (100 - mean.min(100)).clamp(8, 75);
        mean + (by - MOVES.0) * room / 75
    };
    let most = limit.max(a).max(b).min(100);
    u8::try_from(moved.max(1)).unwrap_or(100).min(most)
}

/// What a pair may bring, for the player to choose by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct May {
    /// Each gene's lowest and highest.
    pub genes: [(u8, u8); 3],
    /// The chance of each coat.
    pub coats: [Chance; 4],
    /// The traits that may be passed on, and how likely each is.
    pub traits: Vec<(TraitId, Chance)>,
    /// The fewest and the most young, a rare one more aside.
    pub young: (u8, u8),
    /// The steps until they are born, and from there until they are grown.
    pub times: (u32, u32),
}

/// The traits of either parent, and whether both have it.
fn parents_traits(mother: &[TraitId], father: &[TraitId]) -> Vec<(TraitId, bool)> {
    let mut all: Vec<(TraitId, bool)> = mother.iter().map(|t| (*t, father.contains(t))).collect();
    all.extend(
        father
            .iter()
            .filter(|t| !mother.contains(t))
            .map(|t| (*t, false)),
    );
    all
}

/// What `mother` and `father` may bring.
#[must_use]
pub fn may(content: &Content, world: &World, mother: &Animal, father: &Animal) -> May {
    let limit = line_limit(content, world);
    let most = MOVES.0 + MOVES.1;
    let one = |n: usize| {
        let (a, b) = (mother.genes[n], father.genes[n]);
        (child(a, b, 0, limit), child(a, b, most, limit))
    };
    let weights = content.tuning.ranch.coats;
    let whole = weights.iter().map(|&w| u64::from(w)).sum::<u64>().max(1);
    let any = Chance::ONE.0 - 2 * COAT_OF.0;
    let mut coats = [Chance::ZERO; 4];
    for (n, coat) in coats.iter_mut().enumerate() {
        let share = crate::units::mul_div(any.into(), weights[n].into(), whole);
        let own = [mother.coat, father.coat]
            .iter()
            .filter(|&&c| usize::from(c) == n)
            .count();
        let own = u32::try_from(own).unwrap_or(0) * COAT_OF.0;
        coat.0 = own + u32::try_from(share).unwrap_or(0);
    }
    let def = kind(content, mother);
    let vigor = average(mother.genes[VIGOR], father.genes[VIGOR]);
    May {
        genes: [one(0), one(1), one(2)],
        coats,
        traits: parents_traits(&mother.traits, &father.traits)
            .into_iter()
            .map(|(t, both)| (t, PASSED[usize::from(both)]))
            .collect(),
        young: def.young,
        times: (
            sooner(content, world, def.carries, vigor),
            sooner(content, world, def.grows, vigor),
        ),
    }
}

/// Why an animal can't be one of a pair now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPair {
    /// It isn't grown yet.
    Young,
    /// It carries young already.
    Carrying,
    /// Its condition is under [`herd::TO_PAIR`].
    Condition,
}

/// Why `animal` can't be one of a pair now, if it can't.
#[must_use]
pub fn cant_pair(content: &Content, world: &World, animal: &Animal) -> Option<NoPair> {
    if !herd::is_grown(world, animal) {
        Some(NoPair::Young)
    } else if animal.carrying.is_some() {
        Some(NoPair::Carrying)
    } else if herd::condition(content, world, animal) < herd::TO_PAIR {
        Some(NoPair::Condition)
    } else {
        None
    }
}

/// The places free for young `species` in the pens of its kind, and how many
/// young are on their way to them.
#[must_use]
pub fn room(content: &Content, world: &World, species: SpeciesId) -> (usize, usize) {
    let own = pens(world).filter(|&pen| holds(world, pen) == Some(species));
    let free = own.map(|pen| {
        let count = of_home(world, pen).count();
        places(content, world, pen).saturating_sub(count)
    });
    let animals = world.ranch.animals.values();
    let litters = animals.filter(|a| a.species == species);
    let litters = litters.filter_map(|a| a.carrying.as_ref());
    (free.sum(), litters.map(|l| usize::from(l.young)).sum())
}

/// Whether a pair was ever made, as far as the animals there are tell: one
/// carries young, one isn't grown, or there are more of a kind than were bought
/// where none can be tamed.
#[must_use]
pub fn has_paired(content: &Content, world: &World) -> bool {
    let ranch = &world.ranch;
    let mut animals = ranch.animals.values();
    let more = |(species, bought): (&SpeciesId, &u32)| {
        let own = ranch.animals.values().filter(|a| a.species == *species);
        let count = u32::try_from(own.count()).unwrap_or(u32::MAX);
        content.species.get(*species).trust == 0 && count > *bought
    };
    animals.any(|a| a.carrying.is_some() || !herd::is_grown(world, a))
        || ranch.bought.iter().any(more)
}

/// `RanchCmd::Pair`: the young are on their way, the father's part taken now.
pub(super) fn pair(
    sim: &mut Sim,
    mother: AnimalId,
    father: AnimalId,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    let (m, f) = (animal_of(world, mother)?, animal_of(world, father)?);
    let kinds = m.species == f.species && m.home != DEN && m.female && !f.female;
    let ready = |a| cant_pair(&content, world, a).is_none();
    if !kinds || !ready(m) || !ready(f) {
        return Err(Refusal::Rule(REFUSED_NO_PAIR));
    }
    let may = may(&content, world, m, f);
    let more: u32 = m
        .traits
        .iter()
        .map(|&t| u32::from(content.traits.get(t).twins))
        .sum();
    let (genes, coat, traits) = (f.genes, f.coat, f.traits.clone());
    let [count, twin] = luck::<PAIR_DRAWS>(world);
    let one_more = Chance((more * 10_000_000).min(Chance::ONE.0));
    let young = gene(count, may.young) + u8::from(ppb_hit(twin, one_more));
    let due = world.now.0 + u64::from(may.times.0.max(1));
    if let Some(m) = world.ranch.animals.get_mut(&mother) {
        m.carrying = Some(Litter {
            due,
            young,
            genes,
            coat,
            traits,
            grows: may.times.1,
        });
    }
    sink.push(Event::Ranch(RanchEvent::Paired { mother }));
    Ok(())
}

/// Orders `traits` as the content has them and keeps what fits.
fn keep(content: &Content, mut traits: Vec<TraitId>, places: usize) -> Vec<TraitId> {
    traits.sort_unstable_by_key(|&t| (content.traits.get(t).sort, t));
    traits.truncate(places);
    traits
}

/// One of `litter`, `mother`'s, is born in `home`. Says what [`join`] does.
fn born(
    content: &Content,
    world: &mut World,
    mother: &Animal,
    litter: &Litter,
    home: u8,
) -> (AnimalId, u8) {
    let d = luck::<BORN_DRAWS>(world);
    let limit = line_limit(content, world);
    let most = MOVES.0 + MOVES.1;
    let genes = std::array::from_fn(|n| {
        let (a, b) = (mother.genes[n], litter.genes[n]);
        child(a, b, span(d[3 + n], 0, most), limit)
    });
    let of = Chance(2 * COAT_OF.0);
    let coat = if ppb_hit(d[1], COAT_OF) {
        mother.coat
    } else if ppb_hit(d[1], of) {
        litter.coat
    } else {
        let any = pick_weighted(d[2], &content.tuning.ranch.coats).unwrap_or(0);
        u8::try_from(any).unwrap_or(0)
    };
    let both = parents_traits(&mother.traits, &litter.traits);
    let passed = both.into_iter().zip(&d[6..14]);
    let mut traits: Vec<TraitId> = passed
        .filter(|((_, both), x)| ppb_hit(**x, PASSED[usize::from(*both)]))
        .map(|((t, _), _)| t)
        .collect();
    if ppb_hit(d[14], NEW_TRAIT) {
        traits.extend(a_trait(content, mother.species, &traits, d[15]));
    }
    let traits = keep(content, traits, trait_places(content, world));
    let female = d[0] & 1 == 0;
    let mut animal = Animal {
        species: mother.species,
        home,
        name: name(content, &world.ranch, female, d[16]),
        female,
        coat,
        genes,
        traits,
        grown: 0,
        condition: (herd::FRESH, world.now.0),
        stores: [0; 2],
        carrying: None,
        keep: false,
        bond: 0,
    };
    let share = herd::share(content, &animal, |t| t.grows);
    animal.grown = world.now.0 + (u64::from(litter.grows) * share / 100).max(1);
    join(content, world, animal)
}

/// Who gives birth now, and where the next of its young goes: the first due
/// that has room.
fn birth(sim: &Sim) -> Option<(AnimalId, u8)> {
    let world = &sim.world;
    world.ranch.animals.iter().find_map(|(&id, a)| {
        let due = a.carrying.as_ref()?.due <= world.now.0;
        let home = due.then(|| place_for(&sim.content, world, a.species, Some(a.home), false));
        Some((id, home.flatten()?))
    })
}

/// How many births are due and wait for room.
#[must_use]
pub fn births_waiting(world: &World) -> usize {
    let litters = world.ranch.animals.values();
    let litters = litters.filter_map(|a| a.carrying.as_ref());
    litters.filter(|l| l.due <= world.now.0).count()
}

/// Which wild animal has all the trust it takes and a place to come to.
fn arrival(sim: &Sim) -> Option<(SpeciesId, u8)> {
    sim.world.ranch.trust.iter().find_map(|(&species, &won)| {
        let full = won >= sim.content.species.get(species).trust;
        let home = full.then(|| place_for(&sim.content, &sim.world, species, None, true));
        Some((species, home.flatten()?))
    })
}

/// Steps until the next birth or arrival with room for it: 0 for one that
/// has waited; never for one that still waits.
pub(super) fn next_due(sim: &Sim) -> u64 {
    if birth(sim).is_some() || arrival(sim).is_some() {
        return 0;
    }
    let now = sim.world.now.0;
    let carrying = sim.world.ranch.animals.values();
    let due = carrying.filter_map(|a| a.carrying.as_ref()?.due.checked_sub(now));
    due.filter(|&left| left > 0).min().unwrap_or(u64::MAX)
}

/// Everything that is due and has room comes.
pub(super) fn land(sim: &mut Sim, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    while let Some((id, home)) = birth(sim) {
        let Some(mother) = sim.world.ranch.animals.get(&id).cloned() else {
            return;
        };
        let Some(mut litter) = mother.carrying.clone() else {
            return;
        };
        let (animal, before) = born(&content, &mut sim.world, &mother, &litter, home);
        records::did(&mut sim.world, records::BORN);
        sink.push(Event::Ranch(RanchEvent::Born { animal }));
        coats::tell(&sim.world, animal, before, sink);
        litter.young = litter.young.saturating_sub(1);
        if let Some(mother) = sim.world.ranch.animals.get_mut(&id) {
            mother.carrying = (litter.young > 0).then_some(litter);
        }
    }
    while let Some((species, home)) = arrival(sim) {
        sim.world.ranch.trust.remove(&species);
        let (animal, before) = arrive(&content, &mut sim.world, species, None, home);
        sink.push(Event::Ranch(RanchEvent::Joined { animal }));
        coats::tell(&sim.world, animal, before, sink);
    }
}

/// The trust won of `species`, and what it takes.
#[must_use]
pub fn trust(content: &Content, world: &World, species: SpeciesId) -> (u32, u32) {
    let need = content.species.get(species).trust;
    let won = world.ranch.trust.get(&species).copied().unwrap_or(0);
    (won.min(need), need)
}

/// A success won some trust of `species`: never more than it takes.
pub(super) fn win(content: &Content, world: &mut World, species: SpeciesId) {
    let need = content.species.get(species).trust;
    if need > 0 {
        let won = world.ranch.trust.entry(species).or_insert(0);
        *won = won.saturating_add(1).min(need);
    }
}

/// The Ranching at which one more trait has a place, if there is one.
#[must_use]
pub fn next_place(content: &Content, world: &World) -> Option<Pts> {
    let t = &content.tuning.ranch;
    let skill = world.skill(t.skill);
    t.traits.iter().copied().find(|&at| skill < at)
}
