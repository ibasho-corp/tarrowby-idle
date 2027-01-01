//! The rock face and its veins, searches for one ore, treasure caskets and
//! the trails their maps start (tickets 0385 to 0389).

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::caskets::{self, Trail};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::event::{Discard, StopReason};
use rules::settings::SettingCmd;
use rules::state::{Activity, Lot, Stack, StackKey, Until};
use rules::units::{Chance, Pts, Ql};
use rules::veins::{self, Vein, VeinEvent};
use rules::{ActionId, CasketId, Command, Event, ItemId, Refusal, Sim, VecSink, save, work};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// A face with two ores, a search for the harder one, digging and its caskets.
const ROCK: &str = r#"(
    items: [
        (id: "stone", stack: true, weight: "1kg", value: "0.01c", icon: "stone"),
        (id: "iron", stack: true, weight: "1kg", value: "0.02c", icon: "iron"),
        (id: "tin", stack: true, weight: "1kg", value: "0.02c", icon: "tin"),
        (id: "mud", stack: true, weight: "1kg", value: "0.01c", icon: "mud"),
        (id: "gem", stack: true, weight: "1g", value: "0.09c", icon: "gem"),
        (id: "crown", stack: true, weight: "1kg", value: "9.00c", icon: "crown"),
    ],
    pages: [(id: "pit", group: "gathering", layout: Cards, icon: "pit", sort: 20,
             hosts: ["mining", "prospecting", "digging"])],
    skills: [
        (id: "mining", kind: Main, page: "pit", icon: "mining"),
        (id: "prospecting", kind: Main, page: "pit", icon: "prospecting"),
        (id: "digging", kind: Main, page: "pit", icon: "digging"),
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
         requires: [Skill("mining", "5")], vein: (of: "face", ease: "50%", size: ("20", "28"))),
        (id: "seek_tin", skill: "prospecting", kind: Prospect, time: "30s", difficulty: "0",
         base_gain: "0.05", never_fails: true, seeks: "mine_tin",
         requires: [Skill("mining", "5")]),
        (id: "dig", skill: "digging", kind: Gather, time: "5s", difficulty: "0", base_gain: "0.05",
         never_fails: true, outputs: [(item: "mud")]),
        (id: "dig_deep", skill: "digging", kind: Gather, time: "5s", difficulty: "0",
         base_gain: "0.05", never_fails: true, outputs: [(item: "mud")],
         requires: [Skill("digging", "20")]),
    ],
    loot: [
        (id: "small", entries: [(item: "gem", weight: 1)]),
        (id: "big", entries: [(item: "crown", weight: 1)], always: [(item: "gem")]),
    ],
    caskets: [
        (id: "wooden", icon: "box", from: ("digging", "0"), every: "10m", coins: ("0.10c", "0.20c"),
         loot: "small", map: "50%", steps: (2, 3), ends: "silver"),
        (id: "silver", icon: "box", from: ("digging", "20"), every: "10m", coins: ("1.00c", "2.00c"),
         loot: "big"),
    ],
    text: {
        "page.pit": "Pit", "skill.mining": "Mining", "skill.prospecting": "Prospecting",
        "skill.digging": "Digging",
        "item.stone": "Stone", "item.stone.about": "Stone.", "item.iron": "Iron", "item.iron.about": "Iron.",
        "item.tin": "Tin", "item.tin.about": "Tin.", "item.mud": "Mud", "item.mud.about": "Mud.",
        "item.gem": "Gem", "item.gem.about": "A gem.", "item.crown": "Crown", "item.crown.about": "A crown.",
        "action.face": "Rock face", "action.mine_iron": "Iron vein", "action.mine_tin": "Tin vein",
        "action.seek_tin": "Tin", "action.dig": "Dig", "action.dig_deep": "Dig deep",
        "casket.wooden": "Wooden casket", "casket.silver": "Silver casket",
    },
)"#;

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("rock.ron", ROCK)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn sim(seed: u64) -> Sim {
    Sim::new(content(), seed)
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let id = sim.content.actions.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn casket(sim: &Sim, name: &str) -> CasketId {
    let id = sim.content.caskets.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn level(sim: &mut Sim, skill: &str, points: u32) {
    let id = sim.content.skills.names.get(skill);
    let id = id.unwrap_or_else(|| panic!("no {skill}"));
    sim.world.skills[usize::from(id.0)] = Pts::points(points);
}

fn held(sim: &Sim, item: &str) -> u64 {
    let id = sim.content.items.names.get(item);
    let id = id.unwrap_or_else(|| panic!("no {item}"));
    sim.world.bank.stacks_of(id).map(|(_, s)| s.count).sum()
}

fn start(sim: &mut Sim, name: &str, until: Until) -> Result<(), Refusal> {
    let command = Command::Start {
        action: action(sim, name),
        target: None,
        until,
    };
    sim.apply_to(&command, &mut Discard)
}

fn advance(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let mut sink = VecSink::default();
    sim.apply_to(
        &Command::Advance {
            steps: seconds * 60,
        },
        &mut sink,
    )
    .unwrap_or_else(|why| panic!("time stopped: {why:?}"));
    sink.events
}

fn vein(left: u32) -> Vein {
    Vein {
        cap: Ql(40 * Ql::SCALE),
        left,
        size: left,
        pure: false,
    }
}

fn working(sim: &Sim) -> String {
    let Activity::Working(work) = &sim.world.activity else {
        return "idle".to_owned();
    };
    sim.content.actions.names.name(work.action).to_owned()
}

#[test]
fn ore_comes_only_from_a_vein_that_was_found() {
    let mut sim = sim(1);
    let refused = start(&mut sim, "mine_iron", Until::Forever);
    assert_eq!(refused, Err(Refusal::Rule(veins::REFUSED_NO_VEIN)));
    let iron = action(&sim, "mine_iron");
    sim.world.veins.open.insert(iron, vein(5));
    assert_eq!(start(&mut sim, "mine_iron", Until::Forever), Ok(()));
    sim.world.veins.leave = true;
    advance(&mut sim, 600);
    assert_eq!(held(&sim, "iron"), 5, "no more than the vein had");
}

#[test]
fn no_newcomer_waits_over_two_minutes_for_iron() {
    let mut longest = 0;
    let mut sum = 0;
    for seed in 0..400 {
        let mut sim = sim(seed);
        start(&mut sim, "face", Until::Forever).unwrap();
        let iron = action(&sim, "mine_iron");
        let mut seconds = 0;
        while !sim.world.veins.found.contains_key(&iron) {
            advance(&mut sim, 5);
            seconds += 5;
        }
        longest = longest.max(seconds);
        sum += seconds;
    }
    assert!(longest <= 120, "{longest}");
    assert!((20..=45).contains(&(sum / 400)), "{}", sum / 400);
}

#[test]
fn a_vein_found_is_mined_out_then_the_rock_goes_on() {
    let mut sim = sim(3);
    start(&mut sim, "face", Until::Forever).unwrap();
    let mut found = 0;
    let mut dry = 0;
    let mut seen = BTreeMap::new();
    for _ in 0..720 {
        for e in advance(&mut sim, 5) {
            match e {
                Event::Vein(VeinEvent::Found { .. }) => found += 1,
                Event::Vein(VeinEvent::Dry { .. }) => dry += 1,
                Event::Stopped { why } => panic!("stopped: {why:?}"),
                _ => {}
            }
        }
        *seen.entry(working(&sim)).or_insert(0) += 1;
    }
    assert!(found > 5 && found - dry <= 1, "{found} found, {dry} dry");
    assert!(seen.len() >= 2 && !seen.contains_key("idle"), "{seen:?}");
    assert!(held(&sim, "stone") > 0 && held(&sim, "iron") > 100);
}

#[test]
fn left_alone_a_vein_waits_and_is_not_found_again() {
    let mut sim = sim(4);
    let off = Command::Setting(SettingCmd::MineVeins(false));
    sim.apply_to(&off, &mut Discard).unwrap();
    start(&mut sim, "face", Until::Forever).unwrap();
    advance(&mut sim, 1_200);
    let (iron, face) = (action(&sim, "mine_iron"), action(&sim, "face"));
    assert_eq!(working(&sim), "face");
    assert_eq!(held(&sim, "iron"), 0);
    assert_eq!(sim.world.veins.found[&iron], 1);
    // Tin may be found too once its level is reached; then nothing is left to find.
    level(&mut sim, "mining", 5);
    advance(&mut sim, 3_600);
    assert_eq!(sim.world.veins.open.len(), 2);
    assert_eq!(veins::odds(&sim, face, Ql::ZERO).chance, Chance::ZERO);
    // Mined by hand, it goes on at the rock at its end.
    start(&mut sim, "mine_iron", Until::Forever).unwrap();
    advance(&mut sim, 300);
    assert_eq!(working(&sim), "face");
}

/// Only the rock face uncovers veins (ticket 0670): mining one finds no other,
/// not even an ore never found yet, and brings the next find no nearer.
#[test]
fn mining_a_vein_uncovers_no_other() {
    let mut sim = sim(4);
    level(&mut sim, "mining", 5);
    let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
    sim.world.veins.open.insert(iron, vein(5_000));
    sim.world.veins.found.insert(iron, 1);
    start(&mut sim, "mine_iron", Until::Forever).unwrap();
    advance(&mut sim, 6);
    let turns = sim.world.veins.turns;
    advance(&mut sim, 3_600);
    assert_eq!(working(&sim), "mine_iron");
    assert!(!sim.world.veins.found.contains_key(&tin));
    assert_eq!(sim.world.veins.turns, turns);
    // Back at the rock, it turns up.
    sim.world.veins.open.insert(iron, vein(1));
    advance(&mut sim, 1_200);
    assert!(sim.world.veins.found.contains_key(&tin));
}

/// Work begun at the rock with a vein left there from before mines it, but not
/// before an ore never found yet has turned up.
#[test]
fn a_vein_left_from_before_waits_for_a_new_ore() {
    let mut stayed = false;
    for seed in 0..12 {
        let mut sim = sim(seed);
        level(&mut sim, "mining", 5);
        let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
        sim.world.veins.open.insert(iron, vein(1_000));
        sim.world.veins.found.insert(iron, 1);
        let mut old = sim.clone();
        start(&mut sim, "face", Until::Forever).unwrap();
        advance(&mut sim, 6);
        stayed |= working(&sim) == "face";
        advance(&mut sim, 900);
        assert!(sim.world.veins.found.contains_key(&tin), "{seed}");
        let left = sim.world.veins.open.get(&iron).map(|v| v.left);
        assert!(left.is_some_and(|left| left < 1_000), "{seed}: {left:?}");
        // With none new, or one not looked for, it is mined at once.
        old.world.veins.skip.insert(tin);
        start(&mut old, "face", Until::Forever).unwrap();
        advance(&mut old, 6);
        assert_eq!(working(&old), "mine_iron");
    }
    assert!(stayed, "it is found at the first try in every world");
}

#[test]
fn only_the_ores_looked_for_are_found() {
    let mut sim = sim(5);
    level(&mut sim, "mining", 10);
    let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
    let skip = Command::Setting(SettingCmd::Look {
        action: iron,
        on: false,
    });
    sim.apply_to(&skip, &mut Discard).unwrap();
    start(&mut sim, "face", Until::Forever).unwrap();
    advance(&mut sim, 7_200);
    assert_eq!(held(&sim, "iron"), 0);
    assert!(held(&sim, "tin") > 100);
    assert!(sim.world.veins.found[&tin] > 3);
    let face = action(&sim, "face");
    let wrong = Command::Setting(SettingCmd::Look {
        action: face,
        on: false,
    });
    assert_eq!(sim.check(&wrong), Err(Refusal::Unknown));
}

/// What a find at the rock teaches goes by the ore's level (ticket 0620): one far
/// below the skill teaches a master little, one of its level all it can.
#[test]
fn a_find_far_below_the_skill_teaches_little() {
    let build = |difficulty: &str, curve: &str| {
        let hard = format!("time: \"30s\", difficulty: \"{difficulty}\"");
        let rock = ROCK
            .replace("time: \"30s\", difficulty: \"0\"", &hard)
            .replace(
                "base_gain: \"0.05\", never_fails: true, seeks",
                "base_gain: \"0.05\", seeks",
            );
        let tiny = TINY.replace(" headroom: [", &format!(" {curve} headroom: ["));
        let files = [("tiny.ron", tiny.as_str()), ("rock.ron", rock.as_str())];
        let files = files.map(|(path, text)| ContentFile { path, text });
        Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
    };
    let taught = |difficulty| {
        let curve = r#"outgrown_work: [("30", "1"), ("70", "0.3")],"#;
        let mut sim = Sim::new(build(difficulty, curve), 5);
        for skill in ["mining", "prospecting"] {
            level(&mut sim, skill, 80);
        }
        let iron = action(&sim, "mine_iron");
        let skip = Command::Setting(SettingCmd::Look {
            action: iron,
            on: false,
        });
        sim.apply_to(&skip, &mut Discard).unwrap();
        start(&mut sim, "face", Until::Forever).unwrap();
        let skill = sim.content.skills.names.get("prospecting").unwrap();
        let before = sim.world.skill(skill).0;
        advance(&mut sim, 7_200);
        let finds = sim.world.veins.found[&action(&sim, "mine_tin")];
        assert!(finds > 3);
        (sim.world.skill(skill).0 - before) / finds
    };
    let (own, old) = (taught("80"), taught("0"));
    assert!(old > 0 && old * 10 < own, "{old} of {own}");
}

#[test]
fn the_chance_rises_with_skill_tool_and_every_miss() {
    let mut sim = sim(6);
    let (face, iron) = (action(&sim, "face"), action(&sim, "mine_iron"));
    let chance = |sim: &Sim, ql: u32| veins::odds(sim, face, Ql(ql * Ql::SCALE)).chance;
    assert_eq!(chance(&sim, 50), Chance(100_000_000), "the first one: 10%");
    sim.world.veins.turns = 2;
    assert_eq!(chance(&sim, 50), Chance(160_000_000));
    sim.world.veins.turns = 0;
    sim.world.veins.found.insert(iron, 1);
    let mut last = chance(&sim, 0);
    let mut more = |now: Chance| {
        assert!(now > last, "{now:?} after {last:?}");
        last = now;
    };
    more(chance(&sim, 50));
    level(&mut sim, "mining", 4);
    more(chance(&sim, 50));
    level(&mut sim, "prospecting", 30);
    more(chance(&sim, 50));
    sim.world.veins.turns = 5;
    more(chance(&sim, 50));
    // A new ore comes alone, and three times as easily as the first of all did. Then the rows add
    // up to the whole, and the harder ore is found less.
    level(&mut sim, "mining", 5);
    let tin = action(&sim, "mine_tin");
    sim.world.veins.turns = 0;
    let odds = veins::odds(&sim, face, Ql::ZERO);
    assert_eq!(odds.rows, [(tin, Chance(300_000_000))]);
    sim.world.veins.found.insert(tin, 1);
    sim.world.veins.turns = 0;
    let odds = veins::odds(&sim, face, Ql::ZERO);
    let sum: u32 = odds.rows.iter().map(|(_, c)| c.0).sum();
    assert_eq!(odds.chance.0, sum);
    assert!(odds.rows[0].1 > odds.rows[1].1);
}

#[test]
fn veins_grow_with_every_one_found() {
    let mut sizes = Vec::new();
    for before in [0, 5, 20, 200] {
        let mut sim = sim(7);
        level(&mut sim, "mining", 5);
        let tin = action(&sim, "mine_tin");
        sim.world.veins.found.insert(tin, before);
        start(&mut sim, "seek_tin", Until::Count(1)).unwrap();
        advance(&mut sim, 31);
        sizes.push(sim.world.veins.open[&tin].size);
    }
    assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2], "{sizes:?}");
    assert_eq!(sizes[2], sizes[3], "they stop growing");
}

