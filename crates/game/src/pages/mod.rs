//! The pages' bodies (architecture §13.6, §13.9): one file per kind of
//! body, each a plain view built from the world and the shell's state
//! (`build`) and the intents the pointer asks of it (`input`). Nothing
//! here paints; the glyph skin's painter of each lives in
//! `skin/glyph/<page>.rs`.
//!
//! This file holds what the skill pages share: which actions a page lists
//! on which of its tabs ([`tabs`]), and an action's numbers as the player
//! reads them ([`PlanView`]), every one of them from `Sim::plan`, so a
//! card or a recipe never promises a chance, a time or a quality the
//! rules don't roll. It also holds what the other pages share: a clock's
//! bar ([`BarView`]), a skill as a row ([`SkillRow`]) and a page's own
//! tabs ([`content_tabs`]).
//!
//! The game is played with the mouse alone (ADR-0011): `input` reads only
//! the pointer.

pub mod bag;
pub mod bank;
pub mod bench_list;
pub mod camps;
pub mod cards;
pub mod character;
pub mod closed;
pub mod collection;
pub mod combat;
pub mod draughts;
pub mod food;
pub mod gear;
pub mod gear_facts;
pub mod goods;
pub mod grove;
pub mod homestead;
pub mod hunt;
pub mod kitchen;
pub mod loads;
pub mod picks;
pub mod plots;
pub mod ranch;
pub mod rares;
pub mod roads;
pub mod search;
pub mod settings;
pub mod sheet;
pub mod shop;
pub mod standing;
pub mod treasure;
pub mod upgrade;
pub mod veins;
pub mod wear_facts;
pub mod workbench;

use std::collections::BTreeSet;

use rules::Sim;
use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::content::kinds::shop::Give;
use rules::content::kinds::skill::SkillKind;
use rules::content::kinds::tuning::CoreTuning;
use rules::ids::{ActionId, ItemId, PageId, SkillId, TagId, ToolKind};
use rules::projects;
use rules::refusal::Refusal;
use rules::state::{Activity, ImproveStep, Instance, Pick};
use rules::units::{Mult, Pts};
use rules::work::plan::Plan;
use rules::work::{self, familiarity, gain};
use serde::Serialize;
use shuyi::core::timer::Countdown;

use crate::fmt::{CHANCE_SCALE, Fmt, STEPS_PER_SECOND};
use crate::shell::intent::PageRef;
use crate::shell::state::UiState;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::sidebar;
use crate::view::{IconRef, Level, Motion, StackChip, TabView, ToolChip};

/// The kinds of action whose system hasn't landed on the skill pages.
const LATER: [ActionKind; 1] = [ActionKind::Enchant];

/// Whether `def` is work a page like `page` lists: a skill's it hosts, of a
/// kind that has landed. A wood is planted in the grove, on a tab of its own.
pub fn is_work_of(page: &PageDef, def: &ActionDef) -> bool {
    page.hosts.contains(&def.skill) && !LATER.contains(&def.kind) && def.kind != ActionKind::Grow
}

/// The works a page like `page` lists ([`is_work_of`]).
pub fn works_of<'a>(
    content: &'a Content,
    page: &'a PageDef,
) -> impl Iterator<Item = &'a ActionDef> {
    let hosts = page.hosts.iter();
    let all = hosts.filter_map(|skill| content.actions_of_skill.get(skill));
    let all = all.flatten().map(|&a| content.actions.get(a));
    all.filter(|def| is_work_of(page, def))
}

/// Whether the player can do anything with the tool `item` yet: some
/// action the pages show works with its kind, or some step of an upgrade
/// does (true for what is no tool).
pub fn has_use(content: &Content, item: ItemId) -> bool {
    let Some(tool) = &content.items.get(item).tool else {
        return true;
    };
    let mut steps = content.improve.iter().flat_map(|(_, p)| &p.steps);
    if steps.any(|step| step.uses == ImproveStep::Tool(tool.kind)) {
        return true;
    }
    content
        .actions
        .iter()
        .any(|(id, action)| works_with(content, id, tool.kind) && !LATER.contains(&action.kind))
}

/// An action's familiarity: its level and the completions behind it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FamiliarityView {
    /// Its level, 0 to 100, whose fraction the skin draws as a bar.
    pub level: Level,
    /// The completions of the action so far, success or not.
    pub done: u32,
    /// Its words (`Familiarity 3`).
    pub text: String,
    /// What it comes to give (`at 100: skill +5, 10% faster`).
    pub gives: String,
}

/// A thing a success may find.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FindView {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How likely one success is to bring it (`52%`).
    pub chance: String,
}

/// One attempt's numbers, as the player reads them: each from the
/// action's `Plan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlanView {
    /// The chance of success, in parts per billion (the plan's).
    pub chance_ppb: u32,
    /// The chance, in tenths of a percent.
    pub chance_pct_tenths: u16,
    /// The chance as text (`62%`).
    pub chance: String,
    /// The gain-rating pips lit, 1 to 5.
    pub stars: u8,
    /// One attempt's length in steps (the plan's).
    pub steps: u32,
    /// One attempt's length in tenths of a second.
    pub seconds_tenths: u32,
    /// The attempt's length as text (`5.4s`).
    pub time: String,
    /// The lowest and highest quality a success makes, raw (none for an
    /// action that makes nothing).
    pub ql: Option<(u32, u32)>,
    /// The quality range as text (`Quality 6.00-10.00`), or nothing.
    pub ql_text: String,
    /// The same with no unit (`6.00-10.00`), beside its hallmark.
    pub ql_span: String,
    /// The skill expected per hour (`+0.142000/h`).
    pub gain_per_hour: String,
    /// When its skill reaches the next level at it (`Level 38 in 2h 10m`);
    /// empty when it teaches nothing.
    pub next_level: String,
    /// The same with two decimals and no unit (`+0.14`), beside a label.
    pub gain: String,
    /// The outputs expected per hour (`611/h`), or nothing.
    pub made_per_hour: String,
    /// The same with no unit (`611`), beside a label.
    pub made: String,
    /// The stacks the inputs come from, with their quality.
    pub takes: Vec<StackChip>,
    /// What an attempt uses up, held or not, by the words of what it asks
    /// for (`Any bait`).
    pub uses: Vec<StackChip>,
    /// What a success may find, the surest first.
    pub finds: Vec<FindView>,
    /// The tool it uses.
    pub tool: Option<ToolChip>,
    /// The tool's quality's band ([`crate::skin::ql_band`]).
    pub tool_band: u8,
    /// Its familiarity.
    pub familiarity: FamiliarityView,
    /// How it moves while it runs.
    pub motion: Motion,
}

