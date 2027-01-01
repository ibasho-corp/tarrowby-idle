//! Bundles by clicks (ticket 0719): what is worth less than a copper apiece is turned
//! into bundles, sold and broken up from the bank's sheet, with a question of how many
//! whose numbers follow the count. Which goods are cheap is the content's to say, so
//! the tests look for some.

use game::pages::bank::{BAND, Do, SlotMark, SlotView};
use game::pages::need::Want;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::modal::hit;
use game::skin::{space, widget};
use game::view::overlay::QuantityView;
use game::view::{ModalBody, PageView};
use rules::bank_cmd::{self, BankCmd};
use rules::cheat::CheatCmd;
use rules::content::Content;
use rules::state::{Pick, Rarity, StackKey};
use rules::trade::cheap;
use rules::{Command, Holding, ItemId, Ql, Sim, bundle};

use crate::bank::{bank, coins, go, on, order, press, shell};
use crate::{H, click_hit};

/// Quality 50, which most of the goods here are of.
const MIDDLING: Ql = Ql(500_000);

/// The buttons of the question of how many.
const LESS_10: usize = 0;
const LESS_1: usize = 1;
const MORE_1: usize = 2;
const QUANTITY_MAX: usize = 4;
const QUANTITY_OK: usize = 5;
const CLOSE: u32 = 6;

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn run(h: &mut H, command: &Command) {
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("nothing there"));
    let sim = &mut shell.session_mut().sim;
    sim.apply_to(command, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("refused: {e:?}"));
    h.steps(1);
}

/// Puts `count` of `kind` in the bank; says where they stack.
fn stock(h: &mut H, (item, rarity): (ItemId, Rarity), count: u64, ql: Ql) -> StackKey {
    let count = u32::try_from(count).unwrap_or_else(|e| panic!("{e:?}"));
    let put = CheatCmd::Stock {
        item,
        rarity,
        count,
        ql,
        best: ql,
    };
    run(h, &Command::Cheat(put));
    let mut stacks = sim(h).world.bank.stacks.keys();
    let key = stacks.find(|k| k.item == item && k.rarity == rarity);
    *key.unwrap_or_else(|| panic!("a stack"))
}

/// A thing that stacks, is sold, isn't there yet and is as `like` says.
fn some(h: &H, pantry: bool, like: impl Fn(&Content, ItemId) -> bool) -> ItemId {
    let sim = sim(h);
    let content = &sim.content;
    let mut all = content.items.iter().filter(|(id, def)| {
        let new = sim.world.bank.stacks.keys().all(|key| key.item != *id);
        def.stack && new && bank_cmd::sold(content, *id) && content.in_pantry(*id) == pantry
    });
    all.find(|(id, _)| like(content, *id))
        .unwrap_or_else(|| panic!("one"))
        .0
}

