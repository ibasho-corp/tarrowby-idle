//! The game: its files in `files/`, embedded, which the engine reads as
//! its data ([`Data`]): the English text, the keys, the palette, the font
//! and its stages' own part. Its private files, a checkout of its private
//! repository in `private/files/` when the build had one, are laid over
//! them ([`PRIVATE`]). A release export builds it with `packed`: then
//! it embeds none of them, and reads the pack the export bakes of them beside
//! the program in their place. It opens on the title ([`title`]), which
//! starts the first of its stages ([`stages`]) if it has one, through the
//! flow that moves between them if it has more. [`game`] says all
//! the engine needs to know: `src/main.rs` runs it, and
//! `examples/tools.rs` hands it to the engine's tools. Who the game is,
//! its name, id and version, is `shuyi.ron`'s `app`, which
//! `cargo shuyi app-info` writes into [`app_info`].
//!
//! Its screens draw on one console of [`CONSOLE`]'s cells. Its UI is built
//! from [`fmt`] (numbers, skill,
//! quality, chances, coins and durations as text), [`shell::layout`] (the
//! shell's regions, from the buffer's size) and [`skin`] (palette roles, the
//! glyph skin's primitives and the picture skin over them, chosen at start
//! by [`skin::chosen`]): pages build plain views, and a skin paints them.
//!
//! The live world is a [`session::Session`], held by the shell
//! ([`shell::Shell`], the one screen while a world is loaded): the frames' ticks and the wall clock ([`clock`], which only the
//! binary installs) move its time, it saves itself in the player's storage
//! ([`session::saves`]), and the system hook saves it when the game is
//! about to stop ([`session::system`]).

pub mod app_info;
pub mod clock;
pub mod content_files;
pub mod credits;
pub mod fmt;
pub mod pages;
pub mod pointing;
pub mod session;
pub mod shell;
pub mod skin;
pub mod sound;
pub mod stages;
pub mod text;
pub mod title;
pub mod view;
pub mod window_guard;

use std::sync::OnceLock;

use shuyi::core::prelude::Made;
use shuyi::prelude::*;
use shuyi::ui::frame::console::ScaleMode;

use skin::ground::{Ground, SETTLE, turn_on};

/// The console every screen draws on: 160 × 45 cells of 8 × 16 pixels,
/// 1280 × 720 (`shuyi.ron`'s targets), Terminus 16. It is the fallback of
/// the architecture's 960 × 540 at 6 × 12 (ticket 0003): the Terminus 12
/// font that size needs is not in the repository yet. Nothing else names
/// the size: the shell's layout reads the buffer's ([`shell::layout`]), so
/// moving to 6 × 12 cells is this line, the targets and the font.
pub const CONSOLE: ConsoleSpec = ConsoleSpec::text(160, 45);

/// The game's files, embedded: `files/`, or an edition's own folder when
/// `cargo shuyi export --edition` builds one with a content root
/// (`build.rs`). A packed build embeds none ([`files`]).
// check-text: not player text, a folder
#[cfg(not(feature = "packed"))]
static FILES: Embedded = shuyi::files!("$SHUYI_FILES");

/// The game's private files, embedded (the engine's ADR-0111): the
/// checkout's `private/files/` when the build had one, laid over [`FILES`]
/// as a private layer, so a file there replaces the public one at its path;
/// else none, as for an edition with its own content root (`build.rs`). A
/// packed build embeds none: the pack holds them.
// check-text: not player text, a folder
#[cfg(not(feature = "packed"))]
static PRIVATE: Embedded = shuyi::files!("$SHUYI_PRIVATE_FILES");

/// The game's files as its layer, and why they couldn't be read if they
/// couldn't: embedded.
#[cfg(not(feature = "packed"))]
fn files() -> (Layer, Option<&'static str>) {
    // check-text: not player text, a folder
    (Layer::dir("files", FILES), None)
}

