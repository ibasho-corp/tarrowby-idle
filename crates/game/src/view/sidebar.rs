//! The sidebar's view (architecture §13.5): the game's name, the content's
//! groups as folding headers with their pages under them, the fixed pages
//! (the bank, the pantry and the shop over them, the rest under),
//! and the characteristics' sets at its foot.
//!
//! Every page that has something in this version of the game is there from
//! the start ([`standing`], ticket 0424). One the player can't use yet has a
//! padlock and says what opens it: a page of actions opens once a skill it
//! hosts has an action whose requirements are met, the combat page once an
//! area can be entered. A page with nothing behind it yet is left out, and so
//! is a group of such pages. A group whose pages all have a padlock is folded
//! at first ([`shut`]). Each page row but a sheet's carries its lead skill's
//! (its first host's) level, whose fraction the skin draws as a one-pixel bar.

use std::collections::BTreeSet;

use rules::Sim;
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::ids::{GroupId, PageId};
use rules::state::Activity;
use rules::units::Pts;
use serde::Serialize;
use shuyi::prelude::Rect;

use super::scroll::ScrollView;
use super::{IconRef, Level};
use crate::fmt::Fmt;
use crate::pages::{closed, collection, homestead, is_work_of, works_of};
use crate::shell::intent::{Intent, PageRef};
use crate::shell::layout::{Region, Size};
use crate::text::Text;

/// What a sidebar row is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum RowKind {
    /// A group's folding header.
    #[default]
    Group,
    /// A content page.
    Page,
    /// A fixed page (Bank, Pantry, Shop, Collection, Almanac, Log, Settings).
    Fixed,
}

/// One row of the sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SidebarRow {
    /// What it is.
    pub kind: RowKind,
    /// The group's or page's id.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// A page's lead skill's level.
    pub level: Option<Level>,
    /// A group: whether it is unfolded (none for a page).
    pub open: Option<bool>,
    /// A page: the one shown.
    pub current: bool,
    /// A page, or a shut group's page: the running action is on it.
    pub active: bool,
    /// A page, or a shut group's page: something on it is done and waits.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
    /// The word that says something on it is new, until it is looked at; else
    /// nothing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// What opens a page that has a padlock, in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
    /// A shut group whose pages all have a padlock: how many they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shut: Option<usize>,
}

/// A characteristics' set at the sidebar's foot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CharLine {
    /// The set's id (`brawn`).
    pub id: String,
    /// Its name.
    pub name: String,
    /// The mean of its characteristics.
    pub level: Level,
    /// The level with two decimals.
    pub text: String,
}

/// The sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SidebarView {
    /// The game's name, at its top.
    pub title: String,
    /// Every row, top to bottom.
    pub rows: Vec<SidebarRow>,
    /// The window of them its list shows.
    pub scroll: ScrollView,
    /// The characteristics' sets.
    pub chars: Vec<CharLine>,
}

/// A row before its words: what [`rows`] lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowRef {
    /// A group.
    Group(GroupId),
    /// A content page.
    Page(PageId),
    /// A fixed page.
    Fixed(PageRef),
}

/// The least and the most a row of the sidebar's list is tall, in pixels:
/// one height, so many skills show at once (Nick, 2026-12-21).
pub const ROW_PX: (i32, i32) = (24, 24);

/// The rows of cells the guide's note takes of the sidebar.
const GUIDE_ROWS: i32 = 10;
/// The fewest rows of a sidebar with room for the note over its list.
const GUIDED_FROM: i32 = 36;

/// The sidebar's parts: the title over a rule, the list, the guide's note
/// while there is one, and the characteristics side by side under another
/// rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarParts {
    /// The game's name.
    pub title: Region,
    /// The rows.
    pub list: Region,
    /// The guide's note; no cells without one.
    pub guide: Region,
    /// The rule over the footer.
    pub rule: Region,
    /// The characteristics.
    pub footer: Region,
}

