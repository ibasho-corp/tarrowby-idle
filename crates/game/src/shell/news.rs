//! What has opened (ticket 0392, `docs/design/progression.md` §2): a page or a
//! skill that can be worked for the first time is told of, once, by a toast a
//! click on which goes there, by a line of the log and of the away report, and
//! by a mark on its row of the menu and its tab until the player looks.
//!
//! What a new world has open is no news. A skill beside a page's first one,
//! open or not when its page is, is told of once the player knows the page:
//! after [`JOBS`] jobs there, and with the guide's goal elsewhere. So Forestry
//! comes up as the first logs are in, and not on the first screen.
//!
//! A tab that opens later than its skill, as Joinery does, has no toast: only
//! its mark. So has the shop's tab of lessons.
//!
//! What was told, and what of it is still marked, is kept in the save, in this
//! file's words ([`News::text`]). A save from before has none: all it has open
//! is known.

use std::collections::BTreeSet;

use rules::content::RenameKind;
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::ids::{ActionId, PageId, SkillId};
use rules::work::familiarity::completions;
use rules::{Content, Sim};

use super::intent::PageRef;
use super::state::UiState;
use crate::pages::{self, Place, collection, homestead, kitchen, shop, tabs};
use crate::text::Text;
use crate::view::overlay::AwayRow;
use crate::view::sidebar::{self, RowKind};
use crate::view::{IconRef, PageView, ShellView};

/// The jobs done on a page before its other skills are told of.
pub const JOBS: u32 = 6;
/// The names a toast gives before it counts the rest.
const NAMED: usize = 3;
/// The most letters they take together.
const ROOM: usize = 26;
/// The ticks between two looks at what is open, unless a level says so.
const EVERY: u32 = 30;

/// Something that opened, named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// Whether it is a skill, on a page that was open already.
    pub skill: bool,
    /// Its name.
    pub name: String,
    /// Where it is, in words.
    pub at: String,
    /// What it is, in a sentence.
    pub about: String,
    /// Its icon's id.
    pub icon: String,
    /// Where a click goes.
    pub place: Place,
}

/// What was told of as open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The pages and skills that are no news any more, by [`page_key`] and
    /// [`skill_key`].
    known: BTreeSet<String>,
    /// Those of them the player has not looked at yet.
    fresh: BTreeSet<String>,
    /// The ticks until the next look.
    wait: u32,
    /// What opened in the time away last told of.
    pub away: Vec<Opening>,
}

/// A page's own word in what is kept.
// check-text: not player text, a stored word
fn page_key(id: &str) -> String {
    format!("page.{id}")
}

/// A skill's.
// check-text: not player text, a stored word
fn skill_key(content: &Content, skill: SkillId) -> String {
    format!("skill.{}", content.skills.get(skill).id)
}

/// What the kept `word` is now: the word of a skill that became part of another
/// is the other's.
// check-text: not player text, a stored word
fn now(content: &Content, word: &str) -> String {
    let was = word.strip_prefix("skill.");
    let joined = was.and_then(|was| content.renames.get(RenameKind::Skill, was));
    joined.map_or_else(|| word.to_owned(), |to| format!("skill.{to}"))
}

/// What the words of tabs begin with.
// check-text: not player text, a stored word
const TAB: &str = "tab.";

/// The tabs of `page` with work open on them: each its place, its word and
/// the skill of the first work open there. One skill may have several, which
/// open one after another.
fn tabs_open(sim: &Sim, page: &PageDef) -> Vec<(u8, String, SkillId)> {
    let mut open = Vec::new();
    for (at, (tab, actions)) in (0u8..).zip(tabs(sim, page)) {
        let first = actions.into_iter().find(|&action| sim.unlocked(action));
        if let (Some(tab), Some(first)) = (tab, first) {
            let key = format!("{TAB}{}.{}", page.id, page.tabs[tab].id);
            open.push((at, key, sim.content.actions.get(first).skill));
        }
    }
    open
}

/// The word of the shop's tab of lessons.
// check-text: not player text, a stored word
const LESSONS: &str = "shop.lessons";

/// What the words of great beasts' visits begin with.
// check-text: not player text, a stored word
const BEAST: &str = "beast.";

