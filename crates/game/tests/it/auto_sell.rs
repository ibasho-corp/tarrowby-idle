//! What a recipe sells as it is made, set by the mouse on its sheet (ticket 0733).

use game::pages::auto_sell::{self, AutoSellButton};
use game::pages::workbench::{RecipeDetail, item};
use game::shell::modal::hit;
use game::shell::pause::PauseChoice;
use game::shell::{Shell, guide};
use game::skin::widget;
use game::view::overlay::{AutoSellRow, ModalBody};
use game::view::{ButtonView, PageView};
use rules::autosell::Rule;
use rules::state::Until;
use rules::{ActionId, Command, ItemId, Ql, Sim};
use shuyi::core::TurnRules;

use crate::{H, choose_in_menu, click_hit, click_key, in_the_world};

/// The window's buttons, line by line.
const OFF: u32 = hit::SCOPE;
const LESS_5: u32 = OFF + 1;
const LESS_1: u32 = OFF + 2;
const MORE_1: u32 = OFF + 3;
const MORE_5: u32 = OFF + 4;
const RARE: u32 = OFF + 5;
const BACK: u32 = OFF + 6;

fn there<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| panic!("no {what}"))
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = there(h.screen_mut::<Shell>(), "shell");
    &mut shell.session_mut().sim
}

fn detail(h: &H) -> &RecipeDetail {
    let shell = there(h.screen::<Shell>(), "shell");
    let detail = match &shell.view().page {
        PageView::Workbench(bench) => bench.detail.as_deref(),
        _ => None,
    };
    there(detail, "recipe")
}

fn sells(h: &H) -> &AutoSellButton {
    there(detail(h).auto_sell.as_ref(), "Auto-Sell")
}

fn button(h: &H) -> &ButtonView {
    &sells(h).button
}

/// The lines of the window, which is open.
fn rows(h: &H) -> &[AutoSellRow] {
    let shell = there(h.screen::<Shell>(), "shell");
    match shell.view().modal.as_ref().map(|modal| &modal.body) {
        Some(ModalBody::AutoSell(view)) => &view.rows,
        other => panic!("{other:?}"),
    }
}

fn enabled(h: &H) -> Vec<bool> {
    let buttons = rows(h).iter().flat_map(|row| &row.buttons);
    buttons.map(|button| button.enabled).collect()
}

/// The sheet of the recipe `id`, with all it takes in the bank.
fn at_the_sheet(id: &str) -> (H, ActionId) {
    let mut h = in_the_world();
    h.show_debug("cheat_skill_50");
    h.show_debug("cheat_kit_slice");
    h.steps(1);
    let action = there(sim(&mut h).content.actions.find(id), id).0;
    show(&mut h, action);
    (h, action)
}

fn show(h: &mut H, action: ActionId) {
    let world = sim(h).clone();
    let place = game::pages::source::place_of_work(&world, action);
    let shell = there(h.screen_mut::<Shell>(), "shell");
    guide::go_to(shell.ui_mut(), &world, &there(place, "place"));
    h.steps(1);
}

fn press(h: &mut H, item: u32, times: usize) {
    for _ in 0..times {
        click_hit(h, widget::MODAL, item);
    }
}

fn open(h: &mut H) {
    click_hit(h, widget::BUTTON, item::AUTO_SELL);
}

fn rule(h: &mut H, action: ActionId) -> Option<Rule> {
    sim(h).world.autosell.get(&action).cloned()
}

/// How many are saved up for `action`.
fn saved(h: &mut H, action: ActionId) -> u64 {
    let rule = rule(h, action).unwrap_or_default();
    rule.saved.values().map(rules::state::Pile::count).sum()
}

/// Works at `action` by the button until something is saved up, and stops.
fn save_some_up(h: &mut H, action: ActionId) -> u64 {
    click_hit(h, widget::BUTTON, 0);
    for _ in 0..60 {
        h.steps(60);
        if saved(h, action) > 0 {
            break;
        }
    }
    click_hit(h, widget::BUTTON, 0);
    let n = saved(h, action);
    assert!(n > 0 && !detail(h).active);
    n
}