/// The labels of one attempt's numbers, in the player's language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PlanLabels {
    /// Of the chance.
    pub chance: String,
    /// Of the quality range.
    pub quality: String,
    /// Of an attempt's length.
    pub time: String,
    /// Of what an hour makes.
    pub made: String,
    /// Of the skill an hour gains.
    pub gain: String,
    /// Of what was never done.
    pub new: String,
    /// Of what it may find.
    pub finds: String,
    /// Of what it uses up.
    pub uses: String,
}

impl PlanLabels {
    /// The labels in `text`'s language, for `action`: what an hour of
    /// it makes is said in its skill's own word where that has one
    /// (`made.mining`, "Mined").
    // check-text: not a data name, text keys
    pub fn of(sim: &Sim, action: Option<ActionId>, text: &Text<'_>) -> PlanLabels {
        let content = &sim.content;
        let skill = action.map(|a| &content.skills.get(content.actions.get(a).skill).id);
        let own = skill.and_then(|id| text.find(&format!("made.{id}")));
        let made = own.map(|word| {
            text.ctx()
                .text_with("pages.label_made_own", &[("made", &word)])
        });
        PlanLabels {
            chance: text.get("pages.label_chance"),
            quality: text.get("pages.label_quality"),
            time: text.get("pages.label_time"),
            made: made.unwrap_or_else(|| text.get("pages.label_made")),
            gain: text.get("pages.label_gain"),
            new: text.get("pages.new"),
            finds: text.get("pages.finds"),
            uses: text.get("pages.uses"),
        }
    }
}

/// What a success of `def` brings when it may find something too: what it
/// makes, how many and how surely, then each find and its chance. A find of what
/// it gives anyway is left out: alone, its small chance reads as the work's.
fn finds(content: &Content, def: &ActionDef, text: &Text<'_>, fmt: &Fmt) -> Vec<FindView> {
    let Some(table) = def.extra.map(|t| content.loot.get(t)) else {
        return Vec::new();
    };
    let view = |item: ItemId, name: String, chance: u32| FindView {
        icon: IconRef::new(content.items.get(item).icon.clone()),
        name,
        chance: fmt.chance(chance),
    };
    let given = def.outputs.iter().map(|out| {
        let name = item_name(content, out.item, text);
        let count = match out.count {
            (1, 1) => return view(out.item, name, out.chance.0),
            (least, most) if least == most => most.to_string(),
            (least, most) => format!("{least}-{most}"),
        };
        let words = [("count", &count as _), ("item", &name as _)];
        let name = text.ctx().text_with("pages.count_of", &words);
        view(out.item, name, out.chance.0)
    });
    let odds = rules::loot::odds(table).into_iter();
    let more = odds.filter(|(item, _)| def.outputs.iter().all(|out| out.item != *item));
    let more = more.map(|(item, chance)| view(item, item_name(content, item, text), chance.0));
    given.chain(more).collect()
}

/// How far the player's skill is toward the level `refusal` asks for, both
/// in millionths of a point; none for any other refusal.
pub fn toward(sim: &Sim, refusal: &Refusal) -> Option<(u32, u32)> {
    let Refusal::Locked(Req::Skill(skill, level)) = refusal else {
        return None;
    };
    Some((sim.world.skill(*skill).0, level.0))
}

/// The same in words: the skill, how far it is and the level asked.
pub fn toward_text(sim: &Sim, refusal: &Refusal, text: &Text<'_>, fmt: &Fmt) -> String {
    let Refusal::Locked(Req::Skill(skill, level)) = refusal else {
        return String::new();
    };
    let name = text.get(&format!("skill.{}", sim.content.skills.get(*skill).id));
    let have = Level::of(sim.world.skill(*skill)).two_decimals(fmt.decimal());
    text.ctx().text_with(
        "pages.toward",
        &[("skill", &name), ("have", &have), ("need", &level.whole())],
    )
}

/// The tabs a skill page shows and the actions each lists, the lowest
/// level needed first (then the easiest, then content order). An
/// action goes on the tab its content names, else on the first tab of its
/// skill or its kind; a page with no tabs lists everything on one. A tab
/// with nothing to list is left out, and so are recipes not found yet and the
/// kinds whose system hasn't landed. Upgrading goes on a tab of its own kind
/// alone ([`upgrade`]).
pub fn tabs(sim: &Sim, page: &PageDef) -> Vec<(Option<usize>, Vec<ActionId>)> {
    let content = &sim.content;
    let mut out: Vec<(Option<usize>, Vec<ActionId>)> = if page.tabs.is_empty() {
        vec![(None, Vec::new())]
    } else {
        (0..page.tabs.len())
            .map(|i| (Some(i), Vec::new()))
            .collect()
    };
    for (id, def) in content.actions.iter() {
        if !is_work_of(page, def) {
            continue;
        }
        let own_tab = || page.tabs.iter().any(|t| t.kinds.contains(&def.kind));
        if def.kind == ActionKind::Improve && !own_tab() {
            continue;
        }
        if !rules::kitchen::knows(content, &sim.world, id) {
            continue;
        }
        // A project finished, or a grade under the one that stands.
        let over = def
            .project
            .and_then(|p| rules::projects::barred(content, &sim.world, p));
        if over.is_some() {
            continue;
        }
        let by_name = def
            .tab
            .as_ref()
            .and_then(|name| page.tabs.iter().position(|t| t.id == *name));
        let tab = by_name.or_else(|| {
            page.tabs
                .iter()
                .position(|t| t.skills.contains(&def.skill) || t.kinds.contains(&def.kind))
        });
        let slot = if page.tabs.is_empty() { Some(0) } else { tab };
        if let Some(i) = slot {
            out[i].1.push(id);
        }
    }
    // One with a body of its own shows whatever work there is.
    let grows = rules::grove::round(content).is_some();
    // Treasure waits for content that has caskets, the grove for its round.
    let own = |tab: &Option<usize>| match tab.and_then(|t| page.tabs[t].layout) {
        Some(PageLayout::Treasure) => content.caskets.iter().any(|(_, c)| c.from.is_some()),
        // Before the first one is found it says how they are ([`camps_shut`]).
        Some(PageLayout::Camps) => content.areas.iter().any(|(_, a)| a.camp.is_some()),
        Some(PageLayout::Grove) => grows,
        layout => layout.is_some(),
    };
    out.retain(|(tab, actions)| !actions.is_empty() || own(tab));
    for (_, actions) in &mut out {
        actions.sort_by_key(|&a| {
            let def = content.actions.get(a);
            (needs_level(def), def.difficulty, a)
        });
    }
    out
}

