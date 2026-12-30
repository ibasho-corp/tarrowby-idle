//! A sheet of passive skills (architecture §13.9): the Arms page, whose
//! skills gain from use elsewhere (a weapon's in a fight, a hatchet's in the
//! work it does too), grouped under the page's tabs. A click
//! picks a skill, and the sheet beside them ([`SkillDetail`]) tells of it:
//! its level, what is held for it, and where it rises, a click away; what is
//! held can be upgraded, and a weapon or a shield put in hand
//! (`GearCmd::Wear`), from there. The
//! character page's skill tree has the same sheet.

use std::collections::{BTreeMap, BTreeSet};

use rules::content::kinds::page::{PageDef, PageLayout};
use rules::gear::GearCmd;
use rules::gear::{Work, tool_rank};
use rules::ids::{InstanceId, PageId, SkillId};
use rules::in_use::{InUse, Role};
use rules::settings::SettingCmd;
use rules::state::Instance;
use rules::state::singles::turn;
use rules::units::Ql;
use rules::{ActionId, Command, Holding, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::rough::Offer;
use super::{Place, SkillRow, begun, best, next, shown_tab, skill_row, tab_views, tabs};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::finds;
use crate::shell::intent::{Intent, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::shell::toasts::tier_of;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::sidebar;
use crate::view::{ButtonView, IconRef, TabView};

/// A group of a sheet: one of the page's tabs and its skills.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SheetGroup {
    /// The tab's id (empty for the hosted skills no tab names).
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its skills, in the tab's order.
    pub skills: Vec<SkillRow>,
}

/// A sheet page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SheetView {
    /// The page's tabs, where it has more than this one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<TabView>,
    /// The groups, in the page's order: those of skills that have begun.
    pub groups: Vec<SheetGroup>,
    /// How these skills rise.
    pub about: String,
    /// What a click on one does.
    pub pick: String,
    /// The first of those that haven't begun, and what they are headed.
    pub next: Vec<SkillRow>,
    /// Their heading, which counts them all.
    pub next_title: String,
    /// The best tool or weapon held for each skill that one raises, by the
    /// skill's id.
    pub held: BTreeMap<String, HeldView>,
    /// The names of the pages each skill rises on, by the skill's id.
    pub rises: BTreeMap<String, Vec<String>>,
    /// The skill picked.
    pub detail: Option<SkillDetail>,
    /// Keeping gear up, at the page's foot.
    pub upkeep: UpkeepView,
}

/// Keeping up what the character uses, under the skills of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UpkeepView {
    /// Whether it is brought back to its best as the character works: a
    /// switch, lit while on.
    pub switch: ButtonView,
    /// What that does.
    pub note: String,
}

/// A tool or weapon held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HeldView {
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its quality, as text.
    pub ql: String,
    /// Its quality's band ([`crate::skin::ql_band`]).
    pub band: u8,
    /// Its rarity: 0 common to 3 fabled.
    pub rarity: u8,
    /// The best it has been, while it is worn.
    pub best: Option<String>,
    /// Whether its Upgrade tab has a button here.
    pub upgrades: bool,
    /// Where a better one is made, for a free one, which gets no better.
    #[serde(skip)]
    pub better: Option<Intent>,
    /// It, for commands.
    pub instance: Option<InstanceId>,
    /// Whether it is in use.
    pub used: bool,
    /// For a weapon or a shield, whether it is the one in hand.
    pub in_hand: Option<bool>,
}

/// The `BUTTON` item that puts the picked skill's thing in hand: past every
/// place it rises.
pub const WEAR: u32 = 1_000;
/// The `BUTTON` item that switches keeping gear up as the character works.
pub const UPKEEP: u32 = 1_001;
/// The `BUTTON` item that shows the picked skill's thing on its Upgrade tab.
pub const UPGRADE: u32 = 1_002;

