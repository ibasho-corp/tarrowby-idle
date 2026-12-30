//! How long the slice's heaviest work takes, against its budgets
//! (`docs/architecture.md` §4.5; ticket 0601):
//!
//! ```text
//! cargo run --release -p tarrowby-idle --example speed --features tools
//! ```
//!
//! A day away gathering and a day away fighting, caught up; the longest
//! absence that counts, of a character at their best; when the work and the
//! load that take longest to tell of would end, with a full bank; the frames of
//! the pages a player looks at, updated and drawn into the frame's buffer
//! (the window's own drawing isn't in it); and a save of a full bank. Each
//! is the median of a few runs. It fails when one is over its budget, and
//! only a release build's numbers mean anything.

use std::hint::black_box;
use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use game::session::{Session, pack, saves};
use game::shell::Shell;
use game::skin::ground::{Ground, SETTLE, turn_on};
use rules::bank_cmd::BankCmd;
use rules::combat::FightCmd;
use rules::content::kinds::action::ActionKind;
use rules::event::Discard;
use rules::kitchen::{Larder, taste};
use rules::state::{Activity, Until};
use rules::units::{Pts, Ql};
use rules::work::ends::{ends, load_ends};
use rules::{Command, Holding, Refusal, Sim, bundle};
use shuyi::prelude::test::Harness;
use shuyi::ui::storage::{MemoryStorage, Storage};

/// The slice of a catch-up, as the session's.
const SLICE: u32 = game::session::SLICE_STEPS;
/// A day, in seconds.
const DAY: u64 = 86_400;

/// The page with a recipe list as long as the game's will be, and the same
/// with only what can be made now, and with a search typed.
const LONG: &str = "click_card_0__sidebar_cooking__tab_0";
const LONG_CAN_MAKE: &str = "click_card_0__sidebar_cooking__tab_0__button_51";
const LONG_SEARCH: &str = "click_card_0__sidebar_cooking__tab_0__type_onion";
/// The bank with bundles beside its stacks.
const BUNDLED: &str = "a frame, a full bank, bundled";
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
    // The kit fills a new bank, and work stops for want of room.
    session.sim.world.bank.slots = 900;
    let command = command(&session.sim).ok_or("the content has no such work")?;
    let begun: Result<_, Refusal> = session.apply(&command);
    begun.map_err(|why| format!("{why:?}"))?;
    Ok(session)
}

/// Catches `sim` up on a day, starting its fight again whenever the
/// character has fled from it, a slice at a time. Says how many of the slices
/// ended with something still going on, and how many there were.
fn a_day(sim: &mut Sim, again: Option<&Command>) -> (u32, u32) {
    let (mut busy, mut slices) = (0, 0);
    let _ = sim.apply_to(&Command::Away { seconds: DAY }, &mut Discard);
    let mut left = DAY * 60;
    while left > 0 {
        let _ = match sim.world.away {
            Some(_) => sim.apply_to(&Command::CatchUp { steps: SLICE }, &mut Discard),
            // Past the cap on time away: as much again, live.
            None => sim.apply_to(&Command::Advance { steps: SLICE }, &mut Discard),
        };
        left = left.saturating_sub(u64::from(SLICE));
        slices += 1;
        busy += u32::from(!matches!(sim.world.activity, Activity::Idle));
        if let Some(again) = again
            && sim.world.away.is_none()
            && matches!(sim.world.activity, Activity::Idle)
        {
            let _ = sim.apply_to(again, &mut Discard);
        }
    }
    (busy, slices)
}

/// Catches `sim` up on as long away as counts.
fn the_longest(sim: &mut Sim) {
    let seconds = 7 * DAY;
    let _ = sim.apply_to(&Command::Away { seconds }, &mut Discard);
    while sim.world.away.is_some() {
        let _ = sim.apply_to(&Command::CatchUp { steps: SLICE }, &mut Discard);
    }
}

/// `sim` with every characteristic at `points`.
fn with_chars(mut sim: Sim, points: u32) -> Sim {
    sim.world.chars.fill(Pts::points(points));
    sim
}

