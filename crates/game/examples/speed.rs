//! How long the slice's heaviest work takes, against its budgets
//! (`docs/architecture.md` §4.5; ticket 0601):
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example speed --features tools
//! ```
//!
//! A day away gathering and a day away fighting, caught up; the frames of
//! the pages a player looks at, updated and drawn into the frame's buffer
//! (the window's own drawing isn't in it); and a save of a full bank. Each
//! is the median of a few runs. It fails when one is over its budget, and
//! only a release build's numbers mean anything.

use std::hint::black_box;
use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use game::session::Session;
use game::shell::Shell;
use rules::combat::FightCmd;
use rules::event::Discard;
use rules::kitchen::{Larder, taste};
use rules::state::{Activity, Until};
use rules::{Command, Refusal, Sim};
use shuyi::prelude::test::Harness;

/// The slice of a catch-up, as the session's.
const SLICE: u32 = game::session::SLICE_STEPS;
/// A day, in seconds.
const DAY: u64 = 86_400;

/// The page with a recipe list as long as the game's will be, and the same
/// with only what can be made now, and with a search typed.
const LONG: &str = "click_card_0__sidebar_cooking__tab_0";
const LONG_CAN_MAKE: &str = "click_card_0__sidebar_cooking__tab_0__button_51";
const LONG_SEARCH: &str = "click_card_0__sidebar_cooking__tab_0__type_onion";
/// The Discover tab with everything there is in the bank and one ingredient
/// in.
const DISCOVER: &str = "click_card_0__sidebar_cooking__tab_5__type_salt__slot_0";

/// The median of `runs` timings of `work`, each on its own `make`.
fn median<T>(runs: usize, make: impl Fn() -> T, work: impl Fn(&mut T)) -> Duration {
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let mut on = make();
            let start = Instant::now();
            work(&mut on);
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    times[runs / 2]
}

/// A new world, every skill at 50 and stocked, that has just begun
/// `command`.
fn busy(command: impl Fn(&Sim) -> Option<Command>) -> Result<Session, String> {
    let ctx = game::game().ctx().map_err(|e| format!("{e:?}"))?;
    let mut session = Session::new_game(ctx.game.own.clone(), 7);
    for cheat in ["cheat_skill_50", "cheat_kit_slice"] {
        game::shell::cheats::run(&mut session, cheat);
    }
    let command = command(&session.sim).ok_or("the content has no such work")?;
    let begun: Result<_, Refusal> = session.apply(&command);
    begun.map_err(|why| format!("{why:?}"))?;
    Ok(session)
}

/// Catches `sim` up on a day, starting its fight again whenever the
/// character has fled from it, a slice at a time.
fn a_day(sim: &mut Sim, again: Option<&Command>) {
    let _ = sim.apply_to(&Command::Away { seconds: DAY }, &mut Discard);
    let mut left = DAY * 60;
    while left > 0 {
        let _ = match sim.world.away {
            Some(_) => sim.apply_to(&Command::CatchUp { steps: SLICE }, &mut Discard),
            // Past the cap on time away: as much again, live.
            None => sim.apply_to(&Command::Advance { steps: SLICE }, &mut Discard),
        };
        left = left.saturating_sub(u64::from(SLICE));
        if let Some(again) = again
            && sim.world.away.is_none()
            && matches!(sim.world.activity, Activity::Idle)
        {
            let _ = sim.apply_to(again, &mut Discard);
        }
    }
}

fn run() -> Result<bool, String> {
    let mut out = std::io::stdout().lock();
    let mut all = true;
    let mut say = |what: &str, took: Duration, most: Duration| {
        let ok = took <= most;
        all &= ok;
        let mark = if ok { "ok" } else { "OVER" };
        // Nothing is left to do if stdout is closed.
        let _ = writeln!(out, "{what:<28} {took:>10.1?}  of {most:?}  {mark}");
    };
    let ms = Duration::from_millis;

    let felling = |sim: &Sim| {
        let action = sim.content.actions.names.get("fell_birch")?;
        Some(Command::Start {
            action,
            target: None,
            until: Until::Forever,
        })
    };
    let gather = busy(felling)?.sim;
    say(
        "a day away, gathering",
        median(5, || gather.clone(), |sim| a_day(sim, None)),
        ms(250),
    );
    let rats = |sim: &Sim| {
        Some(Command::Fight(FightCmd::Engage {
            area: sim.content.areas.names.get("woodland_edge")?,
            creature: Some(sim.content.creatures.names.get("large_rat")?),
        }))
    };
    let fight = busy(rats)?.sim;
    let again = rats(&fight);
    say(
        "a day away, fighting",
        median(5, || fight.clone(), |sim| a_day(sim, again.as_ref())),
        ms(600),
    );

    // The slowest first ingredient to taste, every dish still to be found.
    if let Some(&vessel) = gather.content.kitchen.vessels.first() {
        let larder = median(9, || (), |()| drop(black_box(Larder::of(&gather))));
        say("what can be come by", larder, ms(1));
        let larder = Larder::of(&gather);
        let items = gather.content.items.iter().map(|(item, _)| item);
        let taste = |item| {
            let taste = |(): &mut ()| drop(black_box(taste(&gather, &larder, vessel, &[item])));
            median(5, || (), taste)
        };
        let slowest = items.map(taste).max();
        say("a taste", slowest.unwrap_or_default(), ms(1));
    }

    // Two seconds of frames of each page, the work running.
    for (what, page) in [
        ("a frame, woodcutting", "click_card_0"),
        ("a frame, a workbench", "click_card_0__sidebar_smithing"),
        ("a frame, a full bank", "click_card_0__sidebar_bank"),
        ("a frame, a full pantry", "click_card_0__sidebar_pantry"),
        ("a frame, a fight", "click_sidebar_combat__creature_1"),
        ("a frame, 350 recipes", LONG),
        ("a frame, 350, can make", LONG_CAN_MAKE),
        ("a frame, 350, a search", LONG_SEARCH),
        ("a frame, finding a dish", DISCOVER),
    ] {
        let mut h: Harness<game::Data> = game::game().harness();
        h.keys("Enter");
        if what.contains("a full") {
            h.show_debug("cheat_hoard");
        }
        if page == DISCOVER {
            h.show_debug("cheat_ingredients");
            h.steps(1);
        }
        if page.starts_with(LONG) {
            h.show_debug("cheat_long_list");
            h.show_debug("cheat_skill_50");
            h.show_debug("cheat_hoard");
            h.steps(3);
        }
        h.show_debug(page);
        h.steps(30);
        if h.screen::<Shell>().is_none() {
            return Err(format!("{what}: not in the world"));
        }
        let start = Instant::now();
        h.steps(120);
        say(what, start.elapsed() / 120, ms(4));
    }

    let mut full = busy(felling)?;
    game::shell::cheats::run(&mut full, "cheat_hoard");
    let took = median(
        9,
        || (),
        |()| {
            black_box(full.save_text(None));
        },
    );
    say("a save, a full bank", took, ms(20));
    Ok(all)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            // Nothing is left to do if stderr is closed.
            let _ = writeln!(std::io::stderr(), "speed: {e}");
            ExitCode::from(2)
        }
    }
}
