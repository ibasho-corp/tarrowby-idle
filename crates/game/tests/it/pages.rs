//! The skill pages through the Harness: the gathering pages show cards,
//! the crafting pages a workbench with its detail; a click on a card
//! starts it and a second stops it, the header's active strip following;
//! a click on a recipe picks it and its button starts it. Every check
//! reads the shell's view or its hits, never its cells. Plus a golden of
//! each layout's view, on the rules' tiny content.

use std::path::Path;

use game::pages::almanac::Entry;
use game::pages::{cards, workbench};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::state::UiState;
use game::skin::widget;
use game::text::Text;
use game::view::sidebar::RowKind;
use game::view::{PageView, ShellView};
use rules::Sim;
use rules::content::fixtures;
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::WidgetKey;

use crate::in_the_world as shell;

/// The game in the Harness.
type H = Harness<game::Data>;

/// The shell's view in `h`.
fn view(h: &H) -> ShellView {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
        .view()
        .clone()
}

/// The centre pixel of `widget`'s hit `item` in the frame shown.
fn hit_px(h: &H, widget: WidgetKey, item: usize) -> Option<(i32, i32)> {
    h.game()
        .buffer()
        .hits()
        .iter()
        .find(|hit| hit.widget == widget && hit.item as usize == item)
        .map(|hit| (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2))
}

/// Clicks `widget`'s hit `item`.
fn click(h: &mut H, widget: WidgetKey, item: usize) {
    let (x, y) = hit_px(h, widget, item)
        .unwrap_or_else(|| panic!("no hit {widget:?} {item}: {:?}", view(h).page));
    h.click(x, y);
}

/// Opens page `id` by its sidebar row.
fn open(h: &mut H, id: &str) {
    let row = view(h)
        .sidebar
        .rows
        .iter()
        .position(|r| r.id == id)
        .unwrap_or_else(|| panic!("no sidebar row {id}"));
    crate::click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
    assert_eq!(view(h).header.page, id);
}

/// The cards shown.
fn cards_of(h: &H) -> cards::CardsView {
    match view(h).page {
        PageView::Cards(v) => v,
        other => panic!("not cards: {other:?}"),
    }
}

#[test]
fn a_click_on_a_trail_follows_it_and_its_hide_opens_the_almanac() {
    let mut h = shell();
    if !game::has_private_files() {
        return;
    }
    open(&mut h, "tracking");
    click(&mut h, widget::CARD, 1);
    assert!(
        cards_of(&h).cards.iter().all(|c| !c.active),
        "its padlock holds"
    );
    click(&mut h, widget::CARD, 0);
    h.steps(2);
    let card = cards_of(&h).cards.remove(0);
    assert!(card.active);
    let header = view(&h).header.active;
    assert_eq!(header.map(|a| a.name), Some(card.name));
    let hide = card.trail.and_then(|t| t.hide.book);
    let hide = hide.unwrap_or_else(|| panic!("no book"));
    let hits = h.game().buffer().hits();
    let hit = hits
        .iter()
        .find(|hit| hit.widget == widget::ALMANAC && Entry::from_hit(hit.item) == Some(hide))
        .unwrap_or_else(|| panic!("no way to the hide"));
    let (x, y) = (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2);
    h.click(x, y);
    h.steps(2);
    assert_eq!(view(&h).header.page, "almanac");
}

/// The workbench shown.
fn bench_of(h: &H) -> workbench::WorkbenchView {
    match view(h).page {
        PageView::Workbench(v) => v,
        other => panic!("not a workbench: {other:?}"),
    }
}

#[test]
fn gathering_pages_show_cards_and_crafting_pages_a_workbench() {
    let mut h = shell();
    for id in ["woodcutting", "mining"] {
        open(&mut h, id);
        let cards = cards_of(&h);
        assert!(!cards.cards.is_empty(), "{id}");
        assert!(cards.tabs.iter().any(|t| t.current), "{id}");
        assert!(hit_px(&h, widget::CARD, 0).is_some(), "{id}");
    }
    for id in ["carpentry", "smithing"] {
        open(&mut h, id);
        let bench = bench_of(&h);
        assert!(!bench.recipes.is_empty(), "{id}");
        let detail = bench.detail.unwrap_or_else(|| panic!("{id}: no detail"));
        // A long list starts at the best that can be made now.
        let picked = bench.recipes.iter().find(|r| r.selected);
        assert_eq!(Some(&detail.action), picked.map(|r| &r.action), "{id}");
        assert!(hit_px(&h, widget::RECIPE, 0).is_some(), "{id}");
        assert!(hit_px(&h, widget::BUTTON, 0).is_some(), "{id}");
    }
}

