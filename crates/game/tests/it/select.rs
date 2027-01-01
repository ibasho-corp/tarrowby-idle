//! Many slots of the bank chosen by clicks and sold or bundled together (ticket 0735).

use std::collections::BTreeSet;

use game::pages::bank::{SlotMark, SlotView};
use game::pages::bank_select::{
    ALL, BUNDLE, CLEAR, FROM, NUMBER, QUALITY, RARITY, SELECT, SELL, STEP, SelectView, USE,
};
use game::session::Session;
use game::session::saves;
use game::session::system::Mail;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::overlay::{ConfirmView, ModalBody};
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

/// Opens the menu of the filter `button` and clicks its `row`.
fn show(h: &mut H, button: u32, row: u32) {
    press(h, button);
    click_hit(h, widget::MODAL, row);
    h.steps(2);
    // Only where several can be ticked it stays, till its button is clicked again.
    let open = select(h).menu.is_some();
    assert_eq!(open, button == FROM);
    if open {
        press(h, button);
        assert!(select(h).menu.is_none());
    }
}

/// The names in the menu of the filter `button`, which is shut again by a click elsewhere.
fn rows(h: &mut H, button: u32) -> Vec<String> {
    press(h, button);
    let menu = select(h).menu.unwrap_or_else(|| panic!("no menu"));
    assert_eq!(menu.under, button);
    // The longest menu lies over all below its button, so the click is on one above it;
    // it does nothing but shut the menu.
    let chosen = units(h);
    press(h, ALL);
    assert!(select(h).menu.is_none() && shell(h).view().modal.is_none());
    assert_eq!(units(h), chosen);
    menu.rows.into_iter().map(|row| row.label).collect()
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

/// The question that is open.
fn asked(h: &H) -> ConfirmView {
    match shell(h).view().modal.as_ref().map(|modal| &modal.body) {
        Some(ModalBody::Confirm(ask)) => ask.clone(),
        other => panic!("no question: {other:?}"),
    }
}

/// What its lines say.
fn labels(ask: &ConfirmView) -> Vec<&str> {
    ask.facts.iter().map(|fact| fact.label.as_str()).collect()
}

fn units(h: &H) -> u64 {
    select(h).chosen.iter().map(|one| one.count).sum()
}

#[test]
fn a_click_ticks_a_tray_and_done_leaves() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, tool, stuff) = selecting();
    // Below 30, then all that is shown.
    show(&mut h, QUALITY, 1);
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, _, stuff) = selecting();
    tick(&mut h, Holding::Stack(stuff));
    let does = select(&h).does;
    assert!(!does[0].enabled && does[1].enabled);
    assert!(!select(&h).left.is_empty(), "it says how many");
    let why = h.ctx().text("bank.select.why_loose").to_owned();
    assert_eq!(select(&h).why, Some(why));
    press(&mut h, SELL);
    assert!(shell(&h).view().modal.is_none(), "nothing to ask");
    press(&mut h, BUNDLE);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    let (bundles, packed) = sim(&h).world.bank.bundled(stuff);
    assert!(bundles > 0);
    // They are chosen: Sell is the next click.
    let next = select(&h);
    assert!(next.does[0].enabled && next.why.is_none(), "{next:?}");
    let had = coins(&h);
    press(&mut h, SELL);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    assert!(coins(&h) > had);
    let bank = &sim(&h).world.bank;
    assert_eq!(
        (bank.bundled(stuff).0, bank.count(stuff)),
        (0, 5_000 - packed)
    );
}

