//! The single things a bank holds, found by their item too (ticket 0703).
//!
//! What the character uses (a tool, a weapon, a bed, a thing at home) is picked
//! anew for each attempt and blow. A player owns hundreds of single things, of
//! which a few are of the kind asked for: [`Singles::of_items`] looks at those
//! alone.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::btree_map::ValuesMut;
use std::sync::{Arc, Weak};

use serde::de::{Error, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Instance, Rarity};
use crate::content::Content;
use crate::ids::{InstanceId, ItemId, SkillId, ToolKind};
use crate::in_use::{self, Role};
use crate::units::Ql;
use crate::{buffs, wardrobe};

/// Every single thing: those with something to remember by themselves, each
/// under its number, and plain copies as a count for each quality (ticket 0722).
///
/// A plain copy ([`Instance::is_plain`]) has nothing but its item, rarity and
/// quality, so alike ones are one entry. Its number is worked out from those
/// three ([`address`]) and stands for any one of them: [`Singles::take_out`]
/// makes it a thing of its own before something happens to it, and
/// [`Singles::gather`] counts those that have nothing left to remember.
#[derive(Clone, Debug, Default)]
pub struct Singles {
    own: BTreeMap<InstanceId, Instance>,
    by_item: BTreeSet<(ItemId, InstanceId)>,
    /// The plain copies. Shared until changed, so that a copy of the bank is cheap.
    copies: BTreeMap<(ItemId, Rarity), Arc<BTreeMap<InstanceId, Copies>>>,
    /// The things put in or changed since the last [`Singles::gather`]. All after
    /// a load, which changes nothing: what may be counted was counted.
    stirred: BTreeSet<InstanceId>,
    /// Which plain copies the things taken out since then were of.
    taken: BTreeMap<InstanceId, InstanceId>,
    /// Never counts, for a test that compares the two.
    #[cfg(test)]
    pub(crate) apart: bool,
}

#[cfg(test)]
thread_local! {
    /// How many entries of plain copies were gone through copy by copy.
    pub(crate) static WALKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Plain copies of one item, rarity and quality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copies {
    /// One of them.
    pub thing: Instance,
    /// How many there are, never 0.
    pub count: u64,
}

/// The plain copies of an item and rarity as they were looked at: equal to those looked
/// at later as long as nothing was put in or taken out, without going through them.
#[derive(Clone, Debug)]
pub struct Look(Weak<BTreeMap<InstanceId, Copies>>);

impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        // While this one is held their place is no other's, and a change moves them.
        self.0.ptr_eq(&other.0)
    }
}

/// The first number that stands for plain copies. Things of their own are below it.
/// All are below twice it: the screens use the two bits above for what a click is on.
pub const FIRST_COPY: u32 = 1 << 29;

/// So many plain copies are taken out in one pass over their kind.
const MANY: usize = 100;

/// Items with a lower number have room in the numbers of plain copies.
const MOST_ITEMS: u32 = 1 << 13;

/// What the number of a plain copy of `item` at `ql` is; `None` for one whose
/// quality isn't to the hundredth.
#[must_use]
pub fn address(item: ItemId, rarity: Rarity, ql: Ql) -> Option<InstanceId> {
    let item = Some(u32::from(item.0)).filter(|&item| item < MOST_ITEMS)?;
    let at = ql.0 / Ql::HUNDREDTH;
    (ql <= Ql::MAX && ql == ql.to_hundredth()).then_some(InstanceId(
        FIRST_COPY | item << 16 | (rarity as u32) << 14 | at,
    ))
}

/// Which of two things as good as each other the character uses: the lesser. It goes by
/// what they are and never by which was had first, since a counted copy has no age and gets
/// another number each time it is taken out (ADR-0019):
///
/// ```text
/// one with use on it (so the one in use stays in use), then a locked one,
/// then the lower item, then the lower rarity, then the one worn most
/// ```
///
/// Two that are the same in all that are the same to the player too: there the
/// lower number.
#[must_use]
pub fn turn(a: &(InstanceId, &Instance), b: &(InstanceId, &Instance)) -> Ordering {
    let kind = |i: &Instance| {
        (
            i.lost() == Ql::ZERO && i.used == 0,
            !i.locked,
            i.item,
            i.rarity,
        )
    };
    let worn = |i: &Instance| (i.lost(), i.used, i.pass.at, i.pass.gained, i.pass.missed);
    let by_kind = kind(a.1).cmp(&kind(b.1));
    let by_wear = || worn(b.1).cmp(&worn(a.1));
    let by_rest = || a.1.enchants.iter().cmp(&b.1.enchants);
    by_kind
        .then_with(by_wear)
        .then_with(by_rest)
        .then_with(|| a.0.cmp(&b.0))
}

