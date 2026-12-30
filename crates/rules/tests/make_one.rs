//! Make 1 (ticket 0707): one made, a miss tried again, and then back to the work it
//! took the place of.

use rules::content::fixtures;
use rules::state::{Activity, Until};
use rules::{ActionId, Command, Ql, Sim};
use shuyi_core::TurnRules;

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// A player who fells, with a saw and `logs` logs, played with `seed`.
fn feller(seed: u64, logs: u32) -> (Sim, ActionId, ActionId) {
    let mut sim = Sim::new(fixtures::tiny(), seed);
    let content = sim.content.clone();
    let action = |id: &str| there(content.actions.names.get(id));
    let item = |id: &str| there(content.items.find(id)).0;
    for tool in ["hatchet", "saw"] {
        sim.world.grant(&content, item(tool), 1, Ql(100_000));
    }
    let log = item("log_birch");
    sim.world.grant(&content, log, logs, Ql(200_000));
    (sim, action("fell_birch"), action("saw_plank_birch"))
}

fn start(sim: &mut Sim, action: ActionId, until: Until) {
    let start = Command::Start {
        action,
        target: None,
        until,
    };
    there(sim.apply(&start).ok());
}

/// The tries of `action` that worked and those that missed until something else runs.
fn played(sim: &mut Sim, action: ActionId) -> (u32, u32) {
    let out = sim.content.actions.get(action).outputs[0].item;
    let held = |sim: &Sim| {
        sim.world
            .bank
            .stacks_of(out)
            .map(|(_, s)| s.count)
            .sum::<u64>()
    };
    let (mut made, mut missed) = (0, 0);
    while sim.world.activity.action() == Some(action) {
        let (tries, had) = (sim.world.stats.completions, held(sim));
        there(sim.apply(&Command::Advance { steps: 1 }).ok());
        if sim.world.stats.completions > tries {
            *(if held(sim) > had {
                &mut made
            } else {
                &mut missed
            }) += 1;
        }
    }
    (made, missed)
}

#[test]
fn a_miss_tries_again_and_the_work_before_goes_on() {
    let mut again = 0;
    for seed in 0..40 {
        let (mut sim, fell, saw) = feller(seed, 200);
        start(&mut sim, fell, Until::Forever);
        start(&mut sim, saw, Until::Due);
        let (made, missed) = played(&mut sim, saw);
        assert_eq!(made, 1);
        again += missed;
        let on = matches!(&sim.world.activity, Activity::Working(work)
            if work.action == fell && work.until == Until::Forever);
        assert!(on, "{:?}", sim.world.activity);
    }
    assert!(again > 0, "some of them missed first");
}

#[test]
fn with_nothing_before_it_stops() {
    let (mut sim, _, saw) = feller(3, 200);
    start(&mut sim, saw, Until::Due);
    assert_eq!(played(&mut sim, saw).0, 1);
    assert!(sim.world.activity.is_idle());
}
