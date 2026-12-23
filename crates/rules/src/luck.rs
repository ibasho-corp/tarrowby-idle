//! Luck (`docs/architecture.md` §8): five seeded streams kept in the state,
//! and helpers that turn one raw draw into a hit, a value or a pick.
//!
//! **Fixed counts.** Each kind of event draws the same number of raw
//! `u32`s every time, used or not, so adding a roll to one kind of event
//! never shifts another's luck:
//!
//! | Event | Draws | Slots |
//! |---|---|---|
//! | a work completion | 6 | success, quality, rarity tier, double or given back, an output's chance, its count |
//! | a unit burnt in a station | 2 | success, quality and count |
//! | a swing | 4 | |
//! | a loot roll | 2 per roll | |
//! | a wait for a lucky moment | 1 | |
//! | a kill with a lucky moment | 1 more, of `rng.rarity` | rarity tier |
//! | a spawn | 2 | |
//!
//! A completion's rarity and failure kind are drawn and not used yet.
//!
//! The helpers' outputs for the first 200 draws of three seeds are frozen
//! in `tests/luck.rs`: changing one is a save version change.

use serde::{Deserialize, Serialize};
use shuyi_core::SimRng;

use crate::units::Chance;

/// Raw draws of a work completion.
pub const WORK_DRAWS: usize = 6;
/// Raw draws of a swing.
pub const SWING_DRAWS: usize = 4;
/// Raw draws of each loot roll.
pub const LOOT_DRAWS_PER_ROLL: usize = 2;
/// Raw draws of a wait for a lucky moment.
pub const SPARK_DRAWS: usize = 1;
/// Raw draws of a unit burnt in a station.
pub const BURN_DRAWS: usize = 2;
/// Draws for a dressing or a salve used (from `rng.world`): whether it goes on well.
pub const CURE_DRAWS: usize = 1;
/// Raw draws of a spawn.
pub const SPAWN_DRAWS: usize = 2;

/// The world's five luck streams, one per purpose, so a roll added to one
/// system never shifts another's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Rngs {
    /// Work completions: success, quality, rarity tier, failure kind.
    pub work: SimRng,
    /// The waits between lucky moments, and what no work rolls of rarity.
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

/// Exactly `N` raw draws, taken whether used or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draws<const N: usize>(pub [u32; N]);

/// Takes `N` raw draws from `rng`, in order.
pub fn draws<const N: usize>(rng: &mut SimRng) -> Draws<N> {
    Draws(std::array::from_fn(|_| rng.next_u32()))
}

/// Whether raw draw `x` hits chance `p`: `x` scaled to parts per billion
/// by multiply-shift, below `p`. Bias under 1 in 4e9; frozen.
#[must_use]
pub fn ppb_hit(x: u32, p: Chance) -> bool {
    (u64::from(x) * u64::from(Chance::ONE.0)) >> 32 < u64::from(p.0)
}

/// A value in `lo..=hi` (either order) from raw draw `x`, by
/// multiply-shift.
#[must_use]
pub fn span(x: u32, lo: u64, hi: u64) -> u64 {
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    let width = u128::from(hi - lo) + 1;
    let offset = (u128::from(x) * width) >> 32;
    // offset < width, so lo + offset <= hi.
    lo + u64::try_from(offset).unwrap_or(0)
}

/// An index into `weights`, each picked in proportion to its weight, from
/// raw draw `x` by multiply-shift over the total. `None` when the total is
/// 0; a weight of 0 is never picked. One 32-bit draw resolves totals up
/// to 2^32 exactly; past that the last few units are never reached.
#[must_use]
pub fn pick_weighted(x: u32, weights: &[u32]) -> Option<usize> {
    let total: u64 = weights.iter().map(|&w| u64::from(w)).sum();
    if total == 0 {
        return None;
    }
    let target = (u128::from(x) * u128::from(total)) >> 32;
    let mut sum: u128 = 0;
    weights.iter().position(|&w| {
        sum += u128::from(w);
        target < sum
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_take_exactly_n() {
        let mut a = SimRng::new(3);
        let mut b = SimRng::new(3);
        let six: Draws<6> = draws(&mut a);
        let one: [u32; 6] = std::array::from_fn(|_| b.next_u32());
        assert_eq!(six.0, one);
        assert_eq!(a.next_u32(), b.next_u32());
    }

    #[test]
    fn ppb_hit_edges() {
        assert!(!ppb_hit(0, Chance::ZERO));
        assert!(!ppb_hit(u32::MAX, Chance::ZERO));
        assert!(ppb_hit(0, Chance::ONE));
        assert!(ppb_hit(u32::MAX, Chance::ONE));
        assert!(ppb_hit(0, Chance(1)));
        assert!(!ppb_hit(u32::MAX / 2 + 1, Chance(500_000_000)));
        assert!(ppb_hit(u32::MAX / 2 - 1, Chance(500_000_000)));
    }

    #[test]
    fn span_covers_the_range() {
        assert_eq!(span(0, 3, 7), 3);
        assert_eq!(span(u32::MAX, 3, 7), 7);
        assert_eq!(span(u32::MAX, 7, 3), 7);
        assert_eq!(span(12345, 5, 5), 5);
        assert_eq!(span(u32::MAX, 0, u64::MAX), u64::MAX - u64::from(u32::MAX));
        assert_eq!(span(0, 0, u64::MAX), 0);
        let mut seen = [false; 5];
        let mut rng = SimRng::new(9);
        for _ in 0..1_000 {
            let v = span(rng.next_u32(), 10, 14);
            assert!((10..=14).contains(&v));
            seen[usize::try_from(v - 10).unwrap()] = true;
        }
        assert_eq!(seen, [true; 5]);
    }

    #[test]
    fn pick_weighted_skips_zero_and_empty() {
        assert_eq!(pick_weighted(5, &[]), None);
        assert_eq!(pick_weighted(5, &[0, 0]), None);
        assert_eq!(pick_weighted(0, &[0, 3, 0]), Some(1));
        assert_eq!(pick_weighted(u32::MAX, &[0, 3, 0]), Some(1));
        assert_eq!(pick_weighted(0, &[1, 1]), Some(0));
        assert_eq!(pick_weighted(u32::MAX, &[1, 1]), Some(1));
        // Past 2^32 in all, the last units can't be reached by one 32-bit draw.
        assert_eq!(pick_weighted(u32::MAX, &[u32::MAX, u32::MAX, 1]), Some(1));
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]
        #[test]
        fn ppb_hit_rate_is_close_to_the_chance(seed in 0u64..1_000, p in 0u32..=1_000_000_000) {
            let mut rng = SimRng::new(seed);
            let n: u64 = 20_000;
            let hits = (0..n).filter(|_| ppb_hit(rng.next_u32(), Chance(p))).count() as u64;
            // Hits per billion against p: within 2% (over four sigma at n = 20,000).
            let rate = hits * 1_000_000_000 / n;
            proptest::prop_assert!(rate.abs_diff(u64::from(p)) <= 20_000_000, "{rate} vs {p}");
        }
    }

    #[test]
    fn streams_differ() {
        let r = Rngs::new(1);
        let mut firsts = [
            r.work.clone().next_u32(),
            r.rarity.clone().next_u32(),
            r.loot.clone().next_u32(),
            r.combat.clone().next_u32(),
            r.world.clone().next_u32(),
        ];
        firsts.sort_unstable();
        assert!(firsts.windows(2).all(|w| w[0] != w[1]));
    }
}
