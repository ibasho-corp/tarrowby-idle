//! Plates, teapots and vases at home (ticket 0693): how long a dish and a drink
//! last, by one rule, and what adds to the skill gained, named and counted alike.

use std::sync::Arc;

use rules::body::{self, BodyCmd};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::fed::{self, From};
use rules::state::{Pick, Rarity, StackKey, Until};
use rules::units::{Mult, Ql, Steps};
use rules::{Command, Event, Holding, ItemId, Sim, SkillId, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const MINUTE: u32 = 60 * 60;

const SERVED: &str = r#"(
    items: [
        (id: "stew", stack: true, tags: ["dish"], weight: "1kg", value: "0.09c", icon: "stew",
         food: (lasts: "30m", carbs: "100%")),
        (id: "tea", stack: true, tags: ["drink"], weight: "1kg", value: "0.09c", icon: "tea",
         food: (lasts: "20m", vitamins: "100%")),
        (id: "berry", stack: true, weight: "1kg", value: "0.09c", icon: "berry", food: (lasts: "10m", carbs: "10%")),
        (id: "plate", stack: true, weight: "1kg", value: "0.09c", icon: "plate",
         home: (spot: "plates", mods: [(target: Lasts(Dish), op: Pct("2%"))])),
        (id: "teapot", stack: true, weight: "1kg", value: "0.09c", icon: "teapot",
         home: (spot: "teapot", mods: [(target: Lasts(Drink), op: Pct("3%"))])),
        (id: "vase", stack: true, weight: "1kg", value: "0.09c", icon: "vase",
         home: (spot: "vase", mods: [(target: Gain(All), op: Pct("0.1%"))])),
        (id: "fine_vase", stack: true, weight: "1kg", value: "0.09c", icon: "vase",
         home: (spot: "vase", mods: [(target: Gain(All), op: Pct("0.2%"))])),
    ],
    text: {
        "item.stew": "Stew", "item.stew.about": "Stew.", "item.tea": "Tea", "item.tea.about": "Tea.",
        "item.berry": "Berry", "item.berry.about": "A berry.", "item.plate": "Plate", "item.plate.about": "A plate.",
        "item.teapot": "Teapot", "item.teapot.about": "A teapot.", "item.vase": "Vase", "item.vase.about": "A vase.",
        "item.fine_vase": "Fine vase", "item.fine_vase.about": "A vase.",
    },
)"#;

/// The content; without what the ware does at home where `old`.
fn content(old: bool) -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("served.ron", SERVED)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let mut content = Content::build(&files).unwrap_or_else(|e| panic!("{e:?}"));
    if old {
        let items = content.items.iter().map(|(_, def)| {
            let mut def = def.clone();
            def.home = None;
            (def.id.clone(), def)
        });
        content.items = rules::ids::Table::new(items.collect::<Vec<_>>());
    }
    Arc::new(content)
}

fn sim(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 5);
    sim.world.bank.slots = 100;
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn put(sim: &mut Sim, id: &str, tier: Rarity, n: u64, ql: u32) -> StackKey {
    let item = item(sim, id);
    sim.world.bank.put(item, tier, n, Ql(ql * Ql::SCALE))
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    match sim.apply(command) {
        Ok(events) => events,
        Err(why) => panic!("{command:?}: {why:?}"),
    }
}

fn fell(sim: &mut Sim) {
    let found = sim.content.actions.find("fell_birch").map(|(id, _)| id);
    let action = found.unwrap_or_else(|| panic!("no work"));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    run(sim, &start);
}

fn left(sim: &Sim) -> Option<u32> {
    sim.world.body.meal.as_ref().map(|m| m.left.remaining())
}

/// Eats one `id` of `tier`: how long it lasts, which is what the rule said before.
fn eaten(sim: &mut Sim, id: &str, tier: Rarity) -> u32 {
    let food = put(sim, id, tier, 1, 50);
    let said = body::lasts(&sim.content, &sim.world, (food.item, tier));
    run(sim, &Command::Body(BodyCmd::Eat { food }));
    let left = left(sim).unwrap_or(0);
    assert_eq!(Steps(u64::from(left)), said, "{id} {tier:?}");
    left
}