#[test]
fn a_search_finds_its_ore_mines_it_and_searches_again() {
    let mut sim = sim(8);
    level(&mut sim, "mining", 5);
    start(&mut sim, "seek_tin", Until::Forever).unwrap();
    advance(&mut sim, 3_600);
    let tin = action(&sim, "mine_tin");
    assert!(sim.world.veins.found[&tin] > 3);
    assert!(held(&sim, "tin") > 60 && held(&sim, "iron") == 0);
    assert_ne!(working(&sim), "idle");
}

#[test]
fn work_from_before_veins_goes_on_at_the_rock() {
    // As an old save has it: mining iron, with no vein anywhere.
    let mut sim = sim(9);
    let iron = action(&sim, "mine_iron");
    sim.world.veins.open.insert(iron, vein(3));
    start(&mut sim, "mine_iron", Until::Forever).unwrap();
    sim.world.veins.open.clear();
    advance(&mut sim, 6);
    assert_eq!(working(&sim), "face");
}

#[test]
fn a_count_of_ore_stops_when_it_is_done() {
    let mut sim = sim(10);
    let iron = action(&sim, "mine_iron");
    sim.world.veins.open.insert(iron, vein(30));
    start(&mut sim, "mine_iron", Until::Count(3)).unwrap();
    advance(&mut sim, 60);
    assert_eq!(working(&sim), "idle");
    assert!(held(&sim, "iron") >= 3);
    // More than there is: it says so, and goes on at the rock.
    start(&mut sim, "mine_iron", Until::Count(90)).unwrap();
    let events = advance(&mut sim, 600);
    let why = StopReason::Rule(work::STOPPED_VEIN_EMPTY.into());
    assert!(events.contains(&Event::Stopped { why }));
    assert_ne!(working(&sim), "idle");
}

