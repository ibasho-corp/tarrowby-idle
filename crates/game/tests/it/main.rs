//! The game played through the engine's Harness, and through its tools
//! (the tool contract). Key names here are the Harness's test-script
//! names, input to a test, not game code.

mod bank;
mod combat;
mod look;
mod modal;
mod pages;
mod picture;
mod recovery;
mod sheets;
mod shell;

use std::path::Path;

use game::session::{Session, saves};
use game::shell::Shell;
use game::title::{Row, Title, TitleView};
use shuyi::platform::ChosenFile;
use shuyi::prelude::audio::{AudioConfig, format_problem, playable};
use shuyi::prelude::test::{Harness, Stamps};
use shuyi::prelude::text::{StyledText, TextRole};
use shuyi::prelude::{Cell, GameData, GlyphBuffer, Rgb, Screen, SystemEvent};
use shuyi::ui::frame::color::KEY;
use shuyi_cli::prelude::{
    BasicTools, CheckInput, Event, GameTools, PlaytestInput, Project, RunInput, check,
    engine_profiles, keys, run, targets,
};

/// The engine's tools for the game: `game::stages::tools` gives its
/// stages' own on top of them.
fn tools() -> BasicTools<game::stages::Action, game::stages::Own> {
    BasicTools::new(game::game())
}

/// The game in the Harness.
type H = Harness<game::Data>;

/// What the title shows in `h`.
fn title_view(h: &H) -> TitleView {
    let title = h
        .screen::<Title>()
        .unwrap_or_else(|| panic!("no title: {:?}", h.screens()));
    title.view(h.ctx())
}

/// The rows of the title's menu in `h`.
fn title_rows_of(h: &H) -> Vec<Row> {
    Title::menu(h.ctx())
        .items()
        .iter()
        .map(|i| i.value)
        .collect()
}

#[test]
fn the_title_shows_the_games_name_and_cancel_leaves() {
    let mut h = game::game().harness();
    assert_eq!(h.screens(), ["title"]);
    let view = title_view(&h);
    assert!(h.snapshot().contains(&view.title), "{}", h.snapshot());
    assert!(!view.help.is_empty(), "{:?}", view.help);
    assert_eq!(title_rows_of(&h), [Row::NewGame, Row::Options, Row::Quit]);
    for item in &view.menu.items {
        let label = h.ctx().label(&item.label);
        assert!(h.snapshot().contains(&label), "{label}: {}", h.snapshot());
    }
    h.keys("Backspace");
    assert!(h.quit_requested());
}

/// The text of `line`'s key spans, and of the cells of row `y` of `buf`
/// painted in `key`: the same, if the line's keys stand out.
fn keys_and_key_cells(line: &StyledText, buf: &GlyphBuffer, y: i32, key: Rgb) -> (String, String) {
    let keys = line
        .spans()
        .iter()
        .filter(|span| matches!(span.role, Some(TextRole::Key | TextRole::Arrows)))
        .map(|span| span.text.as_str())
        .collect();
    let cells = (0..i32::from(buf.width()))
        .filter_map(|x| buf.get(x, y))
        .filter(|cell| cell.fg == key)
        .map(|cell| cell.glyph)
        .collect();
    (keys, cells)
}

#[test]
fn the_titles_help_paints_its_keys_in_the_palettes_key_colour() {
    let h = game::game().harness();
    let ctx = h.ctx();
    let key = ctx.palette.lookup(KEY).expect("the palette names `key`");
    let view = title_view(&h);
    let black = Rgb::new(0, 0, 0);
    let mut buf = GlyphBuffer::new(60, 24, Cell::new(' ', black, black));
    Title::default().draw(ctx, &mut buf);
    let (keys, cells) = keys_and_key_cells(&view.help, &buf, 23, key);
    assert!(!keys.is_empty(), "{:?}", view.help);
    assert_eq!(cells, keys);
}

/// The title drawn on a console of `cols × rows`, and the row each of its
/// lines is on (the name, the subtitle, each row of the menu, the help),
/// `None` for a line the buffer doesn't show whole.
fn title_rows(cols: u16, rows: u16) -> Vec<Option<i32>> {
    let h = game::game().harness();
    let ctx = h.ctx();
    let view = title_view(&h);
    let black = Rgb::new(0, 0, 0);
    let mut buf = GlyphBuffer::new(cols, rows, Cell::new(' ', black, black));
    Title::default().draw(ctx, &mut buf);
    let row_text = |y: i32| -> String {
        (0..i32::from(cols))
            .filter_map(|x| buf.get(x, y))
            .map(|cell| cell.glyph)
            .collect()
    };
    let mut lines = vec![view.title.clone(), view.subtitle.clone()];
    lines.extend(view.menu.items.iter().map(|i| ctx.label(&i.label)));
    lines.push(view.help.plain());
    lines
        .iter()
        .map(|line| (0..i32::from(rows)).find(|&y| row_text(y).contains(line.as_str())))
        .collect()
}

