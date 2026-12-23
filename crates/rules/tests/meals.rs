//! Meals (ticket 0305): eating is never needed; a meal's clock runs only
//! while there is something to do, it helps every part of the work in its
//! own way, and the next one is eaten by itself where the player lets it.

use rules::body::{self, Body, BodyCmd};
use rules::content::fixtures::with_food;
use rules::save::dto::{Loader, SavePart};
use rules::state::{Activity, Pick, Rarity, StackKey, Until};
use rules::units::{Band, Mult};
use rules::{ActionId, Command, Event, ItemId, Ql, Refusal, Sim};
use shuyi_core::TurnRules;

const MINUTE: u32 = 60 * 60;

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

/// A world with `n` of the food `name` at quality 50.
fn with(name: &str, n: u32) -> Sim {
    let mut sim = Sim::new(with_food(), 3);
    let (id, content) = (item(&sim, name), sim.content.clone());
    sim.world.grant(&content, id, n, Ql(500_000));
    sim
}

fn eat(sim: &mut Sim, name: &str) -> Result<Vec<Event>, Refusal> {
    let food = StackKey::common(item(sim, name));
    sim.apply(&Command::Body(BodyCmd::Eat { food }))
}

fn auto(sim: &mut Sim, name: &str, on: bool) {
    let item = item(sim, name);
    run(sim, &Command::Body(BodyCmd::AutoEat { item, on }));
}

/// Runs `command`, which isn't refused.
fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    match sim.apply(command) {
        Ok(events) => events,
        Err(why) => panic!("{command:?}: {why:?}"),
    }
}

fn fell(sim: &mut Sim) {
    let action = action(sim, "fell_birch");
    let until = Until::Forever;
    let start = Command::Start {
        action,
        target: None,
        until,
    };
    run(sim, &start);
}

fn wait(sim: &mut Sim, steps: u32) -> Vec<Event> {
    run(sim, &Command::Advance { steps })
}

/// How long the meal still lasts.
fn left(sim: &Sim) -> Option<u32> {
    sim.world.body.meal.as_ref().map(|m| m.left.remaining())
}

#[test]
fn a_meal_helps_each_part_of_the_work_in_its_own_way() {
    let plain = with("stew", 1);
    let birch = action(&plain, "fell_birch");
    let before = plain.plan(birch, None).unwrap();
    // Bread is all carbs: only quicker, and the same skill an hour but for
    // its nourishment.
    let mut sim = with("bread", 1);
    eat(&mut sim, "bread").unwrap();
    let bread = sim.plan(birch, None).unwrap();
    assert_eq!(bread.chance, before.chance);
    assert!(bread.steps < before.steps);
    // Greens are all vitamins: 5% more chance.
    let mut sim = with("greens", 1);
    eat(&mut sim, "greens").unwrap();
    let greens = sim.plan(birch, None).unwrap();
    assert_eq!(greens.steps, before.steps);
    assert_eq!(greens.chance.0 - before.chance.0, 50_000_000);
    // Quality 50, no parts: 20% and 25% nourishing, 4.5% more gain.
    let gives = body::gives(&sim.content, &sim.world);
    assert_eq!(gives.gain, Mult(450));
    assert!(greens.gain_per_hour > before.gain_per_hour);
    // Steak is all protein: damage and healing, nothing at work.
    let mut sim = with("steak", 1);
    eat(&mut sim, "steak").unwrap();
    let gives = body::gives(&sim.content, &sim.world);
    assert_eq!((gives.damage, gives.heal), (Mult(1_000), Mult(2_500)));
    assert_eq!((gives.speed, gives.chance.0), (Mult::ZERO, 0));
}

#[test]
fn a_meal_lasts_only_while_there_is_work() {
    let mut sim = with("bread", 1);
    eat(&mut sim, "bread").unwrap();
    assert_eq!(left(&sim), Some(30 * MINUTE));
    wait(&mut sim, 90 * MINUTE);
    assert_eq!(left(&sim), Some(30 * MINUTE), "idle time doesn't count");
    fell(&mut sim);
    wait(&mut sim, 30 * MINUTE - 1);
    assert_eq!(left(&sim), Some(1));
    let events = wait(&mut sim, 1);
    assert_eq!(left(&sim), None);
    let bread = item(&sim, "bread");
    assert!(events.contains(&Event::MealOver { item: bread }));
    assert!(matches!(sim.world.activity, Activity::Working(_)));
}

