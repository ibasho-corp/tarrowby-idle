//! The pantry (ticket 0217): food and ingredients are kept with everything
//! else but take no slot of the bank, so a full bank never stops them.

use rules::content::fixtures::with_pantry;
use rules::event::StopReason;
use rules::shop::ShopCmd;
use rules::state::{Activity, Rarity, StackKey, Until};
use rules::{ActionId, Command, Event, ItemId, Ql, Refusal, Sim};
use shuyi_core::TurnRules;

const QL: Ql = Ql(200_000);

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

fn held(sim: &Sim, name: &str) -> u64 {
    sim.world.bank.count(StackKey::common(item(sim, name)))
}

/// A world whose bank has no slot free.
fn full() -> Sim {
    let mut sim = Sim::new(with_pantry(), 5);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    sim
}

/// Works `name` for `count` attempts, or until it stops by itself.
fn work(sim: &mut Sim, name: &str, count: u32) -> Result<Vec<Event>, Refusal> {
    let mut events = sim.apply(&Command::Start {
        action: action(sim, name),
        target: None,
        until: Until::Count(count),
    })?;
    while !matches!(sim.world.activity, Activity::Idle) {
        events.extend(sim.apply(&Command::Advance { steps: 60 })?);
    }
    Ok(events)
}

fn stopped(events: &[Event]) -> Option<&StopReason> {
    events.iter().find_map(|e| match e {
        Event::Stopped { why } => Some(why),
        _ => None,
    })
}

#[test]
fn the_pantry_keeps_food_and_what_only_the_kitchen_uses() {
    let content = with_pantry();
    let kept = content.items.iter();
    let kept: Vec<&str> = kept
        .filter(|(id, _)| content.in_pantry(*id))
        .map(|(_, def)| def.id.as_str())
        .collect();
    // A herb that carpentry uses too is still a herb; the twig both use is
    // no kitchen thing, nor are the stones of a quern and the quern.
    assert_eq!(kept, ["flour", "nettle", "salt", "stew", "thyme"]);
}

#[test]
fn food_takes_no_slot_and_everything_else_does() {
    let mut sim = full();
    let content = sim.content.clone();
    let used = sim.world.bank.used(&content);
    for name in ["thyme", "salt", "stew"] {
        sim.world.grant(&content, item(&sim, name), 5, QL);
    }
    assert_eq!(sim.world.bank.used(&content), used);
    assert_eq!(sim.world.bank.free(&content), 0);
    // A rare one or a split one is another stack, and takes none either.
    let thyme = item(&sim, "thyme");
    sim.world.bank.splits.insert(thyme, Ql(500_000));
    sim.world.bank.put(thyme, Rarity::Rare, 1, Ql(900_000));
    assert_eq!(sim.world.bank.used(&content), used);
    let twig = item(&sim, "twig");
    sim.world.grant(&content, twig, 1, QL);
    assert_eq!(sim.world.bank.used(&content), used + 1);
}

#[test]
fn gathering_and_cooking_food_go_on_with_a_full_bank() {
    let mut sim = full();
    let events = work(&mut sim, "pick_thyme", 20).unwrap();
    assert_eq!(stopped(&events), Some(&StopReason::UntilMet));
    assert_eq!(held(&sim, "thyme"), 20);
    let content = sim.content.clone();
    for name in ["salt", "twig"] {
        sim.world.grant(&content, item(&sim, name), 20, QL);
    }
    let events = work(&mut sim, "cook_stew", 9).unwrap();
    assert_eq!(stopped(&events), Some(&StopReason::UntilMet));
    assert_eq!(held(&sim, "stew"), 9);
    // What the bank keeps is still refused.
    assert_eq!(work(&mut sim, "fell_birch", 1), Err(Refusal::BankFull));
}

#[test]
fn a_walk_with_a_full_bank_leaves_the_twigs_and_brings_the_herbs() {
    let mut sim = full();
    let events = work(&mut sim, "forage", 999).unwrap();
    assert_eq!(stopped(&events), Some(&StopReason::UntilMet));
    let left = |e: &&Event| matches!(e, Event::LeftBehind { .. });
    assert!(events.iter().filter(left).count() > 100);
    let found = held(&sim, "thyme");
    assert!(found > 500, "{found}");
    assert_eq!(held(&sim, "twig"), 0);
    // With a stack of twigs to add to, none is left.
    let (twig, content) = (item(&sim, "twig"), sim.content.clone());
    sim.world.grant(&content, twig, 1, QL);
    let events = work(&mut sim, "forage", 200).unwrap();
    assert_eq!(events.iter().filter(left).count(), 0);
    assert_eq!(held(&sim, "thyme") + held(&sim, "twig"), found + 201);
}

#[test]
fn a_full_bank_still_buys_food_and_no_more() {
    let mut sim = full();
    let shop = sim.content.shops.find("grocer").unwrap().0;
    let buy = |offer| {
        Command::Shop(ShopCmd::Buy {
            shop,
            offer,
            count: 7,
        })
    };
    sim.apply(&buy(0)).unwrap();
    assert_eq!(held(&sim, "salt"), 7);
    assert_eq!(sim.apply(&buy(1)), Err(Refusal::BankFull));
}

#[test]
fn a_fight_with_a_full_bank_leaves_behind_only_what_the_bank_keeps() {
    let mut content = (*with_pantry()).clone();
    let (salt, _) = content.items.find("salt").unwrap();
    let rows = content.loot.iter().map(|(_, def)| {
        let mut def = def.clone();
        if def.id == "rat" {
            def.nothing = 0;
            for row in &mut def.entries {
                row.item = salt;
            }
        }
        (def.id.clone(), def)
    });
    content.loot = rules::ids::Table::new(rows.collect::<Vec<_>>());
    let fight = |content| {
        let mut sim = Sim::new(content, 5);
        sim.world.bank.slots = sim.world.bank.used(&sim.content);
        sim.world.skills.fill(rules::Pts::points(60));
        let area = sim.content.areas.find("edge").unwrap().0;
        let creature = sim.content.creatures.find("large_rat").map(|(id, _)| id);
        let start = Command::Fight(rules::combat::FightCmd::Engage { area, creature });
        sim.apply(&start).unwrap();
        let mut events = Vec::new();
        for _ in 0..600 {
            events.extend(sim.apply(&Command::Advance { steps: 60 }).unwrap());
        }
        let left = |e: &&Event| matches!(e, Event::LeftBehind { .. });
        assert_eq!(stopped(&events), None);
        (held(&sim, "salt"), events.iter().filter(left).count())
    };
    let (salt, left) = fight(std::sync::Arc::new(content));
    assert!(salt > 1 && left == 0, "{salt} {left}");
    let (_, left) = fight(with_pantry());
    assert!(left > 0, "a birch log has no room");
}