/// How the tab `ui` shows of a content page is laid out: as itself says,
/// else as its page does.
pub fn layout(sim: &Sim, ui: &UiState) -> Option<PageLayout> {
    let (_, page) = page_of(sim, ui)?;
    if page.tabs.iter().all(|t| t.layout.is_none()) {
        return Some(page.layout);
    }
    let tabs = tabs(sim, page);
    let tab = tabs.get(shown_tab(ui, tabs.len()));
    let own = tab.and_then(|(tab, _)| page.tabs.get((*tab)?)?.layout);
    Some(own.unwrap_or(page.layout))
}

/// The one skill of the tab `ui` shows, whose level the banner tells; none
/// for a tab of several.
pub fn skill_shown(sim: &Sim, ui: &UiState) -> Option<rules::SkillId> {
    let (_, page) = page_of(sim, ui)?;
    let tabs = tabs(sim, page);
    let (tab, _) = tabs.get(shown_tab(ui, tabs.len()))?;
    let tab = page.tabs.get((*tab)?)?;
    if tab.layout == Some(PageLayout::Grove) {
        let round = rules::grove::round(&sim.content)?;
        return Some(sim.content.actions.get(round).skill);
    }
    match tab.skills[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// Whether something on `page` is done and waits for the player (a crop
/// ripe, a load burnt with no room): its row of the sidebar has a mark. A
/// page's system adds its own answer here, by the page's id.
pub fn ready(sim: &Sim, page: &PageDef) -> bool {
    // check-text: not player text, a page's id
    if page.id == "ranch" && ranch::waits(sim) {
        return true;
    }
    // Caskets to open.
    // check-text: not player text, a page's id
    if page.id == "digging" {
        let mut held = sim.world.veins.caskets.held.keys();
        if held.any(|&c| !rules::hunt::camps::is_chest(&sim.content, c)) {
            return true;
        }
    }
    // A camp's chests, or a camp that waits.
    // check-text: not player text, a page's id
    if page.id == "combat" && camps::ready(sim) {
        return true;
    }
    // Crops to harvest.
    // check-text: not player text, a page's id
    if page.id == "farming" && plots::ripe(sim) > 0 {
        return true;
    }
    // A tree in the grove.
    let mut tabs = page.tabs.iter();
    if tabs.any(|t| t.layout == Some(PageLayout::Grove)) && grove::ready(sim) > 0 {
        return true;
    }
    // A load of this page's work that is done and has no room.
    let rooms = sim.world.projects.rooms.values();
    let mut loads = rooms.flat_map(|r| r.loads.iter().flatten());
    loads.any(|load| {
        let skill = sim.content.actions.get(load.action).skill;
        load.done && page.hosts.contains(&skill)
    })
}

/// Whether `action` is done with a tool of `kind`: its own, or for the
/// farm's work one some crop is harvested with.
pub fn works_with(content: &Content, action: ActionId, kind: ToolKind) -> bool {
    use rules::farm::{in_garden, plans};
    let crops = || {
        let garden = in_garden(content, action);
        let mut crops = content.crops.iter();
        crops.any(|(_, c)| c.garden == garden && c.tool == Some(kind))
    };
    let own = content.actions.get(action).tool.as_ref();
    own.is_some_and(|t| t.kind == kind) || (plans(content, action) && crops())
}

/// The best `held` has been, in words (`best 52.00`), while it is worn.
pub fn best(held: &Instance, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let best = fmt.ql(held.best.0);
    // A hair that two decimals don't show is no news.
    let shows = held.ql < held.best && best != fmt.ql(held.ql.0);
    shows.then(|| text.ctx().text_with("pages.best", &[("ql", &best)]))
}

/// The one of `items` that stands for all of them where any will do: the
/// cheapest, then the first.
pub fn plainest(content: &Content, items: &[ItemId]) -> Option<ItemId> {
    let cost = |&&i: &&ItemId| (content.items.get(i).value, i);
    items.iter().min_by_key(cost).copied()
}

/// Where a piece of work is done.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Place {
    /// The page's id.
    pub page: String,
    /// The tab of the page.
    pub tab: u8,
    /// The action's id.
    pub action: String,
}

/// Where to get one of `items`: the first open action that gives one, on the
/// first page that shows it; else the shop that sells one; else the fights whose
/// creatures drop one, which name no action; else such an action that waits for
/// a level, on a page the menu has.
pub fn source(sim: &Sim, items: &[ItemId]) -> Option<Place> {
    let content = &sim.content;
    let work = |open: bool| {
        let mut pages = content.pages.iter();
        pages.find_map(|(_, page)| {
            let shown = open || sidebar::listed(sim, page);
            shown.then(|| work_on(sim, page, items, open)).flatten()
        })
    };
    let whole = |page: &str| Place {
        page: page.to_owned(),
        ..Place::default()
    };
    let sold = || {
        let mut offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
        let sold = |give: &Give| matches!(give, Give::Item { item, .. } if items.contains(item));
        offers
            .any(|offer| sold(&offer.give))
            .then(|| whole(PageRef::Shop.id()))
    };
    let dropped = || {
        let left = |item: ItemId| {
            let mut tables = content
                .creatures
                .iter()
                .map(|(_, c)| content.loot.get(c.loot));
            tables.any(|table| {
                let mut rows = table.always.iter().chain(&table.entries);
                rows.any(|row| row.item == item)
            })
        };
        // What is cut from a corpse the player never had comes from a fight.
        let cut = content.actions.iter().any(|(_, def)| {
            let corpse = |input: &Input| matches!(input, Input::Item { item, .. } if left(*item));
            def.kind == ActionKind::Butcher
                && def.gives(content).any(|i| items.contains(&i))
                && def.inputs.iter().any(corpse)
        });
        let dropped = cut || items.iter().any(|&item| left(item));
        let mut pages = content.pages.iter();
        let fights = pages.find(|(_, page)| page.layout == PageLayout::Combat)?;
        dropped.then(|| whole(&fights.1.id))
    };
    let later = || work(false);
    // What only the grove's old trees give.
    let grown = || {
        let mut pages = content.pages.iter();
        let (_, page) = pages.find(|(_, p)| {
            let own = |t: &rules::content::kinds::page::TabDef| t.layout == Some(PageLayout::Grove);
            p.tabs.iter().any(own) && items.iter().any(|&i| grove::gives(sim, i))
        })?;
        let tabs = tabs(sim, page);
        let layout = |t: Option<usize>| page.tabs.get(t?)?.layout;
        let at = tabs
            .iter()
            .position(|(t, _)| layout(*t) == Some(PageLayout::Grove))?;
        let round = rules::grove::round(content)?;
        Some(Place {
            page: page.id.clone(),
            tab: u8::try_from(at).ok()?,
            action: content.actions.get(round).id.clone(),
        })
    };
    work(true)
        .or_else(grown)
        .or_else(|| sown(sim, items, true))
        .or_else(sold)
        .or_else(dropped)
        .or_else(later)
        .or_else(|| sown(sim, items, false))
}

/// The tab of the farm's page where one of `items` is grown: a crop the
/// character can sow if so `open`, else any.
fn sown(sim: &Sim, items: &[ItemId], open: bool) -> Option<Place> {
    use rules::farm::{grown, work_of};
    let content = &*sim.content;
    let mut crops = content.crops.iter();
    let (_, crop) = crops.find(|(id, c)| {
        items.contains(&c.item) && (!open || grown(content, &sim.world, *id).is_ok())
    })?;
    let action = work_of(content, crop.garden)?;
    if open && !sim.unlocked(action) {
        return None;
    }
    let def = content.actions.get(action);
    let page = content.pages.get(content.skills.get(def.skill).page?);
    let tabs = tabs(sim, page);
    let tab = tabs.iter().position(|(_, all)| all.contains(&action))?;
    sidebar::listed(sim, page).then(|| Place {
        page: page.id.clone(),
        tab: u8::try_from(tab).unwrap_or(0),
        action: def.id.clone(),
    })
}

/// Where what runs is done: its page, its tab and its action, or the fights'
/// page; none when nothing does.
pub fn running_at(sim: &Sim) -> Option<Place> {
    let content = &sim.content;
    let page = crate::view::sidebar::active_page(sim)?;
    let page = content.pages.get(page);
    let mut place = Place {
        page: page.id.clone(),
        ..Place::default()
    };
    if let Some((action, _)) = running(sim) {
        let tabs = (0u8..).zip(tabs(sim, page));
        let mut on = tabs.filter(|(_, (_, actions))| actions.contains(&action));
        if let Some((tab, _)) = on.next() {
            place.tab = tab;
            place.action.clone_from(&content.actions.get(action).id);
        }
    }
    Some(place)
}

/// The first action on `page` that gives one of `items`, only an `open` one
/// if so.
fn work_on(sim: &Sim, page: &PageDef, items: &[ItemId], open: bool) -> Option<Place> {
    let content = &sim.content;
    let tabs = tabs(sim, page);
    let mut all = (0u8..)
        .zip(&tabs)
        .flat_map(|(n, (_, a))| a.iter().map(move |a| (n, *a)));
    let (tab, action) = all.find(|&(_, action)| {
        let def = content.actions.get(action);
        // What is cut from a corpse never had comes from a fight.
        let had = def.kind != ActionKind::Butcher || rules::butchery::met(sim, action);
        had && def.gives(content).any(|i| items.contains(&i)) && (!open || sim.unlocked(action))
    })?;
    Some(Place {
        page: page.id.clone(),
        tab,
        action: content.actions.get(action).id.clone(),
    })
}

/// The level of its own skill `def` needs: what a list is ordered by,
/// the earliest first.
fn needs_level(def: &ActionDef) -> rules::Pts {
    def.requires
        .iter()
        .filter_map(|req| match req {
            Req::Skill(skill, level) if *skill == def.skill => Some(*level),
            _ => None,
        })
        .max()
        .unwrap_or(rules::Pts::ZERO)
}

/// The content page `ui` shows, if it is one.
pub fn page_of<'a>(sim: &'a Sim, ui: &UiState) -> Option<(PageId, &'a PageDef)> {
    match &ui.page {
        PageRef::Page(id) => sim.content.pages.find(id),
        _ => None,
    }
}

