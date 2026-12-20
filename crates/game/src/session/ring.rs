//! The recent log (architecture §13.3, §15): the world's save text at a
//! checkpoint and every command sent since, so a crash report replays
//! the last minutes of play. The engine's `History` keeps every command
//! forever, which a game played for months can't (research proposal P4);
//! this keeps ten minutes of play at most.
//!
//! Consecutive `Advance`s merge into one: the split law makes one long
//! `Advance` the same as the frames' short ones, so a record of a whole
//! idle hour is a few commands long.

use rules::Command;
use serde::Serialize;
use shuyi::prelude::Game;

use crate::Data;
use crate::session::screen::SessionScreen;

/// Steps of play between checkpoints: ten minutes.
pub const ROLL_STEPS: u64 = 10 * 60 * 60;

/// A checkpoint and the commands since.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentLog {
    checkpoint: String,
    commands: Vec<Command>,
    since: u64,
}

/// A crash report's record: what [`RecentLog::record`] writes.
#[derive(Serialize)]
struct Record<'a> {
    checkpoint: &'a str,
    commands: &'a [Command],
}

impl RecentLog {
    /// A log from the save text `checkpoint`, with no command yet.
    pub fn new(checkpoint: String) -> Self {
        Self {
            checkpoint,
            ..Self::default()
        }
    }

    /// Adds `command`, merging an `Advance` into the `Advance` before it.
    pub fn push(&mut self, command: &Command) {
        if let (Command::Advance { steps: more }, Some(Command::Advance { steps })) =
            (command, self.commands.last_mut())
            && let Some(sum) = steps.checked_add(*more)
        {
            *steps = sum;
            return;
        }
        self.commands.push(command.clone());
    }

    /// Counts `ticks` of play: whether a new checkpoint is due.
    pub fn tick(&mut self, ticks: u32) -> bool {
        self.since = self.since.saturating_add(u64::from(ticks));
        self.since >= ROLL_STEPS
    }

    /// Starts again from the save text `checkpoint`.
    pub fn roll(&mut self, checkpoint: String) {
        self.checkpoint = checkpoint;
        self.commands.clear();
        self.since = 0;
    }

    /// The checkpoint's save text.
    pub fn checkpoint(&self) -> &str {
        &self.checkpoint
    }

    /// The commands since the checkpoint, oldest first.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// The record as RON text: the checkpoint and the commands.
    pub fn record(&self) -> String {
        let record = Record {
            checkpoint: &self.checkpoint,
            commands: &self.commands,
        };
        // Plain data: RON writes every value of it.
        ron::to_string(&record).unwrap_or_default()
    }
}

/// The game's record of its play for a crash report: the open world's
/// recent log, or none on the title.
pub fn crash_record(game: &Game<Data>) -> Option<String> {
    game.screen::<SessionScreen>()
        .map(|screen| screen.session().ring.record())
}

#[cfg(test)]
mod tests {
    use rules::state::Until;
    use rules::{ActionId, Command};

    use super::*;

    #[test]
    fn advances_merge_and_other_commands_split_them() {
        let mut log = RecentLog::new(String::new());
        log.push(&Command::Advance { steps: 1 });
        log.push(&Command::Advance { steps: 2 });
        log.push(&Command::Stop);
        log.push(&Command::Advance { steps: 3 });
        log.push(&Command::Advance { steps: 4 });
        assert_eq!(
            log.commands(),
            [
                Command::Advance { steps: 3 },
                Command::Stop,
                Command::Advance { steps: 7 },
            ]
        );
    }

    #[test]
    fn an_advance_that_would_overflow_starts_a_new_one() {
        let mut log = RecentLog::new(String::new());
        log.push(&Command::Advance { steps: u32::MAX });
        log.push(&Command::Advance { steps: 1 });
        assert_eq!(log.commands().len(), 2);
    }

    #[test]
    fn catch_up_slices_stay_apart() {
        let mut log = RecentLog::new(String::new());
        log.push(&Command::CatchUp { steps: 10 });
        log.push(&Command::CatchUp { steps: 10 });
        assert_eq!(log.commands().len(), 2);
    }

    #[test]
    fn a_roll_is_due_every_ten_minutes_of_play_and_clears_the_commands() {
        let mut log = RecentLog::new("a".to_owned());
        log.push(&Command::Start {
            action: ActionId(0),
            target: None,
            until: Until::Forever,
        });
        assert!(!log.tick(u32::try_from(ROLL_STEPS - 1).unwrap()));
        assert!(log.tick(1));
        log.roll("b".to_owned());
        assert_eq!(log.checkpoint(), "b");
        assert_eq!(log.commands(), []);
        assert!(!log.tick(1));
    }

    #[test]
    fn the_record_holds_the_checkpoint_and_the_commands() {
        let mut log = RecentLog::new("(version: 1)".to_owned());
        log.push(&Command::Advance { steps: 5 });
        let record = log.record();
        assert!(record.contains("(version: 1)"), "{record}");
        assert!(record.contains("Advance"), "{record}");
    }
}
