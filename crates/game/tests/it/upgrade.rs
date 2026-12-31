//! Upgrading by the mouse (tickets 0221 and 0231): the Upgrade tab, its ways
//! to stop, a worn thing brought back to its best and on from there, the ways
//! to the tab from the bank and the sheets, the switch that keeps gear up,
//! and the away report.

use game::pages::sheet::{UPGRADE, UPKEEP};
use game::pages::upgrade::{Aim, StepState, UpgradeDetail, UpgradeView, item};
use game::pointing;
use game::shell::scroll::{self, Bar, Part};
use game::shell::{Shell, cheats, guide};
use game::skin::widget;
use game::view::overlay::ModalBody;
use game::view::sidebar::RowKind;
use game::view::{BankView, Motion, PageView, SheetView};
use rules::combat::FightCmd;
use rules::state::{Activity, Until};
use rules::units::Pts;
use rules::{Command, InstanceId, Ql, Sim};
use shuyi::core::TurnRules;

use crate::{H, click_hit, hit_px, in_the_world};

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
    // A page opened by a level given just now has its row on the next frame.
    h.steps(1);
    let rows = &shell(h).view().sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == page);
    let row = row.unwrap_or_else(|| panic!("no page {page}"));
    click_hit(h, widget::SIDEBAR, nth(row));
    assert_eq!(shell(h).view().header.page, page);
}

fn view(h: &H) -> UpgradeView {
    match &shell(h).view().page {
        PageView::Upgrade(view) => (**view).clone(),
        other => panic!("no Upgrade tab: {other:?}"),
    }
}

