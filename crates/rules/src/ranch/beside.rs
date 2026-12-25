//! The beast beside the character, and the animal in harness.
//!
//! One beast goes along to every fight. Nothing hurts it. It strikes at its
//! own pace while a foe stands, before the character's swing in the same
//! step:
//!
//! ```text
//! effective = Ranching x 0.6 + vigor x 0.3 + its kind's edge
//! chance    = success(effective - the foe's defense), 1% to 99%
//! damage    = a draw in its range x (0.7 + vigor x 0.006) x bond x traits x coats
//!             x (1 - the foe's armour)                       one product, one floor
//! ```
//!
//! A strike draws exactly [`STRIKE_DRAWS`] from the ranch's luck, used or not,
//! and trains Ranching as an attempt of its own length does.

use std::sync::Arc;

use shuyi_core::timer::Countdown;

use crate::combat;
use crate::content::Content;
use crate::content::kinds::animal::BeastDef;
use crate::event::{Event, Sink};
use crate::ids::AnimalId;
use crate::luck::{ppb_hit, span};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Chance, Mult, Pts, Ql, apply_mults};
use crate::work::check;
use crate::work::gain::{self, Basis, Gains};

use super::{Animal, REFUSED_NOT_THAT_ONE, RanchEvent, VIGOR, animal_of, breed, coats, herd, kind};

/// Raw draws of a strike: whether it hits, and how hard.
pub const STRIKE_DRAWS: usize = 2;
/// The quarters of a strike the bond counts for one.
const QUARTERS: u32 = 4;
/// The hundredths of a percent any horse in harness gives, and those of each
/// point of its vigor.
const PULLS: (i64, i64) = (200, 6);

/// The beast beside the character and how it fights.
#[must_use]
pub fn beast<'a>(
    content: &'a Content,
    world: &'a World,
) -> Option<(AnimalId, &'a Animal, &'a BeastDef)> {
    let id = world.ranch.beside?;
    let animal = world.ranch.animals.get(&id)?;
    Some((id, animal, kind(content, animal).beast.as_ref()?))
}

/// The bond of `animal`, 0 to 100.
#[must_use]
pub fn bond(content: &Content, animal: &Animal) -> Pts {
    let strikes = i64::from(animal.bond) * i64::from(Pts::SCALE / QUARTERS);
    content.tuning.ranch.bond.at(strikes)
}

/// What a beast's strike is against a foe of this defense and armour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strike {
    /// The chance it hits.
    pub hit: Chance,
    /// The least and the most wounds it deals.
    pub damage: (Ql, Ql),
    /// The steps between two.
    pub every: u32,
}

/// No foe to strike at: what a beast deals before armor takes any of it.
pub const NO_GUARD: (Pts, Mult) = (Pts::ZERO, Mult::ZERO);

/// The strike of `animal`, a beast that fights as `def` says, against a foe
/// with `defense` that takes `armour` off its blows.
#[must_use]
pub fn strike_of(
    content: &Content,
    world: &World,
    (animal, def): (&Animal, &BeastDef),
    (defense, armour): (Pts, Mult),
) -> Strike {
    let vigor = u32::from(animal.genes[VIGOR]);
    let taming = world.skill(content.tuning.ranch.skill);
    let eff = taming.0 / 10 * 6 + vigor * (Pts::SCALE / 10 * 3) + def.edge.0;
    // 1.0 with no bond, 1.5 with all of it.
    let bond = Mult::SCALE + bond(content, animal).0 / (Pts::MAX.0 / (Mult::SCALE / 2));
    let harder = herd::share(content, animal, |t| t.strikes) * u64::from(Mult::SCALE / 100);
    let mults = [
        Mult(7_000 + vigor * 60),
        Mult(bond),
        Mult(u32::try_from(harder).unwrap_or(Mult::SCALE)),
        coats::strikes(content, world, animal.species),
        Mult(Mult::SCALE.saturating_sub(armour.0)),
    ];
    let of = |ql: Ql| {
        let wounds = apply_mults(ql.0.into(), &mults);
        Ql(u32::try_from(wounds).unwrap_or(u32::MAX))
    };
    let margin = check::margin(Pts(eff), defense);
    Strike {
        hit: check::chance(&content.tuning.core, margin, false),
        damage: (of(def.damage.0), of(def.damage.1)),
        every: def.every,
    }
}

/// The clock of the first strike of `animal`.
pub(super) fn first_strike(content: &Content, animal: &Animal) -> Countdown {
    let beast = kind(content, animal).beast.as_ref();
    Countdown::new(beast.map_or(1, |b| b.every))
}

