//! Make 1, Start as a loop, and when it stops, by the mouse (tickets 0707 and 0708).

use game::pages::workbench::{RecipeDetail, item};
use game::shell::Shell;
use game::skin::widget;
use game::view::PageView;
use game::view::header::ActiveStrip;
use game::view::sidebar::RowKind;

use crate::{H, click_hit, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

fn detail(h: &H) -> &RecipeDetail {
    match &shell(h).view().page {
        PageView::Workbench(bench) => bench.detail.as_deref(),
        _ => None,
    }
    .unwrap_or_else(|| panic!("no recipe: {:?}", shell(h).view().page))
}

fn strip(h: &H) -> &ActiveStrip {
    let strip = shell(h).view().header.active.as_ref();
    strip.unwrap_or_else(|| panic!("nothing runs"))
}

/// Felling, with logs in the bank and Carpentry's first recipe shown.
fn at_the_bench() -> H {
    let mut h = in_the_world();
    h.show_debug("cheat_kit_slice");
    h.steps(1);
    click_hit(&mut h, widget::CARD, 0);
    let rows = &shell(&h).view().sidebar.rows;
    let mut rows = rows.iter();
    let row = rows.position(|r| r.kind != RowKind::Group && r.id == "carpentry");
    let row = row.and_then(|row| u32::try_from(row).ok());
    click_hit(
        &mut h,
        widget::SIDEBAR,
        row.unwrap_or_else(|| panic!("no page")),
    );
    h
}

#[test]
fn make_1_makes_one_and_the_work_before_goes_on() {
    let mut h = at_the_bench();
    let felling = strip(&h).name.clone();
    let d = detail(&h);
    assert_eq!((d.button.label.as_str(), d.button.enabled), ("Start", true));
    let ends = d.ends.as_ref().unwrap_or_else(|| panic!("never stops"));
    assert!(ends.text.starts_with("Runs out in "), "{ends:?}");
    assert!(ends.more.starts_with("about "), "{ends:?}");
    let one = d.one.as_ref().unwrap_or_else(|| panic!("no Make 1"));
    assert_eq!((one.label.as_str(), one.enabled), ("Make 1", true));

    click_hit(&mut h, widget::BUTTON, item::MAKE_ONE);
    let d = detail(&h);
    let labels = (
        d.button.label.clone(),
        d.one.clone().unwrap_or_default().label,
    );
    assert_eq!(labels, ("Start".to_owned(), "Stop".to_owned()));
    let after = d.after.clone().unwrap_or_default();
    assert!(after.contains(&felling), "{after}");
    for _ in 0..200 {
        h.steps(60);
        if !detail(&h).active {
            break;
        }
    }
    assert_eq!(strip(&h).name, felling);
}

#[test]
fn start_goes_on_until_the_logs_run_out() {
    let mut h = at_the_bench();
    // From Make 1 it is one click to the loop, and one more to stop.
    click_hit(&mut h, widget::BUTTON, item::MAKE_ONE);
    click_hit(&mut h, widget::BUTTON, 0);
    let d = detail(&h);
    assert!(d.active && !d.one_runs);
    assert_eq!(d.button.label, "Stop");
    assert!(d.one.as_ref().is_some_and(|one| !one.enabled));
    let told = strip(&h).ends.clone().unwrap_or_else(|| panic!("no end"));
    assert!(told.text.starts_with("Runs out in "), "{told:?}");
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(!detail(&h).active);
}
