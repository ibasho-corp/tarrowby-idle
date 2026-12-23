//! What work finds (ticket 0304): an action's `extra` table, rolled on every
//! success at the quality the attempt made.

use std::collections::BTreeMap;

use rules::content::fixtures::with_finds;
use rules::event::StopReason;
use rules::state::{Activity, Until};
use rules::{ActionId, Command, Event, ItemId, Refusal, Sim, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn held(sim: &Sim, name: &str) -> u64 {
    let id = item(sim, name);
    let stacks = sim.world.bank.stacks.iter();
    stacks
        .filter(|(k, _)| k.item == id)
        .map(|(_, s)| s.count)
        .sum()
}

/// Works `name` for `count` attempts, or until it stops by itself.
fn work(sim: &mut Sim, name: &str, count: u32) -> Result<Vec<Event>, Refusal> {
    let action = action(sim, name);
    let mut events = sim.apply(&Command::Start {
        action,
        target: None,
        until: Until::Count(count),
    })?;
    while !matches!(sim.world.activity, Activity::Idle) {
        events.extend(sim.apply(&Command::Advance { steps: 60 })?);
    }
    Ok(events)
}

#[test]
fn a_walk_brings_what_its_table_rolls_at_the_attempts_quality() {
    let mut sim = Sim::new(with_finds(), 5);
    let range = sim.plan(action(&sim, "walk"), None).unwrap().ql;
    let events = work(&mut sim, "walk", 1).unwrap();
    let got: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Got { count, ql, .. } => Some((*count, *ql)),
            _ => None,
        })
        .collect();
    let count: u64 = got.iter().map(|(n, _)| n).sum();
    assert_eq!(count, 2, "two rolls and nothing to miss: {events:?}");
    assert!(
        got.iter()
            .all(|(n, ql)| *n > 0 && range.0 <= *ql && *ql <= range.1)
    );
    work(&mut sim, "walk", 2_000).unwrap();
    let (berries, nuts) = (held(&sim, "berry"), held(&sim, "nut"));
    assert_eq!(berries + nuts, 4_002);
    // Three to one, within a twentieth.
    assert!((2_850..=3_150).contains(&berries), "{berries}");
}

#[test]
fn a_walks_plan_counts_and_names_its_finds() {
    let sim = Sim::new(with_finds(), 5);
    let walk = action(&sim, "walk");
    let plan = sim.plan(walk, None).unwrap();
    // Never fails, two finds an attempt.
    let attempts = 3_600 * 60 * 1_000 / u64::from(plan.steps);
    assert!(plan.made_per_hour_milli.abs_diff(2 * attempts) <= 2);
    let table = sim.content.actions.get(walk).extra.unwrap();
    let odds = rules::loot::odds(sim.content.loot.get(table));
    // Missed twice: 1/16 and 9/16.
    assert_eq!(odds[0].0, item(&sim, "berry"));
    assert_eq!(odds[0].1.0, 937_500_000);
    assert_eq!(odds[1].1.0, 437_500_000);
}

#[test]
fn work_finds_beside_what_it_makes() {
    let mut sim = Sim::new(with_finds(), 5);
    work(&mut sim, "dig", 3).unwrap();
    assert_eq!((held(&sim, "nut"), held(&sim, "gem")), (3, 3));
}

/// What came in and what was left behind of each thing.
fn tally(events: &[Event]) -> (BTreeMap<ItemId, u64>, BTreeMap<ItemId, u64>) {
    let (mut got, mut left) = (BTreeMap::new(), BTreeMap::new());
    for event in events {
        match event {
            Event::Got { key, count, .. } => *got.entry(key.item).or_insert(0) += count,
            Event::LeftBehind { item, count } => *left.entry(*item).or_insert(0) += count,
            _ => {}
        }
    }
    (got, left)
}

/// A world whose bank holds a stack of each of `held` and has no slot free.
fn full(held: &[&str]) -> Sim {
    let mut sim = Sim::new(with_finds(), 5);
    let content = sim.content.clone();
    for name in held {
        let id = item(&sim, name);
        sim.world.grant(&content, id, 1, rules::Ql(200_000));
    }
    sim.world.bank.slots = sim.world.bank.used(&content);
    sim
}