/// How many go in a bundle of `kind` at `ql`.
fn size(h: &H, kind: (ItemId, Rarity), ql: Ql) -> u64 {
    let mut own = sim(h).clone();
    let put = CheatCmd::Stock {
        item: kind.0,
        rarity: kind.1,
        count: 1,
        ql,
        best: ql,
    };
    let put = Command::Cheat(put);
    own.apply_to(&put, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut stacks = own.world.bank.stacks.keys();
    let key = stacks
        .find(|k| (k.item, k.rarity) == kind)
        .unwrap_or_else(|| panic!("nothing there"));
    bundle::offer(&own, Holding::Stack(*key))
        .unwrap_or_else(|| panic!("nothing there"))
        .size
}

/// The place and the slot of `key`, loose or in bundles.
fn slot(h: &H, key: StackKey, packed: bool) -> Option<(usize, SlotView)> {
    let mut slots = bank(h).slots.into_iter().enumerate();
    slots.find(|(_, s)| s.holding == Holding::Stack(key) && s.bundles.is_some() == packed)
}

/// Clicks the slot of `key`.
fn open(h: &mut H, key: StackKey, packed: bool) {
    let (at, _) = slot(h, key, packed).unwrap_or_else(|| panic!("its slot"));
    press(h, widget::SLOT, at);
}

/// The place of the picked slot's button that does `what`; the search box is 0.
fn place(h: &H, what: Do) -> usize {
    let does = bank(h)
        .picked
        .unwrap_or_else(|| panic!("a slot picked"))
        .does;
    1 + does
        .iter()
        .position(|&d| d == what)
        .unwrap_or_else(|| panic!("the button"))
}

fn click(h: &mut H, what: Do) {
    let at = place(h, what);
    press(h, widget::BUTTON, at);
}

/// Whether the picked slot's button for `what` can be pressed.
fn enabled(h: &H, what: Do) -> bool {
    let at = place(h, what) - 1;
    bank(h)
        .detail
        .unwrap_or_else(|| panic!("nothing there"))
        .buttons[at]
        .enabled
}

/// The question of how many that is open, and which of its buttons can be pressed.
fn question(h: &H) -> (QuantityView, Vec<bool>) {
    let modal = shell(h)
        .view()
        .modal
        .clone()
        .unwrap_or_else(|| panic!("a question"));
    let on = modal.buttons.iter().map(|b| b.enabled).collect();
    match modal.body {
        ModalBody::Quantity(view) => (view, on),
        other => panic!("{other:?}"),
    }
}

/// The question's numbers: the values of its facts, a price in copper.
fn numbers(h: &H) -> Vec<u64> {
    let facts = question(h).0.facts;
    let number = |f: &game::pages::bank::Fact| {
        let digits: String = f.value.chars().filter(char::is_ascii_digit).collect();
        f.coins
            .unwrap_or_else(|| digits.parse().unwrap_or_else(|e| panic!("{e:?}")))
    };
    facts.iter().map(number).collect()
}

/// The question's buttons are inside its box: as far from its right edge as from its
/// left one, and no closer than the room that is about all in it.
fn inside(h: &H) {
    let hits = h.game().buffer().hits();
    let of = |item: u32| {
        let mut all = hits.iter().rev();
        all.find(|hit| (hit.widget, hit.item) == (widget::MODAL, item))
            .unwrap_or_else(|| panic!("no button {item}"))
            .rect
    };
    // The close mark is 26 from the edge.
    let mark = of(hit::CLOSE);
    let edge = mark.x + mark.w + 26 - space::PAD;
    let last = of(CLOSE);
    assert!(last.x + last.w <= edge, "{last:?} past {edge}");
}

/// The bundles of `key`, and its loose units.
fn held(h: &H, key: StackKey) -> (u64, u64) {
    let bank = &sim(h).world.bank;
    (bank.bundled(key).0, bank.count(key))
}

#[test]
fn bundles_are_made_sold_and_broken_up_by_clicks() {
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    // Of a few to a bundle, so its numbers are written out in whole.
    let item = some(&h, false, |c, id| cheap(c, common(id), MIDDLING));
    let size = size(&h, common(item), MIDDLING);
    assert!(size > 1);

    // One too few: it says how many are lacking, and the button is spent.
    let key = stock(&mut h, common(item), size - 1, MIDDLING);
    open(&mut h, key, false);
    assert!(!enabled(&h, Do::Bundle));
    let label = |h: &H| bank(h).detail.unwrap().buttons[0].label.clone();
    assert!(label(&h).contains(&format!("({} of {size})", size - 1)));
    let kept = bank(&h).detail.unwrap().kept.expect("why not");
    assert!(kept.starts_with("1 more"), "{kept}");
    click(&mut h, Do::Bundle);
    assert!(shell(&h).view().modal.is_none());

    // Four bundles and one left over.
    stock(&mut h, common(item), 3 * size + 2, MIDDLING);
    assert!(enabled(&h, Do::Bundle) && label(&h).contains(&format!("({size})")));
    let does = bank(&h).picked.unwrap().does;
    assert!(!does.contains(&Do::SellOne) && !does.contains(&Do::SellAll));
    let used = bank(&h).used;
    let paid = coins(&h);
    click(&mut h, Do::Bundle);
    let offer = bundle::offer(sim(&h), Holding::Stack(key)).unwrap();
    let pays = |n: u64| offer.pays(sim(&h), n).0;
    let (one, all) = (pays(1), pays(4));
    assert!(one >= 1 && all >= 4 * one);
    // All of them at first, and no more than that.
    inside(&h);
    let (view, on) = question(&h);
    assert_eq!((view.count, view.max), (4, 4));
    assert_eq!(numbers(&h), [size, 4 * size, 1, all]);
    assert_eq!(on[..=QUANTITY_OK], [true, true, false, false, false, true]);
    // One at least.
    press(&mut h, widget::MODAL, LESS_10);
    let (view, on) = question(&h);
    assert_eq!(view.count, 1);
    assert_eq!(numbers(&h), [size, size, 3 * size + 1, one]);
    assert_eq!(on[..=QUANTITY_OK], [false, false, true, true, true, true]);
    // Closed, it has made nothing.
    press(&mut h, widget::MODAL, hit::CLOSE as usize);
    assert_eq!(held(&h, key), (0, 4 * size + 1));
    click(&mut h, Do::Bundle);
    press(&mut h, widget::MODAL, LESS_1);
    press(&mut h, widget::MODAL, QUANTITY_MAX);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (4, 1));
    assert_eq!((coins(&h), bank(&h).used), (paid, used), "no sale, no slot");

    // One is sold with a click, two of the others by their number.
    open(&mut h, key, true);
    click(&mut h, Do::SellOne);
    assert_eq!((held(&h, key), coins(&h)), ((3, 1), paid + one));
    click(&mut h, Do::SellSome);
    assert_eq!(question(&h).0.count, 1);
    assert_eq!(numbers(&h), [size, 2, one]);
    inside(&h);
    press(&mut h, widget::MODAL, MORE_1);
    let two = bundle::sale(sim(&h), key, 2).pays.0;
    assert_eq!(numbers(&h), [2 * size, 1, two]);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!((held(&h, key), coins(&h)), ((1, 1), paid + one + two));

    // The last one breaks up unasked, and its slot goes.
    assert!(!enabled(&h, Do::SellSome));
    click(&mut h, Do::BreakUp);
    assert!(shell(&h).view().modal.is_none());
    assert_eq!(held(&h, key), (0, size + 1));
    assert!(slot(&h, key, true).is_none());

    // Of more it asks how many; then all are sold at once.
    stock(&mut h, common(item), 2 * size, MIDDLING);
    let make = |what, count| Command::Bank(BankCmd::Bundle { what, count });
    run(&mut h, &make(Holding::Stack(key), 3));
    open(&mut h, key, true);
    click(&mut h, Do::BreakUp);
    assert_eq!(question(&h).0.count, 3);
    assert_eq!(numbers(&h), [3 * size, 0]);
    inside(&h);
    press(&mut h, widget::MODAL, LESS_1);
    press(&mut h, widget::MODAL, LESS_1);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (2, size + 1));
    let (before, two) = (coins(&h), bundle::sale(sim(&h), key, u64::MAX).pays.0);
    click(&mut h, Do::SellAll);
    assert_eq!((held(&h, key), coins(&h)), ((0, size + 1), before + two));
}

