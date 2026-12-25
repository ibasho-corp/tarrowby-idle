//! Ids (`docs/architecture.md` §6). Dense ids are valid only for one built
//! `Content` and are never saved (saves hold string ids). Each kind's
//! string ids are sorted, so a given set of content files always numbers
//! its rows the same: [`Names`] maps one kind's string ids to dense ids,
//! and [`Table`] holds its built rows by them.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use serde::{Deserialize, Serialize};

/// Declares dense id newtypes over `u16`.
macro_rules! dense_id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(
                Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
            )]
            #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
            #[serde(transparent)]
            pub struct $name(pub u16);

            impl From<u16> for $name {
                fn from(raw: u16) -> Self {
                    $name(raw)
                }
            }

            impl From<$name> for u16 {
                fn from(id: $name) -> u16 {
                    id.0
                }
            }
        )*
    };
}

dense_id! {
    /// A skill.
    SkillId,
    /// A characteristic.
    CharId,
    /// A sidebar group.
    GroupId,
    /// A sidebar page.
    PageId,
    /// A material.
    MaterialId,
    /// An item tag.
    TagId,
    /// An item.
    ItemId,
    /// An action.
    ActionId,
    /// A kind of tool (felling, saw, hammer).
    ToolKind,
    /// An equipment slot.
    SlotId,
    /// An improve profile.
    ImproveId,
    /// A loot table.
    LootId,
    /// A creature.
    CreatureId,
    /// A combat area.
    AreaId,
    /// A shop.
    ShopId,
    /// A project or station.
    ProjectId,
    /// A track (deity, priesthood, meditation path).
    TrackId,
    /// A crop.
    CropId,
    /// An animal species.
    SpeciesId,
    /// A trait of animals.
    TraitId,
    /// A cooking recipe.
    RecipeId,
    /// An enchant.
    EnchantId,
    /// A buff.
    BuffId,
    /// A creature prefix.
    PrefixId,
    /// A road.
    RoadId,
    /// A pet, by its place among them; built ones are kept by skill.
    PetId,
    /// A treasure casket.
    CasketId,
}

/// An item instance (a tool, weapon, armour piece, corpse), numbered from
/// the world's `next_instance`, so deterministic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct InstanceId(pub u32);

/// An animal of the ranch, numbered from the ranch's `next`, never used twice.
#[derive(
    Default, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct AnimalId(pub u32);

/// The most rows one kind may have: a dense id is a `u16`.
pub const MAX_ROWS: usize = u16::MAX as usize;

/// One kind's string ids and their dense ids: the ids sorted, each
/// numbered by its place, so the numbering is stable for a set of ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names<I> {
    by_name: BTreeMap<String, I>,
    names: Vec<String>,
}

impl<I> Default for Names<I> {
    fn default() -> Self {
        Names {
            by_name: BTreeMap::new(),
            names: Vec::new(),
        }
    }
}

impl<I: Copy + From<u16> + Into<u16>> Names<I> {
    /// The names `names`, sorted, each once; past [`MAX_ROWS`] the rest are
    /// left out (validation refuses that many first).
    pub fn new(names: impl IntoIterator<Item = String>) -> Names<I> {
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort_unstable();
        names.dedup();
        names.truncate(MAX_ROWS);
        let by_name = (0u16..)
            .zip(&names)
            .map(|(i, name)| (name.clone(), I::from(i)))
            .collect();
        Names { by_name, names }
    }

    /// The dense id of `name`, if it is one of them.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<I> {
        self.by_name.get(name).copied()
    }

    /// The string id of `id`: empty for an id not from here.
    #[must_use]
    pub fn name(&self, id: I) -> &str {
        self.names
            .get(usize::from(id.into()))
            .map_or("", String::as_str)
    }

    /// How many there are.
    #[must_use]
    pub fn len(&self) -> u16 {
        u16::try_from(self.names.len()).unwrap_or(u16::MAX)
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Every dense id, in order.
    pub fn ids(&self) -> impl Iterator<Item = I> + '_ {
        (0..self.len()).map(I::from)
    }
}

/// One kind's built rows, by dense id (their string ids sorted).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table<I, T> {
    /// The rows' string ids.
    pub names: Names<I>,
    rows: Vec<T>,
    _ids: PhantomData<I>,
}

impl<I, T> Default for Table<I, T> {
    fn default() -> Self {
        Table {
            names: Names::default(),
            rows: Vec::new(),
            _ids: PhantomData,
        }
    }
}

impl<I: Copy + From<u16> + Into<u16>, T> Table<I, T> {
    /// The rows `rows` by their string ids, sorted; a repeated id keeps its
    /// first row (validation refuses it first).
    pub fn new(rows: impl IntoIterator<Item = (String, T)>) -> Table<I, T> {
        let mut by_name: BTreeMap<String, T> = BTreeMap::new();
        for (name, row) in rows {
            by_name.entry(name).or_insert(row);
        }
        let names = Names::new(by_name.keys().cloned());
        let rows = by_name.into_values().take(MAX_ROWS).collect();
        Table {
            names,
            rows,
            _ids: PhantomData,
        }
    }

    /// The row of `id`. Ids come from this table, so it is always there.
    #[must_use]
    pub fn get(&self, id: I) -> &T {
        &self.rows[usize::from(id.into())]
    }

    /// The id and row of `name`, if it is one of them.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<(I, &T)> {
        let id = self.names.get(name)?;
        Some((id, self.get(id)))
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> u16 {
        self.names.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Every row with its id, in order.
    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        (0u16..).map(I::from).zip(&self.rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted_and_stable() {
        let a: Names<SkillId> =
            Names::new(["mining", "carpentry", "woodcutting"].map(String::from));
        let b: Names<SkillId> =
            Names::new(["woodcutting", "mining", "carpentry"].map(String::from));
        assert_eq!(a, b);
        assert_eq!(a.get("carpentry"), Some(SkillId(0)));
        assert_eq!(a.get("woodcutting"), Some(SkillId(2)));
        assert_eq!(a.get("smithing"), None);
        assert_eq!(a.name(SkillId(1)), "mining");
        assert_eq!(a.name(SkillId(9)), "");
        assert_eq!(a.len(), 3);
        assert_eq!(
            a.ids().collect::<Vec<_>>(),
            [SkillId(0), SkillId(1), SkillId(2)]
        );
    }

    #[test]
    fn a_table_finds_rows_by_name_and_id() {
        let t: Table<ItemId, u32> = Table::new([
            ("plank".to_owned(), 2),
            ("log".to_owned(), 1),
            ("log".to_owned(), 9),
        ]);
        assert_eq!(t.len(), 2);
        assert_eq!(t.find("log"), Some((ItemId(0), &1)));
        assert_eq!(*t.get(ItemId(1)), 2);
        assert_eq!(t.find("nail"), None);
        assert_eq!(
            t.iter().collect::<Vec<_>>(),
            [(ItemId(0), &1), (ItemId(1), &2)]
        );
        assert!(Table::<ItemId, u32>::default().is_empty());
    }
}
