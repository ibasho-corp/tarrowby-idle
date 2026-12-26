//! The single things a bank holds, found by their item too (ticket 0703).
//!
//! What the character uses (a tool, a weapon, a bed, a thing at home) is picked
//! anew for each attempt and blow. A player owns hundreds of single things, of
//! which a few are of the kind asked for: [`Singles::of_items`] looks at those
//! alone.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::btree_map::{IterMut, ValuesMut};
use std::ops::Deref;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::Instance;
use crate::content::Content;
use crate::ids::{InstanceId, ItemId, ToolKind};
use crate::{buffs, wardrobe};

/// Every single thing by its id, as the map it reads as. The index beside it
/// follows from that map, so it is neither saved nor compared. A thing never
/// changes its item: put another in its place.
#[derive(Clone, Debug, Default)]
pub struct Singles {
    all: BTreeMap<InstanceId, Instance>,
    by_item: BTreeSet<(ItemId, InstanceId)>,
}

impl Singles {
    /// Puts `thing` in as `id`; says what was there.
    pub fn insert(&mut self, id: InstanceId, thing: Instance) -> Option<Instance> {
        let item = thing.item;
        let old = self.all.insert(id, thing);
        if let Some(old) = &old {
            self.by_item.remove(&(old.item, id));
        }
        self.by_item.insert((item, id));
        old
    }

    /// Takes `id` out.
    pub fn remove(&mut self, id: &InstanceId) -> Option<Instance> {
        let old = self.all.remove(id)?;
        self.by_item.remove(&(old.item, *id));
        Some(old)
    }

    /// Takes out all that `keep` says no to.
    pub fn retain(&mut self, keep: impl FnMut(&InstanceId, &mut Instance) -> bool) {
        self.all.retain(keep);
        let all = &self.all;
        self.by_item.retain(|(_, id)| all.contains_key(id));
    }

    /// Takes all out.
    pub fn clear(&mut self) {
        *self = Singles::default();
    }

    /// The thing `id`, to change.
    pub fn get_mut(&mut self, id: &InstanceId) -> Option<&mut Instance> {
        self.all.get_mut(id)
    }

    /// Every thing, to change.
    pub fn values_mut(&mut self) -> ValuesMut<'_, InstanceId, Instance> {
        self.all.values_mut()
    }

    /// Every thing with its id, to change.
    pub fn iter_mut(&mut self) -> IterMut<'_, InstanceId, Instance> {
        self.all.iter_mut()
    }

    /// The things of `item`, the lowest id first.
    pub fn of(&self, item: ItemId) -> impl Iterator<Item = (InstanceId, &Instance)> {
        let ids = (item, InstanceId(0))..=(item, InstanceId(u32::MAX));
        let ids = self.by_item.range(ids).map(|&(_, id)| id);
        ids.filter_map(|id| Some((id, self.all.get(&id)?)))
    }

    /// The things of any of `items` (in ascending order), the lowest id first.
    #[must_use]
    pub fn of_items(&self, mut items: &[ItemId]) -> Vec<(InstanceId, &Instance)> {
        debug_assert!(items.is_sorted(), "{items:?}");
        let mut found = Vec::new();
        while let Some(&item) = items.first() {
            // On to the next one there is, past all that aren't owned.
            let next = self.by_item.range((item, InstanceId(0))..).next();
            let Some(&(there, _)) = next else {
                break;
            };
            items = &items[items.partition_point(|&item| item < there)..];
            if items.first() == Some(&there) {
                found.extend(self.of(there));
                items = &items[1..];
            }
        }
        found.sort_unstable_by_key(|&(id, _)| id);
        found
    }
}

impl Deref for Singles {
    type Target = BTreeMap<InstanceId, Instance>;

    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl<'a> IntoIterator for &'a Singles {
    type Item = (&'a InstanceId, &'a Instance);
    type IntoIter = std::collections::btree_map::Iter<'a, InstanceId, Instance>;

    fn into_iter(self) -> Self::IntoIter {
        self.all.iter()
    }
}

impl<'a> IntoIterator for &'a mut Singles {
    type Item = (&'a InstanceId, &'a mut Instance);
    type IntoIter = IterMut<'a, InstanceId, Instance>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl FromIterator<(InstanceId, Instance)> for Singles {
    fn from_iter<I: IntoIterator<Item = (InstanceId, Instance)>>(things: I) -> Singles {
        let all: BTreeMap<InstanceId, Instance> = things.into_iter().collect();
        let by_item = all.iter().map(|(&id, held)| (held.item, id)).collect();
        Singles { all, by_item }
    }
}

impl PartialEq for Singles {
    fn eq(&self, other: &Singles) -> bool {
        self.all == other.all
    }
}

impl Eq for Singles {}

impl Serialize for Singles {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.all.serialize(to)
    }
}

impl<'de> Deserialize<'de> for Singles {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Singles, D::Error> {
        let all = BTreeMap::<InstanceId, Instance>::deserialize(from)?;
        Ok(all.into_iter().collect())
    }
}

/// The items of each use a thing is picked for, each list in ascending
/// order. Worked out from the content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    /// The tools of each kind.
    pub tools: BTreeMap<ToolKind, Vec<ItemId>>,
    /// Weapons, tools that are one too.
    pub weapons: Vec<ItemId>,
    /// Shields.
    pub shields: Vec<ItemId>,
    /// Bows.
    pub bows: Vec<ItemId>,
    /// What bows shoot. Stacks, as cures are.
    pub arrows: Vec<ItemId>,
    /// Dressings, salves and tonics.
    pub cures: Vec<ItemId>,
    /// Beds.
    pub beds: Vec<ItemId>,
    /// What stands at home.
    pub home: Vec<ItemId>,
    /// Of those, what has bonuses: a chest only holds.
    pub helps: Vec<ItemId>,
    /// What is worn for work alone.
    pub clothes: Vec<ItemId>,
}

impl Uses {
    /// Those of `content`.
    #[must_use]
    pub fn of(content: &Content) -> Uses {
        let mut uses = Uses::default();
        for (item, def) in content.items.iter() {
            if let Some(tool) = &def.tool {
                uses.tools.entry(tool.kind).or_default().push(item);
            }
            let equip = def.equip.as_ref();
            let helps = def.home.as_ref().is_some_and(|h| !h.mods.is_empty());
            let bow = def.shoots.as_ref().is_some_and(|s| s.draw.is_some());
            for (is, list) in [
                (equip.is_some_and(|e| e.weapon.is_some()), &mut uses.weapons),
                (equip.is_some_and(|e| e.shield.is_some()), &mut uses.shields),
                (bow, &mut uses.bows),
                (def.shoots.is_some() && !bow, &mut uses.arrows),
                (def.cure.is_some(), &mut uses.cures),
                (buffs::is_bed(content, item), &mut uses.beds),
                (def.home.is_some(), &mut uses.home),
                (helps, &mut uses.helps),
                (wardrobe::is_for_work(content, item), &mut uses.clothes),
            ] {
                if is {
                    list.push(item);
                }
            }
        }
        uses
    }
}