/// A skill told of on the sheet beside the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SkillDetail {
    /// The skill.
    pub skill: SkillRow,
    /// What is held for it.
    pub held: Option<HeldView>,
    /// The label of the button that upgrades it.
    pub upgrade: String,
    /// The words of a weapon or a shield not in hand (a button) and in hand.
    pub wear: [String; 2],
    /// What the thing used is headed, or that there is none yet; nothing for
    /// a skill no thing is of.
    pub held_title: Option<String>,
    /// A better one than the weapon or shield in hand, and what it is headed.
    pub better: Option<(String, HeldView)>,
    /// What the places it rises are headed.
    pub rises_title: String,
    /// The pages it rises on, each with its icon and its name: a click goes
    /// there.
    pub rises: Vec<(IconRef, String, Place)>,
}

impl SheetView {
    /// Every skill's id, group by group.
    pub fn skill_ids(&self) -> impl Iterator<Item = &str> {
        self.groups
            .iter()
            .flat_map(|g| g.skills.iter().map(|s| s.id.as_str()))
    }
}

/// The skills of the sheet page `def`, in the order of its rows: each tab's, then
/// the hosted ones no tab names.
fn rows(sim: &Sim, def: &PageDef) -> Vec<SkillId> {
    let begun = begun(sim);
    let tabbed = def.tabs.iter().flat_map(|tab| tab.skills.iter());
    let rest = def.hosts.iter();
    let rest = rest.filter(|s| !def.tabs.iter().any(|t| t.skills.contains(s)));
    let all = tabbed.chain(rest).copied();
    all.filter(|skill| begun.contains(skill)).collect()
}

/// The page and the row that tell of `id` as what is used, if one does.
pub fn row_of(sim: &Sim, id: InstanceId) -> Option<(PageRef, u16)> {
    let held = held(sim);
    let mut own = held.iter().filter(|(_, used)| **used == id);
    let sheets = || {
        let all = sim.content.pages.iter();
        all.filter(|(_, p)| p.layout == PageLayout::Sheet)
    };
    own.find_map(|(skill, _)| {
        sheets().find_map(|(_, page)| {
            let row = rows(sim, page).iter().position(|s| s == skill)?;
            Some((PageRef::Page(page.id.clone()), u16::try_from(row).ok()?))
        })
    })
}

