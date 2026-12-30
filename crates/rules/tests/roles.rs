//! What a goblin's role does in a camp (ticket 0312): a shield blocks, a healer
//! mends the one in front of it, a brute stuns, each with no draw of its own;
//! the order they come in; and what only a camp's chests hold.

use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::fixtures::{HUNT, TINY};
use rules::content::{Content, ContentFile};
use rules::hunt::camps::{Camp, CampEvent};
use rules::state::Activity;
use rules::units::{Pts, Ql};
use rules::{Command, CreatureId, Event, PrefixId, Refusal, Sim, VecSink};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const CAMP: &str = r#"(
    items: [(id: "cleaver", weight: "1kg", value: "0.09c", icon: "cleaver"),
            (id: "nut", stack: true, weight: "1kg", value: "0.01c", icon: "nut")],
    loot: [(id: "goblin", nothing: 1), (id: "chest", entries: [(item: "nut", weight: 1)]),
           (id: "only", entries: [(item: "cleaver", weight: 1)])],
    caskets: [(id: "chest", icon: "chest", every: "1h", coins: ("0.30c", "0.60c"), loot: "chest"),
              (id: "great", icon: "chest", every: "1h", coins: ("0.30c", "0.60c"), loot: "chest",
               only: ("100%", "only"))],
    prefixes: [(id: "camp_small", weight: 0)],
    creatures: [
        (id: "fighter", wounds_max: "60", attack: "20", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "a", role: Fighter),
        (id: "shield", wounds_max: "60", attack: "20", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "a", role: Shield, block: "25%"),
        (id: "healer", wounds_max: "60", attack: "20", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "a", role: Healer, mends: "1%"),
        (id: "brute", wounds_max: "60", attack: "20", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "a", role: Brute, stuns: "1.5s"),
        (id: "chief", wounds_max: "60", attack: "20", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "a", role: Chief),
    ],
    areas: [(id: "hold", foes: [("fighter", 1)], icon: "a",
             camp: (count: (6, 9), foes: [("brute", 1), ("fighter", 1), ("healer", 1), ("shield", 1)],
                    chief: "chief", chests: ("chest", "chest", "chest")))],
    tuning: [Hunt((camps: (from: "0", grades: [("camp_small", 1, 1), ("camp_small", 1, 1)])))],
    text: {
        "item.cleaver": "Cleaver", "item.cleaver.about": "A cleaver.", "item.nut": "Nut", "item.nut.about": "A nut.",
        "casket.chest": "A", "casket.great": "B", "area.hold": "Hold", "prefix.camp_small": "Small",
        "creature.fighter": "A", "creature.shield": "B", "creature.healer": "C", "creature.brute": "D",
        "creature.chief": "E",
    },
)"#;

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("hunt.ron", HUNT), ("camp.ron", CAMP)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn creature(sim: &Sim, name: &str) -> CreatureId {
    let id = sim.content.creatures.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

/// A fighter of `level` in a camp of `foes`.
fn against(level: u32, seed: u64, foes: &[&str]) -> Sim {
    let mut sim = Sim::new(content(), seed);
    sim.world.skills.fill(Pts::points(level));
    let area = sim.content.areas.names.get("hold").unwrap_or_default();
    let hunt = FightCmd::Engage {
        area,
        creature: None,
    };
    run(&mut sim, &Command::Fight(hunt));
    let grade = sim.content.prefixes.names.get("camp_small");
    sim.world.hunt.camps.camp = Some(Camp {
        area,
        grade: grade.unwrap_or(PrefixId(0)),
        foes: foes.iter().map(|name| creature(&sim, name)).collect(),
        fallen: 0,
        chests: 1,
        beaten: 0,
        given_up: false,
        too_strong: 0,
    });
    let clear = Command::Camp(rules::hunt::camps::CampCmd::Clear);
    run(&mut sim, &clear);
    sim
}

fn run(sim: &mut Sim, command: &Command) -> Vec<CombatEvent> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    let fights = sink.events.into_iter().filter_map(|e| match e {
        Event::Combat(event) => Some(event),
        _ => None,
    });
    fights.collect()
}