#[test]
fn each_kind_of_food_lasts_by_what_it_is_served_on() {
    let content = content(false);
    let all = |on: &[(&str, Rarity, u32)]| {
        let mut sim = sim(&content);
        for &(id, tier, ql) in on {
            put(&mut sim, id, tier, 2, ql);
        }
        let plain = ["stew", "tea", "berry"].map(|id| eaten(&mut sim, id, Rarity::Common));
        let rare = ["stew", "tea", "berry"].map(|id| eaten(&mut sim, id, Rarity::Rare));
        (plain, rare)
    };
    let tier = Rarity::Rare;
    let own = rules::rarity::gives::meal(&content, tier).1;
    let rare = own.map_or(0, Steps::clamp_u32);
    let (dish, drink, berry) = (30 * MINUTE, 20 * MINUTE, 10 * MINUTE);
    let common = Rarity::Common;
    assert_eq!(all(&[]), ([dish, drink, berry], [rare; 3]));
    assert_eq!(
        all(&[("plate", common, 50)]),
        ([33 * MINUTE, drink, berry], [rare / 10 * 11, rare, rare])
    );
    assert_eq!(
        all(&[("teapot", common, 50)]),
        ([dish, 23 * MINUTE, berry], [rare, rare / 20 * 23, rare])
    );
    // A Rare one counts as ten more quality, of a spot the best alone.
    assert_eq!(
        all(&[("plate", tier, 40), ("plate", common, 30)]).0,
        [33 * MINUTE, drink, berry]
    );
    assert_eq!(all(&[("vase", tier, 90)]).0, [dish, drink, berry]);
}

/// A meal keeps the time it began with: nothing is won by putting a plate out or
/// away while it lasts.
#[test]
fn a_meal_under_way_keeps_its_time() {
    let content = content(false);
    let mut sim = sim(&content);
    fell(&mut sim);
    let plain = eaten(&mut sim, "stew", Rarity::Common);
    run(&mut sim, &Command::Advance { steps: 600 });
    let plate = put(&mut sim, "plate", Rarity::Fantastic, 1, 100);
    assert_eq!(left(&sim), Some(plain - 600));
    run(&mut sim, &Command::Advance { steps: 600 });
    assert_eq!(left(&sim), Some(plain - 1_200));
    let long = eaten(&mut sim, "stew", Rarity::Common);
    assert_eq!(long, plain * 126 / 100);
    // Out and back at every step: a step takes a step.
    for n in 0..600 {
        if n % 2 == 0 {
            sim.world.bank.take_as(plate, 1, Pick::Best);
        } else {
            put(&mut sim, "plate", Rarity::Fantastic, 1, 100);
        }
        run(&mut sim, &Command::Advance { steps: 1 });
        assert_eq!(left(&sim), Some(long - n - 1));
    }
}

/// `sim` after two hours of work with a meal it eats by itself: played in steps of
/// `slice`, or away where there is none.
fn two_hours(mut sim: Sim, slice: Option<u32>) -> Sim {
    let stew = item(&sim, "stew");
    run(
        &mut sim,
        &Command::Body(BodyCmd::AutoEat {
            item: stew,
            on: true,
        }),
    );
    fell(&mut sim);
    let Some(slice) = slice else {
        run(&mut sim, &Command::Away { seconds: 7_200 });
        while sim.world.away.is_some() {
            run(&mut sim, &Command::CatchUp { steps: 36_000 });
        }
        return sim;
    };
    for _ in 0..120 * MINUTE / slice {
        run(&mut sim, &Command::Advance { steps: slice });
    }
    sim
}

#[test]
fn the_time_away_counts_them_as_time_at_the_screen_does() {
    let content = content(false);
    let with = |ware: bool| {
        let mut sim = sim(&content);
        put(&mut sim, "stew", Rarity::Common, 9, 50);
        if ware {
            put(&mut sim, "plate", Rarity::Rare, 1, 90);
            put(&mut sim, "fine_vase", Rarity::Rare, 1, 90);
        }
        sim
    };
    let live = two_hours(with(true), Some(600));
    let away = two_hours(with(true), None);
    let bare = two_hours(with(false), Some(600));
    assert_eq!(live.world.skills, away.world.skills);
    assert_eq!(live.world.body.meal, away.world.body.meal);
    let stews = |sim: &Sim| sim.world.bank.count(StackKey::common(item(sim, "stew")));
    assert_eq!(stews(&live), stews(&away));
    // A fifth longer: the fourth meal is still on; the bare one is on its fifth.
    assert!(stews(&live) > stews(&bare));
    let skill = |sim: &Sim| -> u64 { sim.world.skills.iter().map(|p| u64::from(p.0)).sum() };
    assert!(skill(&live) > skill(&bare));
}

