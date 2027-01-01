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
use rules::Pts;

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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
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
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(bench(&h).selected, None);
    let note = shell(&h).view().guide.clone().unwrap();
    assert_eq!(note.id, "planks");
    let aim = note.target.unwrap();
    assert_eq!((aim.widget, aim.item), (widget::BUTTON.0, 0));
}

/// The smith's Tools tab with every trade at `level`; none without the private
/// files, which have the better metals.
fn smiths_tools(level: u32) -> Option<H> {
    let mut h = in_the_world();
    let shell = h.screen_mut::<Shell>()?;
    let sim = &mut shell.session_mut().sim;
    sim.content.items.find("hatchet_steel")?;
    sim.world.skills.fill(Pts::points(level));
    h.steps(1);
    to_tools(&mut h);
    Some(h)
}

/// To the smith's tab of tools from any page.
fn to_tools(h: &mut H) {
    to_smiths(h, "tools");
}

/// To the smith's tab `id` from any page.
fn to_smiths(h: &mut H, id: &str) {
    let sidebar = |h: &H, id: &str| {
        let rows = &shell(h).view().sidebar.rows;
        let mut rows = (0..).zip(rows);
        rows.find(|(_, r)| r.id == id)
            .map_or_else(|| panic!("no such row"), |(row, _)| row)
    };
    let bank = sidebar(h, "bank");
    click_hit(h, widget::SIDEBAR, bank);
    let smithing = sidebar(h, "smithing");
    click_hit(h, widget::SIDEBAR, smithing);
    let tabs = &shell(h).view().page.tabs().to_vec();
    let mut tabs = (0..).zip(tabs);
    let tab = tabs.find(|(_, t)| t.id == id);
    let (tab, _) = tab.unwrap_or_else(|| panic!("no tab {id}"));
    click_hit(h, widget::TAB, tab);
}

/// The metal the list says it has, and the ids of its recipes.
fn listed(h: &H) -> (String, Vec<String>) {
    let label = filters(h)
        .metal
        .unwrap_or_else(|| panic!("no metals"))
        .label;
    let sim = &shell(h).session().sim;
    let ui = shell(h).ui();
    let page = sim
        .content
        .pages
        .find("smithing")
        .unwrap_or_else(|| panic!("no smithing"))
        .1;
    let at = usize::from(ui.tabs[&ui.page]);
    let tabs = tabs(sim, page);
    let text = Text::over(h.ctx(), &sim.content.text);
    let kept = game::pages::bench_list::kept(sim, &tabs[at].1, &ui.bench, &text);
    let id = |a: &rules::ActionId| sim.content.actions.get(*a).id.clone();
    (label, kept.iter().map(id).collect())
}

/// The tools of one metal are listed: of the best mostly open until the player
/// chooses, which holds on every later visit. Steel's list has no sky steel.
#[test]
fn the_smiths_tools_are_listed_by_their_metal() {
    for (level, metal) in [
        (1, "Iron"),
        // A bronze hammer and its head are open at 8, and two of steel at 20.
        (8, "Iron"),
        (14, "Bronze"),
        (20, "Bronze"),
        (30, "Steel"),
        (50, "Hard silver"),
        (100, "Sky steel"),
    ] {
        let Some(h) = smiths_tools(level) else {
            return;
        };
        assert_eq!(listed(&h).0, metal, "at {level}");
        assert!(
            filters(&h).clear.is_none(),
            "nothing was filtered by the player"
        );
        let picked = bench(&h).detail.unwrap().action;
        assert!(listed(&h).1.contains(&picked), "{picked}");
    }
    let mut h = smiths_tools(50).unwrap();
    let dredge = |ids: &[String]| ids.iter().any(|id| id == "smith_dredge");
    assert!(!dredge(&listed(&h).1), "it is not made of hard silver");
    click_hit(&mut h, widget::BUTTON, item::METAL);
    let menu = filters(&h).menu.unwrap();
    let words: Vec<&str> = menu.rows.iter().map(|r| r.label.as_str()).collect();
    let all = [
        "All metals",
        "Iron",
        "Bronze",
        "Steel",
        "Hard silver",
        "Black bronze",
        "Sky steel",
    ];
    assert_eq!(words, all);
    let shut: Vec<bool> = menu.locks.iter().map(Option::is_some).collect();
    assert_eq!(shut, [false, false, false, false, false, true, true]);
    assert!(
        menu.rows.iter().all(|r| r.enabled),
        "what is closed can be read"
    );
    click_hit(&mut h, widget::MODAL, 3);
    let (label, ids) = listed(&h);
    assert_eq!(label, "Steel");
    // The 23 recipes there are of each metal, and the dredge, made in steel alone.
    assert_eq!(ids.len(), 24);
    assert!(dredge(&ids), "{ids:?}");
    assert!(ids.iter().all(|id| !id.contains("sky")), "{ids:?}");
    assert!(bench(&h).detail.unwrap().name.starts_with("Steel"));
    // It is remembered, over another page and a rise in skill.
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.session_mut().sim.world.skills.fill(Pts::points(100));
    h.steps(1);
    to_tools(&mut h);
    assert_eq!(listed(&h).0, "Steel");
}

