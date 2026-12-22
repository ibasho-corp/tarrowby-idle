//! The session: the live world, driven by the frames and the wall clock
//! (architecture §4.3, §13.3; ADR-0004).
//!
//! Each frame, [`Session::frame`] turns the frame's ticks and the wall
//! time into commands:
//!
//! - **Owed time.** The wall time since the last frame, less what the
//!   ticks covered, is owed: a hidden tab, a laptop asleep, a dragged
//!   window, an engine screen pushed over the world, the frame cap's
//!   dropped steps. Whole seconds of it under a minute join this frame's
//!   `Advance`; a minute or more becomes one `Away`, which the rules cap.
//!   A clock set back credits nothing (the newest wall time seen guards
//!   it), and owed time never goes below a second of debt.
//! - **Catch-up.** While an away run is open, each frame sends `CatchUp`
//!   slices of [`SLICE_STEPS`] until about [`WORK_MS`] of the frame are
//!   used (one slice a frame with no clock), and holds the live ticks;
//!   when the run closes the held ticks are played, or owed again if
//!   they reach a minute.
//! - **Autosave.** Every [`AUTOSAVE_TICKS`] of play, when an away run
//!   closes and after a command that should not be lost, the frame says
//!   [`FrameOut::save_now`]; the screen writes the save ([`saves`]).
//!
//! Without a clock (the tools, the Harness, `play.ron`) only the ticks move
//! time. A save loaded with a clock sends `Away` for the time since it
//! was written. Only [`crate::clock`] reads the wall time; this module is
//! handed it.

pub mod ring;
pub mod saves;
pub mod system;

use std::sync::Arc;

use rules::away::AwayReport;
use rules::save::{self, LoadNotes, SaveError, SaveMeta};
use rules::{Command, Content, Event, Refusal, Sim, VecSink};

use shuyi::prelude::{Ctx, Screen};

use crate::Data;
use crate::session::ring::RecentLog;
use crate::session::saves::{SaveHead, Write};

/// The screen that holds `session`'s world: the shell, its view built, so
/// the frame that opens it already shows the world.
pub fn open(ctx: &Ctx<Data>, session: Session) -> Box<dyn Screen<Data>> {
    let mut shell = crate::shell::Shell::new(session);
    shell.ui_mut().guide.kept = crate::shell::guide::Kept::read(ctx);
    shell.rebuild(ctx);
    Box::new(shell)
}

/// Steps in a second: the rules' clock.
pub const STEPS_PER_SECOND: u64 = 60;
/// The steps of one `CatchUp`: ten simulated minutes.
pub const SLICE_STEPS: u32 = 36_000;
/// How long a frame spends catching up, in milliseconds of wall time.
pub const WORK_MS: u64 = 8;
/// Owed time of at least this many seconds is sent as `Away`.
pub const AWAY_AFTER_SECONDS: u64 = 60;
/// Ticks of play between autosaves: twenty seconds.
pub const AUTOSAVE_TICKS: u32 = 20 * 60;
/// Ticks of play between rotations of the previous save: ten minutes.
pub const PREV_EVERY_TICKS: u64 = 10 * 60 * 60;

/// Owed time is counted in sixtieths of a millisecond, so a step (16⅔
/// ms) is a whole number of them and nothing drifts.
const UNITS_PER_MS: i64 = 60;
/// Units in one step.
const UNITS_PER_STEP: i64 = 1_000;
/// Units in one second.
const UNITS_PER_SECOND: i64 = 60_000;
/// The most owed time may fall below zero: a second.
const OWED_FLOOR: i64 = -UNITS_PER_SECOND;

