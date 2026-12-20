//! The session's time with a [`FixedClock`]: owed time, away runs, held
//! ticks, autosave, the recent log and a reload.

use rules::content::fixtures;
use rules::state::Until;
use rules::{ActionId, Command};

use super::*;
use crate::clock::{FixedClock, WallClock};

/// An hour, in milliseconds.
const HOUR_MS: u64 = 3_600_000;
/// No `Away`.
const NONE: [u64; 0] = [];
/// Some wall time to start from.
const T0: u64 = 1_766_000_000_000;

fn session() -> Session {
    Session::new_game(fixtures::tiny(), 7)
}

/// The `Away`s the session sent, by their seconds.
fn away_seconds(s: &Session) -> Vec<u64> {
    s.ring
        .commands()
        .iter()
        .filter_map(|c| match c {
            Command::Away { seconds } => Some(*seconds),
            _ => None,
        })
        .collect()
}

/// Frames of no ticks at `clock`'s time until the away run is over: how
/// many, and each frame's progress.
fn catch_up(s: &mut Session, clock: &FixedClock) -> (u32, Vec<Option<(u64, u64)>>, FrameOut) {
    let mut frames = 0;
    let mut progress = Vec::new();
    loop {
        let out = s.frame(0, Some(clock.now_ms()));
        frames += 1;
        progress.push(out.catching_up);
        if out.away_over.is_some() || frames > 1_000 {
            return (frames, progress, out);
        }
    }
}

#[test]
fn an_hour_away_is_one_away_and_its_slices_add_up_to_the_hour() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    let before = s.sim.world.now.0;
    clock.advance(HOUR_MS);
    let (frames, progress, out) = catch_up(&mut s, &clock);
    assert_eq!(away_seconds(&s), [3_600]);
    let hour_steps = 3_600 * STEPS_PER_SECOND;
    // One slice a frame (no clock is installed): ten minutes each.
    assert_eq!(u64::from(frames), hour_steps / u64::from(SLICE_STEPS));
    assert_eq!(s.sim.world.now.0 - before, hour_steps);
    assert_eq!(progress.first(), Some(&Some((36_000, hour_steps))));
    assert_eq!(progress.last(), Some(&None));
    let report = out.away_over.unwrap();
    assert_eq!(report.credited.0, hour_steps);
    assert_eq!(s.last_report.as_ref(), Some(&report));
    assert!(out.save_now, "an away run closing saves");
    let slices: Vec<_> = s
        .ring
        .commands()
        .iter()
        .filter(|c| matches!(c, Command::CatchUp { .. }))
        .collect();
    assert_eq!(slices.len(), 6);
}

#[test]
fn a_save_loaded_an_hour_later_sends_one_away() {
    let mut s = session();
    s.frame(120, None);
    let text = s.save_text(Some(T0));
    let (loaded, notes) = Session::load(fixtures::tiny(), &text, Some(T0 + HOUR_MS)).unwrap();
    assert!(!notes.edited);
    assert_eq!(away_seconds(&loaded), [3_600]);
    let run = loaded.sim.world.away.as_ref().unwrap();
    assert_eq!(run.total.0, 3_600 * STEPS_PER_SECOND);
}

#[test]
fn a_clock_set_back_credits_nothing() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    clock.set(T0 - HOUR_MS);
    s.frame(0, Some(clock.now_ms()));
    // A second of real time later, still behind the newest time seen.
    clock.advance(1_000);
    s.frame(60, Some(clock.now_ms()));
    assert_eq!(away_seconds(&s), NONE);
    assert_eq!(s.sim.world.now.0, 60);
    // Once it passes the newest time seen, time counts from there.
    clock.set(T0 + 5_000);
    s.frame(0, Some(clock.now_ms()));
    assert_eq!(away_seconds(&s), NONE);
    assert!(s.sim.world.now.0 < 60 + 5 * STEPS_PER_SECOND);
}

#[test]
fn a_save_loaded_with_the_clock_behind_it_credits_nothing() {
    let text = session().save_text(Some(T0));
    let (loaded, _) = Session::load(fixtures::tiny(), &text, Some(T0 - HOUR_MS)).unwrap();
    assert_eq!(away_seconds(&loaded), NONE);
    assert!(loaded.sim.world.away.is_none());
    assert_eq!(loaded.sim.world.now.0, 0);
}

#[test]
fn owed_seconds_under_a_minute_join_the_frames_advance() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    clock.advance(5_000);
    s.frame(0, Some(clock.now_ms()));
    assert_eq!(away_seconds(&s), NONE);
    assert_eq!(s.sim.world.now.0, 5 * STEPS_PER_SECOND);
    // 59.5 s: 59 whole seconds now, the half kept.
    clock.advance(59_500);
    s.frame(0, Some(clock.now_ms()));
    assert_eq!(s.sim.world.now.0, 64 * STEPS_PER_SECOND);
    clock.advance(500);
    s.frame(0, Some(clock.now_ms()));
    assert_eq!(s.sim.world.now.0, 65 * STEPS_PER_SECOND);
    assert_eq!(away_seconds(&s), NONE);
}