/// What the parts named come to, as the rules multiply them.
fn comes_to(sim: &Sim) -> Vec<(From, i64)> {
    let parts = fed::parts(&sim.content, &sim.world, SkillId(0));
    let of = |own: &dyn Fn(From) -> bool| {
        let own = parts.iter().filter(|(from, _)| own(*from));
        let by: i64 = own.map(|(_, by)| by).sum();
        Mult(u32::try_from(i64::from(Mult::SCALE) + by).unwrap_or(0))
    };
    let meal = of(&|from| from == From::Meal);
    let rested = of(&|from| from == From::Rested);
    let rest = of(&|from| !matches!(from, From::Meal | From::Rested));
    let mults = [meal, rested, rest];
    let all = rules::units::apply_mults(u64::from(Mult::SCALE), &mults);
    let whole = fed::whole(&sim.content, &sim.world, SkillId(0));
    assert_eq!(all, u64::from(whole.0), "{parts:?}");
    parts
}

#[test]
fn what_adds_to_the_skill_gained_is_named() {
    let content = content(false);
    let mut sim = sim(&content);
    assert_eq!(comes_to(&sim), []);
    let vase = put(&mut sim, "vase", Rarity::Common, 3, 100);
    let at = |key| From::Thing(Holding::Stack(key));
    assert_eq!(comes_to(&sim), [(at(vase), 100)], "1% at quality 100");
    let fine = put(&mut sim, "fine_vase", Rarity::Common, 1, 100);
    assert_eq!(comes_to(&sim), [(at(fine), 200)], "2%, of a spot one");
    let rare = put(&mut sim, "fine_vase", Rarity::Rare, 1, 100);
    assert_eq!(comes_to(&sim), [(at(rare), 220)]);
    // A plate gives no skill.
    put(&mut sim, "plate", Rarity::Rare, 1, 100);
    assert_eq!(comes_to(&sim).len(), 1);
    eaten(&mut sim, "stew", Rarity::Rare);
    sim.world.buffs.rested = 1_000_000_000;
    let all = comes_to(&sim);
    let from: Vec<From> = all.iter().map(|(from, _)| *from).collect();
    assert_eq!(from, [From::Meal, From::Rested, at(rare)]);
    // Kept for later it gives nothing, and isn't told of.
    sim.world.buffs.kept = true;
    assert_eq!(comes_to(&sim).len(), 2);
}

#[test]
fn an_old_save_with_the_ware_gets_what_it_does_and_loses_none() {
    let (old, new) = (content(true), content(false));
    let mut was = sim(&old);
    for (id, n) in [("plate", 7), ("teapot", 3), ("vase", 12), ("fine_vase", 1)] {
        put(&mut was, id, Rarity::Common, n, 60);
        put(&mut was, id, Rarity::Rare, 1, 30);
    }
    fell(&mut was);
    let time = eaten(&mut was, "stew", Rarity::Common);
    run(&mut was, &Command::Advance { steps: 900 });
    let made = Made::new("tests", ContentHash(old.fingerprint));
    let text = save::to_text(&was, &made, &save::SaveMeta::default());
    let read = save::from_text(new.clone(), &text);
    let (mut now, _, notes) = read.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(notes, save::LoadNotes::default());
    // Which stacks know their best unit is the content's to say, not the save's.
    was.world.bank.best_known = rules::home::stacks(&new);
    assert_eq!(now.world, was.world, "nothing is lost, the meal goes on");
    assert_eq!(left(&now), Some(time - 900));
    assert_eq!(
        fed::parts(&old, &was.world, SkillId(0)).len() + 1,
        comes_to(&now).len()
    );
    assert_eq!(eaten(&mut now, "stew", Rarity::Common), time * 112 / 100);
}