/// The live world and what drives it.
#[derive(Debug)]
pub struct Session {
    /// The world.
    pub sim: Sim,
    /// The checkpoint and the commands since, for a crash report.
    pub ring: RecentLog,
    /// The report of the last away run, until the next one closes.
    pub last_report: Option<AwayReport>,
    /// The wall times and orphans the next save writes.
    meta: SaveMeta,
    /// The wall time of the last frame that had one.
    last_wall_ms: Option<u64>,
    /// Time owed, in sixtieths of a millisecond.
    owed: i64,
    /// Live ticks held while an away run is open.
    held_steps: u64,
    /// Ticks since the last save.
    since_save: u32,
    /// Ticks since the previous save was last rotated.
    since_prev: u64,
    /// A command asked for a save.
    save_due: bool,
    /// The save loaded was edited by hand.
    edited: bool,
}

/// What one frame did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameOut {
    /// The events of the live time it played.
    pub events: Vec<Event>,
    /// The report of the away run that closed this frame.
    pub away_over: Option<AwayReport>,
    /// The screen should write the save now.
    pub save_now: bool,
    /// While an away run is open: the steps simulated and the steps
    /// credited.
    pub catching_up: Option<(u64, u64)>,
}

impl Session {
    /// A new world on `content`, made with `seed`.
    pub fn new_game(content: Arc<Content>, seed: u64) -> Session {
        Session::with(Sim::new(content, seed), SaveMeta::default(), false)
    }

    /// The world of save `text` on `content`, and what the load changed.
    /// With a clock, the time since the save was written (none if the
    /// clock is behind the newest time the save saw) is owed: a minute or
    /// more is sent as one `Away` at once, or as soon as an away run the
    /// save holds is over.
    pub fn load(
        content: Arc<Content>,
        text: &str,
        now_ms: Option<u64>,
    ) -> Result<(Session, LoadNotes), SaveError> {
        let (sim, meta, notes) = save::from_text(content, text)?;
        let mut session = Session::with(sim, meta, notes.edited);
        if let Some(now) = now_ms {
            let since = session.meta.saved_at_ms.max(session.meta.newest_wall_ms);
            session.owe_ms(now.saturating_sub(since));
            session.last_wall_ms = Some(now);
            session.meta.newest_wall_ms = session.meta.newest_wall_ms.max(now);
            session.away_if_owed();
        }
        Ok((session, notes))
    }

    /// A session of `sim`, its next save writing `meta`.
    fn with(sim: Sim, meta: SaveMeta, edited: bool) -> Session {
        let mut session = Session {
            sim,
            ring: RecentLog::default(),
            last_report: None,
            meta,
            last_wall_ms: None,
            owed: 0,
            held_steps: 0,
            since_save: 0,
            since_prev: 0,
            save_due: false,
            edited,
        };
        session.ring = RecentLog::new(session.save_text(None));
        session
    }

    /// Once a frame: the wall clock's gap becomes owed time, an open away
    /// run gets its slices, else the frame's ticks and whole owed seconds
    /// are played; then the autosave timer.
    pub fn frame(&mut self, ticks: u32, now_ms: Option<u64>) -> FrameOut {
        let start = crate::clock::now_ms();
        let mut first = true;
        let mut more = || match (start, crate::clock::now_ms()) {
            (Some(start), Some(now)) => now.saturating_sub(start) < WORK_MS,
            // No clock: one slice a frame, the same in every run.
            _ => std::mem::take(&mut first),
        };
        self.frame_with(ticks, now_ms, &mut more)
    }

    /// [`frame`](Self::frame), with `more` saying whether another
    /// catch-up slice fits in the frame (asked before each one).
    pub fn frame_with(
        &mut self,
        ticks: u32,
        now_ms: Option<u64>,
        more: &mut dyn FnMut() -> bool,
    ) -> FrameOut {
        let mut out = FrameOut::default();
        self.note_wall(ticks, now_ms);
        let mut live = u64::from(ticks);
        if self.sim.world.away.is_none() {
            self.away_if_owed();
        }
        if self.sim.world.away.is_some() {
            self.held_steps = self.held_steps.saturating_add(live);
            live = 0;
            self.catch_up(&mut out, more);
            if self.sim.world.away.is_none() {
                live = self.release_held();
            }
        }
        if self.sim.world.away.is_none() {
            let steps = live.saturating_add(self.take_owed_seconds() * STEPS_PER_SECOND);
            self.advance(steps, &mut out.events);
        }
        out.catching_up = self.progress();
        self.since_save = self.since_save.saturating_add(ticks);
        self.since_prev = self.since_prev.saturating_add(u64::from(ticks));
        out.save_now = self.save_due || self.since_save >= AUTOSAVE_TICKS;
        if self.ring.tick(ticks) {
            let checkpoint = self.save_text(now_ms);
            self.ring.roll(checkpoint);
        }
        out
    }

