//! The shell through the Harness: New game opens it, its sidebar lists the
//! content's pages, a click or the keys open any of them, Cancel saves and
//! pauses. Every check reads the shell's view or its hits, never its cells.
//! Key names here are the Harness's test-script names, input to a test.

use std::path::Path;

use game::session::{Session, saves};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::sidebar::RowKind;
use game::view::{FocusRegion, ShellView};
use shuyi::prelude::test::Harness;

/// The game in the Harness.
type H = Harness<game::Data>;

/// A Harness past the title's New game.
fn shell() -> H {
    let mut h = game::game().harness();
    h.keys("Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    h
}

/// The shell's view in `h`.
fn view(h: &H) -> ShellView {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
        .view()
        .clone()
}

/// The centre pixel of sidebar row `row`'s hit in the frame shown.
fn row_px(h: &H, row: usize) -> (i32, i32) {
    let hit = h
        .game()
        .buffer()
        .hits()
        .iter()
        .find(|hit| hit.widget == widget::SIDEBAR && hit.item as usize == row)
        .unwrap_or_else(|| panic!("sidebar row {row} isn't shown"));
    (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2)
}

#[test]
fn new_game_opens_the_shell_on_the_contents_pages() {
    let h = shell();
    let view = view(&h);
    let content = &h.ctx().game.own;
    let rows = &view.sidebar.rows;
    assert_eq!(rows[0].kind, RowKind::Group);
    let pages: Vec<&str> = rows
        .iter()
        .filter(|r| r.kind == RowKind::Page)
        .map(|r| r.id.as_str())
        .collect();
    assert!(!pages.is_empty(), "{rows:?}");
    for page in &pages {
        assert!(content.pages.find(page).is_some(), "{page}");
    }
    let fixed: Vec<&str> = rows
        .iter()
        .filter(|r| r.kind == RowKind::Fixed)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(fixed, ["bank", "shop", "log", "settings"]);
    // It opens on the first page shown, its lead skill in the header.
    assert_eq!(view.header.page, pages[0]);
    assert!(view.header.skill.is_some(), "{:?}", view.header);
    assert_ne!(view.header.coins, "");
    let world = &h.screen::<Shell>().unwrap().session().sim.world;
    assert_eq!(view.header.bank, (world.bank.used(), world.bank.slots));
    assert_eq!(view.sidebar.title, h.ctx().text("title.name"));
    assert_ne!(view.sidebar.chars.len(), 0);
    assert!(view.help.iter().any(|span| span.key), "{:?}", view.help);
}

#[test]
fn clicking_a_sidebar_row_opens_its_page() {
    let mut h = shell();
    let rows = view(&h).sidebar.rows;
    let current = view(&h).header.page;
    for (i, row) in rows.iter().enumerate() {
        if row.kind == RowKind::Group || row.id == current {
            continue;
        }
        let (x, y) = row_px(&h, i);
        h.click(x, y);
        let after = view(&h);
        assert_eq!(after.header.page, row.id, "row {i}");
        assert!(after.sidebar.rows[i].current);
        assert_eq!(after.focus.region, FocusRegion::Sidebar);
    }
}

#[test]
fn the_keys_reach_every_row() {
    let mut h = shell();
    assert_eq!(view(&h).focus.region, FocusRegion::Body);
    // Left from an empty body, as Shift+Tab, reaches the sidebar.
    h.keys("Left");
    assert_eq!(view(&h).focus.region, FocusRegion::Sidebar);
    h.keys("Right");
    assert_eq!(view(&h).focus.region, FocusRegion::Body);
    h.keys("Shift+Tab");
    assert_eq!(view(&h).focus.region, FocusRegion::Sidebar);
    let rows = view(&h).sidebar.rows;
    for (i, row) in rows.iter().enumerate() {
        let now = view(&h);
        assert_eq!(usize::from(now.focus.index), i);
        assert!(now.sidebar.rows[i].focused);
        let first = usize::from(now.sidebar.first);
        assert!(
            (first..first + usize::from(now.sidebar.shown)).contains(&i),
            "row {i} is in the window"
        );
        if row.kind != RowKind::Group {
            h.keys("Enter");
            assert_eq!(view(&h).header.page, row.id, "row {i}");
        }
        h.keys("Down");
    }
    // Down past the last row goes round to the first.
    assert_eq!(view(&h).focus.index, 0);
}

#[test]
fn confirm_on_a_group_folds_it() {
    let mut h = shell();
    h.keys("Left");
    let before = view(&h).sidebar.rows.len();
    h.keys("Enter");
    let folded = view(&h);
    assert_eq!(folded.sidebar.rows[0].open, Some(false));
    assert!(folded.sidebar.rows.len() < before);
    h.keys("Enter");
    assert_eq!(view(&h).sidebar.rows.len(), before);
}

#[test]
fn a_shortcut_opens_its_fixed_page() {
    let mut h = shell();
    h.keys("b");
    assert_eq!(view(&h).header.page, PageRef::Bank.id());
    h.keys("l");
    assert_eq!(view(&h).header.page, PageRef::Log.id());
}

#[test]
fn cancel_saves_and_pauses_and_resume_goes_on() {
    let mut h = shell();
    h.steps(120);
    h.keys("Backspace");
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    assert_eq!(
        saves::head(&h.ctx().storage).unwrap().played_steps,
        played.0
    );
    // Under the pause menu the shell gets no frames: with no clock, no
    // time passes (with one, the gap is credited on its return).
    h.steps(60);
    assert_eq!(h.screen::<Shell>().unwrap().session().sim.world.now, played);
    h.keys("Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    h.steps(10);
    assert!(h.screen::<Shell>().unwrap().session().sim.world.now.0 > played.0);
}

#[test]
fn the_cheat_channels_run_once() {
    let mut h = shell();
    h.show_debug("cheat_skill_50");
    h.steps(1);
    let sim = &h.screen::<Shell>().unwrap().session().sim;
    assert!(sim.world.skills.iter().all(|p| p.whole() == 50));
    assert!(!h.ctx().debug_view.is_on("cheat_skill_50"));
    h.show_debug("cheat_away_1h");
    h.steps(1);
    let sim = &h.screen::<Shell>().unwrap().session().sim;
    assert!(sim.world.now.0 >= 36_000, "{:?}", sim.world.now);
}

/// The golden of a fresh world's view: `tests/views/shell_fresh.ron`,
/// written again with `UPDATE_VIEWS=1`. Built on the rules' tiny content
/// and the public text, so the private files never change it.
#[test]
fn a_fresh_worlds_view_is_its_golden() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let session = Session::new_game(rules::content::fixtures::tiny(), 1);
    let mut shell = Shell::new(session);
    shell.rebuild(&ctx);
    // The game's title is held in one place (AGENTS.md rule 14): the
    // golden keeps its key.
    let mut view = shell.view().clone();
    assert_eq!(view.sidebar.title, ctx.text("title.name"));
    view.sidebar.title = "title.name".to_owned();
    let pretty = ron::ser::PrettyConfig::default().new_line("\n");
    let text = ron::ser::to_string_pretty(&view, pretty).unwrap_or_else(|e| panic!("{e}")) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/views/shell_fresh.ron");
    if std::env::var_os("UPDATE_VIEWS").is_some() {
        std::fs::write(&path, &text).unwrap_or_else(|e| panic!("{e}"));
    }
    let golden = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; write it with UPDATE_VIEWS=1 and read it",
            path.display()
        )
    });
    assert_eq!(text, golden.replace("\r\n", "\n"));
}
