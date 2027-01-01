//! The books on the pictures all over the game (ticket 0734): each opens the
//! Almanac at the page of the thing it is on, and the first step of the
//! book's trail leads back to the page of the game as it was.

use std::collections::BTreeSet;

use game::pages::almanac::book::{BookView, Leaf, Spot, item};
use game::pages::almanac::{Almanac, Entry};
use game::pages::tool_pick::ToolOpen;
use game::pages::{Place, source};
use game::shell::intent::{ModalOpen, PageRef};
use game::shell::{Shell, guide};
use game::skin::widget;
use game::view::{HoverRef, PageView};
use rules::Holding;
use rules::allow::Taker;
use rules::content::kinds::action::{ActionKind, Input};
use rules::ids::ActionId;
use rules::state::Rarity;
use rules::units::Ql;
use shuyi::ui::frame::Hit;

use crate::{H, click_hit, hit_px};

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

/// The books in the frame shown.
fn books(h: &H) -> Vec<(Entry, Hit)> {
    let hits = h.game().buffer().hits().iter();
    let hits = hits.filter(|hit| hit.widget == widget::ALMANAC);
    let entry = |hit: &Hit| Entry::from_hit(hit.item).unwrap_or_else(|| panic!("{hit:?}"));
    hits.map(|hit| (entry(hit), *hit)).collect()
}

fn click(h: &mut H, hit: &Hit) {
    let r = hit.rect;
    h.click(r.x + r.w / 2, r.y + r.h / 2);
    h.steps(2);
}

fn spot(h: &mut H) -> Spot {
    shell(h).ui().almanac.spot().clone()
}

fn book_of(h: &mut H) -> BookView {
    match &shell(h).view().page {
        PageView::Almanac(view) => (**view).clone(),
        page => panic!("no Almanac: {page:?}"),
    }
}

/// What there is a page of, and what is a secret, in the world of `h`.
fn pages(h: &mut H) -> (BTreeSet<Entry>, BTreeSet<Entry>) {
    let sim = &shell(h).session().sim;
    let all = Almanac::of(&sim.content);
    let (secret, open) = all.entries().partition(|e| all.secret(sim, *e));
    (open, secret)
}

/// Where the player is on the page of the game shown.
fn stand(h: &mut H) -> impl PartialEq + std::fmt::Debug + use<> {
    let ui = shell(h).ui();
    let picked = ui.bench.picked.get(&(ui.page.clone(), ui.tab()));
    (
        (ui.page.clone(), ui.tab(), ui.scroll()),
        ui.selection.get(&ui.page).copied(),
        (picked.cloned(), ui.bench.search.query.clone()),
        (ui.room().picked, ui.farm.clone(), ui.ranch.clone()),
        (ui.homestead.picked.clone(), ui.upgrade.picked),
        ui.modal.clone(),
    )
}

/// Opens every page of the menu on each of its tabs, and looks at it.
fn every_tab(h: &mut H, mut look: impl FnMut(&mut H, &str)) {
    let rows: Vec<String> = shell(h)
        .view()
        .sidebar
        .rows
        .iter()
        .map(|r| r.id.clone())
        .collect();
    for id in rows {
        let page = PageRef::from_id(&id);
        if page == PageRef::Almanac {
            continue;
        }
        let ui = shell(h).ui_mut();
        ui.page = page.clone();
        ui.tabs.remove(&page);
        h.steps(2);
        if shell(h).view().header.page != id {
            continue;
        }
        look(h, &id);
        for tab in 1..12 {
            let Some((x, y)) = hit_px(h, widget::TAB, tab) else {
                break;
            };
            h.click(x, y);
            h.steps(2);
            look(h, &format!("{id} {tab}"));
        }
    }
}

