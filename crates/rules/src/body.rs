//! The body: stamina, hunger, nutrition, rest and wounds healing; eating and the larder.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds what the action engine
//! pays (stamina and hunger, §10.4) and the length of a rest; ticket 0208
//! adds wounds and natural healing (§10.4, §10.5), the body's clock in the
//! time loop. Regeneration, food and the larder come with ticket T25.

use serde::{Deserialize, Deserializer, Serialize};
use shuyi_core::timer::Countdown;

use crate::content::Content;
use crate::event::Sink;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::time::Hooks;
use crate::units::{Dec, Ql, Steps};

/// What the player asks of this system: none yet.
#[expect(
    clippy::empty_enums,
    reason = "a stub: its system's ticket adds the commands"
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyCmd {}

/// This system's part of the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    /// Stamina, 0 to 100: each attempt costs its action's `stamina`; at 0
    /// the character rests until full.
    pub stamina: Ql,
    /// Hunger, 0 to 100: each attempt adds its action's `hunger`.
    pub hunger: Ql,
    /// Wounds, 0 to 100: foes' blows add them, natural healing takes them
    /// away; at 100 the character dies (combat, §10.5).
    pub wounds: Ql,
    /// Natural healing's clock: runs only while there are wounds, and
    /// heals `BodyTuning::heal_by` each time it runs out.
    pub heal: Countdown,
}

impl Default for Body {
    /// A new character: rested and fed.
    fn default() -> Body {
        Body {
            stamina: Ql::MAX,
            hunger: Ql::ZERO,
            wounds: Ql::ZERO,
            heal: Countdown::default(),
        }
    }
}

/// This system's tuning part.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyTuning {
    /// How long a rest from 0 stamina to full takes, in steps (content
    /// writes a duration: `"4m"`).
    #[serde(default = "BodyTuning::default_rest", deserialize_with = "steps")]
    pub rest: u32,
    /// How often natural healing heals, in steps (`"15s"`).
    #[serde(default = "BodyTuning::default_heal_every", deserialize_with = "steps")]
    pub heal_every: u32,
    /// The wounds natural healing takes away each time (`"1"`).
    #[serde(default = "BodyTuning::default_heal_by", deserialize_with = "ql")]
    pub heal_by: Ql,
}

impl BodyTuning {
    /// Natural healing's period when content doesn't say: 15 s (with
    /// `HEAL_BY`, 4 wounds a minute: design `combat.md` §7).
    pub const HEAL_EVERY: u32 = 15 * 60;
    /// The wounds natural healing takes away each time when content
    /// doesn't say: 1.
    pub const HEAL_BY: Ql = Ql(Ql::SCALE);

    fn default_heal_every() -> u32 {
        Self::HEAL_EVERY
    }

    fn default_heal_by() -> Ql {
        Self::HEAL_BY
    }

    /// A rest's length when content doesn't say: four minutes (design
    /// `actions-and-time.md` §5: 25 stamina a minute until full).
    pub const REST: u32 = 4 * 60 * 60;

    fn default_rest() -> u32 {
        Self::REST
    }
}

impl Default for BodyTuning {
    fn default() -> BodyTuning {
        BodyTuning {
            rest: Self::REST,
            heal_every: Self::HEAL_EVERY,
            heal_by: Self::HEAL_BY,
        }
    }
}

/// A duration as content writes it, in steps (at least 1).
fn steps<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    Dec::<Steps>::deserialize(d).map(|s| s.0.clamp_u32().max(1))
}

/// A quality-scaled amount as content writes it (`"1"`).
fn ql<'de, D: Deserializer<'de>>(d: D) -> Result<Ql, D::Error> {
    Dec::<Ql>::deserialize(d).map(|q| q.0)
}

/// The body's clock in the time loop: natural healing, while there are
/// wounds.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Steps until natural healing next heals; never without wounds.
fn next_due(sim: &Sim) -> u64 {
    let body = &sim.world.body;
    if body.wounds == Ql::ZERO {
        return u64::MAX;
    }
    u64::from(body.heal.remaining())
}

/// Moves natural healing's clock `n` steps (it runs only with wounds:
/// wounds change only at a firing or a command, so they are constant
/// inside a span).
fn elapse(sim: &mut Sim, n: u64) {
    let body = &mut sim.world.body;
    if body.wounds > Ql::ZERO {
        body.heal.advance(u32::try_from(n).unwrap_or(u32::MAX));
    }
}

/// Natural healing heals `heal_by`, and runs again while wounds are left.
fn fire(sim: &mut Sim, _sink: &mut dyn Sink) {
    let tuning = &sim.content.tuning.body;
    let body = &mut sim.world.body;
    body.wounds = body.wounds.sub_floor(tuning.heal_by);
    if body.wounds > Ql::ZERO {
        body.heal = Countdown::new(tuning.heal_every.max(1));
    }
}

/// Adds `by` wounds (at most 100). Natural healing's clock starts when it
/// isn't running, so a first wound heals a whole period later.
pub(crate) fn wound(content: &Content, world: &mut crate::state::World, by: Ql) {
    let body = &mut world.body;
    if by == Ql::ZERO {
        return;
    }
    body.wounds = body.wounds.add_capped(by);
    if body.heal.ready() {
        body.heal = Countdown::new(content.tuning.body.heal_every.max(1));
    }
}

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here; its ticket refuses with `Refusal::NotYet` until it lands.
pub(crate) fn apply(_sim: &mut Sim, cmd: &BodyCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}
