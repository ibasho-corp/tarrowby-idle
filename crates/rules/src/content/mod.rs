//! The built content (`docs/architecture.md` §6, §11): every `.ron` under
//! `files/content/` parsed, merged, expanded, resolved to dense ids and
//! validated, then never changed. Declared by ticket 0201; ticket 0203
//! builds it.
//!
//! [`Content::build`] reads the files in four passes: the materials (which
//! templates fill from), each file with its template rows expanded and
//! parsed (`load`), every row resolved to dense ids by its kind's
//! `resolve` (`kinds`), and the checks across kinds (`validate`). It
//! collects every problem of every file, each with its file and line.

pub mod cx;
pub mod expand;
pub mod fixtures;
pub mod givers;
pub mod kinds;
pub mod load;
pub mod opens;
pub mod pack;
pub mod pantry;
pub mod scan;
pub mod taken;
pub mod validate;

use std::collections::{BTreeMap, BTreeSet};

use shuyi_assets::fnv::Hasher;

use crate::ids::{
    ActionId, AreaId, BuffId, CasketId, CharId, CreatureId, CropId, EnchantId, GroupId, ImproveId,
    ItemId, LootId, MaterialId, Names, PageId, PrefixId, ProjectId, RecipeId, RoadId, ShopId,
    SkillId, SlotId, SpeciesId, Table, TagId, ToolKind, TrackId, TraitId,
};
use crate::state::singles::Uses;
use crate::units::Worth;
use cx::{Cx, Origin, Row};
use kinds::tuning::RawTuning;
pub use kinds::tuning::Tuning;
use kinds::{
    action::ActionDef, animal::SpeciesDef, animal::TraitDef, area::AreaDef, casket::CasketDef,
    char::CharDef, creature::CreatureDef, creature::PrefixDef, crop::CropDef, improve::ImproveDef,
    item::EnchantDef, item::ItemDef, loot::LootDef, material::MaterialDef, page::GroupDef,
    page::PageDef, pet::PetDef, project::ProjectDef, recipe::RecipeDef, road::RoadDef,
    shop::ShopDef, skill::SkillDef, track::TrackDef,
};
pub use pack::{Pack, RenameKind};
/// A problem in a content file, with its file and line.
pub use shuyi_assets::ContentError;

use crate::buffs::BuffDef;

/// One content file handed to the rules: its path and its text (the rules
/// read no files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentFile<'a> {
    /// The path problems name (`files/content/tree/skills.ron`).
    pub path: &'a str,
    /// The file's text.
    pub text: &'a str,
}

/// What a build checks beyond the files themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildOptions {
    /// Words no id or text may hold: the game's title, which the game
    /// passes in (the rules never name it), and what its tests add.
    pub forbidden: Vec<String>,
    /// A build with the private content: what only warns on the public
    /// stand-ins (unreachable items, skills with no action) is an error.
    pub strict: bool,
    /// The build phase: a `Main` skill of this phase or before needs an
    /// action.
    pub phase: u8,
}

/// Renamed ids, by kind: old id to new.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Renames {
    /// The renames of each kind.
    pub by_kind: BTreeMap<RenameKind, BTreeMap<String, String>>,
}

impl Renames {
    /// The id now of `kind`'s old id `from`, if it was renamed.
    #[must_use]
    pub fn get(&self, kind: RenameKind, from: &str) -> Option<&str> {
        self.by_kind.get(&kind)?.get(from).map(String::as_str)
    }
}

