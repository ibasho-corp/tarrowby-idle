//! Sink invariance (`docs/architecture.md` §7.4): the state never reads a
//! sink, so the same commands into a `VecSink`, an `AwayReport` or
//! `Discard` give the same results and the same hash, and the same as
//! `TurnRules::apply`.

use proptest::prelude::*;
use rules::away::AwayReport;
use rules::event::Discard;
use rules::state::Until;
use rules::{ActionId, Command, Sim, VecSink};
use shuyi_core::TurnRules;

use super::working;

/// Commands that move time and the activity, away runs among them.
fn command() -> impl Strategy<Value = Command> {
    prop_oneof![
        3 => (0u32..20_000).prop_map(|steps| Command::Advance { steps }),
        2 => (0u16..8, 0u32..6).prop_map(|(a, n)| Command::Start {
            action: ActionId(a),
            target: None,
            until: if n == 5 { Until::Forever } else { Until::Count(n) },
        }),
        1 => Just(Command::Stop),
        1 => (0u64..600).prop_map(|seconds| Command::Away { seconds }),
        3 => (0u32..20_000).prop_map(|steps| Command::CatchUp { steps }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_sink_gives_the_same_world(
        seed in any::<u64>(),
        logs in 0u32..20,
        action in any::<u16>(),
        commands in proptest::collection::vec(command(), 0..40),
    ) {
        let start = working(seed, logs, action);
        let mut sims: [Sim; 4] = std::array::from_fn(|_| start.clone());
        let mut list = VecSink::new(0);
        let mut report = AwayReport::default();
        for c in &commands {
            let [by_apply, by_list, by_report, by_discard] = &mut sims;
            let r0 = by_apply.apply(c).map(|_| ());
            let r1 = by_list.apply_to(c, &mut list);
            let r2 = by_report.apply_to(c, &mut report);
            let r3 = by_discard.apply_to(c, &mut Discard);
            prop_assert_eq!(&r0, &r1);
            prop_assert_eq!(&r0, &r2);
            prop_assert_eq!(&r0, &r3);
            let hash = by_apply.hash();
            prop_assert_eq!(by_list.hash(), hash);
            prop_assert_eq!(by_report.hash(), hash);
            prop_assert_eq!(by_discard.hash(), hash);
        }
        prop_assert_eq!(&sims[0].world, &sims[2].world);
    }
}
