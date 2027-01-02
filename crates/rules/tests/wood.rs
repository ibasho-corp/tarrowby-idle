//! The woods filled out (tickets 0325 to 0329): the grove, and the shots that
//! open a fight.

use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::volley;
use rules::combat::{CombatEvent, FightCmd};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::grove::{self, Fell, GroveCmd, GroveEvent, Job, Stage};
use rules::settings::SettingCmd;
use rules::state::{Activity, Lot, Stack, StackKey, Until};
use rules::units::{Pts, Ql, Steps};
use rules::{ActionId, Command, Event, ItemId, Refusal, Sim, VecSink, records, save, work};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// Two woods to grow (one minute and two), other work, and bows.
const WOOD: &str = r#"(
    skills: [(id: "forestry", kind: Main, chars: [("might", "2%")], page: "woodland", icon: "f"),
             (id: "archery", kind: Combat, chars: [("might", "2%")], page: "woodland", icon: "a")],
    items: [
        (id: "cutting_{m}", over: ["birch", "oak"], stack: true, weight: "9g", value: "0.01c", icon: "c"),
        (id: "heart", stack: true, weight: "9g", value: "0.09c", icon: "h"),
        (id: "ore", stack: true, weight: "1kg", value: "0.02c", icon: "o"),
        (id: "bow", weight: "1kg", value: "0.09c", icon: "bow", tool: (kind: "bow"),
         shoots: (skill: "archery", damage: ("8", "8"), draw: "2s")),
        (id: "poor_bow", weight: "1kg", value: "0.09c", icon: "bow", tool: (kind: "bow"),
         shoots: (skill: "archery", damage: ("1", "1"), draw: "2s")),
        (id: "arrow", stack: true, tags: ["arrow"], weight: "9g", value: "0.01c", icon: "arrow",
         shoots: (damage: ("1", "1"))),
        (id: "good_arrow", stack: true, tags: ["arrow"], weight: "9g", value: "0.02c", icon: "arrow",
         shoots: (damage: ("4", "4"))),
    ],
    actions: [
        (id: "grow_birch", skill: "forestry", kind: Grow, time: "10s", difficulty: "0", base_gain: "0",
         inputs: [Item(item: "cutting_birch")], tree: (log: "log_birch", heart: "heart", grows: "1m")),
        (id: "grow_oak", skill: "forestry", kind: Grow, time: "10s", difficulty: "5", base_gain: "0",
         requires: [Skill("forestry", "10")],
         inputs: [Item(item: "cutting_oak")], tree: (log: "log_oak", heart: "heart", grows: "2m")),
        (id: "tend_grove", skill: "forestry", kind: Tend, tab: "fell", time: "10s", min_time: "1s", difficulty: "0",
         base_gain: "0.8", fail_consumes: "0%"),
        (id: "mine", skill: "woodcutting", kind: Gather, tab: "fell", time: "5s", difficulty: "0", base_gain: "0.05",
         never_fails: true, outputs: [(item: "ore")], source_cap: "40"),
        (id: "carve_bow", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "0", base_gain: "0.05",
         inputs: [Item(item: "log_birch")], outputs: [(item: "bow"), (item: "poor_bow"), (item: "arrow"), (item: "good_arrow")]),
    ],
    text: {
        "skill.forestry": "Forestry", "skill.archery": "Archery",
        "item.cutting_{m}": "{M} cutting", "item.cutting_{m}.about": "A shoot.",
        "item.heart": "Heart", "item.heart.about": "Hard.", "item.ore": "Ore", "item.ore.about": "Ore.",
        "item.bow": "Bow", "item.bow.about": "A bow.",
        "item.poor_bow": "Poor bow", "item.poor_bow.about": "A bow.",
        "item.arrow": "Arrow", "item.arrow.about": "An arrow.",
        "item.good_arrow": "Good arrow", "item.good_arrow.about": "An arrow.",
        "action.grow_birch": "Birch", "action.grow_oak": "Oak", "action.tend_grove": "Tend the grove",
        "action.mine": "Mine", "action.carve_bow": "Bow",
    },
)"#;