/// Whatever the slices, away and live give the same world.
#[test]
fn away_and_live_are_the_same() {
    for name in ["face", "dig", "seek_tin"] {
        let mut live = sim(11);
        level(&mut live, "mining", 5);
        start(&mut live, name, Until::Forever).unwrap();
        let mut away = live.clone();
        for seconds in [7, 1, 3_000, 92, 10_000, 700] {
            advance(&mut live, seconds);
        }
        away.apply_to(&Command::Away { seconds: 13_800 }, &mut Discard)
            .unwrap();
        let mut sink = VecSink::default();
        while away.world.away.is_some() {
            away.apply_to(&Command::CatchUp { steps: 54_321 }, &mut sink)
                .unwrap();
        }
        assert_eq!(live.hash(), away.hash(), "{name}");
        let Some(Event::AwayOver(report)) = sink.events.pop() else {
            panic!("no report")
        };
        if name == "dig" {
            let found: u32 = report.caskets.values().sum();
            assert!(found > 5, "{found}");
        } else {
            let (found, ore) = report
                .veins
                .values()
                .fold((0, 0), |s, v| (s.0 + v.0, s.1 + v.1));
            assert!(found > 5, "{found}");
            assert_eq!(ore, held(&away, "iron") + held(&away, "tin"));
        }
    }
}