#[test]
fn the_title_keeps_its_rows_on_the_default_console() {
    // The box, the subtitle, the menu's three rows in its box, the help.
    assert_eq!(
        title_rows(48, 24),
        [Some(7), Some(10), Some(13), Some(14), Some(15), Some(23)]
    );
}

#[test]
fn every_line_of_the_title_is_inside_a_console_of_15_rows() {
    let rows = title_rows(50, 15);
    assert!(rows.iter().all(Option::is_some), "{rows:?}");
    assert_eq!(rows.last(), Some(&Some(14)), "{rows:?}");
}

#[test]
fn the_title_quits_only_where_the_game_can() {
    let profiles = engine_profiles().unwrap();
    let mut h = game::game().harness().as_target(&profiles["web"].profile);
    assert_eq!(title_rows_of(&h), [Row::NewGame, Row::Options]);
    let help = title_view(&h).help.plain();
    assert_eq!(help, h.ctx().text_styled("title.help", &[]).plain());
    h.keys("Backspace");
    assert!(!h.quit_requested());
    assert_eq!(h.screens(), ["title"]);

    let mut h = game::game()
        .harness()
        .as_target(&profiles["desktop"].profile);
    assert_eq!(title_rows_of(&h), [Row::NewGame, Row::Options, Row::Quit]);
    let help = title_view(&h).help.plain();
    assert_eq!(help, h.ctx().text_styled("title.help_quit", &[]).plain());
    h.keys("Backspace");
    assert!(h.quit_requested());
}

#[test]
fn options_opens_the_engines_options_and_cancel_comes_back() {
    let mut h = game::game().harness();
    h.keys("Down Enter");
    assert_eq!(h.screens(), ["title", "options"]);
    h.keys("Backspace");
    assert_eq!(h.screens(), ["title"]);
}

