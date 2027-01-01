//! The bank and the shop through the Harness (ticket 0406): a click picks
//! a slot, a right-click opens its item menu, whose rows act; the search
//! box filters and its typing reaches nothing else; the shop's picker
//! buys. Every check reads the shell's view, its world or its hits,
//! never its cells. Key names here are the Harness's test-script names,
//! input to a test.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use game::pages::bank::{BankLayout, BankView, Do, SHOW, Says, SlotMark, SlotView};
use game::pages::bank_sort;
use game::pages::shop::{BUY, CANCEL, ShopView};
use game::session::Session;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::layout::Head;
use game::shell::modal::hit;
use game::skin::widget;
use game::text::Text;
use game::view::{ModalBody, PageView};
use rules::cheat::CheatCmd;
use rules::state::{Rarity, StackKey};
use rules::{Command, Holding};
use shuyi::assets::format::{AssetPath, DecodeCx, Formats};
use shuyi::assets::image::Image;
use shuyi::core::TurnRules;
use shuyi::prelude::Rect;
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::{PxRect, WidgetKey};

/// The game in the Harness.
type H = Harness<game::Data>;

/// A Harness past the title's New game, on `page`.
pub fn on(page: &PageRef) -> H {
    let mut h = crate::in_the_world();
    let rows = shell(&h).view().sidebar.rows.clone();
    let Some(row) = rows.iter().position(|r| r.id == page.id()) else {
        panic!("no sidebar row {page:?}");
    };
    crate::click_hit(
        &mut h,
        widget::SIDEBAR,
        u32::try_from(row).unwrap_or(u32::MAX),
    );
    assert_eq!(shell(&h).view().header.page, page.id());
    h
}