impl SidebarParts {
    /// The parts of the sidebar `region`, with the guide's note when
    /// `guided`: over the characteristics, where it lies on no page.
    pub fn of(region: &Region, guided: bool) -> SidebarParts {
        let guided = guided && region.cells.h >= GUIDED_FROM;
        let rows = region.split_rows(&[
            Size::Cells(3),
            Size::Cells(1),
            Size::Fill,
            Size::Cells(if guided { GUIDE_ROWS } else { 0 }),
            Size::Cells(1),
            Size::Cells(3),
        ]);
        let get = |i: usize| {
            rows.get(i)
                .copied()
                .unwrap_or(Region::new(Rect::new(0, 0, 0, 0), region.cell))
        };
        SidebarParts {
            title: get(0),
            list: get(2),
            guide: get(3),
            rule: get(4),
            footer: get(5),
        }
    }

    /// How tall a row of the list is, of `rows`, in pixels: as tall as
    /// lets them all show, between [`ROW_PX`]'s bounds.
    pub fn row_px(&self, rows: usize) -> i32 {
        let rows = i32::try_from(rows).unwrap_or(i32::MAX).max(1);
        let fits = self.list.px().h / rows / 2 * 2;
        fits.clamp(ROW_PX.0, ROW_PX.1)
    }

    /// How many of its `rows` the list shows.
    pub fn list_rows(&self, rows: usize) -> usize {
        usize::try_from(self.list.px().h / self.row_px(rows)).unwrap_or(0)
    }
}

/// What a click on row `row` of the sidebar asks for: a page row opens its
/// page, a group row folds or opens its group.
pub fn row_intent(view: &SidebarView, row: usize) -> Option<Intent> {
    let row = view.rows.get(row)?;
    Some(match row.kind {
        RowKind::Group => Intent::Fold(row.id.clone()),
        RowKind::Page | RowKind::Fixed => Intent::Open(PageRef::from_id(&row.id)),
    })
}

/// How a page stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It can be used.
    Open,
    /// It can't be used yet: it is in the menu with a padlock.
    Locked,
    /// Nothing is behind it in this version: the menu lacks it.
    Empty,
}

/// How `page` stands in `sim`'s world.
pub fn standing(sim: &Sim, page: &PageRef) -> Standing {
    let open = match page {
        PageRef::Page(id) => match sim.content.pages.find(id) {
            Some((_, page)) => return standing_of(sim, page),
            None => return Standing::Empty,
        },
        PageRef::Homestead if !homestead::has_work(&sim.content) => return Standing::Empty,
        PageRef::Homestead => homestead::open(sim),
        PageRef::Collection => collection::begun(sim),
        _ => true,
    };
    if open {
        Standing::Open
    } else {
        Standing::Locked
    }
}

/// How the content's page `page` stands.
pub fn standing_of(sim: &Sim, page: &PageDef) -> Standing {
    let content = &sim.content;
    if open(sim, page) {
        return Standing::Open;
    }
    let has_work = match page.layout {
        PageLayout::Combat => content.areas.iter().next().is_some(),
        _ => works_of(content, page).next().is_some(),
    };
    if has_work {
        Standing::Locked
    } else {
        Standing::Empty
    }
}

/// Whether the menu has `page`, open or with a padlock.
pub fn listed(sim: &Sim, page: &PageDef) -> bool {
    standing_of(sim, page) != Standing::Empty
}

/// Whether `page` has something to do in `sim`'s world. What is worn has a
/// page from the start: the first sword and shield are on it.
pub fn open(sim: &Sim, page: &PageDef) -> bool {
    let content = &sim.content;
    match page.layout {
        PageLayout::Sheet | PageLayout::Character | PageLayout::Gear | PageLayout::Kit => true,
        PageLayout::Combat => content
            .areas
            .iter()
            .any(|(_, area)| sim.first_unmet(&area.requires).is_none()),
        _ => page.hosts.iter().any(|skill| {
            content.actions_of_skill.get(skill).is_some_and(|actions| {
                let shown = |a| is_work_of(page, content.actions.get(a));
                actions.iter().any(|&a| sim.unlocked(a) && shown(a))
            })
        }),
    }
}