#[test]
fn a_faster_spade_finds_as_many_caskets_an_hour() {
    let sim = sim(12);
    let id = casket(&sim, "wooden");
    let slow = caskets::chance(&sim.content, id, 600);
    let fast = caskets::chance(&sim.content, id, 300);
    assert_eq!(slow.0, 2 * fast.0);
    let deep = sim.content.actions.get(action(&sim, "dig_deep"));
    let found = caskets::from_work(&sim.content, deep);
    assert_eq!(found, Some(casket(&sim, "silver")));
    let rock = sim.content.actions.get(action(&sim, "face"));
    assert_eq!(caskets::from_work(&sim.content, rock), None);
}

fn open(sim: &mut Sim, id: CasketId) -> Result<Vec<Event>, Refusal> {
    let mut sink = VecSink::default();
    sim.apply_to(&Command::Bank(BankCmd::Open(id)), &mut sink)?;
    Ok(sink.events)
}

#[test]
fn an_opened_casket_pays_and_a_full_bank_keeps_it_shut() {
    let mut sim = sim(13);
    let silver = casket(&sim, "silver");
    assert_eq!(open(&mut sim, silver), Err(Refusal::Unknown));
    sim.world.veins.caskets.held.insert(silver, 2);
    let before = sim.world.coins.0;
    open(&mut sim, silver).unwrap();
    assert!((1..=2).contains(&(sim.world.coins.0 - before)));
    assert_eq!(held(&sim, "gem"), 1);
    let crown = sim.content.items.names.get("crown").unwrap();
    assert!(sim.world.bank.owns(crown));
    sim.world.bank.stacks.retain(|key, _| key.item != crown);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    assert_eq!(open(&mut sim, silver), Err(Refusal::BankFull));
    assert_eq!(
        sim.world.veins.caskets.held[&silver], 1,
        "it is still there"
    );
    assert_eq!(sim.world.records.opened, [(silver, 1)].into());
    assert!(sim.world.records.trails.is_empty());
}