#[test]
fn the_most_nourishing_food_it_may_eat_is_next_until_none_is_left() {
    let mut sim = with("bread", 1);
    let content = sim.content.clone();
    for name in ["stew", "greens"] {
        let id = item(&sim, name);
        sim.world.grant(&content, id, 1, Ql(500_000));
    }
    auto(&mut sim, "bread", true);
    auto(&mut sim, "stew", true);
    assert_eq!(left(&sim), None, "nothing is eaten while idle");
    fell(&mut sim);
    let on = |sim: &Sim| sim.world.body.meal.as_ref().map(|m| m.item);
    assert_eq!(on(&sim), Some(item(&sim, "stew")), "it has parts");
    let events = wait(&mut sim, 30 * MINUTE);
    assert_eq!(on(&sim), Some(item(&sim, "bread")));
    assert!(!events.iter().any(|e| matches!(e, Event::MealOver { .. })));
    wait(&mut sim, 30 * MINUTE);
    assert_eq!(on(&sim), None, "greens weren't allowed");
    // One allowed while it works is eaten at once.
    auto(&mut sim, "greens", true);
    assert_eq!(on(&sim), Some(item(&sim, "greens")));
}

#[test]
fn it_never_eats_what_the_work_uses_up() {
    let mut sim = Sim::new(with_food(), 3);
    let (stew, content) = (item(&sim, "stew"), sim.content.clone());
    sim.world.grant(&content, stew, 2, Ql(500_000));
    auto(&mut sim, "stew", true);
    let action = action(&sim, "sieve_stew");
    let start = Command::Start {
        action,
        target: None,
        until: Until::Count(1),
    };
    run(&mut sim, &start);
    assert_eq!(left(&sim), None);
    assert_eq!(sim.world.bank.count(StackKey::common(stew)), 2);
}

#[test]
fn a_meal_eaten_mid_attempt_costs_no_skill() {
    let gained = |food: Option<&str>| {
        let mut sim = with("bread", 1);
        fell(&mut sim);
        if let Some(food) = food {
            eat(&mut sim, food).unwrap();
        }
        let Activity::Working(work) = &sim.world.activity else {
            panic!("not working")
        };
        let rest = work.timer.remaining();
        wait(&mut sim, rest);
        let skill = sim.content.skills.names.get("woodcutting").unwrap();
        sim.world.skill(skill)
    };
    assert!(gained(Some("bread")) >= gained(None));
}

#[test]
fn what_is_no_food_or_isnt_held_is_refused() {
    let mut sim = with("stew", 1);
    assert_eq!(eat(&mut sim, "log_birch"), Err(Refusal::Unknown));
    let bread = item(&sim, "bread");
    assert_eq!(eat(&mut sim, "bread"), Err(Refusal::NoInputs(bread)));
    let log = BodyCmd::AutoEat {
        item: item(&sim, "log_birch"),
        on: true,
    };
    assert_eq!(sim.apply(&Command::Body(log)), Err(Refusal::Unknown));
}

#[test]
fn time_away_eats_as_time_at_the_screen_does() {
    let played = |chunk: u32| {
        let mut sim = with("stew", 5);
        auto(&mut sim, "stew", true);
        fell(&mut sim);
        for _ in 0..(120 * MINUTE / chunk) {
            wait(&mut sim, chunk);
        }
        sim
    };
    let (whole, split) = (played(120 * MINUTE), played(12 * 60));
    assert_eq!(whole.world.body.meal, split.world.body.meal);
    let mut away = with("stew", 5);
    auto(&mut away, "stew", true);
    fell(&mut away);
    away.apply(&Command::Away { seconds: 7_200 }).unwrap();
    let mut report = None;
    while away.world.away.is_some() {
        for event in away.apply(&Command::CatchUp { steps: 36_000 }).unwrap() {
            if let Event::AwayOver(r) = event {
                report = Some(r);
            }
        }
    }
    let stew = item(&away, "stew");
    assert_eq!(
        report.unwrap().eaten.get(&stew),
        Some(&4),
        "the first was before"
    );
}

#[test]
fn a_meal_and_what_it_may_eat_are_saved() {
    let mut sim = with("stew", 3);
    auto(&mut sim, "stew", true);
    fell(&mut sim);
    wait(&mut sim, 5 * MINUTE);
    let content = sim.content.clone();
    let saved = sim.world.body.to_dto(&content);
    let back = Body::from_dto(saved, &mut Loader::new(&content));
    assert!(back.meal.is_some());
    assert_eq!(back, sim.world.body);
}

/// Ticket 0380: a meal is the best of its stack, or of the quality band asked
/// for, and never another when there is none of that.
#[test]
fn a_meal_is_the_best_unless_a_band_is_asked_for() {
    let mut sim = with("stew", 2);
    let food = StackKey::common(item(&sim, "stew"));
    for ql in [100_000, 900_000] {
        sim.world.bank.put(food.item, Rarity::Common, 1, Ql(ql));
    }
    let low = Command::Body(BodyCmd::EatOf {
        food,
        pick: Pick::Only(Band(0)),
    });
    let meal = |sim: &Sim| sim.world.body.meal.as_ref().map(|m| m.ql);
    run(&mut sim, &low);
    assert_eq!(meal(&sim), Some(Ql(100_000)));
    eat(&mut sim, "stew").unwrap();
    assert_eq!(meal(&sim), Some(Ql(900_000)));
    assert_eq!(sim.apply(&low), Err(Refusal::NoInputs(food.item)));
    assert_eq!(sim.world.bank.count(food), 2);
}