fn detail(h: &H) -> UpgradeDetail {
    *view(h).detail.unwrap_or_else(|| panic!("nothing picked"))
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

/// Every trade at `level`.
fn skilled(h: &mut H, level: u32) {
    let sim = sim(h);
    for id in ["smithing", "blacksmithing", "carpentry", "masonry"] {
        let (skill, _) = there(sim.content.skills.find(id));
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    }
}

/// Puts `count` of `id` in the bank.
fn give(h: &mut H, id: &str, count: u32) {
    let sim = sim(h);
    let content = sim.content.clone();
    let (item, _) = there(content.items.find(id));
    sim.world.grant(&content, item, count, Ql(20 * Ql::SCALE));
}

/// What an upgrade takes, plenty of it.
fn stocked(h: &mut H) {
    for id in [
        "log_birch",
        "animal_fat",
        "rock_shard",
        "lump_iron",
        "plank_birch",
    ] {
        give(h, id, 400);
    }
}

/// Leaves `n` of `id` in the bank.
fn only(h: &mut H, id: &str, n: u32) {
    let item = there(sim(h).content.items.find(id)).0;
    let bank = &mut sim(h).world.bank;
    bank.stacks.retain(|key, _| key.item != item);
    if n > 0 {
        give(h, id, n);
    }
}

/// How many of `id` the bank holds.
fn count(h: &mut H, id: &str) -> u64 {
    let sim = sim(h);
    let item = there(sim.content.items.find(id)).0;
    let stacks = sim.world.bank.stacks_of(item);
    stacks.map(|(_, stack)| stack.count).sum()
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
    // Out of those alike, if it is counted among them.
    let thing = sim(h).world.own(thing);
    let held = there(sim(h).world.bank.instances.get_mut(&thing));
    held.ql = Ql(to * Ql::SCALE);
    thing
}

/// The place of the Upgrade tab among those of the page shown.
fn upgrade_tab(h: &H) -> u32 {
    let tabs = shell(h).view().page.tabs();
    nth(there(tabs.iter().position(|t| t.id == "improve")))
}

/// The Upgrade tab of the smithy, on item `name`.
fn on_smithing(h: &mut H, name: &str) {
    open(h, "smithing");
    let tab = upgrade_tab(h);
    click_hit(h, widget::TAB, tab);
    let row = view(h).things.iter().position(|t| t.name == name);
    let row = nth(row.unwrap_or_else(|| panic!("no {name}")));
    for _ in 0..20 {
        if hit_px(h, widget::RECIPE, row).is_some() {
            break;
        }
        click_hit(h, widget::SCROLL, scroll::item(Bar::Page, Part::Down));
    }
    click_hit(h, widget::RECIPE, row);
    assert_eq!(detail(h).name, name);
}

/// Plays until the page's thing is worked on no more, or `most` seconds.
fn until_idle(h: &mut H, most: u32) {
    for _ in 0..most {
        if matches!(sim(h).world.activity, Activity::Idle) {
            return;
        }
        h.wait(1.0);
    }
    panic!("still at it");
}

#[test]
fn a_new_player_sees_what_an_upgrade_needs_and_where_to_get_it() {
    let mut h = in_the_world();
    on_smithing(&mut h, "Iron hatchet");
    let d = detail(&h);
    assert!(!d.foot.button.enabled && d.foot.warns[0]);
    assert!(d.foot.toward.is_some(), "how far the skill is: {d:?}");
    let names: Vec<_> = d.steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Heat", "File", "Quench", "Temper", "Polish"]);
    let lacks: Vec<_> = d.steps.iter().map(|s| s.missing).collect();
    assert_eq!(lacks, [false, false, true, false, true]);
    assert_eq!(d.steps[2].uses, "0 fat or oil");
    // With the level, what lacks is what is said.
    skilled(&mut h, 8);
    h.steps(1);
    assert_eq!(detail(&h).foot.first, "Needs any fat or oil");
    let step = |h: &H, n: usize| detail(h).steps[n].need.hit;
    let on = step(&h, 4);
    click_hit(&mut h, widget::NEED, on);
    assert_eq!(shell(&h).view().header.page, "mining");
    on_smithing(&mut h, "Iron hatchet");
    let on = step(&h, 2);
    click_hit(&mut h, widget::NEED, on);
    assert_eq!(shell(&h).view().header.page, "shop");
}

#[test]
fn a_pass_goes_step_by_step_and_the_quality_goes_up_at_its_end() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    on_smithing(&mut h, "Iron hatchet");
    click_hit(&mut h, widget::BUTTON, item::AIM + 1);
    let before = detail(&h);
    assert!(before.foot.button.enabled, "{:?}", before.foot);
    assert!(
        before.foot.first.starts_with("Quality "),
        "{:?}",
        before.foot
    );
    assert!(before.foot.second.starts_with("Uses "), "{:?}", before.foot);
    click_hit(&mut h, widget::BUTTON, 0);
    let mut seen = Vec::new();
    let mut heads = Vec::new();
    while detail(&h).ql_raw == before.ql_raw {
        let d = detail(&h);
        if seen.last() != d.motion.as_ref() {
            seen.extend(d.motion);
            let head = &shell(&h).view().header;
            heads.extend(head.active.as_ref().map(|a| a.name.clone()));
        }
        let now = d.steps.iter().filter(|s| s.state == StepState::Now);
        assert_eq!(now.count(), 1);
        assert!(heads.len() < 9, "{heads:?}");
        h.wait(1.0);
    }
    let heat = Motion::Heat;
    let all = [heat, Motion::File, Motion::Quench, heat, Motion::Rub];
    assert_eq!(seen, all);
    assert_eq!(heads[2], "Upgrading iron hatchet");
    let toasts = &shell(&h).view().toasts;
    let said = |t: &str| toasts.iter().any(|toast| toast.text.starts_with(t));
    assert!(said("Iron hatchet is now quality "), "{toasts:?}");
    // Stopped in the middle of the next one, it goes on from there.
    h.wait(16.0);
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(matches!(sim(&mut h).world.activity, Activity::Idle));
    let kept = detail(&h);
    assert_eq!(kept.steps[0].state, StepState::Done, "{kept:?}");
    assert!(kept.pass.contains("quality"), "{}", kept.pass);
}

#[test]
fn how_far_to_go_is_chosen_before_and_changed_at_work() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    on_smithing(&mut h, "Iron hatchet");
    assert!(detail(&h).aims[2].1.lit, "to the limit at first");
    click_hit(&mut h, widget::BUTTON, item::AIM);
    let d = detail(&h);
    assert_eq!(d.goal, d.ql_raw + 5 * Ql::SCALE);
    click_hit(&mut h, widget::BUTTON, 0);
    let until = |h: &mut H| match &sim(h).world.activity {
        Activity::Working(work) => work.until,
        other => panic!("{other:?}"),
    };
    assert_eq!(until(&mut h), Until::QlAtLeast(Ql(d.goal)));
    click_hit(&mut h, widget::BUTTON, item::AIM + 3);
    assert_eq!(until(&mut h), Until::Forever);
    assert!(detail(&h).aims[3].1.lit);
}

