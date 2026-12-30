//! The shell through the Harness: New game opens it, its sidebar lists the
//! content's pages, a click opens any of them, the Menu button saves and
//! opens the game's menu, no key does anything. Every check reads the
//! shell's view or its hits, never its cells. A key name here is the
//! Harness's test-script name, input to a test.

use std::path::Path;

use game::session::{Session, saves};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::modal::hit;
use game::shell::pause::{PauseChoice, PauseMenu};
use game::skin::widget;
use game::view::header::MENU;
use game::view::overlay::ToastKind;
use game::view::sidebar::RowKind;
use game::view::{HoverRef, PageView, ShellView};

use crate::{H, choose_in_menu, click_hit, hit_px, in_the_world as shell};

/// The shell's view in `h`.
fn view(h: &H) -> ShellView {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
        .view()
        .clone()
}

#[test]
fn new_game_opens_the_shell_on_the_contents_pages() {
    let h = shell();
    let view = view(&h);
    let content = &h.ctx().game.own;
    let rows = &view.sidebar.rows;
    // The bank, the pantry, the shop and the homestead, then the groups.
    assert_eq!(rows[1].id, "pantry");
    assert_eq!(rows[2].id, "shop");
    assert_eq!(rows[3].id, "homestead");
    assert_eq!(rows[4].kind, RowKind::Group);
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
    let all = [
        "bank",
        "pantry",
        "shop",
        "homestead",
        "collection",
        "almanac",
        "log",
        "settings",
    ];
    assert_eq!(fixed, all);
    // It opens on the first page shown, its lead skill in the header.
    assert_eq!(view.header.page, pages[0]);
    assert!(view.header.skill.is_some(), "{:?}", view.header);
    assert_ne!(view.header.coins, "");
    let sim = &h.screen::<Shell>().unwrap().session().sim;
    let world = &sim.world;
    assert_eq!(
        view.header.bank,
        (world.bank.used(&sim.content), world.bank.slots)
    );
    assert_eq!(view.sidebar.title, h.ctx().text("title.name"));
    assert_ne!(view.sidebar.chars.len(), 0);
    assert_eq!(view.hint, "", "the pointer is over nothing");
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
        click_hit(&mut h, widget::SIDEBAR, u32::try_from(i).unwrap());
        let after = view(&h);
        assert_eq!(after.header.page, row.id, "row {i}");
        assert!(after.sidebar.rows[i].current);
        // The hint names it, or says what opens it.
        let said = row.locked.as_ref().unwrap_or(&row.name);
        assert!(after.hint.contains(said), "{:?}", after.hint);
    }
}

#[test]
fn a_click_on_a_group_folds_it() {
    let mut h = shell();
    let before = view(&h).sidebar.rows.len();
    let group = view(&h).sidebar.rows;
    let group = group.iter().position(|r| r.kind == RowKind::Group).unwrap();
    let item = u32::try_from(group).unwrap();
    click_hit(&mut h, widget::SIDEBAR, item);
    let folded = view(&h);
    assert_eq!(folded.sidebar.rows[group].open, Some(false));
    assert!(folded.sidebar.rows.len() < before);
    click_hit(&mut h, widget::SIDEBAR, item);
    assert_eq!(view(&h).sidebar.rows.len(), before);
}

#[test]
fn the_menu_button_saves_and_resume_goes_on() {
    let mut h = shell();
    h.steps(120);
    click_hit(&mut h, widget::HEADER, MENU);
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
    let played = h.screen::<Shell>().unwrap().session().sim.world.now;
    assert_eq!(
        saves::head(&h.ctx().storage).unwrap().played_steps,
        played.0
    );
    let menu = h.screen::<PauseMenu>().unwrap().view(h.ctx());
    assert!(!menu.failed, "{menu:?}");
    // Under the menu the shell gets no frames: with no clock, no time
    // passes (with one, the gap is credited on its return).
    h.steps(60);
    assert_eq!(h.screen::<Shell>().unwrap().session().sim.world.now, played);
    click_hit(&mut h, widget::MODAL, 0);
    assert_eq!(h.screens(), ["title", "shell"]);
    h.steps(10);
    assert!(h.screen::<Shell>().unwrap().session().sim.world.now.0 > played.0);
}

