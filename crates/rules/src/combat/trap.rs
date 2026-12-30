//! Traps (ticket 0737, `docs/design/combat.md` §15): made at the forge, and set for
//! a foe as it comes.
//!
//! The player picks one kind and how strong a foe must be for it ([`Threat`], as the
//! fight page says it). Each foe that comes and is that strong uses up one, before
//! any arrow flies.
//!
//! ```text
//! by       = 50% + the trap's quality                      a cure's own rule
//! wounds   = its wounds x by, at most a quarter of the foe's health: it never kills,
//!            and leaves a hurt great beast its last point
//! slows    = each swing of the foe takes its share x by longer, until the fight is over
//! misses   = its blows x by, at least 1: so many of the foe's first swings miss
//! ```
//!
//! A trap draws nothing, so a fight with one draws what it does without. A swing that
//! misses for it still draws its own. A great beast that is hurt is met with a trap
//! only after a rest, as with arrows (`spawn::next`): coming back never wears it down.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use super::swing::Swing;
use super::threat::{Threat, threat};
use super::{CombatEvent, Fight, Foe, health};
use crate::content::Content;
use crate::content::kinds::item::TrapDef;
use crate::event::{Event, Sink};
use crate::ids::{CreatureId, ItemId, PrefixId};
use crate::medicine;
use crate::save::dto::Loader;
use crate::sim::Sim;
use crate::state::{Activity, Pick, Rarity, StackKey, World};
use crate::units::{Mult, Ql, Wounds};

/// A trap wounds a foe by at most one part in this many of its health.
pub const MOST: u32 = 4;

/// What the player said of traps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traps {
    /// The kind set; none: no trap is.
    pub item: Option<ItemId>,
    /// The least threat one is used for: [`Threat::Easy`] is every fight.
    pub from: Threat,
}

/// The foe standing is in a trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caught {
    /// The trap.
    pub item: ItemId,
    /// What it does still.
    pub does: TrapDef,
    /// Its quality: what it did at first is told by that.
    pub ql: Ql,
}

/// What a trap that does `def` does at quality `ql`, on a foe of any health.
#[must_use]
pub fn does(def: TrapDef, ql: Ql) -> TrapDef {
    let by = |n: u32| {
        let times = u64::try_from(medicine::times(ql)).unwrap_or(0);
        u32::try_from(u64::from(n) * times / 100).unwrap_or(u32::MAX)
    };
    match def {
        TrapDef::Wounds(ql) => TrapDef::Wounds(Ql(by(ql.0))),
        TrapDef::Slows(share) => TrapDef::Slows(Mult(by(share.0))),
        TrapDef::Misses(n) => TrapDef::Misses(by(n).max(1)),
    }
}

/// The stack the next trap comes from: of the kind picked.
#[must_use]
pub fn next(world: &World) -> Option<(StackKey, Ql)> {
    of(world, world.hunt.traps.item?)
}

/// The stack a trap of kind `item` comes from, and its quality: none that is locked. A
/// rare one is never used by itself.
#[must_use]
pub fn of(world: &World, item: ItemId) -> Option<(StackKey, Ql)> {
    let mut held = world.bank.stacks_of(item);
    held.find_map(|(key, stack)| {
        let free = !stack.locked && key.rarity == Rarity::Common;
        Some((key, stack.peek(1, Pick::Best).filter(|_| free)?))
    })
}

/// How many of the kind picked are left to use.
#[must_use]
pub fn left(world: &World) -> u64 {
    world.hunt.traps.item.map_or(0, |item| many(world, item))
}

/// How many traps of kind `item` there are to use.
#[must_use]
pub fn many(world: &World, item: ItemId) -> u64 {
    let held = of(world, item).and_then(|(key, _)| world.bank.stacks.get(&key));
    held.map_or(0, |stack| stack.count)
}

/// What the traps set do to a foe, on average over the rounds a great beast takes: what
/// a fight's odds, its time, its rating and its skill an hour are told with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Round {
    /// Its wounds from one, a round.
    pub wounds: u128,
    /// How much longer its swings take.
    pub slows: Mult,
    /// The swings that miss, in hundredths, a round.
    pub misses: u128,
}

impl Round {
    /// What a trap that `does` this does to a foe of `health` when `with` of `rounds`
    /// use one.
    fn of(does: TrapDef, health: Wounds, (with, rounds): (u64, u64)) -> Round {
        let part = |n: u32| u64::from(n) * with / rounds;
        let mut round = Round::default();
        match does {
            TrapDef::Wounds(by) => round.wounds = part(by.0.min(health.0 / MOST)).into(),
            TrapDef::Slows(share) => {
                round.slows = Mult(u32::try_from(part(share.0)).unwrap_or(u32::MAX));
            }
            TrapDef::Misses(n) => round.misses = part(n.saturating_mul(100)).into(),
        }
        round
    }

    /// The foe's swing `its`, as long as this makes it.
    pub(super) fn slowed(&self, mut its: Swing) -> Swing {
        let more = u32::try_from(self.slows.apply(its.steps.into()));
        its.steps = its.steps.saturating_add(more.unwrap_or(u32::MAX));
        its
    }

