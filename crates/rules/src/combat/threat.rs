//! How strong a creature is for the character (ticket 0737): the one answer the
//! fight page shows as a word and a trap's setting is measured by.

use serde::{Deserialize, Serialize};

use super::{Fight, cost, cost_in, odds, pace, trap};
use crate::hunt;
use crate::ids::{CreatureId, PrefixId};
use crate::sim::Sim;
use crate::units::Steps;

/// How a creature measures up to the character: the wounds a kill of it is
/// expected to cost, against the wounds at which the character flees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Threat {
    /// Under a tenth of them.
    #[default]
    Easy,
    /// Under a third.
    Fair,
    /// Under all of them.
    Hard,
    /// All of them or more: the character flees before it falls.
    Deadly,
}

impl Threat {
    /// Every one, the least first.
    pub const ALL: [Threat; 4] = [Threat::Easy, Threat::Fair, Threat::Hard, Threat::Deadly];

    /// Its saved name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Threat::Easy => "easy",
            Threat::Fair => "fair",
            Threat::Hard => "hard",
            Threat::Deadly => "deadly",
        }
    }

    /// The threat of a saved name.
    #[must_use]
    pub fn named(name: &str) -> Option<Threat> {
        Self::ALL.into_iter().find(|threat| threat.name() == name)
    }

    /// The threat of a great beast that is beaten `odds` times in a hundred, in
    /// `steps`: it falls over several rounds, so what one costs says nothing.
    #[must_use]
    pub fn of_beast(odds: u8, steps: Option<u64>) -> Threat {
        let minutes = steps.map(|steps| steps / Steps::secs(60).0);
        match (odds, minutes) {
            (..30, _) | (_, None) => Threat::Deadly,
            (..75, _) => Threat::Hard,
            (_, Some(..10)) => Threat::Easy,
            (_, Some(..60)) => Threat::Fair,
            (_, Some(_)) => Threat::Hard,
        }
    }

    /// The threat of a kill costing `percent` of the flee line.
    #[must_use]
    pub const fn of(percent: u64) -> Threat {
        match percent {
            0..10 => Threat::Easy,
            10..35 => Threat::Fair,
            35..100 => Threat::Hard,
            _ => Threat::Deadly,
        }
    }
}

/// The threat of `creature` with `prefix` to the character as it is; none with no
/// weapon. No trap is counted: it says whether one is used, which would else switch
/// itself off.
#[must_use]
pub fn threat(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>) -> Option<Threat> {
    if hunt::uniques::home(&sim.content, creature).is_some() {
        let odds = odds::bare(sim, creature)?;
        return Some(Threat::of_beast(odds, pace::to_beat_bare(sim, creature)));
    }
    Some(Threat::of(cost(sim, creature, prefix)?))
}

/// [`threat`] with the trap that would be used for it if it came now.
#[must_use]
pub fn trapped(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>) -> Option<Threat> {
    if hunt::uniques::home(&sim.content, creature).is_some() {
        let odds = odds::odds(sim, creature)?;
        return Some(Threat::of_beast(odds, pace::to_beat(sim, creature)));
    }
    let trap = trap::round(sim, (creature, prefix), 1);
    Some(Threat::of(cost_in(sim, (creature, prefix), trap)?))
}

/// [`threat`] of the foe that stands in `fight`, with the trap it is in.
#[must_use]
pub fn standing(sim: &Sim, fight: &Fight) -> Option<Threat> {
    let foe = fight.foe.as_ref()?;
    let met = (foe.creature, foe.prefix);
    if hunt::uniques::home(&sim.content, foe.creature).is_some() {
        return trapped(sim, foe.creature, foe.prefix);
    }
    let trap = trap::standing(&sim.content, fight);
    Some(Threat::of(cost_in(sim, met, trap)?))
}
