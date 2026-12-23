//! Rested (ticket 0306): earned by the time away past the cap by who owns a
//! bed, it adds half to the skill gained, and runs down only while there is
//! something to do and the player doesn't keep it.

use rules::body::BodyCmd;
use rules::content::fixtures::with_food;
use rules::settings::SettingCmd;
use rules::state::{Activity, StackKey, Until};
use rules::{ActionId, Command, Event, Ql, Sim, Steps};
use shuyi_core::TurnRules;

const HOUR: u64 = 3_600;

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    match sim.apply(command) {
        Ok(events) => events,
        Err(why) => panic!("{command:?}: {why:?}"),
    }
}

/// A world that owns a bed of quality `ql`, if any, and one of each food.
fn world(ql: Option<u32>) -> Sim {
    let mut sim = Sim::new(with_food(), 3);
    let content = sim.content.clone();
    for (id, def) in content.items.iter() {
        if def.food.is_some() {
            sim.world.grant(&content, id, 1, Ql(500_000));
        }
        if let (Some(ql), "bed") = (ql, def.id.as_str()) {
            sim.world.grant(&content, id, 1, Ql(ql));
        }
    }
    sim
}

/// `hours` past the cap away; says the Rested the report tells of.
fn away(sim: &mut Sim, hours: u64) -> Steps {
    let seconds = rules::away::cap_seconds(sim) + hours * HOUR;
    run(sim, &Command::Away { seconds });
    loop {
        let events = run(sim, &Command::CatchUp { steps: 360_000 });
        for event in events {
            if let Event::AwayOver(report) = event {
                return report.rested_gained;
            }
        }
    }
}

fn birch(sim: &Sim) -> ActionId {
    match sim.content.actions.find("fell_birch") {
        Some((id, _)) => id,
        None => panic!("no fell_birch"),
    }
}

fn fell(sim: &mut Sim) {
    let action = birch(sim);
    let until = Until::Forever;
    run(
        sim,
        &Command::Start {
            action,
            target: None,
            until,
        },
    );
}

fn left(sim: &Sim) -> Steps {
    sim.world.buffs.rested_left()
}

#[test]
fn a_bed_turns_the_time_past_the_cap_into_rested() {
    let mut none = world(None);
    assert_eq!(away(&mut none, 10), Steps(0));
    assert_eq!(left(&none), Steps(0));
    // The best bed: a minute for six. The worst earns half of that.
    let mut best = world(Some(1_000_000));
    assert_eq!(away(&mut best, 6), Steps::secs(HOUR));
    let mut half = world(Some(500_000));
    assert_eq!(away(&mut half, 6), Steps::secs(HOUR * 750 / 1_000));
    // Quality 1, as low as a bed goes.
    let mut worst = world(Some(10_000));
    assert_eq!(away(&mut worst, 6), Steps::secs(HOUR * 505 / 1_000));
    // Eight hours at most.
    assert_eq!(away(&mut best, 1_000), Steps::secs(7 * HOUR));
    assert_eq!(left(&best), Steps::secs(8 * HOUR));
    assert_eq!(away(&mut best, 6), Steps(0));
}

#[test]
fn it_adds_half_to_the_skill_gained_and_nothing_else() {
    let mut sim = world(Some(1_000_000));
    let before = sim.plan(birch(&sim), None).unwrap();
    away(&mut sim, 6);
    let rested = sim.plan(birch(&sim), None).unwrap();
    assert!(rested.gain.0.abs_diff(before.gain.0 * 3 / 2) <= 1);
    assert!(rested.pre_tool.0.0.abs_diff(before.pre_tool.0.0 * 3 / 2) <= 1);
    assert_eq!((rested.chance, rested.steps), (before.chance, before.steps));
    assert_eq!(rested.made_per_hour_milli, before.made_per_hour_milli);
}

