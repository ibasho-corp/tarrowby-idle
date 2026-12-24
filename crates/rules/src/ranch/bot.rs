//! What a bot does on the ranch, by what the page shows (`crate::bots`).

use crate::command::Command;
use crate::content::Content;
use crate::ids::AnimalId;
use crate::sim::Sim;
use crate::state::{Until, World};
use crate::units::{Mult, Steps};

use super::{
    Animal, DEN, RanchCmd, VIGOR, breed, building, can_go, fits, herd, holds, next_pen, pens,
    place_for, places, price, to_fill, work,
};

/// The units waiting that are worth a round.
const WORTH_A_ROUND: u64 = 10;

/// An animal's numbers, summed: what a breeder looks at first.
fn sum(a: &Animal) -> u32 {
    a.genes.iter().map(|&g| u32::from(g)).sum()
}

/// The next thing a tidy keeper would do now, if anything.
#[must_use]
pub fn chore(sim: &Sim) -> Option<Command> {
    let (content, world) = (&*sim.content, &sim.world);
    if content.tuning.ranch.pens.is_empty() {
        return None;
    }
    let first = [build(content, world), beast(content, world)];
    let own = first.into_iter().flatten().next();
    let own = own.or_else(|| buy(content, world));
    let own = own.or_else(|| feed(content, world));
    let own = own.or_else(|| pair(content, world));
    let own = own.or_else(|| sell(content, world));
    let own = own.map(Command::Ranch);
    own.or_else(|| {
        let units: u64 = work::waiting(content, world).iter().map(|(_, n)| n).sum();
        let action = content.tuning.ranch.rounds?;
        let round = Command::Start {
            action,
            target: None,
            until: Until::Due,
        };
        (units >= WORTH_A_ROUND).then_some(round)
    })
    .filter(|c| shuyi_core::TurnRules::check(sim, c).is_ok())
}

/// The next pen, once everything it takes is there.
fn build(content: &Content, world: &World) -> Option<RanchCmd> {
    let cost = next_pen(content, world)?;
    let open = world.skill(content.tuning.ranch.skill) >= cost.level;
    let held = building(content, world, cost);
    (open && held.iter().all(|(_, need, have)| have >= need)).then_some(RanchCmd::BuildPen)
}

/// The strongest beast goes along.
fn beast(content: &Content, world: &World) -> Option<RanchCmd> {
    let den = super::of_home(world, DEN);
    let strength = |a: &Animal| {
        let def = super::kind(content, a).beast.as_ref();
        let each = def.map_or(0, |b| (b.damage.0.0 + b.damage.1.0) / b.every.max(1));
        (each, a.genes[VIGOR])
    };
    let best = den.max_by_key(|(_, a)| strength(a)).map(|(id, _)| id)?;
    (world.ranch.beside != Some(best)).then_some(RanchCmd::Beside { animal: Some(best) })
}

/// The first animals of the best kind it can afford, three times over: one
/// of each sex first, then females while half the pen is free.
fn buy(content: &Content, world: &World) -> Option<RanchCmd> {
    let ranching = world.skill(content.tuning.ranch.skill);
    let mut kinds: Vec<_> = content
        .species
        .iter()
        .filter(|(_, s)| s.sold && s.level <= ranching)
        .collect();
    kinds.sort_by_key(|(_, s)| std::cmp::Reverse(s.level));
    for (species, _) in kinds {
        let own = |a: &&Animal| a.species == species;
        let all: Vec<&Animal> = world.ranch.animals.values().filter(own).collect();
        let females = all.iter().filter(|a| a.female).count();
        let female = match (females, all.len() - females) {
            (0, _) => true,
            (_, 0) => false,
            (n, _) if n < 2 => true,
            _ => continue,
        };
        let cost = price(content, world, species, female);
        let rich = Mult(30_000).apply(cost.0) <= world.coins.0;
        let poor = world.ranch.animals.len() < 2 && cost <= world.coins;
        if let Some(pen) = place_for(content, world, species, None, true)
            && (rich || poor)
        {
            return Some(RanchCmd::Buy {
                pen,
                species,
                female,
            });
        }
    }
    None
}

/// Troughs that are low, while there is feed.
fn feed(content: &Content, world: &World) -> Option<RanchCmd> {
    let four_hours = Steps::secs(4 * 3_600).0;
    let low = |&pen: &u8| {
        let left = herd::fed_for(content, world, pen);
        left.is_some_and(|steps| steps < four_hours)
            && !to_fill(content, world, Some(pen)).0.is_empty()
    };
    let pen = pens(world).find(low)?;
    Some(RanchCmd::Feed { pen: Some(pen) })
}

/// The best female that can be paired and the best male for her, while a
/// place is free for the young.
fn pair(content: &Content, world: &World) -> Option<RanchCmd> {
    for pen in pens(world) {
        let Some(species) = holds(world, pen) else {
            continue;
        };
        let all = || {
            world
                .ranch
                .animals
                .iter()
                .filter(move |(_, a)| a.species == species)
        };
        let on_the_way = all().filter(|(_, a)| a.carrying.is_some()).count();
        if on_the_way > 0 || !fits(content, world, pen, species) {
            continue;
        }
        let can = |female: bool| {
            let mine = all().filter(move |(_, a)| a.female == female);
            let mine = mine.filter(|(_, a)| breed::cant_pair(content, world, a).is_none());
            mine.max_by_key(|(_, a)| sum(a)).map(|(id, _)| *id)
        };
        if let Some((mother, father)) = can(true).zip(can(false)) {
            return Some(RanchCmd::Pair { mother, father });
        }
    }
    None
}

/// The worst grown animal of a full pen, while two females and a male are left.
fn sell(content: &Content, world: &World) -> Option<RanchCmd> {
    pens(world).find_map(|pen| {
        let all: Vec<(AnimalId, &Animal)> = super::of_home(world, pen).collect();
        if all.len() < places(content, world, pen) {
            return None;
        }
        // As many as it buys are kept: two females and a male.
        let spare = |a: &Animal| {
            let like = all.iter().filter(|(_, b)| b.female == a.female).count();
            like > 1 + usize::from(a.female)
        };
        let free = all
            .iter()
            .filter(|(id, a)| can_go(world, *id) && spare(a) && herd::is_grown(world, a));
        let (animal, _) = free.min_by_key(|(_, a)| sum(a))?;
        Some(RanchCmd::Sell { animal: *animal })
    })
}
