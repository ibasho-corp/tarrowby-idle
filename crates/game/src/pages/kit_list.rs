//! The Tools page's list of tools (ticket 0667): a row for every kind of tool
//! some work takes, with the one in use, and beside it the kind picked: what its
//! tool does, and which one each skill's work uses. A click there opens the
//! window that picks another ([`super::tool_pick`]). A kind none of whose work
//! is open has a padlock and what opens it.

use std::cmp::Reverse;

use rules::content::kinds::page::PageLayout;
use rules::gear::{Work, best_tool};
use rules::ids::{InstanceId, SkillId, ToolKind};
use rules::in_use::{self, InUse, Role, Thing, works_with};
use rules::settings::SettingCmd;
use rules::{ActionId, Command, Holding, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::need::{self, NeedView, Want};
use super::sheet::{HeldView, UPGRADE, UPKEEP, UpkeepView, held_view, upkeep_view};
use super::tool_pick::{self, ToolOpen, skill_name};
use super::{gear_facts, has_use};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, ModalOpen, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{IconRef, TabView};

/// A kind of tool in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitRow {
    /// The kind's id.
    pub id: String,
    /// The name of the tool in use, else of the kind.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its quality and its band; none where none is held.
    pub ql: Option<(String, u8)>,
    /// What its metal gives, that there is none, or what opens the kind.
    pub line: String,
    /// Whether none of its work is open.
    pub locked: bool,
}

/// The tool one skill's work uses, or all work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitWork {
    /// The skill, or all work.
    pub name: String,
    /// The tool's icon, for a skill that uses another than all work does.
    pub icon: Option<IconRef>,
    /// For all work, whether the game or the player picked.
    pub choice: String,
    /// Whether the player picked it.
    pub picked: bool,
    /// What a click opens.
    #[serde(skip)]
    pub open: Option<ToolOpen>,
}

/// The kind picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitDetail {
    /// The name of the tool in use, else of the kind.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// The tool in use.
    pub held: Option<HeldView>,
    /// What it does: what its metal gives, what it adds to work, what for.
    pub says: Vec<String>,
    /// With none held, the kind, a click away from where it is had.
    pub lack: Option<NeedView>,
    /// What opens the kind, while none of its work is open.
    pub locked: Option<String>,
    /// The label of the button that upgrades it.
    pub upgrade: String,
    /// What the works are headed.
    pub works_title: String,
    /// The works to pick a tool for, all of them first; none while there is
    /// nothing to pick.
    pub works: Vec<KitWork>,
}

/// The tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The kinds, those whose work is open first, by name.
    pub rows: Vec<KitRow>,
    /// The place of the one picked.
    pub selected: usize,
    /// It.
    pub detail: Option<KitDetail>,
    /// How the game picks.
    pub rule: String,
    /// Keeping gear up, at the foot.
    pub upkeep: UpkeepView,
}

/// A kind of tool, and the work done with it.
struct Kind {
    tool: ToolKind,
    /// The first of it asks for the lowest level; none for one that only
    /// upgrades.
    actions: Vec<ActionId>,
    /// Whether none of it is open, and no such tool is held.
    locked: bool,
    /// Whether one is held.
    held: bool,
}

/// Whether any work of `skill` is open.
fn begins(sim: &Sim, skill: SkillId) -> bool {
    let all = sim.content.actions_of_skill.get(&skill);
    all.into_iter().flatten().any(|&a| sim.unlocked(a))
}

/// The kinds of tool the list has, in its order: those held, those whose work is
/// open, then the rest, each by the level its work begins at.
fn kinds(sim: &Sim) -> Vec<Kind> {
    let content = &sim.content;
    let of = |kind: ToolKind| {
        let mut all = content.items.iter();
        all.any(|(id, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind) && has_use(content, id))
    };
    let first = |own: &Kind| own.actions.first().map(|&a| content.actions.get(a));
    let all = content
        .tool_kinds
        .ids()
        .filter(|&kind| of(kind))
        .map(|kind| {
            let all = content.actions.iter().map(|(id, _)| id);
            let mut actions: Vec<_> = all.filter(|&id| works_with(content, id, kind)).collect();
            actions.sort_by_key(|&id| (super::needs_level(content.actions.get(id)), id));
            let mut work = actions.iter();
            let opens = if actions.is_empty() {
                let mut skills = in_use::works(content, &Role::Tool(kind)).into_iter();
                skills.any(|skill| begins(sim, skill))
            } else {
                work.any(|&a| sim.unlocked(a))
            };
            let held = !tool_pick::held(sim, kind, Work::All).is_empty();
            Kind {
                tool: kind,
                actions,
                locked: !opens && !held,
                held,
            }
        });
    let mut all: Vec<Kind> = all.collect();
    all.sort_by_key(|own| {
        let level = first(own).map(super::needs_level);
        (
            own.locked,
            !own.held,
            // One that only upgrades has no level, and comes last.
            level.is_none(),
            level,
            Reverse(own.actions.len()),
            own.tool,
        )
    });
    all
}

