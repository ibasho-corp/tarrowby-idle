//! What resolving the content needs: every kind's string ids, where each
//! row was written, and the problems found so far. Each kind's `resolve`
//! turns its raw rows into built ones through it, naming every reference
//! it can't find with its file and line.

use std::fmt::Display;

use shuyi_assets::ContentError;
use shuyi_assets::error::codes;

use super::kinds::action::{RawReq, Req};
use crate::ids::{
    ActionId, AreaId, CasketId, CharId, CreatureId, CropId, GroupId, ImproveId, ItemId, LootId,
    MaterialId, Names, PageId, PetId, PrefixId, ProjectId, RoadId, ShopId, SkillId, SlotId,
    SpeciesId, TagId, ToolKind, TrackId, TraitId,
};
use crate::mods::{Modifier, RawModifier, Sel};
use crate::units::{Coins, Dec, Scaled, Worth};

/// Where a row was written: its file (an index into the build's files),
/// its first line, and the material of a template's copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// The file, by its place in the build's list.
    pub file: usize,
    /// The row's first line.
    pub line: u32,
    /// The material, for a copy of a template row.
    pub material: Option<String>,
}

/// A raw row and where it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<T> {
    /// Where.
    pub at: Origin,
    /// The row as written.
    pub raw: T,
}

/// Every kind's string ids, before any row is built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllNames {
    /// Characteristics.
    pub chars: Names<CharId>,
    /// Sidebar groups.
    pub groups: Names<GroupId>,
    /// Sidebar pages.
    pub pages: Names<PageId>,
    /// Skills.
    pub skills: Names<SkillId>,
    /// Materials.
    pub materials: Names<MaterialId>,
    /// Item tags (each on one item or more).
    pub tags: Names<TagId>,
    /// Tool kinds (each some item's).
    pub tool_kinds: Names<ToolKind>,
    /// Equipment slots (each some item's).
    pub slots: Names<SlotId>,
    /// Items.
    pub items: Names<ItemId>,
    /// Actions.
    pub actions: Names<ActionId>,
    /// Improve profiles.
    pub improve: Names<ImproveId>,
    /// Loot tables.
    pub loot: Names<LootId>,
    /// Creatures.
    pub creatures: Names<CreatureId>,
    /// Combat areas.
    pub areas: Names<AreaId>,
    /// Creature prefixes.
    pub prefixes: Names<PrefixId>,
    /// Shops.
    pub shops: Names<ShopId>,
    /// Projects and stations.
    pub projects: Names<ProjectId>,
    /// Roads.
    pub roads: Names<RoadId>,
    /// Pets.
    pub pets: Names<PetId>,
    /// Tracks.
    pub tracks: Names<TrackId>,
    /// Crops.
    pub crops: Names<CropId>,
    /// Animal species.
    pub species: Names<SpeciesId>,
    /// Traits of animals.
    pub traits: Names<TraitId>,
    /// Treasure caskets.
    pub caskets: Names<CasketId>,
}

/// One file as the build sees it: its shown path and its expanded text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// Its human-facing path.
    pub path: String,
    /// Its text, templates expanded (every line where it was written).
    pub text: String,
}

/// The resolving context.
#[derive(Debug, Default)]
pub struct Cx {
    /// The files.
    pub files: Vec<Source>,
    /// Every kind's ids.
    pub names: AllNames,
    /// The problems found.
    pub errors: Vec<ContentError>,
    /// Problems that only warn on a build of the public stand-ins.
    pub warnings: Vec<ContentError>,
}

/// Declares a lookup for each kind of reference.
macro_rules! lookups {
    ($($fn:ident: $field:ident $id:ident $what:literal;)*) => {
        impl Cx {
            $(
                #[doc = concat!("The ", $what, " `name`; a problem at `at` if there is none (then id 0).")]
                pub fn $fn(&mut self, at: &Origin, name: &str) -> $id {
                    let found = self.names.$field.get(name);
                    found.unwrap_or_else(|| {
                        self.missing(at, $what, name);
                        $id(0)
                    })
                }
            )*
        }
    };
}

lookups! {
    char: chars CharId "characteristic";
    group: groups GroupId "group";
    page: pages PageId "page";
    skill: skills SkillId "skill";
    material: materials MaterialId "material";
    tag: tags TagId "tag (on no item)";
    tool_kind: tool_kinds ToolKind "tool kind (of no item)";
    slot: slots SlotId "slot";
    item: items ItemId "item";
    action: actions ActionId "action";
    casket: caskets CasketId "casket";
    improve: improve ImproveId "improve profile";
    loot: loot LootId "loot table";
    creature: creatures CreatureId "creature";
    area: areas AreaId "area";
    prefix: prefixes PrefixId "prefix";
    project: projects ProjectId "project";
    track: tracks TrackId "track";
    species: species SpeciesId "species";
}