/// The word of the visit of the great beast that is here.
fn beast_key(sim: &Sim) -> Option<String> {
    pages::hunt::visit(sim).map(|n| format!("{BEAST}{n}"))
}

/// Each skill with work open on `page`, with the first tab and action that
/// has some, in the tabs' order.
fn open_on(sim: &Sim, page: &PageDef) -> Vec<(SkillId, u8, ActionId)> {
    let mut open: Vec<(SkillId, u8, ActionId)> = Vec::new();
    for (tab, (_, actions)) in (0u8..).zip(tabs(sim, page)) {
        for action in actions {
            let skill = sim.content.actions.get(action).skill;
            if open.iter().all(|(have, ..)| *have != skill) && sim.unlocked(action) {
                open.push((skill, tab, action));
            }
        }
    }
    open
}

/// The pages of work and of fights that are open. What is worn has its page
/// from the start, so it is never news.
fn pages_open(sim: &Sim) -> impl Iterator<Item = (PageId, &PageDef)> {
    let sheet = |p: &PageDef| {
        use PageLayout::{Character, Gear, Sheet};
        matches!(p.layout, Sheet | Character | Gear)
    };
    let all = sim.content.pages.iter();
    all.filter(move |(_, p)| !sheet(p) && sidebar::open(sim, p))
}

/// The fixed pages that have a padlock at the start and are open now.
fn fixed_open(sim: &Sim) -> impl Iterator<Item = PageRef> {
    let open = [
        (PageRef::Homestead, homestead::open(sim)),
        (PageRef::Collection, collection::begun(sim)),
    ];
    open.into_iter()
        .filter_map(|(page, open)| open.then_some(page))
}

/// The jobs done of the skills `of` takes.
fn jobs(sim: &Sim, of: impl Fn(SkillId) -> bool) -> u32 {
    let content = &sim.content;
    let skills = content.actions_of_skill.iter().filter(|(s, _)| of(**s));
    let actions = skills.flat_map(|(_, actions)| actions);
    actions.fold(0, |n, &a| n.saturating_add(completions(&sim.world, a)))
}

impl News {
    /// What `text`, the save of `sim`'s world, says; for a save with nothing
    /// on it, what `sim` has open is known, but for the skills a world that
    /// has done nothing yet is told of later.
    pub fn read(text: &str, sim: &Sim) -> News {
        let words = |part: &str| {
            let words = part.split(',').filter(|w| !w.is_empty());
            words.map(|w| now(&sim.content, w)).collect()
        };
        if let Some((known, fresh)) = text.split_once(';') {
            let mut news = News {
                known: words(known),
                fresh: words(fresh),
                ..News::default()
            };
            // One from before tabs were marked: those open are no news.
            if !news.known.iter().any(|w| w.starts_with(TAB)) {
                news.know_tabs(sim);
            }
            return news;
        }
        let begun = sim.world.now.0 > 0;
        let mut news = News::default();
        for (_, page) in pages_open(sim) {
            news.known.insert(page_key(&page.id));
            let open = open_on(sim, page).into_iter();
            // cut: a new game knows only the first of each page; the others are news.
            let told = open.take(if begun { usize::MAX } else { 1 });
            let told = told.map(|(skill, ..)| skill_key(&sim.content, skill));
            news.known.extend(told);
        }
        let fixed = fixed_open(sim).map(|page| page_key(page.id()));
        news.known.extend(fixed);
        news.known
            .extend(shop::lessons_open(sim).map(|_| LESSONS.to_owned()));
        news.know_tabs(sim);
        news
    }

    /// The tabs open in `sim`'s world are no news.
    fn know_tabs(&mut self, sim: &Sim) {
        for (_, page) in pages_open(sim) {
            let open = tabs_open(sim, page).into_iter();
            self.known.extend(open.map(|(_, key, _)| key));
        }
    }

