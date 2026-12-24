//! A sheet of passive skills (architecture §13.9): the Arms and Tools
//! pages, whose skills gain from use elsewhere (a weapon's in a fight, a
//! tool's in the work it does), grouped under the page's tabs. A click
//! picks a skill, and the sheet beside them ([`SkillDetail`]) tells of it:
//! its level, what is held for it, and where it rises, a click away; what is
//! held can be upgraded, and a weapon or a shield put in hand
//! (`GearCmd::Wear`), from there. The
//! character page's skill tree has the same sheet.

use std::collections::{BTreeMap, BTreeSet};

use rules::content::kinds::page::PageLayout;
use rules::gear::{self, GearCmd};
use rules::ids::{InstanceId, PageId, SkillId};
use rules::improve;
use rules::settings::SettingCmd;
use rules::units::Ql;
use rules::{ActionId, Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::{Place, SkillRow, begun, best, item_name, next, skill_row, tabs};
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, PageRef, SelectRef};
use crate::shell::state::UiState;
use crate::shell::toasts::tier_of;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::sidebar;
use crate::view::{ButtonView, IconRef};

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
    /// It, for commands.
    pub instance: Option<InstanceId>,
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
    let mut ids = Vec::new();
    let mut groups = Vec::new();
    for (id, name, skills) in tabbed.chain([rest]) {
        let shown: Vec<SkillId> = skills.iter().filter(open).copied().collect();
        if !shown.is_empty() {
            let skills = shown.iter().map(row).collect();
            groups.push(SheetGroup { id, name, skills });
            ids.extend(shown);
        }
    }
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
    SheetView {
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
fn upkeep_view(sim: &Sim, text: &Text<'_>) -> UpkeepView {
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
    let ql = |id: &InstanceId| sim.world.bank.instances.get(id).map(|i| i.ql);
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
        Some(_) => Some("sheet.held"),
        None => has_things.then_some("sheet.held_none"),
    };
    Some(SkillDetail {
        skill: skill_row(sim, skill, 0, text, fmt),
        held: held.map(|id| held_view(sim, id, text, fmt)),
        upgrade: text.get("bank.upgrade"),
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
    let mut fights = [content.tuning.combat.fighting, content.tuning.combat.normal]
        .iter()
        .flatten()
        .any(|s| all.contains(s));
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
        .filter(|(_, p)| sidebar::visible(sim, p))
    {
        let at = match page.layout {
            PageLayout::Sheet | PageLayout::Character | PageLayout::Gear => None,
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
    // Its trade's own page first: a carving knife is a butcher's before all
    // else it cuts.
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
/// shield in hand, else the best held.
fn held(sim: &Sim) -> BTreeMap<SkillId, InstanceId> {
    let mut used = best_held(sim);
    for of in [gear::weapon, gear::shield] {
        if let Some((id, _)) = of(&sim.content, &sim.world)
            && let Some(inst) = sim.world.bank.instances.get(&id)
            && let Some(skill) = sim.content.items.get(inst.item).fights_with()
        {
            used.insert(skill, id);
        }
    }
    used
}

/// The best tool, weapon or shield `sim`'s character holds for each skill one
/// raises.
fn best_held(sim: &Sim) -> BTreeMap<SkillId, InstanceId> {
    let mut best: BTreeMap<SkillId, (Ql, InstanceId)> = BTreeMap::new();
    for (&id, inst) in &sim.world.bank.instances {
        let def = sim.content.items.get(inst.item);
        let tool = def.tool.as_ref().and_then(|t| t.skill);
        let raises = tool.into_iter().chain(def.fights_with());
        for skill in raises.collect::<BTreeSet<_>>() {
            let had = best.entry(skill).or_insert((inst.ql, id));
            *had = (*had).max((inst.ql, id));
        }
    }
    best.into_iter()
        .map(|(skill, (_, id))| (skill, id))
        .collect()
}

/// The tool or weapon `id` of `sim`'s bank.
fn held_view(sim: &Sim, id: InstanceId, text: &Text<'_>, fmt: &Fmt) -> HeldView {
    let Some(inst) = sim.world.bank.instances.get(&id) else {
        return HeldView::default();
    };
    let hands = [gear::weapon, gear::shield].map(|of| of(&sim.content, &sim.world));
    let fights = sim.content.items.get(inst.item).fights_with();
    HeldView {
        instance: Some(id),
        in_hand: fights.map(|_| hands.iter().flatten().any(|&(held, _)| held == id)),
        name: item_name(&sim.content, inst.item, text),
        icon: IconRef::new(sim.content.items.get(inst.item).icon.clone()),
        ql: fmt.ql(inst.ql.0),
        band: ql_band(inst.ql.0),
        rarity: tier_of(inst.rarity),
        best: best(inst, text, fmt),
        upgrades: improve::action_for(&sim.content, inst.item).is_some(),
    }
}

/// What the pointer asks of the sheet `view`: what it asks of its skills
/// ([`input`]), and of keeping gear up.
pub fn pointer(view: &SheetView, pointer: &PointerInput) -> Vec<Intent> {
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
        return id.map(Intent::Upgrade).into_iter().collect();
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