impl Cx {
    /// A problem `message` at `at`, on the first line from the row's
    /// where `near` is written (`"<id>"`), else on the row's line.
    #[must_use]
    pub fn problem(&self, at: &Origin, near: Option<&str>, message: impl Display) -> ContentError {
        let file = self.files.get(at.file);
        let path = file.map_or("", |f| f.path.as_str());
        let line = near
            .and_then(|needle| {
                let text = file.map_or("", |f| f.text.as_str());
                let from = usize::try_from(at.line.saturating_sub(1)).unwrap_or(0);
                let found = text.lines().skip(from).position(|l| l.contains(needle))?;
                u32::try_from(found).ok().map(|n| at.line + n)
            })
            .unwrap_or(at.line);
        let message = match &at.material {
            Some(m) => format!("{message} (in the copy for material `{m}`)"),
            None => message.to_string(),
        };
        let error = ContentError::new(path, message);
        if line == 0 {
            error
        } else {
            error.at(line, None)
        }
    }

    /// Records a problem `message` at `at` (near `near`, if given).
    pub fn error(&mut self, at: &Origin, near: Option<&str>, message: impl Display) {
        let e = self.problem(at, near, message);
        self.errors.push(e);
    }

    /// Records that a `what` called `name` doesn't exist.
    pub fn missing(&mut self, at: &Origin, what: &str, name: &str) {
        let quoted = format!("\"{name}\"");
        let e = self
            .problem(at, Some(&quoted), format!("no {what} `{name}`"))
            .with_code(codes::UNKNOWN_NAME);
        self.errors.push(e);
    }

    /// `name`'s id, if it is given.
    pub fn opt<I>(
        &mut self,
        at: &Origin,
        name: Option<&String>,
        f: impl FnOnce(&mut Cx, &Origin, &str) -> I,
    ) -> Option<I> {
        name.map(|n| f(self, at, n))
    }

    /// The value of an optional decimal, or `default`.
    pub fn or<T: Scaled>(value: Option<&Dec<T>>, default: T) -> T {
        value.map_or(default, |d| d.0)
    }

    /// An optional amount that is paid as it is written, so in whole copper: a
    /// problem if it isn't. None is nothing.
    pub fn whole(&mut self, at: &Origin, field: &str, value: Option<&Dec<Worth>>) -> Coins {
        let worth = Cx::or(value, Worth(0));
        if worth != Worth::of(worth.copper()) {
            let message = format!("`{field}` is paid at once: it must be whole copper");
            self.error(at, Some(field), message);
        }
        worth.copper()
    }

    /// A range `(low, high)` that must not fall: a problem if it does.
    pub fn range<T: Copy + PartialOrd>(
        &mut self,
        at: &Origin,
        what: &str,
        range: (T, T),
    ) -> (T, T) {
        if range.0 > range.1 {
            self.error(
                at,
                Some(what),
                format!("`{what}`'s first number is above its second"),
            );
        }
        range
    }

    /// Built requirements.
    pub fn reqs(&mut self, at: &Origin, raw: &[RawReq]) -> Vec<Req> {
        raw.iter()
            .map(|r| match r {
                RawReq::Skill(s, level) => Req::Skill(self.skill(at, s), level.0),
                RawReq::Station(p) => Req::Station(self.project(at, p)),
                RawReq::Track(t, level) => Req::Track(self.track(at, t), *level),
                RawReq::Item(i) => Req::Item(self.item(at, i)),
                RawReq::Upgrade(u) => Req::Upgrade(u.clone()),
            })
            .collect()
    }

    /// Built modifiers.
    pub fn mods(&mut self, at: &Origin, raw: &[RawModifier]) -> Vec<Modifier> {
        raw.iter()
            .filter_map(|m| {
                let op = match m.op.resolve(&m.target) {
                    Ok(op) => op,
                    Err(e) => {
                        self.error(at, Some("op"), format!("a modifier's amount: {e}"));
                        return None;
                    }
                };
                let target = m.target.clone().map(|sel| {
                    Ok::<_, ()>(match sel {
                        Sel::All => Sel::All,
                        Sel::Skill(s) => Sel::Skill(self.skill(at, &s)),
                        Sel::Group(g) => Sel::Group(self.group(at, &g)),
                        Sel::Kind(k) => Sel::Kind(k),
                    })
                });
                target.ok().map(|target| Modifier { target, op })
            })
            .collect()
    }
}