/// A shield blocks a quarter of the blows that hit, and luck is drawn as for a
/// foe that never does.
#[test]
fn a_shield_blocks_a_quarter_with_no_draw_of_its_own() {
    let count = |name: &str| {
        let (mut hits, mut blocked) = (0u32, 0u32);
        let mut first = None;
        for seed in 0..60 {
            let mut sim = against(30, seed, &[name, "chief"]);
            for _ in 0..40 {
                for event in run(&mut sim, &Command::Advance { steps: 60 }) {
                    if let CombatEvent::Swung {
                        hit, blocked: b, ..
                    } = event
                    {
                        hits += u32::from(hit);
                        blocked += u32::from(b);
                    }
                }
                if sim
                    .world
                    .hunt
                    .camps
                    .camp
                    .as_ref()
                    .is_none_or(|c| c.fallen > 0)
                {
                    break;
                }
                // Each foe swing and each of the character's takes four.
                first = first.or(Some(sim.world.rng.combat.clone()));
            }
        }
        (hits, blocked, first)
    };
    let (hits, blocked, first) = count("shield");
    let share = blocked * 100 / (hits + blocked);
    assert!((20..=30).contains(&share), "{share}% of {hits} + {blocked}");
    let (_, none, plain) = count("fighter");
    assert_eq!(none, 0);
    assert_eq!(first, plain, "the same luck was drawn");
}

/// While a healer stands behind it the one in front gets a hundredth of its
/// health back at each of its swings; the healer itself, and who comes once it
/// fell, get none.
#[test]
fn a_healer_mends_only_who_stands_before_it() {
    let mut sim = against(30, 4, &["fighter", "healer", "chief"]);
    let mut mended = [0u32; 3];
    let mut swung = 0;
    for _ in 0..60_000 {
        let Some(camp) = &sim.world.hunt.camps.camp else {
            break;
        };
        let at = usize::from(camp.fallen);
        for event in run(&mut sim, &Command::Advance { steps: 1 }) {
            match event {
                CombatEvent::Mended { by } => {
                    mended[at] += 1;
                    assert!(by > Ql::ZERO && by <= Ql(6_000), "{by:?}");
                }
                CombatEvent::Struck { .. } => swung += u32::from(at == 0),
                _ => {}
            }
        }
    }
    assert_eq!(sim.world.hunt.camps.cleared, 1);
    assert!(mended[0] > 3 && mended[0] <= swung, "{mended:?} of {swung}");
    assert_eq!(mended[1..], [0, 0]);
}

/// A brute's critical hit holds the character's swing back by a second and a
/// half, whatever of it has passed.
#[test]
fn a_brutes_critical_hit_holds_the_next_swing_back() {
    let mut stuns = 0;
    for seed in 0..40 {
        let mut sim = against(20, seed, &["brute", "chief"]);
        for _ in 0..3_000 {
            let Activity::Fighting(before) = sim.world.activity.clone() else {
                break;
            };
            let events = run(&mut sim, &Command::Advance { steps: 1 });
            let crit = |e: &CombatEvent| matches!(e, CombatEvent::Struck { crit: true, .. });
            let stun = |e: &CombatEvent| matches!(e, CombatEvent::Stunned { .. });
            let brute = before.foe.as_ref().map(|f| f.creature) == Some(creature(&sim, "brute"));
            assert_eq!(events.iter().any(crit) && brute, events.iter().any(stun));
            let mine = |e: &CombatEvent| matches!(e, CombatEvent::Swung { .. });
            if events.iter().any(stun) && !events.iter().any(mine) {
                let Activity::Fighting(now) = &sim.world.activity else {
                    continue;
                };
                if now.foe.is_some() {
                    let left = before.swing.remaining() - 1 + 90;
                    assert_eq!(now.swing.remaining(), left);
                    stuns += 1;
                }
            }
        }
    }
    assert!(stuns > 5, "{stuns}");
}