/// The shell in `h`.
pub fn shell(h: &H) -> &Shell {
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
pub fn bank(h: &H) -> BankView {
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
pub fn coins(h: &H) -> u64 {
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
    // Tools, weapons and armor take no bank slot.
    let stack = |s: &&SlotView| matches!(s.id().holding, Holding::Stack(_)) && s.copies.is_none();
    let stacks = view.slots.iter().filter(stack).count();
    assert_eq!(usize::from(view.used.unwrap().0), stacks);
    assert!(stacks < view.slots.len());
    let (x, y) = centre(&h, widget::SLOT, 0);
    h.click(x, y);
    let view = bank(&h);
    assert!(view.slots[0].has(SlotMark::Selected));
    let detail = view.detail.expect("the picked slot's detail");
    assert!(detail.ql.contains(&view.slots[0].ql), "{detail:?}");
    // A tool: it is upgraded from here too. It sells only in bundles, so one
    // button stands for Sell one and Sell all.
    assert_eq!(detail.buttons.len(), 4);
    assert_eq!(detail.wide, Some(0));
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
    // Lock, its third row: the slot is locked and the menu closes.
    let (x, y) = centre(&h, widget::MODAL, 2);
    h.click(x, y);
    let view = bank(&h);
    assert!(view.menu.is_none());
    assert!(view.slots[n].has(SlotMark::Locked));
    // A locked slot goes in no bundle: the button for it is spent.
    let held = view.slots.len();
    let (x, y) = centre(&h, widget::SLOT, n);
    h.right_click(x, y);
    assert!(!bank(&h).menu.unwrap().rows[0].enabled);
    let (row_x, row_y) = centre(&h, widget::MODAL, 0);
    h.click(row_x, row_y);
    assert!(shell(&h).view().modal.is_none());
    assert_eq!(bank(&h).slots.len(), held);
    // A click outside an open menu closes it, on something or on nothing,
    // and so does its close mark.
    let search = centre(&h, widget::BUTTON, 0);
    let nothing = (search.0, search.1 + 30 * 16);
    for close in [
        |h: &H| centre(h, widget::TAB, 0),
        |h: &H| centre(h, widget::MODAL, hit::CLOSE as usize),
    ] {
        h.right_click(x, y);
        assert!(bank(&h).menu.is_some());
        let (x, y) = close(&h);
        h.click(x, y);
        assert!(bank(&h).menu.is_none());
    }
    h.right_click(x, y);
    h.click(nothing.0, nothing.1);
    assert!(bank(&h).menu.is_none());
}

/// The name of item `id`.
fn item_name(h: &H, id: &str) -> String {
    let ctx = h.ctx();
    Text::over(ctx, &ctx.game.own.text).get(&format!("item.{id}"))
}

#[test]
fn what_was_new_is_seen_once_the_bank_is_left() {
    let mut h = on(&PageRef::Bank);
    let all = game::pages::bank::holdings(&shell(&h).session().sim, false);
    let see = |h: &mut H, seen: game::pages::bank::Seen| {
        let shell_mut = h.screen_mut::<Shell>().unwrap();
        shell_mut.ui_mut().bank.seen = Some(seen);
        h.steps(1);
    };
    let new = |h: &H| {
        bank(h)
            .slots
            .iter()
            .filter(|s| s.has(SlotMark::New))
            .count()
    };
    // A mark on everything would mark nothing.
    see(&mut h, game::pages::bank::Seen::new());
    assert_eq!(new(&h), 0);
    see(&mut h, all.into_iter().skip(1).collect());
    assert_eq!(new(&h), 1);
    let row = |h: &H, id: &str| {
        let rows = &shell(h).view().sidebar.rows;
        rows.iter().position(|r| r.id == id).unwrap()
    };
    for page in ["shop", "bank"] {
        let row = u32::try_from(row(&h, page)).unwrap();
        crate::click_hit(&mut h, widget::SIDEBAR, row);
    }
    assert_eq!(new(&h), 0);
}

/// Makes every thing in `h`'s world dear enough to sell one by one, not only in bundles.
pub fn dear(h: &mut H) {
    let sim = &mut h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .sim;
    let mut content = (*sim.content).clone();
    let items = content.items.iter().map(|(id, item)| {
        let mut item = item.clone();
        item.value.0 *= 1_000;
        (content.items.names.name(id).to_owned(), item)
    });
    content.items = rules::ids::Table::new(items.collect::<Vec<_>>());
    sim.content = std::sync::Arc::new(content);
    h.steps(2);
}

#[test]
fn sell_all_in_the_detail_sells_the_slot() {
    let mut h = on(&PageRef::Bank);
    dear(&mut h);
    let before = bank(&h);
    let n = a_tool(&before);
    let gone = before.slots[n].holding;
    let paid = coins(&h);
    let (x, y) = centre(&h, widget::SLOT, n);
    h.click(x, y);
    // The search box is button 0, Sell one 1, Sell all 2.
    let (sell_x, sell_y) = centre(&h, widget::BUTTON, 2);
    h.click(sell_x, sell_y);
    // It is the only tool of its kind: the game asks first, and to keep it
    // is the answer to press.
    let asked = shell(&h).view().modal.clone().expect("a question");
    let ModalBody::Confirm(question) = &asked.body else {
        panic!("{asked:?}")
    };
    assert!(
        question
            .question
            .contains(&item_name(&h, &before.slots[n].item).to_lowercase())
    );
    let lit: Vec<bool> = asked.buttons.iter().map(|b| b.lit).collect();
    assert_eq!(lit, [false, true]);
    let (x, y) = centre(&h, widget::MODAL, 1);
    h.click(x, y);
    assert_eq!(coins(&h), paid);
    assert_eq!(bank(&h).slots.len(), before.slots.len());
    h.click(sell_x, sell_y);
    let (x, y) = centre(&h, widget::MODAL, 0);
    h.click(x, y);
    let after = bank(&h);
    assert_eq!(after.slots.len(), before.slots.len() - 1);
    assert_eq!(Some(coins(&h) - paid), question.copper, "what it said");
    assert!(after.slots.iter().all(|s| s.holding != gone));
    assert!(coins(&h) > paid, "{} > {paid}", coins(&h));
}

#[test]
fn typing_in_the_search_box_reaches_nothing_else() {
    let mut h = on(&PageRef::Bank);
    let page = shell(&h).view().header.page.clone();
    let (x, y) = centre(&h, widget::BUTTON, 0);
    h.click(x, y);
    // Letters the keymap binds to the engine's moves, a blank and a
    // delete: all are the box's.
    h.type_text("wasdzx");
    assert_eq!(bank(&h).search, "wasdzx");
    h.keys("Backspace Backspace Backspace Backspace Backspace");
    h.type_text(" a");
    assert_eq!(bank(&h).search, "w a");
    assert!(bank(&h).searching);
    assert_eq!(h.screens(), ["title", "shell"]);
    let view = shell(&h).view();
    assert_eq!(view.header.page, page);
    assert_eq!(view.header.active, None);
    assert_eq!(bank(&h).detail, None);
    // A click elsewhere ends the typing and keeps the search.
    h.click(x, y + 30 * 16);
    let view = bank(&h);
    assert!(!view.searching);
    assert_eq!(view.search, "w a");
    // Its mark clears it.
    let (x, y) = centre(&h, widget::BUTTON, 55);
    h.click(x, y);
    assert!(bank(&h).search.is_empty() && bank(&h).search_clear.is_none());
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
    // Cancel, the close mark and a click outside close an open picker
    // without buying; a click on its box doesn't.
    let left = coins(&h);
    for close in [usize::from(CANCEL), hit::CLOSE as usize, usize::MAX] {
        let (x, y) = centre(&h, widget::OFFER, 0);
        h.click(x, y);
        let boxed = centre(&h, widget::MODAL, hit::BOX as usize);
        h.click(boxed.0, boxed.1);
        assert!(shop(&h).pick.is_some());
        let (x, y) = if close == usize::MAX {
            (boxed.0, boxed.1 + 10 * 16)
        } else {
            centre(&h, widget::MODAL, close)
        };
        h.click(x, y);
        assert!(shop(&h).pick.is_none(), "{close}");
        assert_eq!(coins(&h), left);
    }
}

#[test]
fn with_nothing_picked_the_sheet_tells_of_the_whole_bank() {
    let mut h = on(&PageRef::Bank);
    let view = bank(&h);
    assert!(view.detail.is_none() && view.whole && view.empty.is_none());
    // A line for each kind of item, then what is free and what it is
    // worth: the kinds and the free slots are the whole bank.
    let facts = &view.ledger.facts;
    let (counts, worth) = facts.split_at(facts.len() - 1);
    // What takes no slot of the bank is counted with its kind too.
    let sum: u16 = counts.iter().map(|f| f.value.parse::<u16>().unwrap()).sum();
    let (used, room) = view.used.unwrap();
    assert_eq!(sum - (view.count - used), room);
    assert!(worth[0].coins.is_some());
    // A tab for each kind of item the game has.
    let tabs: Vec<&str> = view.tabs.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(tabs, ["all", "materials", "tools", "gear"]);
    // A tab with nothing in it says so, and no longer shows the whole.
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.session_mut().sim.world.bank.instances.clear();
    let (x, y) = centre(&h, widget::TAB, 2);
    h.click(x, y);
    let view = bank(&h);
    assert!(view.slots.is_empty() && !view.whole);
    assert!(view.empty.is_some());
}

#[test]
fn an_offer_too_dear_says_why_and_its_picker_never_buys() {
    let mut h = on(&PageRef::Shop);
    let mut offers = shop(&h).offers;
    // What waits for its work has a padlock (`closed.rs`).
    offers.retain(|o| !o.locked);
    assert!(offers.iter().all(|o| o.enabled && o.why.is_none()));
    // What only improving takes isn't sold before a thing can be improved.
    let sold = |id: &str| offers.iter().any(|o| o.icon.id == id);
    // Nor a free tool to a player who has one of its kind.
    assert!(offers.iter().all(|o| o.copper > 0), "{offers:?}");
    assert!(!sold("item.whetstone") && !sold("item.water_bucket"));
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.session_mut().sim.world.coins = rules::units::Coins(0);
    h.steps(1);
    let view = shop(&h);
    assert!(view.offers.iter().any(|o| o.stock.is_some()));
    assert!(view.offers.iter().all(|o| !o.enabled && o.why.is_some()));
    assert!(view.offers.iter().all(|o| !o.about.is_empty()));
    let used = shell_used(&h);
    let (x, y) = centre(&h, widget::OFFER, 0);
    h.click(x, y);
    let (x, y) = centre(&h, widget::MODAL, usize::from(BUY));
    h.click(x, y);
    assert_eq!(shell_used(&h), used);
}

/// With no coins, the trader gives one basic tool of each kind, a basic
/// sword and a basic shield to a player who has none of its kind, all alike, and stops offering it once it is taken.
#[test]
fn a_player_without_a_tool_takes_a_crude_one_for_nothing() {
    let mut h = on(&PageRef::Shop);
    let world = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim.world;
    world.bank.instances.clear();
    world.coins = rules::units::Coins(0);
    h.steps(1);
    let free = |h: &H| -> Vec<_> {
        let offers = shop(h).offers;
        // What waits for its work has a padlock (`closed.rs`).
        let free = |o: &game::pages::shop::OfferView| o.copper == 0 && !o.locked;
        offers.into_iter().filter(free).collect()
    };
    let offers = free(&h);
    let mut icons: Vec<&str> = offers.iter().map(|o| o.icon.id.as_str()).collect();
    icons.sort_unstable();
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(
        icons,
        [
            "item.crude_buckler",
            "item.crude_carving_knife",
            "item.crude_cooking_pot",
            "item.crude_file",
            "item.crude_fishing_rod",
            "item.crude_frying_pan",
            "item.crude_hammer",
            "item.crude_hatchet",
            "item.crude_pickaxe",
            "item.crude_quern",
            "item.crude_saw",
            "item.crude_shortsword",
            "item.crude_shovel",
            "item.crude_sickle",
            "item.crude_stone_chisel",
        ]
    );
    assert!(offers.iter().all(|o| o.enabled && o.ql == offers[0].ql));
    for left in (0..offers.len()).rev() {
        let at = shop(&h).offers.iter().position(|o| o.copper == 0).unwrap();
        let (x, y) = centre(&h, widget::OFFER, at);
        h.click(x, y);
        // One click takes it: there is nothing to ask (ticket 0617).
        assert_eq!(shop(&h).pick, None);
        assert_eq!(free(&h).len(), left);
    }
}

/// A save from before the sword and the shield is offered both for nothing,
/// and nothing else; a new player neither.
#[test]
fn a_player_with_no_sword_or_shield_is_offered_crude_ones() {
    let mut h = on(&PageRef::Shop);
    let free = |h: &H| -> Vec<String> {
        let offers = shop(h).offers.into_iter();
        let offers = offers.filter(|o| o.copper == 0 && !o.locked);
        offers.map(|o| o.icon.id).collect()
    };
    assert_eq!(free(&h), [""; 0]);
    let world = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim.world;
    for worn in std::mem::take(&mut world.equipped).into_values() {
        world.bank.instances.remove(&worn);
    }
    h.steps(1);
    assert_eq!(free(&h), ["item.crude_shortsword", "item.crude_buckler"]);
    // Taken, each is in hand at once.
    for left in [1, 0] {
        let (x, y) = centre(&h, widget::OFFER, 0);
        h.click(x, y);
        assert_eq!(free(&h).len(), left);
    }
    assert_eq!(
        game::pages::combat::figure(&shell(&h).session().sim),
        "you.swords.shield"
    );
    let bought = shell(&h).session().sim.world.equipped.len();
    assert_eq!(bought, 2);
}

/// The sheet of a sword says how it fights, and a shield's how often it
/// blocks.
#[test]
fn the_sheet_of_a_sword_and_a_shield_says_what_they_do() {
    let mut h = on(&PageRef::Bank);
    let mut facts = |item: &str| {
        let slots = bank(&h).slots;
        let at = slots.iter().position(|s| s.item == item).unwrap();
        let (x, y) = centre(&h, widget::SLOT, at);
        h.click(x, y);
        let detail = bank(&h).detail.unwrap();
        assert!(detail.kept.is_some(), "worn: not sold");
        let all = detail.facts.into_iter();
        let all = all.map(|f| format!("{}: {}", f.label, f.value));
        all.collect::<Vec<_>>().join(", ")
    };
    let sword = facts("shortsword");
    assert!(sword.contains("Trains: Swords"), "{sword}");
    assert!(
        sword.contains("Damage: 1.2-3.6, Attack time: 2.4s"),
        "{sword}"
    );
    let shield = facts("wooden_buckler");
    assert!(shield.contains("Trains: Shields"), "{shield}");
    assert!(shield.contains("Block: 7"), "{shield}");
}

/// Eat eats one and its meal shows in the header; another asks first while
/// much of it is left; Auto-eat turns on and off.
#[test]
fn food_is_eaten_from_its_sheet_and_shows_in_the_header() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Pantry);
    let session = h.screen_mut::<Shell>().unwrap().session_mut();
    let content = session.sim.content.clone();
    let stew = content.items.find("meat_stew").unwrap().0;
    session
        .sim
        .world
        .grant(&content, stew, 3, rules::Ql(500_000));
    h.steps(1);
    let at = |h: &H| {
        let slots = bank(h).slots;
        slots.iter().position(|s| s.item == "meat_stew").unwrap()
    };
    let press = |h: &mut H, what: Do| {
        let slot = &bank(h).slots[at(h)];
        let n = slot.does.iter().position(|d| *d == what).unwrap();
        let (x, y) = centre(h, widget::BUTTON, 1 + n);
        h.click(x, y);
    };
    let (x, y) = centre(&h, widget::SLOT, at(&h));
    h.click(x, y);
    // Turn into bundle, Sell lower, Lock, Eat and Auto-eat.
    assert_eq!(bank(&h).detail.unwrap().buttons.len(), 5);
    assert!(shell(&h).view().header.meal.is_none());
    press(&mut h, Do::Eat);
    let meal = shell(&h).view().header.meal.clone().expect("a meal");
    assert!(meal.name.contains("stew") && !meal.facts.is_empty());
    assert_eq!(bank(&h).slots[at(&h)].count, "2");
    // A second one asks, and nothing is eaten until it is answered.
    press(&mut h, Do::Eat);
    assert!(shell(&h).view().modal.is_some());
    assert_eq!(bank(&h).slots[at(&h)].count, "2");

    let shell_ = h.screen_mut::<Shell>().unwrap();
    shell_.ui_mut().modal = None;
    h.steps(1);
    for on in [true, false] {
        press(&mut h, Do::AutoEat);
        assert_eq!(bank(&h).slots[at(&h)].auto_eat, Some(on));
    }
}