#[test]
fn the_menu_closes_by_its_mark_and_by_a_click_outside() {
    let mut h = shell();
    for item in [hit::CLOSE, hit::OUTSIDE] {
        click_hit(&mut h, widget::HEADER, MENU);
        assert_eq!(h.screens(), ["title", "shell", "pause"]);
        // Its box, off its rows, does nothing.
        let boxed = hit_px(&h, widget::MODAL, hit::BOX).unwrap();
        h.click(boxed.0 - 130, boxed.1);
        assert_eq!(h.screens(), ["title", "shell", "pause"]);
        if item == hit::OUTSIDE {
            h.click(3, 3);
        } else {
            click_hit(&mut h, widget::MODAL, item);
        }
        assert_eq!(h.screens(), ["title", "shell"]);
    }
}

#[test]
fn the_menus_rows_do_what_they_say() {
    let mut h = shell();
    choose_in_menu(&mut h, PauseChoice::Settings);
    assert_eq!(h.screens(), ["title", "shell"]);
    assert_eq!(view(&h).header.page, PageRef::Settings.id());
    // Save stays in the menu.
    choose_in_menu(&mut h, PauseChoice::Save);
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
    click_hit(&mut h, widget::MODAL, hit::CLOSE);
    choose_in_menu(&mut h, PauseChoice::Quit);
    assert!(h.quit_requested());
    let web = &shuyi_cli::prelude::engine_profiles().unwrap()["web"];
    let h = game::game().harness().as_target(&web.profile);
    assert!(!PauseMenu::choices(&h.ctx().platform).contains(&PauseChoice::Quit));
}

#[test]
fn no_key_does_anything_in_the_world_or_its_menu() {
    let mut h = shell();
    let before = view(&h);
    for key in [
        "Backspace",
        "Escape",
        "Enter",
        "Space",
        "Down",
        "Tab",
        "b",
        "m",
    ] {
        h.keys(key);
        let after = view(&h);
        assert_eq!(h.screens(), ["title", "shell"], "{key}");
        assert_eq!(after.header.page, before.header.page, "{key}");
        assert_eq!(after.header.active, None, "{key}");
        assert_eq!(after.page, before.page, "{key}");
    }
    click_hit(&mut h, widget::HEADER, MENU);
    h.keys("Backspace Enter Down");
    assert_eq!(h.screens(), ["title", "shell", "pause"]);
}

#[test]
fn the_hint_says_what_a_click_does_on_what_is_under_the_pointer() {
    let mut h = shell();
    let (x, y) = hit_px(&h, widget::CARD, 0).unwrap();
    h.point(x, y);
    // What a click does, and what trying again and again comes to.
    let hint = view(&h).hint;
    let PageView::Cards(cards) = view(&h).page else {
        panic!("not the cards");
    };
    let gives = &cards.cards[0].plan.familiarity.gives;
    assert!(hint.contains(gives) && !gives.is_empty(), "{hint}");
    h.click(x, y);
    h.steps(1);
    assert_eq!(view(&h).hint, h.ctx().text("hint.stop"));
    h.leave_pointer();
    assert_eq!((view(&h).hint.as_str(), view(&h).hover), ("", None));
}

#[test]
fn a_click_channel_plays_its_clicks_one_a_frame() {
    let mut h = shell();
    h.show_debug("click_sidebar_bank__right_slot_0");
    h.steps(1);
    assert_eq!(view(&h).header.page, PageRef::Bank.id());
    h.steps(1);
    let PageView::Bank(bank) = view(&h).page else {
        panic!("not the bank");
    };
    assert_eq!(bank.menu.map(|m| m.slot), Some(0));
}

