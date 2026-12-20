//! The character page (architecture §13.9, `docs/design/ui.md` §3): the
//! characteristics in their sets (Brawn, Wits, Spirit) with three
//! decimals, and the whole skill tree, each parent with its children under
//! it whatever page they are on. Its tabs are the content's; a click on
//! one shows it (`TAB`). The Knacks tab's body comes with ticket T41:
//! until then it says it is empty.

use rules::Sim;
use rules::ids::SkillId;
use rules::units::Pts;
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::{SkillRow, content_tabs, skill_row};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{Level, TabView};

/// The tab that shows the characteristics.
// check-text: not player text, a content tab's id
pub const CHARACTERISTICS: &str = "characteristics";
/// The tab that shows the skill tree.
// check-text: not player text, a content tab's id
pub const SKILL_TREE: &str = "skill_tree";

/// A characteristic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CharRow {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its level.
    pub level: Level,
    /// The level with three decimals (`20.412`).
    pub text: String,
}

/// A set of characteristics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CharGroup {
    /// The set's id (`brawn`).
    pub id: String,
    /// Its name.
    pub name: String,
    /// The mean of its characteristics, three decimals.
    pub mean: String,
    /// Its characteristics, in the content's order.
    pub chars: Vec<CharRow>,
}

/// What the character page's tab shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum CharacterBody {
    /// The characteristics, by set.
    Characteristics(Vec<CharGroup>),
    /// Every skill, each parent followed by its children.
    Tree(Vec<SkillRow>),
    /// Nothing yet: why.
    Empty(String),
}

impl Default for CharacterBody {
    fn default() -> Self {
        CharacterBody::Empty(String::new())
    }
}

/// The character page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CharacterView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// What it shows.
    pub body: CharacterBody,
}

/// `points` with three decimals and `mark` between (`20.412`).
pub fn three_decimals(points: Pts, mark: &str) -> String {
    let level = Level::of(points);
    format!("{}{mark}{:03}", level.whole, level.micro / 1_000)
}

/// The characteristics of `sim`'s world, by set (the sets by id, as the
/// sidebar's foot has them; content gives them no order of their own).
pub fn characteristics(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<CharGroup> {
    let mut groups: Vec<(CharGroup, u64)> = Vec::new();
    for (id, def) in sim.content.chars.iter() {
        let points = sim
            .world
            .chars
            .get(usize::from(id.0))
            .copied()
            .unwrap_or(Pts::ZERO);
        let row = CharRow {
            id: def.id.clone(),
            name: text.get(&format!("char.{}", def.id)),
            level: Level::of(points),
            text: three_decimals(points, fmt.decimal()),
        };
        match groups.iter_mut().find(|(g, _)| g.id == def.group) {
            Some((group, sum)) => {
                group.chars.push(row);
                *sum += u64::from(points.0);
            }
            None => groups.push((
                CharGroup {
                    id: def.group.clone(),
                    name: text.get(&format!("char_group.{}", def.group)),
                    mean: String::new(),
                    chars: vec![row],
                },
                u64::from(points.0),
            )),
        }
    }
    groups.sort_by(|(a, _), (b, _)| a.id.cmp(&b.id));
    groups
        .into_iter()
        .map(|(mut group, sum)| {
            let n = u64::try_from(group.chars.len()).unwrap_or(1).max(1);
            let mean = Pts(u32::try_from(sum / n).unwrap_or(u32::MAX));
            group.mean = three_decimals(mean, fmt.decimal());
            group
        })
        .collect()
}

/// Every skill of `sim`'s content as the tree: each skill with no parent,
/// in the content's (id) order, each followed by its children.
pub fn tree(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Vec<SkillRow> {
    let content = &sim.content;
    let children = |parent: Option<SkillId>| -> Vec<SkillId> {
        content
            .skills
            .iter()
            .filter(|(_, def)| def.parent == parent)
            .map(|(id, _)| id)
            .collect()
    };
    let mut rows = Vec::new();
    let mut stack: Vec<(SkillId, u8)> = children(None).into_iter().rev().map(|s| (s, 0)).collect();
    while let Some((skill, depth)) = stack.pop() {
        rows.push(skill_row(sim, skill, depth, text, fmt));
        // A cycle can't be built (content validation), but a tree never
        // goes deeper than the skills there are.
        if rows.len() > usize::from(content.skills.len()) {
            break;
        }
        let next = depth.saturating_add(1);
        stack.extend(children(Some(skill)).into_iter().rev().map(|s| (s, next)));
    }
    rows
}

/// The character page of `sim`'s world, the content page `page` (its id)
/// on tab `tab`.
pub fn build(sim: &Sim, page: &str, tab: u8, text: &Text<'_>, fmt: &Fmt) -> CharacterView {
    let tabs = content_tabs(sim, page, tab, text);
    let body = match tabs.get(usize::from(tab)).map(|t| t.id.as_str()) {
        Some(CHARACTERISTICS) => CharacterBody::Characteristics(characteristics(sim, text, fmt)),
        Some(SKILL_TREE) => CharacterBody::Tree(tree(sim, text, fmt)),
        _ => CharacterBody::Empty(text.get("character.empty")),
    };
    CharacterView { tabs, tab, body }
}

/// What a click on the character page asks for: another tab.
pub fn input(view: &CharacterView, pointer: &PointerInput) -> Vec<Intent> {
    match pointer.clicked {
        Some(hit) if hit.widget == widget::TAB => match u8::try_from(hit.item) {
            Ok(tab) if usize::from(tab) < view.tabs.len() && tab != view.tab => {
                vec![Intent::Tab(tab)]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_decimals_cut_down() {
        assert_eq!(three_decimals(Pts(20_412_999), "."), "20.412");
        assert_eq!(three_decimals(Pts(19_500_000), ","), "19,500");
        assert_eq!(three_decimals(Pts(1_000), "."), "0.001");
    }
}
