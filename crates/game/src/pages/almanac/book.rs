//! The Almanac's screen as data (ticket 0731): where the book is open, how the
//! player came there, and what the open pages show.
//!
//! The way in from anywhere is [`Intent::Almanac`] of an [`Entry`], or a hit
//! of [`widget::ALMANAC`] with [`Entry::hit`], which the shell turns into it.
//! What is shown is kept in [`BookUi`] and made again only when the player
//! turns to another page, or the world has moved on for a while
//! ([`settle`]).

use std::collections::BTreeSet;
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use rules::content::Content;
use rules::content::kinds::page::PageLayout;
use rules::ids::{AreaId, ItemId};
use rules::{Sim, wardrobe};
use serde::{Serialize, Serializer};
use shuyi::ui::input::PointerInput;

use super::left::LeftPage;
use super::{Almanac, Entry, Page, Row, index, name};
use crate::fmt::Fmt;
use crate::pages::need::{self, Want};
use crate::pages::search::SearchBox;
use crate::pages::{source, workbench};
use crate::shell::intent::{Intent, PageRef};
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, sidebar};

/// How many results a search shows.
const MOST: usize = 120;
/// The most steps back that are remembered.
const LONGEST: usize = 200;
/// The steps of the world after which an open page is written again: its
/// counts, chances and locks. A long list has only locks.
const FRESH: u64 = 10;
const LIST_FRESH: u64 = 600;

/// The page's `BUTTON` items; the search's mark is
/// [`CLEAR_SEARCH`](crate::pages::search::CLEAR_SEARCH).
pub mod item {
    /// The page before.
    pub const BACK: u32 = 1;
    /// The page gone back from.
    pub const FORWARD: u32 = 2;
    /// The first pages.
    pub const CONTENTS: u32 = 3;
    /// To the real work, or shop.
    pub const GO: u32 = 4;
    /// The search box.
    pub const SEARCH: u32 = 50;
    /// The first chapter; the others follow.
    pub const CHAPTER: u32 = 100;
    /// Shows all of the first list, or fewer again; the others follow.
    pub const ALL: u32 = 200;
    /// The first step of the way here; the others follow.
    pub const STEP: u32 = 1_000;
}

/// The kinds of things to browse, in the book's order: the items' first.
// check-text: not player text, the chapters' ids (text keys `almanac.chapter.<id>`)
pub const CHAPTERS: [&str; 16] = [
    "materials",
    "tools",
    "gear",
    "ingredients",
    "dishes",
    "drinks",
    "corpses",
    "skills",
    "buildings",
    "places",
    "creatures",
    "animals",
    "crops",
    "shops",
    "caskets",
    "kinds",
];
/// How many of them are of items.
const OF_ITEMS: usize = 7;

/// Where the book is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The first pages: the chapters.
    Contents,
    /// A chapter, by its place in [`CHAPTERS`].
    Chapter(usize),
    /// What a search finds.
    Search(String),
    /// The page of a thing.
    Page(Entry),
    /// The page of the game the book was opened from: only ever the first
    /// step, and never where the book is open.
    Game(Box<LeftPage>),
}

/// A step of the player's way.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stop {
    spot: Spot,
    /// The first row shown when it was left.
    first: u16,
    /// The lists shown whole.
    whole: BTreeSet<u32>,
}

impl Stop {
    const fn new(spot: Spot) -> Stop {
        Stop {
            spot,
            first: 0,
            whole: BTreeSet::new(),
        }
    }
}

/// The Almanac of the open world's content.
#[derive(Clone, Debug)]
struct Own(Arc<Almanac>);

impl PartialEq for Own {
    fn eq(&self, other: &Own) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Own {}

/// What was written last, of what and when.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    stop: Stop,
    /// Which step of the way that was: two of them can show the same.
    at: usize,
    now: u64,
    view: BookView,
    go: Option<Intent>,
}

/// The book as the player left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookUi {
    own: Option<Own>,
    /// The way here, and beyond it what was gone back from.
    stops: Vec<Stop>,
    at: usize,
    /// The search box.
    pub search: SearchBox,
    /// How often the player turned to another page.
    pub turns: u32,
    kept: Option<Box<Kept>>,
}

