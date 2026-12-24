//! The time laws with a fight running (ticket 0208): any split of a span
//! gives the same world; away equals live, and the report's kills and
//! deaths add up to the counters; conservation holds across kills, drops,
//! deaths and broken gear. Half the cases fight on content where the
//! character can die.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::fixtures::{TINY, tiny};
use rules::content::{Content, ContentFile};
use rules::{AreaId, Command, Event, ItemId, Ql, Sim, Sink, Steps};
use shuyi_core::TurnRules;

/// The tiny content with no defense and the flee line at 100, where fights end
/// in death, with focus, and with hardy foes that swing quicker.
fn deadly() -> Arc<Content> {
    static DEADLY: OnceLock<Arc<Content>> = OnceLock::new();
    DEADLY
        .get_or_init(|| {
            let plain = r#"[(target: Defense, op: Pct("20%"))]"#;
            assert!(TINY.contains(plain));
            let quick =
                r#"[(target: Defense, op: Pct("20%")), (target: SwingSpeed, op: Pct("-20%"))]"#;
            let text = TINY
                .replace(plain, quick)
                .replace("defense: \"30\"", "defense: \"0\"")
                .replace(
                    "flee_at: \"70\"",
                    "flee_at: \"100\", focus: (\"20s\", \"15%\")",
                );
            let file = ContentFile {
                path: "deadly.ron",
                text: &text,
            };
            Arc::new(Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}")))
        })
        .clone()
}

/// A world fighting at the edge of the wood, with `wounds` (in whole
/// points) to start, on the deadly content when `deadly`.
fn fighting(seed: u64, deadly_content: bool, wounds: u32) -> Sim {
    let content = if deadly_content { deadly() } else { tiny() };
    let mut sim = Sim::new(content, seed);
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    if let Err(r) = sim.apply(&engage) {
        panic!("engage refused: {r:?}");
    }
    sim.world.body.wounds = Ql(wounds * Ql::SCALE);
    sim
}

/// `n` cut at `cuts` (shares of `n` in millionths), in order.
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

/// Books what events produced and consumed, per item.
#[derive(Default)]
struct Ledger(BTreeMap<ItemId, i128>);

impl Sink for Ledger {
    fn push(&mut self, e: Event) {
        let (item, n) = match e {
            Event::Got { key, count, .. } => (key.item, i128::from(count)),
            Event::Made { item, .. } => (item, 1),
            Event::Used { key, count } => (key.item, -i128::from(count)),
            _ => return,
        };
        *self.0.entry(item).or_insert(0) += n;
        self.0.retain(|_, n| *n != 0);
    }
}

fn holdings(sim: &Sim) -> BTreeMap<ItemId, i128> {
    let mut held = BTreeMap::new();
    for (key, stack) in &sim.world.bank.stacks {
        *held.entry(key.item).or_insert(0) += i128::from(stack.count);
    }
    for instance in sim.world.bank.instances.values() {
        *held.entry(instance.item).or_insert(0) += 1;
    }
    held.retain(|_, n| *n != 0);
    held
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn any_split_of_a_fight_gives_the_same_world(
        seed in any::<u64>(),
        deadly in any::<bool>(),
        wounds in 0u32..70,
        n in 0u32..=1_000_000,
        cuts in proptest::collection::vec(0u32..=1_000_000, 0..24),
    ) {
        let mut whole = fighting(seed, deadly, wounds);
        let mut split = whole.clone();
        whole.apply(&Command::Advance { steps: n }).unwrap();
        for steps in pieces(n, &cuts) {
            split.apply(&Command::Advance { steps }).unwrap();
        }
        prop_assert_eq!(split.hash(), whole.hash());
        prop_assert_eq!(&split.world, &whole.world);
    }

    #[test]
    fn away_equals_live_in_a_fight(
        seed in any::<u64>(),
        deadly in any::<bool>(),
        wounds in 0u32..70,
        seconds in 0u64..20_000,
        cuts in proptest::collection::vec(0u32..=1_000_000, 0..12),
    ) {
        let mut live = fighting(seed, deadly, wounds);
        let mut away = live.clone();
        let start = live.world.clone();
        live.apply(&Command::Advance { steps: Steps::secs(seconds).clamp_u32() }).unwrap();
        away.apply(&Command::Away { seconds }).unwrap();
        let total = away.world.away.as_ref().map_or(0, |r| r.total.clamp_u32());
        let mut report = None;
        for steps in pieces(total, &cuts) {
            for e in away.apply(&Command::CatchUp { steps }).unwrap() {
                if let Event::AwayOver(r) = e {
                    report = Some(*r);
                }
            }
        }
        prop_assert_eq!(away.hash(), live.hash());
        let report = report.expect("a report");
        let end = &away.world;
        let kills: u64 = report.kills.values().map(|n| u64::from(*n)).sum();
        prop_assert_eq!(kills, end.stats.kills - start.stats.kills);
        prop_assert_eq!(u64::from(report.deaths), end.stats.deaths - start.stats.deaths);
        let got: u64 = report.got.values().map(|(n, _)| n).sum();
        prop_assert_eq!(got, end.stats.got - start.stats.got);
        prop_assert_eq!(report.made, end.stats.made - start.stats.made);
    }

    #[test]
    fn a_fight_conserves_items(
        seed in any::<u64>(),
        deadly in any::<bool>(),
        wounds in 0u32..70,
        steps in proptest::collection::vec(1u32..400_000, 1..6),
    ) {
        let mut sim = fighting(seed, deadly, wounds);
        let start = holdings(&sim);
        let mut ledger = Ledger::default();
        for n in steps {
            sim.apply_to(&Command::Advance { steps: n }, &mut ledger).unwrap();
            // Back in the fight whenever it stopped, as a player would.
            let _ = sim.apply_to(
                &Command::Fight(FightCmd::Engage { area: AreaId(0), creature: None }),
                &mut ledger,
            );
        }
        let mut expected = start;
        for (item, n) in ledger.0 {
            *expected.entry(item).or_insert(0) += n;
        }
        expected.retain(|_, n| *n != 0);
        prop_assert_eq!(expected, holdings(&sim));
    }
}