/// The sheet of page `page` in `sim`'s world, looked at as `ui` says: each
/// tab's skills, then the hosted skills no tab names.
pub fn build(sim: &Sim, page: PageId, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> SheetView {
    let def = sim.content.pages.get(page);
    let begun = begun(sim);
    let row = |&skill: &SkillId| skill_row(sim, skill, 0, text, fmt);
    let open = |skill: &&SkillId| begun.contains(skill);
    let tabbed = def.tabs.iter().map(|tab| {
        let name = text.get(&format!("tab.{}.{}", def.id, tab.id));
        (tab.id.clone(), name, tab.skills.clone())
    });
    let rest = def.hosts.iter().copied();
    let rest = rest.filter(|s| !def.tabs.iter().any(|t| t.skills.contains(s)));
    let rest = (String::new(), String::new(), rest.collect::<Vec<_>>());
    // With tabs of their own to its page, the one shown has said its name.
    let own = def.tabs.iter().any(|tab| tab.layout.is_some());
    let mut groups = Vec::new();
    for (id, name, skills) in tabbed.chain([rest]) {
        let shown: Vec<SkillId> = skills.iter().filter(open).copied().collect();
        if !shown.is_empty() {
            let skills = shown.iter().map(row).collect();
            let name = if own { String::new() } else { name };
            groups.push(SheetGroup { id, name, skills });
        }
    }
    let ids = rows(sim, def);
    // The weapon in hand's skill until another is picked.
    let swung = rules::combat::weapon(&sim.content, &sim.world).and_then(|(id, _)| {
        let item = sim.world.bank.instances.get(&id)?.item;
        let weapon = sim
            .content
            .items
            .get(item)
            .equip
            .as_ref()?
            .weapon
            .as_ref()?;
        ids.iter().position(|&s| s == weapon.skill)
    });
    let (next, next_title) = next(sim, def.hosts.iter().copied(), text, fmt);
    let held = held(sim);
    let page_tabs = || {
        let all = tabs(sim, def);
        let shown = shown_tab(ui, all.len());
        tab_views(sim, def, &all, shown, text)
    };
    SheetView {
        tabs: if own { page_tabs() } else { Vec::new() },
        groups,
        about: text.get("sheet.about"),
        pick: text.get("sheet.pick"),
        next,
        next_title,
        rises: ids.iter().map(|&s| rises_names(sim, s, text)).collect(),
        detail: picked(sim, &ids, swung.unwrap_or(0), ui, text, fmt),
        upkeep: upkeep_view(sim, text),
        held: held
            .iter()
            .map(|(&skill, &id)| {
                let id = held_view(sim, id, text, fmt);
                (sim.content.skills.get(skill).id.clone(), id)
            })
            .collect(),
    }
}

/// Keeping gear up in `sim`'s world: its switch, and what it does.
pub fn upkeep_view(sim: &Sim, text: &Text<'_>) -> UpkeepView {
    let on = !sim.world.settings.no_upkeep;
    // check-text: not player text, text keys
    let label = if on {
        "sheet.upkeep_on"
    } else {
        "sheet.upkeep_off"
    };
    UpkeepView {
        switch: ButtonView {
            label: text.get(label),
            enabled: true,
            lit: on,
        },
        note: text.get("sheet.upkeep_how"),
    }
}

/// The skill of `ids` that `ui` has picked on its page, else the one at
/// `first`, told of.
pub fn picked(
    sim: &Sim,
    ids: &[SkillId],
    first: usize,
    ui: &UiState,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<SkillDetail> {
    let at = ui.selection.get(&ui.page).map_or(first, |&i| i.into());
    let &skill = ids.get(at).or(ids.first())?;
    let all = family(sim, skill);
    let ql = |id: &InstanceId| {
        let held = sim.world.bank.instances.get(id);
        held.map(|i| tool_rank(&sim.content, i, Work::All))
    };
    let of = |things: BTreeMap<SkillId, InstanceId>| {
        let ids = all.iter().filter_map(|s| things.get(s).copied());
        ids.max_by_key(|id| ql(id))
    };
    let (held, best) = (of(held(sim)), of(best_held(sim)));
    let better = best.filter(|id| ql(id) > held.as_ref().and_then(ql));
    let better = better.map(|id| (text.get("sheet.better"), held_view(sim, id, text, fmt)));
    let has_things = sim.content.items.iter().any(|(_, def)| {
        let tool = def.tool.as_ref().and_then(|t| t.skill);
        let mut raises = tool.into_iter().chain(def.fights_with());
        raises.any(|s| all.contains(&s))
    });
    // check-text: not player text, text keys
    let title = match held {
        Some(id) if !InUse::of(sim).uses(Holding::Instance(id)) => Some("sheet.held_spare"),
        Some(_) => Some("sheet.held"),
        None => has_things.then_some("sheet.held_none"),
    };
    Some(SkillDetail {
        skill: skill_row(sim, skill, 0, text, fmt),
        held: held.map(|id| held_view(sim, id, text, fmt)),
        upgrade: better_label(sim, held, text),
        wear: [text.get("sheet.wear"), text.get("sheet.worn")],
        held_title: title.map(|key| text.get(key)),
        better,
        rises_title: text.get("sheet.rises"),
        rises: rises(sim, skill)
            .into_iter()
            .map(|(page, place)| {
                let icon = sim.content.pages.get(page).icon.clone();
                let name = text.get(&format!("page.{}", place.page));
                (IconRef::new(icon), name, place)
            })
            .collect(),
    })
}

/// `skill` and every skill under it.
fn family(sim: &Sim, skill: SkillId) -> Vec<SkillId> {
    let mut all = vec![skill];
    let mut at = 0;
    while let Some(&parent) = all.get(at) {
        let skills = sim.content.skills.iter();
        all.extend(
            skills
                .filter(|(_, d)| d.parent == Some(parent))
                .map(|(id, _)| id),
        );
        at += 1;
    }
    all
}

/// The pages `skill`, or one under it, rises on, its trade's first, then in the sidebar's order,
/// each with the first work there that raises it: by being its skill, or by
/// a tool that trains it; a weapon's and the fighter's own rise in a fight.
fn rises(sim: &Sim, skill: SkillId) -> Vec<(PageId, Place)> {
    let content = &sim.content;
    let all = family(sim, skill);
    let mut tools = BTreeSet::new();
    let fighting = content.tuning.combat.fighting;
    let mut fights = fighting.is_some_and(|s| all.contains(&s));
    for (_, item) in content.items.iter() {
        let tool = item.tool.as_ref();
        tools.extend(
            tool.filter(|t| t.skill.is_some_and(|s| all.contains(&s)))
                .map(|t| t.kind),
        );
        fights |= item.fights_with().is_some_and(|s| all.contains(&s));
    }
    let raises = |id: ActionId| {
        let def = content.actions.get(id);
        let mut kinds = tools.iter();
        all.contains(&def.skill) || kinds.any(|&kind| super::works_with(content, id, kind))
    };
    let mut out: Vec<(PageId, Place)> = Vec::new();
    for (id, page) in content
        .pages
        .iter()
        .filter(|(_, p)| sidebar::listed(sim, p))
    {
        let at = match page.layout {
            PageLayout::Sheet | PageLayout::Character | PageLayout::Gear | PageLayout::Kit => None,
            PageLayout::Combat => fights.then(|| (0, String::new())),
            _ => (0u8..)
                .zip(tabs(sim, page))
                .find_map(|(tab, (_, actions))| {
                    let action = actions.into_iter().find(|&a| raises(a))?;
                    Some((tab, content.actions.get(action).id.clone()))
                }),
        };
        out.extend(at.map(|(tab, action)| {
            let page = page.id.clone();
            (id, Place { page, tab, action })
        }));
    }
    // Its trade's own page first.
    let mut above = Vec::new();
    let mut at = content.skills.get(skill).parent;
    while let Some(parent) = at {
        above.push(parent);
        at = content.skills.get(parent).parent;
    }
    out.sort_by_key(|&(id, _)| {
        let page = content.pages.get(id);
        let own = page.hosts.iter().any(|s| above.contains(s));
        (!own, content.groups.get(page.group).sort, page.sort)
    });
    out
}

/// The id of `skill` and the names of the pages it rises on.
fn rises_names(sim: &Sim, skill: SkillId, text: &Text<'_>) -> (String, Vec<String>) {
    let names = rises(sim, skill).into_iter();
    let names = names.map(|(_, place)| text.get(&format!("page.{}", place.page)));
    (sim.content.skills.get(skill).id.clone(), names.collect())
}

/// What `sim`'s character uses for each skill a thing raises: the weapon or
/// shield in hand, else the tool in use, else the best held.
fn held(sim: &Sim) -> BTreeMap<SkillId, InstanceId> {
    let mut used = best_held(sim);
    let in_use = InUse::of(sim);
    // Of a kind, the one all work uses comes last.
    let kinds = sim.content.tool_kinds.ids();
    let kinds = kinds.flat_map(|kind| in_use.tools(kind).into_iter().rev());
    // What fights comes last: it is told of before a tool of the same skill.
    for role in kinds.chain([Role::Weapon, Role::Shield]) {
        for &there in in_use.filling(&role).iter() {
            if let Holding::Instance(id) = there
                && let Some(inst) = sim.world.bank.instances.get(&id)
            {
                let def = sim.content.items.get(inst.item);
                let skill = match role {
                    Role::Tool(_) | Role::ToolFor(..) => def.tool.as_ref().and_then(|t| t.skill),
                    _ => def.fights_with(),
                };
                used.extend(skill.map(|skill| (skill, id)));
            }
        }
    }
    used
}

/// The best tool, weapon or shield `sim`'s character holds for each skill one
/// raises, in use or not.
fn best_held(sim: &Sim) -> BTreeMap<SkillId, InstanceId> {
    let mut best: BTreeMap<SkillId, (Ql, (InstanceId, &Instance))> = BTreeMap::new();
    for (id, inst, _) in sim.world.bank.instances.entries() {
        let def = sim.content.items.get(inst.item);
        let tool = def.tool.as_ref().and_then(|t| t.skill);
        let raises = tool.into_iter().chain(def.fights_with());
        let own = (tool_rank(&sim.content, inst, Work::All), (id, inst));
        for skill in raises.collect::<BTreeSet<_>>() {
            let had = best.entry(skill).or_insert(own);
            if own.0 > had.0 || own.0 == had.0 && turn(&own.1, &had.1).is_lt() {
                *had = own;
            }
        }
    }
    best.into_iter()
        .map(|(skill, (_, (id, _)))| (skill, id))
        .collect()
}

impl HeldView {
    /// What its button for a better one asks: its Upgrade tab, or where one is made.
    pub fn bettered(&self) -> Option<Intent> {
        let upgrade = || self.instance.map(Intent::Upgrade);
        let to = self.better.clone().or_else(upgrade);
        to.filter(|_| self.upgrades)
    }
}

/// The label of the button of the tool or weapon `id` for a better one.
pub fn better_label(sim: &Sim, id: Option<InstanceId>, text: &Text<'_>) -> String {
    let held = id.and_then(|id| sim.world.bank.instances.get(&id));
    let offer = held.and_then(|held| Offer::of(sim, held.item));
    offer.unwrap_or(Offer::Upgrade).label(text)
}

/// The tool or weapon `id` of `sim`'s bank.
pub fn held_view(sim: &Sim, id: InstanceId, text: &Text<'_>, fmt: &Fmt) -> HeldView {
    let Some(inst) = sim.world.bank.instances.get(&id) else {
        return HeldView::default();
    };
    let in_use = InUse::of(sim);
    let what = Holding::Instance(id);
    let hands = [Role::Weapon, Role::Shield].map(|role| in_use.filling(&role));
    let fights = sim.content.items.get(inst.item).fights_with();
    let offer = Offer::of(sim, inst.item);
    HeldView {
        instance: Some(id),
        in_hand: fights.map(|_| hands.iter().any(|there| there.contains(&what))),
        used: in_use.uses(what),
        name: finds::name(sim, inst.item, inst.rarity, text),
        icon: links::item_icon(sim, inst.item),
        ql: fmt.ql(inst.ql.0),
        band: ql_band(inst.ql.0),
        rarity: tier_of(inst.rarity),
        best: best(inst, text, fmt),
        upgrades: offer.is_some(),
        better: offer.and_then(|offer| offer.way(sim)),
    }
}

/// What the pointer asks of the sheet `view`: what it asks of its skills
/// ([`input`]), and of keeping gear up.
pub fn pointer(view: &SheetView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    if item_of(pointer.clicked, widget::BUTTON) == usize::try_from(UPKEEP).ok() {
        let turned = SettingCmd::Upkeep(!view.upkeep.switch.lit);
        return vec![Intent::Run(Command::Setting(turned))];
    }
    input(view.skill_ids().count(), view.detail.as_ref(), pointer)
}

/// What the pointer asks of `count` skills and the sheet `detail` beside
/// them: a skill to be told of, to go where it rises, or to upgrade what is
/// held for it or put it in hand.
pub fn input(count: usize, detail: Option<&SkillDetail>, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(n) = item_of(pointer.clicked, widget::RECIPE).filter(|&n| n < count) {
        let n = u16::try_from(n).unwrap_or(u16::MAX);
        return vec![Intent::Select(SelectRef::Body(n))];
    }
    let id = detail.and_then(|d| d.held.as_ref()?.instance);
    if item_of(pointer.clicked, widget::BUTTON) == usize::try_from(UPGRADE).ok() {
        let held = detail.and_then(|d| d.held.as_ref());
        return held.and_then(HeldView::bettered).into_iter().collect();
    }
    if item_of(pointer.clicked, widget::BUTTON) == usize::try_from(WEAR).ok() {
        let better = detail.and_then(|d| d.better.as_ref()?.1.instance);
        let wear = better
            .or(id)
            .map(|id| Intent::Run(Command::Gear(GearCmd::Wear(id))));
        return wear.into_iter().collect();
    }
    let to = item_of(pointer.clicked, widget::BUTTON).and_then(|n| detail?.rises.get(n));
    to.map(|(_, _, place)| {
        if place.action.is_empty() {
            Intent::Open(PageRef::from_id(&place.page))
        } else {
            Intent::Go(place.clone())
        }
    })
    .into_iter()
    .collect()
}
