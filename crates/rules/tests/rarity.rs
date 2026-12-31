//! Lucky moments (ticket 0232, `docs/design/quality.md` §7): when they come,
//! what the lucky job gives, and what never takes a rare thing.

use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::body::BodyCmd;
use rules::combat::FightCmd;
use rules::content::{Content, ContentFile, fixtures};
use rules::rarity::{self, How};
use rules::state::{Activity, Instance, Rarity, StackKey, Until};
use rules::{
    ActionId, AreaId, Chance, Command, Event, InstanceId, ItemId, Pts, Ql, Refusal, Sim, Steps,
    VecSink,
};
use shuyi_core::TurnRules;

/// An hour, in steps.
const HOUR: u32 = 60 * 3_600;

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn start(sim: &mut Sim, name: &str, target: Option<InstanceId>, until: Until) {
    let action = action(sim, name);
    let start = Command::Start {
        action,
        target,
        until,
    };
    if let Err(why) = sim.apply(&start) {
        panic!("{name}: {why:?}");
    }
}

/// Every skill at `level`.
fn skilled(mut sim: Sim, level: u32) -> Sim {
    for points in &mut sim.world.skills {
        *points = Pts::points(level);
    }
    sim
}

/// The job under way is the lucky one; plays `n` steps.
fn lucky(sim: &mut Sim, n: u32) -> Vec<Event> {
    sim.world.rarity.lucky = true;
    sim.apply(&Command::Advance { steps: n })
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// What came out rare or better.
fn finds(events: &[Event]) -> Vec<(Rarity, ItemId, Option<InstanceId>, How)> {
    let found = events.iter().filter_map(|e| match e {
        Event::Rarity {
            tier,
            item,
            instance,
            how,
        } => Some((*tier, *item, *instance, *how)),
        _ => None,
    });
    found.collect()
}

fn lost(events: &[Event]) -> usize {
    let lost = events.iter();
    lost.filter(|e| matches!(e, Event::LuckLost { .. })).count()
}

/// The units of rare stacks and rare instances of `item`.
fn rare_units(sim: &Sim, item: ItemId) -> u64 {
    let bank = &sim.world.bank;
    let all: u64 = bank.stacks_of(item).map(|(_, s)| s.count).sum();
    all + bank.instances.values().filter(|i| i.item == item).count() as u64 - bank.plain(item)
}

/// Tries worlds until `play` says one did it.
fn some_world<T>(content: &Arc<Content>, play: impl Fn(Sim) -> Option<T>) -> T {
    let mut worlds = (0..400).map(|seed| Sim::new(content.clone(), seed));
    match worlds.find_map(play) {
        Some(found) => found,
        None => panic!("no world of 400 did it"),
    }
}

/// The tiny content with Attunement's bonus on reason.
fn attuned() -> Arc<Content> {
    let text = fixtures::TINY.replace(
        r#"(id: "reason", group: "wits", start: "10", base: "10")"#,
        r#"(id: "reason", group: "wits", start: "10", base: "10",
            per_point: [(target: RarityGap, op: Pct("-0.37%"))])"#,
    );
    assert_ne!(text, fixtures::TINY);
    let file = ContentFile {
        path: "tiny.ron",
        text: &text,
    };
    Arc::new(Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}")))
}

/// The mean of the first wait drawn over 2,000 worlds, in steps, and the
/// shortest and longest.
fn waits(content: &Arc<Content>, points: u32, found: bool) -> (u64, u32, u32) {
    let all: Vec<u32> = (0..2_000)
        .map(|seed| {
            let mut sim = Sim::new(content.clone(), seed);
            let (reason, _) = content
                .chars
                .find("reason")
                .unwrap_or_else(|| panic!("nothing there"));
            sim.world.chars[usize::from(reason.0)] = Pts::points(points);
            if found {
                sim.world.finds.insert(ItemId(0), [1, 0, 0]);
            }
            start(&mut sim, "fell_birch", None, Until::Forever);
            sim.apply(&Command::Advance { steps: 1 })
                .unwrap_or_else(|e| panic!("{e:?}"));
            sim.world.rarity.next.length()
        })
        .collect();
    let sum: u64 = all.iter().map(|n| u64::from(*n)).sum();
    (
        sum / 2_000,
        *all.iter().min().unwrap_or_else(|| panic!("nothing there")),
        *all.iter().max().unwrap_or_else(|| panic!("nothing there")),
    )
}