/// A world on the trail of a wooden casket's map.
fn on_a_trail(seed: u64) -> (Sim, Trail) {
    let mut sim = sim(seed);
    let wooden = casket(&sim, "wooden");
    sim.world.veins.caskets.held.insert(wooden, 99);
    while sim.world.veins.caskets.trail.is_none() {
        let done = open(&mut sim, wooden);
        done.unwrap_or_else(|why| panic!("shut: {why:?}"));
    }
    let trail = sim.world.veins.caskets.trail.clone();
    (sim, trail.unwrap_or_else(|| panic!("no trail")))
}

#[test]
fn a_trail_is_work_the_player_can_do_and_ends_in_a_better_casket() {
    for seed in 0..30 {
        let (mut sim, trail) = on_a_trail(seed);
        assert!((2..=3).contains(&trail.steps.len()), "{trail:?}");
        let last = trail.steps.last().unwrap();
        assert_eq!(last.action, action(&sim, "dig"));
        let silver = casket(&sim, "silver");
        for step in &trail.steps {
            assert!(sim.unlocked(step.action));
            let name = sim.content.actions.names.name(step.action).to_owned();
            start(&mut sim, &name, Until::Count(200)).unwrap();
            advance(&mut sim, 1_300);
        }
        assert_eq!(sim.world.veins.caskets.trail, None, "{trail:?}");
        assert_eq!(sim.world.veins.caskets.held[&silver], 1);
        assert_eq!(
            sim.world.records.trails,
            [(casket(&sim, "wooden"), 1)].into()
        );
    }
}

#[test]
fn other_work_neither_counts_nor_is_held_up_and_a_second_map_waits() {
    let (mut sim, trail) = on_a_trail(2);
    let first = trail.steps[0].action;
    let other = if first == action(&sim, "face") {
        "fell_birch"
    } else {
        "face"
    };
    start(&mut sim, other, Until::Forever).unwrap();
    advance(&mut sim, 900);
    assert_eq!(sim.world.veins.caskets.trail, Some(trail));
    assert!(sim.world.records.trails.is_empty());
    let wooden = casket(&sim, "wooden");
    while sim.world.veins.caskets.maps.is_empty() {
        open(&mut sim, wooden).unwrap();
    }
    assert_eq!(sim.world.veins.caskets.maps[&wooden], 1);
}

#[test]
fn a_save_keeps_veins_caskets_and_the_trail() {
    let (mut sim, _) = on_a_trail(5);
    level(&mut sim, "mining", 5);
    let off = Command::Setting(SettingCmd::MineVeins(false));
    sim.apply_to(&off, &mut Discard).unwrap();
    start(&mut sim, "face", Until::Forever).unwrap();
    advance(&mut sim, 900);
    let tin = action(&sim, "mine_tin");
    sim.world.veins.skip.insert(tin);
    assert!(!sim.world.veins.open.is_empty());
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, _, notes) = save::from_text(content(), &text).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world.veins, sim.world.veins);
    assert_eq!(back.hash(), sim.hash());
}

/// A trail that ends while the player is away, with a save on the way, counts as it
/// does live.
#[test]
fn a_trail_finished_away_counts_as_one_finished_live() {
    let (mut live, trail) = on_a_trail(3);
    let made = Made::new("tests", ContentHash(live.content.fingerprint));
    let mut away = live.clone();
    for step in &trail.steps {
        let name = live.content.actions.names.name(step.action).to_owned();
        start(&mut live, &name, Until::Count(200)).unwrap();
        advance(&mut live, 1_300);
        start(&mut away, &name, Until::Count(200)).unwrap();
        away.apply(&Command::Away { seconds: 1_300 }).unwrap();
        while away.world.away.is_some() {
            away.apply(&Command::CatchUp { steps: 7_001 }).unwrap();
            let text = save::to_text(&away, &made, &save::SaveMeta::default());
            away = save::from_text(content(), &text).unwrap().0;
        }
    }
    let wooden = casket(&live, "wooden");
    assert_eq!(live.world.records.trails, [(wooden, 1)].into());
    assert_eq!(away.world.records, live.world.records);
    assert_eq!(away.hash(), live.hash());
}

/// What the save counts of caskets and things that this content lacks is kept aside,
/// and is there again with them.
#[test]
fn counts_of_what_the_content_forgot_come_back() {
    let mut sim = sim(4);
    let (wooden, silver) = (casket(&sim, "wooden"), casket(&sim, "silver"));
    let crown = sim.content.items.names.get("crown").unwrap();
    sim.world.records.opened = [(wooden, 7), (silver, 2)].into();
    sim.world.records.trails = [(wooden, 3)].into();
    let gem = sim.content.items.names.get("gem").unwrap();
    sim.world.records.upgraded = [(crown, Ql(612_345)), (gem, Ql(7))].into();
    let had = rules::records::Had {
        count: 3,
        best: Ql(9),
    };
    sim.world.records.things = [(gem, had)].into();
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let tiny = rules::content::fixtures::tiny();
    let (lost, meta, _) = save::from_text(tiny, &text).unwrap();
    assert_eq!(lost.world.records, rules::records::Records::default());
    let again = save::to_text(&lost, &made, &meta);
    let (back, ..) = save::from_text(content(), &again).unwrap();
    assert_eq!(back.world.records, sim.world.records);
}