#[test]
fn what_is_locked_is_not_bundled_and_a_rare_bundle_asks_before_its_sale() {
    let mut h = on(&PageRef::Bank);
    let rare = |id| (id, Rarity::Rare);
    let item = some(&h, false, |c, id| cheap(c, rare(id), MIDDLING));
    let size = size(&h, rare(item), MIDDLING);
    let key = stock(&mut h, rare(item), 3 * size, MIDDLING);
    open(&mut h, key, false);
    assert!(enabled(&h, Do::Bundle));
    click(&mut h, Do::Lock);
    assert!(!enabled(&h, Do::Bundle));
    click(&mut h, Do::Bundle);
    assert!(shell(&h).view().modal.is_none());
    click(&mut h, Do::Lock);
    // One stays loose, so the lock has something to lie on.
    click(&mut h, Do::Bundle);
    press(&mut h, widget::MODAL, LESS_1);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (2, size));
    click(&mut h, Do::Lock);
    open(&mut h, key, true);
    assert!(slot(&h, key, true).unwrap().1.has(SlotMark::Locked));
    assert!(!enabled(&h, Do::SellOne) && !enabled(&h, Do::SellAll));
    assert!(enabled(&h, Do::BreakUp), "breaking up loses nothing");
    open(&mut h, key, false);
    click(&mut h, Do::Lock);

    // Its sale can't be undone: it asks, with what it pays.
    open(&mut h, key, true);
    let (before, one) = (coins(&h), bundle::sale(sim(&h), key, 1).pays.0);
    let mut answer = |yes: bool| {
        click(&mut h, Do::SellOne);
        let modal = shell(&h).view().modal.clone().expect("it asks");
        assert_eq!(modal.title, "Sell one bundle?");
        let ModalBody::Confirm(asked) = modal.body else {
            panic!("no question");
        };
        assert_eq!(asked.copper, Some(one));
        press(&mut h, widget::MODAL, usize::from(!yes));
        (held(&h, key), coins(&h))
    };
    assert_eq!(answer(false), ((2, size), before));
    assert_eq!(answer(true), ((1, size), before + one));
}