#[test]
fn too_little_of_something_says_where_it_ends_and_then_why_it_did() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    only(&mut h, "animal_fat", 1);
    on_smithing(&mut h, "Iron hatchet");
    let d = detail(&h);
    assert!(d.foot.warns[1] && d.foot.button.enabled);
    // In the words of all other work; the quality is on the line above it, until it runs.
    let (second, what) = (d.foot.second, ": fat or oil");
    assert!(
        second.starts_with("Runs out in ") && second.ends_with(what),
        "{second}"
    );
    click_hit(&mut h, widget::BUTTON, 0);
    let second = detail(&h).foot.second;
    let short = ": fat or oil, at quality ";
    assert!(
        second.starts_with("Runs out in ") && second.contains(short),
        "{second}"
    );
    until_idle(&mut h, 240);
    let stopped = shell(&h).view().header.stopped.clone();
    assert_eq!(stopped.as_deref(), Some("Stopped: no fat or oil left"));
}

/// Locks, or unlocks, every stack of `id`.
fn lock(h: &mut H, id: &str, on: bool) {
    let item = there(sim(h).content.items.find(id)).0;
    let stacks = sim(h).world.bank.stacks.iter_mut();
    for (_, stack) in stacks.filter(|(key, _)| key.item == item) {
        stack.locked = on;
    }
    h.steps(1);
}

/// What is locked is never used up: the tab counts none of it, and says why.
#[test]
fn what_is_locked_is_not_there_for_an_upgrade_nor_a_repair() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    only(&mut h, "animal_fat", 40);
    on_smithing(&mut h, "Iron hatchet");
    assert!(detail(&h).foot.button.enabled);
    // Locked while the tab is open: what it said is out of date.
    lock(&mut h, "animal_fat", true);
    let d = detail(&h);
    assert!(!d.foot.button.enabled, "{:?}", d.foot);
    assert_eq!(d.foot.first, "Animal fat is locked");
    assert!(d.steps.iter().any(|s| s.missing));
    lock(&mut h, "animal_fat", false);
    assert!(detail(&h).foot.button.enabled);
    // A repair too, of a thing the skill can't raise.
    skilled(&mut h, 1);
    wear(&mut h, "pickaxe", 4);
    only(&mut h, "lump_iron", 40);
    on_smithing(&mut h, "Iron pickaxe");
    assert!(detail(&h).foot.button.enabled);
    lock(&mut h, "lump_iron", true);
    let d = detail(&h);
    assert!(!d.foot.button.enabled, "{:?}", d.foot);
    assert_eq!(d.foot.first, "Iron lump is locked");
}

#[test]
fn a_pass_under_way_asks_only_for_what_its_steps_still_take() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    only(&mut h, "animal_fat", 0);
    only(&mut h, "log_birch", 1);
    let at = |h: &mut H, at: u8| {
        // It is counted among those alike whenever it stands at the first step.
        let hatchet = thing(h, "hatchet");
        let hatchet = sim(h).world.own(hatchet);
        let held = there(sim(h).world.bank.instances.get_mut(&hatchet));
        held.pass.at = at;
        h.steps(1);
    };
    on_smithing(&mut h, "Iron hatchet");
    at(&mut h, 3);
    let d = detail(&h);
    assert!(d.foot.button.enabled, "quenched already: {:?}", d.foot);
    assert!(
        d.steps
            .iter()
            .all(|s| !s.missing && s.need.source.is_some())
    );
    // From the start, the one log is for the first of two fires.
    give(&mut h, "animal_fat", 9);
    at(&mut h, 0);
    let d = detail(&h);
    let lacks: Vec<_> = d.steps.iter().map(|s| s.missing).collect();
    assert_eq!(lacks, [false, false, false, true, false]);
    assert!(d.steps[3].need.source.is_some() && !d.foot.button.enabled);
    assert_eq!(d.foot.first, "Needs 2 fuel");
}

#[test]
fn a_cook_is_sent_to_the_shop_for_fat_not_to_a_recipe_that_takes_it() {
    let mut h = in_the_world();
    skilled(&mut h, 8);
    let content = sim(&mut h).content.clone();
    for (id, _) in content.skills.iter() {
        sim(&mut h).world.skills[usize::from(id.0)] = Pts::points(50);
    }
    // The menu shows the pages that opened.
    h.wait(0.1);
    on_smithing(&mut h, "Iron hatchet");
    let source = detail(&h).steps[2].need.source.clone().unwrap();
    assert_eq!(source.page, "shop");
}

