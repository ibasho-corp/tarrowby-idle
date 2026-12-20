//! The wall clock: the one place the game reads the time of day
//! (architecture §13.2, §4.3).
//!
//! The engine hands a game no wall time: `SystemEvent::Resume` carries no
//! duration, the app forgets the time it was away, and the frame cap drops
//! a slow frame's steps (engine 2794 and research proposal P1;
//! `engine-notes.md`). An idle game needs that time, so the binary
//! installs [`MiniquadClock`] ([`crate::run`]), which reads
//! `miniquad::date::now()` as the engine's own backend does, on the
//! desktop and the web. The tools, the Harness and `play.ron` never
//! install one: [`now_ms`] is `None` there, and only the frames' ticks move
//! time, so every run of them is exact.
//!
//! The `f64` the system gives lives only in [`MiniquadClock::now_ms`].
//! Everything else counts whole milliseconds since the Unix epoch.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A source of wall time.
pub trait WallClock: Send + Sync + std::fmt::Debug {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// The system's clock, as the engine's backend reads it: JavaScript's
/// `Date.now()` on the web, the system time on the desktop.
#[derive(Debug, Clone, Copy, Default)]
pub struct MiniquadClock;

impl WallClock for MiniquadClock {
    fn now_ms(&self) -> u64 {
        millis(miniquad::date::now())
    }
}

/// Whole milliseconds of `seconds` since the epoch: 0 for a time the
/// system can't give (before the epoch, not a number).
fn millis(seconds: f64) -> u64 {
    Duration::try_from_secs_f64(seconds)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// A clock a test sets by hand.
#[derive(Debug, Default)]
pub struct FixedClock(pub AtomicU64);

impl FixedClock {
    /// A clock that reads `ms`.
    pub fn at(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }

    /// Sets it to `ms` (back in time too).
    pub fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::Relaxed);
    }

    /// Moves it `ms` on.
    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::Relaxed);
    }
}

impl WallClock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// The installed clock, if the binary installed one.
static CLOCK: OnceLock<Box<dyn WallClock>> = OnceLock::new();

/// Installs `clock` as the game's wall clock, once: `false` when one was
/// installed already (which stays). Only the binary calls it
/// ([`crate::run`]).
pub fn install(clock: Box<dyn WallClock>) -> bool {
    CLOCK.set(clock).is_ok()
}

/// The wall time now, in milliseconds since the Unix epoch: `None` where
/// no clock is installed (the tools, the Harness, `play.ron`), where only
/// ticks move time.
pub fn now_ms() -> Option<u64> {
    CLOCK.get().map(|clock| clock.now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_become_whole_milliseconds() {
        assert_eq!(millis(1.5), 1_500);
        assert_eq!(millis(1_766_000_000.123_4), 1_766_000_000_123);
        assert_eq!(millis(0.0), 0);
        assert_eq!(millis(-3.0), 0);
        assert_eq!(millis(f64::NAN), 0);
        assert_eq!(millis(f64::INFINITY), 0);
    }

    #[test]
    fn a_fixed_clock_moves_only_when_told() {
        let clock = FixedClock::at(1_000);
        assert_eq!(clock.now_ms(), 1_000);
        clock.advance(500);
        assert_eq!(clock.now_ms(), 1_500);
        clock.set(200);
        assert_eq!(clock.now_ms(), 200);
    }

    #[test]
    fn tests_run_without_a_clock() {
        // Nothing in a test installs one: only ticks move time.
        assert_eq!(now_ms(), None);
    }

    /// Every `.rs` file under `dir`.
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn only_this_file_reads_the_wall_time() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        // Spelled in pieces, so this file's own test doesn't match them.
        let reads = [
            ["date", "::now"].concat(),
            ["System", "Time"].concat(),
            ["Instant", "::now"].concat(),
        ];
        for file in files {
            if file.ends_with("clock.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for read in &reads {
                assert!(!text.contains(read.as_str()), "{}: {read}", file.display());
            }
        }
    }

    #[test]
    fn the_system_clock_reads_after_the_epoch() {
        assert!(MiniquadClock.now_ms() > 1_600_000_000_000);
    }
}
