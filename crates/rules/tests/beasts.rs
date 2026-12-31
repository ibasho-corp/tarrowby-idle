//! Great beasts turn up one at a time and wait for the player (ticket 0333):
//! when one comes, which, how long it stays, what an away report and an older
//! save say, and the same world however the time is cut.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::fixtures::{HUNT, TINY};
use rules::content::{Content, ContentFile};
use rules::hunt::Beast;
use rules::hunt::uniques::{BeastEvent, Here, leaves_at};
use rules::save::{self, SaveMeta};
use rules::state::Activity;
use rules::units::Wounds;
use rules::{AreaId, Command, CreatureId, Event, Pts, Ql, Refusal, Sim, Sink, Steps};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u64 = 60 * 60 * 60;

/// Two more places beside the wood, with four more great beasts.
const MORE: &str = r#"(
    creatures: [
        (id: "wolf", wounds_max: "300", attack: "20", defense: "5", swing: "2.6s",
         damage: ("1", "3"), kind: Bite, loot: "hare", respawn: "4s", prize: "1.00c", icon: "wolf"),
        (id: "stag", wounds_max: "300", attack: "20", defense: "5", swing: "2.6s",
         damage: ("1", "3"), kind: Pierce, loot: "hare", respawn: "4s", prize: "1.00c", icon: "stag"),
        (id: "bear", wounds_max: "900", attack: "30", defense: "9", swing: "2.6s",
         damage: ("1", "4"), kind: Crush, loot: "bear", respawn: "4s", prize: "1.00c", icon: "bear"),
        (id: "elk", wounds_max: "900", attack: "30", defense: "9", swing: "2.6s",
         damage: ("1", "4"), kind: Crush, loot: "hare", respawn: "4s", prize: "1.00c", icon: "elk"),
    ],
    areas: [
        (id: "den", requires: [Skill("fighting", "2")], foes: [("hare", 1)],
         beasts: [("wolf", "10"), ("stag", "20")], icon: "den"),
        (id: "ridge", requires: [Skill("fighting", "30")], foes: [("boar", 1)],
         beasts: [("bear", "30"), ("elk", "20")], icon: "ridge"),
    ],
    items: [(id: "scale", stack: true, weight: "1kg", value: "9.00c", icon: "scale")],
    loot: [(id: "bear", always: [(item: "scale", count: (3, 3)), (item: "corpse_boar")])],
    text: {"item.scale": "Scale", "item.scale.about": "A scale.", "creature.wolf": "Wolf", "creature.stag": "Stag", "creature.bear": "Bear",
           "creature.elk": "Elk", "area.den": "The den", "area.ridge": "The ridge"},
)"#;

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("hunt.ron", HUNT), ("more.ron", MORE)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn at(content: &Arc<Content>, level: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(content.clone(), seed);
    sim.world.skills.fill(Pts::points(level));
    sim
}

#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

/// `command` applied, which is never refused here.
fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut all = All::default();
    let done = sim.apply_to(command, &mut all);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    all.0
}

/// Lets `steps` pass, and tells of the beasts that came and left.
fn pass(sim: &mut Sim, steps: u64) -> Vec<BeastEvent> {
    let steps = Steps(steps).clamp_u32();
    let events = run(sim, &Command::Advance { steps }).into_iter();
    let told = events.filter_map(|e| match e {
        Event::Beast(event) => Some(event),
        _ => None,
    });
    told.collect()
}

/// The great beast that is here.
fn here(sim: &Sim) -> Here {
    let here = sim.world.hunt.uniques.here;
    here.unwrap_or_else(|| panic!("no beast is here"))
}

/// Waits for the next great beast.
fn next_one(sim: &mut Sim) -> Here {
    // One step draws the wait, if it isn't yet.
    pass(sim, 1);
    let uniques = &sim.world.hunt.uniques;
    if uniques.here.is_none() {
        let left = uniques.next_at.0 - sim.world.now.0;
        pass(sim, left);
    }
    here(sim)
}

fn engage(here: Here) -> Command {
    Command::Fight(FightCmd::Engage {
        area: here.area,
        creature: Some(here.creature),
    })
}

/// The player beats the beast that is here at a blow, then does nothing.
fn beat(sim: &mut Sim) {
    let command = engage(here(sim));
    run(sim, &command);
    combat::struck(sim, Ql(u32::MAX / 2), &mut All::default());
    assert_eq!(sim.world.hunt.uniques.here, None);
    run(sim, &Command::Fight(FightCmd::Flee));
}