/// Which copies `id` stands for; `None` for a thing of its own.
fn kind(id: InstanceId) -> Option<(ItemId, Rarity)> {
    let item = u16::try_from(id.0.checked_sub(FIRST_COPY)? >> 16).ok()?;
    let rarity = match id.0 >> 14 & 3 {
        0 => Rarity::Common,
        1 => Rarity::Rare,
        2 => Rarity::Supreme,
        _ => Rarity::Fantastic,
    };
    Some((ItemId(item), rarity))
}

/// The plain copy whose number is `id`: [`address`] the other way.
fn stands_for(id: InstanceId) -> Option<Instance> {
    let (item, rarity) = kind(id)?;
    let ql = Ql((id.0 & ((1 << 14) - 1)) * Ql::HUNDREDTH);
    (ql <= Ql::MAX).then(|| Instance {
        rarity,
        ..Instance::new(item, ql)
    })
}

impl Singles {
    /// Puts `thing` in as `id`; says what was there. As the number of a plain
    /// copy it is one more of them.
    pub fn insert(&mut self, id: InstanceId, thing: Instance) -> Option<Instance> {
        if kind(id).is_some() {
            self.add(&thing, 1);
            return None;
        }
        let item = thing.item;
        let old = self.own.insert(id, thing);
        if let Some(old) = &old {
            self.by_item.remove(&(old.item, id));
        }
        self.by_item.insert((item, id));
        self.stirred.insert(id);
        old
    }

    /// Puts `count` plain copies like `thing` in.
    pub fn add(&mut self, thing: &Instance, count: u64) {
        let Some(id) = address(thing.item, thing.rarity, thing.ql) else {
            debug_assert!(false, "not a plain copy: {thing:?}");
            return;
        };
        if count == 0 {
            return;
        }
        let kind = self.copies.entry((thing.item, thing.rarity)).or_default();
        let new = || Copies {
            thing: thing.clone(),
            count: 0,
        };
        let copies = Arc::make_mut(kind).entry(id).or_insert_with(new);
        copies.count = copies.count.saturating_add(count);
    }

    /// Takes `id` out: one, of plain copies.
    pub fn remove(&mut self, id: &InstanceId) -> Option<Instance> {
        if kind(*id).is_some() {
            return self.remove_many(*id, 1).map(|copies| copies.thing);
        }
        let old = self.own.remove(id)?;
        self.by_item.remove(&(old.item, *id));
        self.stirred.remove(id);
        Some(old)
    }

    /// Takes up to `n` of what `id` stands for out; says how many of what.
    pub fn remove_many(&mut self, id: InstanceId, n: u64) -> Option<Copies> {
        if n == 0 {
            return None;
        }
        let Some(kind) = kind(id) else {
            return self.remove(&id).map(|thing| Copies { thing, count: 1 });
        };
        let all = self
            .copies
            .get_mut(&kind)
            .filter(|all| all.contains_key(&id))?;
        let all = Arc::make_mut(all);
        let copies = all.get_mut(&id)?;
        let out = Copies {
            thing: copies.thing.clone(),
            count: copies.count.min(n),
        };
        copies.count -= out.count;
        if copies.count == 0 {
            all.remove(&id);
            if all.is_empty() {
                self.copies.remove(&kind);
            }
        }
        Some(out)
    }

    /// Makes one of the plain copies `id` stands for a thing of its own, as
    /// `new`. Says whether there was one.
    pub fn take_out(&mut self, id: InstanceId, new: InstanceId) -> bool {
        let thing = kind(id).and_then(|_| self.remove(&id));
        let there = thing.is_some();
        if let Some(thing) = thing {
            self.insert(new, thing);
            self.taken.insert(new, id);
        }
        there
    }

    /// Which plain copies `id` was one of, until it was taken out since the last
    /// [`Singles::gather`].
    #[must_use]
    pub fn taken_from(&self, id: InstanceId) -> Option<InstanceId> {
        self.taken.get(&id).copied()
    }