/// A sale of both kinds takes what sells one by one, and its question says how many wait for
/// bundles.
#[test]
fn the_question_says_how_many_need_bundling_first() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, tool, stuff) = selecting();
    tick(&mut h, Holding::Stack(tool));
    tick(&mut h, Holding::Stack(stuff));
    let sheet = select(&h);
    assert!(sheet.does[0].enabled && sheet.why.is_none());
    let tools = sim(&h).world.bank.instances.of_with(tool.item);
    let had = tools.map(|(.., n)| n).sum::<u64>();
    let offer = rules::bundle::offer(sim(&h), Holding::Stack(stuff)).unwrap();
    let fills = offer.most() * offer.size;
    let count = game::fmt::Fmt::of(h.ctx()).count(i64::try_from(fills).unwrap());
    let words = h.ctx().text("bank.select.ask_loose").to_owned();
    press(&mut h, SELL);
    let ask = asked(&h);
    assert!(ask.question.contains(&words), "{ask:?}: {words}");
    assert_eq!(
        labels(&ask),
        ["Items", "Sells For", "Only in Bundles"],
        "nothing is rare: no line for it"
    );
    assert_eq!(ask.facts[1].coins, sheet.facts.iter().find_map(|f| f.coins));
    assert_eq!(ask.facts[2].value, count);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    let bank = &sim(&h).world.bank;
    assert_eq!((bank.count(stuff), bank.bundles.len()), (5_000, 0));
    let tools = bank.instances.of_with(tool.item);
    let there = tools.map(|(.., n)| n).sum::<u64>();
    assert!(there < had, "those not in use went");
    assert_eq!(ask.facts[0].value, (had - there).to_string());
}

/// The question before bundles are made has the same lines, and one for what is rare.
#[test]
fn the_question_before_bundles_says_what_they_come_to() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, ..) = selecting();
    // Cheap enough that even the rare ones go in bundles.
    let content = sim(&h).content.clone();
    let cheap = |id| rules::trade::cheap(&content, (id, Rarity::Rare), ql(20));
    let mut all = content.items.iter();
    let item = all.find(|(id, def)| def.stack && !content.in_pantry(*id) && cheap(*id));
    let item = item.unwrap_or_else(|| panic!("no such item")).0;
    let bank = &mut sim_mut(&mut h).world.bank;
    bank.stacks.clear();
    let [stuff, rare] =
        [Rarity::Common, Rarity::Rare].map(|rarity| bank.put(item, rarity, 5_000, ql(20)));
    h.steps(2);
    for key in [stuff, rare] {
        tick(&mut h, Holding::Stack(key));
    }
    press(&mut h, BUNDLE);
    let ask = asked(&h);
    let said = labels(&ask);
    assert_eq!(said[..4], ["Bundles", "Items", "Rare", "Bundles Sell For"]);
    let had = coins(&h);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    let bank = &sim(&h).world.bank;
    let (common, fine) = (bank.bundled(stuff), bank.bundled(rare));
    let fmt = game::fmt::Fmt::of(h.ctx());
    let many = |n: u64| fmt.count(i64::try_from(n).unwrap());
    assert_eq!(ask.facts[0].value, many(common.0 + fine.0));
    assert_eq!(ask.facts[1].value, many(common.1 + fine.1));
    assert_eq!(ask.facts[2].value, many(fine.1));
    let stay = 10_000 - common.1 - fine.1;
    let last = ask
        .facts
        .get(4)
        .map(|f| (f.label.as_str(), f.value.clone()));
    assert_eq!(last, (stay > 0).then(|| ("Not Bundled", many(stay))));
    assert_eq!(coins(&h), had, "bundles are not sold yet");
}

