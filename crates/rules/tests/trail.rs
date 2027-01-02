//! Trails (ticket 0784): the signs of Tracking, and the prime animal at the end.

use std::sync::Arc;

use rules::autosell::{self, AutoSell};
use rules::bank_cmd::BankCmd;
use rules::command::Command;
use rules::content::Content;
use rules::content::ContentFile;
use rules::content::fixtures::TINY;
use rules::event::{Discard, Event, VecSink};
use rules::ids::ActionId;
use rules::refusal::Refusal;
use rules::save::{self, SaveMeta};
use rules::settings::SettingCmd;
use rules::sim::Sim;
use rules::state::{Activity, Pile, Rarity, Until};
use rules::trail::{self, TrailEvent};
use rules::units::{Pts, Ql, Steps};
use shuyi_core::made::{ContentHash, Made};

const WILD: &str = r#"(
    pages: [(id: "wild", group: "gathering", layout: Cards, icon: "w", sort: 20,
             hosts: ["tracking", "sewing"])],
    skills: [
        (id: "tracking", kind: Passive, page: "wild", icon: "t"),
        (id: "sewing", kind: Main, page: "wild", icon: "s"),
    ],
    items: [
        (id: "skin", stack: true, tags: ["leather"], weight: "1kg", value: "0.17c", icon: "i"),
        (id: "down", stack: true, weight: "1kg", value: "0.03c", icon: "i"),
        (id: "best_hide", stack: true, sure_for: ["leather"], weight: "1kg", value: "0.40c", icon: "i"),
        (id: "boots", weight: "1kg", value: "1.00c", icon: "i"),
    ],
    actions: [
        (id: "boar", skill: "tracking", kind: Gather, time: "30s", min_time: "22s", difficulty: "5",
         base_gain: "0.055", trail: (TRAIL, "best_hide", 1), extra: "way", source_cap: "40",
         rarity: false),
        (id: "stag", skill: "tracking", kind: Gather, time: "30s", difficulty: "0",
         base_gain: "0.055", never_fails: true, trail: (5, "best_hide", 1), rarity: false),
        (id: "deer", skill: "tracking", kind: Gather, time: "30s", difficulty: "0",
         base_gain: "0.055", never_fails: true, trail: (5, "skin", 6), rarity: false),
        (id: "cut_skin", skill: "sewing", kind: Gather, time: "5s", difficulty: "0",
         base_gain: "0.05", never_fails: true, outputs: [(item: "skin")]),
        (id: "sew", skill: "sewing", kind: Make, time: "5s", difficulty: "0", base_gain: "0.05",
         never_fails: true, inputs: [Tag(tag: "leather", count: 1)], outputs: [(item: "boots")]),
    ],
    loot: [(id: "way", nothing: 50, entries: [(item: "down", weight: 50)])],
    text: {
        "page.wild": "Wild",
        "skill.tracking": "Tracking", "skill.sewing": "Sewing",
        "item.skin": "Skin", "item.skin.about": "A skin.", "item.down": "Down",
        "item.down.about": "Down.", "item.best_hide": "Best hide",
        "item.best_hide.about": "The best.", "item.boots": "Boots", "item.boots.about": "Boots.",
        "action.boar": "Boar", "action.deer": "Deer", "action.stag": "Stag", "action.cut_skin": "Skin", "action.sew": "Boots",
    },
)"#;

fn built(text: &str) -> Result<Content, String> {
    let files = [("tiny.ron", TINY), ("wild.ron", text)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files).map_err(|e| format!("{e:?}"))
}

/// The content, the boar's trail `signs` long.
fn content(signs: u32) -> Arc<Content> {
    let text = WILD.replace("TRAIL", &signs.to_string());
    Arc::new(built(&text).unwrap_or_else(|e| panic!("{e}")))
}