#[test]
fn it_runs_down_only_at_work_and_not_while_it_is_kept() {
    let mut sim = world(Some(1_000_000));
    away(&mut sim, 6);
    let minutes = |m: u32| Command::Advance { steps: m * 3_600 };
    run(&mut sim, &minutes(30));
    assert_eq!(left(&sim), Steps::secs(HOUR), "idle");
    fell(&mut sim);
    run(&mut sim, &minutes(20));
    assert_eq!(left(&sim), Steps::secs(40 * 60));
    let gain = sim.plan(birch(&sim), None).unwrap().gain;
    run(&mut sim, &Command::Setting(SettingCmd::KeepRested(true)));
    // From the next attempt on.
    assert_eq!(sim.plan(birch(&sim), None).unwrap().gain, gain);
    let rest = left_of_attempt(&sim);
    run(&mut sim, &Command::Advance { steps: rest });
    let kept = left(&sim);
    assert_eq!(kept.0, Steps::secs(40 * 60).0 - u64::from(rest));
    assert!(sim.plan(birch(&sim), None).unwrap().gain < gain);
    run(&mut sim, &minutes(20));
    assert_eq!(left(&sim), kept, "kept");
    run(&mut sim, &Command::Setting(SettingCmd::KeepRested(false)));
    run(&mut sim, &minutes(41));
    assert_eq!(left(&sim), Steps(0));
}

/// The steps left of the attempt being worked.
fn left_of_attempt(sim: &Sim) -> u32 {
    match &sim.world.activity {
        Activity::Working(work) => work.timer.remaining(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn choosing_during_an_attempt_changes_neither_its_cost_nor_its_gain() {
    // Kept from the start, but used for the last step of each attempt.
    let mut sim = world(Some(1_000_000));
    away(&mut sim, 6);
    let keep = |on| Command::Setting(SettingCmd::KeepRested(on));
    run(&mut sim, &keep(true));
    let mut plain = sim.clone();
    fell(&mut sim);
    fell(&mut plain);
    for _ in 0..50 {
        let left = left_of_attempt(&sim);
        run(&mut sim, &Command::Advance { steps: left - 1 });
        run(&mut sim, &keep(false));
        // Saved part way, the choice in force is kept with it.
        assert!(sim.world.buffs.kept && !sim.world.buffs.keep_rested);
        run(&mut sim, &keep(true));
        run(&mut sim, &keep(false));
        run(&mut sim, &keep(true));
        run(&mut sim, &Command::Advance { steps: 1 });
    }
    let steps = u32::try_from(sim.world.now.0 - plain.world.now.0).unwrap();
    run(&mut plain, &Command::Advance { steps });
    assert_eq!(sim.world, plain.world);
    // Used from the last step on, the attempt it falls in gains no more, and
    // the next one does.
    let left = left_of_attempt(&sim);
    run(&mut sim, &Command::Advance { steps: left - 1 });
    run(&mut sim, &keep(false));
    let before = sim.world.buffs.rested;
    run(&mut sim, &Command::Advance { steps: 1 });
    assert_eq!(sim.world.buffs.rested, before);
    assert!(!sim.world.buffs.kept);
    run(&mut sim, &Command::Advance { steps: 1 });
    assert!(sim.world.buffs.rested < before);
}

#[test]
fn a_meal_full_of_fat_makes_it_drain_a_fifth_slower() {
    let mut sim = world(Some(1_000_000));
    away(&mut sim, 6);
    let nuts = sim.content.items.find("nuts").unwrap().0;
    let food = StackKey::common(nuts);
    run(&mut sim, &Command::Body(BodyCmd::Eat { food }));
    fell(&mut sim);
    run(&mut sim, &Command::Advance { steps: 20 * 3_600 });
    assert_eq!(left(&sim), Steps::secs(HOUR - 16 * 60));
}

#[test]
fn any_split_of_the_time_drains_it_the_same() {
    let played = |chunk: u32| {
        let mut sim = world(Some(1_000_000));
        away(&mut sim, 6);
        fell(&mut sim);
        for _ in 0..(90 * 3_600 / chunk) {
            run(&mut sim, &Command::Advance { steps: chunk });
        }
        sim.world
    };
    assert_eq!(played(90 * 3_600), played(90));
}