/// Puts `n` of each of `ids` in the world of `h`.
fn grant(h: &mut H, ids: &[&str], n: u32) {
    let Some(shell) = h.screen_mut::<Shell>() else {
        panic!("no shell");
    };
    let session = shell.session_mut();
    let content = session.sim.content.clone();
    for id in ids {
        let Some((item, _)) = content.items.find(id) else {
            panic!("no item {id}");
        };
        let world = &mut session.sim.world;
        world.grant(&content, item, n, rules::Ql(500_000));
    }
    h.steps(1);
}

/// Clicks the sidebar's row of `page`.
pub fn go(h: &mut H, page: &PageRef) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows.iter().position(|r| r.id == page.id());
    let row = row.unwrap_or_else(|| panic!("no sidebar row {page:?}"));
    let (x, y) = centre(h, widget::SIDEBAR, row);
    h.click(x, y);
}

/// The items on the page shown, in order.
pub fn items(h: &H) -> Vec<String> {
    bank(h).slots.into_iter().map(|s| s.item).collect()
}

/// A pantry of hundreds works out only the slots in sight, and what is picked
/// is still sold from its sheet once it is scrolled away.
#[test]
fn a_full_pantry_shows_a_window_and_sells_what_is_out_of_it() {
    use game::shell::scroll::{Bar, Part, item as arrow};
    let mut h = on(&PageRef::Pantry);
    h.show_debug("cheat_hoard");
    h.steps(2);
    let top = bank(&h);
    let sight = usize::from(top.rows) * usize::from(top.cols);
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!((top.first, top.slots.len()), (0, sight));
    assert!(usize::from(top.count) > 2 * sight, "{}", top.count);
    let (x, y) = centre(&h, widget::SLOT, 1);
    h.click(x, y);
    let gone = bank(&h).picked.expect("the slot picked").holding;
    let down = arrow(Bar::Page, Part::Down) as usize;
    for _ in 0..3 {
        let (x, y) = centre(&h, widget::SCROLL, down);
        h.click(x, y);
    }
    dear(&mut h);
    let view = bank(&h);
    assert_eq!(view.first, 3 * u16::from(view.cols));
    assert_eq!(view.slots.len(), sight);
    assert!(view.slots.iter().all(|s| s.holding != gone));
    // A slot in sight is hit by its place among them all, not its own.
    let place = usize::from(view.first) + 2;
    let (x, y) = centre(&h, widget::SLOT, place);
    h.right_click(x, y);
    let open = bank(&h);
    assert_eq!(open.menu.unwrap().slot as usize, place);
    assert_eq!(open.open.unwrap().holding, view.slots[2].holding);
    let (x, y) = centre(&h, widget::MODAL, hit::CLOSE as usize);
    h.click(x, y);
    // Sell all, for the one picked first.
    assert_eq!(bank(&h).picked.map(|s| s.holding), Some(gone));
    let (x, y) = centre(&h, widget::BUTTON, 2);
    h.click(x, y);
    if shell(&h).view().modal.is_some() {
        let (x, y) = centre(&h, widget::MODAL, 0);
        h.click(x, y);
    }
    let after = bank(&h);
    assert_eq!((after.count, after.picked), (view.count - 1, None));
    // The last row, whose end is empty, is the furthest it goes.
    for _ in 0..200 {
        let (x, y) = centre(&h, widget::SCROLL, down);
        h.click(x, y);
    }
    let end = bank(&h);
    assert_eq!(
        usize::from(end.first) + end.slots.len(),
        usize::from(end.count)
    );
}

