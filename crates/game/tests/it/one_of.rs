//! The same work on several materials is one entry of the list (ticket 0768): Planks,
//! whose sheet is that of one wood, by the mouse; and the window that picks it (0769).

use game::pages::workbench::WorkbenchView;
use game::pages::{Place, running};
use game::shell::modal::hit;
use game::shell::{Shell, guide};
use game::skin::widget;
use game::view::PageView;
use game::view::overlay::{AllowView, ModalBody};
use rules::{Pts, Sim};

use crate::{H, click_hit, in_the_world};

const PLANKS: [&str; 3] = ["saw_plank_birch", "saw_plank_pine", "saw_plank_oak"];

/// What has to be there.
fn there<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("not there"))
}

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &mut H) -> &mut Sim {
    &mut shell(h).session_mut().sim
}

/// A world with every trade at `level` and `n` of each of `logs`.
fn world(level: u32, logs: &[(&str, u32)]) -> H {
    let mut h = in_the_world();
    let sim = sim(&mut h);
    let content = sim.content.clone();
    sim.world.skills.fill(Pts::points(level));
    for (id, n) in logs {
        let (item, _) = there(content.items.find(id));
        // None but those given.
        sim.world.bank.stacks.retain(|key, _| key.item != item);
        let ql = content.tuning.combat.drop_ql;
        sim.world.grant(&content, item, *n, ql);
    }
    h.steps(1);
    h
}

/// Follows a link to the work `action` of Carpentry's first tab.
fn go(h: &mut H, action: &str) {
    let place = Place {
        page: "carpentry".to_owned(),
        tab: 0,
        action: action.to_owned(),
    };
    let sim = sim(h).clone();
    guide::go_to(shell(h).ui_mut(), &sim, &place);
    h.steps(1);
}

/// Opens Carpentry from the sidebar.
fn open(h: &mut H) {
    let rows = &shell(h).view().sidebar.rows;
    let row = (0..).zip(rows).find(|(_, r)| r.id == "carpentry");
    let (row, _) = row.unwrap_or_else(|| panic!("no Carpentry"));
    click_hit(h, widget::SIDEBAR, row);
}

fn bench(h: &mut H) -> WorkbenchView {
    match &shell(h).view().page {
        PageView::Workbench(view) => view.clone(),
        other => panic!("no workbench: {other:?}"),
    }
}

/// The wood of the row, of the sheet, and of the work.
fn woods(h: &mut H) -> [String; 3] {
    let view = bench(h);
    let mut rows = view.recipes.iter().filter(|r| r.name == "Planks");
    let row = rows.next().unwrap_or_else(|| panic!("no Planks"));
    assert!(rows.next().is_none(), "one row of them");
    let sheet = view.detail.map_or_default(|d| d.action);
    let sim = sim(h);
    let run = running(sim).map(|(a, _)| sim.content.actions.get(a).id.clone());
    [row.action.clone(), sheet, run.unwrap_or_default()]
        .map(|id| id.trim_start_matches("saw_plank_").to_owned())
}

/// Clicks the sheet's Start.
fn start(h: &mut H) {
    click_hit(h, widget::BUTTON, 0);
}

#[test]
fn planks_are_one_row_and_a_link_opens_them_on_its_wood() {
    let mut h = world(1, &[("log_birch", 20)]);
    for id in PLANKS {
        go(&mut h, id);
        let wood = id.trim_start_matches("saw_plank_");
        assert_eq!(woods(&mut h)[..2], [wood, wood]);
        let view = bench(&mut h);
        assert_eq!(view.selected, view.place(id));
        let detail = view.detail.unwrap();
        assert_eq!(detail.name.to_lowercase(), format!("{wood} planks"));
        assert_eq!(detail.button.enabled, wood == "birch", "{wood}");
    }
}

