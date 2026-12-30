//! Roads (ticket 0227): a load, a stretch, a grade, what they give, going on
//! to the next road, the forecast, and the save.

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::away::AwayReport;
use rules::content::fixtures::{ROADS, TINY, with_roads};
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::roads::{self, Laid, RoadEvent};
use rules::settings::SettingCmd;
use rules::state::{Activity, Lot, Pick, Rarity, Until};
use rules::trade::Goods;
use rules::units::{Chance, Pts, Ql, Worth};
use rules::work::ends::ends;
use rules::{
    ActionId, Command, Event, ItemId, Refusal, RoadId, Sim, SkillId, Steps, bank_cmd, save,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn sim() -> Sim {
    Sim::new(with_roads(), 5)
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn road(sim: &Sim, id: &str) -> RoadId {
    let found = sim.content.roads.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no road {id}"))
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn give(sim: &mut Sim, id: &str, count: u32, ql: u32) {
    let content = Arc::clone(&sim.content);
    let item = item(sim, id);
    sim.world.grant(&content, item, count, Ql(ql * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let item = item(sim, id);
    sim.world.bank.stacks_of(item).map(|(_, s)| s.count).sum()
}

fn skill(sim: &mut Sim, id: &str, points: u32) {
    let (skill, _) = there(sim.content.skills.find(id));
    sim.world.skills[usize::from(skill.0)] = Pts::points(points);
}

/// Says `road` has `stretches` done.
fn set(sim: &mut Sim, id: &str, stretches: u8) {
    let road = road(sim, id);
    let laid = Laid { stretches, part: 0 };
    sim.world.roads.laid.insert(road, laid);
}

fn start(sim: &mut Sim, id: &str, until: Until) -> Result<Vec<Event>, Refusal> {
    let action = action(sim, id);
    sim.apply(&Command::Start {
        action,
        target: None,
        until,
    })
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    done(sim.apply(&Command::Advance { steps }))
}

fn working(sim: &Sim) -> Option<&str> {
    let action = sim.world.activity.action()?;
    Some(sim.content.actions.names.name(action))
}

/// Works `id` for one attempt; says whether it succeeded.
fn once(sim: &mut Sim, id: &str) -> bool {
    done(start(sim, id, Until::Count(1)));
    let steps = done(sim.plan(action(sim, id), None)).steps;
    let events = advance(sim, steps);
    let done = events.iter().find_map(|e| match e {
        Event::Completed { success, .. } => Some(*success),
        _ => None,
    });
    done.unwrap_or_else(|| panic!("no attempt ended: {events:?}"))
}

#[test]
fn a_load_uses_its_material_and_lays_further_the_better_it_is() {
    for (ql, laid) in [(1, 60), (50, 90), (100, 120)] {
        let mut sim = sim();
        skill(&mut sim, "carpentry", 90);
        give(&mut sim, "grit", 10, ql);
        while !once(&mut sim, "lay_wood_grit") {}
        let wood = road(&sim, "wood");
        // 60 hundredths of a yard, and as much again at quality 100.
        assert_eq!(roads::laid(&sim.world, wood).part, laid, "quality {ql}");
        assert_eq!(roads::stretches(&sim.world, wood), 0);
    }
}

#[test]
fn a_miss_lays_nothing_and_uses_half() {
    let mut sim = sim();
    give(&mut sim, "grit", 400, 20);
    let wood = road(&sim, "wood");
    let mut missed = 0;
    for _ in 0..12 {
        let (before, grit) = (roads::laid(&sim.world, wood), held(&sim, "grit"));
        let skill_before = sim.world.skills.clone();
        if once(&mut sim, "lay_market_grit") {
            continue;
        }
        missed += 1;
        assert_eq!(roads::laid(&sim.world, wood), before);
        assert_eq!(held(&sim, "grit"), grit - 1);
        assert_ne!(sim.world.skills, skill_before, "a miss teaches too");
    }
    assert!(missed > 0, "about even odds");
}

#[test]
fn a_stretch_carries_its_surplus_and_a_grades_end_drops_it() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    give(&mut sim, "grit", 100, 100);
    let wood = road(&sim, "wood");
    let mut told = Vec::new();
    start(&mut sim, "lay_wood_grit", Until::Count(9)).unwrap();
    for _ in 0..40 {
        for e in advance(&mut sim, 200) {
            if let Event::Road(RoadEvent::Stretch { road, stretches }) = e {
                told.push((road, stretches, roads::laid(&sim.world, road).part));
            }
        }
    }
    // Loads of 120 over stretches of 200: 240, 480 less 200, 600.
    assert_eq!(told, [(wood, 1, 40), (wood, 2, 80), (wood, 3, 0)]);
    // The next grade is another's work: this one stopped there.
    let laid = Laid {
        stretches: 3,
        part: 0,
    };
    assert_eq!(roads::laid(&sim.world, wood), laid);
    assert_eq!(sim.world.activity, Activity::Idle);
}

#[test]
fn grades_are_laid_in_order_and_never_twice() {
    let mut sim = sim();
    give(&mut sim, "grit", 100, 20);
    give(&mut sim, "slab", 100, 20);
    let before = sim.hash();
    let refused = |key| Err(Refusal::Rule(key));
    assert_eq!(
        start(&mut sim, "lay_wood_slab", Until::Forever),
        refused(roads::REFUSED_BEFORE)
    );
    assert_eq!(sim.hash(), before);
    set(&mut sim, "wood", 3);
    assert_eq!(
        start(&mut sim, "lay_wood_grit", Until::Forever),
        refused(roads::REFUSED_DONE)
    );
    assert!(start(&mut sim, "lay_wood_slab", Until::Forever).is_ok());
    set(&mut sim, "wood", 5);
    sim.apply(&Command::Stop).unwrap();
    let wood = road(&sim, "wood");
    assert_eq!(roads::lay_now(&sim.content, &sim.world, wood), None);
    for id in ["lay_wood_grit", "lay_wood_slab"] {
        assert_eq!(
            start(&mut sim, id, Until::Forever),
            refused(roads::REFUSED_DONE)
        );
    }
}

#[test]
fn each_stretch_makes_its_place_faster_under_the_shortest_time() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    let saw = action(&sim, "saw_plank_birch");
    let (plain, other) = (sim.plan(fell, None).unwrap(), sim.plan(saw, None));
    set(&mut sim, "wood", 5);
    let faster = sim.plan(fell, None).unwrap();
    // 10% more jobs an hour.
    assert_eq!(faster.steps, plain.steps * 100 / 110);
    assert_eq!(sim.plan(saw, None), other, "another skill's work");
    let (a, b) = (plain.gain_per_hour.0, faster.gain_per_hour.0);
    assert!(a.abs_diff(b) <= a / 100, "the same skill an hour: {a} {b}");
    // At its shortest time already, it is faster still.
    skill(&mut sim, "woodcutting", 100);
    sim.world.familiarity.insert(fell, 100_000);
    let quick = sim.plan(fell, None).unwrap().steps;
    sim.world.roads.laid.clear();
    let least = sim.plan(fell, None).unwrap().steps;
    assert_eq!(quick, least * 100 / 110);
}

#[test]
fn the_markets_road_makes_prices_better_with_one_floor() {
    let mut sim = sim();
    let log = item(&sim, "log_birch");
    let price = |sim: &Sim, n: u64| {
        let better = rules::mods::prices(&sim.content, &sim.world);
        let lot = Lot {
            count: n,
            ql_sum: n * 500_000,
        };
        Goods::new(&sim.content, (log, Rarity::Common), better, [lot]).worth()
    };
    assert_eq!(price(&sim, 1_000), Worth(800));
    set(&mut sim, "market", 3);
    assert_eq!(price(&sim, 1_000), Worth(848));
    // 0.8 x 1.06 = 0.848, and 13 of them 11.02: not 13 floors.
    assert_eq!((price(&sim, 1), price(&sim, 13)), (Worth(0), Worth(11)));
    // Ones dear enough to sell by themselves: 4c each, 4.24c by the road.
    let half = Ql(50 * Ql::SCALE);
    let key = sim.world.bank.put(log, Rarity::Supreme, 1_000, half);
    let says = bank_cmd::sale_of(&sim, key, Pick::Worst, 1_000).pays;
    let coins = sim.world.coins.0;
    let what = rules::command::Holding::Stack(key);
    let sell = bank_cmd::BankCmd::Sell { what, count: 1_000 };
    sim.apply(&Command::Bank(sell)).unwrap();
    let paid = sim.world.coins.0 - coins;
    assert_eq!((paid, says.0), (4_240, 4_240), "what it says it pays");
}

#[test]
fn work_goes_on_to_the_next_road_and_says_when_none_is_left() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    give(&mut sim, "grit", 40, 60);
    give(&mut sim, "slab", 200, 60);
    start(&mut sim, "lay_wood_grit", Until::Forever).unwrap();
    let mut order = vec!["lay_wood_grit".to_owned()];
    let mut why = None;
    for _ in 0..600 {
        for e in advance(&mut sim, 60) {
            if let Event::Stopped { why: w } = e {
                why = Some(w);
            }
        }
        if let Some(now) = working(&sim)
            && order.last().is_some_and(|last| last != now)
        {
            order.push(now.to_owned());
        }
    }
    // The same grade of the next road first, then what is left, by their order.
    let want = [
        "lay_wood_grit",
        "lay_market_grit",
        "lay_wood_slab",
        "lay_market_slab",
    ];
    assert_eq!(order, want);
    assert_eq!(why, Some(StopReason::Rule(roads::STOPPED_DONE.into())));
    let done: Vec<u8> = sim.world.roads.laid.values().map(|l| l.stretches).collect();
    assert_eq!(done, [3, 5]);
}

#[test]
fn work_that_cant_go_on_says_what_the_next_road_lacks() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    give(&mut sim, "grit", 200, 60);
    set(&mut sim, "market", 2);
    start(&mut sim, "lay_wood_grit", Until::Forever).unwrap();
    let events = advance(&mut sim, 60_000);
    let paving = sim.content.tags.get("paving").unwrap();
    let why = StopReason::OutOfAny(paving);
    assert!(events.contains(&Event::Stopped { why }), "{events:?}");
}

#[test]
fn work_with_one_material_used_up_lays_a_road_that_takes_another() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    set(&mut sim, "wood", 3);
    give(&mut sim, "grit", 20, 1);
    give(&mut sim, "slab", 3, 1);
    start(&mut sim, "lay_wood_slab", Until::Forever).unwrap();
    let events = advance(&mut sim, 1_200);
    assert_eq!(working(&sim), Some("lay_market_grit"), "{events:?}");
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    // With nothing left at all, it says so.
    let events = advance(&mut sim, 60_000);
    assert!(sim.world.activity.is_idle());
    assert!(events.iter().any(|e| matches!(e, Event::Stopped { .. })));
}