/// What the recipe makes.
fn goods(h: &mut H, action: ActionId) -> ItemId {
    let content = &sim(h).content;
    there(content.actions.get(action).outputs.first(), "goods").item
}

#[test]
fn the_mark_is_set_by_clicks_and_the_button_is_lit_while_it_is() {
    let (mut h, action) = at_the_sheet("smith_nails");
    let shown = button(&h).clone();
    assert_eq!((shown.label.as_str(), shown.lit), ("Auto-Sell Off", false));
    open(&mut h);
    assert_eq!(rows(&h)[0].value, "Off");
    let (off, on) = (false, true);
    // Nothing to put off or to lower, and nothing saved up.
    assert_eq!(enabled(&h), [off, off, off, on, on, on, off]);
    press(&mut h, MORE_5, 2);
    press(&mut h, MORE_1, 3);
    press(&mut h, LESS_1, 1);
    press(&mut h, LESS_5, 1);
    assert_eq!(rows(&h)[0].value, "7.00");
    assert_eq!(rows(&h)[0].ql_band, Some(0));
    let set = there(rule(&mut h, action), "rule");
    assert_eq!(set.below, Some(Ql(7 * Ql::SCALE)));
    // Never under 1: that is what Off is for.
    press(&mut h, LESS_5, 2);
    assert_eq!(rows(&h)[0].value, "1.00");
    assert_eq!(enabled(&h), [on, off, off, on, on, on, off]);
    press(&mut h, MORE_5, 20);
    assert_eq!(rows(&h)[0].value, "100.00");
    assert_eq!(enabled(&h), [on, on, on, off, off, on, off]);
    // The button says so with the window closed.
    assert!(button(&h).lit);
    assert_eq!(sells(&h).below, Some(("Q100".to_owned(), 5)));
    assert!(sells(&h).says.contains("below quality 100"));
    assert!(sells(&h).says.contains("Keeps rare items"));

    press(&mut h, RARE, 1);
    assert!(sells(&h).says.contains("rare items too"));
    assert_eq!(rows(&h)[1].buttons[0].label, "Off");
    assert!(there(rule(&mut h, action), "rule").sell_rare);
    press(&mut h, RARE, 1);
    let rare = &rows(&h)[1].buttons[0];
    assert_eq!((rare.label.as_str(), rare.lit), ("On", true));

    press(&mut h, OFF, 1);
    assert_eq!(rows(&h)[0].value, "Off");
    assert_eq!(rule(&mut h, action), None);
    press(&mut h, 0, 1);
    assert!(!button(&h).lit);
}

#[test]
fn only_a_recipe_whose_goods_can_be_sold_has_the_button() {
    let mut h = in_the_world();
    let world = sim(&mut h).clone();
    let text = game::text::Text::over(h.ctx(), &world.content.text);
    let fmt = game::fmt::Fmt::of(h.ctx());
    let (mut with, mut without) = (0, 0);
    for (action, def) in world.content.actions.iter() {
        let can = rules::autosell::can(&world.content, action);
        let shown = auto_sell::button(&world, action, &text, &fmt).is_some();
        assert_eq!(shown, can, "{}", def.id);
        if can { with += 1 } else { without += 1 }
    }
    assert!(
        (with > 100 && without > 50) || !game::has_private_files(),
        "{with}, {without}"
    );
}