#[test]
fn the_headers_stop_ends_the_work_from_any_page() {
    let mut h = shell();
    h.show_debug("click_card_0__sidebar_bank");
    h.steps(2);
    let strip = view(&h).header.active.expect("work");
    assert_eq!(strip.stop.as_deref(), Some(h.ctx().text("shell.stop")));
    assert_eq!(view(&h).header.page, "bank");
    h.show_debug("click_header_2");
    h.steps(2);
    assert_eq!(view(&h).header.active, None);
}

#[test]
fn the_guide_lights_the_way_page_then_card() {
    let mut h = shell();
    h.steps(1);
    let target = |h: &H| view(h).guide.and_then(|note| note.target);
    let on = |widget: shuyi::ui::frame::WidgetKey, item| {
        let widget = widget.0;
        Some(HoverRef { widget, item })
    };
    assert_eq!(target(&h), on(widget::CARD, 0));
    h.show_debug("click_sidebar_bank");
    h.steps(2);
    let rows = view(&h).sidebar.rows;
    let row = rows.iter().position(|r| r.id == "woodcutting").unwrap();
    assert_eq!(target(&h), on(widget::SIDEBAR, u32::try_from(row).unwrap()));
    let lit = h.game().buffer().hits().to_vec();
    assert!(
        lit.iter().any(|hit| target(&h).unwrap().is(hit)),
        "it is there"
    );
}

#[test]
fn a_missing_material_leads_to_where_it_is_made() {
    let mut h = shell();
    h.show_debug("click_sidebar_smithing__recipe_2");
    h.steps(3);
    let PageView::Workbench(bench) = view(&h).page else {
        panic!("no bench")
    };
    let inputs = bench.detail.expect("a recipe").inputs;
    let at = inputs.iter().position(|i| i.missing).unwrap();
    let place = inputs[at].need.source.clone().unwrap();
    click_hit(&mut h, widget::NEED, inputs[at].need.hit);
    h.steps(2);
    assert_eq!(view(&h).header.page, place.page);
}

#[test]
fn the_log_keeps_a_visit_by_kind() {
    let mut h = shell();
    h.show_debug("show_log");
    h.show_debug("click_sidebar_log__tab_2");
    h.steps(3);
    let PageView::Log(log) = view(&h).page else {
        panic!("no log")
    };
    assert_ne!(log.rows, []);
    assert!(log.rows.iter().all(|r| r.kind == ToastKind::Level));
    assert!(log.tabs[2].current && log.tally.len() > 5);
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

/// Ticket 0384: the pointer on the purse, or on a price, names each coin.
#[test]
fn a_price_under_the_pointer_names_its_coins() {
    use game::view::header::{COINS, price_item};
    let mut h = shell();
    let words = |h: &H| -> Vec<String> {
        let runs = h.game().buffer().texts();
        runs.iter().map(|run| run.text.clone()).collect()
    };
    let named = |h: &H, text: &str| words(h).iter().any(|w| w.contains(text));
    // A purse of whole silver.
    let shell = h.screen_mut::<Shell>().expect("the shell");
    shell.session_mut().sim.world.coins = rules::Coins(5_000);
    h.steps(2);
    let copper = view(&h).header.copper;
    assert!((100..10_000).contains(&copper) && copper.is_multiple_of(100));
    assert!(!named(&h, "silver"));
    let (x, y) = hit_px(&h, widget::HEADER, COINS).expect("the purse");
    h.point(x, y);
    h.steps(1);
    assert!(named(&h, &format!("{} silver", copper / 100)));
    assert!(named(&h, "100 copper make 1 silver"));
    // The bank's total: the pointer on its price.
    click_hit(&mut h, widget::SIDEBAR, 0);
    assert_eq!(view(&h).header.page, "bank");
    let hits = h.game().buffer().hits();
    let mut prices = hits.iter().filter(|hit| hit.item >= price_item(0).unwrap());
    let at = prices.next().expect("a price in the bank").rect;
    h.point(at.x + at.w / 2, at.y + at.h / 2);
    h.steps(1);
    assert!(named(&h, "copper"));
}