/// Food and ingredients are on the pantry's page alone and take no slot;
/// each page keeps its own search and pick.
#[test]
fn the_pantry_shows_food_and_the_bank_everything_else() {
    let mut h = on(&PageRef::Pantry);
    let view = bank(&h);
    assert!(view.pantry && view.used.is_none());
    assert!(view.slots.is_empty() && view.empty.is_some());
    let tabs: Vec<&str> = view.tabs.iter().map(|t| t.id.as_str()).collect();
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(tabs, ["all", "dish", "drink", "ingredients", "corpse"]);
    let used = shell_used(&h);
    let food = ["ale_posset", "blackberry", "meat_stew", "salt"];
    grant(&mut h, &food, 3);
    grant(&mut h, &["branch"], 3);
    assert_eq!(items(&h), food);
    assert!(bank(&h).empty.is_none());
    assert_eq!(shell_used(&h), used + 1);
    assert_eq!(shell(&h).view().header.bank.0, used + 1);
    for (tab, kept) in [
        (1, vec!["meat_stew"]),
        (2, vec!["ale_posset"]),
        (3, vec!["blackberry", "salt"]),
    ] {
        let (x, y) = centre(&h, widget::TAB, tab);
        h.click(x, y);
        assert_eq!(items(&h), kept);
    }
    let (x, y) = centre(&h, widget::TAB, 0);
    h.click(x, y);
    // The ledger counts what is there, and says there is no limit.
    let facts = bank(&h).ledger.facts;
    let counts: Vec<&str> = facts.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(counts[..3], ["1", "1", "2"]);
    // A search here is not the bank's, nor is a pick.
    let (x, y) = centre(&h, widget::BUTTON, 0);
    h.click(x, y);
    h.type_text("sal");
    assert_eq!(items(&h), ["salt"]);
    let (x, y) = centre(&h, widget::SLOT, 0);
    h.click(x, y);
    assert!(bank(&h).detail.is_some());
    go(&mut h, &PageRef::Bank);
    let view = bank(&h);
    assert!(!view.pantry && !view.searching && view.detail.is_none());
    let held = items(&h);
    assert!(held.contains(&"branch".to_owned()));
    assert!(food.iter().all(|id| !held.iter().any(|item| item == id)));
    // Tools take no slot.
    let content = shell(&h).session().sim.content.clone();
    let stacks = held.iter().filter(|id| {
        let (_, def) = content.items.find(id).unwrap();
        def.stack
    });
    assert_eq!(stacks.count(), usize::from(view.used.unwrap().0));
    go(&mut h, &PageRef::Pantry);
    assert_eq!(items(&h), ["salt"]);
}

/// What came in is marked new on the page it is on, until that page is left.
#[test]
fn new_food_is_marked_in_the_pantry_until_it_is_left() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Pantry);
    grant(&mut h, &["blackberry", "salt", "thyme"], 1);
    go(&mut h, &PageRef::Bank);
    grant(&mut h, &["meat_stew"], 1);
    go(&mut h, &PageRef::Pantry);
    let new = |h: &H| -> Vec<String> {
        let slots = bank(h).slots.into_iter();
        slots
            .filter(|s| s.has(SlotMark::New))
            .map(|s| s.item)
            .collect()
    };
    assert_eq!(new(&h), ["meat_stew"]);
    go(&mut h, &PageRef::Bank);
    go(&mut h, &PageRef::Pantry);
    assert_eq!(new(&h), [""; 0]);
    // With everything new nothing is marked, nor in what a tab keeps.
    let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
    ui.pantry.seen = Some(game::pages::bank::Seen::new());
    let (x, y) = centre(&h, widget::TAB, 1);
    h.click(x, y);
    assert_eq!(items(&h), ["meat_stew"]);
    assert_eq!(new(&h), [""; 0]);
}

/// The meal in the header leads to where food is kept.
#[test]
fn the_meal_leads_to_the_pantry() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Pantry);
    grant(&mut h, &["meat_stew"], 2);
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let stew = sim.content.items.find("meat_stew").unwrap().0;
    let food = rules::state::StackKey::common(stew);
    let eat = rules::Command::Body(rules::body::BodyCmd::Eat { food });
    shuyi::core::TurnRules::apply(sim, &eat).unwrap();
    go(&mut h, &PageRef::Shop);
    let meal = game::view::header::MEAL as usize;
    let (x, y) = centre(&h, widget::HEADER, meal);
    h.click(x, y);
    assert_eq!(shell(&h).view().header.page, "pantry");
}

