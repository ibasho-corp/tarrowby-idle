//! Coats: what a rare one is worth, and what a kind gives once each of its
//! coats was owned.
//!
//! The herd book keeps the coats owned of each kind ([`Seen::coats`]), so an
//! old save has its sets as it loads. A whole set is a row of
//! [`crate::mods::lasting`]: its kind's `set`, for good, whatever is sold
//! later.

use std::ops::Range;

use crate::content::Content;
use crate::content::kinds::animal::COATS;
use crate::event::{Event, Sink};
use crate::ids::{AnimalId, SpeciesId};
use crate::mods::{self, Modifier, Target};
use crate::state::World;
use crate::units::Mult;

use super::RanchEvent;

/// Every coat, plainest first.
#[must_use]
pub const fn all() -> Range<u8> {
    0..COATS
}

/// Whether an animal of `species` with this coat was ever owned.
#[must_use]
pub fn owned(world: &World, species: SpeciesId, coat: u8) -> bool {
    let line = world.ranch.book.get(&species);
    coat < COATS && line.is_some_and(|line| line.coats & (1 << coat) != 0)
}

/// How many of the coats of `species` were owned.
#[must_use]
pub fn count(world: &World, species: SpeciesId) -> u8 {
    let owned = all().filter(|&coat| owned(world, species, coat));
    u8::try_from(owned.count()).unwrap_or(COATS)
}

/// Whether each coat of `species` was owned.
#[must_use]
pub fn whole(world: &World, species: SpeciesId) -> bool {
    count(world, species) == COATS
}

/// What an animal's price is multiplied by for this coat.
#[must_use]
pub fn price(content: &Content, coat: u8) -> Mult {
    let prices = &content.tuning.ranch.coat_prices;
    prices.get(usize::from(coat)).copied().unwrap_or(Mult::ONE)
}

/// What the set of `species` gives, once it is whole.
fn of<'a>(
    content: &'a Content,
    world: &World,
    species: SpeciesId,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let whole = whole(world, species);
    let set = content.species.get(species).set.iter();
    set.filter(move |_| whole).map(|m| (m, 1))
}

/// What the whole sets give, one line of [`mods::lasting`].
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let kinds = world.ranch.book.keys();
    kinds.flat_map(|&species| of(content, world, species))
}

/// What the bonuses to one kind multiply by: those `is` accepts. Only a
/// kind's own `set` can name such a target (content can't write one), so its
/// line of [`mods::lasting`] is all there is to add up: a store is asked for
/// this many times in a day, and the whole list goes through the bank.
fn more(
    content: &Content,
    world: &World,
    species: SpeciesId,
    is: impl Fn(&Target) -> bool,
) -> Mult {
    mods::one_and_by(of(content, world, species), is)
}

/// What the bonuses multiply all that `species` gives by.
#[must_use]
pub fn gives(content: &Content, world: &World, species: SpeciesId) -> Mult {
    let own = |t: &Target| matches!(t, Target::Gives(s) if *s == species);
    more(content, world, species, own)
}

/// What the bonuses multiply the wounds a beast of `species` deals by.
#[must_use]
pub fn strikes(content: &Content, world: &World, species: SpeciesId) -> Mult {
    let own = |t: &Target| matches!(t, Target::Strikes(s) if *s == species);
    more(content, world, species, own)
}

/// Says that animal `id`, which just came, has a coat never owned `before`
/// (the book's coats then), if it has.
pub(super) fn tell(world: &World, id: AnimalId, before: u8, sink: &mut dyn Sink) {
    let Some(animal) = world.ranch.animals.get(&id) else {
        return;
    };
    let (species, coat) = (animal.species, animal.coat);
    if coat < COATS && before & (1 << coat) == 0 {
        sink.push(Event::Ranch(RanchEvent::Coat {
            species,
            coat,
            whole: whole(world, species),
        }));
    }
}