impl Default for BookUi {
    fn default() -> Self {
        BookUi {
            own: None,
            stops: vec![Stop::new(Spot::Contents)],
            at: 0,
            search: SearchBox::default(),
            turns: 0,
            kept: None,
        }
    }
}

impl BookUi {
    /// Where the book is open.
    pub fn spot(&self) -> &Spot {
        &self.stops[self.at].spot
    }

    /// Written again when it is next shown.
    pub fn stale(&mut self) {
        self.kept = None;
        self.search.typing = None;
    }
}

/// A chapter on the first pages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ChapterView {
    /// Its place in [`CHAPTERS`].
    pub at: u32,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: IconRef,
}

/// Rows under a title over both pages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ListView {
    /// The title.
    pub title: String,
    /// What is not among the rows: undiscovered dishes, or more results.
    pub more: String,
    /// What there is to say in place of the rows.
    pub none: String,
    /// The rows.
    pub rows: Vec<Row>,
}

/// What the open pages show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Leaf {
    /// The chapters, of items and of all else, each under its title.
    Contents([(String, Vec<ChapterView>); 2]),
    /// A chapter, or what a search found.
    List(ListView),
    /// A thing's page.
    Page(Box<Page>),
}

/// How a [`Leaf`] was laid out.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    /// The heights of what scrolls.
    pub heights: Vec<i32>,
    /// Which lists of a page are on its left side.
    pub left: Vec<bool>,
}

/// A [`Leaf`] shared by the frames that show it, with how tall its rows came
/// out.
#[derive(Clone, Debug)]
pub struct Shared {
    leaf: Arc<Leaf>,
    /// How it was laid out, measured once.
    pub laid: Arc<OnceLock<Laid>>,
}

impl Shared {
    fn new(leaf: Leaf) -> Shared {
        Shared {
            leaf: Arc::new(leaf),
            laid: Arc::default(),
        }
    }
}

impl Shared {
    /// Whether it is the very one `other` is, written once for both.
    pub fn is(&self, other: &Shared) -> bool {
        Arc::ptr_eq(&self.leaf, &other.leaf)
    }
}

impl Default for Shared {
    fn default() -> Shared {
        Shared::new(Leaf::List(ListView::default()))
    }
}

impl Deref for Shared {
    type Target = Leaf;

    fn deref(&self) -> &Leaf {
        &self.leaf
    }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Shared) -> bool {
        self.leaf == other.leaf
    }
}

impl Eq for Shared {}

impl Serialize for Shared {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.leaf.serialize(to)
    }
}

/// The Almanac's page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BookView {
    /// Back, Forward and Contents.
    pub ways: [ButtonView; 3],
    /// The way here by name, this page last.
    pub trail: Vec<String>,
    /// The search box's words, whether it takes typing, and its mark.
    pub search: String,
    /// Whether it takes typing.
    pub searching: bool,
    /// What clears it, while there is something to clear.
    pub search_clear: Option<String>,
    /// What the open pages show.
    #[cfg_attr(feature = "tools", schemars(with = "Leaf"))]
    pub leaf: Shared,
    /// The button that leads to the real work, or shop.
    pub go: Option<ButtonView>,
    /// The lists shown whole, by their hit.
    pub whole: Vec<u32>,
    /// What shows all of a list, and what shows fewer.
    pub all: [String; 2],
}

impl BookView {
    /// Every thing the open pages name that leads to its own page.
    pub fn links(&self) -> impl Iterator<Item = &Row> {
        let (list, page) = match &*self.leaf {
            Leaf::Contents(_) => (None, None),
            Leaf::List(list) => (Some(list), None),
            Leaf::Page(page) => (None, Some(page)),
        };
        let recipes = page.into_iter().flat_map(|page| &page.recipes);
        let recipes = recipes.flat_map(|recipe| {
            let gives = recipe.gives.iter().flat_map(|gives| &gives.rows);
            recipe
                .materials
                .rows
                .iter()
                .chain(&recipe.needs)
                .chain(gives)
        });
        let lists = page.into_iter();
        let lists = lists.flat_map(|page| page.left.iter().chain(&page.sections));
        let lists = lists.flat_map(|list| &list.rows);
        let rows = list.into_iter().flat_map(|list| &list.rows);
        rows.chain(recipes).chain(lists)
    }
}