/// The bank's slots used in `h`.
fn shell_used(h: &H) -> u16 {
    let sim = &shell(h).session().sim;
    sim.world.bank.used(&sim.content)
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

#[test]
fn the_best_tool_of_its_kind_is_not_sold_unasked() {
    let mut h = on(&PageRef::Bank);
    let content = h.ctx().game.own.clone();
    let hatchet = content.items.find("hatchet").expect("a hatchet").0;
    let world = &mut h
        .screen_mut::<Shell>()
        .expect("the shell")
        .session_mut()
        .sim
        .world;
    world.grant(&content, hatchet, 1, rules::Ql(620_000));
    h.steps(1);
    let asks: Vec<(u32, bool)> = bank(&h)
        .slots
        .iter()
        .filter(|s| s.item == "hatchet")
        .map(|s| (s.ql_raw, s.ask.is_some()))
        .collect();
    assert!(asks.len() > 1, "{asks:?}");
    assert!(
        asks.iter().all(|&(ql, ask)| ask == (ql == 620_000)),
        "{asks:?}"
    );
}

/// A draught is asked about only when it takes the place of another kind, and a
/// wishbone always; both are done by the bank's own buttons.
#[test]
fn a_draught_and_a_wishbone_ask_before_what_cant_be_undone() {
    use game::pages::draughts;
    use rules::cheat::CheatCmd;
    use rules::draughts::DraughtCmd;
    use rules::state::StackKey;
    use rules::{Command, Holding, Sim, Steps};
    use shuyi::core::TurnRules;

    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = game::content_files::build(&game::game().bundle());
    let content = std::sync::Arc::new(content.unwrap_or_else(|e| panic!("{e:?}")));
    let text = game::text::Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    let mut sim = Sim::new(content.clone(), 1);
    let Some((bone, _)) = content.items.find("wishbone") else {
        return;
    };
    let id = |name: &str| content.items.find(name).expect("an item").0;
    let (wood, saw) = (id("draught_woodcutting"), id("draught_carpentry"));
    let ql = rules::Ql(500_000);
    for item in [wood, wood, saw] {
        let count = 1;
        let grant = Command::Cheat(CheatCmd::Grant { item, count, ql });
        assert!(sim.apply(&grant).is_ok());
    }
    let key = |sim: &Sim, item| {
        let mut held = sim.world.bank.stacks_of(item);
        held.next().map_or(StackKey::common(item), |(key, _)| key)
    };
    let sure = |sim: &Sim, item| {
        let held = Holding::Stack(key(sim, item));
        draughts::sure(sim, (item, held), &text, &fmt)
    };
    assert_eq!(sure(&sim, wood), None);
    let drink = Command::Draught(DraughtCmd::Drink(key(&sim, wood)));
    assert!(sim.apply(&drink).is_ok());
    assert_eq!(sure(&sim, wood), None, "more of the same loses nothing");
    let asked = sure(&sim, saw).expect("another kind asks").question;
    let left = fmt.duration_steps(Steps::secs(12 * 3_600).0);
    assert!(asked.contains(&left), "{asked}");
    let skill = content.skills.find("woodcutting").expect("a skill").0;
    let banner = draughts::banner(&sim, skill, &text, &fmt);
    assert_eq!(banner, Some(format!("Elixir: +8 for {left} more")));
    // No wishbone, no button; with one, the thing says what it becomes.
    let (thing, held) = sim.world.bank.instances.iter().next().expect("a thing");
    let (thing, item) = (Holding::Instance(*thing), held.item);
    assert!(!draughts::can_be_raised(&sim, thing));
    let count = 1;
    let grant = Command::Cheat(CheatCmd::Grant {
        item: bone,
        count,
        ql,
    });
    assert!(sim.apply(&grant).is_ok());
    assert!(draughts::can_be_raised(&sim, thing));
    let asked = draughts::sure(&sim, (item, thing), &text, &fmt);
    let asked = asked.expect("a wishbone asks").question;
    assert!(asked.contains("becomes Rare"), "{asked}");
}

/// What a thing takes away is told as such, each on a line of its own; armor says
/// every kind of blow it stops; and a wishbone, which nobody buys, says so, with
/// no price, and fits its button in on the thing it is for.
#[test]
fn a_sheet_says_what_a_thing_takes_and_what_cant_be_sold() {
    use game::pages::wear_facts;
    use rules::Sim;

    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = game::content_files::build(&game::game().bundle());
    let content = std::sync::Arc::new(content.unwrap_or_else(|e| panic!("{e:?}")));
    let text = game::text::Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    let sim = Sim::new(content.clone(), 1);
    let Some((brew, def)) = content.items.find("goblin_brew") else {
        return;
    };
    let ql = rules::Ql(600_000);
    let facts = |item| wear_facts::facts(&sim, item, ql, &text, &fmt);
    let of = |item, label: &str| {
        let fact = facts(item).into_iter().find(|f| f.label == label);
        fact.map(|f| f.value)
    };
    assert_eq!(of(brew, "Damage").as_deref(), Some("+11%"));
    assert_eq!(of(brew, "Defense").as_deref(), Some("-3.3"));
    let cure = def.cure.as_ref().expect("a cure");
    let does = wear_facts::does(&sim, cure, ql, &text, &fmt);
    assert_eq!(does, "11% more damage · 3.30 less defense");
    let (jacket, _) = content.items.find("dragonscale_jacket").expect("a jacket");
    let labels: Vec<String> = facts(jacket).into_iter().map(|f| f.label).collect();
    let labels = labels.join(", ");
    for kind in [
        "Cuts",
        "Blunt hits",
        "Stabs",
        "Bites",
        "Fire",
        "Frost",
        "Venom",
    ] {
        assert!(labels.contains(kind), "{kind}: {labels}");
    }

    let mut h = crate::in_the_world();
    let (bone, _) = content.items.find("wishbone").expect("a wishbone");
    let shell = h.screen_mut::<Shell>().expect("the shell");
    let world = &mut shell.session_mut().sim.world;
    world.grant(&content, jacket, 1, ql);
    world.grant(&content, bone, 1, ql);
    let key = world.bank.stacks_of(bone).next().map(|(key, _)| key);
    let shell = h.screen_mut::<Shell>().expect("the shell");
    shell.ui_mut().page = PageRef::Bank;
    let mut sheet = |holding| {
        let shell = h.screen_mut::<Shell>().expect("the shell");
        shell.ui_mut().bank.picked = Some(holding);
        h.steps(1);
        match &h.screen::<Shell>().expect("the shell").view().page {
            PageView::Bank(bank) => bank.detail.clone().expect("a sheet"),
            other => panic!("{other:?}"),
        }
    };
    let bone = sheet(Holding::Stack(key.expect("one")));
    assert_eq!(bone.kept.as_deref(), Some("Can't be sold"));
    assert!(bone.facts.iter().all(|f| f.coins.is_none()), "{bone:?}");
    // Counted by now: the tray of its item and rarity.
    let jacket = sheet(Holding::Stack(rules::state::StackKey::common(jacket)));
    assert_eq!(jacket.buttons.len(), 6, "{:?}", jacket.buttons);
}

/// Clicks `widget`'s hit `item`.
pub fn press(h: &mut H, widget: WidgetKey, item: usize) {
    let (x, y) = centre(h, widget, item);
    h.click(x, y);
}

/// Opens the menu of orders and picks its row `row`.
pub fn order(h: &mut H, row: usize) {
    press(h, widget::BUTTON, bank_sort::SORT as usize);
    assert!(bank(h).sort.menu.is_some());
    press(h, widget::MODAL, row);
    assert!(bank(h).sort.menu.is_none(), "a pick closes it");
}

/// The bank is sorted by name, quality, amount or value, either way round, with the
/// search and the tabs, and each of the two pages in its own way (ticket 0711).
#[test]
fn the_slots_are_sorted_as_the_player_likes() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    // Better than the tools of a new world.
    grant(&mut h, &["branch", "shaft", "handle"], 9);
    let own = items(&h);
    let first = bank(&h).sort;
    assert_eq!(first.by.label, "Sort: Default");
    assert!(first.way.is_none() && !first.by.lit);
    press(&mut h, widget::BUTTON, bank_sort::SORT as usize);
    let menu = bank(&h).sort.menu.expect("the menu");
    let rows: Vec<_> = menu.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(rows, ["Default", "Name", "Quality", "Amount", "Value"]);
    // A click elsewhere closes it and does nothing else.
    press(&mut h, widget::SLOT, 0);
    assert!(bank(&h).sort.menu.is_none() && bank(&h).picked.is_none());
    // The best first, then the worst.
    let ql = |h: &H| -> Vec<u32> { bank(h).slots.iter().map(|s| s.ql_raw).collect() };
    order(&mut h, 2);
    let best = ql(&h);
    assert!(best.is_sorted_by(|a, b| a >= b), "{best:?}");
    assert!(best.first() > best.last());
    let way = bank(&h).sort.way.expect("the way round");
    assert_eq!((way.label.as_str(), way.lit), ("Best first", false));
    press(&mut h, widget::BUTTON, bank_sort::WAY as usize);
    assert!(ql(&h).is_sorted());
    assert_eq!(bank(&h).sort.way.unwrap().label, "Worst first");
    // By name, on a tab too.
    order(&mut h, 1);
    let named = |h: &H| -> Vec<String> {
        let names = items(h).into_iter().map(|id| item_name(h, &id));
        names.map(|name| name.to_lowercase()).collect()
    };
    let whole = named(&h);
    assert!(whole.is_sorted(), "{whole:?}");
    press(&mut h, widget::TAB, 2);
    let some = named(&h);
    assert!(some.is_sorted() && some.len() < whole.len() && !some.is_empty());
    press(&mut h, widget::TAB, 0);
    // The pantry is as it was, and the bank is as the player left it.
    go(&mut h, &PageRef::Pantry);
    assert!(bank(&h).sort.way.is_none());
    go(&mut h, &PageRef::Bank);
    assert_eq!(named(&h), whole);
    order(&mut h, 0);
    assert_eq!(items(&h), own);
}