#[test]
fn waits_are_three_to_nine_hours_and_shorter_before_the_first_find() {
    let content = attuned();
    let near = |mean: u64, hours_milli: u64| {
        let want = u64::from(HOUR) * hours_milli / 1_000;
        assert!(mean.abs_diff(want) * 50 <= want, "{mean} for {want}");
    };
    let (mean, least, most) = waits(&content, 10, true);
    near(mean, 6_000);
    assert!(least >= 3 * HOUR && most <= 9 * HOUR);
    let (mean, least, most) = waits(&content, 10, false);
    near(mean, 2_000);
    assert!(least >= HOUR && most <= 3 * HOUR);
    // Attunement 100: a third shorter.
    let (mean, ..) = waits(&content, 100, true);
    near(mean, 4_002);
    let mut sim = Sim::new(content, 1);
    assert_eq!(rarity::average_wait(&sim), Steps(6 * u64::from(HOUR)));
    sim.world.chars[1] = Pts::points(25);
    // 5 h 40 min.
    assert_eq!(rarity::average_wait(&sim).0 / 3_600, 340);
}

#[test]
fn half_a_day_of_steady_work_always_has_a_moment() {
    for seed in 0..40 {
        let mut sim = skilled(Sim::new(fixtures::tiny(), seed), 30);
        sim.world.finds.insert(ItemId(0), [1, 0, 0]);
        start(&mut sim, "fell_birch", None, Until::Forever);
        let mut seen = 0;
        for _ in 0..12 {
            let mut all = VecSink::new(0);
            sim.apply_to(&Command::Advance { steps: HOUR }, &mut all)
                .unwrap();
            let events = all.events;
            seen += finds(&events).len() + lost(&events);
        }
        assert!((1..=4).contains(&seen), "{seed}: {seen}");
    }
}

#[test]
fn the_clock_runs_only_in_work_that_can_give_something_and_in_fights() {
    let mut sim = Sim::new(fixtures::with_upgrade(), 3);
    let fresh = sim.world.rarity.clone();
    sim.apply(&Command::Advance { steps: HOUR }).unwrap();
    assert_eq!(sim.world.rarity, fresh, "idle");
    start(&mut sim, "fell_birch", None, Until::Forever);
    sim.apply(&Command::Advance { steps: 100 }).unwrap();
    let left = |sim: &Sim| sim.world.rarity.next.remaining();
    let was = left(&sim);
    // One step draws the wait.
    assert_eq!(sim.world.rarity.next.length() - was, 99);
    sim.apply(&Command::Stop).unwrap();
    sim.apply(&Command::Advance { steps: 500 }).unwrap();
    assert_eq!(left(&sim), was, "stopped");
    // Bringing a worn saw back to its best.
    let plank = item(&sim, "plank_birch");
    sim.world.bank.put(plank, Rarity::Common, 20, Ql(300_000));
    let saw = item(&sim, "saw");
    let bank = &mut sim.world.bank;
    let (id, _) = bank.instances.of(saw).next().unwrap();
    let id = sim.world.own(id);
    let held = sim.world.bank.instances.get_mut(&id).unwrap();
    held.ql = Ql(50_000);
    start(
        &mut sim,
        "improve_wood",
        Some(id),
        Until::QlAtLeast(Ql(200_000)),
    );
    sim.apply(&Command::Advance { steps: 300 }).unwrap();
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    assert_eq!(left(&sim), was, "restoring");
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    sim.apply(&engage).unwrap();
    sim.apply(&Command::Advance { steps: 60 }).unwrap();
    assert_eq!(left(&sim), was - 60, "fighting");
    sim.world.activity = Activity::Dead {
        timer: shuyi_core::timer::Countdown::new(500),
        fight: None,
    };
    sim.apply(&Command::Advance { steps: 60 }).unwrap();
    assert_eq!(left(&sim), was - 60, "dead");
}