#[test]
fn a_quality_picked_for_a_grade_holds_on_every_road() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    let worst = |action| {
        let pick = Pick::Worst;
        Command::Setting(SettingCmd::Pick { action, pick })
    };
    let command = worst(action(&sim, "lay_wood_grit"));
    sim.apply(&command).unwrap();
    let pick = |id| sim.world.settings.pick(action(&sim, id));
    assert_eq!(pick("lay_market_grit"), Pick::Worst);
    assert_eq!(pick("lay_wood_slab"), Pick::Best);
}

#[test]
fn a_road_out_of_reach_is_passed_by() {
    let mut sim = sim();
    let content = Arc::clone(&sim.content);
    set(&mut sim, "wood", 5);
    set(&mut sim, "market", 1);
    give(&mut sim, "grit", 200, 60);
    give(&mut sim, "slab", 200, 60);
    // The market's slabs ask for Carpentry 5, which the start lacks.
    skill(&mut sim, "carpentry", 1);
    start(&mut sim, "lay_market_grit", Until::Forever).unwrap();
    let mut why = None;
    for _ in 0..100 {
        for e in advance(&mut sim, 60) {
            if let Event::Stopped { why: w } = e {
                why = Some(w);
            }
        }
    }
    assert!(!sim.unlocked(content.actions.names.get("lay_market_slab").unwrap()));
    assert_eq!(why, Some(StopReason::Rule(roads::STOPPED_DONE.into())));
}

