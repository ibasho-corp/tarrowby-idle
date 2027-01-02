//! The Almanac (ticket 0729): a page for everything in the game, made from
//! the content by the functions the game itself goes by. Here is what a page
//! says, as plain data; its screen paints a [`Page`] and goes to the
//! [`Entry`] of the row clicked.
//!
//! - [`book`]: the screen: where it is open and how the player came there.
//! - [`facts`]: the pages of all but items.
//! - [`index`]: every page, what it gives and what it takes.
//! - [`prices`]: what an item sells for.
//! - [`rares`]: the ways to get a Rare thing, and the materials that make one for sure.
//! - [`search`]: the pages a search finds.
//!
//! A dish the player hasn't discovered is a secret ([`Almanac::secret`]):
//! every list goes through [`Almanac::section`], which leaves it out and
//! says only how many there are.

pub mod book;
pub mod facts;
pub mod index;
pub mod left;
pub mod links;
pub mod prices;
mod rares;
pub mod search;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use rules::content::Content;
use rules::content::givers::Share;
use rules::content::kinds::action::{ActionDef, ActionKind, Need as ToolNeed, Req};
use rules::content::kinds::creature::DmgKind;
use rules::content::kinds::item::{ItemDef, TrapDef};
use rules::content::kinds::page::PageLayout;
use rules::ids::{ActionId, AreaId, CreatureId, ItemId, ShopId, SkillId};
use rules::refusal::Refusal;
use rules::units::{Chance, Pts};
use rules::work::plan::{Plan, slowed};
use rules::{Sim, farm, fires, kitchen};
use serde::Serialize;
use shuyi::prelude::GameData as _;

use super::bank::Fact;
use super::cards;
use super::{action_icon, action_name, gear_facts, homestead, item_name, refusal_text, tool_name};
use crate::fmt::Fmt;
use crate::text::Text;
use crate::view::IconRef;
pub use facts::Told;
use index::Lives;
pub use index::{Entry, Gift, Index, Need, Role};
use prices::SellsView;

/// A thing named on a page: a click goes to its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Row {
    /// The page it leads to.
    pub leads: Entry,
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many, or how often (`3 ×`, `Takes 3`, `12%`); empty where nobody counts.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub amount: String,
    /// What for, or as what (`Fuel`, `Any log`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// What it costs in its shop, in copper coins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pays: Option<u64>,
    /// What it still needs, beside a padlock; empty where it is open.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locked: String,
    /// The skill whose work it is, which long lists are grouped by.
    #[serde(skip)]
    #[cfg_attr(feature = "tools", schemars(skip))]
    pub skill: Option<SkillId>,
}

/// Rows under a heading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Section {
    /// Which one it is, for the screen and the tests: its text's key.
    #[serde(skip)]
    pub key: &'static str,
    /// The heading.
    pub title: String,
    /// The rows.
    pub rows: Vec<Row>,
    /// The skills the rows are the work of, in their order; none where the
    /// list isn't grouped.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<(SkillId, Row)>,
    /// How many dishes to discover belong here (`3 undiscovered dishes`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub undiscovered: String,
}

/// How something is made or done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RecipeView {
    /// Its own page.
    pub leads: Entry,
    /// Its name; empty where the page has the same.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The skill and its level, the station and the tool.
    pub needs: Vec<Row>,
    /// The time it takes and its chance now.
    pub facts: Vec<Fact>,
    /// What it is made of.
    pub materials: Section,
    /// What it gives; left out on the page of the only thing it gives.
    pub gives: Option<Section>,
    /// What it still needs, beside a padlock; empty where it is open.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locked: String,
}

/// A page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Page {
    /// Which it is.
    pub entry: Entry,
    /// What sort of page (`Item`).
    pub sort: String,
    /// The name.
    pub name: String,
    /// The picture.
    pub icon: IconRef,
    /// What it is, in a sentence; empty where the name says it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// What it still needs, beside a padlock; empty where it is open.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locked: String,
    /// The heading of the recipes.
    pub recipes_title: String,
    /// The recipes that make it.
    pub recipes: Vec<RecipeView>,
    /// How many the player has: the label and the count.
    pub have: Option<Fact>,
    /// What it sells for.
    pub sells: Option<SellsView>,
    /// What is told of it in a word, for the left side.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Told>,
    /// The lists that belong at the left, where there is room.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Section>,
    /// The lists, those with nothing on them left out.
    pub sections: Vec<Section>,
}

/// The Almanac of a content: built once, then only read.
#[derive(Clone, Debug, Default)]
pub struct Almanac {
    /// What it knows.
    pub index: Index,
    /// Each item's name and each action's, by its number: a page names hundreds of them.
    items: Vec<Named>,
    actions: Vec<Named>,
}

/// A name of the content's.
#[derive(Clone, Debug)]
struct Named {
    /// Its text key.
    key: String,
    /// It.
    text: String,
}

impl Named {
    // check-text: not player text, text keys
    fn of(content: &Content, sort: &str, id: &str) -> Named {
        let key = [sort, id].concat();
        let text = crate::text::pick(None, &content.text, &key);
        Named { key, text }
    }

    /// It as [`Text::get`] has it: the UI's own text for the key comes first.
    fn get(&self, text: &Text<'_>) -> String {
        if text.ctx().game.lang().has(&self.key) {
            return text.get(&self.key);
        }
        self.text.clone()
    }
}

