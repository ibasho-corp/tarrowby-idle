//! A workbench with a long list of recipes, by the mouse (ticket 0412): the
//! search, what can be made, the menus, the way back, and a link to a
//! recipe the filters left out. The recipes are the tools' long list, on
//! whatever tab of the game's content it makes long.

use game::pages::bench_list::BenchMenu;
use game::pages::search::CLEAR_SEARCH;
use game::pages::workbench::{FiltersView, WorkbenchView, item};
use game::pages::{Place, tabs};
use game::shell::scroll::{self, Bar, Part};
use game::shell::{Shell, guide};
use game::skin::widget;
use game::text::Text;
use game::view::{HoverRef, PageView};

use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

/// The page and the tab the long list is on, and the ids of its recipes.
fn long_tab(h: &H) -> (String, u8, Vec<String>) {
    let sim = &shell(h).session().sim;
    let content = &sim.content;
    let all = content.pages.iter().flat_map(|(_, page)| {
        let tabs = (0u8..).zip(tabs(sim, page));
        tabs.map(|(n, (_, actions))| (page.id.clone(), n, actions))
    });
    let longest = all.max_by_key(|(.., a)| a.len());
    let (page, tab, actions) = longest.unwrap_or_else(|| panic!("no pages"));
    assert_eq!(actions.len(), game::shell::cheats::LONG_LIST_OF);
    let id = |a: &rules::ActionId| content.actions.get(*a).id.clone();
    (page, tab, actions.iter().map(id).collect())
}

/// Follows a link to `place`.
fn go_to(h: &mut H, place: &Place) {
    let sim = shell(h).session().sim.clone();
    if let Some(shell) = h.screen_mut::<Shell>() {
        guide::go_to(shell.ui_mut(), &sim, place);
    }
}

/// The game on the long list.
fn on_the_list() -> H {
    let mut h = in_the_world();
    h.show_debug("cheat_long_list");
    h.steps(1);
    let (page, tab, _) = long_tab(&h);
    let rows = &shell(&h).view().sidebar.rows;
    let row = (0..).zip(rows).find(|(_, r)| r.id == page);
    let (row, _) = row.unwrap_or_else(|| panic!("no row of {page}"));
    click_hit(&mut h, widget::SIDEBAR, row);
    click_hit(&mut h, widget::TAB, tab.into());
    h
}

fn bench(h: &H) -> WorkbenchView {
    match &shell(h).view().page {
        PageView::Workbench(view) => view.clone(),
        other => panic!("no workbench: {other:?}"),
    }
}

fn filters(h: &H) -> FiltersView {
    *bench(h).filters.unwrap_or_else(|| panic!("a short list"))
}

#[test]
fn typing_finds_a_recipe_and_a_click_reads_it() {
    let mut h = on_the_list();
    let view = bench(&h);
    assert_eq!((usize::from(view.count), view.recipes.len()), (350, 12));
    let last = view.recipes.last().unwrap().clone();
    assert!(filters(&h).clear.is_none());
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    assert!(filters(&h).searching);
    let word = last.name.split([' ', ',']).next().unwrap().to_lowercase();
    h.type_text(&word);
    assert_eq!(filters(&h).search, word);
    let found = bench(&h);
    assert!(found.count > 0 && found.count < 350, "{}", found.count);
    // A click on a row picks it, ends the typing and keeps the search.
    let row = u32::from(found.first) + 1;
    click_hit(&mut h, widget::RECIPE, row);
    let picked = bench(&h);
    assert!(!filters(&h).searching);
    assert_eq!(picked.count, found.count);
    assert_eq!(picked.detail.unwrap().action, found.recipes[1].action);
    // Nothing found says so, and one click brings everything back.
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("qqqq");
    let none = bench(&h);
    assert_eq!((none.count, none.selected), (0, None));
    assert!(none.detail.is_some(), "the sheet stays");
    assert!(filters(&h).empty.is_some());
    click_hit(&mut h, widget::BUTTON, item::CLEAR);
    let all = bench(&h);
    assert_eq!(all.count, 350);
    assert!(
        all.recipes.iter().any(|r| r.selected),
        "scrolled to the pick"
    );
}

