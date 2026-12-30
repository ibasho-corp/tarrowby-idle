//! Many slots of the bank chosen by clicks and sold or bundled together (ticket 0735).

use game::pages::bank::{SlotMark, SlotView};
use game::pages::bank_select::{ALL, BUNDLE, CLEAR, CUT, SELECT, SELL, STEP, SelectView};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use rules::bank_cmd::BankCmd;
use rules::state::{Instance, Rarity, StackKey};
use rules::{Command, Holding, ItemId, Ql, Sim};

use crate::bank::{bank, coins, go, shell};
use crate::{H, click_hit};

fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn sim_mut(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    let shell = shell.unwrap_or_else(|| panic!("no shell"));
    &mut shell.session_mut().sim
}

/// A sword sells by itself at any quality used here; a shaft only in bundles.
fn item(h: &H, dear: bool) -> ItemId {
    let content = &sim(h).content;
    let cheap = |id, at| rules::trade::cheap(content, (id, Rarity::Common), ql(at));
    let mut all = content.items.iter();
    let one = all.find(|(id, def)| {
        let fits = if dear {
            !def.stack && def.tool.is_some() && !cheap(*id, 10)
        } else {
            def.stack && !content.in_pantry(*id) && cheap(*id, 90)
        };
        fits && def.value > rules::units::Worth(0)
    });
    one.unwrap_or_else(|| panic!("no such item")).0
}

/// The bank with 5 tools of quality 10 and 7 of 50, and 5,000 of a material; selecting.
fn selecting() -> (H, StackKey, StackKey) {
    let mut h = crate::in_the_world();
    let (tool, stuff) = (item(&h, true), item(&h, false));
    let world = &mut sim_mut(&mut h).world;
    world.bank.instances.clear();
    world.bank.stacks.clear();
    world.equipped.clear();
    for (n, at) in [(5, 10), (7, 50)] {
        world.bank.instances.add(&Instance::new(tool, ql(at)), n);
    }
    let stuff = world.bank.put(stuff, Rarity::Common, 5000, ql(50));
    go(&mut h, &PageRef::Bank);
    h.steps(1);
    press(&mut h, SELECT);
    (h, StackKey::common(tool), stuff)
}

fn press(h: &mut H, button: u32) {
    click_hit(h, widget::BUTTON, button);
    h.steps(2);
}

fn select(h: &H) -> SelectView {
    let select = bank(h).select;
    select.unwrap_or_else(|| panic!("not selecting"))
}

fn slot(h: &H, holding: Holding) -> (u32, SlotView) {
    let mut all = (0..).zip(bank(h).slots);
    let slot = all.find(|(_, slot)| slot.sells() == holding);
    slot.unwrap_or_else(|| panic!("{holding:?} isn't shown"))
}

fn tick(h: &mut H, holding: Holding) {
    let at = slot(h, holding).0;
    click_hit(h, widget::SLOT, at);
    h.steps(2);
}

fn units(h: &H) -> u64 {
    select(h).chosen.iter().map(|one| one.count).sum()
}

#[test]
fn a_click_ticks_a_tray_and_done_leaves() {
    let (mut h, tool, _) = selecting();
    let tray = Holding::Stack(tool);
    assert!(slot(&h, tray).1.has(SlotMark::Open));
    assert!(!select(&h).does[0].enabled, "nothing to sell yet");
    tick(&mut h, tray);
    assert!(slot(&h, tray).1.has(SlotMark::Ticked));
    assert!(bank(&h).detail.is_none(), "it isn't told of");
    tick(&mut h, tray);
    assert!(
        slot(&h, tray).1.has(SlotMark::Open),
        "a second click lets go"
    );
    press(&mut h, ALL);
    assert!(units(&h) > 5000);
    press(&mut h, CLEAR);
    assert_eq!(units(&h), 0);
    press(&mut h, SELECT);
    assert!(bank(&h).select.is_none());
}