/// The tab views of `page`'s `tabs` (from [`tabs`]), the one at `shown`
/// current.
pub fn tab_views(
    sim: &Sim,
    page: &PageDef,
    tabs: &[(Option<usize>, Vec<ActionId>)],
    shown: usize,
    text: &Text<'_>,
) -> Vec<TabView> {
    tabs.iter()
        .enumerate()
        .map(|(i, (tab, actions))| {
            let (id, label) = match tab {
                Some(t) => {
                    let id = page.tabs[*t].id.clone();
                    let label = text.get(&format!("tab.{}.{id}", page.id));
                    (id, label)
                }
                None => (page.id.clone(), text.get(&format!("page.{}", page.id))),
            };
            TabView {
                id,
                label,
                current: i == shown,
                closed: match tab.and_then(|t| page.tabs[t].layout) {
                    Some(PageLayout::Camps) => camps_shut(sim, text),
                    _ => closed(sim, actions, text),
                },
                mark: String::new(),
            }
        })
        .collect()
}

/// What opens the tab of goblin camps while Fighting is too low for any and none
/// was ever found.
fn camps_shut(sim: &Sim, text: &Text<'_>) -> Option<String> {
    let from = sim.content.tuning.hunt.camps.from;
    let fighting = sim.content.tuning.combat.fighting?;
    let shut = sim.world.hunt.camps.found == 0 && sim.world.skill(fighting) < from;
    let levels = || level_text(sim, (fighting, from), text);
    shut.then(|| text.ctx().text_with("open.at", &[("levels", &levels())]))
}

