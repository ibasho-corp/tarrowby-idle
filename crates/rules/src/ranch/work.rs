//! The ranch's work: what an action needs of the herd, what the quality of
//! what it brings can be, and what a success does.
//!
//! All of it is ordinary work of the one engine. The rounds are work too:
//! each attempt empties one store, the fullest there is room for, as well as
//! its own work would have; with nothing left they are over, and the
//! character goes back to what they took the place of ([`crate::state::Until::Due`]).

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, HerdDef, Req};
use crate::event::{Event, Sink};
use crate::ids::{ActionId, AnimalId, ItemId, SpeciesId};
use crate::records;
use crate::refusal::Refusal;
use crate::state::{Rarity, StackKey, World};
use crate::units::{Mult, Ql};
use crate::work::check::Parts;
use crate::work::{Plan, REFUSED_NOTHING_DUE, familiarity, quality};

use super::{Animal, DEN, breed, herd, kind};

/// Whether `animal` is one `herd` is for: of its kinds, and for work that
/// brings something in, one that gives it.
fn is_for(content: &Content, herd: &HerdDef, animal: &Animal) -> bool {
    let of = herd.of.is_empty() || herd.of.contains(&animal.species);
    let gives = herd
        .store
        .is_none_or(|item| product(content, animal, item).is_some());
    animal.home != DEN && of && gives
}

/// Whether the work of `herd` can be done with animals of `species`: with
/// some of them, where only the females give what it brings in. The rounds
/// are of every pen, and of no kind.
#[must_use]
pub fn is_for_kind(content: &Content, herd: &HerdDef, species: SpeciesId) -> bool {
    let def = content.species.get(species);
    let of = herd.of.is_empty() || herd.of.contains(&species);
    let gives = |item: ItemId| def.gives.iter().any(|p| p.item == item);
    def.beast.is_none()
        && !herd.rounds
        && herd.tames.is_none()
        && of
        && herd.store.is_none_or(gives)
}

/// Which of the things `animal` gives is `item`.
fn product(content: &Content, animal: &Animal, item: ItemId) -> Option<usize> {
    let mut all = kind(content, animal).gives.iter();
    let n = all.position(|p| p.item == item)?;
    herd::gives(content, animal, n).then_some(n)
}

/// How many grown animals `herd` is for, of those it asks for.
#[must_use]
pub fn has(content: &Content, world: &World, herd: &HerdDef) -> (usize, usize) {
    let all = world.ranch.animals.values();
    let count = all
        .filter(|a| herd::is_grown(world, a) && is_for(content, herd, a))
        .count();
    (count, usize::from(herd.need))
}

/// A store to bring in: whose, which, and by what work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Next {
    animal: AnimalId,
    store: usize,
    item: ItemId,
}

/// The fullest store of what `herd` brings in (of anything, if it doesn't say)
/// among the animals it is for, of those that `fits` lets in.
fn fullest(
    content: &Content,
    world: &World,
    herd: &HerdDef,
    fits: impl Fn(&Next) -> bool,
) -> Option<Next> {
    let mut best: Option<(u32, Next)> = None;
    for (animal, store, item, _, full) in herd::waiting(content, world) {
        let own = herd.store.is_none_or(|only| only == item);
        let of = &world.ranch.animals[&animal];
        let next = Next {
            animal,
            store,
            item,
        };
        if !own || !is_for(content, herd, of) || !fits(&next) {
            continue;
        }
        if best.is_none_or(|(most, _)| full > most) {
            best = Some((full, next));
        }
    }
    best.map(|(_, next)| next)
}

/// The work that brings in `item`, by itself or from the herd: the first the
/// character has the level for, else the one that asks for the least. The
/// rounds bring in all that an owned animal gives, whatever the level.
fn work_of(content: &Content, world: &World, item: ItemId) -> Option<ActionId> {
    let gives = |def: &ActionDef| def.herd.as_ref().and_then(|h| h.store) == Some(item);
    let lacks = |def: &ActionDef| {
        let asks = def.requires.iter().filter_map(|r| match r {
            Req::Skill(skill, at) if world.skill(*skill) < *at => Some(*at),
            _ => None,
        });
        asks.max()
    };
    let all = content.actions_of_skill.get(&content.tuning.ranch.skill);
    let all = all.into_iter().flatten().copied();
    let all = all.filter(|&a| gives(content.actions.get(a)));
    all.min_by_key(|&a| lacks(content.actions.get(a)))
}

/// Whether the bank has room for `item` in either tier a quality of `ql`
/// falls in.
fn room(content: &Content, world: &World, item: ItemId, ql: (Ql, Ql)) -> bool {
    [ql.0, ql.1].iter().all(|&q| {
        let key = StackKey {
            tier: world.bank.tier_of(item, q),
            ..StackKey::common(item)
        };
        world.bank.has_room_for(content, key)
    })
}

/// What every store waiting comes to: each item with its units.
#[must_use]
pub fn waiting(content: &Content, world: &World) -> Vec<(ItemId, u64)> {
    let mut all: Vec<(ItemId, u64)> = Vec::new();
    for (_, _, item, units, _) in herd::waiting(content, world) {
        match all.iter_mut().find(|(i, _)| *i == item) {
            Some((_, n)) => *n += units,
            None if work_of(content, world, item).is_some() => all.push((item, units)),
            None => {}
        }
    }
    all
}