/// `RanchCmd::Beside`.
pub(super) fn take_along(sim: &mut Sim, id: Option<AnimalId>) -> Result<(), Refusal> {
    let strike = match id {
        None => Countdown::new(1),
        Some(id) => {
            let animal = animal_of(&sim.world, id)?;
            if kind(&sim.content, animal).beast.is_none() {
                return Err(Refusal::Rule(REFUSED_NOT_THAT_ONE));
            }
            first_strike(&sim.content, animal)
        }
    };
    sim.world.ranch.beside = id;
    sim.world.ranch.strike = strike;
    Ok(())
}

/// Steps until the beast's next strike; never with none, or while no foe
/// stands.
pub(super) fn next_due(sim: &Sim) -> u64 {
    let fights = sim.world.ranch.beside.is_some() && combat::foe(&sim.world).is_some();
    if fights {
        sim.world.ranch.strike.remaining().into()
    } else {
        u64::MAX
    }
}

/// Moves the strike's clock, while a foe stands.
pub(super) fn elapse(sim: &mut Sim, n: u64) {
    if next_due(sim) != u64::MAX {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        sim.world.ranch.strike.advance(n);
    }
}

/// The beast strikes the foe standing; one that dies of it is the
/// character's kill.
pub(super) fn strike(sim: &mut Sim, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    let world = &sim.world;
    let Some(((id, animal, def), foe)) = beast(&content, world).zip(combat::foe(world)) else {
        // One this content no longer knows as a beast: it stays at home.
        sim.world.ranch.beside = None;
        return;
    };
    let against = combat::guard_of(&content, foe, def.kind);
    let strike = strike_of(&content, world, (animal, def), against);
    let every = strike.every;
    let core = &content.tuning.core;
    let t = &content.tuning.ranch;
    let basis = Basis {
        base_gain: t.strike_gain,
        steps: every,
        skill: world.skill(t.skill),
        fail_gain: Mult::ZERO,
        lesson: content.creatures.get(foe.creature).lesson(),
    };
    let closer = herd::share(&content, animal, |t| t.bonds) * u64::from(QUARTERS) / 100;
    let [hits, hard] = breed::luck::<STRIKE_DRAWS>(&mut sim.world);
    let hit = ppb_hit(hits, strike.hit);
    let (lo, hi) = strike.damage;
    let wounds = if hit {
        Ql(u32::try_from(span(hard, lo.0.into(), hi.0.into())).unwrap_or(u32::MAX))
    } else {
        Ql::ZERO
    };
    let fed = crate::body::gain_mults(&content, &sim.world);
    let gained = gain::per_attempt(core, &basis, strike.hit, hit, &fed);
    let gains = Gains {
        skill: gained,
        pre_tool: gained,
        lesson: basis.lesson,
    };
    gain::award(&content, &mut sim.world, t.skill, None, gains, sink);
    let ranch = &mut sim.world.ranch;
    ranch.strike = Countdown::new(every);
    if let Some(animal) = ranch.animals.get_mut(&id) {
        let more = u32::try_from(closer).unwrap_or(QUARTERS);
        animal.bond = animal.bond.saturating_add(more);
    }
    sink.push(Event::Ranch(RanchEvent::Struck {
        hit,
        damage: wounds,
    }));
    if hit {
        combat::struck(sim, wounds, sink);
    }
}

/// `RanchCmd::Harness`.
pub(super) fn harness(sim: &mut Sim, id: Option<AnimalId>) -> Result<(), Refusal> {
    if let Some(id) = id {
        let animal = animal_of(&sim.world, id)?;
        if !kind(&sim.content, animal).pulls || !herd::is_grown(&sim.world, animal) {
            return Err(Refusal::Rule(REFUSED_NOT_THAT_ONE));
        }
    }
    sim.world.ranch.harness = id;
    Ok(())
}

/// The hundredths of a percent `animal` gives in harness.
#[must_use]
pub fn pulls(content: &Content, animal: &Animal) -> i64 {
    let traits = animal.traits.iter();
    let more: i64 = traits
        .map(|&t| i64::from(content.traits.get(t).pulls) * 10)
        .sum();
    PULLS.0 + PULLS.1 * i64::from(animal.genes[VIGOR]) + more
}

/// What the animal in harness gives, one line of [`crate::mods::lasting`].
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let ranch = &world.ranch;
    let pulling = ranch.harness.and_then(|id| ranch.animals.get(&id));
    let times = pulling.map(|a| pulls(content, a));
    let each = content.tuning.ranch.harness.iter();
    times
        .into_iter()
        .flat_map(move |times| each.clone().map(move |m| (m, times)))
}
