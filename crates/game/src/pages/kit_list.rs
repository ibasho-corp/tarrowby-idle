//! The Tools page (ticket 0667): a row for every kind of tool
//! some work takes, with the one in use, and beside it the kind picked: what its
//! tool does, and which one each skill's work uses. A click there opens the
//! window that picks another ([`super::tool_pick`]). A kind none of whose work
//! is open has a padlock and what opens it.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use rules::content::Content;
use rules::content::kinds::action::ActionKind;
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
use super::sheet::{HeldView, UPGRADE, UPKEEP, UpkeepView, better_label, held_view, upkeep_view};
use super::tool_pick::{self, ToolOpen, skill_name};
use super::{gear_facts, has_use, rough};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::{Intent, ModalOpen, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::IconRef;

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

/// The page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct KitView {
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

/// What the content says of a kind of tool: the work done with it.
#[derive(Clone)]
struct KindWork {
    tool: ToolKind,
    /// The first of it asks for the lowest level; none for one that only
    /// upgrades.
    actions: Rc<Vec<ActionId>>,
    /// The skills it is for.
    skills: Rc<Vec<SkillId>>,
    /// The first of the works that make one; none for one that isn't made.
    maker: Option<ActionId>,
}

/// The kinds' work, and the content it is of.
type Works = (Weak<Content>, Rc<Vec<KindWork>>);

thread_local! {
    /// [`kind_works`] of the content it was last asked of.
    static WORKS: RefCell<Option<Works>> = const { RefCell::new(None) };
}

/// Every kind of tool with a use, worked out once: the head of each page of work asks
/// for them in every frame.
fn kind_works(content: &Arc<Content>) -> Rc<Vec<KindWork>> {
    WORKS.with_borrow_mut(|known| {
        // While it is held its place is no other's, and a change moves the content.
        let same = |own: &Weak<Content>| std::ptr::eq(own.as_ptr(), Arc::as_ptr(content));
        if let Some((_, all)) = known.as_ref().filter(|(own, _)| same(own)) {
            return all.clone();
        }
        let all = Rc::new(work_out(content));
        *known = Some((Arc::downgrade(content), all.clone()));
        all
    })
}

/// [`kind_works`], worked out.
fn work_out(content: &Content) -> Vec<KindWork> {
    let of = |kind: ToolKind| {
        let mut all = content.items.iter();
        all.any(|(id, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind) && has_use(content, id))
    };
    let kinds = content.tool_kinds.ids().filter(|&kind| of(kind));
    let all = kinds.map(|tool| {
        let all = content.actions.iter().map(|(id, _)| id);
        let mut actions: Vec<_> = all.filter(|&id| works_with(content, id, tool)).collect();
        actions.sort_by_key(|&id| (super::needs_level(content.actions.get(id)), id));
        KindWork {
            tool,
            actions: Rc::new(actions),
            skills: Rc::new(in_use::works(content, &Role::Tool(tool))),
            maker: maker(content, tool),
        }
    });
    all.collect()
}

/// A kind of tool, and how it stands in a world.
struct Kind {
    tool: ToolKind,
    /// As [`KindWork`] has it.
    actions: Rc<Vec<ActionId>>,
    /// As [`KindWork`] has it.
    maker: Option<ActionId>,
    /// Whether none of it is open, and no such tool is held or can be made.
    locked: bool,
    /// Whether one is held.
    held: bool,
}

/// Whether any work of `skill` is open.
fn begins(sim: &Sim, skill: SkillId) -> bool {
    let all = sim.content.actions_of_skill.get(&skill);
    all.into_iter().flatten().any(|&a| sim.unlocked(a))
}

/// The first work that makes a tool of `kind`, by the level it asks for.
fn maker(content: &Content, kind: ToolKind) -> Option<ActionId> {
    let makes = content.actions.iter().filter(|(_, def)| {
        let made = def.outputs.first().map(|o| content.items.get(o.item));
        def.kind == ActionKind::Make
            && made.is_some_and(|d| d.tool.as_ref().is_some_and(|t| t.kind == kind))
    });
    let first = makes.min_by_key(|&(id, def)| (super::needs_level(def), id));
    first.map(|(id, _)| id)
}

/// The kinds of tool the list has, in its order: those held, those whose work is
/// open, then the rest, each by the level its work begins at.
fn kinds(sim: &Sim) -> Vec<Kind> {
    let content = &sim.content;
    let first = |own: &Kind| own.actions.first().map(|&a| content.actions.get(a));
    let works = kind_works(content);
    let all = works.iter().cloned().map(|own| {
        let KindWork {
            tool: kind,
            actions,
            skills,
            maker,
        } = own;
        let opens = if actions.is_empty() {
            skills.iter().any(|&skill| begins(sim, skill))
        } else {
            actions.iter().any(|&a| sim.unlocked(a))
        };
        let held = tool_pick::holds(sim, kind);
        let made = maker.is_some_and(|a| sim.unlocked(a));
        Kind {
            tool: kind,
            actions,
            maker,
            locked: !opens && !held && !made,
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
    /// What it waits for, in words: where one is made, or else what opens its work.
    fn shut(&self, sim: &Sim, text: &Text<'_>) -> Option<String> {
        let maker = self.maker.filter(|_| self.locked);
        let levels =
            maker.and_then(|a| super::levels_of(sim, &sim.content.actions.get(a).requires, text));
        if let Some(levels) = levels {
            // check-text: not player text, a text key
            return Some(text.ctx().text_with("open.made_at", &[("levels", &levels)]));
        }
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
    let page = pages.find(|p| p.layout == PageLayout::Kit)?;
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
        icon: need.icon.clone().with_book(Some(Entry::Tool(kind))),
        upgrade: better_label(sim, None, text),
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
        // The bank's sheet says the same of a free one.
        let best = sim
            .world
            .bank
            .instances
            .get(&id)
            .map_or(there.ql, |i| i.best);
        says = rough::says(sim, there.item, best, text, fmt);
        if says.is_empty() {
            let line = gear_facts::metal_named(content, there.item, Work::All, text, fmt);
            says.extend(line);
        }
        says.extend(super::in_use::adds_words(sim, &there, text, fmt));
    }
    let works = works(sim, kind, text, fmt);
    if works.is_empty() {
        says.push(uses);
    }
    KitDetail {
        upgrade: better_label(sim, Some(id), text),
        name: held.name.clone(),
        icon: held.icon.clone(),
        held: Some(held),
        says,
        works,
        ..base
    }
}

/// The page's body in `sim`'s world, looked at as `ui` says.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> KitView {
    let kinds = kinds(sim);
    let at = ui.selection.get(&ui.page).map_or(0, |&i| usize::from(i));
    let at = if at < kinds.len() { at } else { 0 };
    KitView {
        rows: kinds.iter().map(|k| row(sim, k, text, fmt)).collect(),
        selected: at,
        detail: kinds.get(at).map(|kind| detail(sim, kind, text, fmt)),
        // check-text: not player text, a text key
        rule: text.get("tools.rule"),
        upkeep: upkeep_view(sim, text),
    }
}

/// What the pointer asks of the page: a kind to be told of, a work to pick a tool
/// for (`BUTTON`, by its place), the tool's upgrade, or keeping gear up.
pub fn input(view: &KitView, pointer: &PointerInput) -> Vec<Intent> {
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
            let held = detail.and_then(|d| d.held.as_ref());
            held.and_then(HeldView::bettered).into_iter().collect()
        }
        Some(_) => {
            let work = pressed.and_then(|n| detail?.works.get(n)?.open);
            let open = work.map(|open| Intent::Modal(ModalOpen::Tool(open)));
            open.into_iter().collect()
        }
        None => Vec::new(),
    }
}