#[test]
fn each_menu_opens_chooses_and_closes_on_a_click_elsewhere() {
    let mut h = on_the_list();
    let shown = filters(&h);
    let menus = [(item::ORDER, &shown.order), (item::USES, &shown.uses)];
    let menus = menus.iter().filter(|(_, button)| button.is_some());
    for &(button, _) in menus {
        click_hit(&mut h, widget::BUTTON, button);
        let rows = filters(&h).menu.unwrap().rows;
        assert_eq!(rows.iter().filter(|r| r.lit).count(), 1);
        // A click on what is under it only closes it.
        let before = bench(&h).selected;
        let last = bench(&h).first + 11;
        click_hit(&mut h, widget::RECIPE, last.into());
        assert!(filters(&h).menu.is_none());
        assert_eq!(bench(&h).selected, before);
        click_hit(&mut h, widget::BUTTON, button);
        click_hit(&mut h, widget::MODAL, 1);
        let now = filters(&h);
        assert!(now.menu.is_none());
        let label = match button {
            item::ORDER => now.order,
            _ => now.uses,
        };
        let label = label.unwrap();
        assert!(label.lit);
        assert_eq!(label.label, rows[1].label);
        assert!(now.clear.is_some());
        click_hit(&mut h, widget::BUTTON, item::CLEAR);
    }
    click_hit(&mut h, widget::BUTTON, item::CAN_MAKE);
    assert!(filters(&h).can_make.lit);
    assert!(bench(&h).recipes.iter().all(|r| !r.locked));
    click_hit(&mut h, widget::BUTTON, item::CAN_MAKE);
    assert_eq!(bench(&h).count, 350);
}

#[test]
fn a_link_shows_a_recipe_the_filters_left_out() {
    let mut h = on_the_list();
    let (page, tab, ids) = long_tab(&h);
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("qqqq");
    let action = ids[180].clone();
    let place = Place {
        page,
        tab,
        action: action.clone(),
    };
    go_to(&mut h, &place);
    h.steps(1);
    let view = bench(&h);
    assert_eq!((view.count, view.selected), (350, Some(180)));
    assert_eq!(view.detail.unwrap().action, action);
    assert!(hit_px(&h, widget::RECIPE, 180).is_some(), "on screen");
}

#[test]
fn another_tab_or_page_forgets_the_search_and_keeps_the_pick() {
    let mut h = on_the_list();
    let (_, tab, _) = long_tab(&h);
    let row = u32::from(bench(&h).first) + 2;
    click_hit(&mut h, widget::RECIPE, row);
    let picked = bench(&h).detail.unwrap().action;
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("qqqq");
    click_hit(&mut h, widget::TAB, u32::from(tab == 0));
    click_hit(&mut h, widget::TAB, tab.into());
    let view = bench(&h);
    assert_eq!(view.count, 350);
    assert_eq!(view.detail.unwrap().action, picked);
}

#[test]
fn the_hint_row_says_what_each_filter_does_and_why_a_row_is_dim() {
    let mut h = on_the_list();
    let hint = |h: &mut H, widget, item| {
        let (x, y) = hit_px(h, widget, item).unwrap();
        h.point(x, y);
        shell(h).view().hint.clone()
    };
    let search = hint(&mut h, widget::BUTTON, item::SEARCH);
    let can_make = hint(&mut h, widget::BUTTON, item::CAN_MAKE);
    assert!(!search.is_empty() && !can_make.is_empty() && search != can_make);
    let view = bench(&h);
    let at = view.recipes.iter().position(|r| r.locked).unwrap();
    let row = u32::from(view.first) + u32::try_from(at).unwrap();
    let why = hint(&mut h, widget::RECIPE, row);
    // Its whole name first: a long one is cut in its row.
    let own = format!("{}. {}", view.recipes[at].name, view.recipes[at].note);
    assert!(why.starts_with(&own), "{why}");
}

#[test]
fn the_hint_row_says_what_the_two_buttons_over_the_corpses_do() {
    let h = in_the_world();
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let hint = |item, enabled| {
        let mut view = shell(&h).view().clone();
        let mut butcher = game::pages::workbench::ButcherView::default();
        (butcher.all.enabled, butcher.switch.enabled) = (enabled, true);
        view.page = PageView::Workbench(WorkbenchView {
            butcher: Some(butcher),
            ..WorkbenchView::default()
        });
        view.hover = Some(HoverRef {
            widget: widget::BUTTON.0,
            item,
        });
        game::shell::hint::of(&view, &Text::of(&ctx))
    };
    let all = "Click to butcher every corpse";
    assert_eq!(hint(item::BUTCHER_ALL, true), all);
    assert_eq!(hint(item::BUTCHER_ALL, false), "", "with none it is off");
    let between = "Click to choose if you butcher between fights";
    assert_eq!(hint(item::BUTCHER, true), between);
}