fn saved(sim: &Sim) -> String {
    save::to_text(sim, &Made::new("t", ContentHash(1)), &SaveMeta::default())
}

fn loaded(content: &Arc<Content>, text: &str) -> Sim {
    let (sim, ..) = save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"));
    sim
}

#[test]
fn the_first_comes_once_the_player_is_strong_enough_for_one() {
    let content = content();
    let mut sim = at(&content, 9, 1);
    assert_eq!(pass(&mut sim, 100 * HOUR), []);
    assert_eq!(sim.world.hunt, rules::hunt::Hunt::default());
    sim.world.skills.fill(Pts::points(10));
    let from = sim.world.now.0;
    let here = next_one(&mut sim);
    let waited = sim.world.now.0 - from;
    assert!((6 * HOUR..=18 * HOUR + 1).contains(&waited), "{waited}");
    // Those it may be are the wolf and the wood's own.
    let id = &content.creatures.get(here.creature).id;
    assert!(["wolf", "old_boar"].contains(&id.as_str()), "{id}");
    assert_eq!(sim.check(&engage(here)), Ok(()));
    // The character never goes for it by itself.
    assert!(sim.world.activity.is_idle());
    for (area, def) in content.areas.iter() {
        for &(creature, _) in def.beasts.iter().filter(|b| b.0 != here.creature) {
            let other = Here {
                area,
                creature,
                ..here
            };
            let refused = sim.check(&engage(other));
            assert_eq!(refused, Err(Refusal::Rule(combat::REFUSED_AWAY)));
        }
    }
}

#[test]
fn it_stays_three_days_and_longer_while_it_is_fought() {
    let content = content();
    let mut sim = at(&content, 20, 3);
    let here = next_one(&mut sim);
    let Here { creature, area, .. } = here;
    // One step short of 72 hours it is still here.
    let mut left_alone = sim.clone();
    assert_eq!(pass(&mut left_alone, 72 * HOUR - 1), []);
    let left = BeastEvent::Left {
        beast: creature,
        area,
    };
    assert_eq!(pass(&mut left_alone, 1), [left]);
    assert_eq!(left_alone.world.hunt.uniques.here, None);
    let wait = left_alone.world.hunt.uniques.next_at.0 - left_alone.world.now.0;
    assert!((24 * HOUR..=60 * HOUR).contains(&wait), "{wait}");
    // Left after a bout in its last hour, it stays 12 more.
    pass(&mut sim, 71 * HOUR + HOUR / 2);
    sim.apply(&engage(here)).unwrap();
    pass(&mut sim, HOUR / 60);
    sim.apply(&Command::Fight(FightCmd::Flee)).unwrap();
    let last = sim.world.hunt.beasts[&creature].left_at;
    let until = leaves_at(&content, &sim.world, &here);
    assert_eq!(until, last.plus(12 * HOUR));
    let short = until.0 - sim.world.now.0 - 1;
    assert_eq!(pass(&mut sim, short), []);
    // Fought at the last moment, through every rest, it doesn't go.
    sim.apply(&engage(here)).unwrap();
    while sim.world.hunt.beasts[&creature].beaten == 0 {
        assert_eq!(pass(&mut sim, 60), []);
        // Rests, bouts and deaths are all part of the fight.
        assert!(!sim.world.activity.is_idle());
        if let Activity::Fighting(fight) = &sim.world.activity
            && fight.pick != Some(creature)
        {
            break;
        }
    }
}

/// Who looks in every twelve hours meets each one, never the same twice in a
/// row, and all of them in time.
#[test]
fn who_looks_in_twice_a_day_misses_none() {
    let content = content();
    let mut all = 0;
    for seed in 0..60 {
        let mut sim = at(&content, 40, seed);
        let mut met: Vec<CreatureId> = Vec::new();
        for _ in 0..2 * 60 {
            let news = pass(&mut sim, 12 * HOUR);
            let left = |e: &BeastEvent| matches!(e, BeastEvent::Left { .. });
            assert!(!news.iter().any(left), "seed {seed}");
            if let Some(here) = sim.world.hunt.uniques.here {
                assert_ne!(met.last(), Some(&here.creature), "seed {seed}");
                met.push(here.creature);
                beat(&mut sim);
            }
        }
        let kinds: BTreeSet<_> = met.iter().copied().collect();
        assert_eq!(kinds.len(), 5, "seed {seed}: {met:?}");
        // None is left out for long.
        for (n, creature) in met.iter().enumerate() {
            let again = met[n + 1..].iter().position(|c| c == creature);
            assert!(again.is_none_or(|n| n <= 20), "seed {seed}: {met:?}");
        }
        all += met.len();
    }
    // About three a week in 60 days.
    let week = all * 7 * 10 / (60 * 60);
    assert!((25..=40).contains(&week), "{week} in ten weeks");
}