#[test]
fn the_header_names_no_wrong_thing_while_a_tool_is_restored_in_a_pass() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    wear(&mut h, "file", 5);
    on_smithing(&mut h, "Iron hatchet");
    click_hit(&mut h, widget::BUTTON, 0);
    for _ in 0..60 {
        let Activity::Working(work) = &sim(&mut h).world.activity else {
            panic!("it stopped");
        };
        if work.upkeep > 0 {
            let name = shell(&h).view().header.active.clone().unwrap().name;
            assert_eq!(name, "Repairing a tool");
            return;
        }
        h.wait(0.5);
    }
    panic!("never restored");
}

#[test]
fn a_fight_goes_on_after_a_tool_is_brought_back() {
    let mut h = in_the_world();
    stocked(&mut h);
    let area = rules::combat::first_area(&sim(&mut h).content).unwrap();
    let engage = Command::Fight(FightCmd::Engage {
        area,
        creature: None,
    });
    sim(&mut h).apply(&engage).unwrap();
    wear(&mut h, "saw", 6);
    on_smithing(&mut h, "Iron saw");
    click_hit(&mut h, widget::BUTTON, 0);
    let working = matches!(sim(&mut h).world.activity, Activity::Working(_));
    assert!(working);
    h.wait(8.0);
    let fights = matches!(sim(&mut h).world.activity, Activity::Fighting(_));
    assert!(fights, "{:?}", sim(&mut h).world.activity);
    assert_eq!(shell(&h).view().header.stopped, None);
}

#[test]
fn at_the_limit_it_says_what_to_raise() {
    let mut h = in_the_world();
    skilled(&mut h, 20);
    stocked(&mut h);
    let hatchet = thing(&mut h, "hatchet");
    let held = sim(&mut h).world.bank.instances.get_mut(&hatchet);
    let held = held.unwrap();
    (held.ql, held.best) = (Ql(900_000), Ql(900_000));
    on_smithing(&mut h, "Iron hatchet");
    let d = detail(&h);
    assert!(!d.foot.button.enabled);
    assert!(d.foot.first.ends_with("the best you can do now"));
    assert_eq!(d.foot.second, "Raise Blacksmithing to go higher.");
    assert_eq!(d.effect, "", "no better than it is");
    let row = view(&h).things.into_iter().find(|t| t.selected).unwrap();
    assert_eq!(row.note, "At your limit");
}

#[test]
fn a_worn_tool_goes_back_to_its_best_with_no_skill_and_the_work_goes_on() {
    let mut h = in_the_world();
    stocked(&mut h);
    let pickaxe = wear(&mut h, "pickaxe", 3);
    open(&mut h, "woodcutting");
    click_hit(&mut h, widget::CARD, 0);
    on_smithing(&mut h, "Iron pickaxe");
    // The skill is too low to raise it: only its best can be chosen.
    let d = detail(&h);
    assert_eq!((&*d.ql, d.best.as_deref()), ("3.00", Some("best 10.00")));
    let open: Vec<Aim> = d.aims.iter().filter(|a| a.1.enabled).map(|a| a.0).collect();
    assert_eq!(open, [Aim::Best]);
    // One that is off isn't said to do something on a click.
    for ((_, aim), n) in d.aims.iter().zip(item::AIM..) {
        let (x, y) = hit_px(&h, widget::BUTTON, n).unwrap();
        h.point(x, y);
        h.steps(1);
        assert_eq!(shell(&h).view().hint.is_empty(), !aim.enabled, "{aim:?}");
    }
    assert!(d.aims[4].1.lit);
    assert!(d.foot.button.enabled, "{:?}", d.foot);
    assert!(d.foot.first.starts_with("Quality 10.00 in about "));
    assert_eq!(d.foot.second, "Uses 2 lumps");
    click_hit(&mut h, widget::BUTTON, 0);
    let head = shell(&h).view().header.active.clone().unwrap();
    assert_eq!(head.name, "Repairing iron pickaxe");
    assert_eq!(detail(&h).motion, Some(Motion::Fit));
    assert_eq!(detail(&h).foot.first, "Repairing to quality 10.00");
    h.wait(12.5);
    // As good as new it has nothing to remember: it is counted, and found by its item.
    assert!(
        !sim(&mut h)
            .world
            .bank
            .instances
            .own()
            .contains_key(&pickaxe)
    );
    let pickaxe = thing(&mut h, "pickaxe");
    let whole = sim(&mut h).world.bank.instances[&pickaxe].clone();
    assert_eq!((whole.ql, whole.best), (Ql(100_000), Ql(100_000)));
    assert_eq!(count(&mut h, "lump_iron"), 398);
    // The character is back at the wood, and nothing went wrong.
    let head = shell(&h).view().header.clone();
    assert_eq!(head.active.unwrap().action.as_deref(), Some("fell_birch"));
    assert_eq!(head.stopped, None);
    let toasts = &shell(&h).view().toasts;
    let said = "Iron pickaxe is repaired to quality 10.00";
    assert!(toasts.iter().any(|t| t.text == said), "{toasts:?}");
}

