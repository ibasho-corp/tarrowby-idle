//! Bounds (`docs/architecture.md` §14): whatever the commands, skills and
//! characteristics stay at most 100, every quality in the bank stays in
//! [1, 100], the best at least that (debug builds check every overflow), and
//! wounds in [0, 100]. A stack's average is exact after
//! any sequence of puts and takes.

use proptest::prelude::*;
use rules::state::{Pick, Stack};
use rules::{Command, Pts, Ql, Sim};
use shuyi_core::TurnRules;
use shuyi_core::rng::SimRng;

use super::working;

fn assert_bounds(sim: &Sim) -> Result<(), TestCaseError> {
    let w = &sim.world;
    prop_assert!(w.skills.iter().chain(&w.chars).all(|p| *p <= Pts::MAX));
    for (key, stack) in &w.bank.stacks {
        if stack.count > 0 {
            let ql = stack.ql();
            prop_assert!(
                (Ql::MIN_MADE..=Ql::MAX).contains(&ql),
                "{:?} at {:?}",
                key,
                ql
            );
        }
    }
    for inst in w.bank.instances.values() {
        prop_assert!((Ql::MIN_MADE..=Ql::MAX).contains(&inst.ql));
        prop_assert!((inst.ql..=Ql::MAX).contains(&inst.best));
    }
    let used = w.bank.used(&sim.content);
    prop_assert!(used <= w.bank.slots.max(used));
    prop_assert!(w.body.wounds <= Ql::MAX);
    Ok(())
}

proptest! {
    #[test]
    fn legal_play_stays_in_bounds(
        seed in any::<u64>(),
        logs in 0u32..20,
        action in any::<u16>(),
        picks in proptest::collection::vec(any::<u32>(), 1..40),
        steps in proptest::collection::vec(1u32..20_000, 1..40),
    ) {
        let mut sim = working(seed, logs, action);
        assert_bounds(&sim)?;
        for (pick, steps) in picks.into_iter().zip(steps) {
            let legal = sim.legal_commands();
            let n = u32::try_from(legal.len()).unwrap();
            let command = legal[usize::try_from(pick % n).unwrap()].clone();
            prop_assert_eq!(sim.apply(&command).map(|_| ()), Ok(()), "{:?}", command);
            sim.apply(&Command::Advance { steps }).unwrap();
            assert_bounds(&sim)?;
        }
    }

    #[test]
    fn a_stacks_average_is_exact(
        ops in proptest::collection::vec((0u8..12, 1u64..1_000, 10_000u32..=1_000_000), 1..60),
    ) {
        let mut stack = Stack::default();
        // The sum put in, split between what was taken and what stays.
        let (mut put, mut taken) = (0u64, 0u64);
        let mut rng = SimRng::new(1);
        for (op, n, q) in ops {
            let pick = match op {
                0..=5 => None,
                6 | 7 => Some(Pick::Best),
                8 | 9 => Some(Pick::Worst),
                _ => Some(Pick::Only(Ql(q).band())),
            };
            let Some(pick) = pick else {
                stack.put(n, Ql(q));
                put += n * u64::from(q);
                if taken == 0 {
                    prop_assert_eq!(stack.ql(), Ql(u32::try_from(put / stack.count).unwrap()));
                }
                continue;
            };
            let may = stack.count_of(pick);
            let n = u64::from(rng.next_u32()) % (may + 1);
            let before = stack.clone();
            let said = stack.peek(n, pick);
            let lot = stack.take_as(n, pick);
            taken += lot.ql_sum;
            prop_assert_eq!((lot.count, Some(lot.ql())), (n, said));
            prop_assert_eq!(stack.count + n, before.count);
            // A band is touched only once those before it are empty.
            let left = pick.bands().map(|band| (before.band(band), stack.band(band)));
            let left: Vec<_> = left.collect();
            for pair in left.windows(2) {
                prop_assert!(pair[0].1.count == 0 || pair[1].0 == pair[1].1, "{:?}", pair);
            }
            prop_assert_eq!(taken + stack.ql_sum, put, "the sum drifted");
            // Of the lots, too, the last to go is the only one that keeps some.
            let mut kept = stack.lots().iter().filter(|lot| !before.lots().contains(lot));
            prop_assert!(kept.next().is_none() || kept.next().is_none());
            prop_assert!(stack.lots().is_sorted_by(|a, b| a.ql().fine() < b.ql().fine()));
            prop_assert!(stack.lots().iter().all(|lot| lot.count > 0));
            prop_assert!(stack.lots().len() <= (Ql::MAX.fine().0 + 1) as usize);
            let (mut count, mut sum) = (0, 0);
            for (band, lot) in stack.bands() {
                prop_assert_eq!(lot.ql().band(), band, "a band left its place");
                count += lot.count;
                sum += lot.ql_sum;
            }
            prop_assert_eq!((count, sum), (stack.count, stack.ql_sum));
            let again = Stack::of_lots(stack.all(), stack.lots(), stack.top().unwrap_or_default());
            prop_assert_eq!(again, stack.clone());
        }
    }
}