    /// A player's command: its events, or why it was refused (nothing
    /// changes then). A command whose loss would hurt asks for a save.
    pub fn apply(&mut self, command: &Command) -> Result<Vec<Event>, Refusal> {
        let mut sink = VecSink::new(VecSink::LIVE_CAP);
        self.sim.apply_to(command, &mut sink)?;
        self.ring.push(command);
        if saves_after(command) {
            self.save_due = true;
        }
        Ok(sink.events)
    }

    /// The save text of the world now, stamped with the wall time `now_ms`
    /// (the last one known, with no clock).
    pub fn save_text(&self, now_ms: Option<u64>) -> String {
        save::to_text(&self.sim, &crate::made(), &self.meta_at(now_ms))
    }

    /// What a save writes now ([`saves::write`]): the text, the title's
    /// head and whether the previous save rotates (every
    /// [`PREV_EVERY_TICKS`] of play). Starts the autosave timer again.
    pub fn prepare_save(&mut self, now_ms: Option<u64>) -> Write {
        let meta = self.meta_at(now_ms);
        let text = save::to_text(&self.sim, &crate::made(), &meta);
        let head = SaveHead::of(&self.sim, meta.saved_at_ms, self.edited);
        let rotate = self.since_prev >= PREV_EVERY_TICKS;
        if rotate {
            self.since_prev = 0;
        }
        self.since_save = 0;
        self.save_due = false;
        self.meta.saved_at_ms = meta.saved_at_ms;
        Write { text, head, rotate }
    }

    /// Moves the world onto `content` (a hot reload), through its save
    /// text as a load does: renamed ids mapped, unknown rows kept. On an
    /// error the world stays on its old content.
    pub fn reload(&mut self, content: Arc<Content>) -> Result<LoadNotes, SaveError> {
        let text = self.save_text(None);
        let (sim, meta, notes) = save::from_text(content, &text)?;
        self.sim = sim;
        self.meta.orphans = meta.orphans;
        let checkpoint = self.save_text(None);
        self.ring.roll(checkpoint);
        Ok(notes)
    }

    /// The meta a save at `now_ms` writes.
    fn meta_at(&self, now_ms: Option<u64>) -> SaveMeta {
        SaveMeta {
            saved_at_ms: now_ms.unwrap_or(self.meta.saved_at_ms),
            newest_wall_ms: self.meta.newest_wall_ms.max(now_ms.unwrap_or(0)),
            orphans: self.meta.orphans.clone(),
        }
    }

    /// The wall time `now_ms` of a frame of `ticks`: the gap since the
    /// last one (or since the newest time seen, if the clock went back),
    /// less what the ticks played, is owed.
    fn note_wall(&mut self, ticks: u32, now_ms: Option<u64>) {
        let Some(now) = now_ms else { return };
        if let Some(last) = self.last_wall_ms {
            let gap = now.saturating_sub(last.max(self.meta.newest_wall_ms));
            self.owe_ms(gap);
            let played = i64::from(ticks) * UNITS_PER_STEP;
            self.owed = self.owed.saturating_sub(played).max(OWED_FLOOR);
        }
        self.last_wall_ms = Some(now);
        self.meta.newest_wall_ms = self.meta.newest_wall_ms.max(now);
    }