#[test]
fn the_longest_names_fit_the_row_and_keep_clear_of_the_figures() {
    const LONG: &str = "Blackberry and sage wine";
    assert_eq!(LONG.len(), 24);
    let mut h = on_the_list();
    let action = bench(&h).recipes[1].action.clone();
    let row = u32::from(bench(&h).first) + 1;
    click_hit(&mut h, widget::RECIPE, row);
    // The dish by its own name, then a recipe named another way.
    for name in [LONG, "Wine of blackberry, sage"] {
        let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
        let mut content = (*sim.content).clone();
        let made = content.actions.find(&action).unwrap().1.outputs[0].item;
        let made = format!("item.{}", content.items.get(made).id);
        content.text.insert(made, LONG.to_owned());
        content
            .text
            .insert(format!("action.{action}"), name.to_owned());
        sim.content = std::sync::Arc::new(content);
        h.steps(1);
        let detail = bench(&h).detail.unwrap();
        assert_eq!(detail.makes[0].contains(LONG), name != LONG);
        let time = bench(&h).labels.time;
        let words = h.game().buffer().texts();
        let of = |what: &str| words.iter().find(|run| run.text.starts_with(what));
        let (makes, time) = (of(&detail.makes[0]).unwrap(), of(&time).unwrap());
        assert!(!makes.text.ends_with('…'), "{}", makes.text);
        let (makes, time) = (makes.rect, time.rect);
        let apart = makes.x + makes.w <= time.x || makes.y + makes.h <= time.y;
        assert!(apart, "{makes:?} {time:?}");
        // In its row and as the sheet's title.
        assert_eq!(words.iter().filter(|run| run.text == name).count(), 2);
    }
}

#[test]
fn a_link_to_another_kind_of_page_keeps_the_order_and_can_make() {
    let mut h = on_the_list();
    click_hit(&mut h, widget::BUTTON, item::CAN_MAKE);
    let place = Place {
        page: "woodcutting".to_owned(),
        tab: 0,
        action: "fell_birch".to_owned(),
    };
    go_to(&mut h, &place);
    assert!(shell(&h).ui().bench.can_make);
}

#[test]
fn the_mark_clears_the_search_alone_and_a_new_word_can_be_typed() {
    let mut h = on_the_list();
    assert!(hit_px(&h, widget::BUTTON, CLEAR_SEARCH).is_none());
    click_hit(&mut h, widget::BUTTON, item::CAN_MAKE);
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("qqqq");
    click_hit(&mut h, widget::BUTTON, CLEAR_SEARCH);
    assert!(filters(&h).search.is_empty() && filters(&h).search_clear.is_none());
    h.type_text("zz");
    let now = filters(&h);
    assert_eq!(now.search, "zz");
    assert!(now.can_make.lit, "the rest stays");
}

#[test]
fn a_press_on_the_scroll_bar_closes_an_open_menu() {
    let mut h = on_the_list();
    h.screen_mut::<Shell>().unwrap().ui_mut().bench.menu = Some(BenchMenu::Uses);
    h.steps(1);
    assert!(filters(&h).menu.is_some());
    click_hit(&mut h, widget::SCROLL, scroll::item(Bar::Page, Part::Down));
    assert!(filters(&h).menu.is_none());
}

#[test]
fn the_guide_points_at_start_though_the_picks_row_is_out_of_sight() {
    let mut h = in_the_world();
    let live = h.screen_mut::<Shell>().unwrap();
    let sim = &mut live.session_mut().sim;
    let content = sim.content.clone();
    let ql = content.tuning.combat.drop_ql;
    // The nails that come before the planks, and what those are sawn from.
    for (id, n) in [("nails", 4), ("log_birch", 20)] {
        let (item, _) = content.items.find(id).unwrap();
        sim.world.grant(&content, item, n, ql);
    }
    let planks = guide::goals().position(|g| g.id == "planks");
    live.ui_mut().guide.at = planks;
    let place = Place {
        page: "carpentry".to_owned(),
        tab: 0,
        action: "saw_plank_birch".to_owned(),
    };
    go_to(&mut h, &place);
    h.screen_mut::<Shell>().unwrap().ui_mut().bench.search.query = "cooking".to_owned();
    h.steps(1);
    assert_eq!(bench(&h).selected, None);
    let note = shell(&h).view().guide.clone().unwrap();
    assert_eq!(note.id, "planks");
    let aim = note.target.unwrap();
    assert_eq!((aim.widget, aim.item), (widget::BUTTON.0, 0));
}
