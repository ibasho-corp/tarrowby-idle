//! The skeleton's promises (ticket 0201): commands round-trip through RON,
//! every system not built yet refuses with `NotYet` and changes nothing,
//! and only time moves the world.

use proptest::prelude::*;
use rules::content::fixtures;
use rules::state::{ImproveStep, Until};
use rules::{ActionId, Command, InstanceId, Ql, Refusal, Sim, Steps, TagId, ToolKind};
use shuyi_core::TurnRules;

fn sim() -> Sim {
    Sim::new(fixtures::tiny(), 7)
}

fn round_trip(command: &Command) -> Result<Command, String> {
    let text = ron::to_string(command).map_err(|e| e.to_string())?;
    ron::from_str(&text).map_err(|e| e.to_string())
}

#[test]
fn stub_commands_round_trip_through_ron() {
    for command in [
        Command::Advance { steps: 60 },
        Command::Away { seconds: 3_600 },
        Command::CatchUp { steps: 600 },
        Command::Start {
            action: ActionId(3),
            target: Some(InstanceId(9)),
            until: Until::QlAtLeast(Ql(500_000)),
        },
        Command::Start {
            action: ActionId(0),
            target: None,
            until: Until::Count(10),
        },
        Command::Stop,
    ] {
        assert_eq!(round_trip(&command), Ok(command));
    }
}

#[test]
fn every_system_not_built_yet_refuses_and_changes_nothing() {
    for command in [
        Command::Away { seconds: 3_600 },
        Command::CatchUp { steps: 600 },
        Command::Start {
            action: ActionId(0),
            target: None,
            until: Until::Forever,
        },
        Command::Stop,
    ] {
        let mut sim = sim();
        let before = sim.world.clone();
        assert_eq!(sim.check(&command), Err(Refusal::NotYet), "{command:?}");
        assert_eq!(sim.apply(&command), Err(Refusal::NotYet), "{command:?}");
        assert_eq!(sim.world, before, "{command:?} changed the world");
    }
}

#[test]
fn advance_moves_time_only() {
    let mut sim = sim();
    let before = sim.world.clone();
    assert_eq!(sim.check(&Command::Advance { steps: 90 }), Ok(()));
    assert_eq!(sim.world, before, "check changed the world");
    let events = sim.apply(&Command::Advance { steps: 90 }).unwrap();
    assert_eq!(events, Vec::new());
    sim.apply(&Command::Advance { steps: 30 }).unwrap();
    assert_eq!(sim.world.now, Steps(120));
    let mut moved = before;
    moved.now = Steps(120);
    assert_eq!(sim.world, moved);
}

#[test]
fn legal_commands_all_pass_check_and_the_game_never_ends() {
    let sim = sim();
    for command in sim.legal_commands() {
        assert_eq!(sim.check(&command), Ok(()), "{command:?}");
    }
    assert!(sim.outcome().is_none());
}

#[test]
fn improve_steps_round_trip() {
    for step in [
        ImproveStep::Tool(ToolKind(2)),
        ImproveStep::Material(TagId(5)),
    ] {
        let text = ron::to_string(&step).unwrap();
        assert_eq!(ron::from_str::<ImproveStep>(&text).unwrap(), step);
    }
}

proptest! {
    #[test]
    fn time_commands_round_trip(steps in any::<u32>(), seconds in any::<u64>()) {
        for command in [
            Command::Advance { steps },
            Command::Away { seconds },
            Command::CatchUp { steps },
        ] {
            prop_assert_eq!(round_trip(&command), Ok(command));
        }
    }

    #[test]
    fn check_never_panics(action in any::<u16>(), count in any::<u32>(), steps in any::<u32>()) {
        let sim = sim();
        let _ = sim.check(&Command::Start {
            action: ActionId(action),
            target: None,
            until: Until::Count(count),
        });
        let _ = sim.check(&Command::CatchUp { steps });
    }
}