#[test]
fn one_forecast_covers_the_way_back_and_the_way_up() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    let hatchet = wear(&mut h, "hatchet", 4);
    on_smithing(&mut h, "Iron hatchet");
    click_hit(&mut h, widget::BUTTON, item::AIM);
    let d = detail(&h);
    assert_eq!(d.goal, 15 * Ql::SCALE, "five over its best");
    assert!(d.foot.second.starts_with("Uses 2 lumps, "), "{:?}", d.foot);
    assert!(
        d.pass.contains("repaired to quality 10.00 first"),
        "{}",
        d.pass
    );
    click_hit(&mut h, widget::BUTTON, 0);
    until_idle(&mut h, 1_500);
    let held = &sim(&mut h).world.bank.instances[&hatchet];
    assert!(held.ql >= Ql(150_000) && held.best == held.ql, "{held:?}");
    // At its best there is nothing to go back to.
    let d = detail(&h);
    assert_eq!((d.best, d.aims.len()), (None, 4));
}

#[test]
fn a_crude_tool_gets_back_to_its_best_and_no_better() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    let content = sim(&mut h).content.clone();
    let (crude, _) = there(content.items.find("crude_saw"));
    sim(&mut h).world.grant(&content, crude, 1, Ql(50_000));
    on_smithing(&mut h, "Stone saw");
    let d = detail(&h);
    assert!(d.steps.is_empty() && d.aims.is_empty() && d.start.is_none());
    assert_eq!(d.foot.first, "It can't get any better than this");
    assert_eq!((d.goal, d.effect.as_str()), (50_000, ""));
    wear(&mut h, "crude_saw", 3);
    h.steps(1);
    let d = detail(&h);
    assert_eq!(d.foot.first, "Needs any stone");
    give(&mut h, "rock_shard", 1);
    h.steps(1);
    click_hit(&mut h, widget::BUTTON, 0);
    until_idle(&mut h, 9);
    let d = detail(&h);
    assert_eq!(d.ql, "5.00");
    // What it is of slows the work, and the sheet leads to a better one.
    assert_eq!(d.metal.as_deref(), Some("Stone: 10% slower"));
    assert_eq!(there(d.better).label, "Make an iron saw");
    click_hit(&mut h, widget::BUTTON, 0);
    h.steps(1);
    let PageView::Workbench(bench) = &shell(&h).view().page else {
        panic!("no recipes");
    };
    let shown = there(bench.detail.as_ref());
    assert_eq!(shown.name, "Iron saw");
}

#[test]
fn the_bank_says_the_best_and_opens_the_tab_on_the_thing() {
    let mut h = in_the_world();
    stocked(&mut h);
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
    let labels = |h: &H| -> Vec<String> {
        let buttons = bank(h).detail.unwrap().buttons;
        buttons.into_iter().map(|b| b.label).collect()
    };
    // Before it are the bundle's, which stands for the two sales, Sell lower and Lock.
    assert_eq!(labels(&h)[3..], ["Upgrade"], "one button for it");
    click_hit(&mut h, widget::BUTTON, 4);
    assert_eq!(detail(&h).name, "Iron saw");
    // At its best the sheet has no such line; what nothing wears, no button.
    open(&mut h, "bank");
    let at = slot(&h, "hatchet");
    click_hit(&mut h, widget::SLOT, at);
    assert_eq!(best(&h), None);
    let at = slot(&h, "log_birch");
    click_hit(&mut h, widget::SLOT, at);
    assert_eq!(labels(&h).len(), 3);
}

#[test]
fn a_worn_tool_is_a_tool_to_the_shop() {
    let mut h = in_the_world();
    let crude = |h: &mut H| {
        open(h, "shop");
        let PageView::Shop(view) = &shell(h).view().page else {
            panic!("no shop");
        };
        view.offers.iter().any(|o| o.name == "Stone pickaxe")
    };
    let pickaxe = wear(&mut h, "pickaxe", 1);
    assert!(!crude(&mut h));
    sim(&mut h).world.bank.instances.remove(&pickaxe);
    assert!(crude(&mut h), "the way out");
}