impl Kind {
    /// What opens its work, in words, while none of it is open.
    fn shut(&self, sim: &Sim, text: &Text<'_>) -> Option<String> {
        let Some(&first) = self.actions.first() else {
            // One that only upgrades waits for the trade it serves.
            let skills = in_use::works(&sim.content, &Role::Tool(self.tool));
            let skill = *skills.first().filter(|_| self.locked)?;
            return super::locked(sim, skill, text);
        };
        let first = sim.content.actions.get(first);
        self.locked
            .then(|| super::opens_at(sim, first, text))
            .flatten()
    }
}

/// The page and the row that tell of the tool `id`, while it is in use.
pub fn row_of(sim: &Sim, id: InstanceId) -> Option<(PageRef, u16)> {
    let held = sim.world.bank.instances.get(&id)?;
    let kind = sim.content.items.get(held.item).tool.as_ref()?.kind;
    let in_use = InUse::of(sim);
    let what = Holding::Instance(id);
    let mut roles = in_use.tools(kind).into_iter();
    roles.find(|role| in_use.filling(role).contains(&what))?;
    row_of_kind(sim, kind)
}

/// The page that lists the kinds of tool, and the row of `kind`.
pub fn row_of_kind(sim: &Sim, kind: ToolKind) -> Option<(PageRef, u16)> {
    let mut pages = sim.content.pages.iter().map(|(_, page)| page);
    let page = pages.find(|p| p.tabs.iter().any(|t| t.layout == Some(PageLayout::Kit)))?;
    let row = kinds(sim).iter().position(|own| own.tool == kind)?;
    Some((PageRef::Page(page.id.clone()), u16::try_from(row).ok()?))
}

/// The tool of `kind` that all work without a pick of its own uses.
fn used(sim: &Sim, kind: ToolKind, skill: Option<SkillId>) -> Option<InstanceId> {
    let world = &sim.world;
    best_tool(&sim.content, world, &world.bank, (kind, skill)).map(|(id, _)| id)
}

/// The row of `kind`.
// check-text: not a data name, text keys
fn row(sim: &Sim, own: &Kind, text: &Text<'_>, fmt: &Fmt) -> KitRow {
    let (content, kind) = (&sim.content, own.tool);
    let need = need::plain(sim, Want::Tool(kind), true, text);
    let base = KitRow {
        id: content.tool_kinds.name(kind).to_owned(),
        name: need.name,
        icon: need.icon,
        ..KitRow::default()
    };
    if let Some(opens) = own.shut(sim, text) {
        return KitRow {
            line: opens,
            locked: true,
            ..base
        };
    }
    let Some(id) = used(sim, kind, None) else {
        return KitRow {
            line: text.get("tools.none_held"),
            ..base
        };
    };
    let held = held_view(sim, id, text, fmt);
    let item = sim.world.bank.instances.get(&id).map(|i| i.item);
    let line = item.and_then(|i| gear_facts::metal_line(content, i, Work::All, text, fmt));
    KitRow {
        name: held.name,
        icon: held.icon,
        ql: Some((held.ql, held.band)),
        line: line.unwrap_or_default(),
        ..base
    }
}

/// The works a tool of `kind` can be picked for: all, then each skill's where
/// there is more than one.
// check-text: not a data name, text keys
fn works(sim: &Sim, kind: ToolKind, text: &Text<'_>, fmt: &Fmt) -> Vec<KitWork> {
    if !tool_pick::choice(sim, kind) {
        return Vec::new();
    }
    let content = &sim.content;
    let picks = &sim.world.settings.tools;
    let skills = in_use::works(content, &Role::Tool(kind));
    let all = used(sim, kind, None);
    let one = |skill: Option<SkillId>| {
        let picked = match skill {
            Some(skill) => picks.own(kind, skill).is_some(),
            None => picks.for_all(kind).is_some(),
        };
        let other = used(sim, kind, skill).filter(|&id| Some(id) != all);
        let choice = if picked { "tools.picked" } else { "tools.best" };
        KitWork {
            name: skill.map_or_else(
                || text.get("gear.all_work"),
                |skill| skill_name(content, skill, text),
            ),
            icon: other.map(|id| held_view(sim, id, text, fmt).icon),
            choice: skill.map_or_else(|| text.get(choice), |_| String::new()),
            picked,
            open: Some(ToolOpen {
                kind,
                skill,
                own: skill.is_some(),
                at: None,
            }),
        }
    };
    let each = skills.iter().filter(|_| skills.len() > 1);
    let each = each.map(|&skill| Some(skill));
    std::iter::once(None).chain(each).map(one).collect()
}