/// A new game on that content, with room in the bank.
fn sim(signs: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(content(signs), seed);
    sim.world.bank.slots = 10;
    sim
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let id = sim.content.actions.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn start(sim: &mut Sim, name: &str, until: Until) {
    let action = action(sim, name);
    let command = Command::Start {
        action,
        target: None,
        until,
    };
    let done = sim.apply_to(&command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{name}: {why:?}"));
}

fn advance(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let mut sink = VecSink::default();
    let steps = seconds * u32::try_from(Steps::secs(1).0).unwrap_or(0);
    let done = sim.apply_to(&Command::Advance { steps }, &mut sink);
    done.unwrap_or_else(|why| panic!("{why:?}"));
    sink.events
}

fn signs(sim: &Sim, name: &str) -> (u32, u32) {
    let signs = trail::signs(&sim.content, &sim.world, action(sim, name));
    signs.unwrap_or_else(|| panic!("{name} is no trail"))
}

/// How many best hides the bank has, each a Rare unit.
fn hides(sim: &Sim) -> u64 {
    let id = sim.content.items.names.get("best_hide");
    let id = id.unwrap_or_else(|| panic!("no best_hide"));
    let all = sim.world.bank.stacks_of(id);
    all.inspect(|(key, _)| assert_eq!(key.rarity, Rarity::Rare))
        .map(|(_, s)| s.count)
        .sum()
}

fn over(events: &[Event]) -> usize {
    let over = |e: &&Event| matches!(e, Event::Trail(TrailEvent::Over { .. }));
    events.iter().filter(over).count()
}

#[test]
fn a_trail_ends_after_exactly_its_signs_with_one_hide_and_begins_again() {
    for seed in 0..20 {
        let mut sim = sim(12, seed);
        let boar = action(&sim, "boar");
        start(&mut sim, "boar", Until::Forever);
        let (mut found, mut tries, mut ends) = (0, 0, 0);
        while ends < 3 {
            for event in advance(&mut sim, 5) {
                match event {
                    Event::Completed { success, .. } => {
                        tries += 1;
                        found += u32::from(success);
                    }
                    Event::Trail(TrailEvent::Over { action, ql, .. }) => {
                        ends += 1;
                        assert_eq!(action, boar);
                        assert!(ql <= Ql(40 * Ql::SCALE), "{ql:?}");
                    }
                    Event::Stopped { why } => panic!("{why:?}"),
                    _ => {}
                }
            }
            assert_eq!(signs(&sim, "boar"), (found % 12, 12), "{seed}");
            assert_eq!(u64::from(found / 12), hides(&sim), "{seed}");
            assert_eq!(trail::found(&sim.world, boar), found / 12, "{seed}");
        }
        assert!(tries > found, "{seed}: some tries find no sign");
        assert!(matches!(sim.world.activity, Activity::Working(_)));
    }
}

#[test]
fn the_forecast_counts_what_the_tries_teach_and_changes_nothing() {
    for (level, seed) in [(1, 1), (1, 2), (50, 3), (99, 4)] {
        let mut sim = sim(420, seed);
        let boar = action(&sim, "boar");
        let skill = sim.content.actions.get(boar).skill;
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
        let (before, plan) = (sim.world.clone(), sim.plan(boar, None).unwrap());
        let says = trail::forecast(&sim, &plan) / Steps::secs(1).0;
        assert_eq!(sim.world, before);
        start(&mut sim, "boar", Until::Forever);
        let mut took = 0;
        while trail::found(&sim.world, boar) == 0 {
            advance(&mut sim, 10);
            took += 10;
        }
        let off = says.abs_diff(took) * 100 / took;
        assert!(off <= 15, "level {level}: {says} for {took} s");
    }
    // What is no trail has no signs left.
    let sim = sim(420, 1);
    let plan = sim.plan(action(&sim, "cut_skin"), None).unwrap();
    assert_eq!(trail::forecast(&sim, &plan), 0);
}

#[test]
fn a_trail_left_keeps_its_signs() {
    let mut sim = sim(12, 3);
    start(&mut sim, "stag", Until::Forever);
    advance(&mut sim, 95);
    assert_eq!(signs(&sim, "stag"), (3, 5));
    start(&mut sim, "cut_skin", Until::Forever);
    advance(&mut sim, 600);
    assert_eq!(signs(&sim, "stag"), (3, 5));
    start(&mut sim, "stag", Until::Forever);
    assert_eq!(over(&advance(&mut sim, 35)), 0);
    assert_eq!(over(&advance(&mut sim, 30)), 1);
    assert_eq!((signs(&sim, "stag"), hides(&sim)), ((0, 5), 1));
}

#[test]
fn away_gives_what_live_play_gives() {
    for seed in 0..8 {
        let mut live = sim(40, seed);
        live.world.skills.fill(Pts::points(20));
        start(&mut live, "boar", Until::Forever);
        advance(&mut live, 700);
        let mut away = live.clone();
        let seconds: u32 = 6 * 3_600;
        for _ in 0..seconds / 7 {
            advance(&mut live, 7);
        }
        advance(&mut live, seconds % 7);
        away.apply_to(
            &Command::Away {
                seconds: seconds.into(),
            },
            &mut Discard,
        )
        .unwrap();
        while away.world.away.is_some() {
            away.apply_to(&Command::CatchUp { steps: 5_003 }, &mut Discard)
                .unwrap();
        }
        assert_eq!(away.world.trails, live.world.trails, "{seed}");
        assert_eq!(away.world.bank, live.world.bank, "{seed}");
        assert_eq!(away.world.skills, live.world.skills, "{seed}");
        assert!(hides(&live) > 2, "{seed}");
    }
}

#[test]
fn work_that_ends_goes_back_to_the_trail() {
    let mut sim = sim(12, 5);
    start(&mut sim, "cut_skin", Until::Count(3));
    advance(&mut sim, 20);
    start(&mut sim, "stag", Until::Forever);
    advance(&mut sim, 65);
    let had = signs(&sim, "stag");
    assert_eq!(had, (2, 5));
    start(&mut sim, "sew", Until::Forever);
    let stag = action(&sim, "stag");
    let events = advance(&mut sim, 60);
    assert!(events.contains(&Event::WentBack { to: stag }), "{events:?}");
    assert_eq!(sim.world.activity.action(), Some(stag));
    assert!(signs(&sim, "stag").0 > had.0);
}

#[test]
fn a_save_in_mid_trail_goes_on_the_same_and_keeps_a_trail_that_is_gone() {
    let content = content(12);
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut sim = Sim::new(Arc::clone(&content), 7);
    sim.world.bank.slots = 10;
    start(&mut sim, "stag", Until::Forever);
    advance(&mut sim, 560);
    start(&mut sim, "boar", Until::Forever);
    advance(&mut sim, 200);
    let text = save::to_text(&sim, &made, &SaveMeta::default());
    let (mut back, ..) = save::from_text(Arc::clone(&content), &text).unwrap();
    assert_eq!(back.world, sim.world);
    advance(&mut sim, 3_600);
    advance(&mut back, 3_600);
    assert_eq!(back.world, sim.world);

    // The content loses the stag's trail, then has it again.
    let stag = (
        signs(&sim, "stag"),
        trail::found(&sim.world, action(&sim, "stag")),
    );
    assert!(stag.0.0 > 0 && stag.1 > 0, "{stag:?}");
    let text = save::to_text(&sim, &made, &SaveMeta::default());
    let renamed = WILD.replace("TRAIL", "12").replace("\"stag\"", "\"hart\"");
    let without = Arc::new(built(&renamed.replace("action.stag", "action.hart")).unwrap());
    let (lost, meta, _) = save::from_text(Arc::clone(&without), &text).unwrap();
    assert!(
        meta.orphans.contains_key("trail_signs:stag"),
        "{:?}",
        meta.orphans
    );
    assert!(meta.orphans.contains_key("trail_found:stag"));
    assert_eq!(signs(&lost, "hart"), (0, 5));
    let (again, ..) = save::from_text(content, &save::to_text(&lost, &made, &meta)).unwrap();
    assert_eq!(again.world.trails, sim.world.trails);
}

#[test]
fn a_wrong_trail_is_a_content_error() {
    let good = WILD.replace("TRAIL", "12");
    let wrong = [
        (
            "trail: (12, \"best_hide\", 1)",
            "trail: (0, \"best_hide\", 1)",
            "a sign or more",
        ),
        (
            "trail: (12, \"best_hide\", 1)",
            "trail: (12, \"boots\", 1)",
            "must stack",
        ),
        (
            "trail: (12,",
            "outputs: [(item: \"skin\")], trail: (12,",
            "`outputs`",
        ),
    ];
    for (from, to, says) in wrong {
        let why = built(&good.replace(from, to)).err().unwrap_or_default();
        assert!(why.contains(says), "{to}: {why}");
    }
}

/// The units of `item` in the bank.
fn count(sim: &Sim, item: &str) -> u64 {
    let id = sim.content.items.names.get(item);
    let id = id.unwrap_or_else(|| panic!("no {item}"));
    sim.world.bank.stacks_of(id).map(|(_, s)| s.count).sum()
}

#[test]
fn an_ordinary_trail_ends_in_a_stack() {
    let mut sim = sim(12, 1);
    start(&mut sim, "deer", Until::Forever);
    advance(&mut sim, 4 * 30 + 15);
    assert_eq!((count(&sim, "skin"), signs(&sim, "deer")), (0, (4, 5)));
    let events = advance(&mut sim, 30);
    assert_eq!((count(&sim, "skin"), signs(&sim, "deer")), (6, (0, 5)));
    assert_eq!(over(&events), 1);
    // No find of a sure material is told of.
    assert!(!events.iter().any(|e| matches!(e, Event::Rarity { .. })));
}

#[test]
fn a_full_bank_holds_an_ordinary_stack_and_a_sure_material_needs_no_room() {
    let run = |name: &str| {
        let mut sim = sim(12, 1);
        sim.world.bank.slots = 0;
        start(&mut sim, name, Until::Forever);
        let events = advance(&mut sim, 5 * 30 + 15);
        assert!(matches!(sim.world.activity, Activity::Working(_)));
        let thrown = |e: &Event| matches!(e, Event::ThrownAway { .. });
        assert!(!events.iter().any(thrown), "{name}");
        let held = sim.world.bank.hold.iter().map(|(_, stack)| stack.count);
        (held.sum::<u64>(), sim)
    };
    let (held, sim) = run("deer");
    assert_eq!((held, count(&sim, "skin")), (6, 0));
    let (held, sim) = run("stag");
    assert_eq!((held, hides(&sim)), (0, 1));
}

#[test]
fn a_big_stack_waits_in_one_place_of_the_hold_and_comes_out_whole() {
    let text = WILD.replace("TRAIL", "12");
    let text = text.replace("(5, \"skin\", 6)", "(5, \"skin\", 44)");
    let content = built(&text).unwrap_or_else(|e| panic!("{e}"));
    let mut sim = Sim::new(Arc::new(content), 1);
    sim.world.bank.slots = 0;
    start(&mut sim, "deer", Until::Forever);
    let events = advance(&mut sim, 10 * 30 + 15);
    assert_eq!(over(&events), 2);
    let held = |sim: &Sim| -> u64 { sim.world.bank.hold.iter().map(|h| h.1.count).sum() };
    assert_eq!((held(&sim), count(&sim, "skin")), (88, 0));
    // Two qualities at most, whatever the number.
    assert!(sim.world.bank.hold.len() <= 2);
    sim.world.bank.slots = 10;
    let took = sim.apply_to(&Command::Bank(BankCmd::TakeAll), &mut Discard);
    took.unwrap_or_else(|why| panic!("{why:?}"));
    assert_eq!((held(&sim), count(&sim, "skin")), (0, 88));
}

#[test]
fn auto_sell_treats_a_trails_hides_as_what_other_gathering_brings() {
    for name in ["deer", "cut_skin"] {
        let mut sim = sim(12, 1);
        let id = action(&sim, name);
        // Only recipes have it: no gathering can be told to sell.
        assert!(!autosell::can(&sim.content, id), "{name}");
        let what = AutoSell::Below(Some(Ql::MAX));
        let ask = Command::Setting(SettingCmd::AutoSell { action: id, what });
        let said = sim.apply_to(&ask, &mut Discard);
        assert_eq!(said, Err(Refusal::Unknown), "{name}");
        start(&mut sim, name, Until::Forever);
        advance(&mut sim, 5 * 30 + 15);
        assert!(count(&sim, "skin") > 0, "{name}");
        // A rule that was there all the same would sell the goods of both, and none would
        // be lost on the way.
        let mut sim = self::sim(12, 1);
        let rule = autosell::Rule {
            below: Some(Ql::MAX),
            ..autosell::Rule::default()
        };
        sim.world.autosell.insert(id, rule);
        start(&mut sim, name, Until::Forever);
        let events = advance(&mut sim, 5 * 30 + 15);
        let skin = sim.content.items.names.get("skin");
        let (mut got, mut sold) = (0, 0);
        for event in &events {
            match event {
                Event::Got { key, count, .. } if Some(key.item) == skin => got += count,
                Event::AutoSold { item, count, .. } if Some(*item) == skin => sold += count,
                _ => {}
            }
        }
        let saved = sim.world.autosell[&id].saved.values();
        let saved: u64 = saved.map(Pile::count).sum();
        assert_eq!((count(&sim, "skin"), got), (0, saved + sold), "{name}");
        assert!(got > 0, "{name}");
    }
}

#[test]
fn a_save_with_more_signs_than_its_trail_has_now_ends_it_at_the_next_sign() {
    let made = Made::new("tests", ContentHash(content(12).fingerprint));
    let long = Arc::new(built(&WILD.replace("TRAIL", "420")).unwrap());
    let mut old = Sim::new(Arc::clone(&long), 7);
    let boar = action(&old, "boar");
    old.world.trails.signs.insert(boar, 300);
    old.world.trails.found.insert(boar, 2);
    let text = save::to_text(&old, &made, &SaveMeta::default());
    let (mut sim, ..) = save::from_text(content(12), &text).unwrap();
    let boar = action(&sim, "boar");
    assert_eq!(signs(&sim, "boar"), (11, 12));
    start(&mut sim, "boar", Until::Forever);
    let mut found = 0;
    while found == 0 {
        let events = advance(&mut sim, 5);
        let hit = |e: &&Event| matches!(e, Event::Completed { success: true, .. });
        found = events.iter().filter(hit).count();
        assert_eq!(over(&events), found);
    }
    assert_eq!(signs(&sim, "boar"), (0, 12));
    assert_eq!(trail::found(&sim.world, boar), 3);
}