#[test]
fn the_sheets_switch_keeping_gear_up_and_lead_to_the_upgrade_tab() {
    let mut h = in_the_world();
    wear(&mut h, "saw", 7);
    open(&mut h, "tools");
    let kit = |h: &H| match &shell(h).view().page {
        PageView::Kit(view) => (**view).clone(),
        other => panic!("no list of tools: {other:?}"),
    };
    assert!(kit(&h).upkeep.switch.lit, "on in a new world");
    click_hit(&mut h, widget::BUTTON, UPKEEP);
    assert!(sim(&mut h).world.settings.no_upkeep);
    let switch = kit(&h).upkeep.switch;
    assert_eq!((switch.lit, &*switch.label), (false, "Auto-repair: off"));
    assert_eq!(shell(&h).view().hint, "Click to turn auto-repair on or off");
    // Its row says both qualities, and has the way to the tab.
    let at = kit(&h).rows.iter().position(|row| row.id == "saw");
    click_hit(&mut h, widget::RECIPE, nth(there(at)));
    let held = kit(&h).detail.unwrap().held.unwrap();
    assert_eq!(
        (&*held.ql, held.best.as_deref()),
        ("7.00", Some("best 10.00"))
    );
    click_hit(&mut h, widget::BUTTON, UPGRADE);
    assert_eq!(detail(&h).name, "Iron saw");
    open(&mut h, "arms");
    assert!(!sheet(&h).upkeep.switch.lit, "the same switch");
    click_hit(&mut h, widget::BUTTON, UPGRADE);
    assert_eq!(detail(&h).name, "Iron shortsword");
}

#[test]
fn the_away_report_says_what_got_better() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    on_smithing(&mut h, "Iron hatchet");
    let before = detail(&h).ql_raw;
    click_hit(&mut h, widget::BUTTON, 0);
    h.show_debug(cheats::AWAY_1H);
    h.wait(1.0);
    let modal = shell(&h).view().modal.clone().expect("the report");
    let ModalBody::Away(away) = &modal.body else {
        panic!("{modal:?}")
    };
    let first = &away.sections[0];
    assert_eq!((&*first.id, &*first.title), ("upgraded", "Upgraded"));
    assert_eq!(first.rows[0].name, "Iron hatchet");
    assert_eq!(first.rows[0].raw.0, i64::from(before));
    assert!(first.rows[0].raw.1 > first.rows[0].raw.0);
    assert!(away.headline.starts_with("Upgrading "), "{away:?}");
}

#[test]
fn the_away_report_names_the_work_and_what_was_brought_back() {
    let mut h = in_the_world();
    stocked(&mut h);
    wear(&mut h, "pickaxe", 3);
    open(&mut h, "woodcutting");
    click_hit(&mut h, widget::CARD, 0);
    on_smithing(&mut h, "Iron pickaxe");
    click_hit(&mut h, widget::BUTTON, 0);
    h.show_debug(cheats::AWAY_1H);
    h.wait(1.0);
    let modal = shell(&h).view().modal.clone().expect("the report");
    let ModalBody::Away(away) = &modal.body else {
        panic!("{modal:?}")
    };
    assert_eq!(away.headline, "Birch tree");
    assert!(away.summary.iter().any(|line| line.contains("Attempts: ")));
    let rows = away.sections[0].rows.iter();
    let rows: Vec<_> = rows.map(|r| (&*r.name, &*r.value, &*r.note)).collect();
    assert_eq!(rows[0].0, "Iron pickaxe");
    assert_eq!((rows[0].1, rows[0].2), ("Repaired", "+7.00"));
}

