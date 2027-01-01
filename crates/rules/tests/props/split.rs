//! The split law (`docs/architecture.md` §4, ADR-0004): any partition of N
//! steps into `Advance`s gives the same state hash as one `Advance(N)`,
//! for N up to 2,000,000 (over nine hours), across completions, inputs
//! running out and stops.

use proptest::prelude::*;
use rules::Command;
use shuyi_core::TurnRules;

use super::working;

/// `n` steps as `Advance`s cut at `cuts` (each a share of `n` in
/// millionths), in order.
fn pieces(n: u32, cuts: &[u32]) -> Vec<u32> {
    let mut at: Vec<u32> = cuts
        .iter()
        .map(|c| u32::try_from(u64::from(n) * u64::from(*c) / 1_000_000).unwrap_or(n))
        .collect();
    at.push(0);
    at.push(n);
    at.sort_unstable();
    at.windows(2).map(|w| w[1] - w[0]).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_split_gives_the_same_hash(
        seed in any::<u64>(),
        logs in 0u32..40,
        action in any::<u16>(),
        n in 0u32..=2_000_000,
        cuts in proptest::collection::vec(0u32..=1_000_000, 0..24),
    ) {
        let mut whole = working(seed, logs, action);
        let mut split = whole.clone();
        whole.apply(&Command::Advance { steps: n }).unwrap();
        for steps in pieces(n, &cuts) {
            split.apply(&Command::Advance { steps }).unwrap();
        }
        prop_assert_eq!(split.world.now, whole.world.now);
        prop_assert_eq!(split.hash(), whole.hash());
        prop_assert_eq!(&split.world, &whole.world);
    }

    #[test]
    fn single_steps_match_one_advance(
        seed in any::<u64>(),
        logs in 0u32..4,
        action in any::<u16>(),
        n in 0u32..3_000,
    ) {
        let mut whole = working(seed, logs, action);
        let mut steps = whole.clone();
        whole.apply(&Command::Advance { steps: n }).unwrap();
        for _ in 0..n {
            steps.apply(&Command::Advance { steps: 1 }).unwrap();
        }
        prop_assert_eq!(steps.hash(), whole.hash());
    }
}

/// Advancing by nothing changes nothing, not even in a world no command has touched
/// yet, whose tools are not counted as plain copies (ticket 0766).
#[test]
fn no_steps_change_nothing() {
    // The found case, whose start is refused, and one with things put in since.
    for logs in [0, 3] {
        let before = working(0, logs, 2);
        let mut after = before.clone();
        assert_eq!(after.apply(&Command::Advance { steps: 0 }), Ok(Vec::new()));
        assert_eq!(after.hash(), before.hash(), "{logs}");
        assert_eq!(after.world, before.world, "{logs}");
        after
            .apply_to(&Command::Advance { steps: 0 }, &mut rules::event::Discard)
            .unwrap();
        assert_eq!(after.hash(), before.hash(), "{logs}");
        // The first step counts them.
        after.apply(&Command::Advance { steps: 1 }).unwrap();
        assert!(after.world.bank.instances.own().is_empty(), "{logs}");
    }
}