fn run() -> Result<bool, String> {
    let mut out = std::io::stdout().lock();
    let mut all = true;
    let mut say = |what: &str, took: Duration, most: Duration| {
        let ok = took <= most;
        all &= ok;
        let mark = if ok { "ok" } else { "OVER" };
        // Nothing is left to do if stdout is closed.
        let _ = writeln!(out, "{what:<31} {took:>10.1?}  of {most:?}  {mark}");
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
        median(
            5,
            || gather.clone(),
            |sim| {
                a_day(sim, None);
            },
        ),
        ms(250),
    );
    let best = with_chars(gather.clone(), 100);
    say(
        "the longest away, gathering",
        median(5, || best.clone(), the_longest),
        ms(1_000),
    );
    let rats = |sim: &Sim| {
        Some(Command::Fight(FightCmd::Engage {
            area: sim.content.areas.names.get("woodland_edge")?,
            creature: Some(sim.content.creatures.names.get("large_rat")?),
        }))
    };
    // Strong enough to fight on: one who flees at once times nothing.
    let fight = with_chars(busy(rats)?.sim, 40);
    let again = rats(&fight);
    let (fought, slices) = a_day(&mut fight.clone(), again.as_ref());
    if fought * 2 < slices {
        return Err(format!("the day's fight ran {fought} of {slices} slices"));
    }
    say(
        "a day away, fighting",
        median(
            5,
            || fight.clone(),
            |sim| {
                a_day(sim, again.as_ref());
            },
        ),
        ms(600),
    );
    let best = with_chars(fight, 100);
    say(
        "the longest away, fighting",
        median(5, || best.clone(), the_longest),
        ms(1_000),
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

    forecasts(&mut say, &gather, ms(8));

    frames(&mut say, ms(4))?;

    saving(&mut say, busy(felling)?)?;
    Ok(all)
}

/// A save of `full` with much of all there is in its bank, told to `say`: its
/// text, its writing and its reading back.
fn saving(say: &mut impl FnMut(&str, Duration, Duration), mut full: Session) -> Result<(), String> {
    let ms = Duration::from_millis;
    game::shell::cheats::run(&mut full, "cheat_hoard");
    let took = median(
        9,
        || (),
        |()| {
            black_box(full.save_text(None));
        },
    );
    say("a save, a full bank", took, ms(20));
    let mut storage = MemoryStorage::new();
    let mut write = full.prepare_save(None);
    write.rotate = false;
    for _ in 0..2 {
        saves::write(&mut storage, &write).map_err(|e| e.to_string())?;
    }
    let stored = |storage: &mut MemoryStorage| drop(black_box(saves::write(storage, &write)));
    let took = median(9, || storage.clone(), stored);
    say("storing it, packed", took, ms(4));
    // Every ten minutes of play the save replaced is read, too, and moves.
    write.rotate = true;
    let stored = |storage: &mut MemoryStorage| drop(black_box(saves::write(storage, &write)));
    let took = median(9, || storage.clone(), stored);
    say("storing it, the old one moved", took, ms(12));
    let packed = storage.read(saves::AUTO).ok().flatten().unwrap_or_default();
    let read = |(): &mut ()| drop(black_box(pack::unpack(&packed)));
    say("unpacking it", median(9, || (), read), ms(2));
    Ok(())
}

/// The slowest answers to when a load and when other work ends, told to `say`, with
/// much of all there is in the bank, everything built and every skill at its best.
fn forecasts(say: &mut impl FnMut(&str, Duration, Duration), sim: &Sim, most: Duration) {
    let mut sim = sim.clone();
    let content = std::sync::Arc::clone(&sim.content);
    for (item, def) in content.items.iter() {
        let n = if def.stack { 30_000 } else { 2 };
        sim.world.grant(&content, item, n, Ql(40 * Ql::SCALE));
    }
    for (project, _) in content.projects.iter() {
        let built = &mut sim.world.projects.built;
        built.insert(project, Ql(50 * Ql::SCALE));
    }
    sim.world.skills.fill(Pts::points(99));
    sim.world.activity = Activity::Idle;
    for (what, loads) in [
        ("a forecast, a load", true),
        ("a forecast, other work", false),
    ] {
        let all = content.actions.iter();
        let all = all.filter(|(_, def)| (def.kind == ActionKind::Burn) == loads);
        let slowest = all.map(|(action, _)| {
            let ask = |(): &mut ()| {
                drop(black_box(if loads {
                    load_ends(&sim, action)
                } else {
                    ends(&sim, (action, None, Until::Forever), &[])
                }));
            };
            median(3, || (), ask)
        });
        say(what, slowest.max().unwrap_or_default(), most);
    }
}

/// Half of each of the bank's stacks that sells only in bundles, turned into some.
fn bundle_all(h: &mut Harness<game::Data>) {
    let Some(shell) = h.screen_mut::<Shell>() else {
        return;
    };
    let sim = &mut shell.session_mut().sim;
    let all: Vec<_> = sim.world.bank.stacks.keys().copied().collect();
    for key in all {
        let what = Holding::Stack(key);
        let most = bundle::offer(sim, what).map_or(0, |offer| offer.most());
        let count = most.div_ceil(2);
        let make = Command::Bank(BankCmd::Bundle { what, count });
        // What is locked, or too few for a bundle, stays as it is.
        let _ = sim.apply_to(&make, &mut Discard);
    }
}

/// Two seconds of frames of each page, the work running, on the ground they
/// stand on in the game, told to `say` with the `most` a frame may take.
fn frames(say: &mut impl FnMut(&str, Duration, Duration), most: Duration) -> Result<(), String> {
    turn_on(Ground::new(SETTLE).reading_aside());
    for (what, page) in [
        ("a frame, woodcutting", "click_card_0"),
        ("a frame, a workbench", "click_card_0__sidebar_smithing"),
        ("a frame, a full bank", "click_card_0__sidebar_bank"),
        ("a frame, a full pantry", "click_card_0__sidebar_pantry"),
        (
            "a frame, a full bank by name",
            "click_card_0__sidebar_bank__button_60__modal_1",
        ),
        (
            "a frame, a full bank by quality",
            "click_card_0__sidebar_bank__button_60__modal_2",
        ),
        (
            "a frame, a full bank by amount",
            "click_card_0__sidebar_bank__button_60__modal_3",
        ),
        (
            "a frame, a full bank by value",
            "click_card_0__sidebar_bank__button_60__modal_4",
        ),
        (BUNDLED, "click_card_0__sidebar_bank__button_60__modal_4"),
        (
            "a frame, a full pantry by name",
            "click_card_0__sidebar_pantry__button_60__modal_1",
        ),
        (
            "a frame, a full pantry by quality",
            "click_card_0__sidebar_pantry__button_60__modal_2",
        ),
        (
            "a frame, a full pantry by amount",
            "click_card_0__sidebar_pantry__button_60__modal_3",
        ),
        (
            "a frame, a full pantry by value",
            "click_card_0__sidebar_pantry__button_60__modal_4",
        ),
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
        if what == BUNDLED {
            h.steps(1);
            bundle_all(&mut h);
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
        let bundles = h
            .screen::<Shell>()
            .map(|s| s.session().sim.world.bank.bundles.len());
        if what == BUNDLED && bundles.is_none_or(|n| n < 50) {
            return Err(format!("{what}: {bundles:?} bundled"));
        }
        let start = Instant::now();
        h.steps(120);
        say(what, start.elapsed() / 120, most);
    }
    // A page just opened goes into the ground, some of it in each of a few
    // frames: none of them may be missed on the display.
    let open = |h: &mut Harness<game::Data>| {
        h.keys("Enter");
        h.show_debug("cheat_hoard");
        h.show_debug("click_card_0__sidebar_bank");
        h.steps(3);
    };
    let worst = || {
        let mut h = game::game().harness();
        open(&mut h);
        let frames = (0..60).map(|_| {
            let start = Instant::now();
            h.steps(1);
            start.elapsed()
        });
        frames.max().unwrap_or_default()
    };
    let mut times: Vec<Duration> = (0..5).map(|_| worst()).collect();
    times.sort_unstable();
    say("the worst frame, a page opened", times[2], 4 * most);
    Ok(())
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
