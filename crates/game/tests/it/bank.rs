//! The bank and the shop through the Harness (ticket 0406): a click picks
//! a slot, a right-click opens its item menu, a shift-click sells it
//! whole; the keys reach the same; the search box filters; the shop's
//! picker buys. Every check reads the shell's view, its world or its hits,
//! never its cells. Key names here are the Harness's test-script names,
//! input to a test.

use std::path::Path;

use game::pages::bank::{BankView, SlotMark};
use game::pages::shop::{BUY, ShopView};
use game::session::Session;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::{FocusRegion, PageView};
use rules::Holding;
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::WidgetKey;

/// The game in the Harness.
type H = Harness<game::Data>;

/// A Harness past the title's New game, on `page`.
fn on(page: &PageRef) -> H {
    let mut h = game::game().harness();
    h.keys("Enter");
    assert_eq!(h.screens(), ["title", "shell"]);
    let rows = shell(&h).view().sidebar.rows.clone();
    let Some(row) = rows.iter().position(|r| r.id == page.id()) else {
        panic!("no sidebar row {page:?}");
    };
    let (x, y) = centre(&h, widget::SIDEBAR, row);
    h.click(x, y);
    assert_eq!(shell(&h).view().header.page, page.id());
    h
}

/// The shell in `h`.
fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

/// The centre pixel of `widget`'s hit `item` in the frame shown.
fn centre(h: &H, widget: WidgetKey, item: usize) -> (i32, i32) {
    let hit = h
        .game()
        .buffer()
        .hits()
        .iter()
        .rev()
        .find(|hit| hit.widget == widget && hit.item as usize == item)
        .unwrap_or_else(|| panic!("no hit {widget:?} {item}"));
    (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2)
}

/// The bank's view in `h`.
fn bank(h: &H) -> BankView {
    match &shell(h).view().page {
        PageView::Bank(view) => (**view).clone(),
        other => panic!("not the bank: {other:?}"),
    }
}

/// The shop's view in `h`.
fn shop(h: &H) -> ShopView {
    match &shell(h).view().page {
        PageView::Shop(view) => view.clone(),
        other => panic!("not the shop: {other:?}"),
    }
}

/// The world's coins in `h`.
fn coins(h: &H) -> u64 {
    shell(h).session().sim.world.coins.0
}

/// The place of the first slot holding an instance (a tool).
fn a_tool(view: &BankView) -> usize {
    view.slots
        .iter()
        .position(|s| matches!(s.holding, Holding::Instance(_)))
        .unwrap_or_else(|| panic!("a new world holds its tools"))
}

#[test]
fn a_click_picks_a_slot_and_shows_its_detail() {
    let mut h = on(&PageRef::Bank);
    let view = bank(&h);
    assert!(view.detail.is_none());
    assert_eq!(view.used.0 as usize, view.slots.len());
    let (x, y) = centre(&h, widget::SLOT, 0);
    h.click(x, y);
    let view = bank(&h);
    assert!(view.slots[0].has(SlotMark::Selected));
    let detail = view.detail.expect("the picked slot's detail");
    assert!(detail.ql.contains(&view.slots[0].ql), "{detail:?}");
    assert_eq!(detail.buttons.len(), 4);
}

#[test]
fn a_shift_click_sells_the_whole_slot() {
    let mut h = on(&PageRef::Bank);
    let before = bank(&h);
    let n = a_tool(&before);
    let gone = before.slots[n].holding;
    let paid = coins(&h);
    let (x, y) = centre(&h, widget::SLOT, n);
    h.click_holding(x, y, "Shift");
    let after = bank(&h);
    assert_eq!(after.slots.len(), before.slots.len() - 1);
    assert!(after.slots.iter().all(|s| s.holding != gone));
    assert!(coins(&h) > paid, "{} > {paid}", coins(&h));
    // A plain click on the stack of logs picks it and sells nothing.
    let logs = after
        .slots
        .iter()
        .position(|s| matches!(s.holding, Holding::Stack(_)))
        .unwrap();
    let (x, y) = centre(&h, widget::SLOT, logs);
    h.click(x, y);
    assert_eq!(bank(&h).slots.len(), after.slots.len());
}

#[test]
fn a_right_click_opens_the_item_menu_and_its_rows_act() {
    let mut h = on(&PageRef::Bank);
    let n = a_tool(&bank(&h));
    let (x, y) = centre(&h, widget::SLOT, n);
    h.right_click(x, y);
    let menu = bank(&h).menu.expect("the item menu");
    assert_eq!(usize::from(menu.slot), n);
    assert_eq!(menu.rows.len(), 4);
    // Lock, its fourth row: the slot is locked and the menu closes.
    let (x, y) = centre(&h, widget::MODAL, 3);
    h.click(x, y);
    let view = bank(&h);
    assert!(view.menu.is_none());
    assert!(view.slots[n].has(SlotMark::Locked));
    // A locked slot doesn't sell, shift-click or not.
    let held = view.slots.len();
    let (x, y) = centre(&h, widget::SLOT, n);
    h.click_holding(x, y, "Shift");
    assert_eq!(bank(&h).slots.len(), held);
    // A click outside an open menu closes it.
    h.right_click(x, y);
    assert!(bank(&h).menu.is_some());
    let (x, y) = centre(&h, widget::TAB, 0);
    h.click(x, y);
    assert!(bank(&h).menu.is_none());
}

