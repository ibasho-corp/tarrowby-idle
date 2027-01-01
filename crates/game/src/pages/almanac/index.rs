//! What the Almanac's pages are made from (ticket 0729): every page there
//! is, what each gives and what each takes, worked out once from the
//! content. `from` and `into` are those two turned round, so whatever leads
//! to a page is led back to from it.

use std::collections::{BTreeMap, BTreeSet};

use rules::allow;
use rules::content::Content;
use rules::content::givers::{self, Giver, Share};
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::item::ItemDef;
use rules::content::kinds::page::PageLayout;
use rules::ids::{
    ActionId, AreaId, CasketId, CharId, CreatureId, CropId, ItemId, PageId, ProjectId, ShopId,
    SkillId, SpeciesId, TagId, ToolKind,
};
use rules::state::ImproveStep;
use rules::units::Pts;
use rules::{farm, fires, improve, in_use};
use serde::{Serialize, Serializer};

use crate::pages::{LATER, needs_level};

/// A page of the Almanac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry {
    /// An item.
    Item(ItemId),
    /// A piece of work.
    Recipe(ActionId),
    /// Any of what has a tag.
    Kind(TagId),
    /// The tools of a kind.
    Tool(ToolKind),
    /// A skill.
    Skill(SkillId),
    /// A page of the game.
    System(PageId),
    /// A station or a project.
    Project(ProjectId),
    /// A crop.
    Crop(CropId),
    /// A kind of animal.
    Animal(SpeciesId),
    /// A creature.
    Creature(CreatureId),
    /// A place where creatures are.
    Area(AreaId),
    /// A shop.
    Shop(ShopId),
    /// A casket or a chest.
    Casket(CasketId),
    /// A characteristic.
    Char(CharId),
    /// The ways to get a Rare thing.
    Rare,
}

impl Serialize for Entry {
    // check-text: not player text, a number
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let (kind, id) = self.parts();
        to.serialize_str(&format!("{kind}:{id}"))
    }
}

#[cfg(feature = "tools")]
impl schemars::JsonSchema for Entry {
    // check-text: not player text, a schema's name
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Entry".into()
    }

    fn json_schema(of: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(of)
    }
}

/// The bits of a hit that say which of a frame's links to the same page it
/// is, the sort of page and its place.
const NTH: u32 = 20;
const SORT: u32 = 16;

impl Entry {
    /// Its `ALMANAC` hit, the `nth` to it in its frame: each lights alone.
    pub fn hit(self, nth: u32) -> u32 {
        let sort = match self {
            Entry::Item(_) => 0,
            Entry::Recipe(_) => 1,
            Entry::Kind(_) => 2,
            Entry::Tool(_) => 3,
            Entry::Skill(_) => 4,
            Entry::System(_) => 5,
            Entry::Project(_) => 6,
            Entry::Crop(_) => 7,
            Entry::Animal(_) => 8,
            Entry::Creature(_) => 9,
            Entry::Area(_) => 10,
            Entry::Shop(_) => 11,
            Entry::Casket(_) => 12,
            Entry::Char(_) => 13_u32,
            Entry::Rare => 14,
        };
        (nth << NTH) | (sort << SORT) | u32::from(self.parts().1)
    }

