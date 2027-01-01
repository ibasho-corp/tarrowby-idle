//! The game played through the engine's Harness, and through its tools
//! (the tool contract). The game is played with the mouse alone
//! (ADR-0011), so the tests click; a key name here is the Harness's
//! test-script name, pressed to show that it does nothing.

mod almanac;
mod auto_sell;
mod bank;
mod bank_hold;
mod bench;
mod bundles;
mod camps;
mod closed;
mod cloth;
mod coats;
mod collection;
mod combat;
mod cookbook;
mod finds;
mod fits;
mod gear;
mod going_on;
mod gpu;
mod great;
mod homestead;
mod kitchen;
mod links;
mod look;
mod making;
mod modal;
mod mouse;
mod names;
mod news;
mod one_of;
mod opening;
mod pages;
mod picture;
mod plots;
mod pointing;
mod quality;
mod ranch;
mod recovery;
mod roads;
mod saving;
mod scale;
mod select;
mod sheets;
mod shell;
mod sound;
mod sures;
mod traps;
mod trays;
mod upgrade;
mod veins;
mod wares;
mod wood;
mod yard;

use std::path::Path;

use game::session::run::Run;
use game::session::{Session, saves};
use game::shell::Shell;
use game::shell::pause::{PauseChoice, PauseMenu};
use game::skin::widget;
use game::title::{Row, Title, TitleView};
use game::view::header::MENU;
use game::view::overlay::ToastKind;
use shuyi::platform::ChosenFile;
use shuyi::prelude::audio::{AudioConfig, format_problem, playable};
use shuyi::prelude::test::{Harness, Stamps};
use shuyi::prelude::{Cell, GameData, GlyphBuffer, Rgb, Screen, SystemEvent};
use shuyi::ui::frame::WidgetKey;
use shuyi_cli::prelude::{
    BasicTools, CheckInput, GameTools, PlaytestInput, Project, RunInput, check, engine_profiles,
    keys, run, targets,
};

/// The engine's tools for the game: `game::stages::tools` gives its
/// stages' own on top of them.
fn tools() -> BasicTools<game::stages::Action, game::stages::Own> {
    BasicTools::new(game::game())
}

/// The game in the Harness.
type H = Harness<game::Data>;

/// Clicks the title's (or its question's) row of the text key `key`.
fn click_key(h: &mut H, key: &'static str) {
    let words = h.ctx().text(key).to_owned();
    let view = title_view(h);
    let (on, rows): (WidgetKey, Vec<String>) = match view.asking {
        Some(asking) => (
            asking.widget,
            asking.answers.into_iter().map(|a| a.label).collect(),
        ),
        None => (view.menu.widget, view.labels),
    };
    let row = rows.iter().position(|label| *label == words);
    let row = row.unwrap_or_else(|| panic!("no row {words:?}: {rows:?}"));
    click_hit(h, on, u32::try_from(row).unwrap_or(u32::MAX));
}

/// A Harness past a click on the title's New game.
fn in_the_world() -> H {
    let mut h = game::game().harness();
    click_key(&mut h, "title.new_game");
    assert_eq!(h.screens(), ["title", "shell"]);
    h
}

/// The world open in `h` was played for a quarter of an hour: long enough to be
/// asked before it is replaced.
fn played(h: &mut H) {
    let time = rules::Command::Advance { steps: 54_000 };
    let shell = h.screen_mut::<Shell>();
    let done = shell.map(|shell| {
        let sim = &mut shell.session_mut().sim;
        shuyi::core::TurnRules::apply(sim, &time).is_ok()
    });
    assert_eq!(done, Some(true));
    h.steps(1);
}

/// On the frame shown each of `needs` says how many it takes and how many there
/// are, on one line or on two or before its name, neither cut nor left out.
fn both_halves(h: &H, needs: &[game::pages::need::NeedView]) {
    let runs = h.game().buffer().texts();
    for need in needs {
        let said = |words: &str| runs.iter().any(|run| run.text.contains(words));
        assert!(need.takes.starts_with("Needs "), "{need:?}");
        assert!(said(&need.takes) || said(&need.amount), "{need:?}");
        assert!(said(&need.has), "{need:?}");
    }
}

/// So much more of all that is in the bank that its counts are at their widest
/// (`99.2K`).
fn fill_the_bank(sim: &mut rules::Sim) {
    let content = sim.content.clone();
    let items: Vec<_> = sim.world.bank.stacks.keys().map(|key| key.item).collect();
    for item in items {
        let ql = rules::Ql(20 * rules::Ql::SCALE);
        sim.world.grant(&content, item, 99_000, ql);
    }
}