    /// Marks the tabs of `page` that opened since the last look: a skill that
    /// is known has work on one more. One that opens with its page or its
    /// skill is marked by them.
    fn look_at_tabs(&mut self, sim: &Sim, page: &PageDef, new_page: bool) {
        for (_, key, skill) in tabs_open(sim, page) {
            let skill = skill_key(&sim.content, skill);
            let known = self.known.contains(&skill);
            if (known || new_page) && self.known.insert(key.clone()) {
                let told = new_page || self.fresh.contains(&skill);
                self.fresh.extend((!told).then_some(key));
            }
        }
    }

    /// The same as text, for the save.
    pub fn text(&self) -> String {
        let words = |set: &BTreeSet<String>| set.iter().cloned().collect::<Vec<_>>().join(",");
        format!("{};{}", words(&self.known), words(&self.fresh))
    }

    /// `ticks` pass; whether it is time to [`look`](Self::look), as it is at
    /// once when `now`.
    pub fn due(&mut self, ticks: u32, now: bool) -> bool {
        self.wait = self.wait.saturating_sub(ticks);
        let due = now || self.wait == 0;
        if due {
            self.wait = EVERY;
        }
        due
    }

    /// What of `sim`'s world opened and was not told of yet, the guide's goal
    /// being on `guided`. It is known from now on, and marked.
    pub fn look(&mut self, sim: &Sim, guided: Option<&str>, text: &Text<'_>) -> Vec<Opening> {
        let content = &sim.content;
        let mut all = Vec::new();
        // A great beast has a toast of its own: here it is only marked. One that
        // is gone is forgotten.
        let beast = beast_key(sim);
        for words in [&mut self.known, &mut self.fresh] {
            words.retain(|w| !w.starts_with(BEAST) || Some(w) == beast.as_ref());
        }
        if let Some(beast) = beast
            && self.known.insert(beast.clone())
        {
            self.fresh.insert(beast);
        }
        for (_, page) in pages_open(sim) {
            let open = open_on(sim, page);
            let key = page_key(&page.id);
            if self.known.insert(key.clone()) {
                // Its first skill comes with it.
                let first = open.first().map(|(skill, ..)| *skill);
                self.known.extend(first.map(|s| skill_key(content, s)));
                self.fresh.insert(key);
                self.look_at_tabs(sim, page, true);
                all.push(page_opening(sim, page, first, text));
                continue;
            }
            for (skill, tab, action) in open {
                let key = skill_key(content, skill);
                if self.known.contains(&key) {
                    continue;
                }
                // The player found it alone.
                if jobs(sim, |s| s == skill) > 0 {
                    self.known.insert(key);
                    continue;
                }
                let early = jobs(sim, |s| page.hosts.contains(&s)) < JOBS;
                if early || guided == Some(page.id.as_str()) {
                    continue;
                }
                self.known.insert(key.clone());
                self.fresh.insert(key);
                all.push(skill_opening(sim, page, (skill, tab, action), text));
            }
            self.look_at_tabs(sim, page, false);
        }
        if shop::lessons_open(sim).is_some() && self.known.insert(LESSONS.to_owned()) {
            self.fresh.insert(LESSONS.to_owned());
        }
        for page in fixed_open(sim) {
            let id = page.id();
            let key = page_key(id);
            if self.known.insert(key.clone()) {
                all.push(Opening {
                    skill: false,
                    name: text.get(&key),
                    at: text.get(&format!("open.{id}_at")),
                    about: text.get(&format!("open.{id}")),
                    icon: key.clone(),
                    place: Place {
                        page: id.to_owned(),
                        ..Place::default()
                    },
                });
                self.fresh.insert(key);
            }
        }
        all
    }

