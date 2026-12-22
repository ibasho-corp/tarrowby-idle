//! A sheet of passive skills (architecture §13.9): the Arms and Tools
//! pages, whose skills gain from use elsewhere (a weapon's in a fight, a
//! tool's in the work it does). Read-only: each hosted skill with its
//! whole points, its decimals and a bar of its fraction, grouped under
//! the page's tabs, so every one shows at once with nothing to click.

use std::collections::{BTreeMap, BTreeSet};

use rules::content::kinds::item::ItemDef;
use rules::ids::{PageId, SkillId};
use rules::units::Ql;
use rules::{ItemId, Sim};
use serde::Serialize;

use super::combat::{WeaponView, weapon_view};
use super::{SkillRow, begun, item_name, later, skill_row};
use crate::fmt::Fmt;
use crate::skin::ql_band;
use crate::text::Text;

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
    /// What is left out, if anything is.
    pub later: Option<String>,
    /// The best tool or weapon held for each skill that one raises, by the
    /// skill's id.
    pub held: BTreeMap<String, HeldView>,
    /// What the weapon in hand is headed.
    pub hand_title: String,
    /// The weapon in hand, on the page of weapons.
    pub hand: Option<WeaponView>,
}

/// A tool or weapon held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HeldView {
    /// Its name.
    pub name: String,
    /// Its quality, as text.
    pub ql: String,
    /// Its quality's band ([`crate::skin::ql_band`]).
    pub band: u8,
}

impl SheetView {
    /// Every skill's id, group by group.
    pub fn skill_ids(&self) -> impl Iterator<Item = &str> {
        self.groups
            .iter()
            .flat_map(|g| g.skills.iter().map(|s| s.id.as_str()))
    }
}

/// The sheet of page `page` in `sim`'s world: each tab's skills, then the
/// hosted skills no tab names.
pub fn build(sim: &Sim, page: PageId, text: &Text<'_>, fmt: &Fmt) -> SheetView {
    let def = sim.content.pages.get(page);
    let begun = begun(sim);
    let row = |&skill: &SkillId| skill_row(sim, skill, 0, text, fmt);
    let open = |skill: &&SkillId| begun.contains(skill);
    let mut groups: Vec<SheetGroup> = def
        .tabs
        .iter()
        .map(|tab| SheetGroup {
            id: tab.id.clone(),
            name: text.get(&format!("tab.{}.{}", def.id, tab.id)),
            skills: tab.skills.iter().filter(open).map(row).collect(),
        })
        .filter(|group| !group.skills.is_empty())
        .collect();
    let rest: Vec<SkillRow> = def
        .hosts
        .iter()
        .filter(|s| !def.tabs.iter().any(|t| t.skills.contains(s)))
        .filter(open)
        .map(row)
        .collect();
    if !rest.is_empty() {
        groups.push(SheetGroup {
            id: String::new(),
            name: String::new(),
            skills: rest,
        });
    }
    let held = held(sim, text, fmt);
    let weapons = groups.iter().flat_map(|g| &g.skills).any(|s| {
        sim.content
            .items
            .iter()
            .any(|(_, item)| swung_by(item, sim, &s.id))
    });
    let hosted: BTreeSet<SkillId> = def.hosts.iter().copied().collect();
    SheetView {
        groups,
        about: text.get("sheet.about"),
        later: later(hosted.difference(&begun).count(), text),
        held,
        hand_title: text.get("sheet.in_hand"),
        hand: weapon_view(sim, text, fmt).filter(|_| weapons),
    }
}

/// Whether `item` is a weapon the skill `skill` swings.
fn swung_by(item: &ItemDef, sim: &Sim, skill: &str) -> bool {
    let weapon = item.equip.as_ref().and_then(|e| e.weapon.as_ref());
    weapon.is_some_and(|w| sim.content.skills.get(w.skill).id == skill)
}

/// The best tool or weapon `sim`'s character holds for each skill one
/// raises.
fn held(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> BTreeMap<String, HeldView> {
    let mut best: BTreeMap<SkillId, (Ql, ItemId)> = BTreeMap::new();
    for inst in sim.world.bank.instances.values() {
        let def = sim.content.items.get(inst.item);
        let tool = def.tool.as_ref().and_then(|t| t.skill);
        let weapon = def.equip.as_ref().and_then(|e| e.weapon.as_ref());
        let raises = tool.into_iter().chain(weapon.map(|w| w.skill));
        for skill in raises.collect::<BTreeSet<_>>() {
            let had = best.entry(skill).or_insert((inst.ql, inst.item));
            *had = (*had).max((inst.ql, inst.item));
        }
    }
    best.into_iter()
        .map(|(skill, (ql, item))| {
            let held = HeldView {
                name: item_name(&sim.content, item, text),
                ql: fmt.ql(ql.0),
                band: ql_band(ql.0),
            };
            (sim.content.skills.get(skill).id.clone(), held)
        })
        .collect()
}