/// Fills the bank to its last slot: with crowns, and no more slots than are used.
fn fill(sim: &mut Sim) {
    let content = Arc::clone(&sim.content);
    let crown = content.items.names.get("crown");
    let crown = crown.unwrap_or_else(|| panic!("no crown"));
    sim.world.grant(&content, crown, 1, Ql(40 * Ql::SCALE));
    sim.world.bank.slots = sim.world.bank.used(&content);
    assert_eq!(sim.world.bank.used(&content), sim.world.bank.slots);
}

#[test]
fn the_hardest_ore_is_mined_with_no_room_for_it() {
    let mut sim = sim(12);
    level(&mut sim, "mining", 5);
    let content = Arc::clone(&sim.content);
    let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
    // Both kinds of quality iron comes in have their stack; tin has none.
    for ql in [1, 20, 39] {
        for id in ["stone", "iron"] {
            let (item, _) = content.items.find(id).unwrap();
            sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
        }
    }
    fill(&mut sim);
    sim.world.veins.open.insert(iron, vein(5));
    sim.world.veins.open.insert(tin, vein(5));
    start(&mut sim, "face", Until::Forever).unwrap();
    let events = advance(&mut sim, 3_600);
    assert_eq!(held(&sim, "tin"), 0);
    let (tin_ore, _) = content.items.find("tin").unwrap();
    let in_hold = |sim: &Sim| {
        let kinds = sim.world.bank.hold.iter();
        let tin = kinds.filter(|(key, _)| key.item == tin_ore);
        tin.map(|(_, units)| units.count).sum::<u64>()
    };
    let before = in_hold(&sim);
    assert!(before >= 5, "the whole vein: {before}");
    let told = |events: &[Event]| {
        let no_room = Event::Vein(VeinEvent::NoRoom { action: tin });
        events.iter().filter(|e| **e == no_room).count()
    };
    assert_eq!(told(&events), 0, "none is passed over");
    let made = Made::new("test", ContentHash(1));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, ..) = save::from_text(content, &text).unwrap();
    assert_eq!(back.world, sim.world);
    // With room again the next tin comes in.
    sim.world.bank.slots += 3;
    sim.world.veins.open.insert(tin, vein(5));
    advance(&mut sim, 3_600);
    assert!(held(&sim, "tin") > 0 && in_hold(&sim) == before);
}