#[test]
fn what_has_no_room_is_left_behind_and_the_rest_comes_in() {
    // The same luck with all the room there is says what each find was.
    let mut roomy = Sim::new(with_finds(), 5);
    let (all, none) = tally(&work(&mut roomy, "walk", 300).unwrap());
    assert!(none.is_empty());
    let mut tight = full(&["berry"]);
    let (got, left) = tally(&work(&mut tight, "walk", 300).unwrap());
    let (berry, nut) = (item(&tight, "berry"), item(&tight, "nut"));
    assert_eq!(got, BTreeMap::from([(berry, all[&berry])]));
    assert_eq!(left, BTreeMap::from([(nut, all[&nut])]));
    // Away too, with the amounts in the report, which a save keeps.
    let mut away = full(&["berry"]);
    let action = action(&away, "walk");
    let start = Command::Start {
        action,
        target: None,
        until: Until::Count(300),
    };
    away.apply(&start).unwrap();
    away.apply(&Command::Away { seconds: 9_000 }).unwrap();
    away.apply(&Command::CatchUp { steps: 20_000 }).unwrap();
    let made = Made::new("test", ContentHash(1));
    let text = save::to_text(&away, &made, &save::SaveMeta::default());
    let (back, ..) = save::from_text(away.content.clone(), &text).unwrap();
    assert_eq!(back.world, away.world);
    let mut away = back;
    let over = away.apply(&Command::CatchUp { steps: 540_000 }).unwrap();
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    assert_eq!(report.left_behind, left);
    assert_eq!(away.world.bank, tight.world.bank);
}

#[test]
fn work_that_gathers_stops_only_when_nothing_it_gives_has_room() {
    // The dig's nuts have none, and its gems do; then the other way round.
    for (held, left) in [("gem", "nut"), ("nut", "gem")] {
        let mut sim = full(&[held]);
        let events = work(&mut sim, "dig", 9).unwrap();
        let (got, behind) = tally(&events);
        assert_eq!(got, BTreeMap::from([(item(&sim, held), 9)]));
        assert_eq!(behind, BTreeMap::from([(item(&sim, left), 9)]));
    }
    for name in ["walk", "dig"] {
        assert_eq!(work(&mut full(&[]), name, 1), Err(Refusal::BankFull));
        // Its last stack sold while it works: it stops, and says why.
        let mut sim = full(&["nut"]);
        let action = action(&sim, name);
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        sim.apply(&start).unwrap();
        sim.world.bank.stacks.clear();
        sim.world.bank.slots -= 1;
        let events = sim.apply(&Command::Advance { steps: 600 }).unwrap();
        let why = StopReason::BankFull;
        assert!(events.contains(&Event::Stopped { why }), "{events:?}");
    }
}

#[test]
fn an_estimate_counts_only_what_has_room() {
    let made = |sim: &Sim| {
        let plan = sim.plan(action(sim, "walk"), None).unwrap();
        plan.made_per_hour_milli
    };
    let all = made(&Sim::new(with_finds(), 5));
    // Berries are three finds in four.
    assert!(made(&full(&["berry"])).abs_diff(all * 3 / 4) <= 2);
    assert_eq!(made(&full(&["berry", "nut"])), all);
}

#[test]
fn gathering_spends_the_plainest_bait_first() {
    let mut sim = Sim::new(with_finds(), 5);
    let content = sim.content.clone();
    for (name, ql) in [("nut", 200_000), ("berry", 400_000), ("gem", 900_000)] {
        let id = item(&sim, name);
        sim.world.grant(&content, id, 1, rules::Ql(ql));
    }
    // Two things worth the same, then the dear one, whatever its quality.
    for left in [(1, 0, 1), (0, 0, 1), (0, 0, 0)] {
        let before = sim.world.bank.clone();
        let cast = sim.plan(action(&sim, "cast"), None).unwrap();
        assert_eq!(cast.takes.len(), 1, "{before:?}");
        let rules::work::Source::Stack(key) = cast.takes[0].from else {
            panic!("no stack")
        };
        sim.world.bank.take(key, 1);
        let now = (held(&sim, "berry"), held(&sim, "nut"), held(&sim, "gem"));
        assert_eq!(now, left);
    }
}