/// The price of all of it has its name beside it, however long the price is and
/// whatever the slots are sorted by.
#[test]
fn the_total_keeps_its_name_in_every_order() {
    let mut h = on(&PageRef::Bank);
    let name = h.ctx().text("bank.fact.worth").to_string();
    let session = h.screen_mut::<Shell>().unwrap().session_mut();
    let items = session.sim.content.items.iter();
    let stacks = items.filter(|(id, def)| def.stack && !session.sim.content.in_pantry(*id));
    let (_, dear) = stacks.max_by_key(|(_, def)| def.value).unwrap();
    let dear = dear.id.clone();
    grant(&mut h, &[&dear], 20_000_000);
    assert!(
        bank(&h).worth > 100_000_000 || !game::has_private_files(),
        "{}",
        bank(&h).worth
    );
    for row in 0..5 {
        order(&mut h, row);
        let foot = BankLayout::of(&Shell::layout(h.ctx(), Head::Plain).page).foot;
        let words = h.game().buffer().texts();
        let named = words
            .iter()
            .any(|run| run.text == name && run.rect.y >= foot.y - 4);
        assert!(named, "order {row}");
    }
}

/// The trays say the names of what is in them until the player asks for the qualities,
/// in the bank and in the pantry alike, and while things are chosen (ticket 0738).
#[test]
fn a_tray_says_the_name_or_the_quality() {
    use game::pages::bank_select::SELECT;
    let mut h = on(&PageRef::Bank);
    let says = |h: &H| -> [bool; 2] {
        let slot = &bank(h).slots[0];
        let (x, y) = centre(h, widget::SLOT, 0);
        let texts = h.game().buffer().texts().iter();
        let on_it = texts.filter(|run| (run.rect.x - x).abs() < 40 && (run.rect.y - y).abs() < 40);
        let words: Vec<&str> = on_it.map(|run| run.text.as_str()).collect();
        let named = !words.is_empty() && slot.name.starts_with(words[0]);
        [named, words.contains(&slot.ql.as_str())]
    };
    for slot in &bank(&h).slots {
        assert_eq!(slot.name, item_name(&h, &slot.item), "the whole name");
    }
    assert_eq!(says(&h), [true, false]);
    let shows = |h: &H| (bank(h).show.label, bank(h).show.lit, bank(h).says);
    assert_eq!(shows(&h), ("Show: Name".to_owned(), false, Says::Name));
    press(&mut h, widget::BUTTON, SHOW as usize);
    assert_eq!(shows(&h), ("Show: Quality".to_owned(), true, Says::Quality));
    assert_eq!(says(&h), [false, true]);
    // The hint of a tray says both.
    let (x, y) = centre(&h, widget::SLOT, 0);
    h.point(x, y);
    let slot = bank(&h).slots[0].clone();
    let both = format!("{}, quality {}. ", slot.name, slot.ql);
    let hint = shell(&h).view().hint.clone();
    assert!(hint.starts_with(&both), "{hint}");
    // It turns while things are chosen, and lets go of none.
    press(&mut h, widget::BUTTON, SELECT as usize);
    let free = bank(&h).slots.iter().position(SlotView::can_be_chosen);
    let free = free.expect("a slot that is not in use");
    press(&mut h, widget::SLOT, free);
    press(&mut h, widget::BUTTON, SHOW as usize);
    let view = bank(&h);
    assert!(view.says == Says::Name && view.slots[free].has(SlotMark::Ticked));
    press(&mut h, widget::BUTTON, SHOW as usize);
    go(&mut h, &PageRef::Pantry);
    assert_eq!(bank(&h).says, Says::Quality, "one choice for both");
}

/// The pictures on the trays keep their place and their size, whichever is written under
/// them (ticket 0751), in the bank and in the pantry.
#[test]
fn the_pictures_stand_still_when_names_turn_to_qualities() {
    let mut h = on(&PageRef::Bank);
    let drawn = |h: &H| {
        let buf = h.game().buffer();
        let trays: Vec<_> = buf
            .hits()
            .iter()
            .filter(|hit| hit.widget == widget::SLOT)
            .collect();
        let sprites = buf.sprites();
        let icons = sprites
            .iter()
            .filter(|s| s.dest.w == s.dest.h && s.dest.w >= 32);
        let on_tray = icons.filter(|s| {
            let (x, y) = (s.dest.x + s.dest.w / 2, s.dest.y + s.dest.h / 2);
            trays.iter().any(|tray| tray.rect.contains(x, y))
        });
        on_tray.map(|s| (s.src, s.dest)).collect::<Vec<_>>()
    };
    for page in [PageRef::Bank, PageRef::Pantry] {
        go(&mut h, &page);
        h.steps(1);
        let before = (bank(&h).says, drawn(&h));
        press(&mut h, widget::BUTTON, SHOW as usize);
        let after = (bank(&h).says, drawn(&h));
        assert_ne!(before.0, after.0);
        assert_eq!(before.1, after.1, "{page:?}");
        // The public files have no pictures.
        let bundle = &h.ctx().game.bundle;
        if bundle.is_private(&bundle.display_path("skin/icons.ron")) {
            assert!(before.1.len() >= bank(&h).slots.len().min(8), "{page:?}");
        }
    }
}

/// The game's sheets of pictures, each decoded once.
#[derive(Default)]
struct Sheets(BTreeMap<String, Image>);

