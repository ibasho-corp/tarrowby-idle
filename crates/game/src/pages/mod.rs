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

pub mod alike;
pub mod allow;
pub mod almanac;
pub mod auto_sell;
pub mod bag;
pub mod bank;
pub mod bank_from;
pub mod bank_hold;
pub mod bank_select;
pub mod bank_sort;
pub mod bench_list;
pub mod bundles;
pub mod camps;
pub mod cards;
pub mod character;
pub mod closed;
pub mod coats;
pub mod collection;
pub mod combat;
pub mod draughts;
pub mod ends;
pub mod follow;
pub mod food;
pub mod fuel;
pub mod gear;
pub mod gear_facts;
pub mod goods;
pub mod grove;
pub mod homestead;
pub mod hunt;
pub mod in_use;
mod kept;
pub mod kit_list;
pub mod kitchen;
pub mod loads;
pub mod need;
pub mod one_of;
pub mod picks;
pub mod plots;
pub mod ranch;
pub mod rares;
pub mod roads;
pub mod rough;
pub mod search;
pub mod settings;
pub mod sheet;
pub mod shop;
pub mod source;
pub mod standing;
pub mod step_back;
pub mod tool_pick;
pub mod trails;
pub mod traps;
pub mod treasure;
pub mod upgrade;
pub mod veins;
pub mod ware;
pub mod wear_facts;
pub mod workbench;
pub mod yard;

use std::collections::BTreeSet;

use rules::Sim;
use rules::allow::Taker;
use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Need, QlBy, Req};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::content::kinds::tuning::CoreTuning;
use rules::ids::{ActionId, ItemId, PageId, SkillId, TagId, ToolKind};
use rules::lessons;
use rules::projects;
use rules::refusal::Refusal;
use rules::state::{Activity, ImproveStep, Instance, Pick};
use rules::units::{Mult, Pts};
use rules::work::plan::Plan;
use rules::work::{self, familiarity, gain, pay};
use serde::Serialize;
use shuyi::core::timer::Countdown;

use crate::fmt::{CHANCE_SCALE, Fmt, STEPS_PER_SECOND};
use crate::shell::intent::PageRef;
use crate::shell::state::UiState;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::{IconRef, Level, Motion, StackChip, TabView, ToolChip};

pub use rules::in_use::works_with;
pub use source::source;

