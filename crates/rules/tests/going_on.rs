//! Work never ends without a word (ticket 0385): when an errand, a vein or a
//! search is over, the next thing that can go on does, and only with none is
//! the character idle, which an event says. The first test is what a player
//! met: a dish cooked while a vein found by a search was mined left them idle.

use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::fixtures::{FARM, ROADS, TINY, UPGRADE};
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::farm::{self, FarmCmd};
use rules::hunt::camps::CampCmd;
use rules::hunt::uniques::Here;
use rules::kitchen::{KitchenCmd, Vessel};
use rules::settings::SettingCmd;
use rules::state::{Activity, Rarity, Until};
use rules::units::{Pts, Ql};
use rules::veins::Vein;
use rules::{
    ActionId, AreaId, Command, CropId, Event, InstanceId, ItemId, Sim, VecSink, save, work,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// Beside the tiny content and its upgrades: a rock face with two ores and a
/// search for each, three dishes to find, and pets that come within hours.
const GROUND: &str = r#"(
    items: [
        (id: "stone", stack: true, weight: "1kg", value: "0.01c", icon: "stone"),
        (id: "iron", stack: true, weight: "1kg", value: "0.02c", icon: "iron"),
        (id: "tin", stack: true, weight: "1kg", value: "0.02c", icon: "tin"),
        (id: "berry", stack: true, weight: "1kg", value: "0.01c", icon: "berry"),
        (id: "root", stack: true, weight: "1kg", value: "0.01c", icon: "root"),
        (id: "juice", stack: true, weight: "1kg", value: "0.09c", icon: "juice"),
        (id: "crown", stack: true, weight: "1kg", value: "9.00c", icon: "crown"),
    ],
    pages: [
        (id: "pit", group: "gathering", layout: Cards, icon: "pit", sort: 20,
         hosts: ["mining", "prospecting"]),
        (id: "hearth", group: "gathering", layout: Kitchen, hosts: ["cooking"], icon: "hearth",
         sort: 30, tabs: [(id: "food", skills: ["cooking"])]),
    ],
    skills: [
        (id: "mining", kind: Main, page: "pit", icon: "mining"),
        (id: "prospecting", kind: Main, page: "pit", icon: "prospecting"),
        (id: "cooking", kind: Main, page: "hearth", icon: "cooking"),
    ],
    actions: [
        (id: "face", skill: "mining", kind: Gather, time: "5s", difficulty: "0", base_gain: "0.05",
         never_fails: true, outputs: [(item: "stone")],
         face: (chance: "6%", creep: "1%", first: "10%", first_creep: "3%")),
        (id: "mine_iron", skill: "mining", kind: Gather, time: "5s", difficulty: "0",
         base_gain: "0.05", never_fails: true, outputs: [(item: "iron")], source_cap: "40",
         vein: (of: "face", ease: "100%", size: ("10", "14"))),
        (id: "mine_tin", skill: "mining", kind: Gather, time: "5s", difficulty: "5",
         base_gain: "0.05", never_fails: true, outputs: [(item: "tin")], source_cap: "40",
         vein: (of: "face", ease: "50%", size: ("20", "28"))),
        (id: "seek_iron", skill: "prospecting", kind: Prospect, time: "30s", difficulty: "0",
         base_gain: "0.05", seeks: "mine_iron"),
        (id: "seek_tin", skill: "prospecting", kind: Prospect, time: "30s", difficulty: "0",
         base_gain: "0.05", never_fails: true, seeks: "mine_tin"),
        (id: "press_berry", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "0",
         base_gain: "0.05", hidden: true, inputs: [Item(item: "berry", count: 3)],
         outputs: [(item: "juice")]),
        (id: "press_root", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "0",
         base_gain: "0.05", hidden: true, inputs: [Item(item: "root", count: 3)],
         outputs: [(item: "juice")]),
        (id: "press_both", skill: "cooking", kind: Make, tab: "food", time: "5s", difficulty: "0",
         base_gain: "0.05", hidden: true, outputs: [(item: "juice")],
         inputs: [Item(item: "root", count: 1), Item(item: "berry", count: 1)]),
    ],
    creatures: [
        (id: "old_rat", wounds_max: "400", attack: "30", defense: "5", swing: "2.6s",
         damage: ("1", "4"), kind: Bite, loot: "rat", respawn: "4s", prize: "1.00c", icon: "rat"),
    ],
    caskets: [(id: "chest", icon: "chest", every: "1h", coins: ("0.01c", "0.02c"), loot: "rat")],
    // A camp and a great beast in one place.
    areas: [(id: "warren", foes: [("large_rat", 1)], beasts: [("old_rat", "0")], icon: "warren",
             camp: (count: (3, 4), foes: [("large_rat", 1)], chief: "large_rat",
                    chests: ("chest", "chest", "chest")))],
    tuning: [Pets((one_in: 2, certain: "4h", faster: "3%")),
             Hunt((camps: (from: "0", first: ("5m", "10m"), wait: ("10m", "40m"),
                           grades: [("hardy", 1, 1), ("hardy", 1, 2)])))],
    pets: [(id: "mining"), (id: "prospecting"), (id: "cooking"), (id: "woodcutting"), (id: "fighting")],
    text: {
        "pet.mining": "A", "pet.mining.kind": "A", "pet.mining.about": "A.",
        "pet.prospecting": "B", "pet.prospecting.kind": "B", "pet.prospecting.about": "B.",
        "pet.cooking": "C", "pet.cooking.kind": "C", "pet.cooking.about": "C.",
        "pet.woodcutting": "D", "pet.woodcutting.kind": "D", "pet.woodcutting.about": "D.",
        "pet.fighting": "E", "pet.fighting.kind": "E", "pet.fighting.about": "E.",
        "creature.old_rat": "Old rat",
        "page.pit": "Pit", "page.hearth": "Hearth", "skill.mining": "Mining",
        "skill.prospecting": "Prospecting", "skill.cooking": "Cooking",
        "item.stone": "Stone", "item.stone.about": "Stone.", "item.iron": "Iron", "item.iron.about": "Iron.",
        "item.tin": "Tin", "item.tin.about": "Tin.", "item.berry": "Berry", "item.berry.about": "A berry.",
        "item.root": "Root", "item.root.about": "A root.", "item.juice": "Juice", "item.juice.about": "Juice.",
        "item.crown": "Crown", "item.crown.about": "A crown.",
        "action.face": "Rock face", "action.mine_iron": "Iron vein", "action.mine_tin": "Tin vein",
        "action.seek_iron": "Iron", "action.seek_tin": "Tin", "action.press_berry": "Berry juice",
        "casket.chest": "Chest", "area.warren": "The warren",
        "action.press_root": "Root juice", "action.press_both": "Mixed juice",
    },
)"#;