/// A level of a skill, in words (`Carpentry 10`).
fn level_text(sim: &Sim, (skill, level): (SkillId, rules::Pts), text: &Text<'_>) -> String {
    let name = text.get(&format!("skill.{}", sim.content.skills.get(skill).id));
    let words = [("skill", &name as _), ("level", &level.whole() as _)];
    text.ctx().text_with("open.level", &words)
}

/// What opens a tab of `actions` that waits for another trade: none is open,
/// and the first asks for a level of a skill that isn't its own.
fn closed(sim: &Sim, actions: &[ActionId], text: &Text<'_>) -> Option<String> {
    let first = sim.content.actions.get(*actions.first()?);
    let unmet = sim.first_unmet(&first.requires);
    let elsewhere = matches!(unmet, Some(Req::Skill(skill, _)) if *skill != first.skill);
    let shut = elsewhere && !actions.iter().any(|&a| sim.unlocked(a));
    shut.then(|| opens_at(sim, first, text)).flatten()
}

/// The levels `def` waits for, in words (`Opens at Carpentry 10`).
fn opens_at(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Option<String> {
    let ctx = text.ctx();
    let waits = def.requires.iter().filter_map(|req| match req {
        Req::Skill(skill, level) if sim.world.skill(*skill) < *level => {
            Some(level_text(sim, (*skill, *level), text))
        }
        _ => None,
    });
    let levels = waits.collect::<Vec<_>>().join(&text.get("open.and"));
    (!levels.is_empty()).then(|| ctx.text_with("open.at", &[("levels", &levels)]))
}

/// What opens `skill`, in words, while none of its work can be done and it was
/// never raised: what the first of it waits for.
fn locked(sim: &Sim, skill: SkillId, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    if sim.world.skill(skill) > content.skills.get(skill).start {
        return None;
    }
    let all = content.actions_of_skill.get(&skill)?;
    if all.iter().any(|&a| sim.unlocked(a)) {
        return None;
    }
    let first = all.iter().min_by_key(|&&a| {
        let def = content.actions.get(a);
        (needs_level(def), def.difficulty, a)
    })?;
    opens_at(sim, content.actions.get(*first), text)
}

/// The tab shown of `count` tabs: the one `ui` picked, kept in range.
pub fn shown_tab(ui: &UiState, count: usize) -> usize {
    usize::from(ui.tab()).min(count.saturating_sub(1))
}

/// The action being worked now, and how far its attempt is.
pub fn running(sim: &Sim) -> Option<(ActionId, (u32, u32))> {
    match &sim.world.activity {
        Activity::Working(work) => Some((work.action, (work.timer.elapsed(), work.timer.length()))),
        _ => None,
    }
}

/// The icon of `def`: its own, else that of the first thing it gives, else
/// its skill's.
pub fn action_icon(content: &Content, def: &ActionDef) -> IconRef {
    let id = def
        .icon
        .clone()
        .or_else(|| {
            def.gives(content)
                .next()
                .map(|item| content.items.get(item).icon.clone())
        })
        .unwrap_or_else(|| content.skills.get(def.skill).icon.clone());
    IconRef::new(id)
}

/// The name of `item`.
pub fn item_name(content: &Content, item: ItemId, text: &Text<'_>) -> String {
    text.get(&format!("item.{}", content.items.get(item).id))
}

/// The name of `item` within a line (`Out of birch logs`).
pub fn item_in_line(content: &Content, item: ItemId, text: &Text<'_>) -> String {
    item_name(content, item, text).to_lowercase()
}

/// The name of a tool of `kind`: the first item that is one.
pub fn tool_name(content: &Content, kind: ToolKind, text: &Text<'_>) -> String {
    let mut items = content.items.iter();
    items
        .find(|(_, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind))
        .map_or_default(|(item, _)| item_name(content, item, text))
}

/// Any of what `tag` is on, in words within a line (`any vegetable`).
pub fn any_of(content: &Content, tag: TagId, text: &Text<'_>) -> String {
    text.get(&format!("tag.{}", content.tags.name(tag)))
        .to_lowercase()
}

/// What `tag` is on, in a line that says there is none (`planks`): its own
/// words for that, else any of it.
pub fn some_of(content: &Content, tag: TagId, text: &Text<'_>) -> String {
    let some = text.find(&format!("tag.{}.some", content.tags.name(tag)));
    some.unwrap_or_else(|| any_of(content, tag, text))
}

/// The actions the pages show that open as skills go from one level to
/// another, by `moved`: a skill's points before and after.
pub fn opened(sim: &Sim, moved: impl Fn(SkillId) -> Option<(Pts, Pts)>) -> Vec<ActionId> {
    let content = &sim.content;
    let crossed = |req: &Req| match req {
        Req::Skill(skill, level) => {
            moved(*skill).is_some_and(|(from, to)| from < *level && *level <= to)
        }
        _ => false,
    };
    let shown = |def: &ActionDef| {
        let mut pages = content.pages.iter();
        !LATER.contains(&def.kind) && pages.any(|(_, page)| page.hosts.contains(&def.skill))
    };
    let all = content.actions.iter();
    let new = all.filter(|(id, def)| {
        let opens = def.requires.iter().any(crossed) && sim.unlocked(*id);
        // A corpse never had is no news.
        let had = def.kind != ActionKind::Butcher || rules::butchery::met(sim, *id);
        opens && had && shown(def) && rules::kitchen::knows(content, &sim.world, *id)
    });
    let mut new: Vec<ActionId> = new.map(|(id, _)| id).collect();
    new.sort_by_key(|&id| {
        let def = content.actions.get(id);
        (std::cmp::Reverse(needs_level(def)), id)
    });
    new
}

/// Where a bed is made, if one can be.
// check-text: not player text, a tag
pub fn bed(sim: &Sim) -> Option<Place> {
    let tag = sim.content.tags.get("bed")?;
    source(sim, sim.content.items_with_tag.get(&tag)?)
}

/// The name of an action.
pub fn action_name(def: &ActionDef, text: &Text<'_>) -> String {
    text.get(&format!("action.{}", def.id))
}

/// The first item `refusal` is out of that the bank does hold, locked, so no
/// work uses it; of one quality band, some of that band.
pub fn locked_away(sim: &Sim, refusal: &Refusal) -> Option<ItemId> {
    let wanted = |item: ItemId| match refusal {
        Refusal::NoInputs(i) | Refusal::NoInputsIn(i, _) => *i == item,
        Refusal::NoneOf(tag) | Refusal::NoneIn(tag, _) => {
            sim.content.items.get(item).tags.contains(tag)
        }
        _ => false,
    };
    let pick = match refusal {
        Refusal::NoInputsIn(_, band) | Refusal::NoneIn(_, band) => Pick::Only(*band),
        _ => Pick::Best,
    };
    let fits = |ql: rules::Ql| !matches!(pick, Pick::Only(band) if band != ql.band());
    let bank = &sim.world.bank;
    let stacks = bank.stacks.iter();
    let stacks = stacks.filter(|(_, s)| s.locked && s.count_of(pick) > 0);
    let single = bank.instances.values().filter(|i| i.locked && fits(i.ql));
    let mut items = stacks.map(|(k, _)| k.item).chain(single.map(|i| i.item));
    items.find(|item| wanted(*item))
}

/// Why an action can't start, in words: the first of its plan's
/// `missing`.
pub fn refusal_text(sim: &Sim, refusal: &Refusal, text: &Text<'_>) -> String {
    let content = &sim.content;
    let ctx = text.ctx();
    if let Some(item) = locked_away(sim, refusal) {
        let name = item_name(content, item, text);
        return ctx.text_with("pages.locked_away", &[("item", &name)]);
    }
    match refusal {
        Refusal::Locked(Req::Skill(skill, level)) => {
            let name = text.get(&format!("skill.{}", content.skills.get(*skill).id));
            let level = level.whole();
            ctx.text_with("pages.needs_skill", &[("skill", &name), ("level", &level)])
        }
        Refusal::Locked(Req::Station(p)) | Refusal::NoStation(p) => {
            let name = text.get(&format!("project.{}", content.projects.get(*p).id));
            ctx.text_with("pages.needs", &[("what", &name)])
        }
        Refusal::Locked(Req::Item(item)) => {
            let name = item_in_line(content, *item, text);
            ctx.text_with("pages.needs", &[("what", &name)])
        }
        Refusal::NoTool(kind) => {
            let tool = tool_name(content, *kind, text).to_lowercase();
            ctx.text_with("pages.needs_tool", &[("tool", &tool)])
        }
        Refusal::NoInputs(item) => {
            let name = item_in_line(content, *item, text);
            ctx.text_with("pages.out_of", &[("what", &name)])
        }
        Refusal::NoneOf(tag) => {
            let any = any_of(content, *tag, text);
            ctx.text_with("pages.needs", &[("what", &any)])
        }
        Refusal::NoInputsIn(item, band) => {
            let name = item_name(content, *item, text);
            let band = picks::band_name(*band);
            ctx.text_with("pages.none_in", &[("what", &name), ("band", &band)])
        }
        Refusal::NoneIn(tag, band) => {
            let any = any_of(content, *tag, text);
            let band = picks::band_name(*band);
            ctx.text_with("pages.none_in", &[("what", &any), ("band", &band)])
        }
        Refusal::BankFull => text.get("pages.bank_full"),
        Refusal::Rule(rules::veins::REFUSED_NO_VEIN) => text.get("pages.no_vein"),
        Refusal::Rule(rules::veins::REFUSED_OPEN) => text.get("pages.vein_open"),
        Refusal::Rule(rules::projects::REFUSED_ROOMS_FULL) => text.get("pages.station_full"),
        Refusal::Rule(projects::REFUSED_BUILT) => text.get("pages.built"),
        Refusal::Rule(work::REFUSED_NOTHING_DUE) => text.get("pages.nothing_due"),
        Refusal::NoAnimal(action) => {
            text.get(&format!("needs.{}", content.actions.get(*action).id))
        }
        _ => text.get("pages.cannot"),
    }
}

/// When `skill` reaches its next level at `plans`, attempts done one after the
/// other (`Level 38 in 2h 10m`); none when they don't teach it.
pub fn next_level(
    sim: &Sim,
    plans: &[Plan],
    skill: SkillId,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<String> {
    let next = gain::to_next(&sim.content, &sim.world, plans, skill)?;
    Some(next_words(next, text, fmt))
}

/// The words of a next `level` that is `steps` away.
pub fn next_words((level, steps): (u8, u64), text: &Text<'_>, fmt: &Fmt) -> String {
    let time = fmt.duration_steps(steps);
    let words = [("level", &level as _), ("time", &time as _)];
    text.ctx().text_with("shell.next_level", &words)
}

/// The numbers of `plan`, an attempt of `def`, as the player reads them.
pub fn plan_view(sim: &Sim, def: &ActionDef, plan: &Plan, text: &Text<'_>, fmt: &Fmt) -> PlanView {
    let content = &sim.content;
    let bank = &sim.world.bank;
    let ctx = text.ctx();
    let chance_ppb = plan.chance.0;
    let tenths = u64::from(plan.steps) * 10 / STEPS_PER_SECOND;
    let makes = !def.outputs.is_empty() || def.only_finds();
    // A piece of a project has its quality, and is no thing of its own.
    let ql = (makes || def.project.is_some()).then_some((plan.ql.0.0, plan.ql.1.0));
    let ql_text = ql.map_or_else(String::new, |(lo, hi)| {
        let (lo, hi) = (fmt.ql(lo), fmt.ql(hi));
        ctx.text_with("pages.ql_range", &[("lo", &lo), ("hi", &hi)])
    });
    let ql_span = ql.map_or_else(String::new, |(lo, hi)| {
        format!("{}-{}", fmt.ql(lo), fmt.ql(hi))
    });
    let (made, made_per_hour) = if ql.is_none() && def.project.is_none() {
        (String::new(), String::new())
    } else {
        let n = if def.project.is_some() {
            // The courses laid.
            let hour = STEPS_PER_SECOND * 3_600 * u64::from(chance_ppb);
            hour / u64::from(plan.steps).max(1) / u64::from(CHANCE_SCALE)
        } else {
            plan.made_per_hour_milli / 1_000
        };
        let n = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        let words = ctx.text_with("pages.per_hour", &[("n", &n)]);
        (n, words)
    };
    let gain = fmt.gain(i64::from(plan.gain_per_hour.0));
    let takes = plan
        .takes
        .iter()
        .map(|take| {
            let item = content.items.get(take.item);
            StackChip {
                icon: IconRef::new(item.icon.clone()),
                name: item_name(content, take.item, text),
                count: fmt.count(i64::from(take.count)),
                ql: fmt.ql(take.ql.0),
            }
        })
        .collect();
    let finds = finds(content, def, text, fmt);
    let held = plan.tool.and_then(|id| bank.instances.get(&id));
    let tool_band = held.map_or(0, |inst| ql_band(inst.ql.0));
    let tool = held.map(|inst| {
        let item = content.items.get(inst.item);
        ToolChip {
            icon: IconRef::new(item.icon.clone()),
            name: item_name(content, inst.item, text),
            ql: fmt.ql(inst.ql.0),
            best: best(inst, text, fmt).unwrap_or_default(),
        }
    });
    let done = familiarity::completions(&sim.world, plan.action);
    let level = Level::of(plan.familiarity);
    PlanView {
        chance_ppb,
        motion: Motion::of(content, def, held.is_some()),
        chance_pct_tenths: u16::try_from(chance_ppb / (CHANCE_SCALE / 1_000)).unwrap_or(1_000),
        chance: fmt.chance(chance_ppb),
        stars: plan.stars,
        steps: plan.steps,
        seconds_tenths: u32::try_from(tenths).unwrap_or(u32::MAX),
        time: fmt.duration_steps(u64::from(plan.steps)),
        ql,
        ql_text,
        ql_span,
        gain_per_hour: ctx.text_with("pages.gain_per_hour", &[("gain", &gain)]),
        next_level: next_level(sim, std::slice::from_ref(plan), def.skill, text, fmt)
            .unwrap_or_default(),
        gain: fmt.gain_short(i64::from(plan.gain_per_hour.0)),
        made_per_hour,
        made,
        takes,
        uses: uses(sim, def, text, fmt),
        finds,
        tool,
        tool_band,
        familiarity: FamiliarityView {
            level,
            done,
            text: ctx.text_with("pages.familiarity", &[("level", &level.whole)]),
            gives: familiarity_gives(&content.tuning.core, text),
        },
    }
}

/// What an attempt of `def` asks for and uses up.
fn uses(sim: &Sim, def: &ActionDef, text: &Text<'_>, fmt: &Fmt) -> Vec<StackChip> {
    let content = &sim.content;
    let chip = |item: Option<ItemId>, name: String, count: u32| StackChip {
        icon: item.map_or_default(|i| IconRef::new(content.items.get(i).icon.clone())),
        name,
        count: fmt.count(i64::from(count)),
        ql: String::new(),
    };
    let inputs = projects::inputs(content, &sim.world, def).iter();
    inputs
        .map(|input| match input {
            Input::Item { item, count, .. } => {
                chip(Some(*item), item_name(content, *item, text), *count)
            }
            Input::Tag { tag, count, .. } => {
                let any = content.items_with_tag.get(tag);
                let first = any.and_then(|items| plainest(content, items));
                let name = text.get(&format!("tag.{}", content.tags.name(*tag)));
                chip(first, name, *count)
            }
        })
        .collect()
}

/// What a full familiarity gives, by the rules' own curves.
fn familiarity_gives(core: &CoreTuning, text: &Text<'_>) -> String {
    let bonus = familiarity::bonus(core, rules::Pts::MAX).whole();
    let speed = familiarity::speed(core, rules::Pts::MAX);
    let saved = Mult::SCALE.saturating_sub(speed.0) * 100 / Mult::SCALE;
    text.ctx().text_with(
        "pages.familiarity_gives",
        &[("bonus", &bonus), ("faster", &saved)],
    )
}

/// A clock's bar: steps done of its length, and the time left as text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BarView {
    /// Steps done.
    pub done: u32,
    /// Steps it takes.
    pub total: u32,
    /// The time left, as text.
    pub left: String,
}

impl BarView {
    /// The bar of `timer`.
    pub fn of(timer: Countdown, fmt: &Fmt) -> BarView {
        BarView {
            done: timer.elapsed(),
            total: timer.length(),
            left: fmt.duration_steps(u64::from(timer.remaining())),
        }
    }
}

/// A skill as a row of a sheet or of the skill tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SkillRow {
    /// The skill's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its level.
    pub level: Level,
    /// Its whole points (`43`).
    pub whole: String,
    /// Its mark and six decimals (`.271654`), which the skin dims.
    pub decimals: String,
    /// How deep in the skill tree it is: 0 for a skill with no parent.
    pub depth: u8,
    /// The name of the page it is on, if it is on one.
    pub page: Option<String>,
    /// What it will be, of a skill built next that says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// What opens it, in words, while nothing of it can be done yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
}