#[test]
fn a_mixed_stack_sells_its_dear_ones_and_says_what_stayed() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let (poor, fine) = (Ql(50_000), Ql(980_000));
    let item = some(&h, false, |c, id| {
        cheap(c, common(id), poor) && !cheap(c, common(id), fine)
    });
    stock(&mut h, common(item), 7, poor);
    let key = stock(&mut h, common(item), 5, fine);
    open(&mut h, key, false);
    let does = bank(&h).picked.unwrap().does;
    for what in [Do::SellOne, Do::SellAll, Do::Bundle] {
        assert!(does.contains(&what), "{what:?} of {does:?}");
    }
    let paid = coins(&h);
    click(&mut h, Do::SellAll);
    assert_eq!(held(&h, key), (0, 7));
    assert!(coins(&h) > paid);
    let toasts = &shell(&h).view().toasts;
    let words = "7 not sold. The rest sells only in bundles.";
    assert!(toasts.iter().any(|t| t.text == words), "{toasts:?}");
}

/// Picks the band of `ql` in the sheet that is open.
fn pick_band(h: &mut H, ql: Ql) {
    let band = u32::try_from(ql.band().index()).unwrap_or_else(|e| panic!("{e:?}"));
    click_hit(h, widget::BUTTON, BAND + band);
}

/// The label of the picked slot's button for `what`.
fn label(h: &H, what: Do) -> String {
    let at = place(h, what) - 1;
    let detail = bank(h).detail.unwrap_or_else(|| panic!("a sheet"));
    detail.buttons[at].label.clone()
}

#[test]
fn a_band_picked_is_bundled_alone() {
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let (poor, better) = (Ql(250_000), MIDDLING);
    let item = some(&h, false, |c, id| {
        cheap(c, common(id), poor) && cheap(c, common(id), better)
    });
    let kind = common(item);
    let (large, small) = (size(&h, kind, poor), size(&h, kind, better));
    assert!(large > small, "{large} {small}");
    stock(&mut h, kind, 3 * large, poor);
    let key = stock(&mut h, kind, 4 * small + 1, better);
    open(&mut h, key, false);
    // Of the whole stack the poorest units settle the size.
    let label_of = |n: u64| format!("Turn into bundle ({n})");
    assert_eq!(label(&h, Do::Bundle), label_of(large));

    pick_band(&mut h, better);
    assert_eq!(label(&h, Do::Bundle), label_of(small));
    let alone = {
        let mut own = sim(&h).clone();
        let stack = own.world.bank.stacks.get_mut(&key).unwrap();
        stack.take_lots(3 * large, Pick::Only(poor.band()));
        bundle::offer(&own, Holding::Stack(key))
            .unwrap()
            .pays(&own, 4)
            .0
    };
    click(&mut h, Do::Bundle);
    let (asked, _) = question(&h);
    assert_eq!((asked.count, asked.max), (4, 4));
    assert_eq!(numbers(&h), [small, 4 * small, 1, alone]);
    press(&mut h, widget::MODAL, LESS_1);
    assert_eq!(numbers(&h)[..3], [small, 3 * small, small + 1]);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(sim(&h).world.bank.bundled(key), (3, 3 * small));
    let left = &sim(&h).world.bank.stacks[&key];
    let in_band = |ql: Ql| left.count_of(Pick::Only(ql.band()));
    assert_eq!((in_band(poor), in_band(better)), (3 * large, small + 1));
}

#[test]
fn a_band_of_a_mixed_stack_has_its_own_buttons() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let (poor, fine) = (Ql(50_000), Ql(980_000));
    let item = some(&h, false, |c, id| {
        cheap(c, common(id), poor) && !cheap(c, common(id), fine)
    });
    let each = size(&h, common(item), poor);
    stock(&mut h, common(item), 2 * each, poor);
    let key = stock(&mut h, common(item), 5, fine);
    open(&mut h, key, false);

    pick_band(&mut h, fine);
    let does = bank(&h).picked.unwrap().does;
    assert!(!does.contains(&Do::Bundle), "all of it sells: {does:?}");
    pick_band(&mut h, poor);
    let does = bank(&h).picked.unwrap().does;
    assert!(!does.contains(&Do::SellAll), "none of it sells: {does:?}");
    click(&mut h, Do::Bundle);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(sim(&h).world.bank.bundled(key), (2, 2 * each));
    // All that is left sells one by one, and nothing is said to have stayed.
    open(&mut h, key, false);
    click(&mut h, Do::SellAll);
    assert_eq!(held(&h, key), (2, 0));
    let toasts = &shell(&h).view().toasts;
    assert!(!toasts.iter().any(|t| t.text.contains("not sold")));
}