/// The number the only saw has now.
fn saw(sim: &Sim) -> InstanceId {
    let mut saws = sim.world.bank.instances.of_with(item(sim, "saw"));
    let (id, _, n) = saws.next().unwrap_or_else(|| panic!("no saw"));
    assert!(n == 1 && saws.next().is_none(), "one saw");
    id
}

fn content() -> Arc<Content> {
    let files = [
        ("tiny.ron", TINY),
        ("upgrade.ron", UPGRADE),
        ("ground.ron", GROUND),
        ("farm.ron", FARM),
        ("roads.ron", ROADS),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn sim(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    for name in [
        "berry",
        "root",
        "plank_birch",
        "oats",
        "bean",
        "flax",
        "mint",
        "grit",
        "slab",
    ] {
        let item = item(&sim, name);
        sim.world.bank.put(item, Rarity::Common, 40, Ql(250_000));
    }
    let skill = sim.content.skills.names.get("prospecting");
    let skill = skill.unwrap_or_else(|| panic!("no prospecting"));
    sim.world.skills[usize::from(skill.0)] = Pts::points(20);
    sim
}

fn item(sim: &Sim, name: &str) -> ItemId {
    let id = sim.content.items.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let id = sim.content.actions.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    sink.events
}

fn start(sim: &Sim, name: &str) -> Command {
    Command::Start {
        action: action(sim, name),
        target: None,
        until: Until::Forever,
    }
}

fn cook(sim: &Sim, items: &[&str]) -> Command {
    Command::Kitchen(KitchenCmd::Cook {
        vessel: Vessel::NONE,
        items: items.iter().map(|name| item(sim, name)).collect(),
    })
}

fn begin(sim: &mut Sim, name: &str) {
    let command = start(sim, name);
    run(sim, &command);
}

fn press(sim: &mut Sim, items: &[&str]) {
    let command = cook(sim, items);
    run(sim, &command);
}

/// Wears the saw and has it brought back to its best.
fn restore(sim: &mut Sim) -> Command {
    let id = saw(sim);
    let id = sim.world.own(id);
    let saw = sim.world.bank.instances.get_mut(&id);
    let saw = saw.unwrap_or_else(|| panic!("no saw"));
    let best = saw.best;
    saw.ql = Ql(best.0 - 90_000);
    Command::Start {
        action: action(sim, "improve_wood"),
        target: Some(id),
        until: Until::QlAtLeast(best),
    }
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let steps = seconds * 60;
    run(sim, &Command::Advance { steps })
}

fn working(sim: &Sim) -> String {
    let action = sim.world.activity.action();
    action.map_or_else(
        || format!("{:?}", sim.world.activity),
        |a| sim.content.actions.names.name(a).to_owned(),
    )
}

/// Searches for tin until its vein is being mined.
fn mining_what_a_search_found(sim: &mut Sim) {
    begin(sim, "seek_tin");
    while working(sim) != "mine_tin" {
        pass(sim, 1);
    }
    pass(sim, 7);
}

/// What stopped the work, if it did.
fn stops(events: &[Event]) -> Vec<&StopReason> {
    let why = events.iter().filter_map(|e| match e {
        Event::Stopped { why } => Some(why),
        _ => None,
    });
    why.collect()
}

/// Fills the bank to its last slot: with crowns, and no more slots than are used.
fn fill(sim: &mut Sim) {
    let content = Arc::clone(&sim.content);
    let crown = item(sim, "crown");
    if sim.world.bank.slots > sim.world.bank.used(&content) {
        sim.world.grant(&content, crown, 1, Ql(400_000));
        sim.world.bank.slots = sim.world.bank.used(&content);
    }
}

fn reloaded(sim: &Sim) -> Sim {
    let made = Made::new("test", ContentHash(1));
    let text = save::to_text(sim, &made, &save::SaveMeta::default());
    let loaded = save::from_text(sim.content.clone(), &text);
    let (back, ..) = loaded.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(back.world, sim.world, "a save keeps all that waits");
    back
}

/// Demo 15: tin searched for, its vein mined, a dish cooked meanwhile. It went
/// back to the search, which an open vein refuses, and nothing ran.
#[test]
fn a_dish_cooked_while_a_found_vein_is_mined_goes_back_to_the_vein() {
    let mut sim = sim(1);
    mining_what_a_search_found(&mut sim);
    let left = |sim: &Sim| sim.world.veins.open[&action(sim, "mine_tin")].left;
    let before = left(&sim);
    press(&mut sim, &["berry"]);
    let mut away = reloaded(&sim);
    let events = pass(&mut sim, 12);
    assert!(events.iter().any(|e| matches!(e, Event::Learned { .. })));
    assert!(stops(&events).is_empty(), "{events:?}");
    assert_eq!(working(&sim), "mine_tin");
    assert!((1..=before).contains(&left(&sim)));
    // Then the search again, for hours, and away the same.
    pass(&mut sim, 7_188);
    assert!(sim.world.veins.found[&action(&sim, "mine_tin")] > 3);
    run(&mut away, &Command::Away { seconds: 7_200 });
    let over = run(&mut away, &Command::CatchUp { steps: u32::MAX });
    assert_eq!(away.hash(), sim.hash());
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    assert_eq!(report.stopped, None);
    assert_eq!(report.activity_at_start, Some(action(&away, "seek_tin")));
}

#[test]
fn errands_on_errands_are_all_gone_back_to() {
    let mut sim = sim(2);
    mining_what_a_search_found(&mut sim);
    let command = restore(&mut sim);
    run(&mut sim, &command);
    press(&mut sim, &["root"]);
    let waiting = |sim: &Sim| {
        let names = &sim.content.actions.names;
        let all = sim.world.waiting().filter_map(Activity::action);
        all.map(|a| names.name(a).to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(waiting(&sim), ["improve_wood", "mine_tin", "seek_tin"]);
    reloaded(&sim);
    // What waits can't be sold from under it.
    let sell = Command::Bank(rules::bank_cmd::BankCmd::Sell {
        what: rules::command::Holding::Instance(saw(&sim)),
        count: 1,
    });
    assert!(sim.check(&sell).is_err());
    let mut seen = vec![working(&sim)];
    while seen.len() < 4 {
        assert_eq!(stops(&pass(&mut sim, 1)), Vec::<&StopReason>::new());
        let now = working(&sim);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(seen, ["press_root", "improve_wood", "mine_tin", "seek_tin"]);
    assert_eq!(waiting(&sim), Vec::<String>::new());
    // Stopped by hand, nothing waits.
    let command = restore(&mut sim);
    run(&mut sim, &command);
    run(&mut sim, &Command::Stop);
    assert_eq!(waiting(&sim), Vec::<String>::new());
}

#[test]
fn a_search_whose_vein_is_left_alone_goes_on_at_the_rock() {
    let mut sim = sim(3);
    sim.world.veins.leave = true;
    begin(&mut sim, "seek_tin");
    let events = pass(&mut sim, 600);
    assert_eq!(working(&sim), "face");
    assert!(stops(&events).is_empty(), "{events:?}");
    assert!(sim.world.veins.open.contains_key(&action(&sim, "mine_tin")));
}

#[test]
fn ore_with_no_room_goes_to_the_hold_and_the_rock_goes_on() {
    for search in [true, false] {
        let mut sim = sim(4);
        for ql in [1, 20, 39, 50, 80] {
            let stone = item(&sim, "stone");
            sim.world
                .bank
                .put(stone, Rarity::Common, 1, Ql(ql * 10_000));
        }
        let tin = action(&sim, "mine_tin");
        if search {
            fill(&mut sim);
            begin(&mut sim, "seek_tin");
        } else {
            let (cap, left, size) = (Ql(400_000), 9, 9);
            sim.world.veins.open.insert(
                tin,
                Vein {
                    cap,
                    left,
                    size,
                    pure: false,
                },
            );
            begin(&mut sim, "mine_tin");
            fill(&mut sim);
        }
        let events = pass(&mut sim, 600);
        let ore = item(&sim, "tin");
        let held = |e: &Event| matches!(e, Event::Held { item, .. } if *item == ore);
        assert!(events.iter().any(held), "{search}");
        assert!(stops(&events).is_empty(), "{events:?}");
    }
    // No room for stone either: it goes on all the same.
    let mut sim = sim(4);
    fill(&mut sim);
    begin(&mut sim, "seek_tin");
    let events = pass(&mut sim, 600);
    assert!(stops(&events).is_empty(), "{events:?}");
    assert!(!sim.world.activity.is_idle());
}

/// The bank fills up at the rock: the hardest vein open is mined all the same.
#[test]
fn with_no_room_at_the_rock_the_hardest_vein_is_mined() {
    for tin_open in [true, false] {
        let mut sim = sim(4);
        let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
        for ql in [1, 20, 39] {
            let iron = item(&sim, "iron");
            sim.world.bank.put(iron, Rarity::Common, 1, Ql(ql * 10_000));
        }
        begin(&mut sim, "face");
        let (cap, left, size) = (Ql(400_000), 900, 900);
        for ore in [iron, tin].into_iter().take(1 + usize::from(tin_open)) {
            sim.world.veins.open.insert(
                ore,
                Vein {
                    cap,
                    left,
                    size,
                    pure: false,
                },
            );
            sim.world.veins.found.insert(ore, 1);
        }
        fill(&mut sim);
        let events = pass(&mut sim, 600);
        let hardest = if tin_open { "mine_tin" } else { "mine_iron" };
        assert_eq!(working(&sim), hardest);
        assert!(stops(&events).is_empty(), "{events:?}");
    }
}

#[test]
fn a_save_whose_errand_is_gone_goes_on_with_what_waited() {
    let mut sim = sim(5);
    mining_what_a_search_found(&mut sim);
    press(&mut sim, &["berry"]);
    let made = Made::new("test", ContentHash(1));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    assert!(text.contains(r#"action:"press_berry""#));
    let text = text.replace(r#"action:"press_berry""#, r#"action:"press_plum""#);
    let (back, _, notes) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(working(&back), "mine_tin");
    assert_eq!(back.world.waiting().count(), 1);
    assert!(!notes.stopped);
}

/// What a player does, by a number for the kind and one for which.
fn play(sim: &mut Sim, (kind, n): (u8, u16)) -> Option<Command> {
    let all = sim.content.actions.len();
    let ores = ["mine_iron", "mine_tin"];
    Some(match kind {
        0..=2 => Command::Start {
            action: ActionId(n % all),
            target: None,
            until: Until::Forever,
        },
        3 => start(sim, ["seek_iron", "seek_tin", "face"][usize::from(n % 3)]),
        4 => cook(
            sim,
            [&["berry"][..], &["root"], &["berry", "root"]][usize::from(n % 3)],
        ),
        5 => restore(sim),
        6 => Command::Fight(FightCmd::Engage {
            area: AreaId(n % 2),
            creature: None,
        }),
        7 => Command::Setting(SettingCmd::MineVeins(n.is_multiple_of(2))),
        8 => Command::Setting(SettingCmd::Look {
            action: action(sim, ores[usize::from(n % 2)]),
            on: n.is_multiple_of(3),
        }),
        9 => {
            fill(sim);
            return None;
        }
        10 => {
            let crown = item(sim, "crown");
            sim.world.bank.stacks.retain(|key, _| key.item != crown);
            sim.world.bank.slots = Sim::new(sim.content.clone(), 0).world.bank.slots;
            return None;
        }
        // A plot planned, a round of all that is due, or the fields for hours.
        11 | 12 => {
            let crop = Some(CropId(n % sim.content.crops.len()));
            let plot = u8::try_from(n % 4).unwrap_or(0);
            Command::Farm(FarmCmd::Plan { plot, crop })
        }
        13 => Command::Start {
            action: farm::round(sim)?,
            target: None,
            until: Until::Due,
        },
        14 => start(sim, "work_fields"),
        15..=16 => {
            let lays = ["lay_wood_grit", "lay_market_grit", "lay_wood_slab"];
            start(sim, lays[usize::from(n % 3)])
        }
        // Into a camp, whatever is under way.
        18 | 19 => Command::Camp(CampCmd::Clear),
        20 => Command::Camp(CampCmd::ByItself(n.is_multiple_of(2))),
        // The great beast that is here, or one that turns up now.
        21 | 22 => {
            let hunt = &sim.world.hunt.uniques;
            let area = sim.content.areas.names.get("warren")?;
            let creature = sim.content.creatures.names.get("old_rat")?;
            if hunt.here.is_none() {
                let leaves_at = sim.world.now.plus(u64::from(n) * 600);
                sim.world.hunt.uniques.here = Some(Here {
                    creature,
                    area,
                    leaves_at,
                });
            }
            let creature = Some(creature);
            Command::Fight(FightCmd::Engage { area, creature })
        }
        _ => return None,
    })
}

/// A pet that comes while an errand runs leaves the errand and what waits for
/// it as they were.
#[test]
fn a_pet_that_comes_in_an_errand_stops_nothing() {
    let mut sim = sim(5);
    begin(&mut sim, "face");
    pass(&mut sim, 7);
    press(&mut sim, &["berry"]);
    let (doing, waits) = (working(&sim), sim.world.waiting().count());
    assert!(waits > 0, "nothing waits for {doing}");
    let skill = rules::pets::at_work(&sim.content, &sim.world).unwrap();
    let due = rules::pets::due(
        &sim.content.tuning.pets,
        sim.world.seed,
        &sim.content.pets[&skill],
    );
    sim.world.pets.worked.insert(skill, due);
    let events = run(&mut sim, &Command::Advance { steps: 1 });
    assert!(
        events.iter().any(|e| matches!(e, Event::Pet(_))),
        "{events:?}"
    );
    assert_eq!((working(&sim), sim.world.waiting().count()), (doing, waits));
    pass(&mut sim, 60);
    // Back at the rock, or at a vein it uncovered.
    let now = working(&sim);
    assert!(
        ["face", "mine_iron", "mine_tin"].contains(&now.as_str()),
        "{now}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// From any state with work under way, whatever passes, live or away: there
    /// is work, or it was said why not, and what the player had set going, or
    /// for work at the rock the rock itself, truly can't go on.
    #[test]
    fn work_goes_on_or_says_why_not(
        seed in any::<u64>(),
        plays in proptest::collection::vec((0u8..23, any::<u16>(), 0u32..9_000), 1..14),
        hours in 1u32..9,
        away in any::<bool>(),
    ) {
        let mut sim = sim(seed);
        let last = plays.len() - 1;
        for (i, (kind, n, steps)) in plays.into_iter().enumerate() {
            if let Some(command) = play(&mut sim, (kind, n)) {
                // Refused, what is under way goes on.
                let _ = sim.apply(&command);
            }
            let steps = if i == last { hours * 216_000 } else { steps };
            let now = &sim.world.activity;
            if matches!(now, Activity::Idle | Activity::Dead { .. }) {
                run(&mut sim, &Command::Advance { steps });
                continue;
            }
            let set = sim.world.waiting().last().unwrap_or(now).clone();
            let why = if away {
                run(&mut sim, &Command::Away { seconds: (steps / 60).into() });
                let over = run(&mut sim, &Command::CatchUp { steps });
                let Some(Event::AwayOver(report)) = over.last() else {
                    panic!("{over:?}");
                };
                report.stopped.clone().map(|(why, _)| why)
            } else {
                let events = run(&mut sim, &Command::Advance { steps });
                stops(&events).last().copied().cloned()
            };
            if matches!(sim.world.activity, Activity::Dead { .. }) {
                continue;
            }
            if !sim.world.activity.is_idle() {
                prop_assert!(!away || why.is_none(), "{why:?} while {}", working(&sim));
                continue;
            }
            prop_assert!(why.is_some(), "idle without a word after {set:?}");
            // Whatever it was, the last gathering would have gone on.
            if let Some(last) = sim.world.gathering {
                let last = start(&sim, sim.content.actions.names.name(last));
                prop_assert!(sim.check(&last).is_err(), "{last:?} could go on");
            }
            prop_assert_eq!(sim.world.waiting().count(), 0);
            if matches!(set, Activity::Fighting(_)) || work::is_errand(&sim.world, &set) {
                continue;
            }
            let Activity::Working(was) = &set else {
                continue;
            };
            if was.target.is_some() {
                // Brought back to its best with nothing else asked for.
                continue;
            }
            prop_assert_ne!(&why, &Some(StopReason::UntilMet), "after {:?}", set);
            let again = work::again(&sim, &set);
            prop_assert!(again.is_none_or(|c| sim.check(&c).is_err()), "{set:?} could go on");
            let name = sim.content.actions.names.name(was.action);
            if ["face", "mine_iron", "mine_tin", "seek_iron", "seek_tin"].contains(&name) {
                prop_assert!(sim.check(&start(&sim, "face")).is_err(), "the rock could go on");
                for ore in ["mine_iron", "mine_tin"] {
                    let left = sim.world.veins.leave || sim.world.veins.skip.contains(&action(&sim, ore));
                    prop_assert!(left || sim.check(&start(&sim, ore)).is_err(), "{ore} could go on");
                }
            }
            if name.starts_with("lay_") {
                for (road, _) in sim.content.roads.iter() {
                    let lay = rules::roads::lay_now(&sim.content, &sim.world, road);
                    let lay = lay.map(|a| start(&sim, sim.content.actions.names.name(a)));
                    prop_assert!(lay.is_none_or(|c| sim.check(&c).is_err()), "a road could go on");
                }
            }
        }
    }
}

/// A great beast that moved on while the character did an errand: it hunts on in
/// that place, as after a win.
#[test]
fn a_fight_whose_great_beast_left_during_an_errand_hunts_on_in_its_place() {
    let mut sim = sim(6);
    let beast = play(&mut sim, (21, 1_000)).unwrap_or(Command::Stop);
    run(&mut sim, &beast);
    press(&mut sim, &["berry"]);
    sim.world.hunt.uniques.here = None;
    sim.world.hunt.uniques.next_at = sim.world.now.plus(1 << 40);
    let events = pass(&mut sim, 60);
    assert!(stops(&events).is_empty(), "{events:?}");
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("{:?}", sim.world.activity);
    };
    assert_eq!((fight.pick, fight.camp), (None, false));
}