#[test]
fn an_action_that_opts_out_gives_nothing_and_stops_the_clock() {
    let text = fixtures::TINY.replace("rarity: true", "rarity: false");
    let file = ContentFile {
        path: "tiny.ron",
        text: &text,
    };
    let content = Arc::new(Content::build(&[file]).unwrap());
    let mut sim = Sim::new(content, 3);
    start(&mut sim, "fell_birch", None, Until::Forever);
    sim.apply(&Command::Advance { steps: 900 }).unwrap();
    assert_eq!(sim.world.rarity, rarity::RarityClock::default());
    // Everything else can, said or not.
    let saw = sim.content.actions.get(action(&sim, "saw_plank_birch"));
    assert!(rarity::gives_rare(saw));
}

#[test]
fn a_lucky_job_that_works_gives_one_rare_thing_of_the_best_quality() {
    let mut sim = skilled(Sim::new(fixtures::tiny(), 5), 90);
    let (log, plank) = (item(&sim, "log_birch"), item(&sim, "plank_birch"));
    sim.world.bank.put(log, Rarity::Common, 1, Ql(300_000));
    start(&mut sim, "saw_plank_birch", None, Until::Count(1));
    let top = sim
        .plan(action(&sim, "saw_plank_birch"), None)
        .unwrap()
        .ql
        .1;
    let events = lucky(&mut sim, 600);
    let [(tier, got, None, How::Luck)] = finds(&events)[..] else {
        panic!("{events:?}");
    };
    assert_eq!(got, plank);
    let key = StackKey {
        rarity: tier,
        ..StackKey::common(plank)
    };
    let stack = sim.world.bank.stack(key).unwrap();
    assert_eq!((stack.count, stack.ql()), (1, top));
    assert_eq!(sim.world.bank.plain(plank), 3, "the other three are plain");
    assert_eq!(sim.world.finds[&plank].iter().sum::<u32>(), 1);
    assert!(!sim.world.rarity.lucky);
    assert_eq!(lost(&events), 0);
}

#[test]
fn a_failed_job_loses_the_moment() {
    let events = some_world(&fixtures::tiny(), |mut sim| {
        start(&mut sim, "fell_birch", None, Until::Count(1));
        let events = lucky(&mut sim, 600);
        let failed = events
            .iter()
            .any(|e| matches!(e, Event::Completed { success: false, .. }));
        assert!(!sim.world.rarity.lucky);
        assert_eq!(finds(&events).len() + lost(&events), 1);
        assert_eq!(lost(&events) == 1, failed);
        failed.then_some(events)
    });
    assert_eq!(finds(&events), []);
}

#[test]
fn stopping_or_starting_something_else_loses_it_too() {
    for command in [
        Command::Stop,
        Command::Fight(FightCmd::Engage {
            area: AreaId(0),
            creature: None,
        }),
    ] {
        let mut sim = Sim::new(fixtures::tiny(), 5);
        start(&mut sim, "fell_birch", None, Until::Forever);
        sim.world.rarity.lucky = true;
        sim.apply(&command).unwrap();
        assert!(!sim.world.rarity.lucky, "{command:?}");
    }
    let mut sim = Sim::new(fixtures::tiny(), 5);
    start(&mut sim, "fell_birch", None, Until::Forever);
    sim.world.rarity.lucky = true;
    start(&mut sim, "fell_birch", None, Until::Forever);
    assert!(!sim.world.rarity.lucky);
}

