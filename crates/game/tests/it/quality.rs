//! Which quality of material a craft uses, by the mouse (ticket 0380): the
//! button and its menu on a workbench, and a stack's bands in the bank.

use game::pages::bank::{BAND, BankView};
use game::pages::picks::{ITEM, PickView};
use game::pages::workbench::WorkbenchView;
use game::shell::Shell;
use game::skin::widget;
use game::view::PageView;
use rules::state::Pick;
use rules::units::Band;
use rules::{ActionId, Holding, Refusal};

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

#[test]
fn a_craft_is_told_which_quality_to_use_and_keeps_to_it() {
    let mut h = on("carpentry");
    // One that takes a single thing: a band of it is all it needs.
    let one = |h: &H| bench(h).detail.is_some_and(|d| d.inputs.len() == 1);
    let first = u32::from(bench(&h).first);
    for row in first..first + 6 {
        if !one(&h) {
            click_hit(&mut h, widget::RECIPE, row);
        }
    }
    assert!(one(&h));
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
    let held = |h: &H| *shell(h).session().sim.world.bank.stack(key).unwrap();
    let (before, coins) = (held(&h), shell(&h).session().sim.world.coins);
    // Sell all: of the band.
    click_hit(&mut h, widget::BUTTON, 2);
    let after = held(&h);
    assert_eq!(after.band(Band(band)).count, 0);
    assert_eq!(after.count, before.count - before.band(Band(band)).count);
    assert!(shell(&h).session().sim.world.coins > coins);
}