/// The chapter `item` is in.
fn chapter_of(content: &Content, item: ItemId) -> usize {
    let def = content.items.get(item);
    if content.in_pantry(item) {
        // check-text: not player text, tags
        let tagged = |id: &str| def.tags.iter().any(|&t| content.tags.name(t) == id);
        return match () {
            () if tagged("corpse") => 6,
            () if tagged("drink") => 5,
            () if tagged("dish") => 4,
            () => 3,
        };
    }
    if def.tool.is_some() || wardrobe::is_for_work(content, item) {
        1
    } else if def.equip.is_some() {
        2
    } else {
        0
    }
}

/// The chapter `entry` is in.
fn chapter(content: &Content, entry: Entry) -> Option<usize> {
    Some(match entry {
        Entry::Item(item) => chapter_of(content, item),
        Entry::Skill(_) | Entry::Char(_) => 7,
        Entry::Project(_) => 8,
        Entry::Area(_) => 9,
        Entry::Creature(_) => 10,
        Entry::Animal(_) => 11,
        Entry::Crop(_) => 12,
        Entry::Shop(_) => 13,
        Entry::Casket(_) => 14,
        Entry::Kind(_) | Entry::Tool(_) => 15,
        Entry::Recipe(_) | Entry::System(_) | Entry::Rare => return None,
    })
}

/// The picture of a chapter: a thing in it that everyone knows, else its
/// first.
// check-text: not player text, icons
const PICTURES: [&str; CHAPTERS.len()] = [
    "item.log_birch",
    "item.hatchet",
    "",
    "",
    "",
    "",
    "",
    "page.character",
    "page.homestead",
    "page.combat",
    "",
    "",
    "",
    "page.shop",
    "",
    "",
];

fn contents(of: &Almanac, sim: &Sim, text: &Text<'_>) -> Leaf {
    let content = &*sim.content;
    let mut first: [Option<Entry>; CHAPTERS.len()] = [None; CHAPTERS.len()];
    for entry in of.entries().filter(|e| !of.secret(sim, *e)) {
        if let Some(at) = chapter(content, entry) {
            first[at].get_or_insert(entry);
        }
    }
    let known = |id: &str| content.items.iter().any(|(_, def)| def.icon == id);
    let mut all = (0..).zip(CHAPTERS).zip(first).zip(PICTURES);
    let mut part = |key: &str, most: usize| {
        // cut: the others are the other part's.
        let some = all.by_ref().take(most);
        let views = some.filter_map(|(((at, id), first), own)| {
            let own = (known(own) || own.starts_with("page.")).then(|| IconRef::new(own));
            Some(ChapterView {
                at,
                name: text.get(&format!("almanac.chapter.{id}")),
                icon: match first {
                    Some(entry) => own.unwrap_or_else(|| of.icon(sim, entry)),
                    // Dishes to discover have their chapter, which counts them.
                    None if (4..=5).contains(&at) => IconRef::new("page.cooking"),
                    None => return None,
                },
            })
        });
        (text.get(key), views.collect())
    };
    Leaf::Contents([
        part("almanac.items", OF_ITEMS),
        part("almanac.world", CHAPTERS.len()),
    ])
}

/// `n` in the words of `key`, or of `key.one`; none for 0.
fn counted(key: &str, n: usize, text: &Text<'_>) -> String {
    match n {
        0 => String::new(),
        1 => text.get(&format!("{key}.one")),
        n => text.ctx().text_with(key, &[("n", &n.to_string())]),
    }
}

// check-text: not a data name, the view's words in the player's language
fn list(of: &Almanac, sim: &Sim, at: usize, text: &Text<'_>) -> Leaf {
    let content = &*sim.content;
    let own = of.entries().filter(|e| chapter(content, *e) == Some(at));
    let (hidden, open): (Vec<Entry>, Vec<Entry>) = own.partition(|e| of.secret(sim, *e));
    let mut rows: Vec<Row> = open.into_iter().map(|e| of.row(sim, e, text)).collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Leaf::List(ListView {
        title: text.get(&format!("almanac.chapter.{}", CHAPTERS[at])),
        more: counted("almanac.undiscovered", hidden.len(), text),
        none: String::new(),
        rows,
    })
}