/// The skills to show: those that have risen or that something in the
/// content raises (work, a tool, a weapon, a shield, a fight), and the parents of
/// those. The rest are names with nothing behind them yet.
pub fn begun(sim: &Sim) -> BTreeSet<SkillId> {
    let content = &sim.content;
    let fight = &content.tuning.combat;
    let tools = content
        .items
        .iter()
        .filter_map(|(_, def)| def.tool.as_ref()?.skill);
    let weapons = content.items.iter().filter_map(|(_, i)| i.fights_with());
    let risen = content
        .skills
        .iter()
        .map(|(id, _)| id)
        .filter(|&id| sim.world.skill(id) > rules::Pts::points(1));
    let raised = content
        .actions
        .iter()
        .filter(|(_, def)| !LATER.contains(&def.kind))
        .map(|(_, def)| def.skill)
        .chain(tools)
        .chain(weapons)
        .chain([fight.fighting, fight.normal].into_iter().flatten())
        .chain(fight.styles.iter().map(|style| style.skill))
        .chain(risen);
    let mut all = BTreeSet::new();
    for skill in raised {
        // Up to its root; a parent already in has its own in too.
        let mut at = Some(skill);
        while let Some(skill) = at.filter(|&skill| all.insert(skill)) {
            at = content.skills.get(skill).parent;
        }
    }
    all
}

