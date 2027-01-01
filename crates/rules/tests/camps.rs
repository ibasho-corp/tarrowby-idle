//! Goblin camps (ticket 0332): found by time spent hunting, cleared one
//! defender after another, given up when too strong, chests at the end, and
//! what went on before goes on after. The same live, away and split anywhere.

use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::BankCmd;
use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::fixtures::{FOOD, HUNT, TINY};
use rules::content::{Content, ContentFile};
use rules::hunt::camps::{self, Camp, CampCmd, CampEvent};
use rules::hunt::uniques::Here;
use rules::save::{self, SaveMeta};
use rules::state::{Activity, Until};
use rules::units::{Pts, Ql, Steps};
use rules::{Command, CreatureId, Event, Refusal, Sim, VecSink};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};
use shuyi_core::timer::Countdown;

const HOUR: u32 = 60 * 60 * 60;

/// The wood's goblins: a camp of 4 to 6 of them and its chests.
const CAMP: &str = r#"(
    items: [(id: "banner", stack: true, weight: "1kg", value: "0.09c", icon: "banner"),
            (id: "nut", stack: true, weight: "1kg", value: "0.01c", icon: "nut")],
    loot: [(id: "goblin", nothing: 80, entries: [(item: "nut", weight: 20)]),
           (id: "chest", rolls: 2, entries: [(item: "nut", weight: 1), (item: "banner", weight: 1),
                                              (item: "plank_birch", weight: 1)])],
    caskets: [
        (id: "chest_small", icon: "chest", every: "1h", coins: ("0.30c", "0.60c"), loot: "chest"),
        (id: "chest_middle", icon: "chest", every: "1h", coins: ("0.30c", "0.60c"), loot: "chest"),
        (id: "chest_big", icon: "chest", every: "1h", coins: ("0.30c", "0.60c"), loot: "chest"),
    ],
    prefixes: [(id: "camp_small", weight: 0), (id: "camp_middle", weight: 0, health: "1.15"),
               (id: "camp_big", weight: 0, health: "1.3")],
    creatures: [
        (id: "fighter", wounds_max: "14", attack: "6", defense: "4", swing: "2s", damage: ("0.5", "2"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "fighter", role: Fighter, teaches: "1.25"),
        (id: "thrower", wounds_max: "10", attack: "6", defense: "4", swing: "2s", damage: ("0.5", "3"),
         kind: Burn, loot: "goblin", respawn: "3s", icon: "thrower", role: Thrower, teaches: "1.25"),
        (id: "chief", wounds_max: "60", attack: "28", defense: "9", swing: "2s", damage: ("1", "4"),
         kind: Slash, loot: "goblin", respawn: "3s", icon: "chief", role: Chief, teaches: "1.25"),
    ],
    tuning: [Hunt((camps: (from: "5",
        grades: [("camp_small", 55, 1), ("camp_middle", 35, 2), ("camp_big", 10, 3)])))],
    text: {
        "item.banner": "Banner", "item.banner.about": "A banner.", "item.nut": "Nut", "item.nut.about": "A nut.",
        "casket.chest_small": "A", "casket.chest_middle": "B", "casket.chest_big": "C",
        "creature.fighter": "Fighter", "creature.thrower": "Thrower", "creature.chief": "Chief",
        "prefix.camp_small": "Small", "prefix.camp_middle": "Middle", "prefix.camp_big": "Big",
    },
)"#;

const ROW: &str = r#"camp: (count: (4, 6), foes: [("fighter", 3), ("thrower", 1)], chief: "chief",
                    chests: ("chest_small", "chest_middle", "chest_big")), icon: "area_wood""#;

