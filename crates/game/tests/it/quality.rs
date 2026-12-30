//! Which quality of material a craft uses, by the mouse (ticket 0380): the
//! button and its menu on a workbench, and a stack's bands in the bank.

use game::pages::bank::{BAND, BankView, Do, SlotView};
use game::pages::picks::{ITEM, PickView};
use game::pages::refusal_text;
use game::pages::workbench::WorkbenchView;
use game::shell::Shell;
use game::shell::toasts::{refusal_words, stop_words};
use game::skin::widget;
use game::text::Text;
use game::view::PageView;
use rules::state::{Pick, StackKey};
use rules::units::Band;
use rules::{ActionId, Holding, Refusal, Sim};

use crate::bank::dear;
use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

/// The game with things of several qualities, on `page`.
fn on(page: &str) -> H {
    let mut h = in_the_world();
    h.show_debug("cheat_mixed,cheat_skill_50");
    h.steps(1);
    let mut rows = (0..).zip(&shell(&h).view().sidebar.rows);
    let row = rows.find(|(_, r)| r.id == page).map(|(n, _)| n);
    click_hit(
        &mut h,
        widget::SIDEBAR,
        row.unwrap_or_else(|| panic!("no {page}")),
    );
    h
}

fn bench(h: &H) -> WorkbenchView {
    match &shell(h).view().page {
        PageView::Workbench(view) => view.clone(),
        other => panic!("no workbench: {other:?}"),
    }
}

fn pick(h: &H) -> PickView {
    let detail = bench(h).detail.unwrap_or_else(|| panic!("no recipe"));
    detail.pick.unwrap_or_else(|| panic!("no choice"))
}

fn bank(h: &H) -> BankView {
    match &shell(h).view().page {
        PageView::Bank(view) => (**view).clone(),
        other => panic!("not the bank: {other:?}"),
    }
}

/// Picks a recipe that takes a single thing: a band of it is all it needs.
fn on_a_single_thing(h: &mut H) {
    let one = |h: &H| bench(h).detail.is_some_and(|d| d.inputs.len() == 1);
    let first = u32::from(bench(h).first);
    for row in first..first + 6 {
        if !one(h) {
            click_hit(h, widget::RECIPE, row);
        }
    }
    assert!(one(h));
}

#[test]
fn a_craft_is_told_which_quality_to_use_and_keeps_to_it() {
    let mut h = on("carpentry");
    on_a_single_thing(&mut h);
    let first = pick(&h);
    assert!(first.menu.is_empty() && !first.chosen);
    let best = bench(&h).detail.unwrap();
    click_hit(&mut h, widget::BUTTON, ITEM);
    let rows = pick(&h).menu;
    assert!(rows.len() >= 4, "{rows:?}");
    assert_eq!(rows[0].pick, Pick::Best);
    assert!(rows[0].lit && rows[2].band.is_some());
    // The worst first: the numbers of the sheet follow.
    click_hit(&mut h, widget::MODAL, 1);
    let worst = bench(&h).detail.unwrap();
    assert!(pick(&h).chosen && pick(&h).menu.is_empty());
    assert_eq!(pick(&h).label, rows[1].label);
    assert_ne!(worst.inputs[0].item.ql, best.inputs[0].item.ql);
    assert!(worst.plan.ql.unwrap().1 < best.plan.ql.unwrap().1);
    // One band only: how many there are of it, and no more.
    click_hit(&mut h, widget::BUTTON, ITEM);
    let row = pick(&h).menu[2].clone();
    click_hit(&mut h, widget::MODAL, 2);
    let only = bench(&h).detail.unwrap();
    let band = Band(row.band.unwrap());
    assert_eq!(only.inputs[0].band, band.0);
    let action = ActionId(only.id);
    let set = shell(&h).session().sim.world.settings.pick(action);
    assert_eq!(set, Pick::Only(band));
    // None left of it: it says so, and nothing starts.
    let sim = &shell(&h).session().sim;
    let plan = sim.plan(action, None).unwrap();
    let mut bare = sim.clone();
    for stack in bare.world.bank.stacks.values_mut() {
        stack.take_as(u64::MAX, Pick::Only(band));
    }
    assert_eq!(plan.missing, []);
    let missing = bare.plan(action, None).unwrap().missing;
    assert!(
        matches!(missing[..], [Refusal::NoInputsIn(_, lacks) | Refusal::NoneIn(_, lacks), ..] if lacks == band)
    );
}

#[test]
fn a_click_elsewhere_only_shuts_the_menu() {
    let mut h = on("carpentry");
    click_hit(&mut h, widget::BUTTON, ITEM);
    let before = bench(&h).selected;
    let first = u32::from(bench(&h).first);
    let other = (first..first + 6)
        .find(|n| hit_px(&h, widget::RECIPE, *n).is_some() && before.map(u32::from) != Some(*n));
    click_hit(&mut h, widget::RECIPE, other.unwrap());
    assert_eq!(bench(&h).selected, before);
    assert!(pick(&h).menu.is_empty() && !pick(&h).chosen);
}