#[test]
fn a_cards_numbers_equal_its_plan() {
    let mut h = shell();
    open(&mut h, "woodcutting");
    let shown = cards_of(&h);
    let sim = &h.screen::<Shell>().unwrap().session().sim;
    for card in &shown.cards {
        let (id, _) = sim.content.actions.find(&card.action).unwrap();
        let plan = sim.plan(id, None).unwrap();
        assert_eq!(card.plan.chance_ppb, plan.chance.0, "{}", card.action);
        assert_eq!(card.plan.steps, plan.steps, "{}", card.action);
        assert_eq!(
            card.plan.ql,
            Some((plan.ql.0.0, plan.ql.1.0)),
            "{}",
            card.action
        );
        assert_eq!(card.locked.is_some(), !plan.missing.is_empty());
    }
}

#[test]
fn a_click_starts_a_card_and_a_second_stops_it() {
    let mut h = shell();
    open(&mut h, "woodcutting");
    let first = cards_of(&h).cards[0].clone();
    assert!(first.locked.is_none(), "{first:?}");
    assert_eq!(view(&h).header.active, None);
    click(&mut h, widget::CARD, 0);
    let after = view(&h);
    let strip = after
        .header
        .active
        .clone()
        .unwrap_or_else(|| panic!("nothing runs"));
    assert_eq!(strip.action.as_deref(), Some(first.action.as_str()));
    assert!(cards_of(&h).cards[0].active);
    h.steps(30);
    let progress = cards_of(&h).cards[0].progress;
    assert!(
        matches!(progress, Some((done, _)) if done > 0),
        "{progress:?}"
    );
    click(&mut h, widget::CARD, 0);
    assert_eq!(view(&h).header.active, None);
    assert!(!cards_of(&h).cards[0].active);
}

#[test]
fn a_click_on_a_tab_shows_it() {
    let mut h = shell();
    // Smithing hosts smelting and blacksmithing, each on its own tab.
    open(&mut h, "smithing");
    let before = bench_of(&h);
    assert!(before.tabs.len() >= 2, "{:?}", before.tabs);
    assert!(before.tabs[0].current);
    click(&mut h, widget::TAB, 1);
    let after = bench_of(&h);
    assert_eq!(after.tab, 1);
    assert!(after.tabs[1].current);
    assert_eq!(after.selected, Some(0));
    assert_ne!(after.recipes, before.recipes);
}

#[test]
fn a_recipe_is_picked_by_a_click_and_its_button_starts_it() {
    let mut h = shell();
    open(&mut h, "carpentry");
    let bench = bench_of(&h);
    if bench.recipes.len() > 1 {
        click(&mut h, widget::RECIPE, 1);
        let picked = bench_of(&h);
        assert_eq!(picked.selected, Some(1));
        assert_eq!(picked.detail.unwrap().action, bench.recipes[1].action);
        click(&mut h, widget::RECIPE, 0);
    }
    let detail = bench_of(&h).detail.unwrap();
    assert!(detail.button.enabled, "{detail:?}");
    click(&mut h, widget::BUTTON, 0);
    let strip = view(&h)
        .header
        .active
        .unwrap_or_else(|| panic!("nothing runs"));
    assert_eq!(strip.action.as_deref(), Some(detail.action.as_str()));
    let running = bench_of(&h).detail.unwrap();
    assert!(running.active);
    click(&mut h, widget::BUTTON, 0);
    assert_eq!(view(&h).header.active, None);
}

/// `view` as pretty RON, against the golden `tests/views/<name>.ron`
/// (written again with `UPDATE_VIEWS=1`).
fn golden<T: serde::Serialize>(name: &str, view: &T) {
    let pretty = ron::ser::PrettyConfig::default().new_line("\n");
    let text = ron::ser::to_string_pretty(view, pretty).unwrap_or_else(|e| panic!("{e}")) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/views/{name}.ron"));
    if std::env::var_os("UPDATE_VIEWS").is_some() {
        std::fs::write(&path, &text).unwrap_or_else(|e| panic!("{e}"));
    }
    let golden = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; write it with UPDATE_VIEWS=1 and read it",
            path.display()
        )
    });
    assert_eq!(text, golden.replace("\r\n", "\n"));
}

/// The rules' tiny world, a few attempts of felling birch in, on its
/// page's tab `tab`.
fn tiny_world(tab: u8) -> (Sim, UiState) {
    let mut sim = Sim::new(fixtures::tiny(), 1);
    let (fell, _) = sim
        .content
        .actions
        .find("fell_birch")
        .unwrap_or_else(|| panic!("no fell_birch"));
    let start = rules::Command::Start {
        action: fell,
        target: None,
        until: rules::state::Until::Forever,
    };
    sim.apply_to(&start, &mut rules::event::Discard)
        .unwrap_or_else(|e| panic!("{e:?}"));
    sim.apply_to(
        &rules::Command::Advance { steps: 1_000 },
        &mut rules::event::Discard,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let mut ui = UiState::on(PageRef::Page("woodland".to_owned()));
    ui.tabs.insert(ui.page.clone(), tab);
    (sim, ui)
}

#[test]
fn the_cards_view_is_its_golden() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let (sim, ui) = tiny_world(0);
    let text = Text::over(&ctx, &sim.content.text);
    golden("cards_woodland", &cards::build(&sim, &ui, &text));
}

