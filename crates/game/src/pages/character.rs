//! The character page (architecture §13.9, `docs/design/ui.md` §3): the
//! character so far (its time, its work, its fights and its best skills)
//! beside the characteristics in their sets (Brawn, Craft, Spirit) with
//! three decimals and what each helps with, and the whole skill tree, each parent with its children under
//! it whatever page they are on. Its tabs are the content's; a click on
//! one shows it (`TAB`). The Knacks tab's body comes with ticket T41:
//! until then it says it is empty.

use rules::Sim;
use rules::content::kinds::char::CharDef;
use rules::ids::SkillId;
use rules::mods::Target;
use rules::units::Pts;
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::combat::{FactView, WeaponView, figure, shield_view, weapon_view};
use super::sheet::{self, SkillDetail, picked};
use super::{SkillRow, begun, content_tabs, next, skill_row};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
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
    /// The page of the Almanac of what it shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Entry>,
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its level.
    pub level: Level,
    /// The level with three decimals (`20.412`).
    pub text: String,
    /// What its points help with, or that nothing uses them yet.
    pub gives: String,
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

/// The character so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ProfileView {
    /// Its heading.
    pub title: String,
    /// What it has done: its time in the world, what it made and killed.
    pub facts: Vec<FactView>,
    /// Its picture's id, by what it holds.
    pub figure: String,
    /// The weapon and the shield it would fight with, each with its
    /// heading.
    pub hands: Vec<(String, WeaponView)>,
    /// The best skills' heading.
    pub best_title: String,
    /// Its best skills, highest first, [`BEST`] at most; none never used.
    pub best: Vec<SkillRow>,
}

/// The best skills shown.
pub const BEST: usize = 6;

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
    /// The character so far, beside the characteristics.
    pub profile: Option<ProfileView>,
    /// What it shows.
    pub body: CharacterBody,
    /// The first skills the tree leaves out: nothing raises them yet.
    pub next: Vec<SkillRow>,
    /// Their heading, which counts them all.
    pub next_title: String,
    /// The tree's skill picked.
    pub detail: Option<SkillDetail>,
}

/// `points` with three decimals and `mark` between (`20.412`).
pub fn three_decimals(points: Pts, mark: &str) -> String {
    let level = Level::of(points);
    format!("{}{mark}{:03}", level.whole, level.micro / 1_000)
}

/// What the points of `def` help with, in words: its first modifier's
/// target.
// check-text: not player text, text keys
pub fn gives(def: &CharDef, text: &Text<'_>) -> String {
    // Nothing uses favor until there are shrines to ask it of.
    let Some(first) = def.per_point.first() else {
        return text.get("character.gives.nothing");
    };
    let key = match first.target {
        Target::Damage => "character.gives.damage",
        Target::Defense => "character.gives.defense",
        Target::OfflineCap => "character.gives.away",
        Target::RarityGap => "character.gives.luck",
        Target::Chance(_) => "character.gives.chance",
        Target::Speed(_) => "character.gives.speed",
        _ => "character.gives.nothing",
    };
    text.get(key)
}