#[test]
fn what_is_worth_nothing_is_only_told_of() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, tool, _) = selecting();
    let content = sim(&h).content.clone();
    let mut all = content.items.iter();
    let crude = all
        .find(|(_, def)| !def.stack && def.tool.is_some() && def.value == rules::units::Worth(0));
    let crude = crude.unwrap_or_else(|| panic!("no crude tool")).0;
    let world = &mut sim_mut(&mut h).world;
    world.bank.instances.add(&Instance::new(crude, ql(20)), 4);
    h.steps(2);
    let what = Holding::Stack(StackKey::common(crude));
    tick(&mut h, what);
    let only = select(&h);
    let ticked = units(&h);
    assert!(ticked > 0);
    let worthless = h.ctx().text("bank.select.worthless").to_owned();
    assert!(!only.does[0].enabled && !only.does[1].enabled);
    assert_eq!(only.left.len(), 1);
    assert_eq!(
        (&only.left[0].label, &only.left[0].value),
        (&worthless, &ticked.to_string())
    );
    press(&mut h, SELL);
    assert!(shell(&h).view().modal.is_none(), "nothing to ask");
    // With what sells, the question names only that.
    tick(&mut h, Holding::Stack(tool));
    let had = coins(&h);
    press(&mut h, SELL);
    assert!(shell(&h).view().modal.is_some());
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    assert!(coins(&h) > had);
    let left = sim(&h).world.bank.instances.of_with(crude);
    assert_eq!(left.map(|(.., n)| n).sum::<u64>(), 4);
}

/// So many qualities of eight tools that their sale takes a frame each; it was agreed to,
/// and the first may be gone.
fn a_large_sale() -> (H, Vec<ItemId>) {
    let mut h = crate::in_the_world();
    let content = sim(&h).content.clone();
    let cheap = |id| rules::trade::cheap(&content, (id, Rarity::Common), ql(10));
    let dear = content.items.iter().filter(|(id, def)| {
        !def.stack && def.tool.is_some() && !cheap(*id) && def.value > rules::units::Worth(0)
    });
    let dear: Vec<ItemId> = dear.map(|(id, _)| id).take(8).collect();
    assert_eq!(dear.len(), 8);
    let world = &mut sim_mut(&mut h).world;
    world.bank.instances.clear();
    world.bank.stacks.clear();
    world.equipped.clear();
    for &item in &dear {
        for at in 0..3_001 {
            let at = Ql(ql(10).0 + at * 100);
            world.bank.instances.add(&Instance::new(item, at), 1);
        }
    }
    go(&mut h, &PageRef::Bank);
    h.steps(1);
    press(&mut h, SELECT);
    press(&mut h, ALL);
    press(&mut h, SELL);
    click_hit(&mut h, widget::MODAL, 0);
    assert!(left(sim(&h), &dear) > 2 * 3_001, "it is not over yet");
    (h, dear)
}

fn left(sim: &Sim, items: &[ItemId]) -> u64 {
    let things = items
        .iter()
        .flat_map(|item| sim.world.bank.instances.of_with(*item));
    things.map(|(.., n)| n).sum()
}

#[test]
fn a_large_sale_is_over_before_the_player_leaves_the_page_or_the_game() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    // What is used stays, as when each frame has its part.
    let (mut h, items) = a_large_sale();
    h.steps(20);
    let stays = left(sim(&h), &items);
    assert!(stays <= 8, "{stays}");

    let (mut h, items) = a_large_sale();
    click_hit(&mut h, widget::HEADER, game::view::header::MENU);
    assert_eq!(h.screens().last().copied(), Some("pause"));
    let ctx = h.ctx();
    let saved = saves::load(&ctx.storage, &ctx.game.own, None).unwrap();
    let saved = left(&saved.session.sim, &items);
    assert_eq!(saved, stays, "it is saved as sold");

    let (mut h, items) = a_large_sale();
    h.system(shuyi::platform::SystemEvent::Suspend);
    assert_eq!(left(sim(&h), &items), stays);
}