#[test]
fn a_material_in_bundles_leads_to_them() {
    let mut h = on(&PageRef::Page("carpentry".to_owned()));
    let item = sim(&h).content.items.find("log_birch").unwrap().0;
    h.screen_mut::<Shell>()
        .unwrap()
        .session_mut()
        .sim
        .world
        .bank
        .stacks
        .clear();
    let common = (item, Rarity::Common);
    let size = size(&h, common, MIDDLING);
    let key = stock(&mut h, common, 2 * size, MIDDLING);
    let what = Holding::Stack(key);
    run(&mut h, &Command::Bank(BankCmd::Bundle { what, count: 2 }));
    h.steps(1);
    let PageView::Workbench(bench) = &shell(&h).view().page else {
        panic!("no recipes");
    };
    let inputs = &bench.detail.as_ref().expect("a recipe").inputs;
    let said = |words: &str| inputs.iter().any(|line| line.held_text == words);
    assert!(said("Missing · in a bundle"), "{inputs:?}");
    // The first recipe takes any log: what is said beside Start names the one there.
    let stop = bench.detail.as_ref().and_then(|d| d.locked.clone());
    assert_eq!(stop.as_deref(), Some("In a bundle: birch log"));
    click_hit(&mut h, widget::NEED, Want::Bundle(key).hit());
    assert_eq!(shell(&h).view().header.page, "bank");
    let picked = bank(&h).picked.expect("the bundles");
    assert_eq!((picked.holding, picked.bundles), (what, Some(2)));
    click(&mut h, Do::BreakUp);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (0, 2 * size));
}

#[test]
fn bundles_break_up_in_a_full_bank_and_the_pantry_has_its_own() {
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let item = some(&h, false, |c, id| cheap(c, common(id), MIDDLING));
    let each = size(&h, common(item), MIDDLING);
    let key = stock(&mut h, common(item), 2 * each, MIDDLING);
    let what = Holding::Stack(key);
    run(&mut h, &Command::Bank(BankCmd::Bundle { what, count: 2 }));
    // None is loose, and no slot is free.
    let used = bank(&h).used.unwrap().0;
    let shell_ = h.screen_mut::<Shell>().unwrap();
    let sim_ = &mut shell_.session_mut().sim;
    let more = sim_.world.bank.free(&sim_.content);
    sim_.world.bank.slots -= more;
    h.steps(1);
    assert_eq!(bank(&h).used, Some((used, used)));
    open(&mut h, key, true);
    click(&mut h, Do::BreakUp);
    press(&mut h, widget::MODAL, LESS_1);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (1, each));
    assert_eq!(bank(&h).used, Some((used, used)));

    // Food in bundles stays in the pantry, and isn't eaten from them.
    let food = some(&h, true, |c, id| {
        c.items.get(id).food.is_some() && cheap(c, common(id), MIDDLING)
    });
    let each = size(&h, common(food), MIDDLING);
    let key = stock(&mut h, common(food), 2 * each, MIDDLING);
    go(&mut h, &PageRef::Pantry);
    open(&mut h, key, false);
    click(&mut h, Do::Bundle);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert!(slot(&h, key, false).is_none());
    open(&mut h, key, true);
    assert!(!bank(&h).picked.unwrap().does.contains(&Do::Eat));
    let paid = coins(&h);
    click(&mut h, Do::SellAll);
    assert!(coins(&h) > paid && slot(&h, key, true).is_none());
}