#[test]
fn a_look_at_another_wood_changes_nothing_until_start() {
    let mut h = world(50, &[("log_birch", 20), ("log_oak", 20)]);
    go(&mut h, "saw_plank_birch");
    start(&mut h);
    assert_eq!(woods(&mut h), ["birch"; 3]);
    let icon = |view: &WorkbenchView| {
        let row = view.recipes.iter().find(|r| r.name == "Planks");
        row.map(|r| (r.icon.id.clone(), r.active, r.progress.is_some()))
    };
    let birch = icon(&bench(&mut h));
    go(&mut h, "saw_plank_oak");
    h.wait(0.5);
    assert_eq!(woods(&mut h), ["oak", "oak", "birch"]);
    let view = bench(&mut h);
    assert_eq!(icon(&view), birch, "the row shows the wood in work");
    assert!(!view.detail.unwrap().active);
    start(&mut h);
    assert_eq!(woods(&mut h), ["oak"; 3]);
    assert_ne!(icon(&bench(&mut h)), birch);
}

#[test]
fn the_page_opens_on_the_wood_in_work_and_keeps_the_one_picked() {
    // As a save that saws birch, opened by a new program.
    let mut h = world(50, &[("log_birch", 20), ("log_oak", 20)]);
    let (birch, _) = sim(&mut h).content.actions.find(PLANKS[0]).unwrap();
    let begin = rules::Command::Start {
        action: birch,
        target: None,
        until: rules::state::Until::Forever,
    };
    sim(&mut h)
        .apply_to(&begin, &mut rules::event::Discard)
        .unwrap();
    open(&mut h);
    assert_eq!(woods(&mut h)[0], "birch");
    // Another recipe picked, the row stays on the wood last picked.
    go(&mut h, "saw_plank_pine");
    sim(&mut h)
        .apply_to(&rules::Command::Stop, &mut rules::event::Discard)
        .unwrap();
    go(&mut h, "carve_shaft");
    assert_eq!(woods(&mut h)[..2], ["pine", "carve_shaft"]);
}

#[test]
fn nothing_picked_the_best_open_wood_that_is_held_is_shown() {
    for (level, logs, wood) in [
        (50, &[("log_birch", 9), ("log_pine", 9)][..], "pine"),
        (1, &[("log_birch", 9), ("log_pine", 9)][..], "birch"),
        (50, &[("log_birch", 0)][..], "birch"),
    ] {
        let mut h = world(level, logs);
        go(&mut h, "carve_shaft");
        assert_eq!(woods(&mut h)[0], wood, "{level} {logs:?}");
    }
}

#[test]
fn out_of_its_logs_the_work_never_goes_on_with_another_wood() {
    let mut h = world(50, &[("log_birch", 1), ("log_oak", 20)]);
    go(&mut h, "saw_plank_birch");
    start(&mut h);
    let oak = sim(&mut h).content.items.find("log_oak").unwrap().0;
    let has = |h: &mut H| sim(h).world.bank.owns(oak);
    assert!(has(&mut h));
    h.wait(12.0);
    let [row, sheet, run] = woods(&mut h);
    assert_eq!([row, sheet], ["birch"; 2]);
    assert!(!run.contains("oak") && !run.contains("pine"), "{run}");
}

#[test]
fn a_search_lists_the_entry_with_the_wood_it_finds() {
    let mut h = world(50, &[("log_birch", 20)]);
    go(&mut h, "saw_plank_birch");
    let long = bench(&mut h).filters.is_some();
    let count = bench(&mut h).count;
    let (_, page) = sim(&mut h).content.pages.find("carpentry").unwrap();
    let page = page.clone();
    let of = game::pages::tabs(sim(&mut h), &page).swap_remove(0).1;
    let planks = of.iter().filter(|&&a| {
        let content = &sim(&mut h).content;
        content.actions.get(a).one_of.as_deref() == Some("planks")
    });
    let planks = planks.count();
    assert!(planks >= PLANKS.len());
    assert_eq!(usize::from(count), of.len() - planks + 1);
    // The list is long with the private files' recipes only.
    if !long {
        return;
    }
    for (query, wood) in [("oak pl", "oak"), ("planks", "birch")] {
        shell(&mut h).ui_mut().bench.search.query = query.to_owned();
        h.steps(1);
        assert_eq!(woods(&mut h)[0], wood, "{query}");
    }
    let bench = &mut shell(&mut h).ui_mut().bench;
    bench.search.query.clear();
    bench.can_make = true;
    h.steps(1);
    assert_eq!(woods(&mut h)[0], "birch");
}

