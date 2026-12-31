//! The Almanac's screen (ticket 0731): a way through ten pages and back, a
//! search as one types, what is a secret, and every page's words.

use std::collections::BTreeSet;

use game::pages::almanac::book::{self, BookUi, BookView, CHAPTERS, Leaf, Spot, item};
use game::pages::almanac::{Almanac, Entry};
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::PageView;

use crate::{H, click_hit};

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

/// The book as it shows in `h`.
fn book_of(h: &H) -> BookView {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    match &shell.view().page {
        PageView::Almanac(view) => (**view).clone(),
        page => panic!("no Almanac: {page:?}"),
    }
}

/// Opens page `id` by its row of the sidebar.
fn page(h: &mut H, id: &str) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows.iter().position(|r| r.id == id);
    let row = row.and_then(|row| u32::try_from(row).ok());
    click_hit(h, widget::SIDEBAR, row.unwrap_or_else(|| panic!("no {id}")));
    h.steps(1);
}

/// Opens the book at `entry`, as a link anywhere does.
fn at(h: &mut H, entry: Entry) {
    book::open(shell(h).ui_mut(), entry, None);
    h.steps(2);
}

/// Searches for `words`, as typing them does.
fn search(h: &mut H, words: &str) {
    let ui = shell(h).ui_mut();
    words.clone_into(&mut ui.almanac.search.query);
    book::searched(ui);
    h.steps(2);
}

fn spot(h: &mut H) -> Spot {
    shell(h).ui().almanac.spot().clone()
}

/// The Almanac of the world of `h`, and the pages that are a secret in it.
fn almanac(h: &mut H) -> (Almanac, BTreeSet<Entry>) {
    let sim = &shell(h).session().sim;
    let all = Almanac::of(&sim.content);
    let secret = all.entries().filter(|e| all.secret(sim, *e)).collect();
    (all, secret)
}

#[test]
fn ten_clicks_go_ten_pages_deep_and_ten_backs_come_out_again() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    assert!(matches!(&*book_of(&h).leaf, Leaf::Contents(_)));
    click_hit(&mut h, widget::BUTTON, item::CHAPTER);
    h.steps(30);
    let mut way = vec![Spot::Contents, spot(&mut h)];
    assert_eq!(way[1], Spot::Chapter(0));
    while way.len() < 12 {
        let hits = h.game().buffer().hits().to_vec();
        let mut links = hits.iter().filter(|hit| hit.widget == widget::ALMANAC);
        let new = links.find(|hit| {
            let to = Entry::from_hit(hit.item).map(Spot::Page);
            to.is_some_and(|to| !way.contains(&to))
        });
        let hit = new.unwrap_or_else(|| panic!("no way on from {:?}", way.last()));
        let to = Entry::from_hit(hit.item).map(Spot::Page);
        h.click(hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2);
        h.steps(30);
        let now = spot(&mut h);
        assert_eq!(Some(&now), to.as_ref());
        way.push(now);
    }
    assert_eq!(book_of(&h).trail.len(), way.len());
    // Away and back: the same page.
    page(&mut h, "bank");
    page(&mut h, "almanac");
    assert_eq!(Some(&spot(&mut h)), way.last());
    for before in way.iter().rev().skip(1) {
        click_hit(&mut h, widget::BUTTON, item::BACK);
        h.steps(30);
        assert_eq!(&spot(&mut h), before);
    }
    // Nothing is before the first; Forward goes the way again.
    assert!(!book_of(&h).ways[0].enabled);
    click_hit(&mut h, widget::BUTTON, item::FORWARD);
    h.steps(30);
    assert_eq!(spot(&mut h), way[1]);
}

#[test]
fn a_page_is_found_scrolled_as_it_was_left_and_a_step_of_the_way_is_a_click() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    click_hit(&mut h, widget::BUTTON, item::CHAPTER);
    h.steps(2);
    shell(&mut h).ui_mut().scrolls.insert(PageRef::Almanac, 3);
    h.steps(2);
    let first = |h: &mut H| shell(h).view().scroll.first;
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(first(&mut h), 3);
    let hits = h.game().buffer().hits().to_vec();
    let link = hits.iter().find(|hit| hit.widget == widget::ALMANAC);
    let link = link.unwrap_or_else(|| panic!("no link"));
    h.click(link.rect.x + 4, link.rect.y + 4);
    h.steps(2);
    assert_eq!(first(&mut h), 0);
    page(&mut h, "bank");
    page(&mut h, "almanac");
    click_hit(&mut h, widget::BUTTON, item::STEP + 1);
    h.steps(2);
    assert_eq!((spot(&mut h), first(&mut h)), (Spot::Chapter(0), 3));
}