    /// The page of an `ALMANAC` hit.
    pub fn from_hit(hit: u32) -> Option<Entry> {
        let id = u16::try_from(hit & 0xffff).ok()?;
        Some(match (hit >> SORT) & 0xf {
            0 => Entry::Item(ItemId(id)),
            1 => Entry::Recipe(ActionId(id)),
            2 => Entry::Kind(TagId(id)),
            3 => Entry::Tool(ToolKind(id)),
            4 => Entry::Skill(SkillId(id)),
            5 => Entry::System(PageId(id)),
            6 => Entry::Project(ProjectId(id)),
            7 => Entry::Crop(CropId(id)),
            8 => Entry::Animal(SpeciesId(id)),
            9 => Entry::Creature(CreatureId(id)),
            10 => Entry::Area(AreaId(id)),
            11 => Entry::Shop(ShopId(id)),
            12 => Entry::Casket(CasketId(id)),
            13 => Entry::Char(CharId(id)),
            14 => Entry::Rare,
            _ => return None,
        })
    }
    /// The name of its sort and its place among them.
    // check-text: not player text, ids
    pub const fn parts(self) -> (&'static str, u16) {
        match self {
            Entry::Item(id) => ("item", id.0),
            Entry::Recipe(id) => ("recipe", id.0),
            Entry::Kind(id) => ("kind", id.0),
            Entry::Tool(id) => ("tool", id.0),
            Entry::Skill(id) => ("skill", id.0),
            Entry::System(id) => ("system", id.0),
            Entry::Project(id) => ("project", id.0),
            Entry::Crop(id) => ("crop", id.0),
            Entry::Animal(id) => ("animal", id.0),
            Entry::Creature(id) => ("creature", id.0),
            Entry::Area(id) => ("area", id.0),
            Entry::Shop(id) => ("shop", id.0),
            Entry::Casket(id) => ("casket", id.0),
            Entry::Char(id) => ("char", id.0),
            Entry::Rare => ("rare", 0),
        }
    }
}

/// What a thing is taken for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// What something is made or built of.
    Material,
    /// What upgrading or repair uses up.
    Upgrade,
    /// The tool of some work.
    Tool,
    /// What makes some work better while it is held.
    Ware,
    /// What a hearth burns.
    Fuel,
    /// What the character eats.
    Food,
    /// What an animal eats.
    Feed,
    /// What a bow shoots.
    Arrow,
    /// What a crop grows from.
    Seed,
    /// What a field, a bed or a pen is made of.
    Ground,
    /// What the soil is bettered with.
    Compost,
    /// What some gathering uses up to be faster, and goes on without.
    Speeds,
}

/// Something taken or given at a page: what it is, or by whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    /// The thing, or in a list turned round the page that takes it.
    pub at: Entry,
    /// What for.
    pub role: Role,
    /// How many; 0 where no number is asked.
    pub count: u32,
}

/// Something given at a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gift {
    /// The thing, or in a list turned round the page that gives it.
    pub at: Entry,
    /// How often one success brings some, and how many; none where that is for
    /// the skill to say.
    pub share: Option<Share>,
    /// Whether it is cut from what the giver leaves.
    pub cut: bool,
}

/// What an item is measured against every other by ([`Index::tie`]).
#[derive(Clone, Copy, Debug, Default)]
struct Kin {
    /// What it shares with the same thing of other materials ([`family`]): the first
    /// item of those.
    family: ItemId,
    /// The work that is there to make or get it.
    made: Option<ActionId>,
    /// What it shares with all that is made or got on the same tab: the first item of it.
    tab: Option<ItemId>,
}

/// Everything the Almanac knows of the content.
#[derive(Clone, Debug, Default)]
pub struct Index {
    /// Every page, items first.
    pub entries: Vec<Entry>,
    /// What each page gives.
    pub gives: BTreeMap<Entry, Vec<Gift>>,
    /// What each page takes.
    pub needs: BTreeMap<Entry, Vec<Need>>,
    /// What gives each item.
    pub from: BTreeMap<ItemId, Vec<Gift>>,
    /// What takes each item, kind and kind of tool.
    pub into: BTreeMap<Entry, Vec<Need>>,
    /// The work that builds each project.
    pub builders: BTreeMap<ProjectId, ActionId>,
    /// The dishes to discover and the recipes of each.
    pub dishes: BTreeMap<ItemId, Vec<ActionId>>,
    /// The tools of each kind.
    pub tools: BTreeMap<ToolKind, Vec<ItemId>>,
    /// What opens by a skill, each at its level, the lowest first.
    pub opens: BTreeMap<SkillId, Vec<(Pts, Entry)>>,
    /// The kinds of tool a skill's own work takes, those of the lowest work first.
    pub works_with: BTreeMap<SkillId, Vec<Entry>>,
    /// The work that a thing or a station opens by being had.
    pub asked: BTreeMap<Entry, Vec<ActionId>>,
    /// What raises a skill by being used: kinds of tool, weapons and shields.
    pub trains: BTreeMap<SkillId, Vec<Entry>>,
    /// The work that wins each kind of animal.
    pub tames: BTreeMap<SpeciesId, Vec<ActionId>>,
    /// Each item's [`Kin`], by its number.
    kin: Vec<Kin>,
}