fn results(of: &Almanac, sim: &Sim, query: &str, text: &Text<'_>) -> Leaf {
    let (rows, left) = of.found(sim, query, MOST, text);
    Leaf::List(ListView {
        title: text.get("almanac.results"),
        more: counted("almanac.more_results", left, text),
        none: if rows.is_empty() {
            text.get("almanac.nothing_found")
        } else {
            String::new()
        },
        rows,
    })
}

/// Where the real thing of `entry` is had or done, if the menu has such a
/// place.
fn way(of: &Almanac, sim: &Sim, entry: Entry) -> Option<Intent> {
    let content = &*sim.content;
    let visit = |place: Option<crate::pages::Place>| Some(workbench::visit(&place?));
    let page = |page: PageRef| {
        let there = sidebar::standing(sim, &page) != sidebar::Standing::Empty;
        there.then_some(Intent::Open(page))
    };
    let system = |id| page(PageRef::Page(content.pages.get(id).id.clone()));
    match entry {
        Entry::Item(item) => need::way(sim, Want::Item(item)),
        Entry::Recipe(action) => visit(source::place_of_work(sim, action)),
        Entry::Kind(_) | Entry::Tool(_) => {
            let items = of.members(content, entry).iter().copied();
            let items: Vec<ItemId> = items.filter(|i| !of.secret(sim, Entry::Item(*i))).collect();
            visit(source::source(sim, &items))
        }
        Entry::Skill(skill) => need::way(sim, Want::Skill(skill)),
        Entry::System(id) => system(id),
        Entry::Project(id) => need::way(sim, Want::Station(id)),
        Entry::Crop(crop) => visit(source::field(sim, crop)),
        Entry::Animal(_) => index::laid_out(content, PageLayout::Pens).and_then(system),
        Entry::Area(area) => visit(source::fights(sim, area)),
        Entry::Creature(foe) => {
            let homes = index::homes(content, foe);
            let open = |area: &AreaId| {
                let requires = &content.areas.get(*area).requires;
                sim.first_unmet(requires).is_none()
            };
            let all = || homes.iter().map(|(area, _)| *area);
            let home = all().find(open).or_else(|| all().next())?;
            visit(source::fights(sim, home))
        }
        Entry::Char(_) => index::laid_out(content, PageLayout::Character).and_then(system),
        Entry::Shop(_) => page(PageRef::Shop),
        Entry::Rare => page(PageRef::Collection),
        Entry::Casket(_) => index::laid_out(content, PageLayout::Treasure).and_then(system),
    }
}

/// What a step of the way is called.
fn step(sim: &Sim, spot: &Spot, text: &Text<'_>) -> String {
    match spot {
        Spot::Contents => text.get("almanac.contents"),
        Spot::Chapter(at) => text.get(&format!("almanac.chapter.{}", CHAPTERS[*at])),
        Spot::Search(_) => text.get("almanac.results"),
        Spot::Page(entry) => name(&sim.content, *entry, text),
        Spot::Game(left) => text.get(&format!("page.{}", left.page.id())),
    }
}

impl BookUi {
    /// The Almanac of `content`, made when it is first asked for.
    pub fn of(&mut self, content: &Content) -> Arc<Almanac> {
        let own = self
            .own
            .get_or_insert_with(|| Own(Arc::new(Almanac::of(content))));
        own.0.clone()
    }
}