/// Every book of every page and tab opens the page of its thing, and a click
/// on the trail's first step is back where it was clicked. Each kind of thing
/// is clicked for once on each tab; each other book leads to a page there is.
fn every_book_there_and_back(h: &mut H) -> BTreeSet<&'static str> {
    let (open, secret) = pages(h);
    let mut kinds = BTreeSet::new();
    every_tab(h, |h, place| {
        if let PageView::Grove(grove) = &shell(h).view().page {
            let trees: Vec<_> = grove.places.iter().filter_map(|p| p.book).collect();
            let there = books(h);
            let shown = |tree: &Entry| there.iter().any(|(entry, _)| entry == tree);
            assert!(trees.iter().all(shown), "{place}: {trees:?}");
        }
        let mut clicked = BTreeSet::new();
        for (entry, hit) in books(h) {
            assert!(open.contains(&entry), "{place}: {entry:?}");
            assert!(!secret.contains(&entry), "{place}: {entry:?}");
            // The very one, though others lead there too.
            let (kind, _) = entry.parts();
            // A window's or a menu's books come after what they lie on.
            if !clicked.insert(kind) {
                continue;
            }
            kinds.insert(kind);
            let before = stand(h);
            let title = shell(h).view().header.title.clone();
            click(h, &hit);
            assert_eq!(spot(h), Spot::Page(entry), "{place}");
            let book = book_of(h);
            assert!(
                matches!(&*book.leaf, Leaf::Page(page) if page.entry == entry),
                "{place}"
            );
            assert_eq!(book.trail.len(), 2, "{place}");
            assert_eq!(book.trail[0], title, "{place}");
            // One page deeper, where there is one.
            let next = books(h).into_iter().find(|(next, _)| *next != entry);
            if let Some((_, next)) = next {
                click(h, &next);
                assert_eq!(book_of(h).trail.len(), 3, "{place}");
            }
            click_hit(h, widget::BUTTON, item::STEP);
            h.steps(2);
            assert_eq!(stand(h), before, "{place}: {entry:?}");
        }
    });
    kinds
}

#[test]
fn every_book_of_a_new_game_opens_its_page_and_the_trail_leads_back() {
    let kinds = every_book_there_and_back(&mut crate::in_the_world());
    assert!(
        kinds.contains("skill") && kinds.contains("recipe"),
        "{kinds:?}"
    );
}

#[test]
fn every_book_late_in_the_game_opens_its_page_and_the_trail_leads_back() {
    let mut h = crate::fits::everything();
    let private = !shell(&mut h).session().sim.content.crops.is_empty();
    let kinds = every_book_there_and_back(&mut h);
    let all = [
        "animal", "area", "casket", "char", "creature", "crop", "item", "project", "recipe",
        "skill", "tool",
    ];
    // Crops and tools none is held of are on lists opened by a click.
    let own = |kind: &&&str| !matches!(**kind, "crop" | "tool");
    let missing: Vec<_> = all
        .iter()
        .filter(own)
        .filter(|kind| !kinds.contains(**kind))
        .collect();
    assert!(missing.is_empty() || !private, "{missing:?}");
}

/// Every recipe there is, picked on its page: the book on its sheet opens the
/// page of what it makes or builds, or of the work itself.
#[test]
fn the_sheet_of_every_recipe_has_the_book_of_what_it_makes() {
    let mut h = crate::fits::everything();
    let (open, _) = pages(&mut h);
    let content = shell(&mut h).session().sim.content.clone();
    let mut seen = 0;
    for (id, def) in content.actions.iter() {
        let sim = shell(&mut h).session().sim.clone();
        let Some(place) = source::place_of_work(&sim, id) else {
            continue;
        };
        guide::go_to(shell(&mut h).ui_mut(), &sim, &place);
        h.steps(1);
        let PageView::Workbench(bench) = &shell(&mut h).view().page else {
            continue;
        };
        let Some(detail) = bench.detail.as_ref().filter(|d| ActionId(d.id) == id) else {
            continue;
        };
        let (book, name) = (detail.icon.book, detail.name.clone());
        let made = def.outputs.first().map(|o| Entry::Item(o.item));
        let own = [
            def.project.map(Entry::Project),
            made,
            Some(Entry::Recipe(id)),
        ];
        let book = book.unwrap_or_else(|| panic!("{name} has no book"));
        assert!(
            own.contains(&Some(book)) && open.contains(&book),
            "{name}: {book:?}"
        );
        // What is made by a craft is its item, not the work.
        let craft = matches!(def.kind, ActionKind::Make) && !def.inputs.is_empty();
        let craft = craft && made.is_some() && def.project.is_none();
        assert!(!craft || Some(book) == made, "{name}: {book:?}");
        assert!(books(&h).iter().any(|(entry, _)| *entry == book), "{name}");
        seen += 1;
    }
    assert!(seen > 0);
}