/// The most related items a page names.
const RELATED: usize = 8;

impl Index {
    /// The index of `content`.
    pub fn of(content: &Content) -> Index {
        let mut index = Index::default();
        index.takes(content);
        index.gifts(content);
        index.dishes = dishes(content);
        index.skills(content);
        let mut families: BTreeMap<String, ItemId> = BTreeMap::new();
        let mut tabs: BTreeMap<(SkillId, Option<&str>), ItemId> = BTreeMap::new();
        for (id, def) in content.items.iter() {
            if let Some(tool) = &def.tool {
                index.tools.entry(tool.kind).or_default().push(id);
            }
            // The items come by their number.
            let made = index.first_work(content, id);
            let work = made.map(|a| content.actions.get(a));
            index.kin.push(Kin {
                family: *families.entry(family(content, id)).or_insert(id),
                made,
                tab: work.map(|w| *tabs.entry((w.skill, w.tab.as_deref())).or_insert(id)),
            });
        }
        index.entries = index.every(content);
        index
    }

    /// What each skill opens and what raises it.
    fn skills(&mut self, content: &Content) {
        let mut opens: BTreeMap<SkillId, Vec<(Pts, Entry)>> = BTreeMap::new();
        let mut asks = |skill: SkillId, level: Pts, what: Entry| {
            opens.entry(skill).or_default().push((level, what));
        };
        for (id, def) in content.actions.iter().filter(|(_, d)| Index::is_work(d)) {
            let by = Entry::Recipe(id);
            asks(def.skill, needs_level(def), by);
            for req in &def.requires {
                let had = match req {
                    Req::Skill(skill, level) if *skill != def.skill => {
                        asks(*skill, *level, by);
                        continue;
                    }
                    Req::Item(item) => Entry::Item(*item),
                    Req::Station(p) if def.station != Some(*p) => Entry::Project(*p),
                    _ => continue,
                };
                self.asked.entry(had).or_default().push(id);
            }
            if let Some(species) = def.herd.as_ref().and_then(|herd| herd.tames) {
                self.tames.entry(species).or_default().push(id);
            }
        }
        for (id, crop) in content.crops.iter() {
            if let Some(skill) = farm::skill_of(content, crop.garden) {
                asks(skill, crop.level, Entry::Crop(id));
            }
        }
        for (id, _) in content.species.iter().filter(|(_, s)| s.sold) {
            let level = content.species.get(id).level;
            asks(content.tuning.ranch.skill, level, Entry::Animal(id));
        }
        for (id, area) in content.areas.iter() {
            for req in &area.requires {
                if let Req::Skill(skill, level) = req {
                    asks(*skill, *level, Entry::Area(id));
                }
            }
            if let Some(fighting) = content.tuning.combat.fighting {
                for &(beast, level) in &area.beasts {
                    asks(fighting, level, Entry::Creature(beast));
                }
            }
        }
        for (id, casket) in content.caskets.iter() {
            if let Some((skill, level)) = casket.from {
                asks(skill, level, Entry::Casket(id));
            }
        }
        for own in opens.values_mut() {
            own.sort();
        }
        for (skill, own) in &opens {
            let mut tools: Vec<Entry> = Vec::new();
            for (_, what) in own {
                if !matches!(what, Entry::Recipe(a) if content.actions.get(*a).skill == *skill) {
                    continue;
                }
                for need in self.needs.get(what).into_iter().flatten() {
                    if matches!(need.at, Entry::Tool(_)) && !tools.contains(&need.at) {
                        tools.push(need.at);
                    }
                }
            }
            self.works_with.insert(*skill, tools);
        }
        self.opens = opens;
        for (id, def) in content.items.iter() {
            let tool = def.tool.as_ref();
            let tool = tool.and_then(|t| Some((t.skill?, Entry::Tool(t.kind))));
            let arms = def.fights_with().map(|skill| (skill, Entry::Item(id)));
            for (skill, what) in tool.into_iter().chain(arms) {
                let own = self.trains.entry(skill).or_default();
                if !own.contains(&what) {
                    own.push(what);
                }
            }
        }
    }