/// The character of `sim`'s world so far.
pub fn profile_view(sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> ProfileView {
    let world = &sim.world;
    let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
    let fact = |key: &str, value: String| FactView {
        label: text.get(key),
        value,
        ..FactView::default()
    };
    let stats = &world.stats;
    let mut skills: Vec<(SkillId, Pts)> = sim
        .content
        .skills
        .iter()
        .map(|(id, _)| (id, world.skill(id)))
        .filter(|&(_, points)| points > Pts::points(1))
        .collect();
    // Highest first; the content's order between equals.
    skills.sort_by_key(|&(_, points)| std::cmp::Reverse(points.0));
    ProfileView {
        title: text.get("character.you"),
        facts: vec![
            fact("character.fact.time", fmt.duration_steps(world.now.0)),
            fact("character.fact.attempts", count(stats.completions)),
            fact(
                "character.fact.got",
                count(stats.got.saturating_add(stats.made)),
            ),
            fact("character.fact.kills", count(stats.kills)),
            fact("character.fact.deaths", count(stats.deaths)),
            fact(
                "character.fact.away",
                fmt.duration_secs(rules::away::cap_seconds(sim)),
            ),
            fact(
                "character.fact.lucky",
                fmt.duration_steps(rules::rarity::average_wait(sim).0),
            ),
        ],
        figure: figure(sim),
        hands: [
            ("character.weapon", weapon_view(sim, text, fmt)),
            ("character.shield", shield_view(sim, text, fmt)),
        ]
        .into_iter()
        .filter_map(|(title, held)| Some((text.get(title), held?)))
        .collect(),
        best_title: text.get("character.best"),
        // cut: the best ones, as the heading says; the next tab has all.
        best: skills
            .iter()
            .take(BEST)
            .map(|&(skill, _)| skill_row(sim, skill, 0, text, fmt))
            .collect(),
    }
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
            book: Some(Entry::Char(id)),
            id: def.id.clone(),
            name: text.get(&format!("char.{}", def.id)),
            level: Level::of(points),
            text: three_decimals(points, fmt.decimal()),
            gives: gives(def, text),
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

/// The skills of `sim`'s content that have begun ([`begun`]) as the tree:
/// each skill with no parent, in the content's (id) order, each followed by
/// its children.
pub fn tree(sim: &Sim) -> Vec<(SkillId, u8)> {
    let content = &sim.content;
    let children = |parent: Option<SkillId>| -> Vec<SkillId> {
        content
            .skills
            .iter()
            .filter(|(_, def)| def.parent == parent)
            .map(|(id, _)| id)
            .collect()
    };
    let begun = begun(sim);
    let mut rows = Vec::new();
    let mut stack: Vec<(SkillId, u8)> = children(None).into_iter().rev().map(|s| (s, 0)).collect();
    while let Some((skill, depth)) = stack.pop() {
        if begun.contains(&skill) {
            rows.push((skill, depth));
        }
        // A cycle can't be built (content validation), but a tree never
        // goes deeper than the skills there are.
        if rows.len() > usize::from(content.skills.len()) {
            // cut: a tree without end, which can't be built.
            break;
        }
        let next = depth.saturating_add(1);
        stack.extend(children(Some(skill)).into_iter().rev().map(|s| (s, next)));
    }
    rows
}

/// The character page of `sim`'s world, the content page `page` (its id)
/// on tab `tab`.
pub fn build(sim: &Sim, page: &str, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> CharacterView {
    let tab = ui.tab();
    let tree: Vec<(SkillId, u8)> = tree(sim);
    let tabs = content_tabs(sim, page, tab, text);
    let body = match tabs.get(usize::from(tab)).map(|t| t.id.as_str()) {
        Some(CHARACTERISTICS) => CharacterBody::Characteristics(characteristics(sim, text, fmt)),
        Some(SKILL_TREE) => CharacterBody::Tree(
            tree.iter()
                .map(|&(skill, depth)| skill_row(sim, skill, depth, text, fmt))
                .collect(),
        ),
        _ => CharacterBody::Empty(text.get("character.empty")),
    };
    let profile = matches!(body, CharacterBody::Characteristics(_));
    let treed = matches!(body, CharacterBody::Tree(_));
    let all = sim.content.skills.iter().map(|(id, _)| id);
    let (next, next_title) = if treed {
        next(sim, all, text, fmt)
    } else {
        (Vec::new(), String::new())
    };
    let ids: Vec<SkillId> = tree.iter().map(|&(skill, _)| skill).collect();
    CharacterView {
        tabs,
        tab,
        profile: profile.then(|| profile_view(sim, text, fmt)),
        body,
        next,
        next_title,
        detail: picked(sim, &ids, 0, ui, text, fmt).filter(|_| treed),
    }
}

/// What a click on the character page asks for: another tab, a skill of the
/// tree, or to go where the one picked rises.
pub fn input(view: &CharacterView, pointer: &PointerInput) -> Vec<Intent> {
    match pointer.clicked {
        Some(hit) if hit.widget == widget::TAB => match u8::try_from(hit.item) {
            Ok(tab) if usize::from(tab) < view.tabs.len() && tab != view.tab => {
                vec![Intent::Tab(tab)]
            }
            _ => Vec::new(),
        },
        _ => {
            let count = match &view.body {
                CharacterBody::Tree(rows) => rows.len(),
                _ => 0,
            };
            sheet::input(count, view.detail.as_ref(), pointer)
        }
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
