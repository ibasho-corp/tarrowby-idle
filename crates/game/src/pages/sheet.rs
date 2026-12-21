//! A sheet of passive skills (architecture §13.9): the Arms and Tools
//! pages, whose skills gain from use elsewhere (a weapon's in a fight, a
//! tool's in the work it does). Read-only: each hosted skill with its
//! whole points, its decimals and a bar of its fraction, grouped under
//! the page's tabs, so every one shows at once with nothing to click.

use rules::Sim;
use rules::ids::{PageId, SkillId};
use serde::Serialize;

use super::{SkillRow, skill_row};
use crate::fmt::Fmt;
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
    /// The groups, in the page's order.
    pub groups: Vec<SheetGroup>,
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
    let row = |&skill: &SkillId| skill_row(sim, skill, 0, text, fmt);
    let mut groups: Vec<SheetGroup> = def
        .tabs
        .iter()
        .map(|tab| SheetGroup {
            id: tab.id.clone(),
            name: text.get(&format!("tab.{}.{}", def.id, tab.id)),
            skills: tab.skills.iter().map(row).collect(),
        })
        .collect();
    let rest: Vec<SkillRow> = def
        .hosts
        .iter()
        .filter(|s| !def.tabs.iter().any(|t| t.skills.contains(s)))
        .map(row)
        .collect();
    if !rest.is_empty() {
        groups.push(SheetGroup {
            id: String::new(),
            name: String::new(),
            skills: rest,
        });
    }
    SheetView { groups }
}