impl Almanac {
    /// The Almanac of `content`.
    pub fn of(content: &Content) -> Almanac {
        let items = content.items.iter();
        let actions = content.actions.iter();
        Almanac {
            index: Index::of(content),
            // check-text: not player text, text keys
            items: items
                .map(|(_, def)| Named::of(content, "item.", &def.id))
                .collect(),
            // check-text: not player text, text keys
            actions: actions
                .map(|(_, def)| Named::of(content, "action.", &def.id))
                .collect(),
        }
    }

    /// Every page there is, those of secrets too.
    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.index.entries.iter().copied()
    }

    /// Whether `entry` is a dish the player hasn't discovered, or its recipe:
    /// nothing may name it.
    pub fn secret(&self, sim: &Sim, entry: Entry) -> bool {
        self.dish(sim, entry).is_some()
    }

    /// The dish `entry` would give away.
    fn dish(&self, sim: &Sim, entry: Entry) -> Option<ItemId> {
        let (content, world) = (&sim.content, &sim.world);
        let knows = |a: ActionId| kitchen::knows(content, world, a);
        match entry {
            Entry::Item(item) => {
                let recipes = self.index.dishes.get(&item)?;
                (!recipes.iter().any(|a| knows(*a))).then_some(item)
            }
            Entry::Recipe(action) => {
                let first = content.actions.get(action).outputs.first()?;
                let own = Entry::Item(first.item);
                // One made another way is no secret, but this way still is.
                (!knows(action))
                    .then_some(first.item)
                    .or_else(|| self.dish(sim, own))
            }
            _ => None,
        }
    }

    /// The page of `entry`; none for a secret.
    pub fn page(&self, sim: &Sim, entry: Entry, text: &Text<'_>, fmt: &Fmt) -> Option<Page> {
        if self.secret(sim, entry) {
            return None;
        }
        let row = self.row(sim, entry, text);
        // check-text: not player text, text keys
        let made = !matches!(entry, Entry::Recipe(a) if !makes(sim.content.actions.get(a)));
        let sort = if made {
            format!("almanac.sort.{}", entry.parts().0)
        } else {
            "almanac.work".to_owned()
        };
        let mut page = Page {
            entry,
            sort: text.get(&sort),
            about: about(&sim.content, entry, text),
            // check-text: not a data name, a view's words
            name: row.name,
            icon: row.icon,
            locked: row.locked,
            recipes_title: String::new(),
            recipes: Vec::new(),
            have: None,
            sells: None,
            facts: Vec::new(),
            left: Vec::new(),
            sections: Vec::new(),
        };
        let writer = Writer {
            of: self,
            on: entry,
            sim,
            text,
            fmt,
            waits: RefCell::default(),
            asks: RefCell::default(),
            takes: RefCell::default(),
            roles: RefCell::default(),
            skills: RefCell::default(),
        };
        match entry {
            Entry::Item(item) => writer.item(item, &mut page),
            _ => writer.other(entry, &mut page),
        }
        let some = |s: &Section| !s.rows.is_empty() || !s.undiscovered.is_empty();
        page.left.retain(some);
        page.sections.retain(some);
        Some(page)
    }

    /// The icon of `entry`: of a kind, that of the first of it that is no
    /// secret.
    fn icon(&self, sim: &Sim, entry: Entry) -> IconRef {
        let content = &sim.content;
        let item = |id: ItemId| IconRef::new(&*content.items.get(id).icon);
        let first = |all: &[ItemId]| {
            let mut open = all
                .iter()
                .copied()
                .filter(|i| !self.secret(sim, Entry::Item(*i)));
            open.next().map_or_default(item)
        };
        // check-text: not player text, icons
        match entry {
            Entry::Item(id) => item(id),
            Entry::Recipe(id) => action_icon(content, content.actions.get(id)),
            Entry::Kind(_) | Entry::Tool(_) => first(self.members(content, entry)),
            Entry::Skill(id) => IconRef::new(super::skill_icon(content, id)),
            Entry::System(id) => IconRef::new(&*content.pages.get(id).icon),
            Entry::Project(id) => {
                let builder = self.index.builders.get(&id);
                match (&content.projects.get(id).icon, builder) {
                    (None, Some(action)) => action_icon(content, content.actions.get(*action)),
                    _ => homestead::icon_of(content, id),
                }
            }
            Entry::Crop(id) => item(content.crops.get(id).item),
            Entry::Animal(id) => IconRef::new(format!("animal.{}", content.species.get(id).id)),
            Entry::Creature(id) => IconRef::new(&*content.creatures.get(id).icon),
            Entry::Area(id) => IconRef::new(&*content.areas.get(id).icon),
            Entry::Shop(_) => IconRef::new("page.shop"),
            Entry::Casket(id) => IconRef::new(&*content.caskets.get(id).icon),
            Entry::Char(id) => IconRef::new(format!("char.{}", content.chars.get(id).id)),
            Entry::Rare => IconRef::new("page.collection"),
        }
    }

    /// `entry` as a row: its name, its icon and what it still needs.
    pub(crate) fn row(&self, sim: &Sim, entry: Entry, text: &Text<'_>) -> Row {
        let mut row = self.row_with(sim, entry, text, |req| {
            refusal_text(sim, &Refusal::Locked(req), text)
        });
        if let Entry::Skill(skill) = entry {
            row.locked = super::locked(sim, skill, text).unwrap_or_default();
        }
        row
    }

    /// The same, what it needs put in words by `words`.
    fn row_with(
        &self,
        sim: &Sim,
        entry: Entry,
        text: &Text<'_>,
        words: impl FnOnce(Req) -> String,
    ) -> Row {
        Row {
            leads: entry,
            icon: self.icon(sim, entry),
            name: self.name(&sim.content, entry, text),
            amount: String::new(),
            note: String::new(),
            pays: None,
            locked: self.lock(sim, entry).map_or_default(words),
            skill: None,
        }
    }

    /// The name of `entry`: for this module, which asks [`Almanac::secret`] first.
    fn name(&self, content: &Content, entry: Entry, text: &Text<'_>) -> String {
        match entry {
            Entry::Item(id) => self.items[usize::from(id.0)].get(text),
            Entry::Recipe(id) => self.actions[usize::from(id.0)].get(text),
            _ => name(content, entry, text),
        }
    }

    /// The items of a kind, or the tools of one.
    fn members<'a>(&'a self, content: &'a Content, entry: Entry) -> &'a [ItemId] {
        match entry {
            Entry::Kind(tag) => rules::allow::fits(content, tag),
            Entry::Tool(kind) => self.index.tools.get(&kind).map_or(&[], |all| all),
            _ => &[],
        }
    }

    /// What `entry` waits for.
    fn lock(&self, sim: &Sim, entry: Entry) -> Option<Req> {
        let content = &sim.content;
        let work = |id: ActionId| {
            let def = content.actions.get(id);
            let unmet = sim.first_unmet(&def.requires).cloned();
            let station = || def.station.filter(|p| !sim.has_station(*p));
            unmet.or_else(|| station().map(Req::Station))
        };
        let area = |id: AreaId| sim.first_unmet(&content.areas.get(id).requires).cloned();
        match entry {
            Entry::Recipe(id) => work(id),
            Entry::Project(id) if !sim.has_station(id) => work(*self.index.builders.get(&id)?),
            Entry::Area(id) => area(id),
            // Where it is met: shut while each of its places is, or for a great
            // beast its own level. The lowest of them opens it.
            Entry::Creature(foe) => {
                let homes = index::homes(content, foe).into_iter();
                let shut = homes.map(|(id, lives)| match lives {
                    Lives::Beast(level) => {
                        let fighting = content.tuning.combat.fighting?;
                        let own = Req::Skill(fighting, level);
                        sim.first_unmet(&[own]).cloned().or_else(|| area(id))
                    }
                    _ => area(id),
                });
                let shut: Option<Vec<Req>> = shut.collect();
                shut?.into_iter().min_by_key(super::level_asked)
            }
            Entry::Animal(id) => {
                let def = content.species.get(id);
                let level = Req::Skill(content.tuning.ranch.skill, def.level);
                let bought = def.sold.then(|| sim.first_unmet(&[level]).cloned());
                let tames = self.index.tames.get(&id).into_iter().flatten();
                let ways = bought.into_iter().chain(tames.map(|a| work(*a)));
                let shut: Option<Vec<Req>> = ways.collect();
                shut?.into_iter().next()
            }
            Entry::Crop(id) => {
                let crop = content.crops.get(id);
                let skill = farm::skill_of(content, crop.garden)?;
                let own = [Req::Skill(skill, crop.level)];
                sim.first_unmet(&own).cloned()
            }
            _ => None,
        }
    }
}

