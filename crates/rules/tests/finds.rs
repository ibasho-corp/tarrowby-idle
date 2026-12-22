//! What work finds (ticket 0304): an action's `extra` table, rolled on every
//! success at the quality the attempt made.

use rules::content::fixtures::with_finds;
use rules::event::StopReason;
use rules::state::{Activity, Until};
use rules::{ActionId, Command, Event, ItemId, Refusal, Sim};
use shuyi_core::TurnRules;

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

#[test]
fn a_find_with_no_room_stops_the_work() {
    let mut sim = Sim::new(with_finds(), 5);
    // Room for one new thing, and the dig brings two.
    sim.world.bank.slots = sim.world.bank.used() + 1;
    let events = work(&mut sim, "dig", 9).unwrap();
    assert!(events.contains(&Event::Stopped {
        why: StopReason::BankFull
    }));
    assert_eq!((held(&sim, "nut"), held(&sim, "gem")), (1, 0));
    // With no room for anything a walk can find, it doesn't start.
    sim.world.bank.stacks.clear();
    sim.world.bank.slots = sim.world.bank.used();
    assert_eq!(work(&mut sim, "walk", 1), Err(Refusal::BankFull));
}
