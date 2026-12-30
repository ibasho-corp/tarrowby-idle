//! Parts that don't stack as an action's inputs (ticket 0211): a tool's
//! head is an instance in the bank, and assembling takes it: which one,
//! which it never takes, and what its quality does to the tool.

use rules::bank_cmd::BankCmd;
use rules::command::Holding;
use rules::content::fixtures::with_parts;
use rules::state::singles::address;
use rules::state::{Rarity, StackKey, Until};
use rules::work::Source;

use rules::{ActionId, Command, Event, InstanceId, ItemId, Ql, Refusal, Sim};
use shuyi_core::TurnRules;

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn fit(sim: &Sim) -> ActionId {
    match sim.content.actions.find("fit_saw") {
        Some((id, _)) => id,
        None => panic!("no action fit_saw"),
    }
}

/// A world with `planks` planks and a blade of each quality in `blades`.
fn world(planks: u64, blades: &[u32]) -> (Sim, Vec<InstanceId>) {
    let mut sim = Sim::new(with_parts(), 7);
    let (plank, blade) = (item(&sim, "plank_birch"), item(&sim, "saw_blade"));
    sim.world
        .bank
        .put(plank, Rarity::Common, planks, Ql(300_000));
    let content = sim.content.clone();
    let ids = blades
        .iter()
        .map(|&ql| {
            let id = InstanceId(sim.world.next_instance);
            sim.world.grant(&content, blade, 1, Ql(ql));
            id
        })
        .collect();
    (sim, ids)
}

/// Fits saws until one attempt has ended.
fn fit_once(sim: &mut Sim) -> Result<Vec<Event>, Refusal> {
    let action = fit(sim);
    let steps = sim.plan(action, None)?.steps;
    sim.apply(&Command::Start {
        action,
        target: None,
        until: Until::Count(1),
    })?;
    sim.apply(&Command::Advance { steps })
}

#[test]
fn a_head_and_a_shaft_make_a_tool_and_both_are_gone() {
    let mut made = 0;
    for seed in 0..20 {
        let (mut sim, _) = world(1, &[300_000]);
        sim.world.rng = rules::luck::Rngs::new(seed);
        let blade = item(&sim, "saw_blade");
        let plank = StackKey::common(item(&sim, "plank_birch"));
        let events = fit_once(&mut sim).unwrap();
        let success = events.contains(&Event::Completed {
            action: fit(&sim),
            success: true,
        });
        // A failure keeps the one blade and the one plank: half of one,
        // floored.
        for key in [StackKey::common(blade), plank] {
            let used = events.contains(&Event::Used { key, count: 1 });
            assert_eq!(used, success, "{events:?}");
        }
        assert_eq!(sim.world.bank.owns(blade), !success);
        assert_eq!(sim.world.bank.count(plank), u64::from(!success));
        assert_eq!(sim.world.stats.made, u64::from(success));
        made += sim.world.stats.made;
    }
    assert!((1..20).contains(&made), "{made} made");
}

/// The blade the plan would use, and its quality.
fn picked(sim: &Sim) -> Option<(Vec<InstanceId>, Ql)> {
    let blade = item(sim, "saw_blade");
    let plan = sim.plan(fit(sim), None).ok()?;
    let take = plan.takes.into_iter().find(|t| t.item == blade)?;
    match take.from {
        Source::Instances(ids) => Some((ids, take.ql)),
        Source::Stack(key) => panic!("a blade in a stack: {key:?}"),
    }
}

#[test]
fn the_best_blade_goes_and_never_a_locked_or_worn_one() {
    let (mut sim, ids) = world(9, &[200_000, 500_000, 400_000, 400_000, 300_000]);
    assert_eq!(picked(&sim), Some((vec![ids[1]], Ql(500_000))));
    // What it has now counts: worn to 25, the QL 50 blade is worse than a 40.
    if let Some(blade) = sim.world.bank.instances.get_mut(&ids[1]) {
        blade.ql = Ql(250_000);
    }
    assert_eq!(
        picked(&sim),
        Some((vec![ids[2]], Ql(400_000))),
        "of two alike, the older"
    );
    let lock = |id| {
        Command::Bank(BankCmd::Lock {
            what: Holding::Instance(id),
            on: true,
        })
    };
    sim.apply(&lock(ids[2])).unwrap();
    // The plain ones were counted: the number says which.
    let blade = item(&sim, "saw_blade");
    let copy = |ql| address(blade, Rarity::Common, Ql(ql)).unwrap();
    assert_eq!(picked(&sim), Some((vec![copy(400_000)], Ql(400_000))));
    let slot = sim.content.slots.ids().next().unwrap();
    let worn = sim.world.own(copy(400_000));
    sim.world.equipped.insert(slot, worn);
    assert_eq!(picked(&sim), Some((vec![copy(300_000)], Ql(300_000))));
    // The one it is told to work on stays too.
    let plan = sim.plan(fit(&sim), Some(copy(300_000))).unwrap();
    assert!(
        plan.takes
            .iter()
            .all(|t| t.from != Source::Instances(vec![copy(300_000)]))
    );
    for id in [copy(200_000), ids[1], copy(300_000)] {
        sim.apply(&lock(id)).unwrap();
    }
    let hash = sim.hash();
    let refused = fit_once(&mut sim);
    assert_eq!(refused, Err(Refusal::NoInputs(item(&sim, "saw_blade"))));
    assert_eq!(sim.hash(), hash);
}