/// Shapes `plan`, an attempt of `action`, if it has to do with the herd: the animals it lacks,
/// the best the animal in hand can give, and for the rounds the store they
/// empty next.
pub(crate) fn shape(content: &Content, world: &World, action: ActionId, plan: &mut Plan) {
    let Some(herd) = &content.actions.get(action).herd else {
        return;
    };
    let (count, need) = has(content, world, herd);
    if count < need {
        plan.missing.push(Refusal::NoAnimal(action));
        return;
    }
    if herd.rounds {
        rounds(content, world, herd, plan);
        return;
    }
    if herd.store.is_none() {
        return;
    }
    let best = fullest(content, world, herd, |_| true);
    // With nothing waiting it is the animal that gives the best.
    let one = best.map(|next| &world.ranch.animals[&next.animal]);
    let all = world.ranch.animals.values();
    let mine = all.filter(|a| herd::is_grown(world, a) && is_for(content, herd, a));
    let limit = match one {
        Some(a) => Some(herd::limit(content, world, a)),
        None => mine.map(|a| herd::limit(content, world, a)).max(),
    };
    if let Some(limit) = limit {
        plan.target = plan.target.min(limit);
        plan.ql = quality::range(plan.target, plan.spread);
    }
}

/// The rounds' next attempt: as good as the store's own work would be.
fn rounds(content: &Content, world: &World, herd: &HerdDef, plan: &mut Plan) {
    match next_round(content, world, herd) {
        Ok((_, aim, spread)) => {
            plan.target = aim;
            plan.spread = spread;
            plan.ql = quality::range(aim, spread);
        }
        Err(why) => plan.missing.push(why),
    }
}

/// The store the rounds empty next, the quality they aim at there and its
/// spread: the fullest the bank has room for at the quality its own animal
/// gives.
fn next_round(
    content: &Content,
    world: &World,
    herd: &HerdDef,
) -> Result<(Next, Ql, (Mult, Mult)), Refusal> {
    let open = |next: &Next| work_of(content, world, next.item).is_some();
    if fullest(content, world, herd, open).is_none() {
        return Err(Refusal::Rule(REFUSED_NOTHING_DUE));
    }
    let made = |next: &Next| {
        let action = work_of(content, world, next.item)?;
        let def = content.actions.get(action);
        let core = &content.tuning.core;
        let fam = familiarity::level(core, familiarity::completions(world, action));
        let eff = Parts::of(content, world, def, None, fam).eff();
        let aim = quality::target(core, def, eff, None, Ql::ZERO);
        let limit = herd::limit(content, world, &world.ranch.animals[&next.animal]);
        Some((aim.min(limit), quality::spread(core, def, fam)))
    };
    let fits = |next: &Next| {
        let of = |(aim, spread)| room(content, world, next.item, quality::range(aim, spread));
        made(next).is_some_and(of)
    };
    let next = fullest(content, world, herd, fits);
    let found = next.and_then(|next| made(&next).map(|(aim, spread)| (next, aim, spread)));
    found.ok_or(Refusal::BankFull)
}

/// What a success of `def` does on the ranch: the store comes in at quality
/// `ql`, the animal that is worst off is looked after, trust is won.
pub(crate) fn done(
    content: &Content,
    world: &mut World,
    def: &ActionDef,
    ql: Ql,
    sink: &mut dyn Sink,
) {
    let Some(herd) = &def.herd else {
        return;
    };
    if herd.store.is_some() || herd.rounds {
        let next = if herd.rounds {
            // The one the quality was rolled for.
            let planned = next_round(content, world, herd);
            planned.ok().map(|(next, ..)| next)
        } else {
            fullest(content, world, herd, |next| {
                room(content, world, next.item, (ql, ql))
            })
        };
        if let Some(next) = next {
            let units = herd::empty(content, world, next.animal, next.store);
            let key = world.bank.put(next.item, Rarity::Common, units, ql);
            world.stats.got = world.stats.got.saturating_add(units);
            records::got(world, next.item, units, ql);
            let count = units;
            sink.push(Event::Got { key, count, ql });
        }
    }
    if herd.tends > 0 {
        let all = world.ranch.animals.iter();
        let mine = all.filter(|(_, a)| is_for(content, herd, a));
        let worst = mine.min_by_key(|(id, a)| (herd::condition(content, world, a), **id));
        if let Some(id) = worst.map(|(id, _)| *id) {
            herd::tend(content, world, id, herd.tends);
        }
    }
    if let Some(species) = herd.tames {
        breed::win(content, world, species);
    }
}

/// The quality of a success with no output of its own: the plan's, from the
/// same draw as any other's.
pub(crate) fn quality_of(plan: &Plan, x: u32) -> Ql {
    if plan.spread == (Mult::ZERO, Mult::ZERO) {
        return Ql::MIN_MADE;
    }
    quality::roll(plan.target, plan.spread, x)
}