    /// Whether `action` is work the player can be told of: one of a system
    /// that has landed.
    pub fn is_work(def: &ActionDef) -> bool {
        // Upgrading a station is told of on the station's page.
        !LATER.contains(&def.kind) && def.upgrades.is_none()
    }

    fn need(&mut self, by: Entry, what: Entry, role: Role, count: u32) {
        let own = self.needs.entry(by).or_default();
        // A project asks for one thing in several of its parts.
        if let Some(there) = own.iter_mut().find(|n| n.at == what && n.role == role) {
            there.count += count;
            return;
        }
        let at = what;
        own.push(Need { at, role, count });
    }

    fn inputs(&mut self, by: Entry, inputs: &[Input], (role, times): (Role, u32)) {
        for input in inputs {
            let (what, count) = match input {
                Input::Item { item, count, .. } => (Entry::Item(*item), *count),
                Input::Tag { tag, count, .. } => (Entry::Kind(*tag), *count),
            };
            self.need(by, what, role, count * times);
        }
    }

    /// Whatever takes something.
    fn takes(&mut self, content: &Content) {
        for (id, def) in content.actions.iter().filter(|(_, d)| Index::is_work(d)) {
            let by = Entry::Recipe(id);
            let role = if def.without.is_some() {
                Role::Speeds
            } else {
                Role::Material
            };
            self.inputs(by, &def.inputs, (role, 1));
            if let Some(project) = def.project {
                self.builders.entry(project).or_insert(id);
                for part in &content.projects.get(project).parts {
                    self.inputs(by, &part.inputs, (Role::Material, part.pieces));
                }
            }
            if let Some(ware) = def.ware {
                self.need(by, Entry::Item(ware), Role::Ware, 0);
            }
            if def.kind == ActionKind::Improve {
                for tag in improve::every_material(content, id) {
                    self.need(by, Entry::Kind(tag), Role::Upgrade, 0);
                }
                for kind in upgrade_tools(content, def) {
                    self.need(by, Entry::Tool(kind), Role::Tool, 0);
                }
            }
            for kind in content.tool_kinds.ids() {
                if in_use::works_with(content, id, kind) {
                    self.need(by, Entry::Tool(kind), Role::Tool, 0);
                }
            }
        }
        for (_, def) in content.actions.iter() {
            let Some((project, profile)) = def.upgrades else {
                continue;
            };
            let by = Entry::Project(project);
            for step in &content.improve.get(profile).steps {
                if let ImproveStep::Tool(kind) = step.uses {
                    self.need(by, Entry::Tool(kind), Role::Upgrade, 0);
                }
            }
            for input in &def.inputs {
                if let Input::Item { item, .. } = *input {
                    self.need(by, Entry::Item(item), Role::Upgrade, 0);
                }
            }
        }
        for (id, crop) in content.crops.iter() {
            let by = Entry::Crop(id);
            self.need(by, Entry::Item(crop.plant), Role::Seed, crop.seed);
            if let Some(kind) = crop.tool {
                self.need(by, Entry::Tool(kind), Role::Tool, 0);
            }
        }
        for garden in [false, true] {
            let Some(skill) = farm::skill_of(content, garden) else {
                continue;
            };
            let by = Entry::Skill(skill);
            for more in &content.tuning.farm.ground(garden).more {
                self.inputs(by, &more.inputs, (Role::Ground, 0));
            }
            if let Some((tag, _)) = content.tuning.farm.compost {
                self.need(by, Entry::Kind(tag), Role::Compost, 0);
            }
        }
        self.at_home(content);
    }