/// The game's files as its layer, and why they couldn't be read if they
/// couldn't: in a packed build, the pack beside the program
/// (`<package>.pack`), read once.
#[cfg(feature = "packed")]
fn files() -> (Layer, Option<&'static str>) {
    static PACK: OnceLock<Result<Layer, &'static str>> = OnceLock::new();
    let read = PACK.get_or_init(|| {
        let stamp = app_info::APP.pack_stamp();
        // check-text: not player text, the package's name
        let package = env!("CARGO_PKG_NAME");
        shuyi::app::pack_beside_program(package, &stamp)
            // check-text: not player text, a folder
            .map(|pack| pack.into_layer("files"))
            .map_err(|e| &*Box::leak(e.to_string().into_boxed_str()))
    });
    match read {
        Ok(layer) => (*layer, None),
        // check-text: not player text, a folder
        Err(why) => (Layer::table("files", &[]), Some(*why)),
    }
}

/// The game's data and state, which its screens share: the engine's, read
/// from `files/`, with the moves of `files/keymap.ron` as its actions
/// ([`stages::Action`]: `Travel` too where a door leads between two
/// stages), and its stages' own part.
pub type Data = BasicData<stages::Action, stages::Own>;

/// The game: who it is ([`app_info::APP`]: its name, and where the
/// player's settings and keys are kept), its files, its private files over
/// them, and its stages' part of them, its first screen, every screen it can show, the engine's modules
/// its features turn on (`Cargo.toml`), and its stages' record of its play
/// for a crash report, if they have one.
pub fn game() -> BasicGame<stages::Action, stages::Own> {
    let (files, unreadable) = files();
    let game = BasicGame::with_own(app_info::APP, files, stages::own, |_| {
        Box::new(title::Title::default())
    })
    .console(CONSOLE)
    // As large as the window has room for, until the player says otherwise:
    // a page in a browser is rarely a whole number of times the console (0640).
    .scale(ScaleMode::Fit)
    // The mouse alone plays it (ADR-0011).
    .no_controller()
    // Work goes on without the window's focus, silent (0514).
    .background(shuyi::ui::settings::Background::KEEP_RUNNING.muted())
    .screens(screens)
    .modules(|_| shuyi::enabled_modules())
    .on_system(session::system::on_system);
    // A packed build's pack holds its private files already.
    #[cfg(not(feature = "packed"))]
    // check-text: not player text, a folder
    let game = game.private(Layer::dir("private", PRIVATE));
    let game = match unreadable {
        Some(why) => game.files_unreadable(why),
        None => game,
    };
    match stages::crash_record() {
        Some(hook) => game.crash_record(hook),
        None => game,
    }
}

/// Whether this build holds the private files, for the tests alone: what only
/// those files have is passed over without them, as in the checks of a pull
/// request that can't read them.
pub fn has_private_files() -> bool {
    #[cfg(not(feature = "packed"))]
    return !PRIVATE.is_empty();
    // A packed build's pack holds them.
    #[cfg(feature = "packed")]
    true
}

/// Runs [`game`] in a window, as `src/main.rs` does with `run_game`.
///
/// The engine's loop is generic over the game's actions and data, so it is
/// compiled where `run_game` is first named with them. Naming it here, in
/// the library, compiles it with the game's code; a debug build's
/// `main.rs` then reuses that copy, and a change to `main.rs` rebuilds in
/// about a second. Without this function, every such rebuild compiles the
/// whole loop again (the engine's ticket 4221).
///
/// Whatever the binary alone sets up before the game runs goes here: the
/// wall clock ([`clock::MiniquadClock`]). Tools and tests build [`game`]
/// without it, so only ticks move their time.
pub fn run() {
    clock::install(Box::new(clock::MiniquadClock));
    turn_on(Ground::new(SETTLE).reading_aside());
    run_game(game());
}

/// What made this build, for its records and saves: the game's id and
/// version, and the fingerprint of the files it ships, computed once. A
/// record or a save keeps it in a `made` field, checked on reading.
pub fn made() -> Made {
    static MADE: OnceLock<Made> = OnceLock::new();
    MADE.get_or_init(|| {
        // check-text: not player text, the build's name in its records
        let build = format!("{} {}", app_info::APP.id, app_info::APP.version);
        Made::new(build, game().bundle().fingerprint())
    })
    .clone()
}