/// The window, opened by a click on the sheet's log.
fn window(h: &mut H) -> AllowView {
    let view = bench(h);
    let line = &there(view.detail).inputs[0];
    assert!(line.need.leads(), "{line:?}");
    click_hit(h, widget::NEED, line.need.hit);
    shown(h).unwrap_or_else(|| panic!("no window"))
}

fn shown(h: &mut H) -> Option<AllowView> {
    let modal = shell(h).view().modal.clone()?;
    assert_eq!(modal.title, "Which log");
    match modal.body {
        ModalBody::Allow(view) => Some(view),
        other => panic!("{other:?}"),
    }
}

fn at(view: &AllowView, name: &str) -> usize {
    let at = view.rows.iter().position(|r| r.name == name);
    at.unwrap_or_else(|| panic!("no {name}"))
}

/// Clicks the row of `name`.
fn pick(h: &mut H, name: &str) {
    let row = at(&there(shown(h)), name);
    // A window just opened takes no click yet.
    h.wait(0.6);
    click_hit(h, widget::MODAL, hit::ROW + there(u32::try_from(row).ok()));
}

#[test]
fn the_window_lists_every_wood_with_its_level_and_picks_one() {
    let mut h = world(1, &[("log_birch", 24), ("log_oak", 0)]);
    go(&mut h, "saw_plank_birch");
    start(&mut h);
    let view = window(&mut h);
    let content = sim(&mut h).content.clone();
    let planks = content.actions.iter();
    let planks = planks.filter(|(_, a)| a.one_of.as_deref() == Some("planks"));
    assert_eq!(view.rows.len(), planks.count());
    assert!(view.scopes.is_empty() && view.rows.iter().all(|r| r.only.is_none()));
    let (birch, oak) = (&view.rows[0], &view.rows[at(&view, "Oak log")]);
    let level = |row: &game::view::overlay::AllowRow| {
        let level = row.level.clone().unwrap();
        (level.words, level.shut)
    };
    assert_eq!(birch.name, "Birch log");
    assert_eq!(level(birch), ("Carpentry 1".to_owned(), false));
    assert_eq!(level(oak), ("Carpentry 15".to_owned(), true));
    assert!(birch.need.count.contains("makes birch planks"), "{birch:?}");
    assert!(oak.need.count.starts_with("None held"), "{oak:?}");
    assert_eq!((birch.switch.lit, oak.switch.lit), (true, false));
    assert_eq!((birch.used, oak.used), (true, false));
    assert_eq!(view.about, "In work: Birch planks");
    let row = bench(&mut h).recipes.swap_remove(0);
    assert_eq!((row.name.as_str(), row.level), ("Planks", None));
    // A closed one is picked to read its sheet, and the work goes on.
    pick(&mut h, "Oak log");
    assert_eq!(shown(&mut h), None);
    assert_eq!(woods(&mut h), ["oak", "oak", "birch"]);
    let detail = bench(&mut h).detail.unwrap();
    assert_eq!(
        (detail.name.as_str(), detail.button.enabled),
        ("Oak planks", false)
    );
    let row = bench(&mut h).recipes.swap_remove(0);
    assert_eq!(row.level, None, "the entry is open");
    assert!(row.much.is_none_or(|level| level == "1"));
    let view = window(&mut h);
    assert!(view.rows[at(&view, "Oak log")].switch.lit);
    assert!(view.rows[0].used && !view.rows[0].switch.lit);
}

#[test]
fn a_log_in_the_window_leads_to_where_it_is_had() {
    let mut h = world(50, &[("log_birch", 24)]);
    go(&mut h, "saw_plank_birch");
    let view = window(&mut h);
    let oak = view.rows[at(&view, "Oak log")].need.clone();
    assert_eq!(oak.source.as_ref().map(|to| &*to.page), Some("woodcutting"));
    h.wait(0.6);
    click_hit(&mut h, widget::NEED, oak.hit);
    assert_eq!(shell(&mut h).view().header.page, "woodcutting");
    assert_eq!(shown(&mut h), None);
}