#[test]
fn poor_copies_of_a_tray_are_picked_in_two_clicks_and_sold_after_one_question() {
    let (mut h, tool, stuff) = selecting();
    // Below 30, then all that is shown.
    press(&mut h, CUT + 1);
    assert_eq!(slot(&h, Holding::Stack(tool)).1.count, "5");
    press(&mut h, ALL);
    assert_eq!(units(&h), 5);
    let pays = select(&h).facts.iter().find_map(|fact| fact.coins);
    let had = coins(&h);
    press(&mut h, SELL);
    assert_eq!(coins(&h), had, "nothing goes without the answer");
    click_hit(&mut h, widget::MODAL, 1);
    h.steps(3);
    assert_eq!((coins(&h), units(&h)), (had, 5), "kept");
    press(&mut h, SELL);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    assert_eq!(Some(coins(&h) - had), pays);
    let left = sim(&h).world.bank.instances.of_with(tool.item);
    assert_eq!(left.map(|(.., n)| n).sum::<u64>(), 7);
    assert_eq!(sim(&h).world.bank.count(stuff), 5000);
    // Up to the mark at 60 the others are poor, too.
    for _ in 0..3 {
        press(&mut h, STEP + 3);
    }
    assert!(
        bank(&h)
            .slots
            .iter()
            .any(|slot| slot.id().holding == Holding::Stack(stuff))
    );
}

#[test]
fn what_sells_only_in_bundles_is_left_by_a_sale_and_turned_into_them() {
    let (mut h, _, stuff) = selecting();
    tick(&mut h, Holding::Stack(stuff));
    let does = select(&h).does;
    assert!(!does[0].enabled && does[1].enabled);
    assert_eq!(select(&h).left.len(), 1, "it says how many");
    press(&mut h, BUNDLE);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    assert!(sim(&h).world.bank.bundled(stuff).0 > 0);
}

#[test]
fn what_is_locked_is_never_ticked_and_let_go_of_once_it_is() {
    let (mut h, _, stuff) = selecting();
    let what = Holding::Stack(stuff);
    tick(&mut h, what);
    let lock = |h: &mut H, on| {
        let done =
            shuyi::core::TurnRules::apply(sim_mut(h), &Command::Bank(BankCmd::Lock { what, on }));
        assert!(done.is_ok());
        h.steps(2);
    };
    lock(&mut h, true);
    assert_eq!((units(&h), select(&h).left.len()), (0, 1));
    tick(&mut h, what);
    press(&mut h, ALL);
    assert!(select(&h).chosen.iter().all(|one| one.what != what));
    lock(&mut h, false);
    assert!(
        slot(&h, what).1.has(SlotMark::Open),
        "it isn't ticked by itself"
    );
}

#[test]
fn the_choice_goes_when_the_player_leaves_the_bank() {
    let (mut h, tool, _) = selecting();
    tick(&mut h, Holding::Stack(tool));
    go(&mut h, &PageRef::Pantry);
    go(&mut h, &PageRef::Bank);
    h.steps(1);
    assert!(bank(&h).select.is_none());
}

/// The book on the sheet of a thing (ticket 0731) goes with that sheet: while selecting,
/// the choice's sheet lies there, and each button of it takes its own click.
#[test]
fn the_choices_sheet_has_no_book_and_all_its_buttons_are_its_own() {
    let (mut h, tool, _) = selecting();
    let books = |h: &H| {
        let hits = h.game().buffer().hits();
        hits.iter()
            .filter(|hit| hit.widget == widget::ALMANAC)
            .count()
    };
    let bare = books(&h);
    press(&mut h, SELECT);
    tick(&mut h, Holding::Stack(tool));
    assert!(bank(&h).detail.is_some());
    assert_eq!(books(&h), bare + 1, "the book of the thing told of");
    press(&mut h, SELECT);
    tick(&mut h, Holding::Stack(tool));
    assert!(select(&h).does[0].enabled);
    assert_eq!(books(&h), bare);
    for button in [ALL, CLEAR, CUT + 1, STEP, SELL, BUNDLE] {
        let (x, y) =
            crate::hit_px(&h, widget::BUTTON, button).unwrap_or_else(|| panic!("{button}"));
        let hits = h.game().buffer().hits();
        let top = hits.iter().rev().find(|hit| hit.rect.contains(x, y));
        assert!(top.is_some_and(|hit| (hit.widget, hit.item) == (widget::BUTTON, button)));
    }
}