/// Everything held, picked in the bank or the pantry.
#[test]
fn the_sheet_of_everything_held_has_its_book() {
    let mut h = crate::fits::everything();
    let world = &shell(&mut h).session().sim.world;
    let stacks = world
        .bank
        .stacks
        .keys()
        .map(|key| (Holding::Stack(*key), key.item));
    let own = world.bank.instances.own().iter();
    let own = own.map(|(id, held)| (Holding::Instance(*id), held.item));
    let mut all: Vec<_> = stacks.chain(own).collect();
    let mut told = BTreeSet::new();
    all.retain(|(_, item)| told.insert(*item));
    let content = shell(&mut h).session().sim.content.clone();
    for (holding, item) in all {
        let ui = shell(&mut h).ui_mut();
        ui.page = if content.in_pantry(item) {
            PageRef::Pantry
        } else {
            PageRef::Bank
        };
        ui.room_mut().picked = Some(holding);
        h.steps(1);
        let PageView::Bank(bank) = &shell(&mut h).view().page else {
            panic!("no bank");
        };
        let sheet = bank.detail.as_ref().map(|d| d.icon.book);
        let name = &content.items.get(item).id;
        assert_eq!(sheet, Some(Some(Entry::Item(item))), "{name}");
        let there = books(&h)
            .iter()
            .any(|(entry, _)| *entry == Entry::Item(item));
        assert!(there, "{name}");
    }
}

/// The page as it was: the recipe open, the search, the scrolling; and the
/// work goes on.
#[test]
fn back_from_the_book_the_bench_is_as_it_was_and_work_goes_on() {
    let mut h = crate::fits::everything();
    let sim = shell(&mut h).session().sim.clone();
    let on_bench = |place: &Place| place.tab > 0;
    let mut all = sim.content.actions.iter();
    let place = all.find_map(|(id, def)| {
        let place = source::place_of_work(&sim, id).filter(on_bench)?;
        (!def.inputs.is_empty() && def.project.is_none()).then_some(place)
    });
    let Some(place) = place else {
        return;
    };
    // The bank of that world is full, so it may lack what the work takes.
    let work = sim.content.actions.iter();
    let work = work.map(|(_, def)| def).find(|def| def.id == place.action);
    let bank = &mut shell(&mut h).session_mut().sim.world.bank;
    for input in &work.unwrap_or_else(|| panic!("no work")).inputs {
        let item = match input {
            Input::Item { item, .. } => *item,
            Input::Tag { tag, .. } => sim.content.items_with_tag[tag][0],
        };
        if sim.content.items.get(item).stack {
            bank.put(item, Rarity::Common, 400, Ql(40 * Ql::SCALE));
        }
    }
    let ui = shell(&mut h).ui_mut();
    guide::go_to(ui, &sim, &place);
    ui.bench.search.query = "a".to_owned();
    h.steps(2);
    click_hit(&mut h, widget::BUTTON, 0);
    h.steps(2);
    let page = shell(&mut h).ui().page.clone();
    shell(&mut h).ui_mut().scrolls.insert(page, 2);
    h.steps(2);
    let active = |h: &mut H| shell(h).view().header.active.is_some();
    assert!(active(&mut h));
    let before = stand(&mut h);
    let detail = |h: &mut H| match &shell(h).view().page {
        PageView::Workbench(bench) => bench.detail.as_ref().map(|d| d.action.clone()),
        _ => None,
    };
    let open = detail(&mut h);
    let on = |h: &mut H| {
        let book = books(h)
            .into_iter()
            .find(|(e, _)| matches!(e, Entry::Item(_)));
        book.unwrap_or_else(|| panic!("no book")).1
    };
    let hit = on(&mut h);
    click(&mut h, &hit);
    assert!(active(&mut h));
    // By Back, too; another page looked at on the way changes nothing.
    click_hit(&mut h, widget::BUTTON, item::BACK);
    h.steps(2);
    assert_eq!((stand(&mut h), detail(&mut h)), (before, open));
    assert!(active(&mut h));
    // The book in the menu is open where it was left.
    let bench = stand(&mut h);
    let ui = shell(&mut h).ui_mut();
    ui.page = PageRef::Almanac;
    ui.bench.leave();
    h.steps(2);
    assert_eq!(book_of(&mut h).trail.len(), 2);
    click_hit(&mut h, widget::BUTTON, item::STEP);
    h.steps(2);
    assert_eq!(stand(&mut h), bench);
}