    /// Whether it does nothing.
    pub(super) fn is_none(&self) -> bool {
        *self == Round::default()
    }
}

/// What the trap the foe of `fight` is in did to it from its start; nothing with none.
pub(super) fn standing(content: &Content, fight: &Fight) -> Round {
    let (Some(caught), Some(foe)) = (fight.trap, &fight.foe) else {
        return Round::default();
    };
    let def = content.items.get(caught.item).trap;
    def.map_or_default(|def| Round::of(does(def, caught.ql), health(content, foe), (1, 1)))
}

/// The [`Round`] of `creature` with `prefix` over `rounds`, each of which uses up one as
/// long as they last; nothing if none is used for a foe of its threat.
pub(super) fn round(
    sim: &Sim,
    (creature, prefix): (CreatureId, Option<PrefixId>),
    rounds: u64,
) -> Round {
    let world = &sim.world;
    let traps = &world.hunt.traps;
    let (Some((key, ql)), rounds) = (next(world), rounds.max(1)) else {
        return Round::default();
    };
    let strong = || threat(sim, creature, prefix).is_some_and(|is| is >= traps.from);
    let def = sim.content.items.get(key.item).trap;
    let Some(def) = def.filter(|_| traps.from == Threat::Easy || strong()) else {
        return Round::default();
    };
    let foe = Foe {
        creature,
        prefix,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let with = left(world).min(rounds);
    Round::of(does(def, ql), health(&sim.content, &foe), (with, rounds))
}

/// The foe that just came to `fight`, `rested` if a rest is just over, walks into a trap
/// if the player has one set for a foe as strong.
pub(crate) fn set(sim: &mut Sim, (fight, rested): (&mut Fight, bool), sink: &mut dyn Sink) {
    fight.trap = None;
    let Some((key, _)) = next(&sim.world) else {
        return;
    };
    let Some(foe) = &fight.foe else {
        return;
    };
    let hurt = foe.wounds > Wounds::ZERO;
    if fight.is_beast(&sim.content, foe.creature) && hurt && !rested {
        return;
    }
    let (creature, prefix) = (foe.creature, foe.prefix);
    let from = sim.world.hunt.traps.from;
    if from > Threat::Easy {
        // Measured in the fight, as its page does: a camp's healers count.
        let now = Activity::Fighting(Box::new(fight.clone()));
        let was = std::mem::replace(&mut sim.world.activity, now);
        let is = threat(sim, creature, prefix);
        sim.world.activity = was;
        if is.is_none_or(|is| is < from) {
            return;
        }
    }
    let content = &sim.content;
    let Some(def) = content.items.get(key.item).trap else {
        return;
    };
    let ql = sim.world.bank.take(key, 1);
    sink.push(Event::Used { key, count: 1 });
    let mut does = does(def, ql);
    if let (TrapDef::Wounds(by), Some(foe)) = (&mut does, &mut fight.foe) {
        let health = health(content, foe);
        let left = health.less(foe.wounds).less(Wounds(Wounds::SCALE));
        *by = (*by).min(Ql((health.0 / MOST).min(left.0)));
        foe.wounds = foe.wounds.hurt(*by);
    }
    fight.trap = Some(Caught {
        item: key.item,
        does,
        ql,
    });
    if let Some(foe) = &mut fight.foe {
        foe.swing = Countdown::new(slowed(fight.trap, foe.swing.length()));
    }
    sink.push(Event::Combat(CombatEvent::Trapped {
        item: key.item,
        does,
    }));
    if next(&sim.world).is_none() {
        sink.push(Event::Combat(CombatEvent::NoTraps { item: key.item }));
    }
}

/// A foe's swing of `steps`, as long as the trap it is in makes it.
#[must_use]
pub fn slowed(trap: Option<Caught>, steps: u32) -> u32 {
    let Some(TrapDef::Slows(share)) = trap.map(|t| t.does) else {
        return steps;
    };
    let more = share.apply(steps.into());
    steps.saturating_add(u32::try_from(more).unwrap_or(u32::MAX))
}

/// Whether the foe of `fight`, which swings now, misses for the trap it is in: one swing
/// fewer is left to miss.
pub(super) fn misses(fight: &mut Fight) -> bool {
    let Some(TrapDef::Misses(left)) = fight.trap.as_mut().map(|t| &mut t.does) else {
        return false;
    };
    let missed = *left > 0;
    *left = left.saturating_sub(1);
    missed
}

/// A trap a foe is in, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaughtDto {
    /// The item id.
    pub item: String,
    /// What it does still.
    pub does: Option<TrapDef>,
    /// Its quality.
    pub ql: Ql,
}

impl CaughtDto {
    /// `trap`, saved.
    #[must_use]
    pub fn of(content: &Content, trap: Caught) -> CaughtDto {
        CaughtDto {
            item: content.items.names.name(trap.item).to_owned(),
            does: Some(trap.does),
            ql: trap.ql,
        }
    }

    /// The trap back; `None` if there is no such item now.
    pub fn back(self, load: &mut Loader<'_>) -> Option<Caught> {
        Some(Caught {
            item: load.item(&self.item)?,
            does: self.does?,
            ql: self.ql,
        })
    }
}
