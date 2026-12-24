//! Bounties (`docs/design/combat.md` §12, ticket 0331): a board of
//! [`SLOTS`], each for a number of kills of one creature of a place that is
//! open. Every kill counts, however the fight was started, and the last one
//! pays at once, live and away alike. A new one takes its place after
//! [`WAIT`]; the player may swap one for another every [`SWAP_WAIT`].
//!
//! A draw takes exactly [`BOUNTY_DRAWS`] from `rng.world`, used or not:
//! `d[0]` the creature, `d[1]` how many. The newest place weighs three times,
//! the one before it twice.

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use super::CombatEvent;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::CreatureId;
use crate::luck::{draws, pick_weighted, span};
use crate::refusal::Refusal;
use crate::save::dto::{Loader, TimerDto};
use crate::sim::Sim;
use crate::state::World;
use crate::time::Hooks;
use crate::units::{Coins, Pts, Steps};

/// The bounties on the board.
pub const SLOTS: usize = 3;
/// The level of Fighting the board opens at.
pub const FROM: Pts = Pts::points(5);
/// How long a place on it stays empty.
pub const WAIT: u32 = 2 * 60 * 60 * 60;
/// How long until another can be swapped.
pub const SWAP_WAIT: Steps = Steps::secs(4 * 60 * 60);
/// What a bounty's pay is rounded up to.
const ROUND: u64 = 5;
/// The raw draws a new bounty takes.
pub const BOUNTY_DRAWS: usize = 2;
/// The creatures at the head of a place's list, which come often, and how
/// many of one a bounty asks for; then of the rest.
const COMMON: usize = 3;
const MANY: (u64, u64) = (12, 30);
const FEW: (u64, u64) = (6, 15);

/// The text key of a swap refused because the last was not long ago.
pub const REFUSED_SWAPPED: &str = "refused.swapped";

/// The text key of a swap refused because there is nothing else to ask for.
pub const REFUSED_NO_OTHER: &str = "refused.no_other_bounty";

/// A bounty: so many kills of a creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounty {
    /// The creature.
    pub creature: CreatureId,
    /// The kills so far.
    pub done: u32,
    /// The kills it asks for.
    pub of: u32,
}

/// A place on the board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    /// The bounty there, if there is one.
    pub bounty: Option<Bounty>,
    /// Until the next one comes: runs only while there is none.
    pub next: Countdown,
}

impl Bounty {
    /// What it pays.
    #[must_use]
    pub fn pays(&self, content: &Content) -> Coins {
        let each = content.creatures.get(self.creature).bounty.0;
        let sum = each.saturating_mul(u64::from(self.of));
        Coins(sum.div_ceil(ROUND).saturating_mul(ROUND))
    }
}

/// The board's clocks: the empty places'.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due: |sim| {
        let empty = sim.world.hunt.board.iter().filter(|s| s.bounty.is_none());
        let due = empty.map(|s| u64::from(s.next.remaining()));
        due.min().unwrap_or(u64::MAX)
    },
    elapse: |sim, n| {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let board = sim.world.hunt.board.iter_mut();
        for slot in board.filter(|s| s.bounty.is_none()) {
            slot.next.advance(n);
        }
    },
    fire: |sim, _| {
        for at in 0..sim.world.hunt.board.len() {
            let slot = sim.world.hunt.board[at];
            if slot.bounty.is_none() && slot.next.ready() {
                sim.world.hunt.board[at] = draw(sim);
            }
        }
    },
};

/// Fills the board for the first time, once the character fights well enough
/// and there is anything to ask for.
pub(crate) fn open(sim: &mut Sim) {
    if !sim.world.hunt.board.is_empty() || !super::fights_at(&sim.content, &sim.world, FROM) {
        return;
    }
    if asked_for(sim).is_empty() {
        return;
    }
    for _ in 0..SLOTS {
        let slot = draw(sim);
        sim.world.hunt.board.push(slot);
    }
}

/// The creatures a new bounty may ask for: of a place that is open, with a
/// price, and not on the board yet. Each with its weight and how many of it.
fn asked_for(sim: &Sim) -> Vec<(CreatureId, u32, (u64, u64))> {
    let content = &sim.content;
    let open = content.areas.iter();
    let open = open.filter(|(_, def)| sim.first_unmet(&def.requires).is_none());
    // The newest first: the one that asks for the most.
    let mut open: Vec<_> = open.map(|(_, def)| (def.level(), def)).collect();
    open.sort_by_key(|&(level, _)| std::cmp::Reverse(level));
    let on = |c| {
        let mut board = sim.world.hunt.board.iter().filter_map(|s| s.bounty);
        board.any(|b| b.creature == c)
    };
    let mut all = Vec::new();
    for (age, (_, def)) in open.into_iter().enumerate() {
        let near = 3 - u32::try_from(age.min(2)).unwrap_or(2);
        for (at, &(creature, weight)) in def.foes.iter().enumerate() {
            if weight > 0 && content.creatures.get(creature).bounty > Coins(0) && !on(creature) {
                let count = if at < COMMON { MANY } else { FEW };
                all.push((creature, near * weight, count));
            }
        }
    }
    all
}