#[test]
fn the_forecast_is_what_playing_takes() {
    // One long stretch, so luck evens out, and work that teaches no more.
    let text = ROADS.replacen(
        "length: 2,\n         gives: [(target: Speed",
        "length: 900,\n         gives: [(target: Speed",
        1,
    );
    assert_ne!(text, ROADS);
    let text = text.replacen("difficulty: \"0\"", "difficulty: \"95\"", 1);
    let files = [("tiny.ron", TINY), ("roads.ron", &text)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
    let mut sim = Sim::new(content, 9);
    skill(&mut sim, "carpentry", 100);
    give(&mut sim, "grit", 9_000, 40);
    let lay = action(&sim, "lay_wood_grit");
    sim.world.familiarity.insert(lay, 100_000);
    let plan = sim.plan(lay, None).unwrap();
    assert!(plan.chance.0 < 900_000_000, "some miss");
    let says = roads::forecast(&sim, lay, &plan).unwrap();
    assert_eq!(says.needs[0].1, 9_000);
    start(&mut sim, "lay_wood_grit", Until::Forever).unwrap();
    let mut steps = 0;
    let wood = road(&sim, "wood");
    while roads::stretches(&sim.world, wood) == 0 {
        advance(&mut sim, 600);
        steps += 600;
    }
    let used = 9_000 - held(&sim, "grit");
    let near = |a: u64, b: u64| a.abs_diff(b) * 100 <= b * 8;
    assert!(near(says.needs[0].0, used), "{says:?}, used {used}");
    assert!(near(says.steps, steps), "{says:?}, took {steps}");
}

/// Materials given back now and then make them last longer: so many fewer are told as
/// needed.
#[test]
fn the_forecast_counts_the_materials_given_back() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    give(&mut sim, "grit", 9_000, 40);
    let lay = action(&sim, "lay_wood_grit");
    let mut plan = sim.plan(lay, None).unwrap();
    plan.chance = Chance::ONE;
    let without = roads::forecast(&sim, lay, &plan).unwrap();
    plan.refund = Chance(Chance::ONE.0 / 2);
    let with = roads::forecast(&sim, lay, &plan).unwrap();
    assert_eq!(with.attempts, without.attempts);
    assert_eq!(without.needs[0].0, 2 * with.needs[0].0, "{with:?}");
    assert_eq!(without.needs[0].1, with.needs[0].1);
}