    /// What is taken at home and by who fights: fuel, feed, food and arrows.
    fn at_home(&mut self, content: &Content) {
        let burns = |id: &ItemId| fires::fuel(content, *id).is_some();
        let fuels: Vec<ItemId> = content.items.names.ids().filter(burns).collect();
        for (id, project) in content.projects.iter() {
            let hearth = |s: &rules::content::kinds::project::StationDef| s.heat.0 > 0;
            if project.station.as_ref().is_some_and(hearth) {
                for &fuel in &fuels {
                    self.need(Entry::Project(id), Entry::Item(fuel), Role::Fuel, 0);
                }
                if let Some(log) = fires::basic(content).filter(|_| fires::needs(content, id)) {
                    self.need(Entry::Project(id), Entry::Kind(log), Role::Fuel, 0);
                }
            }
        }
        if let Some(hay) = allow::hay(content) {
            for (id, _) in content.species.iter().filter(|(_, s)| s.eats > 0) {
                // An appetite is no number of anything.
                self.need(Entry::Animal(id), Entry::Kind(hay), Role::Feed, 0);
            }
        }
        if let Some(arrow) = allow::arrow(content) {
            let draws = |d: &rules::content::kinds::item::ItemDef| {
                d.shoots.as_ref().is_some_and(|s| s.draw.is_some())
            };
            for (id, _) in content.items.iter().filter(|(_, d)| draws(d)) {
                self.need(Entry::Item(id), Entry::Kind(arrow), Role::Arrow, 0);
            }
        }
        if let Some((planks, nails, shafts)) = content.tuning.ranch.built_of
            && let Some(page) = laid_out(content, PageLayout::Pens)
        {
            let by = Entry::System(page);
            let all = [Entry::Kind(planks), Entry::Item(nails), Entry::Kind(shafts)];
            for what in all {
                self.need(by, what, Role::Ground, 0);
            }
        }
        if let Some(page) = laid_out(content, PageLayout::Character) {
            for (id, _) in content.items.iter().filter(|(_, d)| d.food.is_some()) {
                self.need(Entry::System(page), Entry::Item(id), Role::Food, 0);
            }
        }
        for (by, needs) in &self.needs {
            for need in needs {
                let own = self.into.entry(need.at).or_default();
                own.push(Need { at: *by, ..*need });
            }
        }
    }

    /// Whatever gives something: what the game's pages go by
    /// ([`Content::givers`]), and what the animals and the grove bring.
    fn gifts(&mut self, content: &Content) {
        let mut out: BTreeMap<ItemId, Vec<Gift>> = BTreeMap::new();
        let mut add = |item: ItemId, at: Entry, share: Option<Share>, cut: bool| {
            let own = out.entry(item).or_default();
            // A shop may have two offers of it.
            if !own.iter().any(|g| g.at == at && g.cut == cut) {
                own.push(Gift { at, share, cut });
            }
        };
        for (&item, all) in &content.givers {
            for gives in all {
                let at = match gives.by {
                    // A creature leaves the same wherever it is: below.
                    Giver::Foe(..) | Giver::Beast(..) => continue,
                    Giver::Work { action, .. } | Giver::Tree(action) => Entry::Recipe(action),
                    Giver::Crop(crop) => Entry::Crop(crop),
                    Giver::Offer(shop, _) => Entry::Shop(shop),
                    Giver::Casket(casket) => Entry::Casket(casket),
                };
                let work = |a| Index::is_work(content.actions.get(a));
                if !matches!(at, Entry::Recipe(a) if !work(a)) {
                    add(item, at, Some(gives.share), false);
                }
            }
        }
        let cut = givers::butchered(content);
        for (foe, _) in content.creatures.iter() {
            if home_of(content, foe).is_none() {
                continue;
            }
            let givers::Left { drops, cuts } = givers::left(content, foe, &cut);
            for (all, cut) in [(drops, false), (cuts, true)] {
                for (item, share) in all {
                    add(item, Entry::Creature(foe), Some(share), cut);
                }
            }
        }
        for (id, def) in content.actions.iter().filter(|(_, d)| Index::is_work(d)) {
            if let Some(store) = def.herd.as_ref().and_then(|herd| herd.store) {
                add(store, Entry::Recipe(id), None, false);
            }
            if let Some(tree) = &def.tree {
                add(tree.log, Entry::Recipe(id), None, false);
            }
        }
        for (id, species) in content.species.iter() {
            for product in &species.gives {
                add(product.item, Entry::Animal(id), Some(Share::ONE), false);
            }
        }
        for (&item, all) in &out {
            for gift in all {
                let own = self.gives.entry(gift.at).or_default();
                let at = Entry::Item(item);
                own.push(Gift { at, ..*gift });
            }
        }
        self.from = out;
    }