/// A new bounty, or an empty place when there is nothing to ask for.
fn draw(sim: &mut Sim) -> Slot {
    let d = draws::<BOUNTY_DRAWS>(&mut sim.world.rng.world).0;
    let all = asked_for(sim);
    let weights: Vec<u32> = all.iter().map(|a| a.1).collect();
    let picked = pick_weighted(d[0], &weights).and_then(|i| all.get(i));
    let bounty = picked.map(|&(creature, _, (few, many))| Bounty {
        creature,
        done: 0,
        of: u32::try_from(span(d[1], few, many)).unwrap_or(1),
    });
    Slot {
        bounty,
        next: Countdown::new(WAIT),
    }
}

/// Counts a kill of `creature`; a bounty done pays, and its place empties.
pub(crate) fn killed(
    content: &Content,
    world: &mut World,
    creature: CreatureId,
    sink: &mut dyn Sink,
) {
    let mut paid = Vec::new();
    for slot in &mut world.hunt.board {
        let Some(bounty) = slot.bounty.as_mut().filter(|b| b.creature == creature) else {
            continue;
        };
        bounty.done = bounty.done.saturating_add(1);
        if bounty.done < bounty.of {
            continue;
        }
        let coins = bounty.pays(content);
        *slot = Slot {
            bounty: None,
            next: Countdown::new(WAIT),
        };
        paid.push(coins);
    }
    for coins in paid {
        pay(world, creature, coins, sink);
    }
}

/// Pays `coins` for `creature`; nothing for one that has no price.
pub(crate) fn pay(world: &mut World, creature: CreatureId, coins: Coins, sink: &mut dyn Sink) {
    if coins == Coins(0) {
        return;
    }
    world.coins = Coins(world.coins.0.saturating_add(coins.0));
    let delta = i64::try_from(coins.0).unwrap_or(i64::MAX);
    sink.push(Event::Coins { delta });
    sink.push(Event::Combat(CombatEvent::BountyPaid { creature, coins }));
}

/// `FightCmd::Swap`: another bounty in place `at`.
pub(crate) fn swap(sim: &mut Sim, at: u8) -> Result<(), Refusal> {
    let at = usize::from(at);
    let hunt = &sim.world.hunt;
    if hunt.board.get(at).is_none_or(|s| s.bounty.is_none()) {
        return Err(Refusal::Unknown);
    }
    if sim.world.now < hunt.swap_at {
        return Err(Refusal::Rule(REFUSED_SWAPPED));
    }
    // Drawn while the old one is still up, so never the same.
    let slot = draw(sim);
    if slot.bounty.is_none() {
        return Err(Refusal::Rule(REFUSED_NO_OTHER));
    }
    let hunt = &mut sim.world.hunt;
    hunt.board[at] = slot;
    hunt.swap_at = sim.world.now.plus(SWAP_WAIT.0);
    Ok(())
}

/// A place on the board, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlotDto {
    /// The creature asked for, by id; none in an empty place.
    pub creature: Option<String>,
    /// The kills so far.
    pub done: u32,
    /// The kills asked for.
    pub of: u32,
    /// Until the next bounty.
    pub next: TimerDto,
}

impl Slot {
    /// The place, saved.
    pub(crate) fn to_dto(self, content: &Content) -> SlotDto {
        let name = |b: Bounty| content.creatures.names.name(b.creature).to_owned();
        SlotDto {
            creature: self.bounty.map(name),
            done: self.bounty.map_or(0, |b| b.done),
            of: self.bounty.map_or(0, |b| b.of),
            next: TimerDto::of(self.next),
        }
    }

    /// The place back: a bounty for a creature this content lacks is gone,
    /// and another comes in its time.
    pub(crate) fn from_dto(dto: SlotDto, load: &mut Loader<'_>) -> Slot {
        let creature = dto.creature.and_then(|name| load.creature(&name));
        let next = if dto.next.length == 0 {
            Countdown::new(WAIT)
        } else {
            dto.next.countdown()
        };
        Slot {
            bounty: creature.map(|creature| Bounty {
                creature,
                done: dto.done,
                of: dto.of,
            }),
            next,
        }
    }
}