/// The built content: immutable once built, shared as `Arc<Content>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    /// Characteristics.
    pub chars: Table<CharId, CharDef>,
    /// Sidebar groups.
    pub groups: Table<GroupId, GroupDef>,
    /// Sidebar pages.
    pub pages: Table<PageId, PageDef>,
    /// Skills.
    pub skills: Table<SkillId, SkillDef>,
    /// Materials.
    pub materials: Table<MaterialId, MaterialDef>,
    /// Item tags.
    pub tags: Names<TagId>,
    /// Tool kinds.
    pub tool_kinds: Names<ToolKind>,
    /// Equipment slots.
    pub slots: Names<SlotId>,
    /// Items.
    pub items: Table<ItemId, ItemDef>,
    /// Actions.
    pub actions: Table<ActionId, ActionDef>,
    /// Improve profiles.
    pub improve: Table<ImproveId, ImproveDef>,
    /// Loot tables.
    pub loot: Table<LootId, LootDef>,
    /// Creatures.
    pub creatures: Table<CreatureId, CreatureDef>,
    /// Combat areas.
    pub areas: Table<AreaId, AreaDef>,
    /// Creature prefixes.
    pub prefixes: Table<PrefixId, PrefixDef>,
    /// Shops.
    pub shops: Table<ShopId, ShopDef>,
    /// The lessons one of them teaches.
    pub lessons: Option<kinds::shop::LessonsDef>,
    /// Projects and stations.
    pub projects: Table<ProjectId, ProjectDef>,
    /// Roads.
    pub roads: Table<RoadId, RoadDef>,
    /// Pets, by the skill each comes from.
    pub pets: BTreeMap<SkillId, PetDef>,
    /// The pets of skills that are no more, by their place ([`PetId`]).
    pub old_pets: Vec<kinds::pet::OldPet>,
    /// Tracks.
    pub tracks: Table<TrackId, TrackDef>,
    /// Treasure caskets.
    pub caskets: Table<CasketId, CasketDef>,
    /// Crops.
    pub crops: Table<CropId, CropDef>,
    /// Animal species.
    pub species: Table<SpeciesId, SpeciesDef>,
    /// Traits of animals.
    pub traits: Table<TraitId, TraitDef>,
    /// Cooking recipes (their ticket fills them).
    pub recipes: Table<RecipeId, RecipeDef>,
    /// Enchants (their ticket fills them).
    pub enchants: Table<EnchantId, EnchantDef>,
    /// Buffs (their ticket fills them).
    pub buffs: Table<BuffId, BuffDef>,
    /// Every system's numbers.
    pub tuning: Tuning,
    /// Renamed ids, so old saves still load.
    pub renames: Renames,
    /// What each item cut from the game sold for, by its old id.
    pub gone: BTreeMap<String, GoneItem>,
    /// Content display text, English, templates filled.
    pub text: BTreeMap<String, String>,
    /// Each skill's actions.
    pub actions_of_skill: BTreeMap<SkillId, Vec<ActionId>>,
    /// What stands for each skill's work with each kind of tool, by how the
    /// metals help there.
    pub tool_work: crate::gear::Samples,
    /// What of the single things is picked for each use.
    pub uses: Uses,
    /// The items some work is better with (`ActionDef::ware`).
    pub wares: BTreeSet<ItemId>,
    /// The items that are only for selling ([`taken`]).
    pub only_sold: BTreeSet<ItemId>,
    /// The actions that cut a corpse up.
    pub cuts: Vec<ActionId>,
    /// Each tag's items.
    pub items_with_tag: BTreeMap<TagId, Vec<ItemId>>,
    /// What gives each item ([`givers`]).
    pub givers: givers::Givers,
    /// The road each action lays, and which of its grades.
    roads_of: BTreeMap<ActionId, (RoadId, usize)>,
    /// Each skill's children in the tree.
    pub children: BTreeMap<SkillId, Vec<SkillId>>,
    /// Whether the pantry keeps each item, by its id's place
    /// ([`Content::in_pantry`]).
    pantry: Vec<bool>,
    /// The recipes to find.
    pub kitchen: crate::kitchen::Book,
    /// A mix of every file's path and text.
    pub fingerprint: u64,
    /// What only warns on a build of the public stand-ins.
    pub warnings: Vec<ContentError>,
}

/// What sets the price of an item cut from the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoneItem {
    /// What one was worth.
    pub value: Worth,
    /// Whether each was a thing of its own, not one of a stack.
    pub single: bool,
    /// Its own number of times a Rare one sold for, if it had one.
    pub rare_sells: Option<u32>,
}

/// Builds each row of `rows` with `resolve` into a table.
fn table<I, R, T>(
    rows: &[Row<R>],
    cx: &mut Cx,
    resolve: fn(&R, &Origin, &mut Cx) -> T,
) -> Table<I, T>
where
    I: Copy + From<u16> + Into<u16>,
    R: load::HasId,
{
    Table::new(
        rows.iter()
            .map(|r| (r.raw.id().to_owned(), resolve(&r.raw, &r.at, cx)))
            .collect::<Vec<_>>(),
    )
}

