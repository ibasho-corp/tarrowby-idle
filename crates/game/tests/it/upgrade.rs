//! Gear that wears and is kept up (ticket 0231), by the mouse: the switch, what
//! the Bank and the sheets say of a worn thing, the header, the log and the
//! away report.

use game::pages::sheet::UPKEEP;
use game::shell::{Shell, cheats};
use game::skin::widget;
use game::view::overlay::ModalBody;
use game::view::sidebar::RowKind;
use game::view::{BankView, PageView, SheetView};
use rules::{InstanceId, Ql, Sim};

use crate::{H, click_hit, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// `n` as a hit's item.
fn nth(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    &mut shell
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .sim
}

fn open(h: &mut H, page: &str) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == page);
    let row = row.unwrap_or_else(|| panic!("no page {page}"));
    click_hit(h, widget::SIDEBAR, nth(row));
}

fn bank(h: &H) -> BankView {
    match &shell(h).view().page {
        PageView::Bank(view) => (**view).clone(),
        other => panic!("no bank: {other:?}"),
    }
}

fn sheet(h: &H) -> SheetView {
    match &shell(h).view().page {
        PageView::Sheet(view) => view.clone(),
        other => panic!("no sheet: {other:?}"),
    }
}

/// Puts `count` of `id` in the bank.
fn give(h: &mut H, id: &str, count: u32) {
    let sim = sim(h);
    let content = sim.content.clone();
    let (item, _) = there(content.items.find(id));
    sim.world.grant(&content, item, count, Ql(20 * Ql::SCALE));
}

/// The first thing there is of item `id`.
fn thing(h: &mut H, id: &str) -> InstanceId {
    let sim = sim(h);
    let (item, _) = there(sim.content.items.find(id));
    let mut held = sim.world.bank.instances.iter();
    *there(held.find(|(_, i)| i.item == item)).0
}

/// Wears the first `id` down to quality `to`.
fn wear(h: &mut H, id: &str, to: u32) -> InstanceId {
    let thing = thing(h, id);
    let held = there(sim(h).world.bank.instances.get_mut(&thing));
    held.ql = Ql(to * Ql::SCALE);
    thing
}

#[test]
fn the_bank_says_the_best_of_a_worn_thing() {
    let mut h = in_the_world();
    wear(&mut h, "saw", 7);
    open(&mut h, "bank");
    let slot = |h: &H, id: &str| {
        let slots = bank(h).slots;
        nth(there(slots.iter().position(|s| s.item == id)))
    };
    let at = slot(&h, "saw");
    click_hit(&mut h, widget::SLOT, at);
    let sheet = bank(&h).detail.unwrap();
    assert_eq!(sheet.ql, "7.00");
    let best = |h: &H| {
        let facts = bank(h).detail.unwrap().facts;
        let best = facts.into_iter().find(|f| f.label == "Best quality");
        best.map(|f| f.value)
    };
    assert_eq!(best(&h).as_deref(), Some("10.00"));
    // At its best the sheet has no such line.
    let at = slot(&h, "hatchet");
    click_hit(&mut h, widget::SLOT, at);
    assert_eq!(best(&h), None);
}

#[test]
fn a_worn_tool_is_a_tool_to_the_shop() {
    let mut h = in_the_world();
    let crude = |h: &mut H| {
        open(h, "shop");
        let PageView::Shop(view) = &shell(h).view().page else {
            panic!("no shop");
        };
        view.offers.iter().any(|o| o.name == "Crude pickaxe")
    };
    let pickaxe = wear(&mut h, "pickaxe", 1);
    assert!(!crude(&mut h));
    sim(&mut h).world.bank.instances.remove(&pickaxe);
    assert!(crude(&mut h), "the way out");
}

#[test]
fn the_sheets_switch_keeping_gear_up() {
    let mut h = in_the_world();
    wear(&mut h, "saw", 7);
    open(&mut h, "tools");
    assert!(sheet(&h).upkeep.switch.lit, "on in a new world");
    click_hit(&mut h, widget::BUTTON, UPKEEP);
    assert!(sim(&mut h).world.settings.no_upkeep);
    let switch = sheet(&h).upkeep.switch;
    assert_eq!(
        (switch.lit, &*switch.label),
        (false, "Keep my gear up as I work: off")
    );
    // Its skill's sheet says both qualities.
    let at = sheet(&h).skill_ids().position(|id| id == "saw");
    click_hit(&mut h, widget::RECIPE, nth(there(at)));
    let held = sheet(&h).detail.unwrap().held.unwrap();
    assert_eq!(
        (&*held.ql, held.best.as_deref()),
        ("7.00", Some("best 10.00"))
    );
    open(&mut h, "arms");
    assert!(!sheet(&h).upkeep.switch.lit, "the same switch");
}

#[test]
fn a_worn_tool_is_restored_at_work_and_the_header_and_the_log_say_so() {
    let mut h = in_the_world();
    give(&mut h, "lump_iron", 5);
    wear(&mut h, "hatchet", 7);
    open(&mut h, "woodcutting");
    click_hit(&mut h, widget::CARD, 0);
    let mut said = false;
    for _ in 0..20 {
        h.wait(1.0);
        let active = shell(&h).view().header.active.clone();
        said |= active.is_some_and(|a| a.name == "Restoring Hatchet");
    }
    assert!(said, "the header names what the time goes on");
    open(&mut h, "log");
    let PageView::Log(log) = &shell(&h).view().page else {
        panic!("no log");
    };
    let line = "Hatchet is back to quality 10.00";
    assert!(
        log.rows.iter().any(|row| row.text == line),
        "{:?}",
        log.rows
    );
}

#[test]
fn the_away_report_says_what_was_brought_back() {
    let mut h = in_the_world();
    give(&mut h, "lump_iron", 5);
    wear(&mut h, "hatchet", 7);
    open(&mut h, "woodcutting");
    click_hit(&mut h, widget::CARD, 0);
    h.show_debug(cheats::AWAY_1H);
    h.wait(1.0);
    let modal = shell(&h).view().modal.clone().expect("the report");
    let ModalBody::Away(away) = &modal.body else {
        panic!("{modal:?}")
    };
    let first = &away.sections[0];
    assert_eq!((&*first.id, &*first.title), ("upgraded", "Upgraded"));
    let row = &first.rows[0];
    assert_eq!((&*row.name, &*row.value), ("Hatchet", "Worn, brought back"));
}