    /// Every page there is: each item, and whatever else has something on it.
    fn every(&self, content: &Content) -> Vec<Entry> {
        let mut out: BTreeSet<Entry> = BTreeSet::new();
        out.extend(content.items.names.ids().map(Entry::Item));
        out.extend(self.needs.keys().chain(self.gives.keys()));
        out.extend(self.into.keys());
        let work = content.actions.iter().filter(|(_, d)| Index::is_work(d));
        out.extend(work.map(|(id, _)| Entry::Recipe(id)));
        out.extend(content.skills.names.ids().map(Entry::Skill));
        let pages = content.pages.names.ids();
        out.extend(pages.filter(|p| apart(content, *p)).map(Entry::System));
        out.extend(content.projects.names.ids().map(Entry::Project));
        out.extend(content.tool_kinds.ids().map(Entry::Tool));
        out.extend(content.areas.names.ids().map(Entry::Area));
        out.extend(content.crops.names.ids().map(Entry::Crop));
        out.extend(content.species.names.ids().map(Entry::Animal));
        out.extend(content.chars.names.ids().map(Entry::Char));
        out.extend(content.shops.names.ids().map(Entry::Shop));
        out.extend(content.caskets.names.ids().map(Entry::Casket));
        out.insert(Entry::Rare);
        for area in content.areas.names.ids() {
            let foes = lives_in(content, area).into_iter();
            out.extend(foes.map(|(foe, _)| Entry::Creature(foe)));
            let camp = content.areas.get(area).camp.as_ref();
            out.extend(camp.iter().flat_map(|c| c.chests).map(Entry::Casket));
        }
        out.into_iter().collect()
    }

    /// Whatever takes `item`: by itself, by its kinds, or as a tool.
    pub fn takers(&self, content: &Content, item: ItemId) -> Vec<(Entry, Need)> {
        let def = content.items.get(item);
        let tool = def.tool.as_ref().map(|t| Entry::Tool(t.kind));
        let kinds = def.tags.iter().map(|tag| Entry::Kind(*tag));
        let as_what = std::iter::once(Entry::Item(item)).chain(kinds).chain(tool);
        let mut out = Vec::new();
        for what in as_what {
            let own = self.into.get(&what).into_iter().flatten();
            out.extend(own.map(|need| (what, *need)));
        }
        out
    }

    /// The items that go with `item`, those of one [`Tie`] after those of the one before,
    /// and among them the nearest in level first.
    pub fn related(&self, content: &Content, item: ItemId) -> Vec<ItemId> {
        let own = self.made_by(content, item);
        let level = |def: Option<&ActionDef>| def.map_or(0, |def| i64::from(needs_level(def).0));
        let near = |other| (level(self.made_by(content, other)) - level(own)).abs();
        // Most are of another tab, and only a piece of armor goes with one of those.
        let kin = self.kin_of(item);
        let worn = |def: &ItemDef| def.equip.as_ref().is_some_and(|e| e.armour.is_some());
        let set = worn(content.items.get(item));
        let close = |other, def| {
            let of = self.kin_of(other);
            of.family == kin.family || (of.tab.is_some() && of.tab == kin.tab) || (set && worn(def))
        };
        let mut out: Vec<(Tie, i64, ItemId)> = content
            .items
            .iter()
            .filter(|&(other, def)| other != item && close(other, def))
            .filter_map(|(other, _)| Some((self.tie(content, item, other)?, near(other), other)))
            .collect();
        out.sort_unstable();
        out.into_iter().map(|(.., other)| other).collect()
    }