/// The centre pixel of the hit of `widget`'s `item` on top in the frame
/// shown.
fn hit_px(h: &H, widget: WidgetKey, item: u32) -> Option<(i32, i32)> {
    let hits = h.game().buffer().hits();
    let hit = hits
        .iter()
        .rfind(|hit| hit.widget == widget && hit.item == item)?;
    Some((hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2))
}

/// Scrolls the sidebar until its row `item` is in sight, by the arrows of
/// its bar.
fn show_row(h: &mut H, item: u32) {
    use game::shell::scroll::{Bar, Part, item as arrow};
    // The guide's note takes its room of the list on the second frame.
    h.steps(1);
    for part in [Part::Down, Part::Up] {
        for _ in 0..40 {
            if hit_px(h, widget::SIDEBAR, item).is_some() {
                return;
            }
            let Some((x, y)) = hit_px(h, widget::SCROLL, arrow(Bar::Sidebar, part)) else {
                return;
            };
            h.click(x, y);
        }
    }
}

/// Clicks the hit of `widget`'s `item`; a row of the sidebar is scrolled to
/// first.
fn click_hit(h: &mut H, widget: WidgetKey, item: u32) {
    if widget == widget::SIDEBAR {
        show_row(h, item);
    }
    let (x, y) = hit_px(h, widget, item).unwrap_or_else(|| panic!("no hit {widget:?} {item}"));
    h.click(x, y);
}

/// Opens the game's menu by its button, and clicks the row that does
/// `choice` there.
fn choose_in_menu(h: &mut H, choice: PauseChoice) {
    click_hit(h, widget::HEADER, MENU);
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
    let row = PauseMenu::choices(&h.ctx().platform)
        .iter()
        .position(|c| *c == choice)
        .unwrap_or_else(|| panic!("no {choice:?} row"));
    click_hit(h, widget::MODAL, u32::try_from(row).unwrap_or(u32::MAX));
}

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
fn the_title_shows_the_games_name_and_a_click_on_quit_leaves() {
    let mut h = game::game().harness();
    assert_eq!(h.screens(), ["title"]);
    let view = title_view(&h);
    assert!(h.snapshot().contains(&view.title), "{}", h.snapshot());
    assert_eq!(title_rows_of(&h), [Row::NewGame, Row::Quit]);
    for item in &view.menu.items {
        let label = h.ctx().label(&item.label);
        assert!(h.snapshot().contains(&label), "{label}: {}", h.snapshot());
    }
    click_key(&mut h, "title.quit");
    assert!(h.quit_requested());
}

/// The title drawn on a console of `cols × rows`, and what it says there:
/// each of its lines (the name, the line under it, each row of the menu)
/// and whether it is drawn whole, inside the console and in no other's
/// way.
fn title_lines(cols: u16, rows: u16) -> Vec<(String, bool)> {
    let h = game::game().harness();
    let ctx = h.ctx();
    let view = title_view(&h);
    let black = Rgb::new(0, 0, 0);
    let mut buf = GlyphBuffer::new(cols, rows, Cell::new(' ', black, black));
    Title::default().draw(ctx, &mut buf);
    let whole = buf.pixel_bounds();
    let mut lines = vec![view.title.clone(), view.subtitle.clone()];
    lines.extend(view.labels);
    let place = |line: &String| buf.texts().iter().find(|run| run.text == *line);
    lines
        .iter()
        .map(|line| {
            let shown = place(line).is_some_and(|run| {
                let r = run.rect;
                let inside = r.x >= whole.x
                    && r.y >= whole.y
                    && r.x + r.w <= whole.x + whole.w
                    && r.y + r.h <= whole.y + whole.h;
                let clear = lines
                    .iter()
                    .filter(|other| *other != line)
                    .filter_map(place)
                    .all(|other| other.rect.intersect(&r).is_none_or(|over| over.h <= 40));
                inside && !run.cut && clear
            });
            (line.clone(), shown)
        })
        .collect()
}

#[test]
fn every_line_of_the_title_is_whole_on_its_console_and_on_smaller_ones() {
    let own = (game::CONSOLE.cols, game::CONSOLE.rows);
    for (cols, rows) in [own, (100, 40), (50, 15)] {
        let lines = title_lines(cols, rows);
        assert_eq!(lines.len(), 4);
        assert!(lines.iter().all(|(_, ok)| *ok), "{cols}x{rows}: {lines:?}");
    }
}

