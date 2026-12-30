//! Many slots of the bank chosen by clicks and sold or bundled together (ticket 0735).

use game::pages::bank::{SlotMark, SlotView};
use game::pages::bank_select::{ALL, BUNDLE, CLEAR, CUT, SELECT, SELL, STEP, SelectView};
use game::session::Session;
use game::session::saves;
use game::session::system::Mail;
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
fn what_is_worth_nothing_is_only_told_of() {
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
    let loose = h.ctx().text("bank.select.loose").to_owned();
    assert!(!only.does[0].enabled && !only.does[1].enabled);
    assert_eq!(only.left.len(), 1);
    assert_eq!(
        (&only.left[0].label, &only.left[0].value),
        (&loose, &ticked.to_string())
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