    /// `item` first, then the same thing of other materials, by the level each opens at;
    /// what nothing gives any more is left out.
    pub fn alike(&self, content: &Content, item: ItemId) -> Vec<ItemId> {
        let made_of = |item: ItemId| content.items.get(item).material.is_some();
        if !made_of(item) {
            return Vec::new();
        }
        let own = self.kin_of(item).family;
        let all = content.items.iter().map(|(other, _)| other);
        let all = all.filter(|other| self.kin_of(*other).family == own && made_of(*other));
        let mut all: Vec<ItemId> = all
            .filter(|other| *other == item || self.from.contains_key(other))
            .collect();
        let level = |of| self.made_by(content, of).map(needs_level);
        all.sort_by_key(|other| (*other != item, level(*other), *other));
        all
    }

    /// Why `other` is named on the page of `item`, if it is.
    pub fn tie(&self, content: &Content, item: ItemId, other: ItemId) -> Option<Tie> {
        let [a, b] = [item, other].map(|i| content.items.get(i));
        let [a_set, b_set] =
            [a, b].map(|def| Some(def.equip.as_ref()?.armour.as_ref()?.set.as_ref()));
        let same_material = a.material == b.material;
        if a_set == b_set && matches!(a_set, Some(Some(_))) && same_material {
            return Some(Tie::Set);
        }
        if self.kin_of(item).family == self.kin_of(other).family {
            return Some(Tie::Family);
        }
        let [a_by, b_by] = [item, other].map(|i| self.made_by(content, i));
        let (a_by, b_by) = (a_by?, b_by?);
        if (a_by.skill, &a_by.tab, a_by.kind) != (b_by.skill, &b_by.tab, b_by.kind) {
            return None;
        }
        // A tool goes with tools and a thing worn with things worn.
        let sort = |def: &ItemDef| (def.tool.is_some(), def.equip.is_some(), def.home.is_some());
        if sort(a) != sort(b) {
            return None;
        }
        let of = |def: &ActionDef| match def.inputs.first()? {
            Input::Item { item, .. } => Some(Entry::Item(*item)),
            Input::Tag { tag, .. } => Some(Entry::Kind(*tag)),
        };
        let same_input = of(a_by).is_some() && of(a_by) == of(b_by);
        // Leather and cloth armor is of no named set.
        if same_input && a_set == Some(None) && b_set == Some(None) {
            return Some(Tie::Set);
        }
        if a.material.is_some() && same_material {
            return Some(Tie::Material);
        }
        if same_input {
            return Some(Tie::Input);
        }
        let needs = |by: &ActionDef| !by.inputs.is_empty() && by.without.is_none();
        let gathered = !needs(a_by) && !needs(b_by);
        gathered.then_some(Tie::Gathered)
    }

    /// The [`Kin`] of `item`.
    fn kin_of(&self, item: ItemId) -> Kin {
        self.kin[usize::from(item.0)]
    }

    /// The work that is there to make or get `item`.
    fn made_by<'a>(&self, content: &'a Content, item: ItemId) -> Option<&'a ActionDef> {
        Some(content.actions.get(self.kin_of(item).made?))
    }

    /// The same, looked for.
    fn first_work(&self, content: &Content, item: ItemId) -> Option<ActionId> {
        let from = self.from.get(&item).into_iter().flatten();
        let mut makes = from.filter_map(|gift| match gift.at {
            Entry::Recipe(a) => Some(a),
            _ => None,
        });
        makes.find(|a| {
            let first = content.actions.get(*a).outputs.first();
            first.is_some_and(|o| o.item == item)
        })
    }

    /// The most of [`Index::related`] a page names.
    pub const fn most_related() -> usize {
        RELATED
    }
}

/// Why an item is named on another's page, the closest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tie {
    /// A piece of the same armor.
    Set,
    /// The same thing of another material.
    Family,
    /// Of the same material, from the same tab.
    Material,
    /// Made mostly of the same thing, on the same tab.
    Input,
    /// Got out of nothing, on the same tab.
    Gathered,
}

/// How a creature lives in a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lives {
    /// It comes one time of so many: its weight, and that of all.
    Often(u32, u64),
    /// It is a great beast, from a level of Fighting.
    Beast(Pts),
    /// It defends the camp.
    Camp,
}