#[test]
fn a_full_bank_still_takes_a_find_and_work_goes_on() {
    let mut sim = skilled(Sim::new(fixtures::tiny(), 5), 90);
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 1, Ql(300_000));
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    start(&mut sim, "fell_birch", None, Until::Forever);
    let mut found = Vec::new();
    while found.is_empty() {
        found = finds(&lucky(&mut sim, 60));
    }
    let rare = |key: &rules::state::StackKey| !key.is_plain();
    assert!(sim.world.bank.stacks.keys().any(rare));
    assert_eq!(sim.world.bank.used(&sim.content), sim.world.bank.slots);
    assert!(matches!(sim.world.activity, Activity::Working(_)));
}

#[test]
fn work_that_finds_gives_its_dearest_find() {
    let mut sim = Sim::new(fixtures::with_finds(), 5);
    let gem = item(&sim, "gem");
    // A nut dug up and a gem found beside it, worth ninety times as much.
    start(&mut sim, "dig", None, Until::Count(1));
    let events = lucky(&mut sim, 600);
    assert_eq!(finds(&events)[0].1, gem);
    assert_eq!(sim.world.bank.plain(gem), 0);
    // A walk only finds.
    start(&mut sim, "walk", None, Until::Count(1));
    assert_eq!(finds(&lucky(&mut sim, 600)).len(), 1);
}

#[test]
fn a_kill_gives_its_dearest_drop_or_loses_the_moment() {
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    let kill = |mut sim: Sim, want: bool| {
        sim = skilled(sim, 60);
        sim.apply(&engage).unwrap();
        sim.world.rarity.lucky = true;
        while sim.world.stats.kills == 0 {
            let events = sim.apply(&Command::Advance { steps: 30 }).unwrap();
            if sim.world.stats.kills == 1 {
                let found = finds(&events);
                assert_eq!(found.len() + lost(&events), 1, "{events:?}");
                assert!(!sim.world.rarity.lucky);
                return (found.is_empty() != want).then_some(());
            }
        }
        None
    };
    some_world(&fixtures::tiny(), |sim| kill(sim, true));
    some_world(&fixtures::tiny(), |sim| kill(sim, false));
}

/// A world upgrading its saw, the step under way lucky; plays that step.
fn upgraded(mut sim: Sim, was: Rarity) -> (Sim, InstanceId, Vec<Event>) {
    sim = skilled(sim, 60);
    let (log, saw) = (item(&sim, "log_birch"), item(&sim, "saw"));
    sim.world.bank.put(log, Rarity::Common, 50, Ql(500_000));
    let id = sim.world.new_instance();
    let held = Instance {
        rarity: was,
        ..Instance::new(saw, Ql(300_000))
    };
    sim.world.bank.instances.insert(id, held);
    start(&mut sim, "improve_wood", Some(id), Until::Forever);
    let steps = match &sim.world.activity {
        Activity::Working(work) => work.timer.remaining(),
        other => panic!("{other:?}"),
    };
    let events = lucky(&mut sim, steps);
    (sim, id, events)
}

#[test]
fn a_lucky_upgrade_step_makes_the_thing_rare() {
    let content = fixtures::with_upgrade();
    let (sim, id) = some_world(&content, |sim| {
        let (sim, id, events) = upgraded(sim, Rarity::Common);
        let held = &sim.world.bank.instances[&id];
        assert_eq!(held.rarity == Rarity::Common, lost(&events) == 1);
        (held.rarity != Rarity::Common).then_some((sim, id))
    });
    let held = &sim.world.bank.instances[&id];
    assert_eq!(held.ql, Ql(300_000), "a step changes no quality by itself");
    assert_eq!(sim.world.finds[&held.item].iter().sum::<u32>(), 1);
}

#[test]
fn a_thing_as_rare_already_gains_quality() {
    let content = fixtures::with_upgrade();
    let (sim, id, events) = some_world(&content, |sim| {
        let (sim, id, events) = upgraded(sim, Rarity::Fantastic);
        (lost(&events) == 0).then_some((sim, id, events))
    });
    let held = &sim.world.bank.instances[&id];
    assert_eq!((held.ql, held.best), (Ql(320_000), Ql(320_000)));
    assert_eq!(held.rarity, Rarity::Fantastic);
    assert_eq!(finds(&events)[0].3, How::Again);
    assert!(sim.world.finds.is_empty(), "nothing new was found");
}