/// The skills of `of` that haven't begun ([`begun`]) and come soonest,
/// [`NEXT`] at most: those that say what they will be first, then a family's
/// name before its members, by the order the content opens them in and their
/// pages' in the sidebar; and their heading, which counts them all.
pub fn next(
    sim: &Sim,
    of: impl Iterator<Item = SkillId>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> (Vec<SkillRow>, String) {
    let begun = begun(sim);
    // A tool's skill with no tool of it yet is left out: nothing says when.
    let tool = |skill| sim.content.skills.get(skill).kind == SkillKind::Tool;
    let mut all: Vec<SkillId> = of
        .filter(|&skill| !begun.contains(&skill) && !tool(skill))
        .collect();
    all.sort_by_key(|&skill| {
        let def = sim.content.skills.get(skill);
        let sort = def.page.map(|page| sim.content.pages.get(page).sort);
        let silent = about(&def.id, text).is_none();
        (silent, def.parent.is_some(), def.phase, sort)
    });
    let title = text.ctx().text_with("sheet.next", &[("count", &all.len())]);
    let row = |&skill: &SkillId| skill_row(sim, skill, 0, text, fmt);
    // cut: the heading counts them all.
    (all.iter().take(NEXT).map(row).collect(), title)
}

/// What the skill `id` will be, in a sentence, if the content says so.
// check-text: not a data name, text keys
pub fn about(id: &str, text: &Text<'_>) -> Option<String> {
    text.find(&format!("skill.{id}.about"))
}

/// The most skills not begun that a page names.
pub const NEXT: usize = 12;

/// The row of `skill` in `sim`'s world, `depth` deep in the tree.
pub fn skill_row(sim: &Sim, skill: SkillId, depth: u8, text: &Text<'_>, fmt: &Fmt) -> SkillRow {
    let content = &sim.content;
    let def = content.skills.get(skill);
    let points = sim.world.skill(skill);
    let (whole, decimals) = fmt.skill_parts(i64::from(points.0));
    SkillRow {
        id: def.id.clone(),
        name: text.get(&format!("skill.{}", def.id)),
        icon: IconRef::new(def.icon.clone()),
        level: Level::of(points),
        whole,
        decimals,
        depth,
        page: def
            .page
            .map(|page| text.get(&format!("page.{}", content.pages.get(page).id))),
        about: about(&def.id, text),
        opens: locked(sim, skill, text),
    }
}

/// The tabs of content page `page` (by id), tab `current` shown.
pub fn content_tabs(sim: &Sim, page: &str, current: u8, text: &Text<'_>) -> Vec<TabView> {
    let Some((_, def)) = sim.content.pages.find(page) else {
        return Vec::new();
    };
    def.tabs
        .iter()
        .enumerate()
        .map(|(i, tab)| TabView {
            id: tab.id.clone(),
            label: text.get(&format!("tab.{page}.{}", tab.id)),
            current: usize::from(current) == i,
            closed: None,
            mark: String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;

    #[test]
    fn each_tab_lists_the_actions_of_its_skill() {
        let sim = Sim::new(fixtures::tiny(), 1);
        let (_, page) = sim.content.pages.find("woodland").unwrap();
        let ids = |actions: &[ActionId]| -> Vec<String> {
            actions
                .iter()
                .map(|&a| sim.content.actions.get(a).id.clone())
                .collect()
        };
        let tabs = tabs(&sim, page);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].0, Some(0));
        assert_eq!(ids(&tabs[0].1), ["fell_birch", "fell_oak"]);
        assert_eq!(ids(&tabs[1].1), ["saw_plank_birch", "saw_plank_oak"]);
    }

    #[test]
    fn the_tab_shown_stays_in_range() {
        let mut ui = UiState::on(PageRef::Page("woodland".to_owned()));
        assert_eq!(shown_tab(&ui, 2), 0);
        ui.tabs.insert(ui.page.clone(), 5);
        assert_eq!(shown_tab(&ui, 2), 1);
        assert_eq!(shown_tab(&ui, 0), 0);
    }

    #[test]
    fn an_hours_work_is_said_in_its_skills_word() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let made = |name: &str| {
            let action = sim.content.actions.find(name).map(|(id, _)| id);
            assert!(action.is_some(), "{name}");
            PlanLabels::of(&sim, action, &text).made
        };
        assert_eq!(made("mine_iron"), "Mined / hr");
        assert_eq!(made("smith_nails"), "Forged / hr");
        assert_eq!(PlanLabels::of(&sim, None, &text).made, "Items / hr");
    }

    #[test]
    fn digging_worms_says_that_it_brings_worms() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let content = &ctx.game.own;
        let text = Text::over(&ctx, &content.text);
        let Some((_, def)) = content.actions.find("dig_worms") else {
            return;
        };
        let all = finds(content, def, &text, &Fmt::of(&ctx));
        assert_eq!((&*all[0].name, &*all[0].chance), ("1-3 × Worm", "100%"));
        // The bonus worm is in the same table as the flint.
        let worms = all.iter().filter(|f| f.name.contains("Worm")).count();
        assert_eq!(worms, 1, "{all:?}");
        assert!(all.iter().any(|f| f.name == "Flint"), "{all:?}");
    }

    #[test]
    fn a_thing_comes_from_work_then_the_shop_then_a_fight() {
        let page = |sim: &Sim, item: &str| {
            let item = sim.content.items.find(item).unwrap().0;
            source(sim, &[item]).map(|place| (place.page, place.action))
        };
        let place = |page: &str, action: &str| Some((page.to_owned(), action.to_owned()));
        // The rat drops birch logs too, but felling comes first.
        let sim = Sim::new(fixtures::tiny(), 1);
        assert_eq!(page(&sim, "log_birch"), place("woodland", "fell_birch"));
        assert_eq!(page(&sim, "saw"), place("shop", ""));
        assert_eq!(page(&sim, "hatchet"), None);
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 1);
        assert_eq!(page(&sim, "raw_meat"), place("combat", ""));
        // What is sold is no reason to wait for the level of a walk.
        if sim.content.items.find("milk").is_none() {
            return;
        }
        let mut sim = sim;
        for item in ["milk", "wild_egg"] {
            assert_eq!(page(&sim, item), place("shop", ""), "{item}");
        }
        let (foraging, _) = sim.content.skills.find("foraging").unwrap();
        sim.world.skills[usize::from(foraging.0)] = rules::Pts::points(17);
        assert_eq!(page(&sim, "milk").unwrap().0, "foraging");
    }
}