#[test]
fn bundles_are_sorted_found_and_counted_in_the_total() {
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let item = some(&h, false, |c, id| cheap(c, common(id), MIDDLING));
    let each = size(&h, common(item), MIDDLING);
    let bare = bank(&h).worth;
    let key = stock(&mut h, common(item), 40 * each + 1, MIDDLING);
    let loose = bank(&h).worth;
    assert!(loose > bare);
    let what = Holding::Stack(key);
    run(&mut h, &Command::Bank(BankCmd::Bundle { what, count: 40 }));
    let pays = bundle::sale(sim(&h), key, 40).pays.0;
    let total = bank(&h).worth;
    assert!(total >= bare + pays && total <= bare + pays + 1, "{total}");
    // By amount and by value they come before the one left over.
    for row in [3, 4] {
        order(&mut h, row);
        let at = |packed| slot(&h, key, packed).unwrap().0;
        assert!(at(true) < at(false), "row {row}");
    }
    // The search finds both.
    press(&mut h, widget::BUTTON, 0);
    let id = &sim(&h).content.items.get(item).id;
    let name = sim(&h).content.text[&format!("item.{id}")].clone();
    h.type_text(&name);
    h.steps(1);
    assert!(slot(&h, key, true).is_some() && slot(&h, key, false).is_some());
    open(&mut h, key, true);
    click(&mut h, Do::SellAll);
    assert_eq!(bank(&h).worth, total - pays);
}

/// The number of the question that is open: what its field shows, and what is counted.
fn typed(h: &H) -> (String, u32) {
    let view = question(h).0;
    (view.number.words, view.count)
}

/// The number in the question is a field (ticket 0739): what is typed takes the place of
/// what was there, stays within none and all, and nothing is made by it.
#[test]
fn how_many_bundles_can_be_typed() {
    let mut h = on(&PageRef::Bank);
    let common = |id| (id, Rarity::Common);
    let item = some(&h, false, |c, id| cheap(c, common(id), MIDDLING));
    let size = size(&h, common(item), MIDDLING);
    let key = stock(&mut h, common(item), 91 * size + 1, MIDDLING);
    open(&mut h, key, false);
    click(&mut h, Do::Bundle);
    let shown = |words: &str, count| (words.to_owned(), count);
    assert_eq!(typed(&h), shown("91", 91));
    // Not before a click on it.
    h.type_text("5");
    assert_eq!(typed(&h), shown("91", 91));
    let field = hit::NUMBER as usize;
    press(&mut h, widget::MODAL, field);
    let number = question(&h).0.number;
    assert!(number.typing && number.all);
    assert_eq!(shell(&h).view().hint, h.ctx().text("hint.amount"));
    h.type_text("3");
    assert_eq!(typed(&h), shown("3", 3), "all of the old one goes");
    assert_eq!(numbers(&h)[1], 3 * size, "the numbers follow");
    h.type_text("7-x e");
    assert_eq!(typed(&h), shown("37", 37), "digits alone");
    inside(&h);
    h.type_text("99999999999999999999");
    assert_eq!(typed(&h), shown("91", 91), "no more than there are");
    // Empty is none, and none can't be made.
    h.keys("Backspace Backspace Backspace");
    assert_eq!(typed(&h), shown("", 0));
    assert!(!question(&h).1[QUANTITY_OK]);
    // A click on the dimmed button ends the typing with the old number, and makes none.
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(typed(&h), shown("91", 91));
    assert_eq!(held(&h, key), (0, 91 * size + 1));
    press(&mut h, widget::MODAL, field);
    h.type_text("0");
    assert_eq!(typed(&h), shown("0", 0));
    assert!(!question(&h).1[QUANTITY_OK]);
    // Enter ends it: the window stays, and nothing is made.
    h.type_text("12");
    h.keys("Enter");
    assert_eq!(typed(&h), shown("12", 12));
    assert!(!question(&h).0.number.typing);
    h.keys("Enter");
    h.type_text("4");
    assert_eq!(typed(&h), shown("12", 12));
    assert_eq!(held(&h, key), (0, 91 * size + 1));
    // The buttons go on from there, also in the middle of typing.
    press(&mut h, widget::MODAL, MORE_1);
    assert_eq!(typed(&h), shown("13", 13));
    press(&mut h, widget::MODAL, field);
    h.type_text("0");
    press(&mut h, widget::MODAL, MORE_1);
    assert_eq!(typed(&h), shown("1", 1));
    press(&mut h, widget::MODAL, field);
    h.type_text("20");
    // Escape takes it back, and closes nothing.
    h.keys("Escape");
    assert_eq!(typed(&h), shown("1", 1));
    // A click beside it ends it too; then Make makes that many.
    press(&mut h, widget::MODAL, field);
    h.type_text("20");
    click_hit(&mut h, widget::MODAL, hit::BOX);
    assert!(!question(&h).0.number.typing);
    assert_eq!(held(&h, key).0, 0);
    press(&mut h, widget::MODAL, QUANTITY_OK);
    assert_eq!(held(&h, key), (20, 71 * size + 1));
}