#[test]
fn hard_and_easy_work_give_the_same_masterworks_an_hour() {
    let content = fixtures::tiny();
    let draws = 1u32 << 16;
    let of = |chance: u32, least: Rarity| {
        let hits = (0..draws).filter(|n| {
            let x = n * (u32::MAX / draws);
            rarity::tier(&content, Chance(chance), x) >= least
        });
        // Of a thousand million lucky jobs, those that work and are so.
        hits.count() as u64 * u64::from(chance) / u64::from(draws)
    };
    for chance in [250_000_000, 300_000_000, 600_000_000, 980_000_000] {
        let (masterwork, fabled) = (of(chance, Rarity::Supreme), of(chance, Rarity::Fantastic));
        assert!(
            masterwork.abs_diff(33_750_000) < 340_000,
            "{chance}: {masterwork}"
        );
        assert!(fabled.abs_diff(2_500_000) < 60_000, "{chance}: {fabled}");
    }
    // Below a quarter nothing gets better.
    assert_eq!(
        rarity::tier(&content, Chance(10_000_000), u32::MAX / 100 + 1),
        rarity::tier(&content, Chance(250_000_000), u32::MAX / 100 + 1)
    );
    assert_eq!(rarity::tier(&content, Chance::ONE, 0), Rarity::Fantastic);
    assert_eq!(rarity::tier(&content, Chance::ONE, u32::MAX), Rarity::Rare);
}

#[test]
fn nothing_takes_a_rare_thing_by_itself() {
    let mut sim = skilled(Sim::new(fixtures::with_food(), 5), 90);
    let (log, stew) = (item(&sim, "log_birch"), item(&sim, "stew"));
    let key = sim.world.bank.put(log, Rarity::Rare, 5, Ql(900_000));
    sim.world.bank.put(stew, Rarity::Rare, 5, Ql(900_000));
    let saw = Command::Start {
        action: action(&sim, "saw_plank_birch"),
        target: None,
        until: Until::Forever,
    };
    assert_eq!(sim.apply(&saw), Err(Refusal::NoInputs(log)));
    sim.world.bank.put(log, Rarity::Common, 3, Ql(100_000));
    let eats = Command::Body(BodyCmd::AutoEat {
        item: stew,
        on: true,
    });
    sim.apply(&eats).unwrap();
    sim.apply(&saw).unwrap();
    sim.apply(&Command::Advance { steps: 9_000 }).unwrap();
    assert_eq!(sim.world.activity, Activity::Idle, "out of plain logs");
    assert_eq!(sim.world.bank.count(key), 5);
    assert_eq!(rare_units(&sim, stew), 5);
    assert!(sim.world.body.meal.is_none());
    // Nor does a sweep of cheap things; it sells when asked for by itself. The sweep has a
    // hatchet to sell, beside the one in use.
    let (hatchet, content) = (item(&sim, "hatchet"), sim.content.clone());
    sim.world.grant(&content, hatchet, 2, Ql(900_000));
    let below = BankCmd::SellBelow {
        item: None,
        below: Ql::MAX,
    };
    sim.apply(&Command::Bank(below)).unwrap();
    assert_eq!((rare_units(&sim, log), rare_units(&sim, stew)), (5, 5));
}

#[test]
fn a_rare_part_is_no_part_until_the_player_says_so() {
    let mut sim = skilled(Sim::new(fixtures::with_parts(), 5), 90);
    let (blade, plank) = (item(&sim, "saw_blade"), item(&sim, "plank_birch"));
    sim.world.bank.put(plank, Rarity::Common, 9, Ql(300_000));
    let id = sim.world.new_instance();
    let held = Instance {
        rarity: Rarity::Supreme,
        ..Instance::new(blade, Ql(500_000))
    };
    sim.world.bank.instances.insert(id, held);
    let fit = sim.plan(action(&sim, "fit_saw"), None).unwrap();
    assert_eq!(fit.missing, [Refusal::NoInputs(blade)]);
}