#[test]
fn owed_time_of_a_minute_or_more_is_an_away() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    clock.advance(61_000);
    let out = s.frame(0, Some(clock.now_ms()));
    assert_eq!(away_seconds(&s), [61]);
    // The run opened and its only slice ran in the same frame.
    assert!(out.away_over.is_some());
    assert_eq!(s.sim.world.now.0, 61 * STEPS_PER_SECOND);
}

#[test]
fn ticks_that_match_the_wall_clock_owe_nothing() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    // A minute of frames of one tick, each 16 or 17 ms apart.
    for i in 0..3_600_u64 {
        clock.set(T0 + (i + 1) * 1_000 / 60);
        s.frame(1, Some(clock.now_ms()));
    }
    assert_eq!(s.sim.world.now.0, 3_600);
    assert_eq!(away_seconds(&s), NONE);
}

#[test]
fn live_ticks_wait_while_an_away_run_is_open_then_play() {
    let clock = FixedClock::at(T0);
    let mut s = session();
    s.frame(0, Some(clock.now_ms()));
    clock.advance(HOUR_MS);
    assert!(s.frame(0, Some(clock.now_ms())).catching_up.is_some());
    let mut held = 0;
    loop {
        let out = s.frame(2, Some(clock.now_ms()));
        held += 2;
        if out.away_over.is_some() {
            break;
        }
        // The world didn't take the live ticks while catching up.
        assert_eq!(out.events, []);
    }
    // Every slice and every held tick played, none twice.
    assert_eq!(s.sim.world.now.0, 3_600 * STEPS_PER_SECOND + held);
    let before = s.sim.world.now.0;
    s.frame(2, Some(clock.now_ms()));
    assert_eq!(s.sim.world.now.0, before + 2);
}

#[test]
fn without_a_clock_only_ticks_move_time() {
    let mut s = session();
    for _ in 0..100 {
        s.frame(3, None);
    }
    assert_eq!(s.sim.world.now.0, 300);
    assert_eq!(away_seconds(&s), NONE);
    assert_eq!(s.ring.commands(), [Command::Advance { steps: 300 }]);
}

#[test]
fn the_autosave_comes_every_twenty_seconds_of_play() {
    let mut s = session();
    let frames = AUTOSAVE_TICKS / 60;
    for _ in 1..frames {
        assert!(!s.frame(60, None).save_now);
    }
    assert!(s.frame(60, None).save_now);
    let _ = s.prepare_save(None);
    assert!(!s.frame(60, None).save_now);
}

#[test]
fn a_player_command_goes_into_the_log_and_a_refusal_changes_nothing() {
    let mut s = session();
    let start = Command::Start {
        action: ActionId(0),
        target: None,
        until: Until::Forever,
    };
    let applied = s.apply(&start);
    let refused = s.apply(&Command::CatchUp { steps: 1 });
    assert!(refused.is_err());
    if applied.is_ok() {
        assert_eq!(s.ring.commands(), [start]);
    } else {
        assert_eq!(s.ring.commands(), []);
    }
}

#[test]
fn the_log_rolls_to_a_checkpoint_every_ten_minutes_of_play() {
    let mut s = session();
    let first = s.ring.checkpoint().to_owned();
    for _ in 0..(ring::ROLL_STEPS / 60) {
        s.frame(60, None);
    }
    assert_ne!(s.ring.checkpoint(), first);
    assert_eq!(s.ring.commands(), []);
    let (from_checkpoint, _) = Session::load(fixtures::tiny(), s.ring.checkpoint(), None).unwrap();
    assert_eq!(from_checkpoint.sim.hash(), s.sim.hash());
}

#[test]
fn a_reload_moves_the_world_onto_the_new_content() {
    let mut s = session();
    s.frame(600, None);
    let before = s.sim.hash();
    let fresh = fixtures::tiny();
    assert!(!Arc::ptr_eq(&fresh, &s.sim.content));
    s.reload(fresh.clone()).unwrap();
    assert!(Arc::ptr_eq(&fresh, &s.sim.content));
    assert_eq!(s.sim.hash(), before);
}

#[test]
fn a_save_round_trips_through_load() {
    let mut s = session();
    s.frame(500, None);
    let (loaded, notes) = Session::load(fixtures::tiny(), &s.save_text(None), None).unwrap();
    assert_eq!(loaded.sim.hash(), s.sim.hash());
    assert_eq!(notes, LoadNotes::default());
}
