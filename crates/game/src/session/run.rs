//! How a run of the game ends, in the engine's log (ticket 0655), so that a
//! game that is gone can be told from one that was closed.
//!
//! The head of the save ([`SaveHead`]) says how the open world stands
//! ([`Run`]) and what page was shown: `Open` with every save, and how it was
//! left as it is left. The title reads it as a run starts, and logs a last run
//! that never said it was over ([`last`]). The end of this run
//! ([`over`]) and a long time without a frame ([`stalled`]) are logged as they
//! happen. A crash the program notices is the engine's: it writes a report.
//!
//! The lines are warnings, for a release build keeps no lesser ones
//! (`engine-notes.md`). They name ids and times only. Where the game can't be
//! quit (the web), nobody hears of its end, so there is no word of the last.

use serde::{Deserialize, Serialize};
use shuyi::prelude::Ctx;
use shuyi::ui::log::{LogCategory, LogLevel};

use super::STEPS_PER_SECOND;
use super::saves::SaveHead;
use crate::Data;

/// How the open world a save is of stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Run {
    /// Nothing says: a head from before there was a word for it.
    #[default]
    Unsaid,
    /// It is played: still, or till the run ended without a word.
    Open,
    /// The player went to the title.
    Title,
    /// The player quit from the menu.
    Quit,
    /// The window was asked to close: by its button, by Alt+F4 or by the
    /// system, which the engine doesn't tell apart.
    Asked,
}

impl Run {
    /// Whether nothing is said of it.
    pub fn unsaid(&self) -> bool {
        *self == Run::Unsaid
    }
}

/// A frame this long after the last, in milliseconds, is logged.
pub const STALL_MS: u64 = 5_000;

/// Writes `line` in the log.
pub fn log(ctx: &mut Ctx<Data>, line: String) {
    ctx.log(LogLevel::Warn, LogCategory::Game, line);
}

/// What the log says, as a run starts, of the run that wrote `head`: nothing if
/// it said how it ended. It may still be open: a window under its menu saves
/// nothing, however long it stands there.
// check-text: not player text, the log's words
pub fn last(head: &SaveHead) -> Option<String> {
    if head.run != Run::Open {
        return None;
    }
    let or_none = |id: &str| if id.is_empty() { "none" } else { id }.to_owned();
    let when = stamp(head.saved_at_ms);
    let page = or_none(&head.page);
    let work = or_none(head.doing.as_deref().unwrap_or_default());
    let minutes = head.played_steps / STEPS_PER_SECOND / 60;
    Some(format!(
        "the last run ended without closing, or is open in another window: last saved {when}, \
         page {page}, work {work}, {minutes} minutes played"
    ))
}

/// What the log says as this run ends by `run`, `gap_ms` after the last frame
/// if that was long.
// check-text: not player text, the log's words
pub fn over(run: Run, gap_ms: Option<u64>) -> String {
    let how = match run {
        Run::Asked => "the window was asked to close (its button, Alt+F4 or the system)",
        _ => "the player quit",
    };
    let late = gap_ms.filter(|gap| *gap >= STALL_MS);
    let late = late.map_or_default(|gap| format!(", {} after the last frame", seconds(gap)));
    format!("this run ends: {how}{late}")
}

/// What the log says of a frame `gap_ms` after the last, if that is long.
// check-text: not player text, the log's words
pub fn stalled(gap_ms: Option<u64>) -> Option<String> {
    let gap = gap_ms.filter(|gap| *gap >= STALL_MS)?;
    let gap = seconds(gap);
    Some(format!(
        "no frame for {gap}: the computer slept or was too busy"
    ))
}

/// `ms` as seconds with a tenth.
fn seconds(ms: u64) -> String {
    format!("{}.{}s", ms / 1_000, ms % 1_000 / 100)
}

/// The day and time `ms` after the Unix epoch, in UTC.
fn stamp(ms: u64) -> String {
    if ms == 0 {
        // check-text: not player text, the log's words
        return "at an unknown time".to_owned();
    }
    let secs = ms / 1_000;
    // The civil calendar, in years that begin in March.
    let days = secs / 86_400 + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = from_march % 12 + 3;
    let month = if month > 12 { month - 12 } else { month };
    let year = year + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (secs / 3_600 % 24, secs / 60 % 60, secs % 60);
    // check-text: not player text, the log's words
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_is_the_calendars() {
        assert_eq!(stamp(1_798_177_359_086), "2026-12-25 05:42:39 UTC");
        assert_eq!(stamp(951_782_400_000), "2000-02-29 00:00:00 UTC");
        assert_eq!(stamp(1_000), "1970-01-01 00:00:01 UTC");
        assert_eq!(stamp(1_735_689_599_000), "2024-12-31 23:59:59 UTC");
        assert_eq!(stamp(1_772_323_200_000), "2026-03-01 00:00:00 UTC");
    }

    #[test]
    fn only_a_run_that_never_ended_is_told_of() {
        let head = |run| SaveHead {
            run,
            saved_at_ms: 1_798_177_359_086,
            played_steps: 14_080_652,
            // check-text: not player text, ids
            page: "woodcutting".to_owned(),
            doing: Some("fell_hornbeam".to_owned()),
            ..SaveHead::default()
        };
        for run in [Run::Unsaid, Run::Title, Run::Quit, Run::Asked] {
            assert_eq!(last(&head(run)), None, "{run:?}");
        }
        let line = last(&head(Run::Open)).unwrap();
        assert_eq!(
            line,
            "the last run ended without closing, or is open in another window: last saved \
             2026-12-25 05:42:39 UTC, page woodcutting, work fell_hornbeam, 3911 minutes played"
        );
    }

    #[test]
    fn a_long_frame_is_told_of_and_so_is_an_end_after_one() {
        assert_eq!(stalled(None), None);
        assert_eq!(stalled(Some(STALL_MS - 1)), None);
        assert!(stalled(Some(10_490)).unwrap().contains("10.4s"));
        assert!(over(Run::Asked, Some(10_490)).ends_with("10.4s after the last frame"));
        assert_eq!(over(Run::Quit, Some(16)), "this run ends: the player quit");
    }
}