#[test]
fn ore_with_no_room_is_in_the_away_report() {
    let mut sim = sim(13);
    let content = Arc::clone(&sim.content);
    let (stone, _) = content.items.find("stone").unwrap();
    for ql in [1, 20, 39, 50, 80] {
        sim.world.grant(&content, stone, 1, Ql(ql * Ql::SCALE));
    }
    fill(&mut sim);
    start(&mut sim, "face", Until::Forever).unwrap();
    let mut sink = VecSink::default();
    for command in [
        Command::Away { seconds: 3_600 },
        Command::CatchUp { steps: 3_600 * 60 },
    ] {
        sim.apply_to(&command, &mut sink).unwrap();
    }
    let (iron, _) = content.items.find("iron").unwrap();
    let mut reports = sink.events.iter().filter_map(|e| match e {
        Event::AwayOver(report) => Some(report),
        _ => None,
    });
    let report = reports.next().unwrap();
    assert!(report.held[&iron] > 0 && report.no_room.is_empty());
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
fn ore_waits_in_its_vein_while_the_hold_is_full_too() {
    let mut sim = sim(13);
    let content = Arc::clone(&sim.content);
    let (iron, tin) = (action(&sim, "mine_iron"), action(&sim, "mine_tin"));
    // The rock's stone has its stacks, and no ore has.
    let (stone, _) = content.items.find("stone").unwrap();
    for ql in [1, 20, 39, 50, 80] {
        sim.world.grant(&content, stone, 1, Ql(ql * Ql::SCALE));
    }
    level(&mut sim, "mining", 5);
    fill(&mut sim);
    let hold = hold_full(&mut sim, stone);
    sim.world.veins.open.insert(tin, vein(5));
    assert_eq!(
        start(&mut sim, "mine_tin", Until::Due),
        Err(Refusal::BankFull)
    );
    start(&mut sim, "face", Until::Forever).unwrap();
    let mut away = sim.clone();
    let events = advance(&mut sim, 3_600);
    let no_room = Event::Vein(VeinEvent::NoRoom { action: tin });
    assert_eq!(events.iter().filter(|e| **e == no_room).count(), 1);
    assert_eq!(sim.world.veins.open[&tin].left, 5);
    assert_eq!(
        (working(&sim).as_str(), &sim.world.bank.hold),
        ("face", &hold)
    );
    let mut sink = VecSink::default();
    for command in [
        Command::Away { seconds: 3_600 },
        Command::CatchUp { steps: 3_600 * 60 },
    ] {
        away.apply_to(&command, &mut sink).unwrap();
    }
    assert_eq!(away.hash(), sim.hash());
    let mut reports = sink.events.iter().filter_map(|e| match e {
        Event::AwayOver(report) => Some(report),
        _ => None,
    });
    let report = reports.next().unwrap();
    assert!(report.no_room.contains(&tin) && report.thrown_away.is_empty());
    // With kinds less in the hold it is mined.
    sim.world.bank.hold.truncate(hold.len() - 2);
    sim.world.veins.open.remove(&iron);
    advance(&mut sim, 3_600);
    assert!(!sim.world.veins.open.contains_key(&tin));
}

/// Gold, a metal, and slate, a stone: each with its vein and its search, and what a
/// pure lump goes in.
const SEAMS: &str = r#"(
    materials: [
        (id: "gold", class: Metal, tier: 1, difficulty: "0", improve_difficulty: "0", value: "1.0", ink: "ash"),
        (id: "slate", class: Stone, tier: 1, difficulty: "0", improve_difficulty: "0", value: "1.0", ink: "ash"),
    ],
    items: [
        (id: "gold_ore", stack: true, material: "gold", weight: "1kg", value: "0.02c", icon: "gold"),
        (id: "slab", stack: true, material: "slate", weight: "1kg", value: "0.02c", icon: "slab"),
        (id: "bar", stack: true, tags: ["bar"], weight: "1kg", value: "0.05c", icon: "bar"),
        (id: "pure", stack: true, sure_for: ["bar"], weight: "1kg", value: "0.40c", icon: "bar"),
        (id: "cup", weight: "1kg", value: "1.00c", icon: "cup"),
    ],
    actions: [
        (id: "mine_gold", skill: "mining", kind: Gather, time: "10s", difficulty: "0", base_gain: "0.05",
         never_fails: true, outputs: [(item: "gold_ore")], source_cap: "40",
         vein: (of: "face", ease: "100%", size: ("20", "28"))),
        (id: "mine_slate", skill: "mining", kind: Gather, time: "10s", difficulty: "0", base_gain: "0.05",
         never_fails: true, outputs: [(item: "slab")], source_cap: "40",
         vein: (of: "face", ease: "100%", size: ("20", "28"))),
        (id: "seek_gold", skill: "prospecting", kind: Prospect, time: "30s", difficulty: "0",
         base_gain: "0.05", never_fails: true, seeks: "mine_gold"),
        (id: "seek_slate", skill: "prospecting", kind: Prospect, time: "30s", difficulty: "0",
         base_gain: "0.05", never_fails: true, seeks: "mine_slate"),
        (id: "melt", skill: "mining", kind: Make, time: "5s", difficulty: "0", base_gain: "0.05",
         inputs: [Item(item: "gold_ore")], outputs: [(item: "bar")]),
        (id: "make_cup", skill: "mining", kind: Make, time: "5s", difficulty: "0", base_gain: "0.05",
         inputs: [Tag(tag: "bar", count: 2)], outputs: [(item: "cup")], rarity: true),
    ],
    tuning: [Seams((item: "pure", from: 92, wait: ("2h", "1h"), most: "50%"))],
    text: {
        "material.gold": "Gold", "material.slate": "Slate",
        "item.gold_ore": "Gold ore", "item.gold_ore.about": "Ore.", "item.slab": "Slab",
        "item.slab.about": "Slate.", "item.bar": "Bar", "item.bar.about": "Gold.",
        "item.pure": "Pure lump", "item.pure.about": "A lump.", "item.cup": "Cup", "item.cup.about": "A cup.",
        "tag.bar": "Any bar",
        "action.mine_gold": "Gold vein", "action.mine_slate": "Slate vein", "action.seek_gold": "Gold",
        "action.seek_slate": "Slate", "action.melt": "Melt", "action.make_cup": "Cup",
    },
)"#;

fn seam_content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("rock.ron", ROCK), ("seams.ron", SEAMS)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

/// A world with pure seams, at `points` of Prospecting.
fn seam_sim(seed: u64, points: u32) -> Sim {
    let mut sim = Sim::new(seam_content(), seed);
    level(&mut sim, "prospecting", points);
    sim
}

/// Starts `name` for good.
fn begin(sim: &mut Sim, name: &str) {
    let begun = start(sim, name, Until::Forever);
    begun.unwrap_or_else(|why| panic!("{name}: {why:?}"));
}

/// The veins of `name` that `hours` of work bring, and the pure ones of them.
fn pure_of(points: u32, name: &str, hours: u32) -> (u32, u32) {
    let (mut all, mut pure) = (0, 0);
    for seed in 0..4 {
        let mut sim = seam_sim(seed, points);
        begin(&mut sim, name);
        for _ in 0..hours {
            for event in advance(&mut sim, 3_600) {
                if let Event::Vein(VeinEvent::Found { vein, .. }) = event {
                    all += 1;
                    pure += u32::from(vein.pure);
                }
            }
            level(&mut sim, "prospecting", points);
        }
    }
    (all, pure)
}