/// The name of `entry`: for this module, which asks [`Almanac::secret`]
/// first.
fn name(content: &Content, entry: Entry, text: &Text<'_>) -> String {
    // check-text: not player text, text keys
    let key = match entry {
        Entry::Item(id) => return item_name(content, id, text),
        Entry::Recipe(id) => return action_name(content.actions.get(id), text),
        Entry::Tool(kind) => return tool_name(content, kind, text),
        Entry::Crop(id) => return item_name(content, content.crops.get(id).item, text),
        Entry::Kind(id) => format!("tag.{}", content.tags.name(id)),
        Entry::Skill(id) => format!("skill.{}", content.skills.get(id).id),
        Entry::System(id) => format!("page.{}", content.pages.get(id).id),
        Entry::Project(id) => format!("project.{}", content.projects.get(id).id),
        Entry::Animal(id) => format!("species.{}", content.species.get(id).id),
        Entry::Creature(id) => format!("creature.{}", content.creatures.get(id).id),
        Entry::Area(id) => format!("area.{}", content.areas.get(id).id),
        Entry::Shop(id) => format!("shop.{}", content.shops.get(id).id),
        Entry::Casket(id) => format!("casket.{}", content.caskets.get(id).id),
        Entry::Char(id) => format!("char.{}", content.chars.get(id).id),
        Entry::Rare => "almanac.rare".to_owned(),
    };
    text.get(&key)
}

/// What `entry` is, in a sentence.
fn about(content: &Content, entry: Entry, text: &Text<'_>) -> String {
    // check-text: not player text, text keys
    let key = match entry {
        Entry::Item(id) => format!("item.{}.about", content.items.get(id).id),
        Entry::Recipe(id) => format!("action.{}.about", content.actions.get(id).id),
        Entry::Skill(id) => format!("skill.{}.about", content.skills.get(id).id),
        Entry::Project(id) => format!("project.{}.about", content.projects.get(id).id),
        Entry::Creature(id) => format!("creature.{}.about", content.creatures.get(id).id),
        _ => return String::new(),
    };
    text.find(&key).unwrap_or_default()
}

/// Whether what `def` gives first is made by it, not found or cut.
const fn makes(def: &ActionDef) -> bool {
    matches!(def.kind, ActionKind::Make | ActionKind::Burn) && !def.inputs.is_empty()
}

/// Stands for a level in a text that is filled in once for all of them.
// check-text: not player text, a placeholder
const LEVEL: &str = "{level}";

