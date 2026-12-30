//! Sidebar groups and pages, with their layouts and tabs.
//! Declared by ticket 0201; filled by ticket 0203.

use serde::Deserialize;

use super::action::ActionKind;
use crate::content::cx::{Cx, Origin};
use crate::ids::{GroupId, SkillId};

/// A sidebar group as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGroup {
    /// Its id.
    pub id: String,
    /// Its place in the sidebar (smaller first).
    pub sort: u16,
    /// Its icon id.
    pub icon: String,
}

/// A sidebar group, built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupDef {
    /// Its id.
    pub id: String,
    /// Its place in the sidebar.
    pub sort: u16,
    /// Its icon id.
    pub icon: String,
}

/// How a page lays out its body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum PageLayout {
    /// A grid of action cards (gathering).
    #[default]
    Cards,
    /// A recipe list and a detail panel (crafting).
    Workbench,
    /// Areas, foes and the fight.
    Combat,
    /// A table of items or skills.
    Sheet,
    /// Farm plots.
    Plots,
    /// Animal pens.
    Pens,
    /// A deity's shrine.
    Shrine,
    /// Meditation paths.
    Meditation,
    /// Cooking.
    Kitchen,
    /// The character.
    Character,
    /// The rock face and its veins.
    Rock,
    /// Treasure caskets and the trail.
    Treasure,
    /// What the character wears and holds.
    Gear,
    /// Great beasts (a tab of the combat page).
    Beasts,
    /// What goes on by itself in a station's rooms: pits and jars.
    Loads,
    /// The medicine bag.
    Bag,
    /// The grove's places.
    Grove,
    /// The roads, on a map of the land.
    Roads,
    /// The goblin camp and its chests (a tab of the combat page).
    Camps,
    /// The kinds of tool, and which one is used.
    Kit,
}

impl PageLayout {
    /// Whether it is of the character or its things, so that it hosts no skill.
    #[must_use]
    pub const fn of_things(self) -> bool {
        matches!(self, Self::Character | Self::Gear | Self::Kit)
    }
}

/// A page's tab as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTab {
    /// Its id, unique on its page.
    pub id: String,
    /// The skills whose actions it shows.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The kinds of action it shows.
    #[serde(default)]
    pub kinds: Vec<ActionKind>,
    /// A sub-heading it groups under.
    #[serde(default)]
    pub group: Option<String>,
    /// Its own layout, over the page's.
    #[serde(default)]
    pub layout: Option<PageLayout>,
}

/// A page's tab, built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabDef {
    /// Its id.
    pub id: String,
    /// The skills whose actions it shows.
    pub skills: Vec<SkillId>,
    /// The kinds of action it shows.
    pub kinds: Vec<ActionKind>,
    /// A sub-heading it groups under.
    pub group: Option<String>,
    /// Its own layout, over the page's: such a tab shows with no action too.
    pub layout: Option<PageLayout>,
}

/// A sidebar page as a content file writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPage {
    /// Its id.
    pub id: String,
    /// Its sidebar group.
    pub group: String,
    /// How its body is laid out.
    pub layout: PageLayout,
    /// The skills it hosts.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Its tabs.
    #[serde(default)]
    pub tabs: Vec<RawTab>,
    /// Its icon id.
    pub icon: String,
    /// Its place in its group.
    pub sort: u16,
    /// Whether what its skills make, and what only they use, is kept in
    /// the pantry.
    #[serde(default)]
    pub pantry: bool,
}

/// A sidebar page, built and resolved to dense ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageDef {
    /// Its id.
    pub id: String,
    /// Its sidebar group.
    pub group: GroupId,
    /// How its body is laid out.
    pub layout: PageLayout,
    /// The skills it hosts.
    pub hosts: Vec<SkillId>,
    /// Its tabs.
    pub tabs: Vec<TabDef>,
    /// Its icon id.
    pub icon: String,
    /// Its place in its group.
    pub sort: u16,
    /// Whether what its skills make, and what only they use, is kept in
    /// the pantry.
    pub pantry: bool,
}

/// Builds `raw`.
pub fn resolve_group(raw: &RawGroup, _at: &Origin, _cx: &mut Cx) -> GroupDef {
    GroupDef {
        id: raw.id.clone(),
        sort: raw.sort,
        icon: raw.icon.clone(),
    }
}

/// Builds `raw`; a tab id twice on a page is a problem.
pub fn resolve(raw: &RawPage, at: &Origin, cx: &mut Cx) -> PageDef {
    let mut tabs: Vec<TabDef> = Vec::new();
    for tab in &raw.tabs {
        if tabs.iter().any(|t| t.id == tab.id) {
            cx.error(
                at,
                Some(&tab.id),
                format!("page `{}` has two tabs `{}`", raw.id, tab.id),
            );
        }
        tabs.push(TabDef {
            id: tab.id.clone(),
            skills: tab.skills.iter().map(|s| cx.skill(at, s)).collect(),
            kinds: tab.kinds.clone(),
            group: tab.group.clone(),
            layout: tab.layout,
        });
    }
    PageDef {
        id: raw.id.clone(),
        group: cx.group(at, &raw.group),
        layout: raw.layout,
        hosts: raw.hosts.iter().map(|s| cx.skill(at, s)).collect(),
        tabs,
        icon: raw.icon.clone(),
        sort: raw.sort,
        pantry: raw.pantry,
    }
}