#[test]
fn a_better_blade_makes_a_better_saw() {
    let at = |ql: u32| {
        let (mut sim, _) = world(1, &[ql]);
        // Skilled enough that the inputs decide, not the skill.
        let (carpentry, _) = sim.content.skills.find("carpentry").unwrap();
        sim.world.skills[usize::from(carpentry.0)] = rules::Pts(90_000_000);
        sim.plan(fit(&sim), None).unwrap().target
    };
    // The plank is QL 30: the average of the two, unit for unit.
    assert_eq!(at(300_000), Ql(300_000));
    assert_eq!(at(700_000), Ql(500_000));
}

#[test]
fn a_full_bank_has_room_for_the_tool_its_blade_becomes() {
    let (mut sim, _) = world(9, &[300_000]);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    assert_eq!(sim.plan(fit(&sim), None).unwrap().missing, []);
}

#[test]
fn work_stops_when_the_blades_run_out() {
    let (mut sim, _) = world(9, &[300_000, 200_000]);
    let blade = item(&sim, "saw_blade");
    let action = fit(&sim);
    sim.apply(&Command::Start {
        action,
        target: None,
        until: Until::Forever,
    })
    .unwrap();
    let events = sim.apply(&Command::Advance { steps: 10_000 }).unwrap();
    // A failure takes neither blade: two saws, however many attempts.
    assert_eq!(sim.world.stats.made, 2);
    let used = |e: &Event| match e {
        Event::Used { key, count } if key.item == blade => *count,
        _ => 0,
    };
    assert_eq!(events.iter().map(used).sum::<u64>(), 2);
    let why = rules::StopReason::OutOfInputs(blade);
    assert_eq!(events.last(), Some(&Event::Stopped { why }));
}

#[test]
fn a_failure_uses_up_its_share_the_worst_first() {
    let (sim, ids) = world(0, &[200_000, 500_000, 400_000]);
    let (action, _) = sim.content.actions.find("melt_blades").unwrap();
    let plan = sim.plan(action, None).unwrap();
    assert_eq!(plan.takes[0].from, Source::Instances(vec![ids[1], ids[2]]));
    assert_eq!(plan.takes[0].ql, Ql(450_000), "their average");
    let mut seen = [false; 2];
    for seed in 0..40 {
        let (mut sim, _) = world(0, &[200_000, 500_000, 400_000]);
        sim.world.rng = Sim::new(with_parts(), seed).world.rng;
        sim.apply(&Command::Start {
            action,
            target: None,
            until: Until::Count(1),
        })
        .unwrap();
        let events = sim.apply(&Command::Advance { steps: plan.steps }).unwrap();
        let success = events.contains(&Event::Completed {
            action,
            success: true,
        });
        let blade = item(&sim, "saw_blade");
        let left = sim.world.bank.instances.of_with(blade);
        let left: Vec<_> = left.map(|(_, i, n)| (i.ql.0, n)).collect();
        // Both on success; one of the two, the QL 40, on a failure.
        let want = if success {
            vec![(200_000, 1)]
        } else {
            vec![(200_000, 1), (500_000, 1)]
        };
        assert_eq!(left, want, "{events:?}");
        seen[usize::from(success)] = true;
    }
    assert_eq!(seen, [true; 2], "both happened");
}

#[test]
fn a_failed_make_uses_up_half_of_each_input_and_a_failed_gather_all() {
    let content = rules::content::fixtures::with_parts();
    let of = |name: &str| content.actions.find(name).map(|(_, def)| def.fail_consumes);
    assert_eq!(of("cut_saw_blade"), Some(rules::Mult(5_000)));
    assert_eq!(of("fell_birch"), Some(rules::Mult::ONE));
}

/// Ticket 0722: single things take no slot, so work that makes them goes on in a bank
/// with no slot left, by hand and away, and its parts come in too.
#[test]
fn a_full_bank_never_stops_the_making_of_a_tool() {
    for (name, makes) in [("fit_saw", "saw"), ("cut_saw_blade", "saw_blade")] {
        let (mut sim, _) = world(900, &[300_000; 300]);
        sim.world.bank.slots = sim.world.bank.used(&sim.content);
        let (action, _) = sim.content.actions.find(name).unwrap();
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        let owned = |sim: &Sim| {
            let all = sim.world.bank.instances.of_with(item(sim, makes));
            all.map(|(_, _, n)| n).sum::<u64>()
        };
        let before = owned(&sim);
        sim.apply(&start).unwrap();
        let mut away = sim.clone();
        let steps = 100 * sim.plan(action, None).unwrap().steps;
        let events = sim.apply(&Command::Advance { steps }).unwrap();
        assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
        assert!(owned(&sim) > before + 20, "{name}");
        assert_eq!(sim.world.activity.action(), Some(action));
        let seconds = u64::from(steps).div_ceil(60);
        away.apply(&Command::Away { seconds }).unwrap();
        let over = away.apply(&Command::CatchUp { steps }).unwrap();
        let told = over.iter().find_map(|e| match e {
            Event::AwayOver(report) => Some(report),
            _ => None,
        });
        assert_eq!(told.unwrap().stopped, None);
        assert_eq!(away.world.bank, sim.world.bank, "{name} away");
    }
}