/// The windows of what may be used, and of a tool: their kind's page, and back
/// to the window.
#[test]
fn a_window_has_the_book_of_its_kind_and_is_open_again_after_it() {
    let mut h = crate::fits::everything();
    let content = shell(&mut h).session().sim.content.clone();
    let log = rules::fires::basic(&content);
    let tool = content.tool_kinds.ids().next();
    let planks = content.actions.iter().find(|(_, def)| def.one_of.is_some());
    let windows = [
        log.map(|tag| (ModalOpen::Allow(Taker::Hearth, tag), Entry::Kind(tag))),
        tool.map(|kind| {
            let open = ToolOpen {
                kind,
                skill: None,
                own: false,
                at: None,
            };
            (ModalOpen::Tool(open), Entry::Tool(kind))
        }),
        planks.map(|(id, _)| (ModalOpen::OneOf(id), Entry::Recipe(id))),
    ];
    for (window, entry) in windows.into_iter().flatten() {
        shell(&mut h).ui_mut().open(window.clone());
        h.steps(2);
        let last = books(&h).pop().unwrap_or_else(|| panic!("no book"));
        assert_eq!(last.0, entry);
        click(&mut h, &last.1);
        assert_eq!(spot(&mut h), Spot::Page(entry));
        assert!(shell(&mut h).ui().modal.is_none());
        click_hit(&mut h, widget::BUTTON, item::STEP);
        h.steps(2);
        assert_eq!(shell(&mut h).ui().modal, Some(window));
        shell(&mut h).ui_mut().modal = None;
        h.steps(2);
    }
}

/// The material keeps its own way beside the book's, and the pointer over a
/// book says what it is.
#[test]
fn a_material_still_leads_to_where_it_is_had_and_a_book_says_what_it_is() {
    let mut h = crate::fits::everything();
    let sim = shell(&mut h).session().sim.clone();
    let mut all = sim.content.actions.iter();
    let place = all.find_map(|(id, def)| {
        let input = def.inputs.first()?;
        let place = source::place_of_work(&sim, id)?;
        matches!(input, Input::Item { .. }).then_some(place)
    });
    let Some(place) = place else {
        return;
    };
    guide::go_to(shell(&mut h).ui_mut(), &sim, &place);
    h.steps(2);
    let (_, book) = books(&h)
        .into_iter()
        .find(|(entry, _)| matches!(entry, Entry::Item(_)))
        .unwrap_or_else(|| panic!("no book"));
    h.point(book.rect.x + 4, book.rect.y + 4);
    h.steps(2);
    let view = shell(&mut h).view();
    assert_eq!(view.hover, Some(HoverRef::of(book)));
    assert_eq!(view.hint, "Almanac");
    let needs = h.game().buffer().hits().to_vec();
    let need = needs.iter().find(|hit| hit.widget == widget::NEED);
    let need = need.unwrap_or_else(|| panic!("no material"));
    click(&mut h, need);
    assert_ne!(shell(&mut h).ui().page, PageRef::Almanac);
}
