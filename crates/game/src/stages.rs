//! The game's stages, in the order its template's answers picked them.
//! `shuyi new` wrote this file from the parts it was made with: the title
//! starts the first ([`start`]), and a stage's own part of the game's data
//! is its field of [`Own`].

use shuyi::prelude::*;

/// The game's actions: the engine's six moves and the game's own
/// shortcuts ([`crate::actions`]).
pub use crate::actions::Action;

use crate::Data;

/// The stages' ids, in the order picked: none yet.
// One line, however many: the ids are the parts' own.
#[rustfmt::skip]
pub fn names() -> &'static [&'static str] {
    &[]
}

/// The stages' own parts of the game's data: none.
pub type Own = ();

/// Reads the stages' own parts from the game's files.
pub fn own(_: &Bundle) -> Result<Own, Vec<ContentError>> {
    Ok(())
}

/// The title's line that says how to play: none, with no stage.
pub fn play(_: &Ctx<Data>) -> Option<shuyi::prelude::text::StyledText> {
    None
}

/// The screen the title starts: none.
pub fn start(_: &mut Ctx<Data>) -> Option<Box<dyn Screen<Data>>> {
    None
}

/// Every screen the stages can show, for the check that the game's
/// controls fit each target: none.
pub fn screens(_: &mut Ctx<Data>) -> Vec<Box<dyn Screen<Data>>> {
    Vec::new()
}

/// The game's record of its play for a crash report: none.
pub fn crash_record() -> Option<shuyi::platform::CrashRecord<Data>> {
    None
}

/// The game's tools: the engine's, for a game on the short path. A
/// stage adds what it has with `BasicTools`' builder: its scene
/// (`with_scene`), its events (`with_events`), a `--seed` (`with_seed`),
/// the replay of its `TickRecord` (`with_replay`) and its look on a
/// one-bit screen (`with_one_bit`).
#[cfg(feature = "tools")]
pub fn tools() -> shuyi_cli::BasicTools<Action, Own> {
    shuyi_cli::BasicTools::new(crate::game())
}