#[test]
fn the_bank_tells_of_one_band_and_sells_it_alone() {
    let mut h = on("bank");
    // Goods this cheap sell only in bundles, which are of the whole stack.
    dear(&mut h);
    let view = bank(&h);
    let at = view.slots.iter().position(|s| {
        matches!(s.holding, Holding::Stack(key) if shell(&h).session().sim.world.bank.stack(key).unwrap().bands().count() > 2)
    });
    let slot = u32::try_from(at.unwrap()).unwrap();
    click_hit(&mut h, widget::SLOT, slot);
    let whole = bank(&h).detail.unwrap();
    assert!(whole.bands.len() > 2 && whole.bands.iter().all(|b| !b.lit));
    let band = whole.bands[1].band;
    click_hit(&mut h, widget::BUTTON, BAND + u32::from(band));
    let one = bank(&h).detail.unwrap();
    assert!(one.bands[1].lit);
    assert_eq!(one.ql_band, band);
    assert_ne!(one.ql, whole.ql);
    let Holding::Stack(key) = bank(&h).slots[at.unwrap()].holding else {
        panic!("no stack");
    };
    let held = |h: &H| {
        shell(h)
            .session()
            .sim
            .world
            .bank
            .stack(key)
            .unwrap()
            .clone()
    };
    let (before, coins) = (held(&h), shell(&h).session().sim.world.coins);
    // Sell all: of the band.
    click_hit(&mut h, widget::BUTTON, 2);
    let after = held(&h);
    assert_eq!(after.band(Band(band)).count, 0);
    assert_eq!(after.count, before.count - before.band(Band(band)).count);
    assert!(shell(&h).session().sim.world.coins > coins);
}

/// Of a band picked, the last units sold end the sale: the click that sold
/// them, made again, never sells what is left of the stack.
#[test]
fn a_band_sold_out_takes_its_buttons_with_it() {
    let mut h = on("bank");
    // Goods this cheap sell only in bundles, which are of the whole stack.
    dear(&mut h);
    let mixed = |s: &SlotView| matches!(s.holding, Holding::Stack(key) if shell(&h).session().sim.world.bank.stack(key).unwrap().bands().count() > 2);
    let at = bank(&h).slots.iter().position(mixed).unwrap();
    let slot = u32::try_from(at).unwrap();
    click_hit(&mut h, widget::SLOT, slot);
    let Holding::Stack(key) = bank(&h).slots[at].holding else {
        panic!("no stack");
    };
    let band = bank(&h).detail.unwrap().bands[1].band;
    click_hit(&mut h, widget::BUTTON, BAND + u32::from(band));
    let all = hit_px(&h, widget::BUTTON, 2).unwrap();
    h.click(all.0, all.1);
    let count = |h: &H| shell(h).session().sim.world.bank.count(key);
    let left = count(&h);
    assert!(left > 0);
    h.click(all.0, all.1);
    h.steps(1);
    assert_eq!(count(&h), left, "the rest was sold too");
    // A click on the slot tells of the whole stack.
    click_hit(&mut h, widget::SLOT, slot);
    let whole = bank(&h).detail.unwrap();
    assert!(whole.bands.iter().all(|b| !b.lit && b.band != band));
}

/// A meal of the band picked is eaten, as the sheet tells it: not the best.
#[test]
fn a_meal_is_of_the_band_picked() {
    let mut h = on("pantry");
    let food = |s: &SlotView| s.does.contains(&Do::Eat);
    let at = bank(&h).slots.iter().position(food).unwrap();
    click_hit(&mut h, widget::SLOT, u32::try_from(at).unwrap());
    let band = bank(&h).detail.unwrap().bands[0].band;
    click_hit(&mut h, widget::BUTTON, BAND + u32::from(band));
    let does = bank(&h).slots[at].does.clone();
    let eat = does.iter().position(|d| *d == Do::Eat).unwrap();
    click_hit(&mut h, widget::BUTTON, u32::try_from(eat).unwrap() + 1);
    let meal = shell(&h).session().sim.world.body.meal.clone();
    assert_eq!(meal.unwrap().ql.band(), Band(band));
}

/// With one band only, what is locked is said to be locked, not missing.
#[test]
fn what_is_locked_of_the_band_picked_says_so() {
    let mut h = on("carpentry");
    on_a_single_thing(&mut h);
    click_hit(&mut h, widget::BUTTON, ITEM);
    click_hit(&mut h, widget::MODAL, 2);
    let action = ActionId(bench(&h).detail.unwrap().id);
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let text = Text::of(&ctx);
    let mut sim = shell(&h).session().sim.clone();
    let Pick::Only(band) = sim.world.settings.pick(action) else {
        panic!("no band");
    };
    let item = sim.plan(action, None).unwrap().takes[0].item;
    let key = StackKey::common(item);
    let lacks = |sim: &Sim| sim.plan(action, None).unwrap().missing[0].clone();
    let stopped = |sim: &Sim| stop_words(&rules::work::stop_of(&lacks(sim)), sim, &text);
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = true;
    assert_eq!(lacks(&sim), Refusal::NoInputsIn(item, band));
    for words in [
        refusal_text(&sim, &lacks(&sim), &text),
        refusal_words(&lacks(&sim), &sim, &text),
        stopped(&sim),
    ] {
        assert!(words.contains("is locked"), "{words}");
    }
    // Only other qualities are locked: that is not why.
    let stack = sim.world.bank.stacks.get_mut(&key).unwrap();
    stack.take_as(u64::MAX, Pick::Only(band));
    assert!(stack.count > 0);
    let words = refusal_text(&sim, &lacks(&sim), &text);
    assert!(!words.contains("locked"), "{words}");
    assert!(!stopped(&sim).contains("locked"));
}