/// Writes what the book is open at, where that isn't written yet or has
/// grown old. Before the page is built.
pub fn settle(sim: &Sim, ui: &mut UiState, text: &Text<'_>) {
    if ui.page != PageRef::Almanac {
        return;
    }
    let now = sim.world.now.0;
    let book = &mut ui.almanac;
    let of = book.of(&sim.content);
    let stop = &book.stops[book.at];
    let long = !matches!(stop.spot, Spot::Page(_));
    let every = if long { LIST_FRESH } else { FRESH };
    let kept = book.kept.as_deref();
    let same = kept.filter(|k| k.stop.spot == stop.spot && k.stop.whole == stop.whole);
    if same.is_some_and(|k| k.at == book.at && k.now / every == now / every) {
        return;
    }
    let fmt = Fmt::of(text.ctx());
    let (mut leaf, mut go) = (None, None);
    match &stop.spot {
        Spot::Contents | Spot::Game(_) => {}
        Spot::Chapter(at) => leaf = Some(list(&of, sim, *at, text)),
        Spot::Search(query) => leaf = Some(results(&of, sim, query, text)),
        Spot::Page(entry) => {
            leaf = of
                .page(sim, *entry, text, &fmt)
                .map(|page| Leaf::Page(Box::new(page)));
            go = leaf.as_ref().and_then(|_| way(&of, sim, *entry));
        }
    }
    let leaf = Shared::new(leaf.unwrap_or_else(|| contents(&of, sim, text)));
    // The same words are as tall as they were.
    let leaf = same
        .filter(|k| k.view.leaf == leaf)
        .map_or(leaf, |k| k.view.leaf.clone());
    let button = |key: &str, enabled| ButtonView {
        label: text.get(key),
        enabled,
        lit: false,
    };
    let trail = book.stops[..=book.at].iter();
    let view = BookView {
        ways: [
            button("almanac.back", book.at > 0),
            button("almanac.forward", book.at + 1 < book.stops.len()),
            button("almanac.contents", stop.spot != Spot::Contents),
        ],
        trail: trail.map(|s| step(sim, &s.spot, text)).collect(),
        leaf,
        go: go.is_some().then(|| ButtonView {
            lit: true,
            ..button("almanac.go", true)
        }),
        whole: stop.whole.iter().copied().collect(),
        all: [text.get("almanac.show_all"), text.get("almanac.show_fewer")],
        ..BookView::default()
    };
    let (stop, at) = (stop.clone(), book.at);
    book.kept = Some(Box::new(Kept {
        stop,
        at,
        now,
        view,
        go,
    }));
}

/// The page, as [`settle`] wrote it.
pub fn build(ui: &UiState, text: &Text<'_>) -> BookView {
    let book = &ui.almanac;
    let kept = book.kept.as_ref().map(|kept| kept.view.clone());
    let mut view = kept.unwrap_or_default();
    let hint = || text.get("almanac.search");
    view.search = book.search.words(hint);
    view.searching = book.search.typing.is_some();
    view.search_clear = book.search.mark(|| text.get("modal.close"));
    view
}

/// Keeps where the page shown is scrolled to.
fn mark(ui: &mut UiState) {
    let first = ui.scrolls.get(&PageRef::Almanac).copied().unwrap_or(0);
    let book = &mut ui.almanac;
    book.stops[book.at].first = first;
}

/// Shows the step `at` as it was left. The page of the game the book was
/// opened from is shown itself; the book stays open where it is.
fn show(ui: &mut UiState, at: usize) {
    let book = &mut ui.almanac;
    if let Some(Spot::Game(left)) = book.stops.get(at).map(|stop| &stop.spot) {
        let left = left.clone();
        book.stale();
        left.back(ui);
        return;
    }
    book.at = at.min(book.stops.len() - 1);
    book.turns = book.turns.wrapping_add(1);
    let stop = &book.stops[book.at];
    book.search.query = match &stop.spot {
        Spot::Search(query) => query.clone(),
        _ => String::new(),
    };
    ui.scrolls.insert(PageRef::Almanac, stop.first);
}

/// Turns to `spot`: what was gone back from is forgotten.
fn turn(ui: &mut UiState, spot: Spot) {
    if *ui.almanac.spot() == spot {
        return;
    }
    mark(ui);
    let book = &mut ui.almanac;
    // cut: a way left is no list.
    book.stops.truncate(book.at + 1);
    book.stops.push(Stop::new(spot));
    if book.stops.len() > LONGEST {
        // The page of the game stays the first.
        let first = usize::from(matches!(book.stops[0].spot, Spot::Game(_)));
        book.stops.remove(first);
    }
    let at = book.stops.len() - 1;
    show(ui, at);
}

