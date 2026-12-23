//! Away equals live (`docs/architecture.md` §4.2, ADR-0004): `Away` of
//! `s` seconds then any `CatchUp` slices leave the world exactly as one
//! `Advance` of the credited steps (`min(s, cap)` seconds), and the report
//! the run closes with adds up to what the counters say happened.

use proptest::prelude::*;
use rules::state::Activity;
use rules::{Command, Event, Sim, Steps};
use shuyi_core::TurnRules;

use super::working;

/// `n` steps as slices cut at `cuts` (each a share of `n` in millionths),
/// in order; they add up to `n`.
fn slices(n: u32, cuts: &[u32]) -> Vec<u32> {
    let mut at: Vec<u32> = cuts
        .iter()
        .map(|c| u32::try_from(u64::from(n) * u64::from(*c) / 1_000_000).unwrap_or(n))
        .collect();
    at.push(0);
    at.push(n);
    at.sort_unstable();
    at.windows(2).map(|w| w[1] - w[0]).collect()
}

/// Opens a run of `seconds` on `sim` and catches it up in the slices cut
/// at `cuts`; says the report it closed with.
fn away_then_catch_up(
    sim: &mut Sim,
    seconds: u64,
    cuts: &[u32],
) -> Result<rules::away::AwayReport, String> {
    let show = |r: rules::Refusal| format!("{r:?}");
    sim.apply(&Command::Away { seconds }).map_err(show)?;
    let total = sim
        .world
        .away
        .as_ref()
        .ok_or("no run opened")?
        .total
        .clamp_u32();
    let mut report = None;
    for steps in slices(total, cuts) {
        // A cut at the very end leaves empty slices after the one that
        // closed the run: there is nothing left to catch up.
        if report.is_some() {
            if steps != 0 {
                return Err("the run closed early".into());
            }
            continue;
        }
        for e in sim.apply(&Command::CatchUp { steps }).map_err(show)? {
            if let Event::AwayOver(r) = e
                && report.replace(*r).is_some()
            {
                return Err("two reports".into());
            }
        }
    }
    if sim.world.away.is_some() {
        return Err("the run is still open".into());
    }
    report.ok_or_else(|| "no report".into())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn away_equals_live(
        seed in any::<u64>(),
        logs in 0u32..40,
        action in any::<u16>(),
        share in 0u64..=1_250,
        cuts in proptest::collection::vec(0u32..=1_000_000, 0..16),
    ) {
        let mut live = working(seed, logs, action);
        let mut away = live.clone();
        let cap = live.content.tuning.core.offline_cap;
        // Up to a quarter past the cap.
        let seconds = cap * share / 1_000;
        let credited = seconds.min(cap);
        let start = live.world.clone();

        live.apply(&Command::Advance { steps: Steps::secs(credited).clamp_u32() }).unwrap();
        let report = away_then_catch_up(&mut away, seconds, &cuts).map_err(TestCaseError::fail)?;

        prop_assert_eq!(away.world.now, live.world.now);
        prop_assert_eq!(away.hash(), live.hash());
        prop_assert_eq!(&away.world, &live.world);

        // The report adds up.
        let end = &away.world;
        prop_assert_eq!(report.credited, Steps::secs(credited));
        prop_assert_eq!(report.beyond_cap, Steps::secs(seconds - credited));
        prop_assert_eq!(report.from, start.now);
        prop_assert_eq!(report.activity_at_start, start.activity.action());
        prop_assert_eq!(report.completions, end.stats.completions - start.stats.completions);
        prop_assert_eq!(report.made, end.stats.made - start.stats.made);
        let got: u64 = report.got.values().map(|(n, _)| n).sum();
        let single = end.stats.made - start.stats.made;
        prop_assert_eq!(got, end.stats.got - start.stats.got + single);
        for (i, (a, b)) in start.skills.iter().zip(&end.skills).enumerate() {
            let id = rules::SkillId(u16::try_from(i).unwrap());
            if a == b {
                prop_assert!(!report.skills.contains_key(&id));
            } else {
                prop_assert_eq!(report.skills.get(&id), Some(&(*a, *b)));
            }
        }
        for (i, (a, b)) in start.chars.iter().zip(&end.chars).enumerate() {
            let id = rules::CharId(u16::try_from(i).unwrap());
            if a != b {
                prop_assert_eq!(report.chars.get(&id), Some(&(*a, *b)));
            }
        }

        // The stop, if any, is when live play stops too.
        if let Some((_, when)) = &report.stopped {
            let mut before = working(seed, logs, action);
            before.apply(&Command::Advance { steps: when.clamp_u32() - 1 }).unwrap();
            prop_assert!(!matches!(before.world.activity, Activity::Idle));
            before.apply(&Command::Advance { steps: 1 }).unwrap();
            prop_assert!(matches!(before.world.activity, Activity::Idle));
        } else {
            prop_assert_eq!(
                matches!(start.activity, Activity::Idle),
                matches!(end.activity, Activity::Idle)
            );
        }
    }
}