#[test]
fn the_workbench_view_is_its_golden() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let (mut sim, ui) = tiny_world(1);
    // Oak is sawn by who can fell it.
    let felling = sim.content.skills.find("woodcutting");
    let (felling, _) = felling.unwrap_or_else(|| panic!("no woodcutting"));
    sim.world.skills[usize::from(felling.0)] = rules::Pts::points(10);
    let text = Text::over(&ctx, &sim.content.text);
    golden(
        "workbench_woodland_saw",
        &workbench::build(&sim, &ui, &text),
    );
}

#[test]
fn no_word_of_a_page_is_cut_short() {
    let mut h = shell();
    h.show_debug("cheat_kit_slice");
    h.steps(2);
    for row in 0..view(&h).sidebar.rows.len() {
        if view(&h).sidebar.rows[row].kind == RowKind::Group {
            continue;
        }
        crate::click_hit(
            &mut h,
            widget::SIDEBAR,
            u32::try_from(row).unwrap_or(u32::MAX),
        );
        let page = view(&h).header.page;
        for tab in 0..8 {
            if tab > 0 && hit_px(&h, widget::TAB, tab).is_none() {
                break;
            }
            if tab > 0 {
                click(&mut h, widget::TAB, tab);
            }
            let words = h.game().buffer().texts();
            let cut = words.iter().find(|run| run.text.ends_with('…'));
            let cut = cut.map(|run| run.text.as_str());
            assert_eq!(cut, None, "{page}, tab {tab}");
        }
    }
}

#[test]
fn what_work_needs_is_not_said_to_be_only_for_sale() {
    let content = game::content_files::build(&game::game().bundle()).unwrap();
    let mut wrong = Vec::new();
    for (item, def) in content.items.iter() {
        let about = content.text.get(&format!("item.{}.about", def.id));
        if !about.is_some_and(|t| t.ends_with("an be sold.")) {
            continue;
        }
        let takes = |input: &rules::content::kinds::action::Input| {
            use rules::content::kinds::action::Input::{Item, Tag};
            match input {
                Item { item: i, .. } => *i == item,
                Tag { tag, .. } => def.tags.contains(tag),
            }
        };
        let used = content
            .actions
            .iter()
            .find(|(_, a)| a.inputs.iter().any(takes));
        wrong.extend(used.map(|(_, a)| format!("{} in {}", def.id, a.id)));
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_new_player_is_never_sent_to_a_page_the_menu_lacks() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let sim = Sim::new(ctx.game.own.clone(), 1);
    for (item, def) in sim.content.items.iter() {
        let Some(place) = game::pages::source(&sim, &[item]) else {
            continue;
        };
        if let Some((_, page)) = sim.content.pages.find(&place.page) {
            let shown = game::view::sidebar::listed(&sim, page);
            assert!(shown, "{} from {}", def.id, place.page);
        }
    }
    let meat = sim.content.items.find("raw_meat").unwrap().0;
    let place = game::pages::source(&sim, &[meat]).unwrap();
    assert_eq!(place.page, "combat");
}

#[test]
fn a_load_takes_the_logs_of_the_quality_picked() {
    use rules::settings::SettingCmd;
    use rules::state::Pick;
    use rules::units::{Band, Ql};
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(ctx.game.own.clone(), 1);
    let content = sim.content.clone();
    // The public files have no pile.
    let Some((pile, _)) = content.actions.find("pile_small") else {
        return;
    };
    sim.world.skills.fill(rules::Pts::points(50));
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    sim.world.bank.stacks.clear();
    for (item, ql) in [
        ("log_birch", 10),
        ("log_birch", 45),
        ("log_alder", 70),
        ("dirt", 50),
    ] {
        let (item, _) = content.items.find(item).unwrap();
        sim.world.grant(&content, item, 60, Ql(ql * Ql::SCALE));
    }
    for (pick, ql) in [
        (Pick::Best, 70),
        (Pick::Worst, 10),
        (Pick::Only(Band(2)), 45),
        (Pick::Only(Band(3)), 70),
    ] {
        let set = SettingCmd::Pick { action: pile, pick };
        sim.apply_to(&rules::Command::Setting(set), &mut rules::event::Discard)
            .unwrap();
        // Dirt has one quality only.
        let plan = sim.plan(pile, None).unwrap();
        assert_eq!(plan.takes[0].ql, Ql(ql * Ql::SCALE), "{pick:?}");
    }
}