#[test]
fn a_large_sale_never_goes_on_in_another_game() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, items) = a_large_sale();
    // The same goods in the other game.
    let mut other = Session::new_game(sim(&h).content.clone(), 9);
    other.sim.world.bank.instances.clear();
    for &item in &items {
        other
            .sim
            .world
            .bank
            .instances
            .add(&Instance::new(item, ql(10)), 5);
    }
    other.sim.world.coins = rules::Coins(7);
    let text = other.save_text(None);
    // A game played for a while is asked about first.
    sim_mut(&mut h).world.now = rules::Steps(60 * 60 * 60 * 2);
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.mail.push(Mail::Import { played: 0, text });
    h.steps(1);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(10);
    assert_eq!(
        left(sim(&h), &items),
        40,
        "the other game has all of its own"
    );
    assert_eq!(coins(&h), 7, "and is paid for nothing");
    // The game that was left sold all that was agreed to.
    let ctx = h.ctx();
    let before = saves::load_prev(&ctx.storage, &ctx.game.own, None).unwrap();
    assert!(left(&before.session.sim, &items) <= 8, "what is used");
}

#[test]
fn what_is_locked_is_never_ticked_and_let_go_of_once_it_is() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    for button in [ALL, CLEAR, USE, FROM, RARITY, QUALITY, SELL, BUNDLE] {
        let (x, y) =
            crate::hit_px(&h, widget::BUTTON, button).unwrap_or_else(|| panic!("{button}"));
        let hits = h.game().buffer().hits();
        let top = hits.iter().rev().find(|hit| hit.rect.contains(x, y));
        assert!(top.is_some_and(|hit| (hit.widget, hit.item) == (widget::BUTTON, button)));
    }
}

/// The bank with five of every item it keeps, at quality 20, and room for all; selecting.
fn hoard() -> H {
    let mut h = crate::in_the_world();
    go(&mut h, &PageRef::Bank);
    let content = sim(&h).content.clone();
    let bank = &mut sim_mut(&mut h).world.bank;
    bank.slots = 10_000;
    for (item, def) in content.items.iter().filter(|(i, _)| !content.in_pantry(*i)) {
        if def.stack {
            bank.put(item, Rarity::Common, 5, ql(20));
        } else {
            bank.instances.add(&Instance::new(item, ql(20)), 5);
        }
    }
    h.steps(2);
    press(&mut h, SELECT);
    h
}

/// How many of each item the bank has.
fn counts(h: &H) -> Vec<(ItemId, u64)> {
    let bank = &sim(h).world.bank;
    let one = |item| {
        let things = bank.instances.of_with(item).map(|(.., n)| n).sum::<u64>();
        (item, things + bank.count(StackKey::common(item)))
    };
    sim(h).content.items.names.ids().map(one).collect()
}

#[test]
fn what_is_only_for_selling_is_sold_in_one_go_and_nothing_else_is() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = hoard();
    let content = sim(&h).content.clone();
    let mut only = content.only_sold.iter().copied();
    let Some(locked) = only.next() else {
        panic!("nothing is only for selling");
    };
    let key = StackKey::common(locked);
    let what = Holding::Stack(key);
    let lock = Command::Bank(BankCmd::Lock { what, on: true });
    assert!(shuyi::core::TurnRules::apply(sim_mut(&mut h), &lock).is_ok());
    h.steps(2);
    show(&mut h, USE, 1);
    assert_eq!(usize::from(bank(&h).count), content.only_sold.len());
    press(&mut h, ALL);
    let chosen = select(&h).chosen;
    assert_eq!(
        chosen.len(),
        content.only_sold.len() - 1,
        "all but the locked"
    );
    let had = counts(&h);
    press(&mut h, SELL);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(20);
    let cheap = |item| rules::trade::cheap(&content, (item, Rarity::Common), ql(20));
    let mut sold = 0;
    for ((item, had), (_, has)) in had.into_iter().zip(counts(&h)) {
        // What sells only in bundles stays.
        let goes = content.only_sold.contains(&item) && item != locked && !cheap(item);
        let name = &content.items.get(item).id;
        assert_eq!(has, if goes { 0 } else { had }, "{name}");
        sold += u32::from(goes);
    }
    assert!(sold > 0);
    // What is useful is all the rest, and the choice stays when the filter goes.
    press(&mut h, CLEAR);
    show(&mut h, USE, 2);
    press(&mut h, ALL);
    let chosen = select(&h).chosen.len();
    show(&mut h, USE, 1);
    assert_eq!(select(&h).chosen.len(), chosen);
    assert!(
        bank(&h)
            .slots
            .iter()
            .all(|slot| !slot.has(SlotMark::Ticked))
    );
}