impl Sheets {
    /// Whether the pixel at `(x, y)` of the sheet `path` is seen.
    fn seen(&mut self, h: &H, path: &str, (x, y): (i32, i32)) -> bool {
        let sheet = self.0.entry(path.to_owned()).or_insert_with(|| {
            let bytes = h.ctx().game.bundle.bytes(path);
            let bytes = bytes.unwrap_or_else(|| panic!("no {path}"));
            let sheet = Formats::standard().decode(&AssetPath::new(path), &bytes, &DecodeCx::new());
            sheet.unwrap_or_else(|e| panic!("{path}: {e:?}"))
        });
        let at = |n: i32| u32::try_from(n).unwrap_or(u32::MAX);
        sheet.pixel(at(x), at(y)).is_some_and(|p| p[3] > 0)
    }
}

/// How wide a tray's rim is.
const RIM: i32 = 4;

/// The icons on the page of `h` that lie in a tray, each with whether one of its pixels
/// that are seen is on the tray's rim or past it.
fn on_the_rim(h: &H, sheets: &mut Sheets) -> Vec<(PxRect, bool)> {
    use game::skin::Piece;
    let skin = game::skin::of(&h.ctx().game);
    let art = skin.art().unwrap_or_else(|| panic!("no art"));
    let rims = [
        Piece::Tray,
        Piece::TrayRare,
        Piece::TrayMasterwork,
        Piece::TrayFabled,
        Piece::TrayLit,
        Piece::TrayEmpty,
    ];
    let rims = rims.map(|rim| art.piece(rim).unwrap_or_else(|| panic!("no {rim:?}")));
    let icons = skin.picture_of("item.hatchet");
    let icons = icons.unwrap_or_else(|| panic!("no hatchet")).image;
    let (mut from, mut trays, mut out) = ((0, 0), Vec::<PxRect>::new(), Vec::new());
    for sprite in h.game().buffer().sprites() {
        let (src, dest) = (sprite.src, sprite.dest);
        // A tray is laid in parts, its first corner before its last.
        for rim in rims.iter().filter(|rim| rim.image == sprite.image) {
            let all = PxRect::from(rim.rect);
            if (src.x, src.y) == (all.x, all.y) {
                from = (dest.x, dest.y);
            }
            if (src.x + src.w, src.y + src.h) == (all.x + all.w, all.y + all.h) {
                let (w, h) = (dest.x + dest.w - from.0, dest.y + dest.h - from.1);
                trays.push(Rect::new(from.0, from.1, w, h));
            }
        }
        if sprite.image != icons {
            continue;
        }
        let middle = (dest.x + dest.w / 2, dest.y + dest.h / 2);
        let Some(tray) = trays.iter().rfind(|t| t.contains(middle.0, middle.1)) else {
            continue;
        };
        let inside = Rect::new(
            tray.x + RIM,
            tray.y + RIM,
            tray.w - 2 * RIM,
            tray.h - 2 * RIM,
        );
        let zoom = dest.w / src.w;
        let dots = (0..src.h).flat_map(|y| (0..src.w).map(move |x| (x, y)));
        let bleeds = dots.into_iter().any(|(x, y)| {
            let (left, top) = (dest.x + x * zoom, dest.y + y * zoom);
            let within =
                inside.contains(left, top) && inside.contains(left + zoom - 1, top + zoom - 1);
            !within && sheets.seen(h, sprite.image.path(), (src.x + x, src.y + y))
        });
        out.push((dest, bleeds));
    }
    out
}

/// No picture lies on the rim of its tray (ticket 0761): of every item there is, common
/// and rare, in the bank and the pantry, with names and with qualities; and what is
/// written under it is clear of it, but for the first of two lines, which has its plate.
#[test]
fn no_picture_lies_on_the_rim_of_its_tray() {
    // The public files have no pictures.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    let session = h.screen_mut::<Shell>().expect("the shell").session_mut();
    let content = session.sim.content.clone();
    let rarities = [
        Rarity::Common,
        Rarity::Rare,
        Rarity::Supreme,
        Rarity::Fantastic,
    ];
    for (n, item) in content.items.names.ids().enumerate() {
        let give = CheatCmd::Stock {
            item,
            rarity: rarities[n % 4],
            count: 1,
            ql: rules::Ql(500_000),
            best: rules::Ql(500_000),
        };
        let _ = session.sim.apply(&Command::Cheat(give));
        // Where rarity has no hold on it, or no slot is left.
        session
            .sim
            .world
            .grant(&content, item, 1, rules::Ql(500_000));
    }
    h.steps(1);
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let words = Text::over(&ctx, &content.text);
    let (mut sheets, mut bad) = (Sheets::default(), BTreeSet::new());
    for says in [Says::Name, Says::Quality] {
        go(&mut h, &PageRef::Bank);
        if bank(&h).says != says {
            press(&mut h, widget::BUTTON, SHOW as usize);
        }
        let mut seen = BTreeSet::new();
        for (item, def) in content.items.iter() {
            if seen.contains(&def.id) {
                continue;
            }
            let shell = h.screen_mut::<Shell>().expect("the shell");
            let sim = shell.session().sim.clone();
            let of = rarities.map(|rarity| StackKey {
                rarity,
                ..StackKey::common(item)
            });
            let held = of.into_iter().find(|key| sim.world.bank.count(*key) > 0);
            let what = Holding::Stack(held.unwrap_or(of[0]));
            game::pages::bank::show(shell.ui_mut(), &sim, what, 8, &words);
            h.steps(1);
            let icons = on_the_rim(&h, &mut sheets);
            let view = bank(&h);
            let slots: Vec<(u32, PxRect)> = h
                .game()
                .buffer()
                .hits()
                .iter()
                .filter(|hit| hit.widget == widget::SLOT)
                .map(|hit| (hit.item, hit.rect))
                .collect();
            for (n, tray) in slots {
                let Some(slot) = u16::try_from(n).ok().and_then(|n| view.slot(n)) else {
                    continue;
                };
                let own = icons
                    .iter()
                    .find(|(icon, _)| tray.contains(icon.x + icon.w / 2, icon.y + icon.h / 2));
                let Some((icon, bleeds)) = own else {
                    continue;
                };
                seen.insert(slot.item.clone());
                if *bleeds {
                    bad.insert(format!("{says:?}: {} on its rim", slot.item));
                }
                let text = match says {
                    Says::Name => &slot.name,
                    Says::Quality => &slot.ql,
                };
                let runs = h.game().buffer().texts().iter();
                let mut under =
                    runs.filter(|run| run.text == *text && tray.contains(run.rect.x, run.rect.y));
                if under.any(|run| run.rect.y < icon.y + icon.h) {
                    bad.insert(format!("{says:?}: {} under its words", slot.item));
                }
            }
        }
        assert!(seen.len() > 700, "{} items were seen", seen.len());
    }
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
}

