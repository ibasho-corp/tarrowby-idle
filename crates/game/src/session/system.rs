//! The game's hook for the system's events (architecture §12): the world
//! is saved, with the wall time, when the game is about to stop running
//! (`Suspend`, `QuitRequested`, `LowBattery`), and a save file the player
//! picked (or dropped on the window) is imported. The world lives in the
//! [`Shell`], which the hook reaches with `game.screen_mut`.
//!
//! A `Resume` needs nothing: the app forgets the time away, and the next
//! frame's wall-clock gap credits it ([`super::Session::frame`]).

use shuyi::platform::ChosenFile;
use shuyi::prelude::{Game, SystemEvent};

use crate::session::saves;
use crate::shell::Shell;
use crate::title::Title;
use crate::{Data, clock};

/// Hears `event`.
pub fn on_system(game: &mut Game<Data>, event: SystemEvent) {
    match event {
        SystemEvent::Suspend | SystemEvent::QuitRequested | SystemEvent::LowBattery => save(game),
        SystemEvent::FileChosen(ChosenFile::Picked { text, .. }) => import(game, &text),
        SystemEvent::FilesDropped(files) => {
            // The first dropped file that is a save's kind, if it is text.
            let text = files
                .iter()
                .find(|f| {
                    saves::IMPORT_EXTENSIONS
                        .iter()
                        .any(|e| f.name().ends_with(e))
                })
                .and_then(|f| std::str::from_utf8(f.bytes()).ok());
            if let Some(text) = text {
                import(game, text);
            }
        }
        _ => {}
    }
}

/// Saves the open world, if one is open.
fn save(game: &mut Game<Data>) {
    let now = clock::now_ms();
    let Some(write) = game
        .screen_mut::<Shell>()
        .map(|screen| screen.session_mut().prepare_save(now))
    else {
        return;
    };
    let result = saves::write(&mut game.ctx_mut().storage, &write);
    if let Some(screen) = game.screen_mut::<Shell>() {
        screen.saved(result);
    }
}

/// Imports the save `text`: it becomes the live save, and the open world
/// if one is open. Text that isn't a save changes nothing.
fn import(game: &mut Game<Data>, text: &str) {
    let now = clock::now_ms();
    let content = game.ctx().game.own.clone();
    let Ok((session, _notes)) = saves::import(&mut game.ctx_mut().storage, &content, text, now)
    else {
        return;
    };
    if let Some(screen) = game.screen_mut::<Shell>() {
        screen.replace(session);
    }
    if let Some(title) = game.screen_mut::<Title>() {
        title.refresh();
    }
}