fn build(more: &str) -> Result<Arc<Content>, String> {
    let files = [("tiny.ron", TINY), ("wood.ron", WOOD), ("more.ron", more)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let built = Content::build(&files).map_err(|e| format!("{e:#?}"))?;
    Ok(Arc::new(built))
}

/// A world with a good level of each skill, a birch and an oak cutting or so.
fn sim() -> Sim {
    let content = build("()").unwrap_or_else(|e| panic!("{e}"));
    let mut sim = Sim::new(content, 11);
    for p in &mut sim.world.skills {
        *p = Pts::points(60);
    }
    give(&mut sim, "cutting_birch", 3, 30);
    give(&mut sim, "cutting_oak", 3, 30);
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn level(sim: &mut Sim, skill: &str, to: u8) {
    let (id, _) = sim
        .content
        .skills
        .find(skill)
        .unwrap_or_else(|| panic!("no {skill}"));
    sim.world.skills[usize::from(id.0)] = Pts::points(u32::from(to));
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

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    if let Err(why) = sim.apply_to(command, &mut sink) {
        panic!("{command:?} refused: {why:?}");
    }
    sink.events
}

fn start(sim: &Sim, id: &str, until: Until) -> Command {
    Command::Start {
        action: action(sim, id),
        target: None,
        until,
    }
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    run(
        sim,
        &Command::Advance {
            steps: seconds * 60,
        },
    )
}

fn wish(sim: &mut Sim, place: u8, wood: &str, old: bool) {
    let wood = Some(action(sim, wood));
    run(sim, &Command::Grove(GroveCmd::Wish { place, wood }));
    fell(sim, place, if old { Fell::Old } else { Fell::Grown });
}

fn fell(sim: &mut Sim, place: u8, when: Fell) {
    run(sim, &Command::Grove(GroveCmd::Fell { place, when }));
}

/// Sees to all that is due, and says what happened.
fn see_to(sim: &mut Sim) -> Vec<Event> {
    let round = start(sim, "tend_grove", Until::Due);
    let mut events = run(sim, &round);
    for _ in 0..200 {
        if grove::due(sim).is_empty() {
            break;
        }
        events.extend(pass(sim, 1));
    }
    assert_eq!(grove::due(sim), [], "it ends");
    events
}

fn doing(sim: &Sim) -> Option<ActionId> {
    match &sim.world.activity {
        Activity::Working(work) => Some(work.action),
        _ => None,
    }
}

#[test]
fn a_tree_is_a_sapling_then_young_then_grown_then_old_and_then_ancient_from_92() {
    let mut sim = sim();
    let tree = grove::Tree {
        wood: action(&sim, "grow_birch"),
        planted: Steps(100),
        tended: 0,
    };
    // A minute is 3,600 steps.
    let mut at = |age: u64| {
        sim.world.now = Steps(100 + age);
        grove::stage(&sim.content, &sim.world, &tree)
    };
    assert_eq!(at(0), (Stage::Sapling, Some(1_200)));
    assert_eq!(at(1_199), (Stage::Sapling, Some(1)));
    assert_eq!(at(1_200), (Stage::Young, Some(2_400)));
    assert_eq!(at(3_599), (Stage::Young, Some(1)));
    assert_eq!(at(3_600), (Stage::Grown, Some(7_200)));
    assert_eq!(at(10_799), (Stage::Grown, Some(1)));
    assert_eq!(at(10_800), (Stage::Old, None));
    assert_eq!(at(9_999_999), (Stage::Old, None), "at 60 it stays old");
    level(&mut sim, "forestry", 91);
    let mut at = |age: u64| {
        sim.world.now = Steps(100 + age);
        let low = grove::stage(&sim.content, &sim.world, &tree);
        let mut high = sim.clone();
        level(&mut high, "forestry", 92);
        (low, grove::stage(&high.content, &high.world, &tree))
    };
    let old = (Stage::Old, None);
    assert_eq!(at(10_799).1, (Stage::Grown, Some(1)));
    assert_eq!(at(10_800), (old, (Stage::Old, Some(10_800))));
    assert_eq!(at(21_599), (old, (Stage::Old, Some(1))));
    assert_eq!(at(21_600), (old, (Stage::Ancient, None)));
}

#[test]
fn a_grove_is_planted_tended_and_felled_and_planted_again() {
    let mut sim = sim();
    assert_eq!(
        sim.check(&start(&sim, "tend_grove", Until::Due)),
        Err(Refusal::Rule(work::REFUSED_NOTHING_DUE))
    );
    wish(&mut sim, 0, "grow_birch", false);
    wish(&mut sim, 1, "grow_oak", true);
    let jobs: Vec<Job> = grove::due(&sim).iter().map(|d| d.job).collect();
    assert_eq!(jobs, [Job::Plant, Job::Plant]);
    see_to(&mut sim);
    assert_eq!(
        (held(&sim, "cutting_birch"), held(&sim, "cutting_oak")),
        (2, 2)
    );
    // Planted, and tended once as saplings.
    let tended = |sim: &Sim, n: usize| sim.world.grove.places[n].tree.map(|t| t.tended);
    assert!(tended(&sim, 0) >= Some(1), "it may be young by now");
    assert_eq!(tended(&sim, 1), Some(1));
    // Three minutes later the birch is old and the oak grown: what was missed is
    // made up before the birch falls, and another is planted.
    pass(&mut sim, 200);
    let logs = held(&sim, "log_birch");
    assert_eq!(records::times(&sim.world, records::GROVE_FELLED), 0);
    let events = see_to(&mut sim);
    let felled = events.iter().find_map(|e| match e {
        Event::Grove(GroveEvent::Felled { old, logs, ql, .. }) => Some((*old, *logs, *ql)),
        _ => None,
    });
    let (old, count, ql) = felled.unwrap();
    assert!(old, "it had stood long enough to be old");
    assert_eq!(count, 55, "40 and a quarter of the level");
    assert_eq!(held(&sim, "log_birch"), logs + 55);
    // 60 and what helps it, 20 more, the care whole.
    assert!(ql >= Ql(70 * Ql::SCALE), "{ql:?}");
    assert_eq!(held(&sim, "heart"), 2);
    assert_eq!(held(&sim, "cutting_birch"), 3, "two back, one planted");
    assert!(tended(&sim, 0) >= Some(1));
    assert_eq!(tended(&sim, 1), Some(3));
    assert!(
        sim.world.grove.places[1].tree.is_some(),
        "the oak waits to be old"
    );
    assert_eq!(records::times(&sim.world, records::GROVE_FELLED), 1);
    // A tree of the woods is none of the grove's.
    let wild = start(&sim, "fell_birch", Until::Forever);
    run(&mut sim, &wild);
    let logs = held(&sim, "log_birch");
    pass(&mut sim, 60);
    assert!(held(&sim, "log_birch") > logs);
    assert_eq!(records::times(&sim.world, records::GROVE_FELLED), 1);
}

#[test]
fn care_is_worth_quality_and_heartwood() {
    let sim = sim();
    let tree = |tended| grove::Tree {
        wood: action(&sim, "grow_birch"),
        planted: Steps(0),
        tended,
    };
    let of = |tended, stage| {
        let eff = (Pts::points(50), Pts::points(50));
        let y = grove::gives(&sim.content, &tree(tended), stage, eff);
        (y.logs, y.ql.0 / 1_000, y.cuttings, y.heart)
    };
    // The tiny content's quality is the skill: 50 (a hair more), 10 or 20 better.
    assert_eq!(of(0, Stage::Grown), (17, 423, 1, 0));
    assert_eq!(of(3, Stage::Grown), (17, 605, 1, 0));
    assert_eq!(of(2, Stage::Old), (52, 634, 2, 0));
    assert_eq!(of(3, Stage::Old), (52, 705, 2, 2));
    // An ancient one gives more logs, and no more of the rest; its fourth care isn't for them.
    assert_eq!(of(3, Stage::Ancient), (72, 705, 2, 2));
    assert_eq!(of(4, Stage::Ancient), (72, 705, 2, 2));
}

/// The content of [`build`], whose ancient trees may give a clear heart, one in `wait` of
/// age: a birch is ancient at six minutes, an oak at twelve.
fn clear_content(wait: &str) -> Arc<Content> {
    let clear = format!("heart: \"heart\", clear: (\"clear\", \"{wait}\")");
    let wood = WOOD.replace("heart: \"heart\"", &clear);
    let more = r#"(
        items: [(id: "clear", stack: true, sure_for: ["board"], weight: "9g", value: "0.09c", icon: "h"),
                (id: "board", stack: true, tags: ["board"], weight: "9g", value: "0.01c", icon: "b"),
                (id: "box", weight: "1kg", value: "0.09c", icon: "b")],
        actions: [
            (id: "cut_board", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "0",
             base_gain: "0.05", inputs: [Item(item: "log_oak")], outputs: [(item: "board")]),
            (id: "make_box", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "0",
             base_gain: "0.05", inputs: [Item(item: "board")], outputs: [(item: "box")]),
        ],
        text: {"item.clear": "Clear heart", "item.clear.about": "Hard.", "item.board": "Board",
               "item.board.about": "A board.", "item.box": "Box", "item.box.about": "A box.",
               "action.cut_board": "Board", "action.make_box": "Box"},
    )"#;
    let files = [("tiny.ron", TINY), ("wood.ron", &wood), ("more.ron", more)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

/// A world of [`clear_content`] at Forestry 92 with a birch at the first place, planted `age`
/// minutes ago and left to become ancient.
fn clear_sim(seed: u64, wait: &str, (age, tended): (u64, u8)) -> Sim {
    let mut sim = Sim::new(clear_content(wait), seed);
    for p in &mut sim.world.skills {
        *p = Pts::points(92);
    }
    sim.world.now = Steps(age * 3_600);
    let wood = action(&sim, "grow_birch");
    sim.world.grove.places = vec![grove::Place {
        wood: None,
        fell: Fell::Ancient,
        tree: Some(grove::Tree {
            wood,
            planted: Steps(0),
            tended,
        }),
    }];
    sim
}

#[test]
fn only_an_ancient_tree_tended_four_times_may_give_a_clear_heart() {
    let odds = |wait: &str, tended, stage| {
        let sim = clear_sim(1, wait, (6, tended));
        let tree = sim.world.grove.places[0].tree.unwrap();
        let level = (Pts::points(92), Pts::points(92));
        let clear = grove::gives(&sim.content, &tree, stage, level).clear;
        clear.map(|(item, chance)| (item == crate::item(&sim, "clear"), chance.0))
    };
    // Six minutes of 24; certain at most.
    assert_eq!(odds("24m", 4, Stage::Ancient), Some((true, 250_000_000)));
    assert_eq!(odds("1m", 4, Stage::Ancient), Some((true, 1_000_000_000)));
    assert_eq!(odds("24m", 3, Stage::Ancient), None);
    assert_eq!(odds("24m", 4, Stage::Old), None);
    assert_eq!(odds("24m", 4, Stage::Grown), None);
    let content = clear_content("24m");
    let chance = |name: &str| {
        let (wood, _) = content.actions.find(name).unwrap();
        grove::clear_odds(&content, wood).unwrap().1.0
    };
    assert_eq!(chance("grow_oak"), 2 * chance("grow_birch"), "its age");

    // Felled: an old one never, an ancient one whatever it was tended before, as the round
    // makes that up first; one left standing for long has no better chance.
    let felled = |(age, tended), when, skill, seed| {
        let mut sim = clear_sim(seed, "24m", (age, tended));
        level(&mut sim, "forestry", skill);
        sim.world.grove.places[0].fell = when;
        see_to(&mut sim);
        assert!(sim.world.grove.places.iter().all(|p| p.tree.is_none()));
        held(&sim, "clear")
    };
    let many = |tree, when, skill, of: u64| -> u64 {
        (0..of).map(|seed| felled(tree, when, skill, seed)).sum()
    };
    assert_eq!(many((4, 3), Fell::Old, 92, 40), 0);
    assert_eq!(many((300, 3), Fell::Old, 91, 40), 0, "below the level");
    for tree in [(6, 4), (6, 0), (300, 3)] {
        let all = many(tree, Fell::Ancient, 92, 200);
        assert!((30..=70).contains(&all), "{all} of 200: {tree:?}");
    }
}

#[test]
fn ancient_trees_wait_for_their_level_and_change_nothing_by_themselves() {
    let mut sim = sim();
    level(&mut sim, "forestry", 91);
    wish(&mut sim, 0, "grow_birch", true);
    let ancient = Command::Grove(GroveCmd::Fell {
        place: 0,
        when: Fell::Ancient,
    });
    assert!(matches!(sim.check(&ancient), Err(Refusal::Locked(_))));
    assert_eq!(sim.world.grove.places[0].fell, Fell::Old);
    level(&mut sim, "forestry", 92);
    assert_eq!(sim.world.grove.places[0].fell, Fell::Old, "as it was");
    assert_eq!(sim.check(&ancient), Ok(()));
}

#[test]
fn a_tree_left_to_become_ancient_is_tended_once_more_and_stands_twice_as_long() {
    let mut sim = sim();
    level(&mut sim, "forestry", 92);
    wish(&mut sim, 0, "grow_birch", true);
    wish(&mut sim, 1, "grow_birch", true);
    fell(&mut sim, 1, Fell::Ancient);
    see_to(&mut sim);
    let cutting = Command::Grove(GroveCmd::Wish {
        place: 1,
        wood: None,
    });
    run(&mut sim, &cutting);
    // Both are old: one is felled, and the other tended for the fourth time.
    pass(&mut sim, 200);
    see_to(&mut sim);
    let here = sim.world.grove.places[1];
    let tree = here.tree.unwrap_or_else(|| panic!("it stands"));
    assert_eq!(tree.tended, grove::CARE_ANCIENT);
    assert_eq!(records::times(&sim.world, records::GROVE_FELLED), 1);
    let whole = grove::stands(&sim.content, tree.wood, Fell::Ancient);
    assert_eq!(whole, 2 * grove::stands(&sim.content, tree.wood, Fell::Old));
    let left = grove::ready_in(&sim.content, sim.world.now, &here);
    assert_eq!(left, Some(tree.planted.0 + whole - sim.world.now.0));
    // Nothing more is due for it until then.
    assert!(grove::due(&sim).iter().all(|due| due.place != 1));
    pass(&mut sim, 180);
    let logs = held(&sim, "log_birch");
    let events = see_to(&mut sim);
    let felled = events.iter().filter_map(|e| match e {
        Event::Grove(GroveEvent::Felled { logs, .. }) => Some(*logs),
        _ => None,
    });
    // 60 and a quarter of the level; the old one beside it 40.
    assert!(felled.collect::<Vec<_>>().contains(&83));
    assert!(held(&sim, "log_birch") > logs);
    assert_eq!(sim.world.grove.places[1].tree, None);
}

#[test]
fn a_clear_heart_is_a_rare_unit_beside_the_rest_and_needs_no_room() {
    let mut sim = clear_sim(2, "6m", (6, 4));
    // Logs, hearts and cuttings have a stack to go to, and there is no slot besides.
    sim.world.bank.slots = 0;
    see_to(&mut sim);
    let clear = item(&sim, "clear");
    let there: Vec<_> = sim.world.bank.stacks_of(clear).collect();
    assert_eq!((there.len(), there[0].1.count), (1, 1));
    assert_eq!(there[0].0.rarity, rules::state::Rarity::Rare);
    let heart = item(&sim, "heart");
    let hearts = sim.world.bank.hold.iter().filter(|(k, _)| k.item == heart);
    assert_eq!(hearts.map(|(_, s)| s.count).sum::<u64>(), 2, "as ever");
    assert!(sim.world.bank.hold.iter().all(|(k, _)| k.item != clear));
}

#[test]
fn clear_hearts_are_the_same_away_and_live_and_over_a_save() {
    let mut live = clear_sim(5, "12m", (6, 4));
    for place in 0..4 {
        wish(&mut live, place, "grow_birch", true);
        fell(&mut live, place, Fell::Ancient);
    }
    give(&mut live, "cutting_birch", 20, 30);
    let content = Arc::clone(&live.content);
    let mut away = live.clone();
    for _ in 0..24 {
        if live.check(&start(&live, "tend_grove", Until::Due)).is_ok() {
            for sim in [&mut live, &mut away] {
                let round = start(sim, "tend_grove", Until::Due);
                run(sim, &round);
            }
        }
        pass(&mut live, 77);
        // A save in between: the wish for ancient trees and the fourth tending are in it.
        let text = text_of(&live, &save::SaveMeta::default());
        let places = live.world.grove.places.clone();
        live = save::from_text(Arc::clone(&content), &text).unwrap().0;
        assert_eq!(live.world.grove.places, places);
        pass(&mut live, 223);
        run(&mut away, &Command::Away { seconds: 300 });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 1_234 });
        }
        assert_eq!(live.hash(), away.hash());
    }
    assert!(held(&live, "clear") > 2, "{}", held(&live, "clear"));
    let places = &live.world.grove.places;
    assert!(places.iter().all(|p| p.fell == Fell::Ancient));
}