/// The pages of group `group` that the menu has, in their order.
fn pages_of(sim: &Sim, group: GroupId) -> Vec<PageId> {
    let mut pages: Vec<(u16, &str, PageId)> = sim
        .content
        .pages
        .iter()
        .filter(|(_, p)| p.group == group && listed(sim, p))
        .map(|(id, p)| (p.sort, p.id.as_str(), id))
        .collect();
    pages.sort_unstable();
    pages.into_iter().map(|(_, _, id)| id).collect()
}

/// Whether every page of `pages` has a padlock.
fn all_locked(sim: &Sim, pages: &[PageId]) -> bool {
    let mut pages = pages.iter().map(|&p| sim.content.pages.get(p));
    pages.all(|p| standing_of(sim, p) == Standing::Locked)
}

/// The groups folded shut, by id: those the player `folded`, and until the
/// player has `unfolded` it one whose pages all have a padlock.
pub fn shut(sim: &Sim, folded: &BTreeSet<String>, unfolded: &BTreeSet<String>) -> BTreeSet<String> {
    let groups = sim.content.groups.iter();
    let locked =
        groups.filter(|(id, g)| !unfolded.contains(&g.id) && all_locked(sim, &pages_of(sim, *id)));
    let locked = locked.map(|(_, g)| g.id.clone());
    folded.iter().cloned().chain(locked).collect()
}

/// How many of the fixed pages stand over the groups: the bank, the
/// pantry, the shop and the homestead, which every page's work comes back to, never
/// scrolled away at first.
const ON_TOP: usize = 4;

/// The sidebar's rows: the bank, the pantry, the shop and the homestead; each
/// group with a page in the menu, its pages under it unless it is in `folded`; then the other
/// fixed pages.
pub fn rows(sim: &Sim, folded: &BTreeSet<String>) -> Vec<RowRef> {
    let mut groups: Vec<(u16, &str, GroupId)> = sim
        .content
        .groups
        .iter()
        .map(|(id, g)| (g.sort, g.id.as_str(), id))
        .collect();
    groups.sort_unstable();
    let there = |page: &PageRef| standing(sim, page) != Standing::Empty;
    let mut fixed = PageRef::FIXED.into_iter().map(RowRef::Fixed);
    // cut: the others go under the groups, below.
    let top = fixed.by_ref().take(ON_TOP);
    let mut rows: Vec<RowRef> = top
        .filter(|row| matches!(row, RowRef::Fixed(page) if there(page)))
        .collect();
    for (_, name, group) in groups {
        let pages = pages_of(sim, group);
        if pages.is_empty() {
            continue;
        }
        rows.push(RowRef::Group(group));
        if !folded.contains(name) {
            rows.extend(pages.into_iter().map(RowRef::Page));
        }
    }
    rows.extend(fixed);
    rows
}

/// The place of `page` among `rows`, if it is there.
pub fn place(sim: &Sim, rows: &[RowRef], page: &PageRef) -> Option<usize> {
    rows.iter().position(|row| match (row, page) {
        (RowRef::Fixed(fixed), _) => fixed == page,
        (RowRef::Page(id), PageRef::Page(name)) => sim.content.pages.get(*id).id == *name,
        _ => false,
    })
}

/// The first page that is open, the page a new shell opens on: the bank
/// when no content page is.
pub fn first_page(sim: &Sim) -> PageRef {
    rows(sim, &BTreeSet::new())
        .into_iter()
        .find_map(|row| match row {
            RowRef::Page(id) => {
                let page = sim.content.pages.get(id);
                open(sim, page).then(|| PageRef::Page(page.id.clone()))
            }
            _ => None,
        })
        .unwrap_or(PageRef::Bank)
}

