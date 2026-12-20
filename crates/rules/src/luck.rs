//! Luck (`docs/architecture.md` §8): five seeded streams kept in the state,
//! each event drawing a fixed count of raw numbers. Ticket 0202 adds the
//! draw helpers and their frozen goldens.

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;

/// The world's five luck streams, one per purpose, so a roll added to one
/// system never shifts another's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rngs {
    /// Work completions: success, quality, rarity tier, failure kind.
    pub work: SimRng,
    /// The gaps between rarity sparks.
    pub rarity: SimRng,
    /// Loot rolls.
    pub loot: SimRng,
    /// Swings in a fight.
    pub combat: SimRng,
    /// Everything else in the world: spawns, prefixes.
    pub world: SimRng,
}

impl Rngs {
    /// The five streams of a world made with `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Rngs {
        Rngs {
            work: SimRng::stream(seed, "work"),
            rarity: SimRng::stream(seed, "rarity"),
            loot: SimRng::stream(seed, "loot"),
            combat: SimRng::stream(seed, "combat"),
            world: SimRng::stream(seed, "world"),
        }
    }
}