/// Every screen the game can show: the title, the live world's, the
/// game's menu and the credits over it and its stages'.
fn screens(ctx: &mut Ctx<Data>) -> Vec<Box<dyn Screen<Data>>> {
    let world = session::Session::new_game(ctx.game.own.clone(), title::FIXED_SEED);
    let mut screens: Vec<Box<dyn Screen<Data>>> = vec![
        Box::new(title::Title::default()),
        session::open(ctx, world),
        Box::new(shell::pause::PauseMenu::new(true)),
        Box::new(credits::CreditsScreen::default()),
    ];
    screens.extend(stages::screens(ctx));
    screens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_load() {
        let data = game().data().unwrap_or_else(|e| panic!("{e:?}"));
        // The public files' only pictures are their letters' pages, under
        // an open licence: every other is the private files' (the bought
        // art and the look's own).
        let letters = |path: &str| path.starts_with("fonts/");
        for path in data.images.images.keys().filter(|p| !letters(p)) {
            let shown = data.bundle.display_path(path);
            assert!(data.bundle.is_private(&shown), "{shown} is public");
        }
        crate::skin::chosen(&data).unwrap_or_else(|e| panic!("{e:?}"));
        let ctx = game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(ctx.console, CONSOLE);
    }

    /// The checkout of the private files, if the game has one.
    #[cfg(not(feature = "packed"))]
    fn checkout() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/files")
    }

    /// Every file under `dir`, by its path from it, `/`-separated.
    #[cfg(not(feature = "packed"))]
    fn files_under(dir: &std::path::Path, prefix: &str, out: &mut Vec<String>) {
        let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{prefix}{name}");
            if entry.path().is_dir() {
                files_under(&entry.path(), &format!("{path}/"), out);
            } else {
                out.push(path);
            }
        }
    }

    #[test]
    #[cfg(not(feature = "packed"))]
    fn the_private_files_are_the_checkouts() {
        let bundle = game().bundle();
        let checkout = checkout();
        // An edition with its own content root holds none; nor does a build
        // with no checkout.
        if option_env!("SHUYI_CONTENT").is_some() || !checkout.is_dir() {
            assert!(PRIVATE.is_empty(), "{PRIVATE:?}");
            return;
        }
        let mut paths = Vec::new();
        files_under(&checkout, "", &mut paths);
        for path in paths {
            let on_disk = std::fs::read(checkout.join(&path)).unwrap_or_default();
            assert!(
                bundle.bytes(&path).as_deref() == Some(&on_disk[..]),
                "private/files/{path} isn't the game's {path}: the build was made before the \
                 checkout, or before the file changed: run `cargo clean -p {}`",
                env!("CARGO_PKG_NAME")
            );
            assert!(bundle.is_private(&bundle.display_path(&path)), "{path}");
        }
    }

    /// Where the checkout holds files, no test passes by skipping what only they
    /// have. That they are there is for the action that checks them out: in CI a
    /// run of the repository's own fails without the key
    /// (`.github/actions/private-files`).
    #[test]
    #[cfg(not(feature = "packed"))]
    fn a_build_beside_the_private_files_says_it_has_them() {
        let checkout = checkout();
        // An edition with its own content root holds none.
        if option_env!("SHUYI_CONTENT").is_some() || !checkout.is_dir() {
            return;
        }
        let mut paths = Vec::new();
        files_under(&checkout, "", &mut paths);
        assert!(
            paths.is_empty() || has_private_files(),
            "private/files holds {} files and the build none of them",
            paths.len()
        );
    }

    #[test]
    fn the_build_is_stamped_with_its_files() {
        let made = made();
        assert_eq!(made.content, game().bundle().fingerprint());
        assert_eq!(made, Made::new(made.game.clone(), made.content));
        assert!(made.game.starts_with(app_info::APP.id), "{made:?}");
        assert!(made.game.ends_with(app_info::APP.version), "{made:?}");
    }
}