    /// Counts what was put in or changed and has nothing to remember, but for
    /// what `kept` says of.
    pub fn gather(&mut self, kept: impl Fn(InstanceId) -> bool) {
        self.taken.clear();
        #[cfg(test)]
        if self.apart {
            return;
        }
        for id in std::mem::take(&mut self.stirred) {
            if self.counts_as(id).is_none() {
                continue;
            }
            if kept(id) {
                self.stirred.insert(id);
            } else if let Some(thing) = self.remove(&id) {
                self.add(&thing, 1);
            }
        }
    }

    /// The number of the plain copies that `id`, a thing of its own, is like;
    /// `None` when it has something to remember.
    #[must_use]
    pub fn counts_as(&self, id: InstanceId) -> Option<InstanceId> {
        let thing = self.own.get(&id).filter(|thing| thing.is_plain())?;
        address(thing.item, thing.rarity, thing.ql)
    }

    /// Takes out all that `keep` says no to.
    pub fn retain(&mut self, mut keep: impl FnMut(&InstanceId, &mut Instance) -> bool) {
        self.own.retain(&mut keep);
        for all in self.copies.values_mut() {
            Arc::make_mut(all).retain(|id, copies| keep(id, &mut copies.thing));
        }
        self.copies.retain(|_, all| !all.is_empty());
        let own = &self.own;
        self.by_item.retain(|(_, id)| own.contains_key(id));
    }