/// The page the running activity is on: the page of the worked action's
/// skill, or the combat page while fighting.
pub fn active_page(sim: &Sim) -> Option<PageId> {
    let content = &sim.content;
    match &sim.world.activity {
        Activity::Working(work) => {
            content
                .skills
                .get(content.actions.get(work.action).skill)
                .page
        }
        Activity::Fighting(_) => content
            .pages
            .iter()
            .find(|(_, p)| p.layout == PageLayout::Combat)
            .map(|(id, _)| id),
        _ => None,
    }
}

/// The level of `page`'s lead skill, its first host; a sheet's skills have
/// none before the others.
pub fn lead_level(sim: &Sim, page: &PageDef) -> Option<Level> {
    let lead = page.hosts.first();
    let lead = lead.filter(|_| page.layout != PageLayout::Sheet);
    lead.map(|&s| Level::of(sim.world.skill(s)))
}

/// The characteristics' sets, by id (content gives them no order of
/// their own), each the mean of its characteristics' points.
pub fn char_lines(sim: &Sim, text: &Text<'_>, fmt_mark: &str) -> Vec<CharLine> {
    let mut sets: Vec<(&str, u64, u64)> = Vec::new();
    for (id, def) in sim.content.chars.iter() {
        let points = sim
            .world
            .chars
            .get(usize::from(id.0))
            .copied()
            .unwrap_or(Pts::ZERO);
        match sets.iter_mut().find(|(g, _, _)| *g == def.group) {
            Some(set) => {
                set.1 += u64::from(points.0);
                set.2 += 1;
            }
            None => sets.push((def.group.as_str(), u64::from(points.0), 1)),
        }
    }
    sets.sort_unstable_by_key(|(group, _, _)| *group);
    sets.into_iter()
        .map(|(group, sum, n)| {
            let mean = Pts(u32::try_from(sum / n.max(1)).unwrap_or(u32::MAX));
            let level = Level::of(mean);
            CharLine {
                id: group.to_owned(),
                name: text.get(&format!("char_group.{group}")),
                level,
                text: level.two_decimals(fmt_mark),
            }
        })
        .collect()
}