#[test]
fn a_search_shows_what_it_finds_and_cleared_what_was_there_before() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    search(&mut h, "zebra");
    let Leaf::List(list) = &*book_of(&h).leaf else {
        panic!("no list");
    };
    assert!(list.rows.is_empty() && !list.none.is_empty());
    // As one types: the results take each other's place on the way.
    for words in ["b", "bi", "birch"] {
        search(&mut h, words);
        assert_eq!(book_of(&h).trail.len(), 2, "{words}");
    }
    let Leaf::List(list) = &*book_of(&h).leaf else {
        panic!("no list");
    };
    assert!(!list.rows.is_empty() && list.none.is_empty());
    let all = list.rows.iter();
    assert!(all.clone().all(|r| r.name.to_lowercase().contains("birch")));
    search(&mut h, "");
    assert_eq!(spot(&mut h), Spot::Contents);
}

#[test]
fn no_dish_to_discover_is_named_on_the_screen() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    let (_, secret) = almanac(&mut h);
    let sim = &shell(&mut h).session().sim;
    let content = sim.content.clone();
    // Their own names are searched for, some of them.
    let names: Vec<String> = secret
        .iter()
        .filter_map(|entry| match entry {
            Entry::Item(id) => Some(content.items.get(*id).id.replace('_', " ")),
            _ => None,
        })
        .step_by(20)
        .collect();
    let hidden = |h: &H, place: &str| {
        let view = book_of(h);
        let told = view.links().find(|row| secret.contains(&row.leads));
        assert_eq!(told.map(|row| &row.name), None, "{place}");
    };
    for name in names.iter().flat_map(|name| name.split(' ')) {
        search(&mut h, name);
        hidden(&h, name);
    }
    search(&mut h, "");
    for (n, name) in (0..).zip(CHAPTERS) {
        if crate::hit_px(&h, widget::BUTTON, item::CHAPTER + n).is_none() {
            continue;
        }
        click_hit(&mut h, widget::BUTTON, item::CHAPTER + n);
        h.steps(2);
        hidden(&h, name);
        click_hit(&mut h, widget::BUTTON, item::BACK);
        h.steps(2);
    }
}

#[test]
fn an_open_page_is_written_once_and_not_for_each_frame() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    click_hit(&mut h, widget::BUTTON, item::CHAPTER);
    h.steps(2);
    let before = book_of(&h).leaf;
    h.steps(10);
    assert!(before.is(&book_of(&h).leaf));
}

#[test]
fn every_page_of_the_almanac_is_drawn_with_its_words_whole() {
    every_page_is_whole(&mut crate::in_the_world());
}

/// The same late in the game: high skills, every dish found and all built.
#[test]
fn every_page_is_drawn_with_its_words_whole_late_in_the_game() {
    let mut h = crate::in_the_world();
    for cheat in ["cheat_skill_50", "cheat_find_all", "cheat_homestead_all"] {
        h.show_debug(cheat);
        h.steps(2);
    }
    every_page_is_whole(&mut h);
}

fn every_page_is_whole(h: &mut H) {
    page(h, "almanac");
    let (all, secret) = almanac(h);
    let open: Vec<Entry> = all.entries().filter(|e| !secret.contains(e)).collect();
    for entry in open {
        shell(h).ui_mut().almanac = BookUi::default();
        at(h, entry);
        let place = format!("{entry:?}");
        crate::fits::check_as_it_is(h, &place);
        // Its end too, where it has more than one screen.
        let last = shell(h).view().scroll.last_first();
        if last > 0 {
            shell(h).ui_mut().scrolls.insert(PageRef::Almanac, last);
            h.steps(1);
            crate::fits::check_as_it_is(h, &place);
        }
    }
}

/// Contents, a chapter, Contents: the first step of the way is another step, though it
/// shows the same.
#[test]
fn the_first_contents_of_the_way_is_a_step_back() {
    let mut h = crate::in_the_world();
    page(&mut h, "almanac");
    click_hit(&mut h, widget::BUTTON, item::CHAPTER);
    h.steps(1);
    click_hit(&mut h, widget::BUTTON, item::CONTENTS);
    h.steps(1);
    let ways = |h: &H| book_of(h).ways.map(|way| way.enabled);
    assert_eq!(
        (book_of(&h).trail.len(), ways(&h)),
        (3, [true, false, false])
    );
    click_hit(&mut h, widget::BUTTON, item::STEP);
    h.steps(1);
    assert_eq!(
        (book_of(&h).trail.len(), ways(&h)),
        (1, [false, true, false])
    );
}

/// A search that became the first step of a long way, or the first after the page of the
/// game the book was opened from, gives way to the first pages when it is cleared.
#[test]
fn a_search_at_the_very_start_can_be_cleared() {
    let mut h = crate::in_the_world();
    let (all, _) = almanac(&mut h);
    let two: Vec<Entry> = all.entries().take(2).collect();
    page(&mut h, "almanac");
    search(&mut h, "birch");
    let ui = shell(&mut h).ui_mut();
    for n in 0..199 {
        book::open(ui, two[n % 2], None);
    }
    h.steps(2);
    while book_of(&h).ways[0].enabled {
        click_hit(&mut h, widget::BUTTON, item::BACK);
        h.steps(1);
    }
    assert_eq!(spot(&mut h), Spot::Search("birch".to_owned()));
    search(&mut h, "");
    assert_eq!(spot(&mut h), Spot::Contents);
    assert!(matches!(&*book_of(&h).leaf, Leaf::Contents(_)));
}