#[test]
fn a_worn_tool_with_no_lump_leads_to_one_or_is_upgraded_as_it_is() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    stocked(&mut h);
    only(&mut h, "lump_iron", 0);
    let hatchet = wear(&mut h, "hatchet", 7);
    on_smithing(&mut h, "Iron hatchet");
    let d = detail(&h);
    assert_eq!(d.foot.first, "Needs any lump");
    assert!(!d.foot.button.enabled && d.foot.warns[0]);
    let lack = there(d.foot.lack);
    assert_eq!(there(lack.source).page, "smithing");
    click_hit(&mut h, widget::NEED, lack.hit);
    let PageView::Workbench(bench) = &shell(&h).view().page else {
        panic!("not where lumps are smelted");
    };
    assert_eq!(bench.tab, 0);
    // A scratch keeps nothing back, as the rules have it.
    let held = there(sim(&mut h).world.bank.instances.get_mut(&hatchet));
    held.ql = Ql(98_800);
    on_smithing(&mut h, "Iron hatchet");
    let d = detail(&h);
    assert!(
        d.foot.button.enabled && d.foot.lack.is_none(),
        "{:?}",
        d.foot
    );
    assert!(d.pass.starts_with("Quality goes up after"), "{}", d.pass);
    click_hit(&mut h, widget::BUTTON, item::AIM + 4);
    let d = detail(&h);
    assert!(!d.foot.button.enabled && d.foot.lack.is_some(), "its best");
}

#[test]
fn every_word_of_the_tab_is_whole_for_every_thing() {
    for (level, page) in [(1, "smithing"), (50, "smithing"), (50, "carpentry")] {
        let mut h = in_the_world();
        skilled(&mut h, level);
        if level > 1 {
            stocked(&mut h);
        }
        open(&mut h, page);
        let tab = upgrade_tab(&h);
        click_hit(&mut h, widget::TAB, tab);
        let all = view(&h).things;
        for thing in all {
            if let Some(shell) = h.screen_mut::<Shell>() {
                shell.ui_mut().upgrade.picked = thing.instance;
            }
            h.leave_pointer();
            assert_eq!(detail(&h).name, thing.name);
            for run in h.game().buffer().texts() {
                assert!(
                    !run.cut && !run.text.contains('…'),
                    "{}: {:?}",
                    thing.name,
                    run.text
                );
            }
        }
    }
}

/// Every station built, each at quality 40, and what they take (ticket 0746).
fn built(h: &mut H) {
    if let Some(shell) = h.screen_mut::<Shell>() {
        cheats::run(shell.session_mut(), cheats::HOMESTEAD_TOP);
    }
    h.steps(1);
}

#[test]
fn a_station_is_upgraded_from_its_tray_and_from_the_stations_tab() {
    let mut h = in_the_world();
    skilled(&mut h, 60);
    built(&mut h);
    let page = game::shell::intent::PageRef::Homestead;
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.ui_mut().page = page.clone();
        shell.ui_mut().homestead.pick("forge");
    }
    h.leave_pointer();
    let up = game::pages::homestead::item::UPGRADE;
    click_hit(&mut h, widget::HOMESTEAD, up);
    let named = detail(&h).name;
    assert!(named.ends_with("forge"), "{named}");
    assert_eq!(detail(&h).ql, "40.00");
    assert!(
        detail(&h).effect.starts_with("At quality"),
        "{}",
        detail(&h).effect
    );
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(detail(&h).foot.progress.is_some());
    assert!(view(&h).things.iter().any(|row| row.progress.is_some()));
    let action = sim(&mut h).world.activity.action();
    let def = there(action.map(|a| sim(&mut h).content.actions.get(a).clone()));
    assert!(def.upgrades.is_some(), "{}", def.id);
    // The tray says so meanwhile.
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.ui_mut().page = page;
    }
    h.leave_pointer();
    let PageView::Homestead(yard) = &shell(&h).view().page else {
        panic!("not the homestead");
    };
    let tray = there(yard.trays.iter().find(|t| t.id == "forge"));
    assert_eq!(tray.note, "Upgrading, quality 40.00");
}

#[test]
fn every_word_of_the_tab_is_whole_for_every_station() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = in_the_world();
    skilled(&mut h, 60);
    open(&mut h, "masonry");
    let tab = upgrade_tab(&h);
    click_hit(&mut h, widget::TAB, tab);
    assert_eq!(
        view(&h).empty.as_deref(),
        Some("Nothing to upgrade yet. Build a station first.")
    );
    built(&mut h);
    let all = view(&h).things;
    assert!(all.len() > 5, "{all:?}");
    for thing in all {
        if let Some(shell) = h.screen_mut::<Shell>() {
            shell.ui_mut().upgrade.station = thing.station;
        }
        h.leave_pointer();
        let told = detail(&h);
        assert_eq!(told.name, thing.name);
        assert!(told.steps.iter().all(|s| s.need.source.is_some()));
        for run in h.game().buffer().texts() {
            let whole = !run.cut && !run.text.contains('…');
            assert!(whole, "{}: {:?}", thing.name, run.text);
        }
    }
}