/// Until the player chose a metal a search looks through all of them, so nothing
/// that is there is said to be missing; with one chosen it looks through that.
#[test]
fn a_search_looks_through_every_metal_until_one_is_chosen() {
    let Some(mut h) = smiths_tools(50) else {
        return;
    };
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("bronze hatchet");
    let (label, ids) = listed(&h);
    assert_eq!(label, "All metals");
    assert!(ids.iter().any(|id| id.contains("black_bronze")), "{ids:?}");
    click_hit(&mut h, widget::BUTTON, CLEAR_SEARCH);
    assert_eq!(listed(&h).0, "Hard silver");
    click_hit(&mut h, widget::BUTTON, item::METAL);
    click_hit(&mut h, widget::MODAL, 3);
    click_hit(&mut h, widget::BUTTON, item::SEARCH);
    h.type_text("steel");
    let (_, ids) = listed(&h);
    assert!(
        !ids.is_empty() && ids.iter().all(|id| !id.contains("sky")),
        "{ids:?}"
    );
    h.type_text(" pizza");
    assert!(filters(&h).empty.is_some() && filters(&h).clear.is_some());
    click_hit(&mut h, widget::BUTTON, item::CLEAR);
    assert_eq!(
        (listed(&h).0.as_str(), listed(&h).1.len()),
        ("Hard silver", 23)
    );
}

/// A link to a recipe of another metal lists that one, and the player's own choice
/// is back on the next visit.
#[test]
fn a_link_lists_the_metal_of_its_recipe() {
    let Some(mut h) = smiths_tools(50) else {
        return;
    };
    click_hit(&mut h, widget::BUTTON, item::METAL);
    click_hit(&mut h, widget::MODAL, 1);
    let sim = &shell(&h).session().sim;
    let (sky, _) = sim.content.items.find("hatchet_head_sky_steel").unwrap();
    let place = game::pages::source::source(sim, &[sky]).unwrap();
    go_to(&mut h, &place);
    h.steps(1);
    assert_eq!(listed(&h).0, "Sky steel");
    assert_eq!(bench(&h).detail.unwrap().action, place.action);
    to_tools(&mut h);
    assert_eq!(listed(&h).0, "Iron");
}

/// Every tab of the smith's that makes its things in several metals lists them one
/// metal at a time, as Tools does, and what is of one metal alone or of none is
/// still found (ticket 0712).
#[test]
fn every_tab_of_several_metals_has_the_menu_of_metals() {
    let Some(mut h) = smiths_tools(50) else {
        return;
    };
    for (tab, first, count) in [
        ("weapons", "Steel", 15),
        ("armour", "Steel", 28),
        // Thirteen of silver (a mirror among them), and the six gems to cut for any metal.
        ("jewelry", "Silver", 19),
    ] {
        to_smiths(&mut h, tab);
        let (label, ids) = listed(&h);
        assert_eq!(
            (label.as_str(), ids.len()),
            (first, count),
            "{tab}: {ids:?}"
        );
        assert!(filters(&h).clear.is_none(), "{tab}");
        let detail = bench(&h).detail.unwrap();
        let picked = detail.action;
        assert!(ids.contains(&picked), "{tab}: {picked}");
        // One can be made of each, as on every other page that makes things (ticket 0707).
        let one = detail.one.unwrap_or_else(|| panic!("{tab}: no Make 1"));
        assert_eq!(one.label, "Make 1", "{tab}: {picked}");
    }
    // The gems to set are there with any metal, the crown with its own.
    let has = |h: &H, id: &str| listed(h).1.iter().any(|a| a == id);
    assert!(has(&h, "cut_garnet") && has(&h, "make_silver_mirror") && !has(&h, "make_crown"));
    let choose = |h: &mut H, metal: &str| {
        click_hit(h, widget::BUTTON, item::METAL);
        let rows = filters(h).menu.unwrap().rows;
        let row = rows.iter().position(|r| r.label == metal);
        let row = row.unwrap_or_else(|| panic!("no {metal}: {rows:?}"));
        click_hit(h, widget::MODAL, u32::try_from(row).unwrap());
        assert_eq!(listed(h).0, metal);
    };
    choose(&mut h, "Evenbright");
    assert!(has(&h, "cut_star_sapphire"), "a gem as the others");
    assert!(has(&h, "make_crown") && has(&h, "cut_garnet") && !has(&h, "make_silver_mirror"));
    // Iron weapons are whole: the shortsword of the blacksmith's is one of them.
    to_smiths(&mut h, "weapons");
    assert_eq!(listed(&h).0, "Steel", "no weapon is of evenbright");
    choose(&mut h, "Iron");
    let iron = [
        "assemble_shortsword",
        "smith_shortsword_blade",
        "forge_arrowhead_iron",
    ];
    assert!(iron.iter().all(|id| has(&h, id)));
    assert_eq!(listed(&h).1.len(), 16);
    choose(&mut h, "All metals");
    assert_eq!(listed(&h).1.len(), 74);
    // The choice holds on the other tabs whose things come in it.
    choose(&mut h, "Steel");
    to_smiths(&mut h, "armour");
    assert_eq!(listed(&h).0, "Steel");
}

/// The lumps of a smelter are one of each metal: a menu would hide all but one. So
/// are planks, and what is fired, sewn or carved comes in no metal at all.
#[test]
fn only_what_is_made_in_several_metals_is_listed_by_metal() {
    let h = in_the_world();
    let sim = &shell(&h).session().sim;
    let mut found = Vec::new();
    for (_, page) in sim.content.pages.iter() {
        for (tab, actions) in tabs(sim, page) {
            if !game::pages::bench_list::metals(&sim.content, &actions).is_empty() {
                found.push(tab.map_or("", |t| page.tabs[t].id.as_str()));
            }
        }
    }
    if sim.content.items.find("hatchet_steel").is_some() {
        assert_eq!(found, ["tools", "weapons", "armour", "jewelry"]);
    }
}