    /// Owes `ms` more milliseconds.
    fn owe_ms(&mut self, ms: u64) {
        let units = i64::try_from(ms)
            .unwrap_or(i64::MAX)
            .saturating_mul(UNITS_PER_MS);
        self.owed = self.owed.saturating_add(units);
    }

    /// The whole seconds owed.
    fn owed_seconds(&self) -> u64 {
        u64::try_from(self.owed / UNITS_PER_SECOND).unwrap_or(0)
    }

    /// Takes the whole seconds owed, when under a minute (a minute or
    /// more is left for an `Away`).
    fn take_owed_seconds(&mut self) -> u64 {
        let seconds = self.owed_seconds();
        if seconds >= AWAY_AFTER_SECONDS {
            return 0;
        }
        self.forgive(seconds);
        seconds
    }

    /// Takes `seconds` off the time owed.
    fn forgive(&mut self, seconds: u64) {
        let units = i64::try_from(seconds)
            .unwrap_or(i64::MAX)
            .saturating_mul(UNITS_PER_SECOND);
        self.owed = self.owed.saturating_sub(units);
    }

    /// Sends the whole seconds owed as one `Away` when they reach a
    /// minute and no run is open.
    fn away_if_owed(&mut self) {
        let seconds = self.owed_seconds();
        if seconds < AWAY_AFTER_SECONDS || self.sim.world.away.is_some() {
            return;
        }
        let command = Command::Away { seconds };
        if self
            .sim
            .apply_to(&command, &mut rules::event::Discard)
            .is_ok()
        {
            self.forgive(seconds);
            self.ring.push(&command);
        }
    }

    /// Catch-up slices of the open run while `more` says they fit (at
    /// least one); the report when the run closes.
    fn catch_up(&mut self, out: &mut FrameOut, more: &mut dyn FnMut() -> bool) {
        while self.sim.world.away.is_some() && more() {
            let command = Command::CatchUp { steps: SLICE_STEPS };
            let mut sink = VecSink::new(VecSink::LIVE_CAP);
            if self.sim.apply_to(&command, &mut sink).is_err() {
                return;
            }
            self.ring.push(&command);
            for event in sink.events {
                if let Event::AwayOver(report) = event {
                    self.last_report = Some((*report).clone());
                    out.away_over = Some(*report);
                    self.save_due = true;
                }
            }
        }
    }

    /// The live ticks held through a catch-up, to play now; a minute or
    /// more of them is owed instead, for an `Away` next frame.
    fn release_held(&mut self) -> u64 {
        let held = std::mem::take(&mut self.held_steps);
        if held < AWAY_AFTER_SECONDS * STEPS_PER_SECOND {
            return held;
        }
        let units = i64::try_from(held)
            .unwrap_or(i64::MAX)
            .saturating_mul(UNITS_PER_STEP);
        self.owed = self.owed.saturating_add(units);
        0
    }

    /// Plays `steps` of live time, its events into `events`.
    fn advance(&mut self, mut steps: u64, events: &mut Vec<Event>) {
        while steps > 0 {
            let chunk = u32::try_from(steps).unwrap_or(u32::MAX);
            let command = Command::Advance { steps: chunk };
            let mut sink = VecSink::new(VecSink::LIVE_CAP);
            if self.sim.apply_to(&command, &mut sink).is_err() {
                return;
            }
            self.ring.push(&command);
            events.append(&mut sink.events);
            steps -= u64::from(chunk);
        }
    }

    /// The open run's steps simulated and credited.
    fn progress(&self) -> Option<(u64, u64)> {
        let run = self.sim.world.away.as_ref()?;
        Some((run.total.0 - run.left.0, run.total.0))
    }
}

/// Whether `command` asks for a save once it goes through: buying,
/// selling or locking in the bank, choosing a track (architecture §12).
fn saves_after(command: &Command) -> bool {
    matches!(
        command,
        Command::Shop(_) | Command::Bank(_) | Command::Track(_)
    )
}

#[cfg(test)]
mod tests;