#[test]
fn the_title_moves_with_the_time_and_only_where_it_has_its_place() {
    let mut h = game::game().harness();
    let skin = game::skin::of(&h.ctx().game);
    let painted = skin.art().and_then(|art| art.title()).is_some();
    let pictures = |h: &H| -> Vec<(i32, i32)> {
        let sprites = h.game().buffer().sprites();
        let of_place = sprites
            .iter()
            .filter(|s| s.image.path() == "skin/title.png");
        of_place.map(|s| (s.src.x, s.dest.x)).collect()
    };
    let before = pictures(&h);
    h.steps(60);
    let after = pictures(&h);
    assert_eq!(before.is_empty(), !painted);
    assert_eq!(after.is_empty(), !painted);
    assert_eq!(before != after, painted, "the clouds drift");
}

#[test]
fn the_title_quits_only_where_the_game_can() {
    let profiles = engine_profiles().unwrap();
    let h = game::game().harness().as_target(&profiles["web"].profile);
    assert_eq!(title_rows_of(&h), [Row::NewGame]);

    let h = game::game()
        .harness()
        .as_target(&profiles["desktop"].profile);
    assert_eq!(title_rows_of(&h), [Row::NewGame, Row::Quit]);
}

#[test]
fn new_game_opens_the_world_and_saves_it() {
    let mut h = game::game().harness();
    assert_eq!(saves::head(&h.ctx().storage), None);
    click_key(&mut h, "title.new_game");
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
fn continue_loads_the_game_the_menu_saved() {
    let mut h = in_the_world();
    h.steps(90);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    choose_in_menu(&mut h, PauseChoice::Title);
    assert_eq!(h.screens(), ["title"]);
    // The frame of the press played its tick before the save.
    let head = saves::head(&h.ctx().storage).unwrap();
    assert!(head.played_steps > played.0, "{head:?}");
    assert_eq!(title_rows_of(&h), [Row::Continue, Row::NewGame, Row::Quit]);
    let note = title_view(&h).menu.items[0].note.clone().unwrap();
    assert_ne!(note, "");
    click_key(&mut h, "title.continue");
    assert_eq!(h.screens(), ["title", "shell"]);
    let session = h.screen::<Shell>().unwrap().session();
    assert!(session.sim.world.now.0 >= played.0);
}

#[test]
fn new_game_over_a_save_asks_first() {
    let mut h = in_the_world();
    h.steps(30);
    choose_in_menu(&mut h, PauseChoice::Title);
    let saved = saves::head(&h.ctx().storage).unwrap();
    click_key(&mut h, "title.new_game");
    assert!(title_view(&h).asking.is_some());
    click_key(&mut h, "title.replace_no");
    assert!(title_view(&h).asking.is_none());
    assert_eq!(h.screens(), ["title"]);
    assert_eq!(saves::head(&h.ctx().storage), Some(saved));
    // Yes: a new world, saved at once.
    click_key(&mut h, "title.new_game");
    click_key(&mut h, "title.replace_yes");
    assert_eq!(h.screens(), ["title", "shell"]);
    assert_eq!(saves::head(&h.ctx().storage).unwrap().played_steps, 0);
}

#[test]
fn the_system_hook_saves_on_suspend_and_imports_a_picked_save() {
    let mut h = in_the_world();
    played(&mut h);
    h.steps(45);
    h.system(SystemEvent::Suspend);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    assert_eq!(
        saves::head(&h.ctx().storage).unwrap().played_steps,
        played.0
    );
    h.system(SystemEvent::Resume);
    let content = h.ctx().game.own.clone();
    let mut other = Session::new_game(content, 42);
    other.frame(600, None);
    let text = other.save_text(None);
    h.system(SystemEvent::FileChosen(ChosenFile::picked(
        "save.ron", text,
    )));
    // It asks before it replaces the world.
    h.steps(1);
    click_hit(&mut h, widget::MODAL, 0);
    let world = &h.screen::<Shell>().unwrap().session().sim;
    assert_eq!(world.hash(), other.sim.hash());
    assert_eq!(saves::head(&h.ctx().storage).unwrap().played_steps, 600);
    let told = |h: &Harness<game::Data>, key: &str| {
        let shown = &h.screen::<Shell>().unwrap().view().toasts;
        shown.iter().any(|t| t.text == h.ctx().text(key))
    };
    assert!(told(&h, "import.done"));
    // A file that isn't a save changes nothing, and says so.
    let hash = |h: &Harness<game::Data>| h.screen::<Shell>().unwrap().session().sim.hash();
    h.system(SystemEvent::Suspend);
    let before = hash(&h);
    h.system(SystemEvent::FileChosen(ChosenFile::picked("x.ron", "no")));
    assert_eq!(hash(&h), before);
    h.system(SystemEvent::Resume);
    h.steps(1);
    assert!(told(&h, "import.not_a_save"));
}

#[test]
fn an_imported_world_brings_its_own_guide() {
    let mut h = in_the_world();
    played(&mut h);
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.ui_mut().guide.kept.chain = 2;
    let export = shell.prepare_save(None, Run::Open).text;
    shell.ui_mut().guide.kept.away = true;
    let picked = |text| SystemEvent::FileChosen(ChosenFile::picked("save.ron", text));
    h.system(picked(export));
    h.steps(1);
    click_hit(&mut h, widget::MODAL, 0);
    let kept = h.screen::<Shell>().unwrap().ui().guide.kept;
    assert_eq!((kept.chain, kept.away), (2, false));
    // One that says nothing of it, of a world that has been played: put away.
    let content = h.ctx().game.own.clone();
    let mut other = Session::new_game(content, 42);
    other.sim.world.stats.completions = 9;
    h.system(picked(other.save_text(None)));
    // A click in haste on the same spot is the one before's (ticket 0641).
    h.steps(game::pointing::WAIT);
    click_hit(&mut h, widget::MODAL, 0);
    assert!(h.screen::<Shell>().unwrap().ui().guide.kept.away);
}

#[test]
fn how_the_screens_were_set_outlives_the_world_shown() {
    let mut h = in_the_world();
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.ui_mut().fold("gathering", false);
    shell.ui_mut().toasts.set_on(ToastKind::Got, false);
    h.steps(1);
    let ctx = h.ctx();
    let session = Session::new_game(ctx.game.own.clone(), 1);
    let again = game::session::open(ctx, session);
    assert!(again.ui().folded.contains("gathering"));
    assert!(again.ui().toasts.off.contains(&ToastKind::Got));
}

#[test]
fn without_the_focus_frames_come_slower_and_the_players_cap_comes_back() {
    use game::session::system::BACKGROUND_CAP;
    use shuyi::ui::frame_cap::FrameCap;
    use shuyi::ui::storage::Storage as _;
    // On the title and in the world, each with a cap of the player's.
    for (mut h, own) in [
        (game::game().harness(), FrameCap::DEFAULT),
        (in_the_world(), FrameCap::Fps(144)),
        (in_the_world(), FrameCap::Off),
    ] {
        h.ctx_mut().change_settings(|s| s.frame_cap = own).unwrap();
        // Heard twice, as some systems say it.
        h.system(SystemEvent::FocusLost);
        h.system(SystemEvent::FocusLost);
        assert_eq!(h.ctx().settings().frame_cap, BACKGROUND_CAP);
        let kept = h
            .ctx()
            .storage
            .read(shuyi::ui::settings::SETTINGS_KEY)
            .unwrap();
        assert!(!kept.unwrap_or_default().contains("Fps(30)"));
        h.system(SystemEvent::FocusGained);
        assert_eq!(h.ctx().settings().frame_cap, own);
    }
    // One lower than that stays.
    let mut h = in_the_world();
    let own = FrameCap::Fps(20);
    h.ctx_mut().change_settings(|s| s.frame_cap = own).unwrap();
    for event in [SystemEvent::FocusLost, SystemEvent::FocusGained] {
        h.system(event);
        assert_eq!(h.ctx().settings().frame_cap, own);
    }
}

#[test]
fn the_crash_record_is_the_open_worlds_recent_log() {
    let mut h = game::game().harness();
    assert_eq!(game::session::ring::crash_record(h.game()), None);
    click_key(&mut h, "title.new_game");
    h.steps(10);
    let record = game::session::ring::crash_record(h.game()).unwrap();
    assert!(record.contains("Advance"), "{record}");
}

#[test]
fn a_save_offered_is_the_worlds_text() {
    let mut h = in_the_world();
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
fn a_run_of_the_title_has_no_scene_and_cancel_does_not_quit() {
    let mut input = RunInput::default();
    input.script = keys("Backspace");
    input.frames = 3;
    let answer = run(&tools(), &input);
    assert!(answer.ok, "{answer:?}");
    let out = answer.result.as_ref().unwrap();
    assert_eq!(out.quit, None, "Quit is a row to click");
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
    click_key(&mut h, "title.new_game");
    click_hit(&mut h, widget::CARD, 0);
    h.wait(0.1);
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