/// The picture on an item's sheet is one size, whatever there is to say of the thing: 64
/// pixels wide, and 48 for the few with no room for that (ticket 0762).
#[test]
fn the_picture_on_the_sheet_is_one_size() {
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    // Many of each thing kept one by one, whose sheets have the most to say.
    h.show_debug(game::shell::cheats::SPARES);
    h.steps(1);
    let session = h.screen_mut::<Shell>().expect("the shell").session_mut();
    let content = session.sim.content.clone();
    for item in content.items.names.ids() {
        let world = &mut session.sim.world;
        world.grant(&content, item, 1, rules::Ql(900_000));
    }
    let sim = session.sim.clone();
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let words = Text::over(&ctx, &content.text);
    let icons = game::skin::of(&h.ctx().game);
    let icons = icons.picture_of("item.hatchet").expect("a hatchet").image;
    let (mut sizes, mut small) = (BTreeMap::<i32, u32>::new(), Vec::new());
    for (item, def) in content.items.iter() {
        let shell = h.screen_mut::<Shell>().expect("the shell");
        // As it lies there: a sure material is always Rare.
        let rarity = rules::rarity::sure::lies_as(&content, item, Rarity::Common);
        let what = Holding::Stack(StackKey {
            rarity,
            ..StackKey::common(item)
        });
        game::pages::bank::show(shell.ui_mut(), &sim, what, 8, &words);
        h.steps(1);
        let sheet = BankLayout::of(&Shell::layout(h.ctx(), Head::Plain).page).sheet;
        let sprites = h.game().buffer().sprites();
        let mut on_it = sprites
            .iter()
            .filter(|s| s.image == icons && s.dest.w >= 48 && sheet.contains(s.dest.x, s.dest.y));
        let size = on_it.next().map_or(0, |s| s.dest.w);
        *sizes.entry(size).or_default() += 1;
        if size != 64 {
            small.push(def.id.as_str());
        }
    }
    assert!(
        sizes.keys().all(|size| [48, 64].contains(size)),
        "{sizes:?}: {small:?}"
    );
    assert!(
        small.len() * 25 < usize::from(content.items.len()),
        "{sizes:?}: {small:?}"
    );
    for id in ["crude_stone_chisel", "stone_chisel", "hatchet"] {
        assert!(!small.contains(&id), "{id}");
    }
}

/// The other trays whose rim says how rare a thing is, or that hold one item, in the
/// pictures of the gallery that show them.
#[test]
fn no_picture_lies_on_the_rim_of_any_other_tray() {
    if !game::has_private_files() {
        return;
    }
    let names = [
        "rare-bank",
        "rare-tool",
        "rare-strap",
        "rare-home-make",
        "rare-away",
        "find-card-bank",
        "find-masterwork",
        "find-fabled",
        "bank-hold",
        "bank-hold-one",
        "bank-hold-quality",
        "pantry-full",
        "pantry-quality",
        "character",
        "gear",
        "upgrade-worn",
        "collection-finds",
        "combat-dressed",
    ];
    let mut sheets = Sheets::default();
    let mut bad = Vec::new();
    for [name, channels, _] in crate::fits::gallery() {
        if !names.contains(&name) {
            continue;
        }
        let mut h = crate::gpu::on_page(channels);
        h.steps(30);
        let icons = on_the_rim(&h, &mut sheets);
        assert!(!icons.is_empty(), "{name}: no icon in a tray");
        let over = icons.iter().filter(|(_, bleeds)| *bleeds);
        bad.extend(over.map(|(icon, _)| format!("{name}: {icon:?}")));
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Work that adds to a slot doesn't move it under the pointer; a new thing goes
/// where it belongs, and all is sorted anew when the page is opened again.
#[test]
fn a_slot_keeps_its_place_while_amounts_change() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    let of = |h: &H, ids: &[&str]| -> Vec<String> {
        let mut all = items(h);
        all.retain(|id| ids.contains(&id.as_str()));
        all
    };
    grant(&mut h, &["branch"], 9);
    grant(&mut h, &["shaft"], 5);
    order(&mut h, 3);
    let all = ["branch", "shaft", "handle"];
    assert_eq!(of(&h, &all), ["branch", "shaft"]);
    grant(&mut h, &["shaft"], 50);
    assert_eq!(of(&h, &all), ["branch", "shaft"], "it stays");
    grant(&mut h, &["handle"], 7);
    assert_eq!(of(&h, &all), ["branch", "handle", "shaft"]);
    go(&mut h, &PageRef::Pantry);
    go(&mut h, &PageRef::Bank);
    assert_eq!(of(&h, &all), ["shaft", "branch", "handle"]);
    // A click is on the slot that is drawn there.
    press(&mut h, widget::SLOT, 0);
    let view = bank(&h);
    assert_eq!(view.picked.unwrap().holding, view.slots[0].holding);
}

/// A link to a thing in a long sorted pantry scrolls to where it lies.
#[test]
fn a_link_finds_its_slot_in_the_players_order() {
    let mut h = on(&PageRef::Pantry);
    h.show_debug("cheat_hoard");
    h.steps(2);
    order(&mut h, 2);
    let sim = shell(&h).session().sim.clone();
    let holds = game::pages::bank::holdings(&sim, true);
    let cols = bank(&h).cols;
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    for holding in holds.into_keys().step_by(97) {
        let words = Text::over(&ctx, &sim.content.text);
        let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
        game::pages::bank::show(ui, &sim, holding, cols, &words);
        h.steps(1);
        let view = bank(&h);
        assert!(view.slots.iter().any(|s| s.holding == holding));
    }
}

/// How many the shop's picker buys can be typed (ticket 0739), in what comes home: of what
/// comes in packs, whole packs and no more than that.
#[test]
fn how_many_to_buy_can_be_typed() {
    let mut h = on(&PageRef::Shop);
    let world = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim.world;
    world.coins = rules::units::Coins(50_000);
    h.steps(1);
    let offers = shop(&h).offers;
    let packed = |o: &game::pages::shop::OfferView| o.pack.is_some() && o.enabled;
    let at = offers.iter().position(packed).expect("a pack");
    let (x, y) = centre(&h, widget::OFFER, at);
    h.click(x, y);
    let picker = |h: &H| shop(h).pick.expect("the picker");
    let number = |h: &H| picker(h).number;
    let pack = number(&h).pack;
    assert!(pack > 1 && number(&h).now == pack);
    let field = hit::NUMBER as usize;
    let (x, y) = centre(&h, widget::MODAL, field);
    h.click(x, y);
    h.type_text(&(3 * pack + 1).to_string());
    assert_eq!(picker(&h).count, 3);
    h.keys("Enter");
    assert_eq!(number(&h).words, (3 * pack).to_string());
    // None can't be bought, nor more than the purse pays for.
    h.click(x, y);
    h.keys("Backspace");
    assert!(!picker(&h).buttons[usize::from(BUY)].enabled);
    h.type_text("99999999999");
    assert_eq!(
        (picker(&h).count, number(&h).now),
        (picker(&h).max, number(&h).most)
    );
    // A tag ends the typing, and nothing was bought by it.
    let (x, y) = centre(&h, widget::MODAL, 0);
    h.click(x, y);
    assert_eq!((picker(&h).count, number(&h).typing), (1, false));
    assert_eq!(coins(&h), 50_000);
}