#[test]
fn the_same_world_finds_the_same_ones_whatever_is_done() {
    let content = content();
    let mut idle = at(&content, 40, 9);
    let mut other = loaded(&content, &saved(&idle));
    // The other one fights rats all the while, and loads its save again.
    let rats = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    other.apply(&rats).unwrap();
    for _ in 0..3 {
        let here = next_one(&mut idle);
        let behind = idle.world.now.0 - other.world.now.0;
        pass(&mut other, behind);
        other = loaded(&content, &saved(&other));
        assert_eq!(other.world.hunt.uniques, idle.world.hunt.uniques);
        assert_eq!(other.world.hunt.uniques.here, Some(here));
        pass(&mut idle, 72 * HOUR);
    }
}

#[test]
fn one_that_turns_up_in_the_night_is_in_the_away_report() {
    let content = content();
    let mut sim = at(&content, 20, 5);
    pass(&mut sim, 1);
    let left = sim.world.hunt.uniques.next_at.0 - sim.world.now.0;
    pass(&mut sim, left - 3 * HOUR);
    sim.apply(&Command::Away { seconds: 6 * 3_600 }).unwrap();
    let over = sim.apply(&Command::CatchUp { steps: u32::MAX }).unwrap();
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    let here = sim.world.hunt.uniques.here.unwrap();
    assert_eq!(report.hunt.beasts.came, [here.creature]);
    let stays = leaves_at(&content, &sim.world, &here).0 - sim.world.now.0;
    assert_eq!(stays, 69 * HOUR);
}