#[test]
fn new_game_opens_the_world_and_saves_it() {
    let mut h = game::game().harness();
    assert_eq!(saves::head(&h.ctx().storage), None);
    h.keys("Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    let head = saves::head(&h.ctx().storage).expect("New game saves");
    assert_eq!(head.played_steps, 0);
    // Without a clock only ticks move time: a second of frames.
    h.steps(60);
    let world = &h.screen::<Shell>().unwrap().session().sim.world;
    assert!(world.away.is_none());
    assert!(world.now.0 >= 60, "{:?}", world.now);
}

#[test]
fn continue_loads_the_game_cancel_saved() {
    let mut h = game::game().harness();
    h.keys("Enter");
    h.steps(90);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    // Cancel saves and pauses; the pause menu's second row goes back to
    // the title, saving again.
    h.keys("Backspace");
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
    h.keys("Down Enter");
    assert_eq!(h.screens(), ["title"]);
    // The frame of the press played its tick before the save.
    let head = saves::head(&h.ctx().storage).unwrap();
    assert!(head.played_steps > played.0, "{head:?}");
    assert_eq!(
        title_rows_of(&h),
        [Row::Continue, Row::NewGame, Row::Options, Row::Quit]
    );
    let note = title_view(&h).menu.items[0].note.clone().unwrap();
    assert_ne!(note, "");
    h.keys("Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    let session = h.screen::<Shell>().unwrap().session();
    assert!(session.sim.world.now.0 >= played.0);
}

#[test]
fn new_game_over_a_save_asks_first() {
    let mut h = game::game().harness();
    h.keys("Enter");
    h.steps(30);
    h.keys("Backspace Down Enter");
    let saved = saves::head(&h.ctx().storage).unwrap();
    // Continue is first: Down to New game, then no.
    h.keys("Down Enter");
    assert!(title_view(&h).asking.is_some());
    h.keys("Backspace");
    assert!(title_view(&h).asking.is_none());
    assert_eq!(h.screens(), ["title"]);
    assert_eq!(saves::head(&h.ctx().storage), Some(saved));
    // Yes: a new world, saved at once.
    h.keys("Enter Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    assert_eq!(saves::head(&h.ctx().storage).unwrap().played_steps, 0);
}

#[test]
fn the_system_hook_saves_on_suspend_and_imports_a_picked_save() {
    let mut h = game::game().harness();
    h.keys("Enter");
    h.steps(45);
    h.system(SystemEvent::Suspend);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    assert_eq!(
        saves::head(&h.ctx().storage).unwrap().played_steps,
        played.0
    );
    let content = h.ctx().game.own.clone();
    let mut other = Session::new_game(content, 42);
    other.frame(600, None);
    let text = other.save_text(None);
    h.system(SystemEvent::FileChosen(ChosenFile::picked(
        "save.ron", text,
    )));
    let world = &h.screen::<Shell>().unwrap().session().sim;
    assert_eq!(world.hash(), other.sim.hash());
    assert_eq!(saves::head(&h.ctx().storage).unwrap().played_steps, 600);
    // A file that isn't a save changes nothing.
    h.system(SystemEvent::FileChosen(ChosenFile::picked("x.ron", "no")));
    let world = &h.screen::<Shell>().unwrap().session().sim;
    assert_eq!(world.hash(), other.sim.hash());
}

#[test]
fn the_crash_record_is_the_open_worlds_recent_log() {
    let mut h = game::game().harness();
    assert_eq!(game::session::ring::crash_record(h.game()), None);
    h.keys("Enter");
    h.steps(10);
    let record = game::session::ring::crash_record(h.game()).unwrap();
    assert!(record.contains("Advance"), "{record}");
}

#[test]
fn a_save_offered_is_the_worlds_text() {
    let mut h = game::game().harness();
    h.keys("Enter");
    let text = h.screen::<Shell>().unwrap().session().save_text(None);
    let session = Session::load(h.ctx().game.own.clone(), &text, None)
        .unwrap()
        .0;
    saves::offer(h.ctx_mut(), &session, None);
    h.steps(1);
    assert!(
        h.offered()
            .iter()
            .any(|(name, t)| name == saves::EXPORT_NAME && *t == text),
        "{:?}",
        h.offered().iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
}

#[test]
fn every_sound_the_menus_play_is_in_the_manifest_and_plays() {
    let data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let bundle = game::game().bundle();
    let config = AudioConfig::DEFAULT;
    let cues = [
        config.move_cue,
        config.select_cue,
        config.cancel_cue,
        config.denied_cue,
        config.cursor_cue,
    ];
    for cue in cues {
        let sound = data.audio_manifest().sounds.get(cue);
        let sound = sound.unwrap_or_else(|| panic!("files/audio.ron has no cue `{cue}`"));
        assert!(!sound.files.is_empty(), "{cue}");
        for file in &sound.files {
            // What the platform plays: a sound effect rendered to a WAV.
            let bytes = playable(file, bundle.bytes(file));
            let bytes = bytes.unwrap_or_else(|| panic!("{cue}: no file {file}"));
            assert_eq!(format_problem(file, &bytes), None, "{cue}: {file}");
        }
    }
}

#[test]
fn check_finds_no_error_in_the_files() {
    let answer = check(&tools(), &CheckInput::default());
    assert!(answer.ok, "{answer:?}");
    let answer = check(&game::stages::tools(), &CheckInput::default());
    assert!(answer.ok, "{answer:?}");
    // The text is checked against the font atlas too.
    assert!(
        !answer.limits.iter().any(|l| l.contains("font atlas")),
        "{:?}",
        answer.limits
    );
}

#[test]
fn run_says_the_game_quit_and_the_title_has_no_scene() {
    let mut input = RunInput::default();
    input.script = keys("Backspace");
    input.frames = 3;
    let answer = run(&tools(), &input);
    assert!(answer.ok, "{answer:?}");
    let out = answer.result.as_ref().unwrap();
    assert_eq!(out.quit, Some(1));
    assert!(out.events.contains(&Event::Quit { frame: 1 }));
    assert!(out.scene.is_none());
    assert!(answer.limits.iter().any(|l| l.starts_with("no scene")));
    assert!(
        tools()
            .playtest_plan(None, &PlaytestInput::default())
            .is_err()
    );
}

#[test]
fn every_screen_declares_its_actions_and_they_fit_every_target() {
    let game = game::game();
    let mut ctx = game.ctx().unwrap_or_else(|e| panic!("{e}"));
    let screens = game.every_screen(&mut ctx);
    let names: Vec<&str> = screens.iter().map(|s| s.name()).collect();
    assert_eq!(names.first(), Some(&"title"), "{names:?}");
    assert!(screens.iter().all(|s| s.actions().is_some()));
    // The targets shuyi.ron lists, as `cargo shuyi check --target all`
    // checks them.
    let tools = game::stages::tools();
    let controls = tools.controls().unwrap().unwrap_or_else(|e| panic!("{e}"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = Project::load(&root).unwrap_or_else(|e| panic!("{e}"));
    let profiles = engine_profiles().unwrap_or_else(|e| panic!("{e:?}"));
    assert!(
        !project.config.targets.is_empty(),
        "{:?}",
        project.config.targets
    );
    for id in project.config.targets.keys() {
        assert_eq!(controls.fit(&profiles[id].profile), [], "{id}");
    }
    let answer = targets(&project.config, &project.root, &all_targets(), Some(&tools));
    assert!(answer.ok, "{answer:?}");
    assert!(
        !answer.limits.iter().any(|l| l.contains("controls aren't")),
        "{:?}",
        answer.limits
    );
}

#[test]
fn a_session_recorded_from_the_real_start_plays_through_the_tools() {
    let mut h = Harness::start_recording(game::game().start()).unwrap_or_else(|e| panic!("{e}"));
    h.keys("Enter Down Up").wait(0.1);
    let record = h.session().unwrap_or_else(|| panic!("nothing recorded"));
    let mut session = game::stages::tools()
        .session_from(record, Stamps::Check)
        .unwrap_or_else(|e| panic!("{e}"));
    let played = session.play_record().unwrap_or_else(|| panic!("no record"));
    assert_eq!(played.first_difference, None);
    assert_eq!(played.frames, played.of);
    assert_eq!(session.screens(), h.screens());
}

/// `check --target all`'s input.
fn all_targets() -> CheckInput {
    let mut input = CheckInput::default();
    input.target = Some("all".to_owned());
    input
}