use need::{NeedView, Want};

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
    /// The outputs expected per hour (`611/h`), the coins of what is paid for, or
    /// nothing.
    pub made_per_hour: String,
    /// The same with no unit (`611`), beside a label.
    pub made: String,
    /// The stacks the inputs come from, with their quality.
    pub takes: Vec<StackChip>,
    /// What an attempt uses up, held or not, by the words of what it asks
    /// for (`Any bait`), and where each is had.
    pub uses: Vec<NeedView>,
    /// The kind of tool it can't do without, held or not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks_tool: Option<NeedView>,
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
    /// (`made.mining`, "Mined"), or its tab's (`made.cooking.mill`, "Milled").
    // check-text: not a data name, text keys
    pub fn of(sim: &Sim, action: Option<ActionId>, text: &Text<'_>) -> PlanLabels {
        let content = &sim.content;
        let own = action.and_then(|a| {
            let def = content.actions.get(a);
            let skill = &content.skills.get(def.skill).id;
            let tab = def.tab.as_deref().unwrap_or("");
            let of_tab = text.find(&format!("made.{skill}.{tab}"));
            of_tab.or_else(|| text.find(&format!("made.{skill}")))
        });
        let made = own.map(|word| {
            text.ctx()
                .text_with("pages.label_made_own", &[("made", &word)])
        });
        let pays = action.is_some_and(|a| content.actions.get(a).pays.is_some());
        let made = if pays {
            Some(text.get("pages.label_paid"))
        } else {
            made
        };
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
/// it gives anyway is left out: alone, its small chance reads as the work's. What lies at
/// a trail's end comes first, with the signs it takes.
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
    let end = def.trail.map(|(signs, item, count)| {
        let mut name = item_name(content, item, text);
        if count > 1 {
            let words = [("count", &count as _), ("item", &name as _)];
            name = text.ctx().text_with("pages.count_of", &words);
        }
        FindView {
            chance: text.ctx().text_with("trail.end", &[("n", &signs)]),
            ..view(item, name, 0)
        }
    });
    end.into_iter().chain(given).chain(more).collect()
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

/// Which of `page`'s tabs an action goes on: the one its content names, else
/// the first of its skill or its kind.
pub fn tab_of(page: &PageDef, def: &ActionDef) -> Option<usize> {
    let named = def.tab.as_ref();
    let named = named.and_then(|name| page.tabs.iter().position(|t| t.id == *name));
    named.or_else(|| {
        let mut tabs = page.tabs.iter();
        tabs.position(|t| t.skills.contains(&def.skill) || t.kinds.contains(&def.kind))
    })
}

/// The place among `page`'s tabs of the one that lists `action`, if one does ([`tabs`]);
/// 0 on a page with none.
pub fn listed(sim: &Sim, page: &PageDef, action: ActionId) -> Option<usize> {
    let content = &sim.content;
    let def = content.actions.get(action);
    if !is_work_of(page, def) {
        return None;
    }
    let own_tab = || page.tabs.iter().any(|t| t.kinds.contains(&def.kind));
    if def.kind == ActionKind::Improve && !own_tab() {
        return None;
    }
    if !rules::kitchen::knows(content, &sim.world, action) {
        return None;
    }
    // A project finished, or a grade under the one that stands.
    let over = def
        .project
        .and_then(|p| rules::projects::barred(content, &sim.world, p));
    if over.is_some() {
        return None;
    }
    if page.tabs.is_empty() {
        Some(0)
    } else {
        tab_of(page, def)
    }
}

/// The tabs a skill page shows and the actions each lists, the lowest
/// level needed first (then the easiest, then content order). An
/// action goes on its own tab ([`tab_of`]); a page with no tabs lists everything on one. A tab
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
    for (id, _) in content.actions.iter() {
        if let Some(i) = listed(sim, page, id) {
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
    } else if hunt::fought(sim) {
        // It has the fight on its own tab.
        place.tab = hunt::tab_of(page).unwrap_or(0);
    }
    Some(place)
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

/// What opens a tab of `actions` that waits for work elsewhere: none is open, and
/// the first asks for a level of another skill, or of its own, which some
/// other tab's work can raise.
fn closed(sim: &Sim, actions: &[ActionId], text: &Text<'_>) -> Option<String> {
    let first = sim.content.actions.get(*actions.first()?);
    let unmet = sim.first_unmet(&first.requires);
    let own = sim.content.actions_of_skill.get(&first.skill);
    let raised = own.into_iter().flatten().any(|&a| sim.unlocked(a));
    let elsewhere = matches!(unmet, Some(Req::Skill(skill, _)) if raised || *skill != first.skill);
    let shut = elsewhere && !actions.iter().any(|&a| sim.unlocked(a));
    shut.then(|| opens_at(sim, first, text)).flatten()
}

/// The levels `def` waits for, in words (`Opens at Carpentry 10`).
fn opens_at(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> Option<String> {
    let levels = levels_of(sim, &def.requires, text)?;
    let words = [("levels", &levels as _)];
    Some(text.ctx().text_with("open.at", &words))
}

/// The levels work that asks for `asked` waits for (`Carpentry 10`); none when it waits
/// for none.
fn levels_of(sim: &Sim, asked: &[Req], text: &Text<'_>) -> Option<String> {
    let waits = asked.iter().filter_map(|req| match req {
        Req::Skill(skill, level) if sim.world.skill(*skill) < *level => {
            Some(level_text(sim, (*skill, *level), text))
        }
        _ => None,
    });
    let levels = waits.collect::<Vec<_>>().join(&text.get("open.and"));
    (!levels.is_empty()).then_some(levels)
}

/// The level `req` asks for; none for what isn't a skill's.
fn level_asked(req: &Req) -> Option<Pts> {
    match req {
        Req::Skill(_, level) => Some(*level),
        _ => None,
    }
}

/// What opens `skill`, in words, while none of its work can be done and it was
/// never raised: as the menu says it of a page.
fn locked(sim: &Sim, skill: SkillId, text: &Text<'_>) -> Option<String> {
    let content = &sim.content;
    if sim.world.skill(skill) > content.skills.get(skill).start {
        return None;
    }
    let all = content.actions_of_skill.get(&skill);
    let all = all.map_or(&[][..], Vec::as_slice);
    if all.iter().any(|&a| sim.unlocked(a)) {
        return None;
    }
    let asked = all.iter().map(|&a| &content.actions.get(a).requires[..]);
    let mut asked: Vec<&[Req]> = asked.collect();
    // None of its work is open, so its own level can't rise and opens nothing.
    let waits =
        |req: &Req| matches!(req, Req::Skill(s, at) if *s == skill && sim.world.skill(*s) < *at);
    if asked.iter().any(|reqs| !reqs.iter().any(waits)) {
        asked.retain(|reqs| !reqs.iter().any(waits));
    }
    let first = || {
        let all = asked.iter();
        let first = all.min_by_key(|reqs| reqs.iter().map(level_asked).max());
        let levels = levels_of(sim, first?, text)?;
        Some(text.ctx().text_with("open.at", &[("levels", &levels)]))
    };
    closed::opens_first(sim, asked.iter().copied(), text).or_else(first)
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
    IconRef::new(action_icon_id(content, def))
}

/// The id of the icon of `def`: its own, or that of what it gives first, or
/// its skill's.
pub fn action_icon_id<'a>(content: &'a Content, def: &'a ActionDef) -> &'a str {
    let gives = || {
        let item = def.gives(content).next()?;
        Some(content.items.get(item).icon.as_str())
    };
    let own = def.icon.as_deref().or_else(gives);
    own.unwrap_or_else(|| skill_icon(content, def.skill))
}

/// The icon of `skill` as the menu has it: its page's, where the page is first of
/// all that skill's; else its own.
pub fn skill_icon(content: &Content, skill: SkillId) -> &str {
    let mut pages = content.pages.iter().map(|(_, page)| page);
    let page = pages.find(|page| page.hosts.first() == Some(&skill));
    page.map_or(&content.skills.get(skill).icon, |page| &page.icon)
}

/// The name of `item`.
pub fn item_name(content: &Content, item: ItemId, text: &Text<'_>) -> String {
    text.get(&["item.", &content.items.get(item).id].concat())
}

/// The name of `item` within a line (`Out of birch logs`).
pub fn item_in_line(content: &Content, item: ItemId, text: &Text<'_>) -> String {
    item_name(content, item, text).to_lowercase()
}

/// The name of a tool of `kind`, of any metal (`Hatchet`): the kind's own, else
/// the first item's that is one.
pub fn tool_name(content: &Content, kind: ToolKind, text: &Text<'_>) -> String {
    if let Some(own) = text.find(&format!("tool.{}", content.tool_kinds.name(kind))) {
        return own;
    }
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
    text.get(&["action.", &def.id].concat())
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
    let single = bank
        .instances
        .own()
        .values()
        .filter(|i| i.locked && fits(i.ql));
    let mut items = stacks.map(|(k, _)| k.item).chain(single.map(|i| i.item));
    items.find(|item| wanted(*item))
}

/// What lies in a bundle of what `refusal` asks for, as its need's own line says it
/// ([`need::Want::lacking`]).
fn in_bundle(sim: &Sim, refusal: &Refusal) -> Option<ItemId> {
    let asked = matches!(
        refusal,
        Refusal::NoInputs(_) | Refusal::NoneOf(_) | Refusal::NoTool(_)
    );
    let want = need::Want::of(refusal).filter(|_| asked)?;
    match want.lacking(sim) {
        need::Want::Bundle(key) => Some(key.item),
        _ => None,
    }
}

/// That `skill` has to be of `level`, in words (`Needs Carpentry 10`).
fn needs_skill(sim: &Sim, skill: SkillId, level: &str, text: &Text<'_>) -> String {
    let name = text.get(&format!("skill.{}", sim.content.skills.get(skill).id));
    let words = [("skill", &name as _), ("level", &level as _)];
    text.ctx().text_with("pages.needs_skill", &words)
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
    if let Some(item) = in_bundle(sim, refusal) {
        let name = item_in_line(content, item, text);
        return ctx.text_with("pages.in_bundle", &[("what", &name)]);
    }
    match refusal {
        Refusal::Locked(Req::Skill(skill, level)) => {
            needs_skill(sim, *skill, &level.whole().to_string(), text)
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
        Refusal::NoneAllowed(_, tag, off) => allow::none_words(
            content,
            (*tag, *off),
            ["pages.none_allowed", "pages.none_on"],
            text,
        ),
        Refusal::NoFuel(tag, off) => {
            allow::fuel_words(content, (*tag, *off), "pages.no_fuel", text)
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

/// Whether the quality of what `def` gives can't be told: it goes by what is used alone, and
/// `plan` has none of that (a patient, with no cure held; ticket 0772).
fn ql_unknown(def: &ActionDef, plan: &Plan) -> bool {
    def.ql_by == QlBy::Inputs && plan.takes.is_empty()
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
    let ql = (makes || def.project.is_some()) && !ql_unknown(def, plan);
    let ql = ql.then_some((plan.ql.0.0, plan.ql.1.0));
    let ql_text = ql.map_or_else(String::new, |(lo, hi)| {
        let (lo, hi) = (fmt.ql(lo), fmt.ql(hi));
        ctx.text_with("pages.ql_range", &[("lo", &lo), ("hi", &hi)])
    });
    let ql_span = ql.map_or_else(String::new, |(lo, hi)| {
        format!("{}-{}", fmt.ql(lo), fmt.ql(hi))
    });
    let (made, made_per_hour) = if let Some(coins) = pay::per_hour(content, &sim.world, def, plan) {
        let n = Fmt::purse(coins.0);
        let words = ctx.text_with("pages.per_hour", &[("n", &n)]);
        (n, words)
    } else if !makes && def.project.is_none() {
        (String::new(), String::new())
    } else {
        let n = fmt.an_hour(if def.project.is_some() {
            // The steps done.
            let hour = STEPS_PER_SECOND * 3_600_000 * u64::from(chance_ppb);
            hour / u64::from(plan.steps).max(1) / u64::from(CHANCE_SCALE)
        } else {
            plan.made_per_hour_milli
        });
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
        uses: uses(sim, plan.action, text, fmt),
        asks_tool: asks_tool(sim, def, held.is_none(), text),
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

/// What an attempt of `action` asks for and uses up.
fn uses(sim: &Sim, action: ActionId, text: &Text<'_>, fmt: &Fmt) -> Vec<NeedView> {
    let def = sim.content.actions.get(action);
    let inputs = projects::inputs(&sim.content, &sim.world, def).iter();
    let need = |input: &Input| {
        let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
        let want = Want::of_input(input, Taker::Action(action));
        let short = want.held(sim, Pick::Best) < u64::from(*count);
        let count = fmt.count(i64::from(*count));
        need::plain(sim, want, short, text).said(count, text)
    };
    inputs.map(need).collect()
}

/// The tool `def` can't do without, `lacking` or not.
fn asks_tool(sim: &Sim, def: &ActionDef, lacking: bool, text: &Text<'_>) -> Option<NeedView> {
    let tool = def.tool.as_ref()?;
    let must = tool.need == Need::Required;
    must.then(|| need::plain(sim, Want::Tool(tool.kind), lacking, text))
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
    let risen = content
        .skills
        .iter()
        .map(|(id, _)| id)
        .filter(|&id| sim.world.skill(id) > rules::Pts::points(1));
    let mut all = lessons::can_rise(content);
    all.extend(lessons::and_parents(content, risen));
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
    let mut all: Vec<SkillId> = of.filter(|skill| !begun.contains(skill)).collect();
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
        icon: IconRef::new(def.icon.clone()).with_book(Some(almanac::Entry::Skill(skill))),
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
        // One skill, and a word for each tab: the private files' recipes.
        if crate::has_private_files() {
            assert_eq!(made("make_salt"), "Milled / hr");
            assert_eq!(made("make_nettle_tea"), "Brewed / hr");
        }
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
}
