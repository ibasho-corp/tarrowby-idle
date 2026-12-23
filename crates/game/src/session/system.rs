//! The game's hook for the system's events (architecture §12): the world
//! is saved, with the wall time, when the game is about to stop running
//! (`Suspend`, `QuitRequested`, `LowBattery`) or the player turns to another
//! window; a save file the player picked (or dropped on the window) is
//! imported, after a question where it would replace a game; and where an
//! exported save went is told. Every answer about a file is said, the bad ones
//! too. The world lives in the
//! [`Shell`], which the hook reaches with `game.screen_mut`.
//!
//! A `Resume` needs nothing: the app forgets the time away, and the next
//! frame's wall-clock gap credits it ([`super::Session::frame`]).

use rules::save::SaveError;
use shuyi::platform::{ChosenFile, Offered};
use shuyi::prelude::{Game, SystemEvent};

use crate::pages::settings::Notice;
use crate::session::{STEPS_PER_SECOND, Session, saves};
use crate::shell::Shell;
use crate::title::Title;
use crate::{Data, clock};

/// Hears `event`.
pub fn on_system(game: &mut Game<Data>, event: SystemEvent) {
    match event {
        SystemEvent::Suspend
        | SystemEvent::QuitRequested
        | SystemEvent::LowBattery
        | SystemEvent::FocusLost => save(game),
        SystemEvent::FileChosen(chosen) => {
            // The page asked for a file: it has its answer.
            notice(game, None);
            match chosen {
                ChosenFile::Picked { text, .. } => offer_import(game, text),
                ChosenFile::Cancelled => {}
                _ => leave(game, Mail::Say(NOT_A_SAVE)),
            }
        }
        SystemEvent::FilesDropped(files) => {
            // The first dropped file that is a save's kind, if it is text.
            let is_save = |name: &str| {
                let name = name.to_ascii_lowercase();
                saves::IMPORT_EXTENSIONS.iter().any(|e| name.ends_with(e))
            };
            let file = files.iter().find(|f| is_save(f.name()));
            let text = file.and_then(|f| std::str::from_utf8(f.bytes()).ok());
            match text {
                Some(text) => offer_import(game, text.to_owned()),
                None => leave(game, Mail::Say(NOT_A_SAVE)),
            }
        }
        SystemEvent::FileOffered(went) => notice(
            game,
            Some(match went {
                Offered::Written(path) => {
                    let name = path.rsplit(['/', '\\']).next().unwrap_or(&path);
                    Notice::Exported(name.to_owned())
                }
                Offered::Downloaded => Notice::Downloaded,
                _ => Notice::ExportFailed,
            }),
        ),
        _ => {}
    }
}

/// The text key of what is said of a file that isn't a save this build
/// reads.
// check-text: not player text, a text key
const NOT_A_SAVE: &str = "import.not_a_save";

/// Has the settings page say `notice`.
fn notice(game: &mut Game<Data>, notice: Option<Notice>) {
    if let Some(screen) = game.screen_mut::<Shell>() {
        screen.ui_mut().notice = notice;
    }
}

/// What the hook leaves for the screen shown, which reads it at its next
/// frame, with the game's text at hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mail {
    /// Says the line of this text key.
    Say(&'static str),
    /// A save file to import, which reads.
    Import {
        /// The seconds played in it.
        played: u64,
        /// Its text.
        text: String,
    },
}

/// Leaves `mail` with the open world, or with the title.
fn leave(game: &mut Game<Data>, mail: Mail) {
    if let Some(screen) = game.screen_mut::<Shell>() {
        screen.mail.push(mail);
    } else if let Some(title) = game.screen_mut::<Title>() {
        title.mail.push(mail);
    }
}

/// Saves the open world, if one is open.
fn save(game: &mut Game<Data>) {
    let now = clock::now_ms();
    let Some(write) = game
        .screen_mut::<Shell>()
        .map(|screen| screen.prepare_save(now))
    else {
        return;
    };
    let result = saves::write(&mut game.ctx_mut().storage, &write);
    if let Some(screen) = game.screen_mut::<Shell>() {
        screen.saved(result);
    }
}

/// Checks the save `text` and leaves it for the screen, which asks before it
/// replaces a game. Text that isn't a save changes nothing, and that is said.
fn offer_import(game: &mut Game<Data>, text: String) {
    let content = game.ctx().game.own.clone();
    let mail = match Session::load(content, &text, None) {
        Ok((session, _)) => Mail::Import {
            played: session.sim.world.now.0 / STEPS_PER_SECOND,
            text,
        },
        Err(why) => Mail::Say(refused(&why)),
    };
    leave(game, mail);
}

/// The text key of why the save couldn't be imported.
// check-text: not player text, text keys
const fn refused(why: &SaveError) -> &'static str {
    match why {
        SaveError::Newer { .. } => "import.newer",
        SaveError::TooOld { .. } | SaveError::Unreadable(_) => NOT_A_SAVE,
    }
}