#[test]
fn what_is_saved_up_is_counted_kept_in_the_save_and_taken_back() {
    let (mut h, action) = at_the_sheet("smith_nails");
    open(&mut h);
    press(&mut h, MORE_5, 20);
    press(&mut h, 0, 1);
    let n = save_some_up(&mut h, action);
    let set = there(rule(&mut h, action), "rule");

    // Out to the title and in again: the pile is as it was.
    choose_in_menu(&mut h, PauseChoice::Title);
    click_key(&mut h, "title.continue");
    h.steps(1);
    assert_eq!(rule(&mut h, action), Some(set.clone()));
    show(&mut h, action);
    open(&mut h);
    let size = there(set.saved.values().next(), "pile").size;
    assert_eq!(rows(&h)[2].value, format!("{n} of {size}"));

    // A full bank has no place for it, and says so.
    let goods = goods(&mut h, action);
    let world = sim(&mut h);
    world.world.bank.stacks.retain(|key, _| key.item != goods);
    let slots = world.world.bank.slots;
    let used = world.world.bank.used(&world.content);
    let more = world.world.bank.room(&world.content) - slots;
    world.world.bank.slots = used.saturating_sub(more);
    h.steps(1);
    assert_eq!(rows(&h)[2].why.as_deref(), Some("The bank is full"));
    press(&mut h, BACK, 1);
    assert_eq!(saved(&mut h, action), n);

    sim(&mut h).world.bank.slots = slots;
    h.steps(1);
    assert_eq!(rows(&h)[2].why, None);
    press(&mut h, BACK, 1);
    assert_eq!(
        (rows(&h)[2].value.clone(), saved(&mut h, action)),
        ("0".to_owned(), 0)
    );
    let had = sim(&mut h).world.bank.stacks_of(goods);
    assert_eq!(had.map(|(_, stack)| stack.count).sum::<u64>(), n);
}

/// The report of a time away has a line of what was sold, with its coins.
#[test]
fn the_report_of_a_time_away_says_what_was_sold() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let (mut h, action) = at_the_sheet("smith_horseshoe");
    open(&mut h);
    press(&mut h, MORE_5, 20);
    press(&mut h, 0, 1);
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    assert!(sim(&mut h).apply(&start).is_ok());
    let coins = sim(&mut h).world.coins.0;
    h.show_debug("cheat_away_1h");
    h.steps(60);
    let earned = sim(&mut h).world.coins.0 - coins;
    let goods = goods(&mut h, action);
    let id = sim(&mut h).content.items.get(goods).id.clone();
    let shell = there(h.screen::<Shell>(), "shell");
    let body = shell.view().modal.as_ref().map(|modal| &modal.body);
    let Some(ModalBody::Away(view)) = body else {
        panic!("no report: {body:?}");
    };
    let rows = view.sections.iter().flat_map(|section| &section.rows);
    let sold: Vec<_> = rows.filter(|row| row.paid.is_some()).collect();
    assert_eq!(sold.len(), 1, "{sold:?}");
    assert_eq!((&sold[0].id, sold[0].paid), (&id, Some(earned)));
    assert!(sold[0].spent && earned > 0 && sold[0].raw.0 > 1, "{sold:?}");
    assert_eq!(sold[0].value, "Sold for");
}

/// The quality is a field too (ticket 0739), and is set once the player is done typing.
#[test]
fn the_quality_can_be_typed() {
    let (mut h, action) = at_the_sheet("smith_nails");
    open(&mut h);
    press(&mut h, hit::NUMBER, 1);
    h.type_text("45");
    let number = there(rows(&h)[0].number.clone(), "number");
    assert_eq!((number.words.as_str(), number.typing), ("45", true));
    assert_eq!(rule(&mut h, action), None, "not at each digit");
    h.keys("Enter");
    let below = |h: &mut H| rule(h, action).and_then(|rule| rule.below);
    assert_eq!(below(&mut h), Some(Ql(45 * Ql::SCALE)));
    assert_eq!(rows(&h)[0].value, "45.00");
    // A button ends it and goes on from there; 100 is the most.
    press(&mut h, hit::NUMBER, 1);
    h.type_text("60");
    press(&mut h, MORE_5, 1);
    assert_eq!(rows(&h)[0].value, "65.00");
    press(&mut h, hit::NUMBER, 1);
    h.type_text("250");
    press(&mut h, hit::BOX, 1);
    assert_eq!(rows(&h)[0].value, "100.00");
    // An emptied field keeps the old number; 0 is Off.
    press(&mut h, hit::NUMBER, 1);
    h.keys("Backspace Enter");
    assert_eq!(rows(&h)[0].value, "100.00");
    press(&mut h, hit::NUMBER, 1);
    h.type_text("0");
    h.keys("Enter");
    assert_eq!(rows(&h)[0].value, "Off");
    assert_eq!(below(&mut h), None);
}