    /// Those of `items` alone, for something worked out ahead.
    #[must_use]
    pub fn only<'a>(&self, items: impl Iterator<Item = &'a ItemId> + Clone) -> Singles {
        let mut some = Singles::default();
        for &item in items {
            let ids = (item, InstanceId(0))..=(item, InstanceId(u32::MAX));
            for &(_, id) in self.by_item.range(ids) {
                some.own.extend(self.own.get(&id).map(|i| (id, i.clone())));
                some.by_item.insert((item, id));
            }
            let kinds = (item, Rarity::Common)..=(item, Rarity::Fantastic);
            let kinds = self.copies.range(kinds);
            some.copies
                .extend(kinds.map(|(kind, all)| (*kind, all.clone())));
        }
        some
    }

    /// Puts all of `other` in.
    pub fn append(&mut self, other: Singles) {
        for (id, thing) in other.own {
            self.insert(id, thing);
        }
        for copies in other.copies.values().flat_map(|all| all.values()) {
            self.add(&copies.thing, copies.count);
        }
    }

    /// Takes so many of each of `ids` out, and says them.
    #[must_use]
    pub fn split(&mut self, ids: &[(InstanceId, u64)]) -> Singles {
        let (mut out, mut taken) = (Singles::default(), Vec::new());
        let once = self.pass_over(ids, |id, copies| match copies {
            Ok(copies) => taken.push((id, copies)),
            Err(thing) => {
                out.insert(id, thing);
            }
        });
        if let Some(of) = taken.first().and_then(|&(id, _)| kind(id)) {
            let taken = taken.into_iter().collect();
            out.copies.insert(of, Arc::new(taken));
        }
        if !once {
            for &(id, n) in ids {
                if id.0 < FIRST_COPY {
                    if let Some(thing) = self.remove(&id) {
                        out.insert(id, thing);
                    }
                } else if let Some(copies) = self.remove_many(id, n) {
                    out.add(&copies.thing, copies.count);
                }
            }
        }
        out
    }

    /// Takes so many of each of `ids` out for good.
    pub fn drop_all(&mut self, ids: &[(InstanceId, u64)]) {
        if !self.pass_over(ids, |_, _| ()) {
            for &(id, n) in ids {
                if id.0 < FIRST_COPY {
                    self.remove(&id);
                } else {
                    self.remove_many(id, n);
                }
            }
        }
    }

    /// Takes `ids` out in one pass over their kind, if they are hundreds of one kind, as
    /// of a whole tray; with them go the few of it that are things of their own. Gives
    /// each to `gone`, the worst first. Else it takes nothing and says so.
    fn pass_over(
        &mut self,
        ids: &[(InstanceId, u64)],
        mut gone: impl FnMut(InstanceId, Result<Copies, Instance>),
    ) -> bool {
        let one = ids.iter().find_map(|&(id, _)| kind(id));
        let Some(of) = one.filter(|_| ids.len() >= MANY) else {
            return false;
        };
        if ids
            .iter()
            .any(|&(id, _)| kind(id).is_some_and(|own| own != of))
        {
            return false;
        }
        let Some(all) = self.copies.remove(&of) else {
            return false;
        };
        for &(id, _) in ids.iter().filter(|(id, _)| id.0 < FIRST_COPY) {
            if let Some(thing) = self.remove(&id) {
                gone(id, Err(thing));
            }
        }
        let copies = ids.iter().filter(|(id, _)| id.0 >= FIRST_COPY);
        let mut wanted: Vec<(InstanceId, u64)> = copies.copied().collect();
        // Most often in this order already.
        wanted.sort_by_key(|&(id, _)| id);
        let mut wanted = wanted.into_iter().peekable();
        let mut left = Vec::new();
        let mut each = |id: InstanceId, own: Copies| {
            let mut n = 0_u64;
            while let Some((other, more)) = wanted.next_if(|&(other, _)| other <= id) {
                if other == id {
                    n = n.saturating_add(more);
                }
            }
            let n = n.min(own.count);
            if n == 0 {
                left.push((id, own));
            } else if n == own.count {
                gone(id, Ok(own));
            } else {
                let count = own.count - n;
                let thing = own.thing.clone();
                left.push((id, Copies { thing, count }));
                gone(id, Ok(Copies { count: n, ..own }));
            }
        };
        match Arc::try_unwrap(all) {
            Ok(all) => all.into_iter().for_each(|(id, own)| each(id, own)),
            // Another look at the same bank holds them, too.
            Err(all) => all.iter().for_each(|(&id, own)| each(id, own.clone())),
        }
        if !left.is_empty() {
            self.copies.insert(of, Arc::new(left.into_iter().collect()));
        }
        true
    }

    /// Takes all out.
    pub fn clear(&mut self) {
        *self = Singles::default();
    }

    /// The thing `id`, any one of plain copies.
    #[must_use]
    pub fn get(&self, id: &InstanceId) -> Option<&Instance> {
        match kind(*id) {
            Some(kind) => Some(&self.copies.get(&kind)?.get(id)?.thing),
            None => self.own.get(id),
        }
    }

    /// How many things `id` stands for: 1 for one of its own.
    #[must_use]
    pub fn count(&self, id: InstanceId) -> u64 {
        match kind(id) {
            Some(kind) => {
                let all = self.copies.get(&kind);
                all.and_then(|all| all.get(&id)).map_or(0, |c| c.count)
            }
            None => self.own.contains_key(&id).into(),
        }
    }

    /// Whether there is one.
    #[must_use]
    pub fn contains_key(&self, id: &InstanceId) -> bool {
        self.count(*id) > 0
    }

    /// The thing `id` of its own, to change. A plain copy is none yet
    /// (`World::own`).
    pub fn get_mut(&mut self, id: &InstanceId) -> Option<&mut Instance> {
        let thing = self.own.get_mut(id)?;
        self.stirred.insert(*id);
        Some(thing)
    }

    /// Every thing of its own, to change.
    pub fn values_mut(&mut self) -> ValuesMut<'_, InstanceId, Instance> {
        self.stirred = self.own.keys().copied().collect();
        self.own.values_mut()
    }

    /// How many things there are.
    #[must_use]
    pub fn len(&self) -> usize {
        let all = self
            .entries()
            .map(|(_, _, n)| n)
            .fold(0, u64::saturating_add);
        usize::try_from(all).unwrap_or(usize::MAX)
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.own.is_empty() && self.copies.is_empty()
    }

    /// The things of their own.
    #[must_use]
    pub fn own(&self) -> &BTreeMap<InstanceId, Instance> {
        &self.own
    }

    /// The plain copies by item and rarity, each kind the worst first.
    pub fn copies(
        &self,
    ) -> impl Iterator<Item = ((ItemId, Rarity), &BTreeMap<InstanceId, Copies>)> {
        self.copies.iter().map(|(&kind, all)| (kind, &**all))
    }

    /// The plain copies of `item` and `rarity`, the worst first.
    #[must_use]
    pub fn copies_of(&self, item: ItemId, rarity: Rarity) -> Option<&BTreeMap<InstanceId, Copies>> {
        self.copies.get(&(item, rarity)).map(|all| &**all)
    }

    /// The plain copies of `item` and `rarity`, to tell later whether they changed.
    #[must_use]
    pub fn look(&self, item: ItemId, rarity: Rarity) -> Option<Look> {
        let all = self.copies.get(&(item, rarity))?;
        Some(Look(Arc::downgrade(all)))
    }

    /// Everything, alike plain copies once, with how many each is.
    pub fn entries(&self) -> impl Iterator<Item = (InstanceId, &Instance, u64)> {
        let own = self.own.iter().map(|(&id, thing)| (id, thing, 1));
        let copies = self.copies.values().flat_map(|all| all.iter());
        own.chain(copies.map(|(&id, copies)| (id, &copies.thing, copies.count)))
    }

    /// Of [`Singles::entries`], what may not have been in `before`: all things of their
    /// own, and the plain copies of a quality there were none of. More where there were
    /// some are nothing new.
    pub fn since<'a>(
        &'a self,
        before: &'a Singles,
    ) -> impl Iterator<Item = (InstanceId, &'a Instance)> {
        let own = self.own.iter().map(|(&id, thing)| (id, thing));
        let changed = self.copies.iter().filter_map(|(kind, all)| {
            let old = before.copies.get(kind);
            // What nothing happened to is still the same place.
            let same = old.is_some_and(|old| Arc::ptr_eq(old, all));
            (!same).then_some((all, old))
        });
        let copies = changed.flat_map(|(all, old)| {
            let mut old = old.into_iter().flat_map(|old| old.keys()).peekable();
            all.iter().filter(move |&(id, _)| {
                while old.next_if(|&old| old < id).is_some() {}
                old.peek() != Some(&id)
            })
        });
        own.chain(copies.map(|(&id, copies)| (id, &copies.thing)))
    }

    /// What a list shows a row of: each thing of its own, and of the plain copies of an
    /// item and rarity the best, with how many they are.
    pub fn rows(&self) -> impl Iterator<Item = (InstanceId, &Instance, u64)> {
        let own = self.own.iter().map(|(&id, thing)| (id, thing, 1));
        let copies = self.copies.values().filter_map(|all| {
            let (&id, best) = all.last_key_value()?;
            let count = all.values().map(|copies| copies.count).sum();
            Some((id, &best.thing, count))
        });
        own.chain(copies)
    }

    /// Every single thing, copy by copy. Only for a few of them: what may meet
    /// many goes by [`Singles::entries`].
    pub fn iter(&self) -> impl Iterator<Item = (&InstanceId, &Instance)> {
        let own = self.own.iter();
        let copies = self.copies.values().flat_map(|all| all.iter());
        own.chain(copies.flat_map(|(id, copies)| {
            #[cfg(test)]
            WALKED.with(|walked| walked.set(walked.get() + 1));
            let n = usize::try_from(copies.count).unwrap_or(usize::MAX);
            std::iter::repeat_n((id, &copies.thing), n)
        }))
    }

    /// The numbers of [`Singles::iter`].
    pub fn keys(&self) -> impl Iterator<Item = &InstanceId> {
        self.iter().map(|(id, _)| id)
    }

    /// The things of [`Singles::iter`].
    pub fn values(&self) -> impl Iterator<Item = &Instance> {
        self.iter().map(|(_, thing)| thing)
    }

    /// The things of `item` with how many each is: those of their own by number,
    /// then the plain copies by rarity and quality.
    pub fn of_with(&self, item: ItemId) -> impl Iterator<Item = (InstanceId, &Instance, u64)> {
        let ids = (item, InstanceId(0))..=(item, InstanceId(u32::MAX));
        let ids = self.by_item.range(ids).map(|&(_, id)| id);
        let own = ids.filter_map(|id| Some((id, self.own.get(&id)?, 1)));
        let kinds = (item, Rarity::Common)..=(item, Rarity::Fantastic);
        let copies = self.copies.range(kinds).flat_map(|(_, all)| all.iter());
        own.chain(copies.map(|(&id, copies)| (id, &copies.thing, copies.count)))
    }

    /// [`Singles::of_with`] without the counts.
    pub fn of(&self, item: ItemId) -> impl Iterator<Item = (InstanceId, &Instance)> {
        self.of_with(item).map(|(id, thing, _)| (id, thing))
    }

    /// The things of any of `items` (in ascending order) to pick one from: of plain copies
    /// of one rarity only the best. They come in the order in which the character uses
    /// those as good as each other ([`turn`]), so whoever picks takes the first of the best.
    #[must_use]
    pub fn of_items<'a>(&'a self, items: &[ItemId]) -> Vec<(InstanceId, &'a Instance)> {
        debug_assert!(items.is_sorted(), "{items:?}");
        let mut found = Vec::new();
        let mut left = items;
        while let Some(&item) = left.first() {
            // On to the next one there is, past all that aren't owned.
            let next = self.by_item.range((item, InstanceId(0))..).next();
            let Some(&(there, _)) = next else {
                break;
            };
            left = &left[left.partition_point(|&item| item < there)..];
            if left.first() == Some(&there) {
                let ids = (there, InstanceId(0))..=(there, InstanceId(u32::MAX));
                let ids = self.by_item.range(ids).map(|&(_, id)| id);
                found.extend(ids.filter_map(|id| Some((id, self.own.get(&id)?))));
                left = &left[1..];
            }
        }
        let best = |all: &'a Arc<BTreeMap<InstanceId, Copies>>| {
            all.last_key_value().map(|(&id, c)| (id, &c.thing))
        };
        // By whichever there are fewer of: a full bank has hundreds of kinds, and most
        // uses a few items.
        if self.copies.len() < items.len() {
            let kinds = self.copies.iter();
            let kinds = kinds.filter(|(kind, _)| items.binary_search(&kind.0).is_ok());
            found.extend(kinds.filter_map(|(_, all)| best(all)));
        } else {
            let mut left = items;
            while let Some(&first) = left.first() {
                let mut all = self.copies.range((first, Rarity::Common)..).peekable();
                // On to the first there is, past all that there are no copies of.
                let Some(&(&(there, _), _)) = all.peek() else {
                    break;
                };
                left = &left[left.partition_point(|&item| item < there)..];
                if left.first() == Some(&there) {
                    let own = all.take_while(|(kind, _)| kind.0 == there);
                    found.extend(own.filter_map(|(_, all)| best(all)));
                    left = &left[1..];
                }
            }
        }
        found.sort_unstable_by(turn);
        found
    }
}