fn built(row: &str) -> Result<Arc<Content>, String> {
    let hunt = HUNT.replace(r#"icon: "area_wood""#, row);
    let files = [
        ("tiny.ron", TINY),
        ("hunt.ron", &hunt),
        ("food.ron", FOOD),
        ("camp.ron", CAMP),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let built = Content::build(&files);
    built.map(Arc::new).map_err(|e| format!("{e:?}"))
}

/// A world whose skills are all `level`.
fn at(level: u32, seed: u64) -> Sim {
    let content = built(ROW).unwrap_or_else(|e| panic!("{e}"));
    let mut sim = Sim::new(content, seed);
    sim.world.skills.fill(Pts::points(level));
    sim
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    sink.events
}

fn pass(sim: &mut Sim, steps: u32) -> Vec<Event> {
    run(sim, &Command::Advance { steps })
}

fn creature(sim: &Sim, name: &str) -> CreatureId {
    let id = sim.content.creatures.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

fn engage(sim: &Sim, pick: Option<&str>) -> Command {
    Command::Fight(FightCmd::Engage {
        area: sim.content.areas.names.get("wood").unwrap_or_default(),
        creature: pick.map(|c| creature(sim, c)),
    })
}

fn fell(sim: &Sim) -> Command {
    Command::Start {
        action: sim
            .content
            .actions
            .names
            .get("fell_birch")
            .unwrap_or_default(),
        target: None,
        until: Until::Forever,
    }
}

fn hunting(level: u32, seed: u64, pick: Option<&str>) -> Sim {
    let mut sim = at(level, seed);
    let command = engage(&sim, pick);
    run(&mut sim, &command);
    sim
}

/// Brings the next camp in a step.
fn soon(sim: &mut Sim) -> Vec<Event> {
    sim.world.hunt.camps.next = Countdown::new(1);
    pass(sim, 1)
}

fn camp(sim: &Sim) -> &Camp {
    let camp = sim.world.hunt.camps.camp.as_ref();
    camp.unwrap_or_else(|| panic!("no camp"))
}

fn fight(sim: &Sim) -> &combat::Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("not fighting: {other:?}"),
    }
}

fn of_camps(events: &[Event]) -> Vec<&CampEvent> {
    let camps = events.iter().filter_map(|e| match e {
        Event::Camp(event) => Some(event),
        _ => None,
    });
    camps.collect()
}

fn killed(events: &[Event]) -> Vec<CreatureId> {
    let kills = events.iter().filter_map(|e| match e {
        Event::Combat(CombatEvent::Killed { creature, .. }) => Some(*creature),
        _ => None,
    });
    kills.collect()
}

fn reloaded(sim: &Sim) -> Sim {
    let made = Made::new("test", ContentHash(1));
    let text = save::to_text(sim, &made, &SaveMeta::default());
    let (back, meta, _) =
        save::from_text(sim.content.clone(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(back.world, sim.world, "a save keeps it all");
    assert!(meta.orphans.is_empty());
    back
}

/// Plays on, a second at a time, until `done`; all that happened.
fn until(sim: &mut Sim, done: impl Fn(&Sim) -> bool) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..200_000 {
        if done(sim) {
            return all;
        }
        all.extend(pass(sim, 60));
    }
    panic!("never: {:?}", sim.world.hunt.camps);
}

#[test]
fn a_camp_is_found_by_time_spent_hunting_and_cleared_for_its_chests() {
    let mut sim = hunting(50, 7, Some("hare"));
    // The wait is drawn as the hunt begins, an hour or two for the first.
    pass(&mut sim, 1);
    let next = sim.world.hunt.camps.next;
    assert!((HOUR..=2 * HOUR).contains(&next.length()), "{next:?}");
    // It stands still at other work.
    let work = fell(&sim);
    run(&mut sim, &work);
    pass(&mut sim, HOUR);
    assert_eq!(
        sim.world.hunt.camps.next.remaining(),
        next.length() - next.elapsed()
    );
    let hunt = engage(&sim, Some("hare"));
    run(&mut sim, &hunt);
    pass(&mut sim, next.remaining() - 1);
    assert_eq!(sim.world.hunt.camps.camp, None);
    let events = pass(&mut sim, 1);
    let small = sim.content.prefixes.names.get("camp_small").unwrap();
    let area = fight(&sim).area;
    let found = CampEvent::Found {
        area,
        grade: small,
        replaced: false,
        strong: None,
    };
    assert_eq!(of_camps(&events), [&found], "the first is a small one");
    let foes = camp(&sim).foes.clone();
    assert_eq!(foes.len(), 4);
    for (at, name) in [(0, "fighter"), (1, "thrower"), (3, "chief")] {
        assert_eq!(foes[at], creature(&sim, name));
    }
    // The hare in hand first, then the defenders in their order, by itself.
    let events = until(&mut sim, |sim| sim.world.hunt.camps.camp.is_none());
    let kills = killed(&events);
    let from = kills.iter().position(|c| *c == foes[0]).unwrap();
    assert_eq!(kills[from..from + 4], foes);
    let cleared = CampEvent::Cleared {
        area,
        grade: small,
        chests: 1,
    };
    assert_eq!(of_camps(&events), [&cleared]);
    assert_eq!(camps::chests(&sim).len(), 1);
    // The hunt goes on with what was picked, and the next wait is drawn.
    pass(&mut sim, HOUR / 60);
    let hare = creature(&sim, "hare");
    assert_eq!((fight(&sim).pick, fight(&sim).camp), (Some(hare), false));
    assert!(sim.world.hunt.camps.next.length() >= 3 * HOUR);
    // It teaches Fighting more than a creature of the wood does.
    let teaches = |name| sim.content.creatures.get(creature(&sim, name)).teaches.0;
    assert!(teaches("chief") > teaches("hare"));
}

#[test]
fn the_waits_and_the_strengths_of_ten_thousand_camps() {
    let mut sim = hunting(50, 3, Some("hare"));
    let (mut waits, mut strengths) = (0u64, [0u32; 3]);
    let grades = sim.content.tuning.hunt.camps.grades.clone();
    for n in 1..=10_000 {
        sim.world.hunt.camps.found = n;
        let content = sim.content.clone();
        let mut fresh = Sim::new(content, 3);
        fresh.world.skills = sim.world.skills.clone();
        fresh.world.activity = sim.world.activity.clone();
        fresh.world.hunt.camps.found = n;
        pass(&mut fresh, 1);
        let wait = fresh.world.hunt.camps.next.length();
        assert!((3 * HOUR..=7 * HOUR).contains(&wait));
        waits += u64::from(wait);
        soon(&mut fresh);
        let camp = camp(&fresh);
        let at = grades.iter().position(|g| g.0 == camp.grade).unwrap();
        strengths[at] += 1;
        assert_eq!(camp.foes.len(), [4, 6, 9][at]);
        assert_eq!(camp.chests, [1, 2, 3][at]);
    }
    let average = waits / 10_000 / u64::from(HOUR / 60);
    assert!((295..=305).contains(&average), "{average} minutes");
    for (of, want) in strengths.iter().zip([5_500u32, 3_500, 1_000]) {
        assert!(of.abs_diff(want) < 200, "{strengths:?}");
    }
}

/// Lets the foe kill the character, however often it only drives it back.
fn dies(sim: &mut Sim) {
    while !matches!(sim.world.activity, Activity::Dead { .. }) {
        if fight(sim).foe.is_some() {
            sim.world.body.wounds = Ql(999_999);
        }
        if let Some(camp) = &mut sim.world.hunt.camps.camp {
            camp.beaten = 0;
        }
        if let Activity::Fighting(fight) = &mut sim.world.activity {
            fight.beaten = 0;
        }
        pass(sim, 10);
    }
}

#[test]
fn the_fallen_stay_fallen_through_a_save_a_death_and_other_work() {
    let mut sim = hunting(50, 11, Some("hare"));
    soon(&mut sim);
    until(&mut sim, |sim| camp(sim).fallen == 2);
    assert!(camps::chests(&sim).is_empty(), "no chest before the last");
    let mut sim = reloaded(&sim);
    // A death.
    dies(&mut sim);
    let mut sim = reloaded(&sim);
    assert_eq!(camp(&sim).fallen, 2);
    until(&mut sim, |sim| {
        matches!(sim.world.activity, Activity::Fighting(_))
    });
    assert!(fight(&sim).camp);
    // Other work, and back to the hunt: into the camp again before the next foe.
    let work = fell(&sim);
    run(&mut sim, &work);
    pass(&mut sim, HOUR);
    let hunt = engage(&sim, Some("hare"));
    run(&mut sim, &hunt);
    let fallen = camp(&sim).fallen;
    until(&mut sim, |sim| camp(sim).fallen == fallen + 1);
    assert_eq!(camp(&sim).foes.len(), 4);
    assert_eq!(camp(&sim).beaten, 1);
}

/// Beats the character back once.
fn beaten_back(sim: &mut Sim) -> Vec<Event> {
    let mut all = until(
        sim,
        |sim| matches!(&sim.world.activity, Activity::Fighting(f) if f.foe.is_some()),
    );
    let before = all.len();
    while !all[before..]
        .iter()
        .any(|e| matches!(e, Event::Combat(CombatEvent::Fled)))
    {
        if fight(sim).foe.is_none() {
            all.extend(pass(sim, 60));
            continue;
        }
        sim.world.body.wounds = Ql(700_000);
        all.extend(pass(sim, 1));
    }
    all
}

#[test]
fn a_camp_too_strong_is_given_up_and_the_hunt_is_what_it_was() {
    let mut sim = hunting(50, 5, Some("boar"));
    soon(&mut sim);
    until(&mut sim, |sim| fight(sim).camp);
    let mut events = Vec::new();
    for _ in 0..3 {
        assert!(fight(&sim).camp);
        events.extend(beaten_back(&mut sim));
    }
    let grade = camp(&sim).grade;
    let area = fight(&sim).area;
    assert_eq!(of_camps(&events), [&CampEvent::GivenUp { area, grade }]);
    let settled = |e: &Event| matches!(e, Event::Combat(CombatEvent::Settled { .. }));
    assert!(!events.iter().any(settled), "no defeat of the hunt");
    let boar = creature(&sim, "boar");
    assert_eq!((fight(&sim).pick, fight(&sim).beaten), (Some(boar), 0));
    // Not in again by itself while it is no stronger; a click sends it, with
    // all its tries.
    let events = pass(&mut sim, HOUR);
    assert!(killed(&events).iter().all(|c| *c == boar));
    assert!(camp(&sim).given_up);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    assert_eq!((camp(&sim).given_up, camp(&sim).beaten), (false, 0));
    assert_eq!((fight(&sim).camp, fight(&sim).pick), (true, Some(boar)));
    // Beaten back now and then, a kill between: six times in all end it.
    let foes = camp(&sim).foes.clone();
    if let Some(camp) = &mut sim.world.hunt.camps.camp {
        camp.foes = foes.iter().cycle().take(40).copied().collect();
    }
    for n in 1..=6 {
        beaten_back(&mut sim);
        assert_eq!((camp(&sim).beaten, camp(&sim).given_up), (n, n == 6));
        if n < 6 {
            let fallen = camp(&sim).fallen;
            until(&mut sim, |sim| camp(sim).fallen > fallen);
        }
    }
    assert!(!fight(&sim).camp);
}

/// A camp that beat the character is tried again by itself once it is clearly
/// stronger, and then by better odds each time; one the player left is not.
#[test]
fn a_camp_that_beat_the_character_is_tried_again_when_it_has_grown() {
    let mut sim = hunting(12, 5, Some("hare"));
    soon(&mut sim);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    for _ in 0..3 {
        beaten_back(&mut sim);
    }
    let then = camp(&sim).too_strong;
    assert!(camp(&sim).given_up && then > 0);
    assert_eq!(reloaded(&sim).world, sim.world);
    let cost = |sim: &Sim| {
        let chief = camp(sim).chief().unwrap();
        combat::cost(sim, chief, Some(camp(sim).grade)).unwrap()
    };
    assert_eq!(u64::from(then), cost(&sim));
    // Just as strong, or a little stronger: not yet.
    assert!(!camps::dares(&sim));
    let mut level = 12;
    while !camps::dares(&sim) {
        assert!(cost(&sim) > camps::AGAIN.min(u64::from(then) * 3 / 4));
        level += 1;
        sim.world.skills.fill(Pts::points(level));
    }
    let mut left = sim.clone();
    until(&mut sim, |sim| fight(sim).camp);
    let again = camp(&sim);
    assert_eq!(
        (again.given_up, again.too_strong, again.beaten),
        (false, 0, 0)
    );
    until(&mut sim, |sim| sim.world.hunt.camps.cleared == 1);
    // The player left it: only a click goes back.
    if let Some(camp) = &mut left.world.hunt.camps.camp {
        camp.too_strong = 0;
    }
    left.world.skills.fill(Pts::points(90));
    assert!(!camps::dares(&left));
}

/// What was too strong and is gone since is told of, however the time away was
/// split.
#[test]
fn a_camp_too_strong_and_then_replaced_is_told() {
    let mut sim = hunting(50, 5, Some("hare"));
    soon(&mut sim);
    until(&mut sim, |sim| fight(sim).camp);
    let mut events = Vec::new();
    for _ in 0..3 {
        events.extend(beaten_back(&mut sim));
    }
    let old = (camp(&sim).area, camp(&sim).grade);
    // It stays out, so that the next is found while this one waits.
    run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
    pass(&mut sim, 60);
    let mut later = soon(&mut sim);
    let found = of_camps(&later);
    assert!(matches!(
        found[..],
        [CampEvent::Found { replaced: true, strong, .. }] if *strong == Some(old)
    ));
    let told = |events: &[Event]| {
        let mut told = camps::Told::default();
        for event in of_camps(events) {
            told.note(event);
        }
        told
    };
    let (mut one, two) = (told(&events), told(&later));
    assert_eq!((one.too_strong, one.gone), (Some(old), None));
    one.join(&two);
    events.append(&mut later);
    assert_eq!(one, told(&events));
    assert_eq!((one.too_strong, one.gone), (None, Some(old)));
}

#[test]
fn a_camp_too_hard_waits_until_the_fighter_has_grown() {
    let mut sim = hunting(6, 9, Some("hare"));
    soon(&mut sim);
    let chief = camp(&sim).chief().unwrap();
    let cost = combat::cost(&sim, chief, Some(camp(&sim).grade)).unwrap();
    assert!(cost > camps::DARES, "{cost}");
    let events = pass(&mut sim, HOUR);
    assert!(!killed(&events).contains(&chief) && !fight(&sim).camp);
    assert!(!camps::dares(&sim));
    sim.world.skills.fill(Pts::points(50));
    assert!(camps::dares(&sim));
    until(&mut sim, |sim| sim.world.hunt.camps.cleared == 1);
}

#[test]
fn the_next_camp_takes_the_place_of_one_that_waits() {
    let mut sim = hunting(50, 13, Some("hare"));
    run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
    soon(&mut sim);
    let first = camp(&sim).clone();
    // The switch is off: it waits, and the clock goes on.
    pass(&mut sim, 3 * HOUR - 60);
    assert_eq!(camp(&sim), &first);
    assert!(sim.world.hunt.camps.next.remaining() > 0);
    let events = soon(&mut sim);
    assert!(matches!(
        of_camps(&events)[..],
        [CampEvent::Found { replaced: true, .. }]
    ));
    assert_eq!(sim.world.hunt.camps.found, 2);
    pass(&mut sim, HOUR);
    assert_eq!(camp(&sim).fallen, 0);
    run(&mut sim, &Command::Camp(CampCmd::ByItself(true)));
    until(&mut sim, |sim| fight(sim).camp);
}

#[test]
fn a_great_beast_is_never_left_for_a_camp() {
    let mut sim = at(50, 3);
    let old = creature(&sim, "old_boar");
    sim.world.hunt.uniques.here = Some(Here {
        creature: old,
        area: sim.content.areas.names.get("wood").unwrap_or_default(),
        leaves_at: Steps(u64::from(72 * HOUR)),
    });
    let hunt = engage(&sim, Some("old_boar"));
    run(&mut sim, &hunt);
    soon(&mut sim);
    let events = until(&mut sim, |sim| fight(sim).camp);
    assert_eq!(killed(&events), [old], "the beast first");
}

#[test]
fn leaving_a_camp_leaves_it_until_it_is_asked_for() {
    for leave in [None, Some("hare"), Some("boar")] {
        let mut sim = hunting(50, 17, Some("hare"));
        soon(&mut sim);
        until(&mut sim, |sim| fight(sim).camp && fight(sim).foe.is_some());
        if leave.is_none() {
            run(&mut sim, &Command::Fight(FightCmd::Flee));
            assert!(sim.world.activity.is_idle());
        }
        let hunt = engage(&sim, leave);
        run(&mut sim, &hunt);
        assert!(!fight(&sim).camp && camp(&sim).given_up, "{leave:?}");
        let before = camp(&sim).fallen;
        pass(&mut sim, HOUR);
        assert_eq!(camp(&sim).fallen, before, "{leave:?}");
    }
}

/// A camp the player sends the character to from other work is an errand.
#[test]
fn from_other_work_a_camp_goes_back_to_it() {
    for strong in [false, true] {
        let mut sim = hunting(50, 19, Some("hare"));
        run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
        soon(&mut sim);
        let work = fell(&sim);
        run(&mut sim, &work);
        pass(&mut sim, 600);
        run(&mut sim, &Command::Camp(CampCmd::Clear));
        assert!(fight(&sim).camp);
        let mut away = reloaded(&sim);
        if strong {
            for _ in 0..3 {
                beaten_back(&mut sim);
            }
            assert!(camp(&sim).given_up);
            assert!(sim.world.activity.action().is_some());
            continue;
        }
        let events = pass(&mut sim, 2 * HOUR);
        let birch = sim.content.actions.names.get("fell_birch");
        assert_eq!(sim.world.activity.action(), birch);
        assert_eq!(sim.world.waiting().count(), 0);
        let stopped = |e: &Event| matches!(e, Event::Stopped { .. });
        assert!(!events.iter().any(stopped), "nothing stopped");
        run(&mut away, &Command::Away { seconds: 7_200 });
        let over = run(&mut away, &Command::CatchUp { steps: u32::MAX });
        assert_eq!(away.hash(), sim.hash());
        let Some(Event::AwayOver(report)) = over.last() else {
            panic!("{over:?}");
        };
        assert_eq!((report.hunt.camps.cleared, report.hunt.camps.found), (1, 0));
        assert_eq!(report.caskets.values().sum::<u32>(), 1);
        assert_eq!(report.stopped, None);
        // The work it took the place of is what the report says went on.
        assert_eq!(report.activity_at_start, birch);
    }
}

/// Sent back into the camp during an errand done in the middle of it: with the
/// camp gone, the work it all took the place of goes on.
#[test]
fn a_camp_cleared_during_an_errand_leaves_no_hunt_behind() {
    let mut sim = hunting(50, 19, Some("hare"));
    run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
    soon(&mut sim);
    let work = fell(&sim);
    run(&mut sim, &work);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    let Command::Start { action, target, .. } = work else {
        panic!("no work")
    };
    let errand = Command::Start {
        action,
        target,
        until: Until::Due,
    };
    run(&mut sim, &errand);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    until(&mut sim, |sim| sim.world.hunt.camps.camp.is_none());
    let events = pass(&mut sim, HOUR);
    let Activity::Working(work) = &sim.world.activity else {
        panic!("{:?}, {events:?}", sim.world.activity)
    };
    assert_eq!((work.action, work.until), (action, Until::Forever));
    assert_eq!(sim.world.waiting().count(), 0);
}

#[test]
fn a_death_in_such_a_camp_goes_back_too_and_with_nothing_before_it_the_hunt_goes_on() {
    let mut sim = hunting(50, 19, Some("hare"));
    run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
    soon(&mut sim);
    let mut idle = sim.clone();
    let work = fell(&sim);
    run(&mut sim, &work);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    dies(&mut sim);
    // As if that death was one too many.
    if let Activity::Dead { fight: Some(f), .. } = &mut sim.world.activity {
        f.camp = false;
    }
    let mut sim = reloaded(&sim);
    pass(&mut sim, 5 * HOUR / 60);
    let birch = sim.content.actions.names.get("fell_birch");
    assert_eq!(sim.world.activity.action(), birch);
    // From idle.
    run(&mut idle, &Command::Stop);
    run(&mut idle, &Command::Camp(CampCmd::Clear));
    until(&mut idle, |sim| sim.world.hunt.camps.camp.is_none());
    pass(&mut idle, HOUR);
    assert_eq!((fight(&idle).pick, fight(&idle).camp), (None, false));
}

#[test]
fn work_that_cannot_go_on_after_a_camp_leaves_the_hunt_and_says_why() {
    let mut sim = hunting(50, 19, Some("hare"));
    run(&mut sim, &Command::Camp(CampCmd::ByItself(false)));
    soon(&mut sim);
    let content = std::sync::Arc::clone(&sim.content);
    let log = content.items.names.get("log_birch").unwrap();
    sim.world.grant(&content, log, 50, Ql(200_000));
    let saw = content.actions.names.get("saw_plank_birch").unwrap();
    let work = Command::Start {
        action: saw,
        target: None,
        until: Until::Forever,
    };
    run(&mut sim, &work);
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    // There is no room for planks any more.
    let plank = content.items.names.get("plank_birch").unwrap();
    sim.world.bank.stacks.retain(|key, _| key.item != plank);
    sim.world.bank.slots = sim.world.bank.used(&content);
    let events = until(&mut sim, |sim| sim.world.hunt.camps.camp.is_none());
    let stopped = |e: &Event| matches!(e, Event::Stopped { .. });
    assert!(events.iter().any(stopped), "{:?}", sim.world.activity);
    pass(&mut sim, HOUR);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
}

#[test]
fn chests_are_opened_one_or_all_and_a_full_bank_loses_nothing() {
    let mut sim = hunting(50, 23, Some("hare"));
    let names = ["chest_small", "chest_big"];
    let ids = names.map(|n| sim.content.caskets.names.get(n).unwrap());
    assert_eq!(
        sim.check(&Command::Camp(CampCmd::OpenAll)),
        Err(Refusal::Unknown)
    );
    for id in ids {
        sim.world.veins.caskets.held.insert(id, 3);
    }
    assert!(camps::is_chest(&sim.content, ids[0]));
    let before = sim.world.coins;
    run(&mut sim, &Command::Bank(BankCmd::Open(ids[1])));
    assert!(sim.world.coins > before);
    let slots = sim.world.bank.slots;
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let full = sim.clone();
    assert_eq!(
        sim.check(&Command::Camp(CampCmd::OpenAll)),
        Err(Refusal::BankFull)
    );
    assert_eq!(sim.world, full.world);
    // Room for a few kinds: those are opened, the rest wait.
    sim.world.bank.slots += 2;
    run(&mut sim, &Command::Camp(CampCmd::OpenAll));
    let left: u32 = camps::chests(&sim).iter().map(|(_, n)| n).sum();
    assert!((1..5).contains(&left), "{left}");
    sim.world.bank.slots = slots + 50;
    run(&mut sim, &Command::Camp(CampCmd::OpenAll));
    assert_eq!(camps::chests(&sim), []);
    assert_eq!(sim.world.veins.caskets.opened, 6);
    assert_eq!(sim.world.records.opened, ids.map(|id| (id, 3)).into());
}

#[test]
fn a_camp_says_what_is_wrong_with_it() {
    let small = ROW.replace("(4, 6)", "(2, 6)");
    let error = built(&small).unwrap_err();
    assert!(error.contains("a camp has room for"), "{error}");
    assert!(built(&ROW.replace("(4, 6)", "(6, 4)")).is_err());
}

/// Under the level camps start at none is looked for, and a camp the save no
/// longer has is no camp to be in.
#[test]
fn no_camp_before_its_level_and_none_that_is_gone() {
    let mut sim = hunting(3, 29, Some("hare"));
    pass(&mut sim, 60);
    assert_eq!(sim.world.hunt.camps.next.length(), 0);
    let mut sim = hunting(50, 29, Some("hare"));
    soon(&mut sim);
    until(&mut sim, |sim| fight(sim).camp);
    sim.world.hunt.camps.camp = None;
    pass(&mut sim, HOUR);
    assert!(!fight(&sim).camp);
    assert!(sim.world.hunt.camps.next.length() > 0);
}

/// Something a player does, by `kind`.
fn play(sim: &mut Sim, kind: u8) {
    let command = match kind {
        0 => engage(sim, Some("hare")),
        1 => engage(sim, None),
        2 => fell(sim),
        3 | 4 => Command::Camp(CampCmd::Clear),
        5 => Command::Camp(CampCmd::ByItself(true)),
        6 => Command::Camp(CampCmd::ByItself(false)),
        7 => Command::Fight(FightCmd::Flee),
        8 => Command::Camp(CampCmd::OpenAll),
        9 | 10 => {
            // A camp comes soon.
            if sim.world.hunt.camps.next.length() > 0 {
                sim.world.hunt.camps.next = Countdown::new(400);
            }
            return;
        }
        _ => {
            sim.world.body.wounds = Ql(850_000);
            return;
        }
    };
    let _ = sim.apply_to(&command, &mut VecSink::default());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever is done with camps, a night after it is the same live, away and
    /// split anywhere, and never ends idle without a word.
    #[test]
    fn a_night_with_camps_is_the_same_live_away_and_split(
        seed in any::<u64>(),
        level in 5u32..45,
        plays in proptest::collection::vec((0u8..12, 1u32..40_000), 1..10),
        cut in 1u32..4 * HOUR,
    ) {
        let mut sim = hunting(level, seed, None);
        for (kind, steps) in plays {
            play(&mut sim, kind);
            pass(&mut sim, steps);
        }
        let mut sim = reloaded(&sim);
        if sim.world.activity.is_idle() {
            let hunt = engage(&sim, None);
            run(&mut sim, &hunt);
        }
        sim.world.hunt.camps.next = Countdown::new(30 * 60 * 60);
        let night = 5 * HOUR;
        let (mut split, mut away) = (sim.clone(), sim.clone());
        let events = pass(&mut sim, night);
        pass(&mut split, cut);
        let mut split = reloaded(&split);
        pass(&mut split, night - cut);
        prop_assert_eq!(split.hash(), sim.hash());
        let seconds = Steps(night.into()).0 / Steps::PER_SECOND;
        run(&mut away, &Command::Away { seconds });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 1 + cut / 3 });
        }
        prop_assert_eq!(away.hash(), sim.hash());
        if sim.world.activity.is_idle() {
            let said = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
            prop_assert!(said, "idle without a word");
            prop_assert_eq!(sim.world.waiting().count(), 0);
        }
    }
}

/// Whether the character goes into a camp by itself goes by the wounds it steps back at.
#[test]
fn a_camp_is_dared_by_the_line_chosen() {
    let mut sim = hunting(6, 9, Some("hare"));
    soon(&mut sim);
    let mut costs = combat::LINES.map(|line| {
        let chosen = Command::Fight(FightCmd::StepBack(line));
        assert!(sim.apply(&chosen).is_ok());
        let chief = camp(&sim).chief().unwrap();
        let cost = combat::cost(&sim, chief, Some(camp(&sim).grade)).unwrap();
        assert_eq!(camps::dares(&sim), cost <= camps::DARES, "{line}: {cost}");
        cost
    });
    costs.reverse();
    assert!(costs.is_sorted() && costs[0] < costs[2], "{costs:?}");
}