/// The kind `kind` told of.
// check-text: not a data name, text keys
fn detail(sim: &Sim, own: &Kind, text: &Text<'_>, fmt: &Fmt) -> KitDetail {
    let (content, kind) = (&sim.content, own.tool);
    let need = need::plain(sim, Want::Tool(kind), true, text);
    let base = KitDetail {
        name: need.name.clone(),
        icon: need.icon.clone(),
        upgrade: text.get("bank.upgrade"),
        works_title: text.get("tools.works"),
        ..KitDetail::default()
    };
    let skills = in_use::works(content, &Role::Tool(kind));
    let skills: Vec<String> = skills
        .iter()
        .map(|&s| skill_name(content, s, text))
        .collect();
    let skills = super::in_use::listed(&skills, super::in_use::NAMED, text);
    let uses = text.ctx().text_with("use.tool", &[("skills", &skills)]);
    if let Some(opens) = own.shut(sim, text) {
        return KitDetail {
            locked: Some(opens),
            says: vec![uses],
            ..base
        };
    }
    let Some(id) = used(sim, kind, None) else {
        return KitDetail {
            says: vec![text.get("tools.none_held"), uses],
            lack: Some(need),
            ..base
        };
    };
    let held = held_view(sim, id, text, fmt);
    let there = Thing::of(&sim.world, Holding::Instance(id));
    let mut says = Vec::new();
    if let Some(there) = there {
        says.extend(gear_facts::metal_named(
            content,
            there.item,
            Work::All,
            text,
            fmt,
        ));
        says.push(super::in_use::adds_words(sim, &there, text, fmt));
    }
    let works = works(sim, kind, text, fmt);
    if works.is_empty() {
        says.push(uses);
    }
    KitDetail {
        name: held.name.clone(),
        icon: held.icon.clone(),
        held: Some(held),
        says,
        works,
        ..base
    }
}

/// The tab's body in `sim`'s world, looked at as `ui` says.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> KitView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return KitView::default();
    };
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let kinds = kinds(sim);
    let at = ui.selection.get(&ui.page).map_or(0, |&i| usize::from(i));
    let at = if at < kinds.len() { at } else { 0 };
    KitView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        rows: kinds.iter().map(|k| row(sim, k, text, fmt)).collect(),
        selected: at,
        detail: kinds.get(at).map(|kind| detail(sim, kind, text, fmt)),
        // check-text: not player text, a text key
        rule: text.get("tools.rule"),
        upkeep: upkeep_view(sim, text),
    }
}

/// What the pointer asks of the tab: a kind to be told of, a work to pick a tool
/// for (`BUTTON`, by its place), the tool's upgrade, or keeping gear up.
pub fn input(view: &KitView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    if let Some(n) = item_of(pointer.clicked, widget::RECIPE).filter(|&n| n < view.rows.len()) {
        let n = u16::try_from(n).unwrap_or(u16::MAX);
        return vec![Intent::Select(SelectRef::Body(n))];
    }
    let pressed = item_of(pointer.clicked, widget::BUTTON);
    let detail = view.detail.as_ref();
    match pressed.and_then(|n| u32::try_from(n).ok()) {
        Some(UPKEEP) => {
            let turned = SettingCmd::Upkeep(!view.upkeep.switch.lit);
            vec![Intent::Run(Command::Setting(turned))]
        }
        Some(UPGRADE) => {
            let id = detail.and_then(|d| d.held.as_ref()?.instance);
            id.map(Intent::Upgrade).into_iter().collect()
        }
        Some(_) => {
            let work = pressed.and_then(|n| detail?.works.get(n)?.open);
            let open = work.map(|open| Intent::Modal(ModalOpen::Tool(open)));
            open.into_iter().collect()
        }
        None => Vec::new(),
    }
}