#[test]
fn a_page_shows_what_comes_from_it_with_the_other_filters_and_stays_chosen() {
    let mut h = hoard();
    let content = sim(&h).content.clone();
    let id = |h: &H, slot: &SlotView| match slot.id().holding {
        Holding::Stack(key) => key.item,
        Holding::Instance(id) => sim(h).world.bank.instances.get(&id).unwrap().item,
    };
    let all = rows(&mut h, FROM);
    let name = content.text["page.woodcutting"].clone();
    let at = (0..).zip(&all).find(|(_, row)| **row == name);
    let at = at.unwrap_or_else(|| panic!("{all:?}")).0;
    show(&mut h, FROM, at);
    let log = content.tags.get("log").unwrap();
    let is_log = |item: ItemId| content.items.get(item).tags.contains(&log);
    assert!(bank(&h).slots.iter().any(|slot| is_log(id(&h, slot))));
    let shown = bank(&h).count;
    // Nothing felled is worn: the choice stays, and is still in the menu.
    press(&mut h, ALL);
    let chosen = select(&h).chosen.len();
    assert!(
        chosen > 0 && chosen <= usize::from(shown),
        "{chosen} of {shown}"
    );
    click_hit(&mut h, widget::TAB, 3);
    h.steps(2);
    let none = h.ctx().text("bank.select.none").to_owned();
    assert_eq!((bank(&h).count, bank(&h).empty), (0, Some(none)));
    let from = |h: &H| select(h).filters[1].shows.clone();
    assert!(from(&h).lit && from(&h).label == name);
    let gear = rows(&mut h, FROM);
    assert!(gear.contains(&name) && gear.len() < all.len(), "{gear:?}");
    assert_eq!(select(&h).chosen.len(), chosen, "ticked is ticked");
    click_hit(&mut h, widget::TAB, 0);
    h.steps(2);
    // All of it is of quality 20.
    show(&mut h, QUALITY, 2);
    assert_eq!(bank(&h).count, 0);
    show(&mut h, QUALITY, 1);
    show(&mut h, USE, 1);
    let slots = bank(&h).slots;
    assert!(
        slots
            .iter()
            .all(|slot| content.only_sold.contains(&id(&h, slot)))
    );
    assert!(bank(&h).count < shown);
}

/// Which items `those` are.
fn items_of(h: &H, those: impl Iterator<Item = Holding>) -> BTreeSet<ItemId> {
    let of = |holding| match holding {
        Holding::Stack(key) => key.item,
        Holding::Instance(id) => {
            let own = sim(h).world.bank.instances.get(&id);
            own.unwrap_or_else(|| panic!("nothing {id:?}")).item
        }
    };
    those.map(of).collect()
}

/// The items the grid shows, also those out of sight.
fn items(h: &H) -> BTreeSet<ItemId> {
    items_of(h, select(h).shown.iter().map(|slot| slot.holding))
}

