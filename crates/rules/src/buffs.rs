//! Rested (`docs/design/actions-and-time.md`, tickets 0306, 0224): half as much
//! skill gain again for a while, earned by the time away past the cap by who owns a bed.
//! Timed buffs come with their ticket (`docs/architecture.md` §10.4).
//!
//! It drains only while the character works or fights, and not while the
//! player keeps it for later, a choice that holds from the next attempt or
//! swing on ([`settle`]). Nothing fires when it ends: the loop stops at
//! that step ([`HOOKS`]), and what completes after it gains as usual.

use serde::{Deserialize, Serialize};

use crate::body;
use crate::content::Content;
use crate::draughts::Draught;
use crate::ids::{InstanceId, ItemId};
use crate::rarity;
use crate::sim::Sim;
use crate::state::{Instance, World};
use crate::time::Hooks;
use crate::units::{Dec, Mult, Ql, Steps, mul_div};

/// The buffs on the character, and Rested.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buffs {
    /// The Rested left, in ten-thousandths of a step: fat makes a step cost
    /// less than one. Left out while there is none, so a world without it
    /// hashes as before it was.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rested: u64,
    /// Whether the player keeps it for later: the choice, which the next
    /// attempt, foe or swing goes by.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_rested: bool,
    /// Whether it is kept now: the choice as it was when what is being done
    /// started ([`settle`]), so changing it part way changes neither what
    /// that costs nor what it gives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// The blood draught at work (`crate::draughts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draught: Option<Draught>,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// How Rested is earned and what it gives.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RestedTuning {
    /// The seconds away past the cap for each second of it, with the best
    /// bed there can be.
    pub per_away: u32,
    /// The share of that the worst bed earns; quality makes up the rest.
    pub worst_bed: Dec<Mult>,
    /// The most there can be.
    pub cap: Dec<Steps>,
    /// What it multiplies skill gained by.
    pub gain: Dec<Mult>,
    /// How much slower it drains on a meal full of fat.
    pub fat: Dec<Mult>,
}

impl Default for RestedTuning {
    fn default() -> RestedTuning {
        RestedTuning {
            per_away: 6,
            worst_bed: Dec(Mult(5_000)),
            cap: Dec(Steps::secs(8 * 3_600)),
            gain: Dec(Mult(15_000)),
            fat: Dec(Mult(2_000)),
        }
    }
}

/// One step of Rested, in the units it is kept in.
const STEP: u64 = Mult::SCALE as u64;

/// The tag of what the character can sleep in.
// check-text: not player text, a tag
const BED: &str = "bed";

impl Buffs {
    /// Gives `steps` of Rested, past any cap: for the tools.
    #[cfg(feature = "cheats")]
    pub(crate) const fn rest(&mut self, steps: Steps) {
        self.rested = steps.0.saturating_mul(STEP);
    }

    /// The Rested left as time, rounded up.
    #[must_use]
    pub const fn rested_left(&self) -> Steps {
        Steps(self.rested.div_ceil(STEP))
    }
}

/// The player's choice holds from now: an attempt, a foe or a swing starts.
pub(crate) const fn settle(world: &mut World) {
    world.buffs.kept = world.buffs.keep_rested;
}

/// The player keeps Rested for later, or uses it: at once when nothing is
/// being done, else from the next attempt or swing on.
pub(crate) const fn keep(world: &mut World, on: bool) {
    world.buffs.keep_rested = on;
    if !body::busy(world) {
        settle(world);
    }
}

/// Whether `item` is a bed.
#[must_use]
pub fn is_bed(content: &Content, item: ItemId) -> bool {
    let tag = content.tags.get(BED);
    tag.is_some_and(|tag| content.items.get(item).tags.contains(&tag))
}

/// The best bed owned, if there is one: the highest quality with its tier's
/// help, then the first by `Singles::of_items`.
#[must_use]
pub fn bed<'a>(content: &Content, world: &'a World) -> Option<(InstanceId, &'a Instance)> {
    let owned = world.bank.instances.of_items(&content.uses.beds);
    // Of equal ones `max_by_key` says the last.
    let best = |(_, i): &(InstanceId, &Instance)| rarity::rank(content, i);
    owned.into_iter().rev().max_by_key(best)
}

/// Credits the Rested `beyond` past the cap gives; says how much came in.
pub(crate) fn earn(sim: &mut Sim, beyond: Steps) -> Steps {
    let bed = bed(&sim.content, &sim.world).map(|(_, bed)| (bed.ql, bed.rarity));
    let Some((ql, tier)) = bed else {
        return Steps(0);
    };
    let tuning = &sim.content.tuning.body.rested;
    let worst = u64::from(tuning.worst_bed.0.0);
    let better = STEP.saturating_sub(worst) * u64::from(ql.0) / u64::from(Ql::MAX.0);
    let each = u64::from(tuning.per_away.max(1));
    // In the units it is kept in: the share is one of them already.
    let gained = mul_div(beyond.0, worst + better, each);
    let gained = body::more(rarity::gives::bed(&sim.content, tier)).apply(gained);
    let cap = tuning.cap.0.0.saturating_mul(STEP);
    let buffs = &mut sim.world.buffs;
    let before = buffs.rested;
    buffs.rested = before.saturating_add(gained).min(cap).max(before);
    Steps((buffs.rested - before) / STEP)
}

/// What Rested multiplies skill gained by now: one without it, or while it
/// is kept.
#[must_use]
pub fn gain(content: &Content, world: &World) -> Mult {
    if world.buffs.rested == 0 || world.buffs.kept {
        return Mult::ONE;
    }
    content.tuning.body.rested.gain.0
}

/// What a step of work costs of it now: less on a meal with fat in it.
fn cost(sim: &Sim) -> u64 {
    let fat = body::meal_fat(&sim.content, &sim.world);
    let less = sim.content.tuning.body.rested.fat.0;
    let less = less.apply(u64::from(fat.0));
    STEP.saturating_sub(less).max(1)
}

/// Whether it drains now.
const fn drains(world: &World) -> bool {
    world.buffs.rested > 0 && !world.buffs.kept && body::busy(world)
}

/// This system's clock in the time loop: Rested running out.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire: |_, _| {},
};

fn next_due(sim: &Sim) -> u64 {
    if drains(&sim.world) {
        sim.world.buffs.rested.div_ceil(cost(sim))
    } else {
        u64::MAX
    }
}

fn elapse(sim: &mut Sim, n: u64) {
    if drains(&sim.world) {
        let spent = cost(sim).saturating_mul(n);
        let rested = &mut sim.world.buffs.rested;
        *rested = rested.saturating_sub(spent);
    }
}

/// A buff as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RawBuff {}

/// A buff, built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuffDef {}
