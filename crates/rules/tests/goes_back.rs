//! What ends by itself goes back to the last gathering (ticket 0741): one rule
//! for every ending, live and away. The game's own content has the same test over
//! every piece of work (`crates/game/tests/ends.rs`).

use std::sync::Arc;

use rules::away::AwayReport;
use rules::combat::FightCmd;
use rules::content::fixtures::{FINDS, TINY, with_finds};
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::state::{Activity, Until};
use rules::units::{Pts, Ql};
use rules::work::ends::ends;
use rules::work::then;
use rules::{ActionId, AreaId, Command, Event, Sim, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

fn action(sim: &Sim, name: &str) -> ActionId {
    let action = sim.content.actions.names.get(name);
    action.unwrap_or_else(|| panic!("no {name}"))
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    sim.apply(command)
        .unwrap_or_else(|e| panic!("{command:?}: {e:?}"))
}

fn start(sim: &mut Sim, name: &str, until: Until) -> Vec<Event> {
    let action = action(sim, name);
    let start = Command::Start {
        action,
        target: None,
        until,
    };
    run(sim, &start)
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    run(
        sim,
        &Command::Advance {
            steps: seconds * 60,
        },
    )
}

fn give(sim: &mut Sim, item: &str, n: u32) {
    let content = sim.content.clone();
    let id = content.items.names.get(item);
    let id = id.unwrap_or_else(|| panic!("no {item}"));
    sim.world.grant(&content, id, n, Ql(30 * Ql::SCALE));
}

/// The action being worked, or what else the character does.
fn doing(sim: &Sim) -> &str {
    match &sim.world.activity {
        Activity::Working(work) => sim.content.actions.names.name(work.action),
        Activity::Fighting(_) => "a fight",
        Activity::Dead { .. } => "death",
        Activity::Idle => "nothing",
    }
}

/// The name of what the character goes on with after what it does.
fn next(sim: &Sim) -> Option<&str> {
    let next = then(sim, None)?.action()?;
    Some(sim.content.actions.names.name(next))
}

/// A sim with `logs` to saw and `bait` to cast, that walked for a while.
fn walker(logs: u32, bait: u32) -> Sim {
    walker_in(with_finds(), logs, bait)
}

fn walker_in(content: Arc<Content>, logs: u32, bait: u32) -> Sim {
    let mut sim = Sim::new(content, 3);
    for skill in &mut sim.world.skills {
        *skill = Pts::points(60);
    }
    for (item, n) in [("log_birch", logs), ("log_oak", logs), ("gem", bait)] {
        if n > 0 {
            give(&mut sim, item, n);
        }
    }
    start(&mut sim, "walk", Until::Forever);
    pass(&mut sim, 10);
    sim
}

/// The same time away, and its report.
fn away(sim: &mut Sim, seconds: u32) -> AwayReport {
    let gone = Command::Away {
        seconds: seconds.into(),
    };
    run(sim, &gone);
    let steps = seconds * 60;
    let mut over = run(sim, &Command::CatchUp { steps });
    match over.pop() {
        Some(Event::AwayOver(report)) => *report,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_runs_out_and_what_is_done_go_back_live_and_away() {
    for until in [Until::Forever, Until::Count(3), Until::Due] {
        let mut sim = walker(5, 0);
        start(&mut sim, "saw_plank_birch", until);
        assert_eq!(next(&sim), Some("walk"));
        let mut gone = sim.clone();
        let events = pass(&mut sim, 600);
        assert_eq!(doing(&sim), "walk", "{until:?}");
        let to = action(&sim, "walk");
        // Make 1 went back to it by itself, as ever.
        let says = events.contains(&Event::WentBack { to });
        assert_eq!(says, until != Until::Due, "{until:?}");
        assert_eq!(next(&sim), None, "walking has no end");
        let report = away(&mut gone, 600);
        gone.world.away = None;
        assert_eq!(gone.world.activity, sim.world.activity, "{until:?}");
        assert_eq!(gone.world.bank, sim.world.bank, "{until:?}");
        assert_eq!(report.stopped, None);
        assert_eq!(report.went_back.len(), usize::from(says));
        if let Some(back) = report.went_back.first() {
            assert_eq!(back.to, to);
            assert_eq!(back.why == StopReason::UntilMet, until != Until::Forever);
            assert!(back.at.0 > 0 && back.at < report.credited);
        }
    }
}

#[test]
fn it_never_goes_back_to_what_uses_things_up() {
    // This cast can't be without bait, so it is no gathering: the walk before it goes on.
    let mut sim = walker(5, 40);
    assert!(!sim.content.actions.get(action(&sim, "cast")).gathers());
    start(&mut sim, "cast", Until::Forever);
    pass(&mut sim, 10);
    start(&mut sim, "saw_plank_birch", Until::Forever);
    pass(&mut sim, 600);
    assert_eq!(doing(&sim), "walk");
    // With no gathering before it, the character stops.
    let mut sim = walker(5, 40);
    sim.world.gathering = None;
    sim.world.activity = Activity::Idle;
    start(&mut sim, "cast", Until::Forever);
    start(&mut sim, "saw_plank_birch", Until::Forever);
    assert_eq!(next(&sim), None);
    pass(&mut sim, 600);
    assert_eq!(doing(&sim), "nothing");
}

/// A walker in content where bait only speeds a cast up, which brings none itself.
fn caster(logs: u32, bait: u32) -> Sim {
    let needs = r#"count: 1)], extra: "walk""#;
    let with = r#"count: 1)], without: "2", outputs: [(item: "log_birch")]"#;
    let helps = FINDS.replace(needs, with);
    assert_ne!(helps, FINDS);
    let files = [("tiny.ron", TINY), ("finds.ron", &*helps)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Content::build(&files).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = walker_in(Arc::new(content), logs, bait);
    // Oak is sawn by who can fell it.
    let felling = sim.content.skills.names.get("woodcutting");
    let felling = felling.unwrap_or_else(|| panic!("no woodcutting"));
    sim.world.skills[usize::from(felling.0)] = Pts::points(10);
    sim
}

/// What is held of the bait it was given.
fn bait(sim: &Sim) -> u64 {
    let gem = sim.content.items.names.get("gem");
    let own = sim.world.bank.stacks.iter();
    own.filter(|(key, _)| Some(key.item) == gem)
        .map(|(_, stack)| stack.count)
        .sum()
}

/// Whether the character casts, and uses no bait for it.
fn casts_without(sim: &Sim) -> bool {
    sim.world.activity.goes_without(action(sim, "cast"))
}

#[test]
fn without_what_only_speeds_it_up_gathering_goes_on_slower() {
    let mut sim = caster(0, 3);
    // What the walk found is bait too.
    sim.world.bank.stacks.clear();
    give(&mut sim, "gem", 3);
    let cast = action(&sim, "cast");
    let with = sim.plan(cast, None).unwrap();
    assert!(!with.without && with.takes.len() == 1);
    let mut none = sim.clone();
    none.world.bank.stacks.clear();
    let less = none.plan(cast, None).unwrap();
    assert!(less.without && less.takes.is_empty() && less.missing.is_empty());
    assert_eq!(less.steps, 2 * with.steps);
    assert_eq!(less.chance, with.chance);
    assert_eq!(less.made_per_hour_milli, with.made_per_hour_milli / 2);
    // It teaches by the hour, as a slower tool does.
    let apart = less.gain_per_hour.0.abs_diff(with.gain_per_hour.0);
    assert!(apart * 100 <= with.gain_per_hour.0, "{less:?}");

    let told = ends(&sim, (cast, None, Until::Forever), &[]).unwrap();
    assert!(told.goes_on && told.attempts == 3, "{told:?}");
    start(&mut sim, "cast", Until::Forever);
    let mut gone = sim.clone();
    let events = pass(&mut sim, 600);
    assert!(casts_without(&sim), "{}", bait(&sim));
    let ended = |e: &Event| matches!(e, Event::Stopped { .. } | Event::WentBack { .. });
    assert_eq!(events.iter().find(|e| ended(e)), None);
    // Told once, as it runs out; and in the report of a time away.
    let gem = sim.content.items.find("gem").unwrap().0;
    let out = |events: &[Event]| {
        let out = events.iter().filter_map(|e| match e {
            Event::WentWithout { item, why } => Some((*item, why.clone())),
            _ => None,
        });
        out.collect::<Vec<_>>()
    };
    let bait_tag = sim.content.tags.get("bait").unwrap();
    assert_eq!(out(&events), [(gem, StopReason::OutOfAny(bait_tag))]);
    let report = away(&mut gone, 600);
    gone.world.away = None;
    assert_eq!(gone.world.activity, sim.world.activity);
    assert_eq!(gone.world.bank, sim.world.bank);
    assert!(report.stopped.is_none() && report.went_back.is_empty());
    assert!(report.ran_out.get(&gem).is_some_and(|at| at.0 > 0));
    assert_eq!(out(&pass(&mut none, 60)), []);
    // What it has now is left alone until the player begins it anew.
    give(&mut sim, "gem", 5);
    let held = bait(&sim);
    pass(&mut sim, 60);
    assert_eq!(bait(&sim), held);
    let mut back = loaded(&sim, |text| text);
    assert_eq!(back.world.activity, sim.world.activity);
    pass(&mut back, 60);
    assert_eq!(bait(&back), held);
    start(&mut sim, "cast", Until::Forever);
    assert!(!casts_without(&sim));
}

#[test]
fn going_back_by_itself_uses_no_bait() {
    let mut sim = caster(5, 400);
    start(&mut sim, "cast", Until::Forever);
    pass(&mut sim, 10);
    // An errand meanwhile goes back to the player's own work, with its bait.
    start(&mut sim, "saw_plank_oak", Until::Due);
    pass(&mut sim, 600);
    assert!(doing(&sim) == "cast" && !casts_without(&sim));
    // Another work that ends goes back to it as gathering, which uses nothing up.
    start(&mut sim, "saw_plank_birch", Until::Forever);
    assert_eq!(next(&sim), Some("cast"));
    let held = bait(&sim);
    let mut gone = sim.clone();
    pass(&mut sim, 600);
    assert!(casts_without(&sim) && bait(&sim) == held);
    away(&mut gone, 600);
    gone.world.away = None;
    assert_eq!(gone.world.activity, sim.world.activity);
    // And after an errand still.
    give(&mut sim, "log_oak", 1);
    start(&mut sim, "saw_plank_oak", Until::Due);
    pass(&mut sim, 600);
    assert!(casts_without(&sim) && bait(&sim) == held);
}

#[test]
fn the_last_gathering_is_the_one() {
    let mut sim = walker(9, 0);
    start(&mut sim, "dig", Until::Forever);
    start(&mut sim, "saw_plank_birch", Until::Count(2));
    pass(&mut sim, 200);
    assert_eq!(doing(&sim), "dig");
    // So many asked for: then the gathering before it, not the same again.
    start(&mut sim, "fell_birch", Until::Count(2));
    assert_eq!(next(&sim), Some("dig"));
    pass(&mut sim, 200);
    assert_eq!(doing(&sim), "dig");
    // Make 1 of a craft goes back to the craft, and that to the gathering.
    start(&mut sim, "saw_plank_birch", Until::Forever);
    start(&mut sim, "saw_plank_oak", Until::Due);
    assert_eq!(next(&sim), Some("saw_plank_birch"));
    pass(&mut sim, 600);
    assert_eq!(doing(&sim), "dig");
}

#[test]
fn a_stop_stops_and_the_next_work_still_goes_back() {
    let mut sim = walker(5, 0);
    start(&mut sim, "saw_plank_birch", Until::Forever);
    run(&mut sim, &Command::Stop);
    pass(&mut sim, 60);
    assert_eq!(doing(&sim), "nothing");
    start(&mut sim, "saw_plank_birch", Until::Count(1));
    pass(&mut sim, 60);
    assert_eq!(doing(&sim), "walk");
}

#[test]
fn with_no_room_for_it_the_gathering_goes_on() {
    let mut sim = walker(5, 0);
    start(&mut sim, "saw_plank_birch", Until::Count(1));
    for item in ["berry", "nut"] {
        let id = sim.content.items.names.get(item);
        sim.world.bank.stacks.retain(|key, _| Some(key.item) != id);
    }
    give(&mut sim, "plank_birch", 1);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    assert_eq!(next(&sim), Some("walk"));
    let events = pass(&mut sim, 60);
    assert_eq!(doing(&sim), "walk");
    let stops = events.iter().filter(|e| matches!(e, Event::Stopped { .. }));
    assert_eq!(stops.count(), 1, "{events:?}");
    assert_ne!(sim.world.bank.hold, []);
}

/// Takes the character's axes, without which it fells nothing.
fn no_axe(sim: &mut Sim) {
    let axe = sim.content.items.names.get("hatchet");
    let axes = sim.world.bank.instances.iter();
    let axes: Vec<_> = axes.filter(|(_, i)| Some(i.item) == axe).collect();
    let axes: Vec<_> = axes.into_iter().map(|(id, _)| *id).collect();
    assert_ne!(axes, []);
    for id in axes {
        sim.world.bank.instances.remove(&id);
    }
}

/// A character whose axe is gone while it fells birches: with `before`, after that
/// gathering, which needs one too.
fn felled_out(before: Option<&str>, until: Until) -> Sim {
    let mut sim = Sim::new(with_finds(), 3);
    for skill in &mut sim.world.skills {
        *skill = Pts::points(60);
    }
    if let Some(before) = before {
        start(&mut sim, before, Until::Forever);
        pass(&mut sim, 1);
    }
    start(&mut sim, "fell_birch", until);
    give(&mut sim, "log_oak", 5);
    no_axe(&mut sim);
    sim
}

/// The stops told of in `events`.
fn stops(events: &[Event]) -> usize {
    let stops = events.iter().filter(|e| matches!(e, Event::Stopped { .. }));
    stops.count()
}

#[test]
fn gathering_that_stopped_by_itself_is_gone_back_to() {
    let all = [None, Some("fell_oak")].map(|before| (before, Until::Forever));
    for (before, until) in all.into_iter().chain([(None, Until::Count(99))]) {
        for gone in [false, true] {
            let mut sim = felled_out(before, until);
            if gone {
                away(&mut sim, 600);
                sim.world.away = None;
            } else {
                pass(&mut sim, 600);
            }
            assert_eq!(doing(&sim), "nothing", "{before:?}");
            // Saved and opened again, with an axe, the logs are sawn up.
            let mut sim = loaded(&sim, |text| text);
            give(&mut sim, "hatchet", 1);
            start(&mut sim, "saw_plank_oak", Until::Forever);
            assert_eq!(next(&sim), Some("fell_birch"), "{before:?}");
            if gone {
                away(&mut sim, 600);
            } else {
                pass(&mut sim, 600);
            }
            assert_eq!(doing(&sim), "fell_birch", "{before:?}, away: {gone}");
        }
    }
}

/// So many asked for, or one, is over once it is done: that didn't stop, and never goes on.
#[test]
fn gathering_done_as_asked_is_over() {
    for until in [Until::Count(2), Until::Due] {
        let mut sim = Sim::new(with_finds(), 3);
        for _ in 0..2 {
            start(&mut sim, "walk", until);
            pass(&mut sim, 600);
            assert_eq!(doing(&sim), "nothing", "{until:?}");
        }
        give(&mut sim, "log_birch", 3);
        start(&mut sim, "saw_plank_birch", Until::Forever);
        assert_eq!(next(&sim), None, "{until:?}");
        pass(&mut sim, 600);
        assert_eq!(doing(&sim), "nothing", "{until:?}");
    }
}

#[test]
fn what_can_not_go_on_starts_no_gathering_over_and_over() {
    let mut sim = felled_out(None, Until::Forever);
    let mut gone = sim.clone();
    let events = pass(&mut sim, 3_600);
    assert_eq!((doing(&sim), stops(&events)), ("nothing", 1), "{events:?}");
    let fell = action(&sim, "fell_birch");
    assert_eq!(sim.world.gathering, Some(fell), "remembered, not begun");
    assert!(!events.contains(&Event::WentBack { to: fell }));
    let report = away(&mut gone, 3_600);
    assert_eq!(report.went_back.len(), 0);
    assert_eq!(gone.world.activity, sim.world.activity);
    assert_eq!(gone.world.bank, sim.world.bank);
    // Axe or not, an idle character stays so until the player begins something.
    give(&mut sim, "hatchet", 1);
    assert_eq!(pass(&mut sim, 60), []);
    assert_eq!(doing(&sim), "nothing");
    // Work that ends with the bank full stops once, and says so.
    no_axe(&mut sim);
    start(&mut sim, "saw_plank_oak", Until::Count(1));
    give(&mut sim, "plank_oak", 1);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let events = pass(&mut sim, 3_600);
    assert_eq!((doing(&sim), stops(&events)), ("nothing", 1), "{events:?}");
}

#[test]
fn a_fight_that_ends_goes_back_and_one_left_does_not() {
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    // Its weapon gone.
    let mut sim = walker(0, 0);
    run(&mut sim, &engage);
    assert_eq!(next(&sim), Some("walk"));
    sim.world.bank.instances.clear();
    sim.world.equipped.clear();
    let events = pass(&mut sim, 60);
    assert_eq!(doing(&sim), "walk", "{events:?}");
    // Left by the player.
    let mut sim = walker(0, 0);
    run(&mut sim, &engage);
    run(&mut sim, &Command::Fight(FightCmd::Flee));
    pass(&mut sim, 60);
    assert_eq!(doing(&sim), "nothing");
}

/// Beaten back until there is no easier foe, and dead of it: once it is back it
/// gathers, also when the game was saved meanwhile.
#[test]
fn after_a_death_for_good_it_gathers() {
    // A rat nothing kills, and the character fights to the death.
    let tiny = TINY
        .replace("defense: \"30\"", "defense: \"0\"")
        .replace("flee_at: \"70\"", "flee_at: \"100\"")
        .replace("wounds_max: \"20\"", "wounds_max: \"400000\"");
    let files = [("tiny.ron", &*tiny), ("finds.ron", FINDS)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Content::build(&files).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = walker_in(Arc::new(content), 0, 0);
    let engage = FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    };
    run(&mut sim, &Command::Fight(engage));
    let mut died = 0;
    for _ in 0..20_000 {
        pass(&mut sim, 1);
        if let Activity::Dead { fight, .. } = &sim.world.activity {
            died += 1;
            if fight.is_none() {
                break;
            }
        }
    }
    assert!(died > 0 && doing(&sim) == "death", "{}", doing(&sim));
    assert_eq!(next(&sim), Some("walk"));
    let mut back = loaded(&sim, |text| text);
    for sim in [&mut sim, &mut back] {
        pass(sim, 3_600);
        assert_eq!(doing(sim), "walk");
    }
}

fn loaded(sim: &Sim, edit: impl Fn(String) -> String) -> Sim {
    let made = Made::new("test", ContentHash(1));
    let text = edit(save::to_text(sim, &made, &save::SaveMeta::default()));
    let (sim, ..) = save::from_text(sim.content.clone(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    sim
}

#[test]
fn it_is_saved_and_a_save_from_before_has_none() {
    let mut sim = walker(5, 0);
    start(&mut sim, "saw_plank_birch", Until::Forever);
    let own = |text: &str| text.contains("gathering:");
    let mut back = loaded(&sim, |text| {
        assert!(own(&text));
        text
    });
    pass(&mut back, 600);
    assert_eq!(doing(&back), "walk");
    let mut old = loaded(&sim, |text| {
        let from = text
            .find("gathering:")
            .unwrap_or_else(|| panic!("not saved"));
        let to = from + text[from..].find("),").unwrap_or_else(|| panic!("no end")) + 2;
        let text = format!("{}{}", &text[..from], &text[to..]);
        assert!(!own(&text));
        text
    });
    assert_eq!(old.world.gathering, None);
    pass(&mut old, 600);
    assert_eq!(doing(&old), "nothing");
}