    /// The player looks at what `ui` shows: it is marked no more.
    fn visit(&mut self, sim: &Sim, ui: &UiState) {
        if self.fresh.is_empty() || ui.modal.is_some() {
            return;
        }
        // Fought, it is no news.
        if pages::hunt::fought(sim) {
            self.fresh.retain(|w| !w.starts_with(BEAST));
        }
        self.fresh.remove(&page_key(ui.page.id()));
        if ui.page == PageRef::Shop && shop::lessons_open(sim) == Some(ui.tab()) {
            self.fresh.remove(LESSONS);
        }
        if kitchen::shown(sim, ui) {
            // Its own tab, past those of the work.
            return;
        }
        let Some((_, page)) = pages::page_of(sim, ui) else {
            return;
        };
        let tabs = tabs(sim, page);
        let shown = pages::shown_tab(ui, tabs.len());
        if pages::hunt::tab_of(page).map(usize::from) == Some(shown) {
            self.fresh.retain(|w| !w.starts_with(BEAST));
        }
        let Some((_, actions)) = tabs.get(shown) else {
            return;
        };
        for &action in actions {
            let skill = sim.content.actions.get(action).skill;
            self.fresh.remove(&skill_key(&sim.content, skill));
        }
        let mut open = tabs_open(sim, page).into_iter();
        if let Some((_, key, _)) = open.find(|(at, ..)| usize::from(*at) == shown) {
            self.fresh.remove(&key);
        }
    }

    /// Whether the player has something on `page` to look at.
    fn marks(&self, content: &Content, page: &PageDef) -> bool {
        let mut hosts = page.hosts.iter();
        self.fresh.contains(&page_key(&page.id))
            || hosts.any(|&s| self.fresh.contains(&skill_key(content, s)))
            || self.tab_of(page)
            || pages::hunt::tab_of(page).is_some() && self.beast()
    }

    /// Whether a tab of `page` opened that the player has not looked at yet.
    fn tab_of(&self, page: &PageDef) -> bool {
        let own = format!("{TAB}{}.", page.id);
        self.fresh.iter().any(|w| w.starts_with(&own))
    }

    /// Whether a great beast is here that the player has not looked at yet.
    fn beast(&self) -> bool {
        self.fresh.iter().any(|w| w.starts_with(BEAST))
    }

    /// Whether the great beast that is here was looked at, or none is.
    fn beast_seen(&self, sim: &Sim) -> bool {
        beast_key(sim).is_none_or(|key| self.known.contains(&key) && !self.fresh.contains(&key))
    }

    /// Puts the marks on `view`'s rows of the menu and tabs.
    fn mark(&self, view: &mut ShellView, sim: &Sim, ui: &UiState, text: &Text<'_>) {
        if self.fresh.is_empty() {
            return;
        }
        let content = &sim.content;
        let word = text.get("pages.new");
        for row in &mut view.sidebar.rows {
            let marked = match row.kind {
                RowKind::Page => {
                    let page = content.pages.find(&row.id);
                    page.is_some_and(|(_, page)| self.marks(content, page))
                }
                RowKind::Fixed => {
                    self.fresh.contains(&page_key(&row.id))
                        || row.id == PageRef::Shop.id() && self.fresh.contains(LESSONS)
                }
                // A folded group hides its pages' marks.
                RowKind::Group if row.open == Some(false) => pages_open(sim).any(|(_, page)| {
                    content.groups.get(page.group).id == row.id && self.marks(content, page)
                }),
                RowKind::Group => false,
            };
            if marked {
                row.mark.clone_from(&word);
            }
        }
        if let PageView::Shop(view) = &mut view.page
            && self.fresh.contains(LESSONS)
            && let Some(tab) = shop::lessons_open(sim)
            && let Some(tab) = view.tabs.get_mut(usize::from(tab))
        {
            tab.mark.clone_from(&word);
        }
        let Some((_, page)) = pages::page_of(sim, ui) else {
            return;
        };
        if !self.marks(content, page) {
            return;
        }
        let beasts = pages::hunt::tab_of(page).filter(|_| self.beast());
        let tab = beasts.and_then(|tab| view.page.tabs_mut().get_mut(usize::from(tab)));
        if let Some(tab) = tab.filter(|tab| !tab.current) {
            tab.mark.clone_from(&word);
        }
        // The tab each skill is on first, the one the toast goes to; and those
        // that opened alone.
        let skills = open_on(sim, page).into_iter();
        let skills = skills.map(|(skill, tab, _)| (tab, skill_key(content, skill)));
        let own = tabs_open(sim, page).into_iter();
        for (tab, key) in skills.chain(own.map(|(tab, key, _)| (tab, key))) {
            let fresh = self.fresh.contains(&key);
            let tab = view.page.tabs_mut().get_mut(usize::from(tab));
            if let Some(tab) = tab.filter(|tab| fresh && !tab.current) {
                tab.mark.clone_from(&word);
            }
        }
    }

