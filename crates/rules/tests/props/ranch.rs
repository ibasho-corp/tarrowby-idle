//! The time laws with a ranch (ticket 0355): births, feed, stores, a fight
//! with a beast beside the character and rounds under way, in any slicing,
//! live or away.

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::fixtures::with_ranch;
use rules::ranch::RanchCmd;
use rules::state::Until;
use rules::{AnimalId, AreaId, Command, Ql, Sim, SpeciesId};
use shuyi_core::TurnRules;

/// What must be there in a test.
trait Sure<T> {
    fn sure(self) -> T;
}

impl<T> Sure<T> for Option<T> {
    fn sure(self) -> T {
        self.unwrap_or_else(|| panic!("nothing there"))
    }
}

impl<T, E: std::fmt::Debug> Sure<T> for Result<T, E> {
    fn sure(self) -> T {
        self.unwrap_or_else(|why| panic!("{why:?}"))
    }
}

// A yard of hens and sheep, some paired, fed for a while, and a dog that goes along.
fn yard(seed: u64, hay: u32, females: u8, does: u8) -> Sim {
    let mut sim = Sim::new(with_ranch(), seed);
    let content = sim.content.clone();
    sim.world.coins = rules::Coins(1_000_000);
    sim.world.skills.fill(rules::Pts::points(30));
    for (name, n) in [
        ("plank_birch", 30),
        ("nails", 30),
        ("shaft", 30),
        ("hay", hay),
    ] {
        let item = content.items.names.get(name).sure();
        if n > 0 {
            sim.world.grant(&content, item, n, Ql(200_000));
        }
    }
    let mut run = |cmd: RanchCmd| sim.apply(&Command::Ranch(cmd)).is_ok();
    for (pen, name) in [(0u8, "hen"), (1, "sheep")] {
        assert!(run(RanchCmd::BuildPen));
        let species: SpeciesId = content.species.names.get(name).sure();
        for n in 0..3u8 {
            let female = n > 0 && n <= females.max(1);
            run(RanchCmd::Buy {
                pen,
                species,
                female,
            });
        }
        let first = u32::from(pen) * 3;
        run(RanchCmd::Pair {
            mother: AnimalId(first + 1),
            father: AnimalId(first),
        });
    }
    run(RanchCmd::Feed { pen: None });
    let start = |name: &str, until| Command::Start {
        action: content.actions.names.get(name).sure(),
        target: None,
        until,
    };
    sim.apply(&start("tame_dog", Until::Forever)).sure();
    sim.apply(&Command::Advance { steps: 1_080 }).sure();
    let animal = Some(AnimalId(6));
    sim.apply(&Command::Ranch(RanchCmd::Beside { animal }))
        .sure();
    match does % 4 {
        0 => drop(sim.apply(&Command::Fight(FightCmd::Engage {
            area: AreaId(0),
            creature: None,
        }))),
        1 => drop(sim.apply(&start("groom", Until::Forever))),
        2 => drop(sim.apply(&start("gather_eggs", Until::Forever))),
        _ => {}
    }
    sim
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn any_split_of_a_day_gives_one_ranch(
        seed in any::<u64>(),
        hay in 0u32..60,
        females in 1u8..3,
        does in any::<u8>(),
        n in 0u32..=9_000_000,
        cuts in proptest::collection::vec(0u32..=1_000_000, 0..12),
    ) {
        let mut whole = yard(seed, hay, females, does);
        let mut split = whole.clone();
        whole.apply(&Command::Advance { steps: n }).unwrap();
        for steps in super::ground_pieces(n, &cuts) {
            split.apply(&Command::Advance { steps }).unwrap();
        }
        prop_assert_eq!(split.hash(), whole.hash());
    }

    #[test]
    fn away_is_as_live_on_the_ranch(
        seed in any::<u64>(),
        hay in 0u32..60,
        does in any::<u8>(),
        seconds in 1u64..43_200,
        at in 0u32..=1_000_000,
    ) {
        let mut live = yard(seed, hay, 2, does);
        let mut away = live.clone();
        let steps = u32::try_from(seconds * 60).unwrap();
        live.apply(&Command::Advance { steps }).unwrap();
        away.apply(&Command::Away { seconds }).unwrap();
        for steps in super::ground_pieces(steps, &[at]) {
            if away.world.away.is_some() {
                away.apply(&Command::CatchUp { steps }).unwrap();
            }
        }
        prop_assert_eq!(away.hash(), live.hash());
    }
}