/// What an older save has of great beasts, and what becomes of it.
#[test]
fn an_older_save_keeps_its_wins_and_a_fight_under_way() {
    let content = content();
    let with = |hunt: &str, activity: Option<&str>| {
        let mut sim = at(&content, 20, 7);
        let boar = content.creatures.names.get("old_boar").unwrap();
        sim.world.hunt.beasts.insert(boar, Beast::default());
        let text = saved(&sim);
        let now = r#"hunt:(beasts:{"old_boar":(beaten:0,wounds:0,left_at:0,),}"#;
        assert!(text.contains(now), "{text}");
        let text = text.replacen(now, hunt, 1);
        let Some(fight) = activity else { return text };
        let old = text.replacen(r#"kind:"idle",work:None,timer:None,fight:None"#, fight, 1);
        assert_ne!(old, text, "{text}");
        old
    };
    let boar = content.creatures.names.get("old_boar").unwrap();
    // Beaten, away for hours, and never told of a visit.
    let hunt = r#"hunt:(beasts:{"old_boar":(beaten:3,wounds:0,left_at:50,back_at:4320000)}"#;
    let mut sim = loaded(&content, &with(hunt, None));
    let bonus = |sim: &Sim| rules::mods::lasting(&content, &sim.world).count();
    assert_eq!(bonus(&sim), bonus(&at(&content, 20, 7)) + 1);
    let known = sim.world.hunt.beasts[&boar];
    assert_eq!((known.beaten, known.last), (3, 0));
    assert_eq!(sim.world.hunt.uniques.here, None);
    next_one(&mut sim);
    assert!((6 * HOUR..=18 * HOUR + 1).contains(&sim.world.now.0));
    // A fight under way goes on, and its beast is here for three days.
    let hunt = r#"hunt:(beasts:{"old_boar":(beaten:0,wounds:3000000,left_at:0,back_at:0)}"#;
    let fight = r#"kind:"fighting",work:None,timer:None,fight:Some((area:"wood",pick:Some("old_boar"),
        swing:(left:70,length:180),foe:Some((creature:"old_boar",prefix:None,wounds:3000000,
        swing:(left:90,length:156))),between:(left:0,length:1)))"#;
    let mut sim = loaded(&content, &with(hunt, Some(fight)));
    let came = BeastEvent::Came {
        beast: boar,
        area: content.areas.names.get("wood").unwrap(),
    };
    assert_eq!(pass(&mut sim, 60), [came]);
    let here = sim.world.hunt.uniques.here.unwrap();
    assert_eq!(
        (here.creature, here.leaves_at),
        (boar, Steps(1 + 72 * HOUR))
    );
    assert!(combat::foe(&sim.world).unwrap().wounds >= Wounds(3_000_000));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// However days are cut, with beasts that come, are fought, beaten or left:
    /// the same world live, away and through a save.
    #[test]
    fn days_with_great_beasts_are_the_same_cut_anywhere(
        seed in any::<u64>(),
        level in 8u32..60,
        looks in proptest::collection::vec((any::<bool>(), 1u32..12, 1u32..2_592_000), 2..9),
    ) {
        let content = content();
        let mut live = at(&content, level, seed);
        // Every other one has a hunt elsewhere to go back to.
        if seed % 2 == 0 {
            let rats = Command::Fight(FightCmd::Engage { area: AreaId(0), creature: None });
            let _ = live.apply(&rats);
        }
        let mut away = live.clone();
        for (go, cuts, steps) in looks {
            let steps = steps / 60 * 60;
            if go && let Some(here) = live.world.hunt.uniques.here {
                for sim in [&mut live, &mut away] {
                    let _ = sim.apply(&engage(here));
                }
            }
            for n in 0..cuts {
                let end = u64::from(steps) * u64::from(n + 1) / u64::from(cuts);
                let from = u64::from(steps) * u64::from(n) / u64::from(cuts);
                pass(&mut live, end - from);
            }
            away.apply(&Command::Away { seconds: u64::from(steps / 60) }).unwrap();
            away = loaded(&content, &saved(&away));
            // Past the most that counts, the rest is lived.
            let from = away.world.now.0;
            away.apply(&Command::CatchUp { steps: steps / 3 + 1 }).unwrap();
            away.apply(&Command::CatchUp { steps: u32::MAX }).unwrap();
            let counted = away.world.now.0 - from;
            pass(&mut away, u64::from(steps) - counted);
            prop_assert_eq!(&away.world.hunt, &live.world.hunt);
            prop_assert_eq!(&away.world.activity, &live.world.activity);
            prop_assert_eq!(away.world.coins, live.world.coins);
        }
        // Each that came was told apart by the number of its visit.
        let hunt = &live.world.hunt;
        let last: BTreeMap<u32, _> = hunt.beasts.iter().map(|(c, b)| (b.last, c)).collect();
        prop_assert_eq!(last.len(), hunt.beasts.len());
        prop_assert!(last.keys().all(|n| (1..=hunt.uniques.shown).contains(n)));
    }
}

/// Beating it is told once, and coins are paid, whoever struck last.
#[test]
fn beaten_it_pays_and_the_next_wait_begins() {
    let content = content();
    let mut sim = at(&content, 20, 8);
    let here = next_one(&mut sim);
    sim.apply(&engage(here)).unwrap();
    let mut all = All::default();
    combat::struck(&mut sim, Ql(u32::MAX / 2), &mut all);
    let beaten = |e: &&Event| matches!(e, Event::Combat(CombatEvent::BeastBeaten { .. }));
    assert_eq!(all.0.iter().filter(beaten).count(), 1);
    assert_eq!(sim.world.hunt.uniques.next_at, Steps(0));
    pass(&mut sim, 1);
    assert!(sim.world.hunt.uniques.next_at > sim.world.now);
}

/// What a great beast leaves is never lost to a full bank.
#[test]
fn all_it_leaves_comes_in_with_no_room_for_it() {
    let content = content();
    let mut sim = at(&content, 40, 8);
    let bear = content.creatures.names.get("bear").unwrap();
    sim.world.hunt.uniques.here = Some(Here {
        creature: bear,
        area: content.areas.names.get("ridge").unwrap(),
        leaves_at: Steps(72 * HOUR),
    });
    sim.world.bank.slots = sim.world.bank.used(&content);
    let command = engage(here(&sim));
    run(&mut sim, &command);
    let mut all = All::default();
    combat::struck(&mut sim, Ql(u32::MAX / 2), &mut all);
    let left = |e: &Event| matches!(e, Event::Held { .. } | Event::ThrownAway { .. });
    assert!(!all.0.iter().any(left), "{:?}", all.0);
    let scale = content.items.names.get("scale").unwrap();
    let held = sim.world.bank.stacks_of(scale).map(|(_, s)| s.count);
    assert_eq!(held.sum::<u64>(), 3);
}