#[test]
fn several_pages_are_ticked_in_one_open_menu_and_what_comes_from_any_shows() {
    let mut h = hoard();
    let everything = items(&h);
    let menu = |h: &H| select(h).menu.unwrap_or_else(|| panic!("the menu is shut"));
    let lit = |h: &H| -> Vec<u32> {
        let rows = menu(h).rows;
        let rows = (0..).zip(rows).filter(|(_, row)| row.lit);
        rows.map(|(at, _)| at).collect()
    };
    let shows = |h: &H| select(h).filters[1].clone();
    let pick = |h: &mut H, row: u32| {
        click_hit(h, widget::MODAL, row);
        h.steps(2);
    };
    press(&mut h, FROM);
    let all = menu(&h);
    assert_eq!(all.ticks.len(), all.rows.len());
    assert!(all.ticks[0].is_none() && all.ticks[1..].iter().all(Option::is_some));
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let row = |page: &str| {
        let name = &sim(&h).content.text[&format!("page.{page}")];
        let mut rows = (0..).zip(&all.rows);
        rows.find(|(_, row)| row.label == *name).unwrap().0
    };
    let (wood, dig) = (row("woodcutting"), row("digging"));
    assert_eq!(lit(&h), [0]);
    pick(&mut h, wood);
    let felled = items(&h);
    assert_eq!((lit(&h), shows(&h).icons.len()), (vec![wood], 1));
    pick(&mut h, wood);
    assert_eq!((lit(&h), items(&h)), (vec![0], everything.clone()));
    pick(&mut h, dig);
    let dug = items(&h);
    assert!(!felled.is_subset(&dug) && !dug.is_subset(&felled));
    pick(&mut h, wood);
    // Both, and nothing else.
    let both: BTreeSet<ItemId> = felled.union(&dug).copied().collect();
    assert!(both.len() < everything.len());
    assert_eq!(items(&h), both);
    let mut ticked = vec![wood, dig];
    ticked.sort_unstable();
    assert_eq!(lit(&h), ticked);
    let button = shows(&h);
    assert!(button.shows.lit && button.icons.len() == 2);
    assert_eq!(button.shows.label, "2");
    // The menu's own edge is no row, and shuts nothing.
    let edge = game::shell::modal::hit::BOX;
    let mut hits = h.game().buffer().hits().iter();
    let edge = hits.find(|hit| (hit.widget, hit.item) == (widget::MODAL, edge));
    let edge = edge.unwrap().rect;
    h.click(edge.x + 3, edge.y + 3);
    h.steps(2);
    assert_eq!(lit(&h), ticked);
    // A click elsewhere shuts it and does nothing else.
    press(&mut h, ALL);
    assert!(select(&h).menu.is_none() && select(&h).chosen.is_empty());
    // On the same spot any sooner is the second of a double click.
    h.steps(game::pointing::WAIT);
    press(&mut h, ALL);
    // All that shows and can go, and nothing else.
    let chosen = select(&h).chosen;
    let slots = chosen.len();
    assert!(slots > 0 && !select(&h).all.enabled);
    assert!(items_of(&h, chosen.iter().map(|one| one.what)).is_subset(&both));
    // What is ticked in the grid stays so, whatever shows.
    press(&mut h, FROM);
    pick(&mut h, wood);
    assert_eq!((lit(&h), items(&h)), (vec![dig], dug));
    pick(&mut h, 0);
    assert_eq!((lit(&h), items(&h)), (vec![0], everything));
    assert!(!shows(&h).shows.lit && shows(&h).icons.is_empty());
    assert_eq!(select(&h).chosen.len(), slots);
    press(&mut h, FROM);
    assert!(select(&h).menu.is_none());
}

/// The filter's button with each page alone, and with more and more of them.
#[test]
fn the_button_of_where_things_come_from_has_room_for_any_and_for_all() {
    let mut h = hoard();
    press(&mut h, FROM);
    let rows = select(&h).menu.unwrap().rows.len();
    let pick = |h: &mut H, row: usize| {
        click_hit(h, widget::MODAL, u32::try_from(row).unwrap());
        h.steps(1);
    };
    for row in 1..rows {
        pick(&mut h, row);
        crate::fits::check_as_it_is(&mut h, "one page's things");
        pick(&mut h, row);
    }
    for row in 1..rows {
        pick(&mut h, row);
        crate::fits::check_as_it_is(&mut h, "some pages' things");
    }
    assert_eq!(select(&h).filters[1].icons.len(), rows - 1);
    press(&mut h, FROM);
    crate::fits::check(&mut h, "all pages' things");
}