/// Laying ends for want of materials when it is told to (ticket 0708).
#[test]
fn laying_ends_when_it_is_told_to() {
    const SEEDS: u64 = 40;
    let mut told = 0;
    let mut steps = 0;
    for seed in 0..SEEDS {
        let mut sim = Sim::new(with_roads(), seed);
        skill(&mut sim, "carpentry", 90);
        give(&mut sim, "grit", 300, 40);
        let lay = action(&sim, "lay_wood_grit");
        told += ends(&sim, (lay, None, Until::Forever), &[]).unwrap().steps;
        start(&mut sim, "lay_wood_grit", Until::Forever).unwrap();
        while !sim.world.activity.is_idle() {
            advance(&mut sim, 10);
            steps += 10;
        }
    }
    assert!(
        told.abs_diff(steps) * 100 <= steps * 5,
        "{told}, took {steps}"
    );
}

#[test]
fn time_away_tells_the_stretches() {
    let mut sim = sim();
    skill(&mut sim, "carpentry", 90);
    give(&mut sim, "grit", 400, 60);
    start(&mut sim, "lay_wood_grit", Until::Forever).unwrap();
    let mut live = sim.clone();
    advance(&mut live, 36_000);
    sim.apply(&Command::Away { seconds: 600 }).unwrap();
    let mut events = Vec::new();
    for _ in 0..4 {
        events.extend(sim.apply(&Command::CatchUp { steps: 9_000 }).unwrap());
    }
    assert_eq!(sim.world, live.world);
    let [Event::AwayOver(report)] = events.as_slice() else {
        panic!("{events:?}");
    };
    let want = BTreeMap::from([(road(&sim, "wood"), 3), (road(&sim, "market"), 2)]);
    assert_eq!(report.roads, want);
    let _: &AwayReport = report;
}