/// The place of the guide's chain that begins with `goal`.
fn chain_of(goal: &str) -> usize {
    let at = guide::CHAINS.iter().position(|c| c[0].id == goal);
    at.unwrap_or_else(|| panic!("no {goal}"))
}

#[test]
fn once_the_skill_is_there_the_guide_asks_for_a_first_upgrade() {
    let mut h = in_the_world();
    if let Some(shell) = h.screen_mut::<Shell>() {
        let kept = &mut shell.ui_mut().guide.kept;
        kept.chain = chain_of("upgrade");
        // Else it told of that after this chain.
        kept.book = guide::Told::Opened;
    }
    let note = |h: &H| shell(h).view().guide.clone();
    // The knife blade before it asks for the same level.
    skilled(&mut h, 3);
    h.steps(guide::DONE_TICKS + 2);
    assert_eq!(note(&h).unwrap().id, "upgrade");
    // It says what to do, whole: a step has nothing to work with yet.
    let lines = |h: &mut H| {
        let how = note(h).unwrap().how;
        h.steps(120);
        let lines = h.game().buffer().texts().iter();
        let lines = lines
            .map(|run| run.text.trim())
            .filter(|line| line.len() > 9 && how.contains(line));
        lines.map(str::to_owned).collect::<Vec<_>>()
    };
    // Two lines: under them is the bar of how many steps are done.
    let lacks = ["In Upgrade, click the lit", "step to get more."];
    assert_eq!(lines(&mut h), lacks);
    click_hit(&mut h, widget::GUIDE, guide::item::GO);
    // What lacks lights up first, then Start.
    let lit = |h: &H| note(h).unwrap().target.map(|t| (t.widget, t.item));
    assert_eq!(
        lit(&h),
        Some((widget::NEED.0, detail(&h).steps[2].need.hit))
    );
    stocked(&mut h);
    h.steps(1);
    assert_eq!(lit(&h), Some((widget::BUTTON.0, 0)));
    let start = ["Go to Smithing, open", "Upgrade and click Start."];
    assert_eq!(lines(&mut h), start);
    click_hit(&mut h, widget::BUTTON, 0);
    for _ in 0..90 {
        h.wait(1.0);
    }
    // Then only that work goes on while the player is away.
    assert_eq!(note(&h).unwrap().id, "leave");
}

/// Of a list of hundreds only the rows in sight get their words: wherever it is
/// scrolled to, each of those has all of them, and a click picks the thing named.
#[test]
fn a_long_list_has_the_words_of_all_that_is_in_sight() {
    let mut h = in_the_world();
    skilled(&mut h, 50);
    let content = sim(&mut h).content.clone();
    let tools = content.items.iter().filter(|(_, d)| d.tool.is_some());
    for (item, _) in tools {
        sim(&mut h)
            .world
            .grant(&content, item, 1, Ql(20 * Ql::SCALE));
    }
    open(&mut h, "smithing");
    let tab = upgrade_tab(&h);
    click_hit(&mut h, widget::TAB, tab);
    let count = view(&h).things.len();
    assert!(count > 100 || !game::has_private_files(), "{count}");
    let mut named = 0;
    let mut first = 0;
    while first < count {
        if let Some(shell) = h.screen_mut::<Shell>() {
            let ui = shell.ui_mut();
            let at = u16::try_from(first).unwrap_or(u16::MAX);
            ui.scrolls.insert(ui.page.clone(), at);
        }
        // A click where the last one was, on another thing now, counts only after a while.
        h.steps(2 * pointing::WAIT);
        let window = shell(&h).view().scroll;
        let (from, shown) = (usize::from(window.first), usize::from(window.shown));
        assert!(shown > 3, "{window:?}");
        let things = view(&h).things;
        assert_eq!(things.len(), count);
        for row in &things[from..(from + shown).min(count)] {
            let id = there(row.instance);
            let item = there(sim(&mut h).world.bank.instances.get(&id)).item;
            let name = &content.text[&format!("item.{}", content.items.get(item).id)];
            assert_eq!(row.name, *name);
            assert!(!row.ql.is_empty() && !row.note.is_empty(), "{row:?}");
            named += 1;
        }
        let last = (from + shown).min(count) - 1;
        click_hit(&mut h, widget::RECIPE, nth(last));
        assert_eq!(detail(&h).name, things[last].name);
        first += shown;
    }
    assert!(named >= count, "{named} of {count}");
}