#[test]
fn pure_seams_come_from_their_level_on_to_who_searches_for_metal() {
    let (all, pure) = pure_of(91, "seek_gold", 20);
    assert!(all > 50 && pure == 0, "below the level: {pure} of {all}");
    let (all, pure) = pure_of(92, "seek_gold", 20);
    assert!(pure > 0 && pure < all, "{pure} of {all}");
    let (all, pure) = pure_of(99, "seek_slate", 20);
    assert!(all > 50 && pure == 0, "of stone: {pure} of {all}");
    let (all, pure) = pure_of(99, "face", 20);
    assert!(all > 50 && pure == 0, "at the rock: {pure} of {all}");
}

#[test]
fn the_chance_of_a_pure_seam_follows_its_work_and_the_level() {
    let odds = |points: u32, found: u32| {
        let mut sim = seam_sim(1, points);
        let gold = action(&sim, "mine_gold");
        sim.world.veins.found.insert(gold, found);
        veins::seam_odds(&sim.content, &sim.world, gold).map_or(0, |c| c.0)
    };
    assert_eq!(odds(91, 20), 0);
    // 24 ore x 1.25 x 1.92 at 10 s each, of two hours; then of one, x 1.99.
    assert!(
        (76_000_000..=81_000_000).contains(&odds(92, 0)),
        "{}",
        odds(92, 0)
    );
    assert!(
        (160_000_000..=167_000_000).contains(&odds(99, 0)),
        "{}",
        odds(99, 0)
    );
    assert!(odds(92, 0) < odds(95, 0) && odds(95, 0) < odds(99, 0));
    // A vein five times as large, and half at most.
    assert!(
        (380_000_000..=405_000_000).contains(&odds(92, 20)),
        "{}",
        odds(92, 20)
    );
    assert_eq!(odds(99, 20), 500_000_000);
    let sim = seam_sim(1, 99);
    let slate = action(&sim, "mine_slate");
    assert_eq!(veins::seam_odds(&sim.content, &sim.world, slate), None);
}

/// A seam of `left` ore is mined: what its lumps are, after each ore.
fn lumps_of(sim: &mut Sim, left: u32) -> Vec<u64> {
    let gold = action(sim, "mine_gold");
    let pure = true;
    let seam = Vein { pure, ..vein(left) };
    sim.world.veins.open.insert(gold, seam);
    begin(sim, "mine_gold");
    let mut lumps = Vec::new();
    while sim.world.veins.open.contains_key(&gold) {
        advance(sim, 1);
        lumps.push(held(sim, "pure"));
    }
    lumps
}

#[test]
fn the_last_ore_of_a_pure_seam_brings_one_rare_lump() {
    for full in [false, true] {
        let mut sim = seam_sim(3, 0);
        if full {
            fill(&mut sim);
        }
        let lumps = lumps_of(&mut sim, 5);
        let (last, before) = lumps.split_last().unwrap();
        assert!(before.iter().all(|n| *n == 0), "{lumps:?}");
        assert_eq!(*last, 1, "full: {full}");
        let (pure, _) = sim.content.items.find("pure").unwrap();
        let (key, _) = sim.world.bank.stacks_of(pure).next().unwrap();
        assert_eq!(key.rarity, rules::state::Rarity::Rare);
        // Nor does any come after it.
        sim.world.veins.leave = true;
        advance(&mut sim, 600);
        assert_eq!(held(&sim, "pure"), 1);
    }
    let mut sim = seam_sim(3, 0);
    let gold = action(&sim, "mine_gold");
    sim.world.veins.open.insert(gold, vein(5));
    start(&mut sim, "mine_gold", Until::Forever).unwrap();
    advance(&mut sim, 600);
    assert_eq!(held(&sim, "pure"), 0, "a common vein brings none");
}

#[test]
fn pure_seams_are_the_same_away_and_live() {
    let mut live = seam_sim(4, 99);
    start(&mut live, "seek_gold", Until::Forever).unwrap();
    let mut away = live.clone();
    for seconds in [13, 30_000, 1, 9_986] {
        advance(&mut live, seconds);
    }
    away.apply_to(&Command::Away { seconds: 40_000 }, &mut Discard)
        .unwrap();
    while away.world.away.is_some() {
        away.apply_to(&Command::CatchUp { steps: 54_321 }, &mut Discard)
            .unwrap();
    }
    assert!(held(&live, "pure") > 1, "{}", held(&live, "pure"));
    assert_eq!(live.hash(), away.hash());
}

#[test]
fn a_save_in_mid_seam_keeps_it_and_old_veins_are_not_pure() {
    let mut sim = seam_sim(6, 0);
    let gold = action(&sim, "mine_gold");
    let pure = true;
    let seam = Vein { pure, ..vein(9) };
    sim.world.veins.open.insert(gold, seam);
    start(&mut sim, "mine_gold", Until::Forever).unwrap();
    advance(&mut sim, 25);
    assert!(sim.world.veins.open[&gold].left < 9);
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let load = |text: &str| save::from_text(seam_content(), text).unwrap().0;
    let mut back = load(&text);
    assert!(back.world.veins.open[&gold].pure);
    assert_eq!(back.hash(), sim.hash());
    advance(&mut back, 600);
    assert_eq!(held(&back, "pure"), 1);
    // As an older save has it: the field is not there.
    sim.world.veins.open.insert(gold, vein(9));
    let old = save::to_text(&sim, &made, &save::SaveMeta::default());
    assert!(!old.contains("pure"));
    assert!(!load(&old).world.veins.open[&gold].pure);
}