/// Two times away, the first report still unread: the player reads one.
#[test]
fn a_report_joined_to_an_unread_one_keeps_the_roads_and_the_pets_of_both() {
    let sim = sim();
    let (wood, market) = (road(&sim, "wood"), road(&sim, "market"));
    let pet = |n: u16| (SkillId(n), Steps(u64::from(n) * 100));
    let report = |roads: &[(RoadId, u8)], n: u16| AwayReport {
        roads: roads.iter().copied().collect(),
        pets: vec![pet(n)],
        ..AwayReport::default()
    };
    let mut both = report(&[(wood, 2)], 1);
    both.join(report(&[(wood, 1), (market, 2)], 2));
    assert_eq!(both.roads, BTreeMap::from([(wood, 3), (market, 2)]));
    assert_eq!(both.pets, [pet(1), pet(2)]);
}

#[test]
fn a_save_keeps_the_roads_and_a_road_this_content_lacks() {
    let mut sim = sim();
    set(&mut sim, "wood", 4);
    set(&mut sim, "market", 1);
    let wood = road(&sim, "wood");
    sim.world.roads.laid.get_mut(&wood).unwrap().part = 150;
    let meta = save::SaveMeta::default();
    let write = |sim: &Sim, meta: &save::SaveMeta| {
        let made = Made::new("tests", ContentHash(sim.content.fingerprint));
        save::to_text(sim, &made, meta)
    };
    let text = write(&sim, &meta);
    let (back, _, _) = save::from_text(with_roads(), &text).unwrap();
    assert_eq!((back.hash(), &back.world), (sim.hash(), &sim.world));
    // The same content with the market's road alone, one stretch shorter.
    let start = ROADS.find("        (id: \"wood\", sort").unwrap();
    let end = ROADS[start..].find("    ],\n    shops").unwrap() + start;
    let less = format!("{}{}", &ROADS[..start], &ROADS[end..]);
    let less = less.replacen("kind: Build", "kind: Rest", 2);
    let files = [("tiny.ron", TINY), ("roads.ron", &less)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
    let (without, meta, _) = save::from_text(content, &text).unwrap();
    assert_eq!(without.world.roads.laid.len(), 1);
    assert!(meta.orphans.contains_key("road:wood"), "{meta:?}");
    let (whole, meta, _) = save::from_text(with_roads(), &write(&without, &meta)).unwrap();
    assert_eq!(whole.world.roads, sim.world.roads);
    assert!(meta.orphans.is_empty(), "{meta:?}");
    // More than there is comes back as the whole road.
    let long = text.replace("stretches:4,part:150", "stretches:99,part:999");
    assert_ne!(long, text);
    let (long, _, _) = save::from_text(with_roads(), &long).unwrap();
    let all = Laid {
        stretches: 5,
        part: 0,
    };
    assert_eq!(roads::laid(&long.world, wood), all);
}

#[test]
fn content_names_what_is_wrong_with_a_road() {
    let errors = |from: &str, to: &str| {
        let text = ROADS.replacen(from, to, 1);
        assert_ne!(text, ROADS, "{from}");
        let files = [("tiny.ron", TINY), ("roads.ron", &text)];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let errors = Content::build(&files).err().unwrap_or_default();
        let all: Vec<String> = errors.iter().map(ToString::to_string).collect();
        all.join("\n")
    };
    for (from, to, says) in [
        ("kind: Build", "kind: Rest", "must be a `Build`"),
        (
            "lay: \"lay_market_slab\"",
            "lay: \"lay_market_grit\"",
            "alone",
        ),
        (
            "lay: \"lay_market_slab\"",
            "lay: \"lay_market_grit\"",
            "builds nothing",
        ),
        ("target: Prices", "target: Damage", "no other bonus"),
        ("length: 2", "length: 0", "needs a `length`"),
        ("load: 60", "load: 0", "needs a `length`"),
        ("\"road.wood\": \"The wood\",", "", "no text `road.wood`"),
    ] {
        let found = errors(from, to);
        assert!(found.contains(says), "{to}: {found}");
    }
}