/// Its threat counts what its role does.
#[test]
fn a_kill_costs_more_with_a_role_against_you() {
    let cost = |foes: &[&str]| {
        let sim = against(10, 1, foes);
        let grade = sim.content.prefixes.names.get("camp_small");
        combat::cost(&sim, creature(&sim, foes[0]), grade).unwrap()
    };
    let plain = cost(&["fighter", "chief"]);
    assert!(cost(&["fighter", "healer", "chief"]) > plain);
    assert!(cost(&["shield", "chief"]) > plain);
    assert!(cost(&["brute", "chief"]) > plain);
    // Two healers mend no more than one.
    let one = cost(&["fighter", "healer", "chief"]);
    assert_eq!(cost(&["fighter", "healer", "healer", "chief"]), one);
}

/// Shields come first, then healers, brutes last but for the chief, and each
/// kind is there.
#[test]
fn the_defenders_come_in_the_order_of_their_roles() {
    let mut sim = against(30, 1, &["fighter"]);
    sim.world.hunt.camps.camp = None;
    let order = ["shield", "healer", "fighter", "brute", "chief"];
    for n in 0..200 {
        sim.world.hunt.camps.found = n;
        sim.world.hunt.camps.next = Countdown::new(1);
        if let Activity::Fighting(fight) = &mut sim.world.activity {
            fight.camp = false;
        }
        run(&mut sim, &Command::Advance { steps: 1 });
        let camp = sim.world.hunt.camps.camp.clone().unwrap();
        let ranks = camp.foes.iter().map(|c| {
            let name = sim.content.creatures.names.name(*c);
            order.iter().position(|of| *of == name).unwrap()
        });
        let ranks: Vec<usize> = ranks.collect();
        assert!(ranks.is_sorted(), "{ranks:?}");
        assert!((0..5).all(|rank| ranks.contains(&rank)), "{ranks:?}");
        assert_eq!(ranks.iter().filter(|r| **r == 4).count(), 1);
    }
}

#[test]
fn a_chest_may_hold_what_is_found_only_there() {
    let mut sim = Sim::new(content(), 3);
    let great = sim.content.caskets.names.get("great").unwrap();
    let cleaver = sim.content.items.names.get("cleaver").unwrap();
    sim.world.veins.caskets.held.insert(great, 2);
    // It needs a slot more than what always may lie in a chest.
    sim.world.bank.slots = sim.world.bank.used(&sim.content) + 1;
    let open = Command::Bank(BankCmd::Open(great));
    assert_eq!(sim.check(&open), Err(Refusal::BankFull));
    sim.world.bank.slots += 1;
    let mut sink = VecSink::default();
    assert_eq!(sim.apply_to(&open, &mut sink), Ok(()));
    let prize = Event::Camp(CampEvent::Prize { item: cleaver });
    assert!(sink.events.contains(&prize), "{:?}", sink.events);
    let held = sim.world.bank.instances.values();
    assert_eq!(held.filter(|i| i.item == cleaver).count(), 1);
}

/// A camp of every role is the same live, away and in two parts.
#[test]
fn a_camp_of_every_role_is_the_same_live_and_away() {
    for seed in 0..12 {
        let foes = ["shield", "healer", "healer", "fighter", "brute", "chief"];
        let mut live = against(24, seed, &foes);
        let (mut split, mut away) = (live.clone(), live.clone());
        for _ in 0..3_600 {
            run(&mut live, &Command::Advance { steps: 60 });
        }
        run(&mut split, &Command::Advance { steps: 1_234 });
        let steps = 3_600 * 60 - 1_234;
        run(&mut split, &Command::Advance { steps });
        run(&mut away, &Command::Away { seconds: 3_600 });
        run(&mut away, &Command::CatchUp { steps: u32::MAX });
        assert_eq!(split.hash(), live.hash(), "{seed}");
        assert_eq!(away.hash(), live.hash(), "{seed}");
    }
}