/// A mix of every file's path and text, in order.
fn fingerprint(files: &[ContentFile<'_>]) -> u64 {
    let mut h = Hasher::new();
    for f in files {
        h.sized(f.path.as_bytes());
        h.sized(f.text.as_bytes());
    }
    h.finish()
}

impl Content {
    /// Parses, expands templates, resolves every reference to dense ids and
    /// validates `files`, in the order given (the game's are sorted by
    /// path), with no options: see [`Content::build_with`].
    pub fn build(files: &[ContentFile<'_>]) -> Result<Content, Vec<ContentError>> {
        Content::build_with(files, &BuildOptions::default())
    }

    /// As [`Content::build`], with `options`. Collects every problem (never
    /// only the first), each with its file and line; warnings are kept in
    /// [`Content::warnings`].
    pub fn build_with(
        files: &[ContentFile<'_>],
        options: &BuildOptions,
    ) -> Result<Content, Vec<ContentError>> {
        let mut cx = Cx::default();
        let mats = load::materials(files);
        let mut raws = load::Raws::default();
        let (templates, texts) = load::read(files, &mats, &mut raws, &mut cx);
        raws.finish(&mut cx);
        cx.names = raws.names();
        let (text, text_at) = load::text(texts, &templates, &mats, &mut cx);
        let mut content = Content {
            chars: table(&raws.chars, &mut cx, kinds::char::resolve),
            groups: table(&raws.groups, &mut cx, kinds::page::resolve_group),
            pages: table(&raws.pages, &mut cx, kinds::page::resolve),
            skills: table(&raws.skills, &mut cx, kinds::skill::resolve),
            materials: table(&raws.materials, &mut cx, kinds::material::resolve),
            tags: cx.names.tags.clone(),
            tool_kinds: cx.names.tool_kinds.clone(),
            slots: cx.names.slots.clone(),
            items: table(&raws.items, &mut cx, kinds::item::resolve),
            actions: table(&raws.actions, &mut cx, kinds::action::resolve),
            improve: table(&raws.improve, &mut cx, kinds::improve::resolve),
            loot: table(&raws.loot, &mut cx, kinds::loot::resolve),
            creatures: table(&raws.creatures, &mut cx, kinds::creature::resolve),
            areas: table(&raws.areas, &mut cx, kinds::area::resolve),
            prefixes: table(&raws.prefixes, &mut cx, kinds::creature::resolve_prefix),
            shops: table(&raws.shops, &mut cx, kinds::shop::resolve),
            projects: table(&raws.projects, &mut cx, kinds::project::resolve),
            roads: table(&raws.roads, &mut cx, kinds::road::resolve),
            tracks: table(&raws.tracks, &mut cx, |r, _, _| TrackDef {
                id: r.id.clone(),
            }),
            crops: table(&raws.crops, &mut cx, kinds::crop::resolve),
            species: table(&raws.species, &mut cx, kinds::animal::resolve),
            traits: table(&raws.traits, &mut cx, kinds::animal::resolve_trait),
            caskets: table(&raws.caskets, &mut cx, kinds::casket::resolve),
            text,
            fingerprint: fingerprint(files),
            ..Content::default()
        };
        content.tuning = tuning(&raws.tuning, &mut cx);
        families(&raws.crops, &content.tuning, &mut cx);
        content.pets = kinds::pet::resolve_all(&raws.pets, &content, &mut cx);
        content.renames = renames(&raws.renames, &mut cx);
        content.old_pets = kinds::pet::resolve_old(&raws.pets, &content, &mut cx);
        content.gone = gone(&raws.gone, &content.text, &mut cx);
        crate::improve::open_with_builds(&mut content);
        content.index();
        crate::shop::packs(&mut content);
        crate::lessons::offers(&mut content);
        validate::all(&content, &raws, &text_at, options, &mut cx);
        if cx.errors.is_empty() {
            content.warnings = cx.warnings;
            Ok(content)
        } else {
            cx.errors
                .sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
            Err(cx.errors)
        }
    }

    /// Builds the derived indexes from the rows.
    pub fn index(&mut self) {
        self.actions_of_skill.clear();
        self.items_with_tag.clear();
        self.children.clear();
        self.roads_of.clear();
        for (id, road) in self.roads.iter() {
            for (n, grade) in road.grades.iter().enumerate() {
                self.roads_of.entry(grade.lay).or_insert((id, n));
            }
        }
        for (id, action) in self.actions.iter() {
            self.actions_of_skill
                .entry(action.skill)
                .or_default()
                .push(id);
        }
        for (id, item) in self.items.iter() {
            for tag in &item.tags {
                self.items_with_tag.entry(*tag).or_default().push(id);
            }
        }
        for (id, skill) in self.skills.iter() {
            if let Some(parent) = skill.parent {
                self.children.entry(parent).or_default().push(id);
            }
        }
        self.only_sold = taken::only_sold(self);
        self.givers = givers::of(self);
        self.pantry = pantry::of(self);
        self.kitchen = crate::kitchen::Book::of(self);
        let wares = self.actions.iter().filter_map(|(_, def)| def.ware);
        self.wares = wares.collect();
        let cuts = self.actions.iter();
        let cuts = cuts.filter(|(_, def)| def.kind == kinds::action::ActionKind::Butcher);
        self.cuts = cuts.map(|(id, _)| id).collect();
        self.uses = Uses::of(self);
        self.tool_work = crate::gear::samples(self);
    }

    /// The road `action` lays, and which of its grades.
    #[must_use]
    pub fn road_of(&self, action: ActionId) -> Option<(RoadId, usize)> {
        self.roads_of.get(&action).copied()
    }

    /// Whether the pantry keeps `item`, which then takes no slot of the
    /// bank ([`pantry`]).
    #[must_use]
    pub fn in_pantry(&self, item: ItemId) -> bool {
        let kept = self.pantry.get(usize::from(item.0));
        kept.copied().unwrap_or(false)
    }
}

/// The tuning parts: each at most once.
fn tuning(rows: &[Row<RawTuning>], cx: &mut Cx) -> Tuning {
    let mut tuning = Tuning::default();
    let mut seen: BTreeMap<&str, &Origin> = BTreeMap::new();
    for row in rows {
        let name = row.raw.name();
        if let Some(first) = seen.insert(name, &row.at) {
            let path = cx.files.get(first.file).map_or("", |f| f.path.as_str());
            let message = format!(
                "tuning part `{name}` again (first at {path}:{})",
                first.line
            );
            let e = cx.problem(&row.at, None, message);
            cx.errors
                .push(e.with_code(shuyi_assets::error::codes::DUPLICATE));
        }
        match &row.raw {
            RawTuning::Core(core) => tuning.core = (**core).clone(),
            RawTuning::Body(t) => tuning.body = t.clone(),
            RawTuning::Rarity(t) => tuning.rarity = t.clone(),
            RawTuning::Combat(raw) => {
                tuning.combat = crate::combat::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Faith(t) => tuning.faith = t.clone(),
            RawTuning::Farm(raw) => {
                tuning.farm = crate::farm::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Ranch(raw) => {
                tuning.ranch = crate::ranch::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Pets(raw) => {
                tuning.pets = crate::pets::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Fires(t) => tuning.fires = t.clone(),
            RawTuning::Medicine(raw) => {
                tuning.medicine = crate::medicine::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Hunt(raw) => {
                tuning.hunt = crate::hunt::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Seams(raw) => {
                tuning.seams = crate::veins::resolve_tuning(raw, &row.at, cx);
            }
            RawTuning::Start(raw) => {
                tuning.start = kinds::tuning::resolve_start(raw, &row.at, cx);
            }
        }
    }
    tuning
}

/// Whether every field crop's family is on the wheel of rotation.
fn families(rows: &[Row<kinds::crop::RawCrop>], tuning: &Tuning, cx: &mut Cx) {
    let wheel = &tuning.farm.wheel;
    for row in rows.iter().filter(|r| !r.raw.garden) {
        let family = &row.raw.family;
        if !wheel.is_empty() && !family.is_empty() && wheel.iter().all(|f| f.id != *family) {
            let message = format!("crop `{}`: no family `{family}` on the wheel", row.raw.id);
            cx.error(&row.at, Some(family), message);
        }
    }
}

/// The items cut: each by an id no item has, with a name to tell of it by.
fn gone(
    rows: &[Row<pack::RawGone>],
    text: &BTreeMap<String, String>,
    cx: &mut Cx,
) -> BTreeMap<String, GoneItem> {
    let mut gone = BTreeMap::new();
    for row in rows {
        let id = &row.raw.item;
        if cx.names.items.get(id).is_some() {
            let message = format!("item `{id}` is `gone`, and still there");
            cx.error(&row.at, Some(id), message);
        }
        let key = format!("gone.{id}");
        if !text.contains_key(&key) {
            cx.error(&row.at, Some(id), format!("no text `{key}`"));
        }
        let item = GoneItem {
            value: row.raw.value.0,
            single: row.raw.single,
            rare_sells: row.raw.rare_sells,
        };
        gone.insert(id.clone(), item);
    }
    gone
}

/// The renames: each to an id that exists, from one that doesn't.
fn renames(rows: &[Row<pack::RawRename>], cx: &mut Cx) -> Renames {
    let mut renames = Renames::default();
    for row in rows {
        let r = &row.raw;
        let n = &cx.names;
        let has = |id: &str| match r.kind {
            RenameKind::Skill => n.skills.get(id).is_some(),
            RenameKind::Char => n.chars.get(id).is_some(),
            RenameKind::Material => n.materials.get(id).is_some(),
            RenameKind::Item => n.items.get(id).is_some(),
            RenameKind::Action => n.actions.get(id).is_some(),
            RenameKind::Creature => n.creatures.get(id).is_some(),
            RenameKind::Area => n.areas.get(id).is_some(),
            RenameKind::Project => n.projects.get(id).is_some(),
            RenameKind::Track => n.tracks.get(id).is_some(),
            RenameKind::Crop => n.crops.get(id).is_some(),
            RenameKind::Road => n.roads.get(id).is_some(),
        };
        let (to_exists, from_exists) = (has(&r.to), has(&r.from));
        if !to_exists {
            cx.missing(&row.at, "rename target", &r.to);
        }
        if from_exists {
            let message = format!("rename from `{}`: that id is still in use", r.from);
            cx.error(&row.at, Some(&r.from), message);
        }
        renames
            .by_kind
            .entry(r.kind)
            .or_default()
            .insert(r.from.clone(), r.to.clone());
    }
    renames
}