    /// The rows of the away report on what opened meanwhile.
    // check-text: not a data name, the opening's words in the player's language
    pub fn away_rows(&self, text: &Text<'_>) -> Vec<AwayRow> {
        let row = |o: &Opening| AwayRow {
            id: o.place.page.clone(),
            icon: IconRef::new(o.icon.clone()),
            name: o.name.clone(),
            value: o.at.clone(),
            note: text.get("pages.new"),
            ..AwayRow::default()
        };
        self.away.iter().map(row).collect()
    }
}

/// Notes what `ui`'s player looks at in `sim`'s world, and puts the marks of
/// the rest on `view`.
pub fn settle(ui: &mut UiState, sim: &Sim, view: &mut ShellView, text: &Text<'_>) {
    let mut news = std::mem::take(&mut ui.news);
    news.visit(sim, ui);
    if news.beast_seen(sim) {
        ui.toasts.beast_seen();
    }
    news.mark(view, sim, ui, text);
    ui.news = news;
}

/// The news that `page` opened, whose `first` skill can be worked.
// check-text: not a data name, text keys
fn page_opening(sim: &Sim, page: &PageDef, first: Option<SkillId>, text: &Text<'_>) -> Opening {
    let content = &sim.content;
    let group = text.get(&format!("group.{}", content.groups.get(page.group).id));
    let about = text.find(&format!("page.{}.about", page.id));
    let of_skill = || pages::about(&content.skills.get(first?).id, text);
    Opening {
        skill: false,
        name: text.get(&format!("page.{}", page.id)),
        at: text.ctx().text_with("open.page_at", &[("group", &group)]),
        about: about.or_else(of_skill).unwrap_or_default(),
        icon: page.icon.clone(),
        place: Place {
            page: page.id.clone(),
            ..Place::default()
        },
    }
}

/// The news that `skill` can be worked on `page`: its action on its tab.
// check-text: not a data name, text keys
fn skill_opening(
    sim: &Sim,
    page: &PageDef,
    (skill, tab, action): (SkillId, u8, ActionId),
    text: &Text<'_>,
) -> Opening {
    let content = &sim.content;
    let def = content.skills.get(skill);
    let on = text.get(&format!("page.{}", page.id));
    let tabs = tabs(sim, page);
    let own = tabs.get(usize::from(tab)).and_then(|(tab, _)| *tab);
    let at = match own {
        Some(own) => {
            let tab = text.get(&format!("tab.{}.{}", page.id, page.tabs[own].id));
            let words = [("page", &on as _), ("tab", &tab as _)];
            text.ctx().text_with("open.skill_at", &words)
        }
        None => on,
    };
    Opening {
        skill: true,
        name: text.get(&format!("skill.{}", def.id)),
        at,
        about: pages::about(&def.id, text).unwrap_or_default(),
        icon: def.icon.clone(),
        place: Place {
            page: page.id.clone(),
            tab,
            action: content.actions.get(action).id.clone(),
        },
    }
}

/// The words of a toast on `all` that opened: what, and where.
// check-text: not a data name, the openings' words in the player's language
pub fn words(all: &[Opening], text: &Text<'_>) -> [String; 2] {
    let ctx = text.ctx();
    if let [one] = all {
        // check-text: not player text, text keys
        let key = if one.skill { "open.skill" } else { "open.page" };
        return [ctx.text_with(key, &[("name", &one.name)]), one.at.clone()];
    }
    let names: Vec<&str> = all.iter().map(|o| o.name.as_str()).collect();
    let sep = text.get("combat.drop_sep");
    // As many as the toast has room for.
    let mut some = all.len().min(NAMED);
    while some > 1 && names[..some].join(&sep).chars().count() > ROOM {
        some -= 1;
    }
    let more = all.len() - some;
    let names = names[..some].join(&sep);
    let words = [("names", &names as _), ("n", &more as _)];
    // check-text: not player text, text keys
    let key = if more > 0 {
        "open.many_more"
    } else {
        "open.many"
    };
    [ctx.text_with(key, &words), text.get("open.many_at")]
}
