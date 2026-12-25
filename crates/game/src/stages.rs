//! The game's stages, in the order its template's answers picked them.
//! `shuyi new` wrote this file from the parts it was made with: the title
//! starts the first ([`start`]: a new world in the shell), and a stage's
//! own part of the game's data is its field of [`Own`].

use shuyi::prelude::*;

/// The game's actions: the engine's six moves, which its menus take and a
/// keymap must bind, and none of its own. The game is played with the mouse
/// alone (ADR-0011): the world's screen reacts to none of them.
pub use shuyi::prelude::UiAction as Action;

use crate::Data;

/// The stages' ids, in the order picked: none yet.
// One line, however many: the ids are the parts' own.
#[rustfmt::skip]
pub fn names() -> &'static [&'static str] {
    &[]
}

/// The game's own part of its data: the built content (the rules'
/// skills, items, actions and their text), shared with every `Sim`.
pub type Own = std::sync::Arc<rules::Content>;

/// Reads the content from the game's files ([`crate::content_files`]):
/// every problem of every content file, or the content.
pub fn own(bundle: &Bundle) -> Result<Own, Vec<ContentError>> {
    crate::content_files::build_once(bundle).map(std::sync::Arc::new)
}

/// The title's line that says how to play: none, with no stage.
pub fn play(_: &Ctx<Data>) -> Option<shuyi::prelude::text::StyledText> {
    None
}

/// The screen the title's New game starts: the shell, on a new world made
/// with a seed from the wall clock (the title's fixed seed with no clock:
/// the tools, the Harness), saved at once.
pub fn start(ctx: &mut Ctx<Data>) -> Option<Box<dyn Screen<Data>>> {
    let now = crate::clock::now_ms();
    let seed = now.unwrap_or(crate::title::FIXED_SEED);
    let mut session = crate::session::Session::new_game(ctx.game.own.clone(), seed);
    let result = crate::session::saves::write(&mut ctx.storage, &session.prepare_save(now));
    crate::shell::guide::Kept::default().write(ctx);
    let mut shell = crate::session::open(ctx, session);
    shell.saved(result);
    Some(shell)
}

/// Every screen the stages can show, for the check that the game's
/// controls fit each target: none.
pub fn screens(_: &mut Ctx<Data>) -> Vec<Box<dyn Screen<Data>>> {
    Vec::new()
}

/// The game's record of its play for a crash report: the live world's
/// recent log ([`crate::session::ring`]).
pub fn crash_record() -> Option<shuyi::platform::CrashRecord<Data>> {
    Some(crate::session::ring::crash_record)
}

/// The game's tools: the engine's, for a game on the short path, with
/// the shell's view as the scene while a world is open (`play.ron` reads
/// it at `/scene/data/...`).
#[cfg(feature = "tools")]
pub fn tools() -> shuyi_cli::BasicTools<Action, Own> {
    use crate::shell::Shell;
    use crate::view::ShellView;
    // check-text: not player text, the scene's kind
    shuyi_cli::BasicTools::new(crate::game())
        .with_scene::<Shell, ShellView>("idle shell", |shell| (String::new(), shell.view().clone()))
}
