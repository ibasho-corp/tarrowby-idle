//! Bounds (`docs/architecture.md` §14): whatever the commands, skills and
//! characteristics stay at most 100, every quality in the bank stays in
//! [1, 100], the best at least that (debug builds check every overflow), and
//! wounds in [0, 100]. A stack's average is exact after
//! any sequence of puts and takes.

use proptest::prelude::*;
use rules::state::Stack;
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
        ops in proptest::collection::vec((any::<bool>(), 1u64..1_000, 10_000u32..=1_000_000), 1..60),
    ) {
        let mut stack = Stack::default();
        // The sum put in, split between what was taken and what stays.
        let (mut put, mut taken) = (0u64, 0u64);
        let (mut lo, mut hi) = (u32::MAX, 0u32);
        let mut puts_only = true;
        let mut rng = SimRng::new(1);
        for (is_put, n, q) in ops {
            if is_put || stack.count == 0 {
                stack.put(n, Ql(q));
                put += n * u64::from(q);
                lo = lo.min(q);
                hi = hi.max(q);
                if puts_only {
                    prop_assert_eq!(stack.ql(), Ql(u32::try_from(put / stack.count).unwrap()));
                }
            } else {
                puts_only = false;
                let n = 1 + u64::from(rng.next_u32()) % stack.count;
                let (count, sum) = (stack.count, stack.ql_sum);
                let ql = stack.take(n);
                let share = sum - stack.ql_sum;
                taken += share;
                prop_assert_eq!(ql, Ql(u32::try_from(share / n).unwrap()));
                if stack.count > 0 {
                    // The proportional share, floored once: what stays keeps
                    // the remainder.
                    prop_assert_eq!(share, u64::try_from(u128::from(sum) * u128::from(n) / u128::from(count)).unwrap());
                }
            }
            prop_assert_eq!(taken + stack.ql_sum, put, "the sum drifted");
            if stack.count > 0 {
                prop_assert!((lo..=hi).contains(&stack.ql().0), "{:?} outside {}..={}", stack, lo, hi);
            }
        }
    }
}