impl std::ops::Index<&InstanceId> for Singles {
    type Output = Instance;

    #[expect(clippy::expect_used, reason = "as the index of a map")]
    fn index(&self, id: &InstanceId) -> &Instance {
        self.get(id).expect("no such thing")
    }
}

impl FromIterator<(InstanceId, Instance)> for Singles {
    fn from_iter<I: IntoIterator<Item = (InstanceId, Instance)>>(things: I) -> Singles {
        let mut all = Singles::default();
        for (id, thing) in things {
            all.insert(id, thing);
        }
        all
    }
}

impl PartialEq for Singles {
    fn eq(&self, other: &Singles) -> bool {
        self.own == other.own && self.copies == other.copies
    }
}

impl Eq for Singles {}

/// One map: under the number of a thing of its own the thing, under that of plain
/// copies how many there are (the number says what they are). So a world with no
/// copies reads and hashes as it did before they were counted.
impl Serialize for Singles {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let kinds = self.copies.values().map(|all| all.len()).sum::<usize>();
        let mut map = to.serialize_map(Some(self.own.len() + kinds))?;
        for (id, thing) in &self.own {
            map.serialize_entry(id, thing)?;
        }
        for (id, copies) in self.copies.values().flat_map(|all| all.iter()) {
            map.serialize_entry(id, &copies.count)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Singles {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Singles, D::Error> {
        struct Things;
        impl<'de> Visitor<'de> for Things {
            type Value = Singles;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("single things by number")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Singles, A::Error> {
                let mut all = Singles::default();
                while let Some(id) = map.next_key::<InstanceId>()? {
                    if kind(id).is_none() {
                        all.insert(id, map.next_value()?);
                        continue;
                    }
                    let thing = stands_for(id);
                    let thing = thing.ok_or_else(|| A::Error::custom("no such copy"))?;
                    all.add(&thing, map.next_value()?);
                }
                Ok(all)
            }
        }
        from.deserialize_map(Things)
    }
}

/// The items of each use a thing is picked for, each list in ascending
/// order. Worked out from the content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    /// The tools of each kind.
    pub tools: BTreeMap<ToolKind, Vec<ItemId>>,
    /// The skills whose work takes each kind of tool ([`in_use::works`]).
    pub tool_skills: BTreeMap<ToolKind, Vec<SkillId>>,
    /// What each item is for ([`in_use::roles`]), by its number.
    pub roles: Vec<Vec<Role>>,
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
            uses.roles.push(in_use::roles(content, item));
        }
        for &kind in uses.tools.keys() {
            let skills = in_use::works(content, &Role::Tool(kind));
            uses.tool_skills.insert(kind, skills);
        }
        uses
    }
}