/// The sidebar of `sim`'s world: `rows` (from [`rows`]) with their words,
/// the page shown `page`, and the list's window `scroll`.
pub fn build(
    sim: &Sim,
    rows: &[RowRef],
    folded: &BTreeSet<String>,
    page: &PageRef,
    scroll: ScrollView,
    text: &Text<'_>,
    fmt: &Fmt,
) -> SidebarView {
    let content = &sim.content;
    let active = active_page(sim);
    let rows = rows
        .iter()
        .map(|row| match row {
            RowRef::Group(id) => {
                let group = content.groups.get(*id);
                let shut = folded.contains(&group.id);
                // Shut, it says what its hidden pages would.
                let hidden = if shut { pages_of(sim, *id) } else { Vec::new() };
                let waits = |p: &PageId| crate::pages::ready(sim, content.pages.get(*p));
                SidebarRow {
                    kind: RowKind::Group,
                    id: group.id.clone(),
                    icon: IconRef::new(group.icon.clone()),
                    name: text.get(&format!("group.{}", group.id)),
                    open: Some(!shut),
                    active: active.is_some_and(|p| hidden.contains(&p)),
                    ready: hidden.iter().any(waits),
                    shut: (shut && all_locked(sim, &hidden)).then_some(hidden.len()),
                    ..SidebarRow::default()
                }
            }
            RowRef::Page(id) => {
                let def = content.pages.get(*id);
                let at = PageRef::Page(def.id.clone());
                SidebarRow {
                    kind: RowKind::Page,
                    id: def.id.clone(),
                    icon: IconRef::new(def.icon.clone()),
                    name: text.get(&format!("page.{}", def.id)),
                    level: lead_level(sim, def),
                    current: *page == at,
                    active: active == Some(*id),
                    ready: crate::pages::ready(sim, def),
                    locked: closed::opens(sim, &at, text),
                    ..SidebarRow::default()
                }
            }
            RowRef::Fixed(fixed) => SidebarRow {
                kind: RowKind::Fixed,
                id: fixed.id().to_owned(),
                icon: IconRef::new(format!("page.{}", fixed.id())),
                name: text.get(&format!("page.{}", fixed.id())),
                current: page == fixed,
                ready: match fixed {
                    PageRef::Bank => !sim.world.bank.hold.is_empty(),
                    PageRef::Homestead => homestead::any_waits(sim),
                    _ => false,
                },
                locked: closed::opens(sim, fixed, text),
                ..SidebarRow::default()
            },
        })
        .collect();
    SidebarView {
        title: text.get("title.name"),
        rows,
        scroll,
        chars: char_lines(sim, text, fmt.decimal()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;

    fn sim() -> Sim {
        Sim::new(fixtures::tiny(), 7)
    }

    /// The index of skill `id` in `sim`'s world.
    fn skill(sim: &Sim, id: &str) -> usize {
        let found = sim.content.skills.find(id).map(|(s, _)| usize::from(s.0));
        found.unwrap_or_else(|| panic!("no skill {id}"))
    }

    fn ids(sim: &Sim, rows: &[RowRef]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                RowRef::Group(id) => format!("group {}", sim.content.groups.get(*id).id),
                RowRef::Page(id) => format!("page {}", sim.content.pages.get(*id).id),
                RowRef::Fixed(page) => format!("fixed {}", page.id()),
            })
            .collect()
    }

    #[test]
    fn a_page_is_open_once_a_hosted_skill_has_an_unlocked_action() {
        let mut sim = sim();
        let all = rows(&sim, &BTreeSet::new());
        assert_eq!(
            ids(&sim, &all),
            [
                "fixed bank",
                "fixed pantry",
                "fixed shop",
                "group gathering",
                "page woodland",
                "fixed collection",
                "fixed almanac",
                "fixed log",
                "fixed settings"
            ]
        );
        assert_eq!(first_page(&sim), PageRef::Page("woodland".to_owned()));
        // Every action needs Woodcutting 90: the page has a padlock, and the
        // new shell opens on another.
        let text = fixtures::TINY.replace(
            r#"requires: [Skill("woodcutting", "{m.tier_req}")],"#,
            r#"requires: [Skill("woodcutting", "90")],"#,
        );
        let file = rules::content::ContentFile {
            path: "locked.ron",
            text: &text,
        };
        let locked = rules::Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}"));
        sim = Sim::new(std::sync::Arc::new(locked), 7);
        let woodland = PageRef::Page("woodland".to_owned());
        let same = rows(&sim, &BTreeSet::new());
        assert_eq!(ids(&sim, &same)[4], "page woodland");
        assert_eq!(standing(&sim, &woodland), Standing::Locked);
        assert_eq!(first_page(&sim), PageRef::Bank);
        // Its group is folded until the player opens it.
        let none = BTreeSet::new();
        let gathering = BTreeSet::from(["gathering".to_owned()]);
        assert_eq!(shut(&sim, &none, &none), gathering);
        assert_eq!(shut(&sim, &none, &gathering), none);
        // Raising the skill unlocks them again.
        let woodcutting = skill(&sim, "woodcutting");
        sim.world.skills[woodcutting] = Pts::points(90);
        assert_eq!(standing(&sim, &woodland), Standing::Open);
        assert_eq!(shut(&sim, &none, &none), none);
    }

    #[test]
    fn a_folded_group_hides_its_pages() {
        let sim = sim();
        let folded = BTreeSet::from(["gathering".to_owned()]);
        let rows = rows(&sim, &folded);
        assert_eq!(
            ids(&sim, &rows)[3..5],
            ["group gathering", "fixed collection"]
        );
    }

    #[test]
    fn the_lead_skill_and_the_characteristics_show_their_levels() {
        let mut sim = sim();
        let woodcutting = skill(&sim, "woodcutting");
        sim.world.skills[woodcutting] = Pts(12_345_678);
        let page = sim.content.pages.find("woodland").map(|(_, p)| p.clone());
        let page = page.unwrap_or_else(|| panic!("no woodland"));
        assert_eq!(
            lead_level(&sim, &page),
            Some(Level {
                whole: 12,
                micro: 345_678
            })
        );
        // A sheet's first skill leads none of the others.
        let sheet = PageDef {
            layout: PageLayout::Sheet,
            ..page
        };
        assert_eq!(lead_level(&sim, &sheet), None);
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &sim.content.text);
        sim.world.chars = vec![Pts(10_000_000), Pts(12_420_000)];
        let lines = char_lines(&sim, &text, ".");
        let got: Vec<(&str, &str)> = lines
            .iter()
            .map(|l| (l.id.as_str(), l.text.as_str()))
            .collect();
        assert_eq!(got, [("brawn", "10.00"), ("wits", "12.42")]);
    }

    #[test]
    fn the_view_marks_the_page_shown_and_the_running_one() {
        let mut sim = sim();
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let content = sim.content.clone();
        let text = Text::over(&ctx, &content.text);
        let fmt = Fmt::of(&ctx);
        let fell = sim.content.actions.find("fell_birch").map(|(id, _)| id);
        let fell = fell.unwrap_or_else(|| panic!("no fell_birch"));
        let start = rules::Command::Start {
            action: fell,
            target: None,
            until: rules::state::Until::Forever,
        };
        sim.apply_to(&start, &mut rules::event::Discard)
            .unwrap_or_else(|e| panic!("{e:?}"));
        let folded = BTreeSet::new();
        let all = rows(&sim, &folded);
        let page = PageRef::Page("woodland".to_owned());
        let view = build(
            &sim,
            &all,
            &folded,
            &page,
            ScrollView::default(),
            &text,
            &fmt,
        );
        assert_eq!(view.title, ctx.text("title.name"));
        assert_eq!(view.rows[0].kind, RowKind::Fixed);
        assert_eq!(view.rows[0].name, ctx.text("page.bank"));
        let woodland = &view.rows[4];
        assert_eq!(woodland.name, "Woodland");
        assert!(woodland.current && woodland.active);
        assert_eq!(view.rows[3].open, Some(true));
        assert_eq!(view.rows[3].name, "Gathering");
        assert_eq!(view.chars.len(), 2);
        // Its group shut, the light is on the group.
        let folded = BTreeSet::from(["gathering".to_owned()]);
        let all = rows(&sim, &folded);
        let scroll = ScrollView::default();
        let view = build(&sim, &all, &folded, &page, scroll, &text, &fmt);
        assert_eq!(view.rows[3].open, Some(false));
        assert!(view.rows[3].active && !view.rows[3].ready);
    }

    #[test]
    fn the_parts_fill_the_sidebar_and_its_rows_fit_the_list() {
        let region = Region::new(Rect::new(0, 0, 28, 45), (8, 16));
        let parts = SidebarParts::of(&region, false);
        assert_eq!(parts.title.cells, Rect::new(0, 0, 28, 3));
        assert_eq!(parts.list.cells, Rect::new(0, 4, 28, 37));
        assert_eq!(parts.rule.cells.y, 41);
        assert_eq!(parts.footer.cells, Rect::new(0, 42, 28, 3));
        // 592 pixels: a row is as tall however many there are, and past
        // what fits the list scrolls.
        assert_eq!((parts.row_px(12), parts.list_rows(12)), (24, 24));
        assert_eq!((parts.row_px(45), parts.list_rows(45)), (24, 24));
        assert!(parts.guide.is_empty());
        // The guide's note takes the list's foot, and leaves room for every
        // row of the slice.
        let guided = SidebarParts::of(&region, true);
        assert_eq!(guided.guide.cells, Rect::new(0, 31, 28, 10));
        assert_eq!(guided.footer, parts.footer);
        assert_eq!(guided.list_rows(17), 18);
    }
}