/// The creatures of `area`, its great beasts and its camp's last.
pub fn lives_in(content: &Content, area: AreaId) -> Vec<(CreatureId, Lives)> {
    let area = content.areas.get(area);
    let all = area.foes.iter().map(|(_, weight)| u64::from(*weight)).sum();
    let foes = area.foes.iter().filter(|(_, weight)| *weight > 0);
    let foes = foes.map(|&(foe, weight)| (foe, Lives::Often(weight, all)));
    let beasts = area.beasts.iter();
    let beasts = beasts.map(|&(foe, level)| (foe, Lives::Beast(level)));
    let camp = area.camp.iter().flat_map(|camp| {
        let foes = camp.foes.iter().map(|(foe, _)| *foe);
        foes.chain([camp.chief]).map(|foe| (foe, Lives::Camp))
    });
    foes.chain(beasts).chain(camp).collect()
}

/// The places `foe` lives in.
pub fn homes(content: &Content, foe: CreatureId) -> Vec<(AreaId, Lives)> {
    let areas = content.areas.names.ids();
    let own = areas.filter_map(|area| {
        let all = lives_in(content, area);
        let own = all.into_iter().find(|(c, _)| *c == foe);
        own.map(|(_, lives)| (area, lives))
    });
    own.collect()
}

/// The first place `foe` lives in.
pub fn home_of(content: &Content, foe: CreatureId) -> Option<AreaId> {
    homes(content, foe).first().map(|(area, _)| *area)
}

/// Whether the game's page `id` is one of its own in the Almanac: one that is
/// a skill's by name is told by the skill's page.
pub fn apart(content: &Content, id: PageId) -> bool {
    let page = content.pages.get(id);
    let skill = content.skills.find(&page.id);
    !skill.is_some_and(|(skill, _)| page.hosts.contains(&skill))
}

/// The first page laid out as `layout`, by itself or on one of its tabs.
pub fn laid_out(content: &Content, layout: PageLayout) -> Option<PageId> {
    let mut pages = content.pages.iter();
    let own = pages.find(|(_, page)| {
        page.layout == layout || page.tabs.iter().any(|tab| tab.layout == Some(layout))
    });
    own.map(|(id, _)| id)
}

/// The kinds of tool the steps of the upgrade `def` ask for.
fn upgrade_tools(content: &Content, def: &ActionDef) -> BTreeSet<ToolKind> {
    let items = content.items.names.ids();
    let profiles = items.filter_map(|item| improve::profile(content, def, item));
    let steps = profiles.flat_map(|profile| &profile.steps);
    let tools = steps.filter_map(|step| match step.uses {
        ImproveStep::Tool(kind) => Some(kind),
        ImproveStep::Material(_) | ImproveStep::Inputs => None,
    });
    tools.collect()
}

/// The dishes to discover, each with its recipes: what only such recipes are
/// for.
fn dishes(content: &Content) -> BTreeMap<ItemId, Vec<ActionId>> {
    let mut out: BTreeMap<ItemId, Vec<ActionId>> = BTreeMap::new();
    for &id in &content.kitchen.hidden {
        if let Some(first) = content.actions.get(id).outputs.first() {
            out.entry(first.item).or_default().push(id);
        }
    }
    for (_, def) in content.actions.iter().filter(|(_, d)| !d.hidden) {
        if let Some(first) = def.outputs.first() {
            out.remove(&first.item);
        }
    }
    out
}

/// What the same thing of another material shares with `item`: its id without
/// its material's.
// check-text: not player text, ids
fn family(content: &Content, item: ItemId) -> String {
    let def = content.items.get(item);
    let Some(material) = def.material else {
        return def.id.clone();
    };
    let own = content.materials.names.name(material);
    let parts: Vec<&str> = def.id.split('_').collect();
    let of: Vec<&str> = own.split('_').collect();
    let at = parts.windows(of.len()).position(|w| w == of);
    match at {
        Some(at) => [&parts[..at], &parts[at + of.len()..]].concat().join("_"),
        None => def.id.clone(),
    }
}