#[test]
fn the_pantrys_sheet_has_no_filter_by_use() {
    let mut h = crate::in_the_world();
    go(&mut h, &PageRef::Pantry);
    h.steps(1);
    press(&mut h, SELECT);
    let opens: Vec<u32> = select(&h).filters.iter().map(|own| own.opens).collect();
    assert_eq!(opens, [FROM, RARITY, QUALITY]);
}

/// The sheet with every line it can have, and each menu open over it.
#[test]
fn the_choices_sheet_has_room_for_all_it_says() {
    let mut h = hoard();
    let mut all = sim(&h).content.only_sold.iter();
    let what = Holding::Stack(StackKey::common(*all.next().unwrap()));
    let lock = Command::Bank(BankCmd::Lock { what, on: true });
    assert!(shuyi::core::TurnRules::apply(sim_mut(&mut h), &lock).is_ok());
    let menus = [USE, FROM, RARITY, QUALITY];
    show(&mut h, QUALITY, 1);
    press(&mut h, ALL);
    let full = select(&h);
    assert_eq!((full.filters.len(), full.steps.len()), (4, 4));
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(
        (full.facts.len(), full.left.len()),
        (5, 6),
        "{:?}",
        full.left
    );
    crate::fits::check(&mut h, "the choice's sheet");
    for menu in menus {
        press(&mut h, menu);
        crate::fits::check(&mut h, "a filter's menu");
        press(&mut h, CLEAR);
    }
}

/// The quality that the slots are cut at can be typed (ticket 0739).
#[test]
fn the_mark_can_be_typed() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, tool, _) = selecting();
    show(&mut h, QUALITY, 1);
    let mark = |h: &H| select(h).mark.map(|mark| (mark.words, mark.now));
    let is = |words: &str, now| Some((words.to_owned(), now));
    assert_eq!(mark(&h), is("30", 30));
    press(&mut h, NUMBER);
    h.type_text("60");
    assert_eq!(mark(&h), is("60", 60));
    assert_eq!(shell(&h).view().hint, h.ctx().text("hint.amount"));
    press(&mut h, ALL);
    assert_eq!(select(&h).mark.map(|mark| mark.typing), Some(false));
    assert!(items(&h).contains(&tool.item));
    press(&mut h, STEP + 1);
    assert_eq!(mark(&h), is("59", 59));
    press(&mut h, NUMBER);
    h.type_text("300");
    assert_eq!(mark(&h), is("100", 100));
    // An emptied field keeps the old number (ticket 0773); a 0 that is typed counts.
    h.keys("Backspace Backspace Backspace Enter");
    assert_eq!(mark(&h), is("59", 59));
    press(&mut h, NUMBER);
    h.type_text("0");
    h.keys("Enter");
    assert_eq!(mark(&h), is("0", 0));
    assert!(items(&h).is_empty(), "nothing is below it");
    press(&mut h, STEP + 2);
    assert_eq!(mark(&h), is("1", 1));
}

/// A spare worn down to 25 that is 80 once mended is not among what is below 30 (ticket
/// 0744).
#[test]
fn a_worn_spare_is_not_among_the_poor() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, tool, _) = selecting();
    let world = &mut sim_mut(&mut h).world;
    let mut worn = Instance::new(tool.item, ql(80));
    worn.ql = ql(25);
    let id = world.new_instance();
    world.bank.instances.insert(id, worn);
    h.steps(1);
    show(&mut h, QUALITY, 1);
    let there = |h: &H| {
        let slots = bank(h).slots;
        slots
            .iter()
            .any(|s| s.id().holding == Holding::Instance(id))
    };
    assert!(!there(&h));
    press(&mut h, ALL);
    assert_eq!(units(&h), 5);
    press(&mut h, SELL);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(3);
    assert!(sim(&h).world.bank.instances.contains_key(&id));
    show(&mut h, QUALITY, 2);
    assert!(there(&h), "it is of 30 or more");
}