#[test]
fn a_save_from_before_ancient_trees_loads_as_it_was() {
    let mut old = clear_sim(3, "6m", (4, 3));
    old.world.skills.fill(Pts::points(95));
    give(&mut old, "clear", 2, 30);
    fell(&mut old, 0, Fell::Old);
    wish(&mut old, 1, "grow_oak", false);
    let text = text_of(&old, &save::SaveMeta::default());
    assert!(!text.contains("ancient"), "as it was written before");
    let mut now = save::from_text(Arc::clone(&old.content), &text).unwrap().0;
    assert_eq!(now.world.grove.places, old.world.grove.places);
    assert_eq!(now.world.grove.places[0].fell, Fell::Old);
    assert_eq!(held(&now, "clear"), 2);
    // Its old tree is ready as ever, with no fourth tending.
    let jobs: Vec<Job> = grove::due(&now).iter().map(|d| d.job).collect();
    assert_eq!(jobs, [Job::Fell]);
    see_to(&mut now);
    assert_eq!(held(&now, "clear"), 2, "an old tree gives none");
    assert_eq!(held(&now, "heart"), 2);
}

#[test]
fn a_save_from_before_clear_hearts_loads_the_same() {
    // Written by a content without them, its trees and its heartwood are all there.
    let mut old = busy(4);
    give(&mut old, "heart", 7, 30);
    old.world.activity = Activity::Idle;
    let text = text_of(&old, &save::SaveMeta::default());
    let (now, ..) = save::from_text(clear_content("12m"), &text).unwrap();
    assert_eq!(held(&now, "heart"), 7);
    let trees = |sim: &Sim| {
        let places = sim.world.grove.places.iter();
        let trees = places.map(|p| (p.fell, p.tree.map(|t| (t.planted, t.tended))));
        trees.collect::<Vec<_>>()
    };
    assert!(trees(&now).iter().any(|(_, tree)| tree.is_some()));
    assert_eq!(trees(&now), trees(&old));
}