/// What a page is written with.
struct Writer<'a> {
    of: &'a Almanac,
    /// The page's own thing.
    on: Entry,
    sim: &'a Sim,
    text: &'a Text<'a>,
    fmt: &'a Fmt,
    /// What each thing asked for is called: a long page asks for the same ones many
    /// times, and to fill in a text is what costs the most.
    waits: RefCell<BTreeMap<Req, String>>,
    /// The same of a level of each skill, in parts: the level goes between them.
    asks: RefCell<BTreeMap<SkillId, Vec<String>>>,
    /// How many are taken, in words, by the number.
    takes: RefCell<BTreeMap<u32, String>>,
    /// The words for what things are taken for.
    roles: RefCell<BTreeMap<Role, String>>,
    /// What each skill named waits for.
    skills: RefCell<BTreeMap<SkillId, String>>,
}

/// A row to write: where it leads, how many, and what for.
type Line = (Entry, String, String);

impl Writer<'_> {
    /// `entry` as a row. What waits for the skill whose page this is says the
    /// level alone.
    fn row(&self, entry: Entry) -> Row {
        let row = self
            .of
            .row_with(self.sim, entry, self.text, |req| match req {
                Req::Skill(skill, level) if self.on != Entry::Skill(skill) => {
                    let mut asks = self.asks.borrow_mut();
                    let own = asks.entry(skill);
                    let words = own.or_insert_with(|| {
                        let words = super::needs_skill(self.sim, skill, LEVEL, self.text);
                        words.split(LEVEL).map(str::to_owned).collect()
                    });
                    let level = level.whole().to_string();
                    words.join(&level)
                }
                _ => {
                    let mut waits = self.waits.borrow_mut();
                    let words = |req: &Req| match req {
                        Req::Skill(_, level) => self.level(*level),
                        _ => refusal_text(self.sim, &Refusal::Locked(req.clone()), self.text),
                    };
                    waits.entry(req).or_insert_with_key(words).clone()
                }
            });
        let Entry::Skill(skill) = entry else {
            return row;
        };
        let mut skills = self.skills.borrow_mut();
        let own = skills.entry(skill).or_insert_with(|| {
            let locked = super::locked(self.sim, skill, self.text);
            self.of_own(skill, locked.unwrap_or_default())
        });
        let locked = own.clone();
        Row { locked, ..row }
    }

    /// `locked`, what opens `skill`, on the page of a skill it names: the level
    /// alone, by itself or beside those of others.
    fn of_own(&self, skill: SkillId, locked: String) -> String {
        let Entry::Skill(own) = self.on else {
            return locked;
        };
        let content = &self.sim.content;
        let all = content.actions_of_skill.get(&skill).into_iter().flatten();
        let asked = all.flat_map(|a| &content.actions.get(*a).requires);
        let levels = asked.filter_map(|req| match req {
            Req::Skill(s, level) if *s == own => Some(*level),
            _ => None,
        });
        let Some(level) = levels.min() else {
            return locked;
        };
        let words_of_own = super::level_text(self.sim, (own, level), self.text);
        let words = [("levels", &words_of_own as _)];
        if self.text.ctx().text_with("open.at", &words) == locked {
            self.level(level)
        } else {
            let alone = [("level", &level.whole() as _)];
            locked.replace(
                &words_of_own,
                &self.text.ctx().text_with("open.own", &alone),
            )
        }
    }

    /// The section `key` of `lines`, each page once: secrets are left out and
    /// counted.
    fn section(&self, key: &'static str, lines: impl IntoIterator<Item = Line>) -> Section {
        let lines = lines.into_iter();
        let mut rows = Vec::with_capacity(lines.size_hint().1.unwrap_or(0));
        // There are only a few notes, so each is kept once and known by its place.
        let (mut notes, mut seen): (Vec<String>, _) = (Vec::new(), BTreeSet::new());
        let mut dishes = BTreeSet::new();
        for (entry, amount, note) in lines {
            if let Some(dish) = self.of.dish(self.sim, entry) {
                dishes.insert(dish);
                continue;
            }
            let at = notes.iter().position(|own| *own == note);
            let at = at.unwrap_or_else(|| {
                notes.push(note.clone());
                notes.len() - 1
            });
            if seen.insert((entry, at)) {
                let row = self.row(entry);
                rows.push(Row {
                    amount,
                    note,
                    ..row
                });
            }
        }
        let undiscovered = match dishes.len() {
            0 => String::new(),
            1 => self.text.get("almanac.undiscovered.one"),
            n => {
                let n = n.to_string();
                self.text
                    .ctx()
                    .text_with("almanac.undiscovered", &[("n", &n)])
            }
        };
        Section {
            key,
            title: self.text.get(key),
            rows,
            skills: Vec::new(),
            undiscovered,
        }
    }

    /// `n` as a row counts it; nothing for none.
    fn times(&self, n: u32) -> String {
        if n == 0 {
            return String::new();
        }
        let n = self.fmt.count(i64::from(n));
        self.text.ctx().text_with("almanac.times", &[("n", &n)])
    }

    /// How many of the page's thing something takes; nothing for none.
    fn takes_n(&self, n: u32) -> String {
        if n == 0 {
            return String::new();
        }
        let words = || {
            let n = self.fmt.count(i64::from(n));
            self.text.ctx().text_with("almanac.takes_n", &[("n", &n)])
        };
        let mut takes = self.takes.borrow_mut();
        takes.entry(n).or_insert_with(words).clone()
    }

    /// `level` in words; nothing for none.
    fn level(&self, level: Pts) -> String {
        match level.whole() {
            0 => String::new(),
            n => {
                let n = n.to_string();
                self.text.ctx().text_with("almanac.level", &[("level", &n)])
            }
        }
    }

    /// How often a [`Gift`] brings some, and how many beside it (`10%, 1-3`); how
    /// many alone where it always does (`2-4 ×`).
    fn brings(&self, share: Option<Share>) -> String {
        let Some(share) = share else {
            return String::new();
        };
        let (least, most) = share.count;
        let of = |n: u32| self.fmt.count(i64::from(n));
        let n = if least == most {
            of(least)
        } else {
            let words = [("least", &of(least) as _), ("most", &of(most) as _)];
            self.text.ctx().text_with("combat.range", &words)
        };
        if share.sure() {
            let one = (least, most) == (1, 1);
            let words = || self.text.ctx().text_with("almanac.times", &[("n", &n)]);
            return if one { String::new() } else { words() };
        }
        let chance = self.fmt.chance(share.chance.0);
        if most == 1 {
            return chance;
        }
        let words = [("chance", &chance as _), ("n", &n as _)];
        self.text.ctx().text_with("almanac.chance_of", &words)
    }

    /// How long an attempt of `def` takes, by its `plan`: with and without what only
    /// speeds it up, whichever the player has.
    fn times_of(&self, def: &ActionDef, plan: Option<&Plan>) -> Vec<Fact> {
        let fact = |label, steps: u32| Fact::new(label, self.time(steps.into()));
        if let (Some(by), Some(input)) = (def.without, def.inputs.first()) {
            let what = cards::in_line(self.sim, input, self.text);
            let words = [("what", &what as _)];
            let label = |key| self.text.ctx().text_with(key, &words);
            let quick = plan.map_or(def.time, |plan| plan.quick);
            return vec![
                fact(label("almanac.time_with"), quick),
                fact(label("almanac.time_without"), slowed(quick, by)),
            ];
        }
        let steps = plan.map_or(def.time, |plan| plan.steps);
        vec![fact(self.text.get("almanac.time"), steps)]
    }

    /// What `foe` drops and what its corpse is cut into, on its `page`, and which of
    /// its kinds leaves more.
    fn left_by(&self, foe: CreatureId, page: &mut Page) {
        let content = &self.sim.content;
        let gives = self.of.index.gives.get(&Entry::Creature(foe));
        for (key, cut) in [("almanac.drops", false), ("almanac.butchering", true)] {
            let own = gives.into_iter().flatten().filter(|g| g.cut == cut);
            let mut own: Vec<&Gift> = own.collect();
            own.sort_by_key(|g| std::cmp::Reverse(g.share.map(|s| (s.chance, s.milli()))));
            let own = own.into_iter();
            let own = own.map(|g| (g.at, self.brings(g.share), String::new()));
            page.sections.push(self.section(key, own));
        }
        for &prefix in &content.creatures.get(foe).prefixes {
            let def = content.prefixes.get(prefix);
            if def.rolls > 1 {
                page.facts.push(Told {
                    label: self.text.get(&format!("prefix.{}", def.id)),
                    value: self.text.get("almanac.twice"),
                    copper: None,
                });
            }
        }
    }

    /// The word for what something is taken for.
    // check-text: not player text, text keys
    fn role(&self, role: Role) -> String {
        let key = match role {
            Role::Material => return String::new(),
            Role::Upgrade => "almanac.role.upgrade",
            Role::Tool => "almanac.role.tool",
            Role::Ware => "almanac.role.ware",
            Role::Fuel => "almanac.role.fuel",
            Role::Food => "almanac.role.food",
            Role::Feed => "almanac.role.feed",
            Role::Arrow => "almanac.role.arrow",
            Role::Seed => "almanac.role.seed",
            Role::Ground => "almanac.role.ground",
            Role::Compost => "almanac.role.compost",
            Role::Speeds => "almanac.role.speeds",
        };
        let mut roles = self.roles.borrow_mut();
        let own = roles.entry(role);
        own.or_insert_with(|| self.text.get(key)).clone()
    }

    /// The page of what is made at `by`: the thing itself, a project, else
    /// the work.
    fn made_at(&self, by: Entry) -> Entry {
        let Entry::Recipe(action) = by else {
            return by;
        };
        let def = self.sim.content.actions.get(action);
        // Of a recipe to discover the recipe is the secret, though its dish
        // may be known another way.
        if self.of.secret(self.sim, by) {
            return by;
        }
        match (def.project, def.outputs.first()) {
            (Some(project), _) => Entry::Project(project),
            (None, Some(first)) if makes(def) => Entry::Item(first.item),
            _ => by,
        }
    }

    /// Builds Into and Uses, of what takes a thing `as_what` it is: the note
    /// says so where it is taken as any of a kind.
    fn taken(&self, all: &[(Entry, Need)], own: Entry) -> [Section; 2] {
        let into = all.iter().filter(|(_, need)| need.role == Role::Material);
        let into = into.map(|&(what, need)| {
            let made = self.made_at(need.at);
            let to = if made == own { need.at } else { made };
            let kind = matches!(what, Entry::Kind(_)) && what != own;
            let note = if kind {
                name(&self.sim.content, what, self.text)
            } else {
                String::new()
            };
            (to, self.takes_n(need.count), note)
        });
        let uses = all.iter().filter(|(_, need)| need.role != Role::Material);
        let uses = uses.map(|&(_, need)| (need.at, String::new(), self.role(need.role)));
        let [mut into, uses] = [
            self.section("almanac.builds_into", into),
            self.section("almanac.uses", uses),
        ];
        self.group(&mut into);
        [into, uses]
    }

    /// Puts the rows of `section` in order by the skill whose work they are.
    fn group(&self, section: &mut Section) {
        let content = &*self.sim.content;
        for row in &mut section.rows {
            let work = match row.leads {
                Entry::Recipe(action) => Some(action),
                Entry::Project(project) => self.of.index.builders.get(&project).copied(),
                Entry::Item(item) => {
                    let mut from = self.of.index.from.get(&item).into_iter().flatten();
                    from.find_map(|gift| match gift.at {
                        Entry::Recipe(a) if makes(content.actions.get(a)) => Some(a),
                        _ => None,
                    })
                }
                _ => None,
            };
            row.skill = work.map(|a| content.actions.get(a).skill);
        }
        let mut skills: Vec<SkillId> = Vec::new();
        for skill in section.rows.iter().filter_map(|row| row.skill) {
            if !skills.contains(&skill) {
                skills.push(skill);
            }
        }
        let place = |row: &Row| skills.iter().position(|s| Some(*s) == row.skill);
        // What is no skill's work goes last.
        section
            .rows
            .sort_by_key(|row| (place(row).unwrap_or(usize::MAX), !row.locked.is_empty()));
        if skills.len() > 1 {
            let own = skills.iter().map(|s| (*s, self.row(Entry::Skill(*s))));
            section.skills = own.collect();
        }
    }

    fn item(&self, item: ItemId, page: &mut Page) {
        let (content, own) = (&*self.sim.content, Entry::Item(item));
        let index = &self.of.index;
        let from: &[Gift] = index.from.get(&item).map_or(&[], |all| all);
        let makes_it = |entry: Entry| {
            let Entry::Recipe(action) = entry else {
                return None;
            };
            let def = content.actions.get(action);
            let first = def.outputs.first()?.item == item;
            (first && makes(def)).then_some(action)
        };
        let recipes = from.iter().filter_map(|gift| makes_it(gift.at));
        let known = recipes.filter(|a| !self.of.secret(self.sim, Entry::Recipe(*a)));
        page.recipes = known.map(|a| self.recipe(a, Some(item))).collect();
        if let Some(trap) = content.items.get(item).trap {
            // Of the best held, else of a middling one.
            let held = rules::combat::trap::of(&self.sim.world, item);
            let ql = held.map_or(rules::Ql(50 * rules::Ql::SCALE), |(_, ql)| ql);
            let at = self.fmt.ql(ql.0);
            page.facts.push(Told {
                label: self
                    .text
                    .ctx()
                    .text_with("almanac.at_quality", &[("n", &at)]),
                value: super::traps::does(trap, ql, self.text, self.fmt),
                copper: None,
            });
        }
        // Patients aren't what a thing is made of: they bring it.
        let mut made = from.iter().filter_map(|gift| makes_it(gift.at));
        let healed = |a| super::workbench::treats(content, content.actions.get(a));
        let brought = !page.recipes.is_empty() && made.all(healed);
        page.recipes_title = self.text.get(if brought {
            "almanac.sources"
        } else {
            "almanac.builds_from"
        });
        let others = from.iter().filter(|gift| makes_it(gift.at).is_none());
        // A shop doesn't show what nothing uses yet.
        let wanted = super::has_use(content, item);
        let others = others.filter(|gift| wanted || !matches!(gift.at, Entry::Shop(_)));
        let sources = others.map(|gift| {
            if gift.cut {
                let cut = self.text.get("almanac.butchering");
                return (gift.at, self.brings(gift.share), cut);
            }
            let (amount, note) = self.brought(gift.at, own, gift);
            (gift.at, amount, note)
        });
        let mut sources = self.section("almanac.sources", sources);
        for row in &mut sources.rows {
            if let Entry::Shop(shop) = row.leads {
                row.locked = self.offer_lock(shop, item);
            }
        }
        self.lock_pure(&mut sources);
        self.sure_odds(item, page);
        page.sells = Some(prices::sells(self.sim, item, self.text, self.fmt));
        let held = super::bundles::many(self.fmt, held(self.sim, item));
        page.have = Some(Fact::new(self.text.get("almanac.you_have"), held));
        let used_by = index.takers(content, item);
        let [into, uses] = self.taken(&used_by, own);
        // What it takes itself: a bow, its arrows.
        let takes = self.takes(own);
        let kinds = content
            .items
            .get(item)
            .tags
            .iter()
            .map(|tag| Entry::Kind(*tag));
        // A tag nobody asks for is the content's own business.
        let kinds = kinds.filter(|kind| index.into.contains_key(kind));
        let kinds = kinds.map(|kind| (kind, String::new(), String::new()));
        let systems = self.systems(item, from, &used_by);
        let [replaces, sure_into] = self.sure_for(item);
        let alike = self.by_material(item);
        let there: BTreeSet<Entry> = alike.rows.iter().map(|row| row.leads).collect();
        let related = index.related(content, item).into_iter().map(Entry::Item);
        let related = related.filter(|e| !there.contains(e));
        // Dishes to discover aren't counted here: nothing asks for them.
        let related = related.filter(|e| !self.of.secret(self.sim, *e));
        // cut: they are the nearest, not all there are.
        let related = related.take(Index::most_related());
        page.sections = vec![
            alike,
            self.material_gives(item),
            replaces,
            sure_into,
            into,
            uses,
            self.asked(own),
            takes,
            sources,
            self.section("almanac.kinds", kinds),
            self.section("almanac.systems", systems),
            self.section(
                "almanac.related",
                related.map(|e| (e, String::new(), String::new())),
            ),
        ];
    }

    /// What each material gives the thing `item` is, its own among them; nothing where
    /// they are all the same.
    fn by_material(&self, item: ItemId) -> Section {
        let content = &self.sim.content;
        let alike = self.of.index.alike(content, item);
        let plain = plain_of(content, &alike);
        let line = |of| gear_facts::material_line(content, (of, plain), self.text, self.fmt);
        let lines = alike.iter().filter_map(|of| Some((*of, line(*of)?)));
        let mut lines: Vec<(ItemId, String)> = lines.collect();
        if lines.iter().all(|(_, line)| *line == lines[0].1) {
            lines.clear();
        }
        let lines = lines.into_iter();
        let lines = lines.map(|(of, line)| (Entry::Item(of), String::new(), line));
        self.section("almanac.metal_bonus", lines)
    }

    /// On the page of a lump: what its metal gives tools, blades, hammers, armor and traps.
    /// Each leads to the first thing of the kind.
    // check-text: not a data name, text keys
    fn material_gives(&self, item: ItemId) -> Section {
        let mut out = self.section("almanac.metal_bonus", []);
        let content = &self.sim.content;
        let def = content.items.get(item);
        let lump = def.tags.iter().any(|tag| content.tags.name(*tag) == "lump");
        let Some(metal) = def.material.filter(|_| lump) else {
            return out;
        };
        let index = &self.of.index;
        let kind = |def: &ItemDef| {
            if let Some(trap) = def.trap {
                return Some(match trap {
                    TrapDef::Takes(_) | TrapDef::Wounds(_) => "almanac.spike_traps",
                    TrapDef::Slows(_) => "almanac.jaw_traps",
                    TrapDef::Misses(_) => "almanac.net_traps",
                });
            }
            let equip = def.equip.as_ref();
            let weapon = equip.and_then(|e| e.weapon.as_ref());
            match (&def.tool, weapon) {
                (Some(_), _) => Some("almanac.tools"),
                (_, Some(weapon)) if weapon.kind == DmgKind::Crush => Some("almanac.hammers"),
                (_, Some(_)) => Some("almanac.blades"),
                _ => equip?.armour.as_ref().map(|_| "almanac.armor"),
            }
        };
        let of_it = content.items.iter().filter(|(of, def)| {
            // The cheaper question first: there are over a thousand items.
            def.material == Some(metal) && index.from.contains_key(of)
        });
        let of_it: Vec<(ItemId, &str)> = of_it.filter_map(|(of, d)| Some((of, kind(d)?))).collect();
        for key in [
            "almanac.tools",
            "almanac.blades",
            "almanac.hammers",
            "almanac.armor",
            "almanac.spike_traps",
            "almanac.jaw_traps",
            "almanac.net_traps",
        ] {
            let Some((of, _)) = of_it.iter().find(|(_, own)| *own == key) else {
                continue;
            };
            let plain = plain_of(content, &index.alike(content, *of));
            let line = gear_facts::material_line(content, (*of, plain), self.text, self.fmt);
            if let Some(note) = line {
                let row = self.row(Entry::Item(*of));
                let name = self.text.get(key);
                out.rows.push(Row { name, note, ..row });
            }
        }
        out
    }

    /// What `item` waits for in `shop`.
    fn offer_lock(&self, shop: ShopId, item: ItemId) -> String {
        use rules::content::kinds::shop::Give;
        let offers = &self.sim.content.shops.get(shop).offers;
        let mut own = offers
            .iter()
            .filter(|offer| matches!(offer.give, Give::Item { item: sold, .. } if sold == item));
        own.next().map_or_default(|o| self.waits(&o.requires))
    }

    /// What of `requires` isn't met yet, in words.
    fn waits(&self, requires: &[Req]) -> String {
        let unmet = self.sim.first_unmet(requires).cloned();
        unmet.map_or_default(|req| refusal_text(self.sim, &Refusal::Locked(req), self.text))
    }

    /// The skills and the game's pages `item` has to do with: those it comes
    /// from, those it is used and worn by, then those of what takes it.
    fn systems(&self, item: ItemId, from: &[Gift], used_by: &[(Entry, Need)]) -> Vec<Line> {
        let content = &*self.sim.content;
        let def = content.items.get(item);
        let mut skills: Vec<SkillId> = Vec::new();
        let mut add = |skill: SkillId| {
            if !skills.contains(&skill) {
                skills.push(skill);
            }
        };
        let of = |entry: Entry| match entry {
            // A dish to discover says nothing of where it is cooked.
            Entry::Recipe(_) if self.of.secret(self.sim, entry) => None,
            Entry::Recipe(a) => Some(content.actions.get(a).skill),
            Entry::Crop(c) => farm::skill_of(content, content.crops.get(c).garden),
            Entry::Skill(skill) => Some(skill),
            _ => None,
        };
        from.iter()
            .filter_map(|gift| of(gift.at))
            .for_each(&mut add);
        def.fights_with().into_iter().for_each(&mut add);
        let trains = def.tool.as_ref().and_then(|tool| tool.skill);
        trains.into_iter().for_each(&mut add);
        def.improve.into_iter().for_each(|(_, skill)| add(skill));
        used_by
            .iter()
            .filter_map(|(_, need)| of(need.at))
            .for_each(&mut add);
        let mut out: Vec<Entry> = skills.iter().map(|s| Entry::Skill(*s)).collect();
        let foes = from
            .iter()
            .any(|gift| matches!(gift.at, Entry::Creature(_)));
        let fights = def.equip.is_some() || foes;
        let page = |layout| index::laid_out(content, layout).map(Entry::System);
        out.extend(fights.then(|| page(PageLayout::Combat)).flatten());
        let animals = from.iter().map(|gift| gift.at);
        let animals = animals.chain(used_by.iter().map(|(_, need)| need.at));
        let pens = animals.into_iter().any(|e| matches!(e, Entry::Animal(_)));
        out.extend(pens.then(|| page(PageLayout::Pens)).flatten());
        out.into_iter()
            .map(|e| (e, String::new(), String::new()))
            .chain(self.rare_line(item))
            .collect()
    }

    /// What is taken at `by`.
    fn takes(&self, by: Entry) -> Section {
        let needs = self.of.index.needs.get(&by).into_iter().flatten();
        let needs = needs.map(|n| (n.at, self.times(n.count), self.role(n.role)));
        self.section("almanac.takes", needs)
    }

    /// What is given at `by`.
    fn gives(&self, by: Entry) -> Section {
        let gives = self.of.index.gives.get(&by).into_iter().flatten();
        // The surest first: a long list is cut short.
        let mut gives: Vec<&Gift> = gives.collect();
        // What a trail ends at is as sure as the trail is long.
        let end = match by {
            Entry::Recipe(a) => self.sim.content.actions.get(a).trail,
            _ => None,
        };
        let chance = |g: &&Gift| match g.share {
            Some(s) if end.is_none_or(|(_, leaves, _)| g.at != Entry::Item(leaves)) => s.chance,
            _ => Chance::ONE,
        };
        gives.sort_by_key(|g| std::cmp::Reverse(chance(g)));
        let gives = gives.into_iter().map(|g| {
            let (amount, note) = self.brought(by, g.at, g);
            (g.at, amount, note)
        });
        let mut gives = self.section("almanac.gives", gives);
        self.lock_pure(&mut gives);
        gives
    }

    /// How `action` is done, on the page of `on` or on its own.
    fn recipe(&self, action: ActionId, on: Option<ItemId>) -> RecipeView {
        let (content, sim, text) = (&self.sim.content, self.sim, self.text);
        let (def, by) = (content.actions.get(action), Entry::Recipe(action));
        let own = self.row(by);
        let page = on.map(|item| item_name(content, item, text));
        // check-text: not a data name, a view's words
        let same = page.is_none_or(|name| name == own.name);
        let mut needs: Vec<Row> = Vec::new();
        let skill = self.row(Entry::Skill(def.skill));
        let amount = self.level(super::needs_level(def));
        needs.push(Row { amount, ..skill });
        for req in &def.requires {
            let (entry, amount) = match req {
                Req::Skill(skill, level) if *skill != def.skill => {
                    (Entry::Skill(*skill), self.level(*level))
                }
                Req::Station(p) if def.station != Some(*p) => (Entry::Project(*p), String::new()),
                Req::Item(item) => (Entry::Item(*item), String::new()),
                _ => continue,
            };
            // What a dish to discover opens is no hint at it.
            if !self.of.secret(sim, entry) {
                let row = self.row(entry);
                needs.push(Row { amount, ..row });
            }
        }
        if let Some(station) = def.station {
            let row = self.row(Entry::Project(station));
            let note = text.get("almanac.station");
            needs.push(Row { note, ..row });
        }
        if let Some(log) = fires::basic(content).filter(|_| fires::asks(content, def)) {
            let row = self.row(Entry::Kind(log));
            let note = self.role(Role::Fuel);
            needs.push(Row { note, ..row });
        }
        let all = self.of.index.needs.get(&by).into_iter().flatten();
        let (made_of, with): (Vec<Need>, Vec<Need>) = all.partition(|n| n.role == Role::Material);
        for need in with {
            let row = self.row(need.at);
            let helps = |t: &rules::content::kinds::action::ToolUse| {
                need.at == Entry::Tool(t.kind) && t.need == ToolNeed::Helps
            };
            let note = if def.tool.as_ref().is_some_and(helps) {
                text.get("almanac.tool_helps")
            } else {
                self.role(need.role)
            };
            needs.push(Row { note, ..row });
        }
        let plan = sim.plan(action, None).ok();
        let mut facts = self.times_of(def, plan.as_ref());
        if let Some(plan) = plan {
            let chance = self.fmt.chance(plan.chance.0);
            facts.push(Fact::new(text.get("almanac.success"), chance));
        }
        let made_of = made_of.iter();
        let made_of = made_of.map(|n| (n.at, self.times(n.count), String::new()));
        let gives = self.gives(by);
        let alone = gives.rows.len() == 1
            && on.is_some_and(|item| {
                gives.rows[0].leads == Entry::Item(item) && gives.rows[0].amount.is_empty()
            });
        RecipeView {
            leads: by,
            // check-text: not a data name, a view's words
            name: if same { String::new() } else { own.name },
            needs,
            facts,
            materials: self.section("almanac.materials", made_of),
            gives: Some(gives)
                .filter(|g| !alone && (!g.rows.is_empty() || !g.undiscovered.is_empty())),
            locked: own.locked,
        }
    }
}

/// Of `alike`, the same thing of several materials, the one of iron, which the others are
/// measured by.
// check-text: not a data name, an id
fn plain_of(content: &Content, alike: &[ItemId]) -> Option<ItemId> {
    let iron = content.materials.names.get("iron");
    let of = |item: &&ItemId| content.items.get(**item).material;
    alike
        .iter()
        .find(|item| of(item).is_some() && of(item) == iron)
        .copied()
}

/// How many of `item` the player has: in the bank or the pantry, single
/// things and those in bundles too.
fn held(sim: &Sim, item: ItemId) -> u64 {
    let bank = &sim.world.bank;
    let stacks = bank.stacks_of(item).map(|(_, stack)| stack.count);
    let singles = bank.instances.of_with(item).map(|(.., count)| count);
    let bundles = bank.bundles.keys().filter(|key| key.item == item);
    let bundles = bundles.map(|key| bank.bundled(*key).1);
    stacks.chain(bundles).chain(singles).sum()
}