#[test]
fn the_keys_reach_every_slot_the_menu_and_the_detail() {
    let mut h = on(&PageRef::Bank);
    // Back to the page's body from the sidebar.
    h.keys("Right");
    assert_eq!(shell(&h).view().focus.region, FocusRegion::Body);
    let len = bank(&h).slots.len();
    for i in 0..len {
        assert!(bank(&h).slots[i].has(SlotMark::Focused), "slot {i}");
        h.keys("Right");
    }
    h.keys("Enter");
    assert!(bank(&h).slots[len - 1].has(SlotMark::Selected));
    h.keys("m");
    assert!(bank(&h).menu.is_some());
    h.keys("Backspace");
    assert!(bank(&h).menu.is_none());
    assert_eq!(
        h.screens(),
        ["title", "shell"],
        "Cancel closed the menu only"
    );
    // Sell all from the detail pane: its second button.
    let paid = coins(&h);
    h.keys("Tab Down Enter");
    assert_eq!(bank(&h).slots.len(), len - 1);
    assert!(coins(&h) > paid);
}

#[test]
fn the_search_box_and_the_tabs_filter_the_slots() {
    let mut h = on(&PageRef::Bank);
    let all = bank(&h).slots.len();
    let (x, y) = centre(&h, widget::BUTTON, 0);
    h.click(x, y);
    assert!(bank(&h).searching);
    h.type_text("saw");
    let view = bank(&h);
    assert_eq!(view.search, "saw");
    assert_eq!(view.slots.len(), 1, "{:?}", view.slots);
    assert_eq!(view.slots[0].item, "saw");
    h.keys("Enter");
    assert!(!bank(&h).searching);
    assert_eq!(bank(&h).slots.len(), 1);
    // The Materials tab, with the search cleared, keeps only the logs.
    h.click(x, y);
    h.keys("Backspace Backspace Backspace Enter");
    assert_eq!(bank(&h).slots.len(), all);
    let (x, y) = centre(&h, widget::TAB, 1);
    h.click(x, y);
    let view = bank(&h);
    assert_eq!(view.tab, 1);
    assert!(
        view.slots
            .iter()
            .all(|s| matches!(s.holding, Holding::Stack(_)))
    );
}

#[test]
fn the_shops_picker_buys_and_bank_slots_grow_in_price() {
    let mut h = on(&PageRef::Shop);
    let view = shop(&h);
    let slots_offer = view
        .offers
        .iter()
        .position(|o| o.stock.is_some())
        .expect("the bank slots offer");
    let price = view.offers[slots_offer].price.clone();
    let (x, y) = centre(&h, widget::OFFER, slots_offer);
    h.click(x, y);
    let pick = shop(&h).pick.expect("the quantity picker");
    assert_eq!(pick.count, 1);
    let paid = coins(&h);
    let slots = shell(&h).session().sim.world.bank.slots;
    let (x, y) = centre(&h, widget::MODAL, usize::from(BUY));
    h.click(x, y);
    let view = shop(&h);
    assert!(view.pick.is_none());
    assert!(coins(&h) < paid);
    let world = &shell(&h).session().sim.world;
    assert!(world.bank.slots > slots);
    assert_ne!(
        view.offers[slots_offer].price, price,
        "the next one costs more"
    );
    // Cancel closes an open picker without buying.
    let (x, y) = centre(&h, widget::OFFER, 0);
    h.click(x, y);
    assert!(shop(&h).pick.is_some());
    let left = coins(&h);
    h.keys("Backspace");
    assert!(shop(&h).pick.is_none());
    assert_eq!(coins(&h), left);
}

/// The golden of the bank of a fixture world: `tests/views/bank_fixture.ron`,
/// written again with `UPDATE_VIEWS=1`. Built on the rules' tiny content
/// and the public text, the saw picked, oak planks new.
#[test]
fn a_fixture_banks_view_is_its_golden() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut session = Session::new_game(rules::content::fixtures::tiny(), 1);
    let content = session.sim.content.clone();
    let log = content.items.find("log_birch").unwrap().0;
    session
        .sim
        .world
        .grant(&content, log, 12, rules::Ql(423_100));
    let mut shell = Shell::new(session);
    // Planks that came in after the shell opened: new.
    let plank = content.items.find("plank_oak").unwrap().0;
    shell
        .session_mut()
        .sim
        .world
        .grant(&content, plank, 3, rules::Ql(150_000));
    let ui = shell.ui_mut();
    ui.page = PageRef::Bank;
    ui.bank.picked = Some(Holding::Instance(rules::InstanceId(1)));
    shell.rebuild(&ctx);
    let PageView::Bank(view) = &shell.view().page else {
        panic!("not the bank");
    };
    let pretty = ron::ser::PrettyConfig::default().new_line("\n");
    let text = ron::ser::to_string_pretty(&**view, pretty).unwrap_or_else(|e| panic!("{e}")) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/views/bank_fixture.ron");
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