#[test]
fn what_a_tree_gives_by_chance_must_be_a_sure_material() {
    let plain = WOOD.replacen("heart: \"heart\"", "clear: (\"heart\", \"12m\")", 1);
    let files = [("tiny.ron", TINY), ("wood.ron", &plain)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let errors = format!("{:?}", Content::build(&files).unwrap_err());
    assert!(
        errors.contains("comes from ancient trees, and needs a `sure_for`"),
        "{errors}"
    );
}

#[test]
fn a_changed_wish_waits_for_the_tree_and_a_lacking_cutting_is_passed_by() {
    let mut sim = sim();
    wish(&mut sim, 0, "grow_birch", false);
    see_to(&mut sim);
    wish(&mut sim, 0, "grow_oak", false);
    let birch = action(&sim, "grow_birch");
    assert_eq!(sim.world.grove.places[0].tree.unwrap().wood, birch);
    pass(&mut sim, 61);
    see_to(&mut sim);
    let oak = action(&sim, "grow_oak");
    assert_eq!(sim.world.grove.places[0].tree.unwrap().wood, oak);
    // Two places want an oak and one cutting is left.
    let cutting = item(&sim, "cutting_oak");
    for stack in &mut sim.world.bank.stacks {
        if stack.0.item == cutting {
            stack.1.take(1);
        }
    }
    assert_eq!(held(&sim, "cutting_oak"), 1);
    wish(&mut sim, 1, "grow_oak", false);
    wish(&mut sim, 2, "grow_oak", false);
    assert_eq!(grove::due(&sim).len(), 1);
    see_to(&mut sim);
    assert!(sim.world.grove.places[2].tree.is_none());
    // No more wanted there: the tree stands until it is felled, none follows.
    run(
        &mut sim,
        &Command::Grove(GroveCmd::Wish {
            place: 0,
            wood: None,
        }),
    );
    pass(&mut sim, 125);
    see_to(&mut sim);
    assert_eq!(sim.world.grove.places[0].tree, None);
}

#[test]
fn a_rare_cutting_is_never_planted_by_itself() {
    let mut sim = sim();
    let cutting = item(&sim, "cutting_birch");
    let plain = rules::state::StackKey::common(cutting);
    sim.world.bank.stacks.retain(|key, _| key.item != cutting);
    let rare = sim.world.bank.put(
        cutting,
        rules::state::Rarity::Fantastic,
        1,
        Ql(30 * Ql::SCALE),
    );
    assert_ne!(rare.rarity, plain.rarity);
    wish(&mut sim, 0, "grow_birch", false);
    assert_eq!(grove::due(&sim), []);
    // With plain ones too, those go and the rare one stays.
    give(&mut sim, "cutting_birch", 1, 90);
    see_to(&mut sim);
    assert!(sim.world.grove.places[0].tree.is_some());
    assert_eq!(sim.world.bank.count(rare), 1);
    assert_eq!(held(&sim, "cutting_birch"), 1);
}

#[test]
fn places_and_woods_open_with_the_skill() {
    let mut sim = sim();
    let oak = Some(action(&sim, "grow_oak"));
    let wish = |place, wood| Command::Grove(GroveCmd::Wish { place, wood });
    assert_eq!(grove::open(&sim.content, &sim.world), 10);
    assert_eq!(sim.check(&wish(9, oak)), Ok(()));
    assert_eq!(sim.check(&wish(10, oak)), Err(Refusal::Unknown));
    level(&mut sim, "forestry", 1);
    assert_eq!(grove::open(&sim.content, &sim.world), 4);
    assert!(matches!(sim.check(&wish(0, oak)), Err(Refusal::Locked(_))));
    let mine = Some(action(&sim, "mine"));
    assert_eq!(sim.check(&wish(0, mine)), Err(Refusal::Unknown));
    assert_eq!(
        (grove::opens(3), grove::opens(4), grove::opens(11)),
        (None, Some(10), Some(80))
    );
    assert_eq!(
        sim.check(&start(&sim, "grow_birch", Until::Forever)),
        Err(Refusal::Rule(grove::REFUSED_PLANT_IT))
    );
}

#[test]
fn a_tree_with_no_room_in_the_bank_is_felled_into_the_hold() {
    let mut sim = sim();
    wish(&mut sim, 0, "grow_birch", false);
    see_to(&mut sim);
    pass(&mut sim, 61);
    let log = item(&sim, "log_birch");
    sim.world.bank.stacks.retain(|key, _| key.item != log);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    see_to(&mut sim);
    assert_eq!(held(&sim, "log_birch"), 0);
    let hold = sim.world.bank.hold.iter();
    let logs = hold.filter(|(key, _)| key.item == log);
    assert!(logs.map(|(_, units)| units.count).sum::<u64>() > 0);
}

#[test]
fn seeing_to_the_grove_goes_back_to_what_it_took_the_place_of() {
    let mut sim = sim();
    let fell = start(&sim, "fell_birch", Until::Forever);
    run(&mut sim, &fell);
    wish(&mut sim, 0, "grow_birch", false);
    let events = see_to(&mut sim);
    assert_eq!(doing(&sim), Some(action(&sim, "fell_birch")));
    let stops = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
    assert!(!stops, "nothing stopped");
    // From idle, back to the last gathering; with none ever, to idle.
    run(&mut sim, &Command::Stop);
    assert!(sim.world.activity.is_idle());
    let fell = action(&sim, "fell_birch");
    for last in [Some(fell), None] {
        run(&mut sim, &Command::Stop);
        sim.world.gathering = last;
        let place = 1 + u8::from(last.is_none());
        wish(&mut sim, place, "grow_birch", false);
        let events = see_to(&mut sim);
        assert_eq!(doing(&sim), last);
        assert!(events.contains(&Event::Stopped {
            why: StopReason::UntilMet
        }));
    }
}

/// A sim that fights the rat with a bow and `arrows` arrows.
fn archer(arrows: u32) -> Sim {
    let mut sim = sim();
    for (id, n) in [("poor_bow", 1), ("bow", 1), ("arrow", arrows)] {
        if n > 0 {
            give(&mut sim, id, n, 50);
        }
    }
    sim
}

fn engage(sim: &mut Sim) -> Vec<Event> {
    let area = rules::AreaId(0);
    run(
        sim,
        &Command::Fight(FightCmd::Engage {
            area,
            creature: None,
        }),
    )
}

#[test]
fn a_fight_opens_with_shots_and_a_foe_felled_on_the_way_never_strikes() {
    let mut sim = archer(500);
    let bow = volley::bow(&sim.content, &sim.world).unwrap();
    let best = sim.world.bank.instances[&bow.id].item;
    assert_eq!(best, item(&sim, "bow"), "the one that does most");
    engage(&mut sim);
    let mut struck_early = 0;
    let (mut shots, mut felled) = (0, 0);
    for _ in 0..600 {
        let on_the_way = match &sim.world.activity {
            Activity::Fighting(f) => f.volley.is_some(),
            _ => break,
        };
        // Half a second at a time: a swing and a foe's arrival never share one.
        for e in run(&mut sim, &Command::Advance { steps: 1 }) {
            match e {
                Event::Combat(CombatEvent::Shot { .. }) => shots += 1,
                Event::Combat(CombatEvent::Killed { .. }) if on_the_way => felled += 1,
                Event::Combat(CombatEvent::Struck { .. } | CombatEvent::Swung { .. })
                    if on_the_way =>
                {
                    struck_early += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(struck_early, 0);
    assert!(shots >= 2, "{shots}");
    let events = pass(&mut sim, 1_200);
    felled += events
        .iter()
        .filter(|e| matches!(e, Event::Combat(CombatEvent::Killed { .. })))
        .count();
    assert!(felled > 0);
    let used = 500 - held(&sim, "arrow");
    let shot = shots
        + events
            .iter()
            .filter(|e| matches!(e, Event::Combat(CombatEvent::Shot { .. })))
            .count() as u64;
    // One in four is lost.
    assert!(
        used * 100 > shot * 15 && used * 100 < shot * 35,
        "{used} of {shot}"
    );
    let (archery, _) = sim.content.skills.find("archery").unwrap();
    assert!(sim.world.skills[usize::from(archery.0)] > Pts::points(60));
}

#[test]
fn a_rare_bow_that_hits_harder_opens_the_fight_before_a_better_made_one() {
    let mut sim = archer(5);
    let bow = item(&sim, "bow");
    // 6% more damage is worth six points of quality at 50.
    for (ql, opens) in [(46, true), (40, false)] {
        let id = sim.world.new_instance();
        let rare = rules::state::Instance {
            rarity: rules::state::Rarity::Rare,
            ..rules::state::Instance::new(bow, Ql(ql * Ql::SCALE))
        };
        sim.world.bank.instances.insert(id, rare);
        let used = volley::bow(&sim.content, &sim.world).unwrap().id;
        assert_eq!(used == id, opens, "{ql}");
        sim.world.bank.instances.remove(&id);
    }
}

#[test]
fn with_no_arrow_or_the_bow_put_by_a_fight_is_as_before() {
    let plain = {
        let mut sim = sim();
        engage(&mut sim);
        pass(&mut sim, 300);
        sim
    };
    let mut none = archer(0);
    engage(&mut none);
    pass(&mut none, 300);
    let mut off = archer(50);
    run(&mut off, &Command::Setting(SettingCmd::Bow(false)));
    engage(&mut off);
    pass(&mut off, 300);
    assert_eq!(held(&off, "arrow"), 50);
    for sim in [&none, &off] {
        assert_eq!(sim.world.rng, plain.world.rng, "draw for draw");
        assert_eq!(sim.world.activity, plain.world.activity);
        assert_eq!(sim.world.body, plain.world.body);
    }
}

#[test]
fn the_best_arrow_that_isnt_locked_is_shot_and_the_last_says_so() {
    let mut sim = archer(2);
    give(&mut sim, "good_arrow", 9, 50);
    let (good, plain) = (item(&sim, "good_arrow"), item(&sim, "arrow"));
    let next = |sim: &Sim| volley::arrow(&sim.content, &sim.world).map(|k| k.item);
    assert_eq!(next(&sim), Some(good));
    assert_eq!(volley::arrows(&sim.content, &sim.world), 11);
    for (key, stack) in &mut sim.world.bank.stacks {
        stack.locked = key.item == good;
    }
    assert_eq!(next(&sim), Some(plain));
    engage(&mut sim);
    let events = pass(&mut sim, 900);
    let gone = |e: &&Event| matches!(e, Event::Combat(CombatEvent::NoArrows { .. }));
    assert_eq!(events.iter().filter(gone).count(), 1);
    assert_eq!((held(&sim, "arrow"), held(&sim, "good_arrow")), (0, 9));
    assert!(
        matches!(sim.world.activity, Activity::Fighting(_)),
        "it goes on"
    );
}

#[test]
fn an_away_report_says_which_arrows_ran_out() {
    let mut sim = archer(3);
    engage(&mut sim);
    run(&mut sim, &Command::Away { seconds: 1_200 });
    let mut report = None;
    while sim.world.away.is_some() {
        for e in run(&mut sim, &Command::CatchUp { steps: 9_000 }) {
            if let Event::AwayOver(r) = e {
                report = Some(*r);
            }
        }
    }
    assert_eq!(held(&sim, "arrow"), 0);
    let ran_out = report.unwrap().ran_out;
    let arrows: Vec<ItemId> = ran_out.keys().copied().collect();
    assert_eq!(arrows, [item(&sim, "arrow")]);
    assert!(ran_out.values().all(|at| at.0 > 0), "{ran_out:?}");
}

#[test]
fn a_foe_felled_on_the_way_by_something_else_takes_the_volley_with_it() {
    let mut sim = archer(500);
    engage(&mut sim);
    pass(&mut sim, 1);
    rules::combat::struck(&mut sim, Ql::MAX, &mut VecSink::new(0));
    let fight = |sim: &Sim| match &sim.world.activity {
        Activity::Fighting(f) => (f.foe.is_some(), f.volley.is_some()),
        other => panic!("{other:?}"),
    };
    assert_eq!(fight(&sim), (false, false));
    // The next one comes, and is met with arrows again.
    let events = pass(&mut sim, 120);
    let spawned = |e: &Event| matches!(e, Event::Combat(CombatEvent::Spawned { .. }));
    assert!(events.iter().any(spawned));
}

#[test]
fn a_row_that_makes_no_sense_is_named() {
    let bad = |row: &str, why: &str| {
        let more = format!("(actions: [{row}], text: {{\"action.x\": \"X\"}})");
        let error = build(&more).unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    bad(
        r#"(id: "x", skill: "forestry", kind: Grow, time: "1s", difficulty: "0", base_gain: "0")"#,
        "a `Grow` has a `tree`",
    );
    let bow = r#"(items: [(id: "x", stack: true, weight: "1g", value: "0.01c", icon: "x",
        shoots: (skill: "archery", damage: ("1", "2"), draw: "1s"))])"#;
    assert!(build(bow).unwrap_err().contains("doesn't stack"));
}

/// A grove and a bow, some time in.
fn busy(seed: u64) -> Sim {
    let mut sim = archer(30);
    sim.world.rng = rules::luck::Rngs::new(seed);
    wish(&mut sim, 0, "grow_birch", false);
    wish(&mut sim, 1, "grow_oak", true);
    see_to(&mut sim);
    sim
}

/// The save of `sim`, and it read back on `content`.
fn text_of(sim: &Sim, meta: &save::SaveMeta) -> String {
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    save::to_text(sim, &made, meta)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// However the time is split, live or away, and saved on the way or not:
    /// one world.
    #[test]
    fn any_split_live_or_away_gives_the_same_world(
        seed in 0u64..1_000, cuts in prop::collection::vec(1u32..9_000, 1..6), which in 0u8..2,
    ) {
        let mut whole = busy(seed);
        if which == 0 {
            engage(&mut whole);
        } else {
            let mine = start(&whole, "mine", Until::Forever);
            run(&mut whole, &mine);
            pass(&mut whole, 70);
            let round = start(&whole, "tend_grove", Until::Due);
            run(&mut whole, &round);
        }
        let mut split = whole.clone();
        let mut away = whole.clone();
        let total: u32 = cuts.iter().sum::<u32>() / 60 * 60;
        run(&mut whole, &Command::Advance { steps: total });
        run(&mut away, &Command::Away { seconds: u64::from(total / 60) });
        let mut left = total;
        for cut in cuts {
            let steps = cut.min(left);
            left -= steps;
            run(&mut split, &Command::Advance { steps });
            if away.world.away.is_some() {
                run(&mut away, &Command::CatchUp { steps });
            }
            let text = text_of(&split, &save::SaveMeta::default());
            split = save::from_text(Arc::clone(&split.content), &text).unwrap().0;
        }
        prop_assert_eq!(split.hash(), whole.hash());
        prop_assert_eq!(away.hash(), whole.hash());
    }
}

#[test]
fn a_wood_the_content_forgot_is_kept_and_comes_back() {
    let mut sim = busy(3);
    sim.world.activity = Activity::Idle;
    // A content without the grove: its trees are kept aside.
    let tiny = rules::content::fixtures::tiny();
    let text = text_of(&sim, &save::SaveMeta::default());
    let (lost, meta, _) = save::from_text(tiny, &text).unwrap();
    assert!(lost.world.grove.places.iter().all(|p| p.tree.is_none()));
    let again = text_of(&lost, &meta);
    let (back, ..) = save::from_text(Arc::clone(&sim.content), &again).unwrap();
    assert_eq!(back.world.grove, sim.world.grove);
}

#[test]
fn a_world_that_never_used_them_has_none_of_it_in_its_save() {
    let sim = sim();
    let text = text_of(&sim, &save::SaveMeta::default());
    for word in ["places", "volley", "no_bow"] {
        assert!(!text.contains(word), "{word}");
    }
}

/// Fills the hold with ten kinds of `filler`.
fn hold_full(sim: &mut Sim, filler: ItemId) -> Vec<(StackKey, Stack)> {
    let kinds = usize::from(sim.content.tuning.start.hold_kinds);
    let kinds = (0..=u8::MAX).take(kinds).map(|tier| StackKey {
        tier,
        ..StackKey::common(filler)
    });
    let one = Lot::of(1, Ql(200_000));
    let one = Stack::of_lots(one, &[one], Ql(200_000));
    sim.world.bank.hold = kinds.map(|key| (key, one.clone())).collect();
    sim.world.bank.hold.clone()
}

#[test]
fn a_grown_tree_waits_while_the_hold_is_full_too() {
    let mut sim = sim();
    wish(&mut sim, 0, "grow_birch", false);
    see_to(&mut sim);
    pass(&mut sim, 61);
    let log = item(&sim, "log_birch");
    sim.world.bank.stacks.retain(|key, _| key.item != log);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let filler = item(&sim, "arrow");
    let hold = hold_full(&mut sim, filler);
    // The tending goes on; the tree stands.
    let mut away = sim.clone();
    see_to(&mut sim);
    assert!(sim.world.grove.places[0].tree.is_some() && grove::no_room(&sim));
    let round = start(&sim, "tend_grove", Until::Due);
    assert_eq!(sim.check(&round), Err(Refusal::BankFull));
    assert_eq!(sim.world.bank.hold, hold);
    run(&mut away, &round);
    run(&mut away, &Command::Away { seconds: 3_600 });
    run(&mut away, &Command::CatchUp { steps: 216_000 });
    assert!(away.world.grove.places[0].tree.is_some());
    assert_eq!(away.world.bank.hold, hold);
    // Kinds that are in the hold already come in.
    let logs = hold_full(&mut sim, log);
    sim.world.bank.hold.truncate(logs.len() - 2);
    see_to(&mut sim);
    let units = |hold: &[(StackKey, Stack)]| hold.iter().map(|(_, s)| s.count).sum::<u64>();
    assert!(units(&sim.world.bank.hold) > units(&logs));
}