/// Opens the book at `entry`, from any page, a window over it closed. From a
/// page of the game, `left`, the way begins anew with that page.
pub fn open(ui: &mut UiState, entry: Entry, left: Option<LeftPage>) {
    ui.modal = None;
    ui.page = PageRef::Almanac;
    ui.aim = None;
    ui.bench.leave();
    ui.shop.pick = None;
    ui.almanac.stale();
    let Some(left) = left else {
        turn(ui, Spot::Page(entry));
        return;
    };
    let game = Stop::new(Spot::Game(Box::new(left)));
    ui.almanac.stops = vec![game, Stop::new(Spot::Page(entry))];
    show(ui, 1);
}

/// The search of the page shown changed: its list begins at its top. The book
/// shows what it finds, or, once nothing is searched for, what it showed
/// before.
pub fn searched(ui: &mut UiState) {
    if ui.page != PageRef::Almanac {
        ui.scrolls.remove(&ui.page);
        return;
    }
    let query = ui.almanac.search.query.trim().to_owned();
    let (at, searching) = {
        let book = &ui.almanac;
        (book.at, matches!(book.spot(), Spot::Search(_)))
    };
    let typed = ui.almanac.search.query.clone();
    match (query.is_empty(), searching) {
        (true, true) => {
            let stops = &mut ui.almanac.stops;
            // cut: the search is over.
            stops.truncate(at);
            // On a long way the step before it may be forgotten, or be the page of the game
            // the book was opened from, which clearing a search doesn't go back to.
            if stops.last().is_none_or(|s| matches!(s.spot, Spot::Game(_))) {
                stops.push(Stop::new(Spot::Contents));
            }
            let last = stops.len() - 1;
            show(ui, last);
        }
        (true, false) => {}
        (false, true) => {
            // cut: a way left is no list.
            ui.almanac.stops.truncate(at + 1);
            ui.almanac.stops[at] = Stop::new(Spot::Search(typed));
            ui.scrolls.insert(PageRef::Almanac, 0);
        }
        (false, false) => turn(ui, Spot::Search(typed)),
    }
}

/// Whether the button `item` stays what it is on every page of the book.
pub const fn stays(item: u32) -> bool {
    matches!(item, item::BACK | item::FORWARD | item::CONTENTS)
}

/// Whether the button `on` is off.
pub fn off(view: &BookView, on: u32) -> bool {
    let at = on.checked_sub(item::BACK);
    let at = at.and_then(|at| usize::try_from(at).ok());
    at.and_then(|at| view.ways.get(at))
        .is_some_and(|b| !b.enabled)
}

/// What the pointer asks of the page. A click on a thing's name is the
/// shell's ([`widget::ALMANAC`]).
pub fn input(view: &BookView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if ui.almanac.search.pointer(pointer, item::SEARCH) {
        searched(ui);
    }
    let hit = pointer.clicked.filter(|h| h.widget == widget::BUTTON);
    let Some(hit) = hit.filter(|h| !off(view, h.item)) else {
        return Vec::new();
    };
    let at = ui.almanac.at;
    let nth = |from: u32| usize::try_from(hit.item - from).unwrap_or(usize::MAX);
    match hit.item {
        item::GO => {
            let go = ui.almanac.kept.as_ref().and_then(|kept| kept.go.clone());
            return go.into_iter().collect();
        }
        item::BACK => {
            mark(ui);
            show(ui, at.saturating_sub(1));
        }
        item::FORWARD => {
            mark(ui);
            show(ui, at + 1);
        }
        item::CONTENTS => turn(ui, Spot::Contents),
        item::STEP.. if nth(item::STEP) < at => {
            mark(ui);
            show(ui, nth(item::STEP));
        }
        item::ALL..item::STEP => {
            let whole = &mut ui.almanac.stops[at].whole;
            if !whole.remove(&hit.item) {
                whole.insert(hit.item);
            }
        }
        item::CHAPTER..item::ALL if nth(item::CHAPTER) < CHAPTERS.len() => {
            turn(ui, Spot::Chapter(nth(item::CHAPTER)));
        }
        _ => {}
    }
    Vec::new()
}
