//! The body: stamina, hunger, nutrition, rest and wounds healing; eating and the larder.
//!
//! Declared by ticket 0201 as a stub (`docs/architecture.md` §3); filled by
//! its system's ticket (§2.1). Ticket 0205 adds what the action engine
//! pays (stamina and hunger, §10.4) and the length of a rest; regeneration,
//! food, the larder and wounds come with the body's tickets.

use serde::{Deserialize, Deserializer, Serialize};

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
}

impl Default for Body {
    /// A new character: rested and fed.
    fn default() -> Body {
        Body {
            stamina: Ql::MAX,
            hunger: Ql::ZERO,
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
}

impl BodyTuning {
    /// A rest's length when content doesn't say: four minutes (design
    /// `actions-and-time.md` §5: 25 stamina a minute until full).
    pub const REST: u32 = 4 * 60 * 60;

    fn default_rest() -> u32 {
        Self::REST
    }
}

impl Default for BodyTuning {
    fn default() -> BodyTuning {
        BodyTuning { rest: Self::REST }
    }
}

/// A duration as content writes it, in steps (at least 1).
fn steps<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    Dec::<Steps>::deserialize(d).map(|s| s.0.clamp_u32().max(1))
}

/// This system's clocks in the time loop: none yet.
pub(crate) const HOOKS: Hooks = Hooks::IDLE;

/// Applies `cmd`. The stub's command enum has no variant, so nothing
/// reaches here; its ticket refuses with `Refusal::NotYet` until it lands.
pub(crate) fn apply(_sim: &mut Sim, cmd: &BodyCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {}
}
