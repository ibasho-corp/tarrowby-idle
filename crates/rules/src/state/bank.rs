//! The bank (`docs/architecture.md` §10.1): stacks by item, rarity and
//! tier, and item instances. Declared by ticket 0201; ticket 0204 fills it.
//!
//! A stack keeps its units by quality band ([`Band`]): of each, the count and
//! the sum of its units' quality, so its average is exact. Putting in never
//! rounds, and taking out of a band takes a proportional share of its sum
//! with one floor, which leaves the rest with the remainder. Which bands a
//! craft takes from is its [`Pick`]. Tools, gear and corpses are instances,
//! one each.
//!
//! The pantry is no store of its own: its stacks are here too, and only
//! take no slot ([`Content::in_pantry`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::ids::{EnchantId, InstanceId, ItemId, TagId};
use crate::units::{BANDS, Band, Power, Ql};

use super::activity::is_zero;

/// Every stack and instance the character owns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bank {
    /// Stacks of stacking items. An emptied stack goes, unless it is locked.
    pub stacks: BTreeMap<StackKey, Stack>,
    /// Item instances: tools, gear, corpses.
    pub instances: BTreeMap<InstanceId, Instance>,
    /// Each item's split: units below this quality go to tier 1.
    pub splits: BTreeMap<ItemId, Ql>,
    /// How many stacks and instances the bank holds by itself, the pantry's
    /// aside ([`Bank::room`] has the chests' too).
    pub slots: u16,
}

/// Which stack: the item, its rarity and its tier (0, or 1 below the
/// player's split).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StackKey {
    /// The item.
    pub item: ItemId,
    /// Its rarity.
    pub rarity: Rarity,
    /// 0, or 1 for the part below the player's split.
    pub tier: u8,
}

impl StackKey {
    /// The common, tier-0 stack of `item`.
    #[must_use]
    pub const fn common(item: ItemId) -> StackKey {
        StackKey {
            item,
            rarity: Rarity::Common,
            tier: 0,
        }
    }

    /// Whether it is of the common rarity.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.rarity == Rarity::Common
    }
}

/// An item's rarity.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Rarity {
    /// Common.
    #[default]
    Common,
    /// Rare.
    Rare,
    /// Supreme.
    Supreme,
    /// Fantastic.
    Fantastic,
}

/// Units of one quality band: how many, and their quality summed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    /// How many.
    pub count: u64,
    /// The sum of every unit's raw quality: `Σ ql.0 × count`.
    pub ql_sum: u64,
}

impl Lot {
    /// The average quality, floored; `Ql(0)` when there are none.
    #[must_use]
    pub fn ql(&self) -> Ql {
        let average = self.ql_sum.checked_div(self.count).unwrap_or(0);
        Ql(u32::try_from(average).unwrap_or(u32::MAX))
    }

    /// Puts in `more`. Saturates (never reached: a count of
    /// `u64::MAX / Ql::MAX` is far past any game).
    pub fn put(&mut self, more: Lot) {
        self.count = self.count.saturating_add(more.count);
        self.ql_sum = self.ql_sum.saturating_add(more.ql_sum);
    }

    /// Takes out `n` (at most all): a proportional share of the sum,
    /// `ql_sum × n / count`, floored once, so what stays keeps the remainder
    /// and never drifts below the average.
    #[must_use]
    pub fn take(&mut self, n: u64) -> Lot {
        if n >= self.count {
            // The floor's remainder goes with the last units.
            return std::mem::take(self);
        }
        let out = Lot {
            count: n,
            ql_sum: crate::units::mul_div(self.ql_sum, n, self.count),
        };
        self.count -= n;
        self.ql_sum -= out.ql_sum;
        out
    }
}

/// Which units of a stack go first.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Pick {
    /// The best band first.
    #[default]
    Best,
    /// The worst band first.
    Worst,
    /// This band's, and no others.
    Only(Band),
}

impl Pick {
    /// The bands in the order they are taken from.
    pub fn bands(self) -> impl Iterator<Item = Band> {
        let mut bands = Band::ALL;
        if self == Pick::Best {
            bands.reverse();
        }
        let may = move |band: &Band| !matches!(self, Pick::Only(only) if only != *band);
        bands.into_iter().filter(may)
    }
}

/// Units of one item, rarity and tier, kept by quality band in one slot. Its
/// numbers change only through its functions, which keep `count` and `ql_sum`
/// the sums of the bands'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StackRepr", into = "StackRepr")]
pub struct Stack {
    /// How many units, of every band.
    pub count: u64,
    /// The sum of every unit's raw quality: `Σ ql.0 × count`.
    pub ql_sum: u64,
    /// Kept (and its slot held) when empty, and never sold.
    pub locked: bool,
    /// The units of each band.
    bands: [Lot; BANDS],
}

/// A [`Stack`] as it is written: its bands only when they say more than its
/// average does.
#[derive(Serialize, Deserialize)]
struct StackRepr {
    count: u64,
    ql_sum: u64,
    locked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bands: Vec<(u8, u64, u64)>,
}

impl From<Stack> for StackRepr {
    fn from(s: Stack) -> StackRepr {
        StackRepr {
            count: s.count,
            ql_sum: s.ql_sum,
            locked: s.locked,
            bands: s.rows(),
        }
    }
}

impl From<StackRepr> for Stack {
    fn from(s: StackRepr) -> Stack {
        let mut stack = Stack::of_rows(s.count, s.ql_sum, &s.bands);
        stack.locked = s.locked;
        stack
    }
}

impl Stack {
    /// The average quality of all of it, floored; `Ql(0)` when empty.
    #[must_use]
    pub fn ql(&self) -> Ql {
        let (count, ql_sum) = (self.count, self.ql_sum);
        Lot { count, ql_sum }.ql()
    }

    /// The units of `band`.
    #[must_use]
    pub fn band(&self, band: Band) -> Lot {
        self.bands[band.index()]
    }

    /// The bands that have units, the worst first.
    pub fn bands(&self) -> impl Iterator<Item = (Band, Lot)> + '_ {
        let all = Band::ALL.into_iter().zip(self.bands);
        all.filter(|(_, units)| units.count > 0)
    }

    /// How many units `pick` may take.
    #[must_use]
    pub fn count_of(&self, pick: Pick) -> u64 {
        match pick {
            Pick::Best | Pick::Worst => self.count,
            Pick::Only(band) => self.band(band).count,
        }
    }

    /// Puts in `n` units of quality `ql`.
    pub fn put(&mut self, n: u64, ql: Ql) {
        self.put_lot(Lot {
            count: n,
            ql_sum: n.saturating_mul(u64::from(ql.0)),
        });
    }

    /// Puts in the `units`, in the band of their average.
    pub fn put_lot(&mut self, units: Lot) {
        self.bands[units.ql().band().index()].put(units);
        self.count = self.count.saturating_add(units.count);
        self.ql_sum = self.ql_sum.saturating_add(units.ql_sum);
    }

    /// Puts in all of `other`, each unit in its band; locked if either was.
    pub fn join(&mut self, other: &Stack) {
        for (_, units) in other.bands() {
            self.put_lot(units);
        }
        self.locked |= other.locked;
    }

    /// Takes out `n` units (at most all of them), the best first, and says
    /// their average quality.
    pub fn take(&mut self, n: u64) -> Ql {
        self.take_as(n, Pick::Best).ql()
    }

    /// Takes out `n` units (at most what `pick` may take) and says what they
    /// were.
    pub fn take_as(&mut self, n: u64, pick: Pick) -> Lot {
        let mut out = Lot::default();
        for lot in self.take_lots(n, pick) {
            out.put(lot);
        }
        out
    }

    /// [`take_as`](Self::take_as), each band's by itself, in the order they
    /// are taken.
    pub fn take_lots(&mut self, n: u64, pick: Pick) -> Vec<Lot> {
        let mut left = n;
        let mut lots = Vec::new();
        for band in pick.bands() {
            let lot = self.bands[band.index()].take(left);
            if lot.count > 0 {
                left -= lot.count;
                self.count -= lot.count;
                self.ql_sum -= lot.ql_sum;
                lots.push(lot);
            }
        }
        lots
    }

    /// How many units are in bands whose average is below `ql`.
    #[must_use]
    pub fn count_below(&self, ql: Ql) -> u64 {
        let poor = self.bands().filter(|(_, lot)| lot.ql() < ql);
        poor.map(|(_, lot)| lot.count).sum()
    }

    /// The average quality of the `n` units `pick` takes first; `None` when it
    /// may not take as many.
    #[must_use]
    pub fn peek(&self, n: u64, pick: Pick) -> Option<Ql> {
        let mut copy = *self;
        let taken = copy.take_as(n, pick);
        (taken.count == n).then(|| taken.ql())
    }

    /// [`peek`](Self::peek) for an input that asks for `min_ql`, and how the
    /// units are taken then: as `pick` says, but where the worst are too poor,
    /// from the worst band that will do. None of a locked stack: work never
    /// uses up what is.
    #[must_use]
    pub fn offers(&self, (n, min_ql): (u64, Option<Ql>), pick: Pick) -> Option<(Ql, Pick)> {
        if self.locked {
            return None;
        }
        let min = min_ql.unwrap_or(Ql::ZERO);
        let as_said = std::iter::once(pick);
        let or = Band::ALL.map(Pick::Only).into_iter().chain([Pick::Best]);
        let ways = as_said.chain(or.filter(|_| pick == Pick::Worst));
        let mut good = ways.filter_map(|way| Some((self.peek(n, way)?, way)));
        good.find(|(ql, _)| *ql >= min)
    }

    /// Its bands as they are saved: `(band, count, ql_sum)` of each that has
    /// units, none when all are in the band of the average.
    #[must_use]
    pub fn rows(&self) -> Vec<(u8, u64, u64)> {
        if self.band(self.ql().band()).count == self.count {
            return Vec::new();
        }
        let rows = self.bands();
        rows.map(|(band, u)| (band.0, u.count, u.ql_sum)).collect()
    }

    /// The stack of `count` units and quality `ql_sum` whose [`rows`] were
    /// `rows`: all in the band of their average when there are none, as every
    /// stack is of a save from before the bands, or when they don't add up.
    ///
    /// [`rows`]: Stack::rows
    #[must_use]
    pub fn of_rows(count: u64, ql_sum: u64, rows: &[(u8, u64, u64)]) -> Stack {
        let mut stack = Stack::default();
        for &(_, count, ql_sum) in rows {
            stack.put_lot(Lot { count, ql_sum });
        }
        if (stack.count, stack.ql_sum) != (count, ql_sum) {
            stack = Stack::default();
            stack.put_lot(Lot { count, ql_sum });
        }
        stack
    }
}

/// One item that doesn't stack: a tool, a weapon, an armour piece, a corpse.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    /// The item.
    pub item: ItemId,
    /// Its quality now: use lowers it a little.
    pub ql: Ql,
    /// The best it has been, which upgrading brings it back to cheaply.
    /// Never below `ql`.
    pub best: Ql,
    /// Its use since it last lost quality, in steps.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub used: u32,
    /// Its rarity.
    pub rarity: Rarity,
    /// Enchants on it and their power.
    pub enchants: BTreeMap<EnchantId, Power>,
    /// Never sold or used up while locked.
    pub locked: bool,
    /// The upgrade pass under way on it. Left out while there is none, so a
    /// world from before upgrading hashes the same.
    #[serde(default, skip_serializing_if = "Pass::is_none")]
    pub pass: Pass,
}

/// An upgrade pass part way (`crate::improve`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    /// The steps done.
    pub at: u8,
    /// Whether one of them missed.
    pub missed: bool,
    /// The quality its good steps add at its end.
    pub gained: Ql,
}

impl Pass {
    /// Whether none is under way.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Pass::default()
    }
}

impl Instance {
    /// A new, common `item` of quality `ql`.
    #[must_use]
    pub fn new(item: ItemId, ql: Ql) -> Instance {
        Instance {
            item,
            ql,
            best: ql,
            used: 0,
            rarity: Rarity::Common,
            enchants: BTreeMap::new(),
            locked: false,
            pass: Pass::default(),
        }
    }

    /// The quality use has taken since it was at its best.
    #[must_use]
    pub const fn lost(&self) -> Ql {
        self.best.sub_floor(self.ql)
    }
}

impl Bank {
    /// Slots in use: every stack kept (empty locked ones too) but the
    /// pantry's, and every instance.
    #[must_use]
    pub fn used(&self, content: &Content) -> u16 {
        let stacks = self.stacks.keys().filter(|k| !content.in_pantry(k.item));
        let n = stacks.count().saturating_add(self.instances.len());
        u16::try_from(n).unwrap_or(u16::MAX)
    }

    /// The slots there are: its own, and what the chests at home hold
    /// (`crate::home`). A bank over it keeps all it has and takes nothing new.
    #[must_use]
    pub fn room(&self, content: &Content) -> u16 {
        self.slots.saturating_add(crate::home::holds(content, self))
    }

    /// The slots nothing takes.
    #[must_use]
    pub fn free(&self, content: &Content) -> u16 {
        self.room(content).saturating_sub(self.used(content))
    }

    /// Whether units of `key` fit: the pantry keeps them, their stack is
    /// kept already, or a slot is free.
    #[must_use]
    pub fn has_room_for(&self, content: &Content, key: StackKey) -> bool {
        content.in_pantry(key.item) || self.stacks.contains_key(&key) || self.free(content) > 0
    }

    /// Whether `n` more instances fit. None always do, even in a bank over
    /// full (one of an old save whose items the bank now keeps).
    #[must_use]
    pub fn has_room_for_instances(&self, content: &Content, n: u64) -> bool {
        n == 0 || u64::from(self.used(content)).saturating_add(n) <= u64::from(self.room(content))
    }

    /// The stack of `key`, if kept.
    #[must_use]
    pub fn stack(&self, key: StackKey) -> Option<&Stack> {
        self.stacks.get(&key)
    }

    /// The stacks of `item`, of every rarity and tier.
    pub fn stacks_of(&self, item: ItemId) -> impl Iterator<Item = (StackKey, Stack)> + '_ {
        let last = StackKey {
            item,
            rarity: Rarity::Fantastic,
            tier: u8::MAX,
        };
        let stacks = self.stacks.range(StackKey::common(item)..=last);
        stacks.map(|(key, stack)| (*key, *stack))
    }

    /// How many units of `key` the bank holds.
    #[must_use]
    pub fn count(&self, key: StackKey) -> u64 {
        self.stacks.get(&key).map_or(0, |s| s.count)
    }

    /// The tier `ql` units of `item` go to: 1 below the item's split, else 0.
    #[must_use]
    pub fn tier_of(&self, item: ItemId, ql: Ql) -> u8 {
        match self.splits.get(&item) {
            Some(below) if ql < *below => 1,
            _ => 0,
        }
    }

    /// Puts `n` units of `item` of quality `ql` and `rarity` in the stack
    /// their tier says, and returns its key. The caller checked the room.
    pub fn put(&mut self, item: ItemId, rarity: Rarity, n: u64, ql: Ql) -> StackKey {
        let key = StackKey {
            item,
            rarity,
            tier: self.tier_of(item, ql),
        };
        self.stacks.entry(key).or_default().put(n, ql);
        key
    }

    /// Takes `n` units from the stack of `key`, the best first, and says their
    /// average quality; an emptied stack goes unless it is locked.
    pub fn take(&mut self, key: StackKey, n: u64) -> Ql {
        self.take_as(key, n, Pick::Best).ql()
    }

    /// Takes `n` units from the stack of `key` (at most what `pick` may take)
    /// and says what they were; an emptied stack goes unless it is locked.
    pub fn take_as(&mut self, key: StackKey, n: u64, pick: Pick) -> Lot {
        let Some(stack) = self.stacks.get_mut(&key) else {
            return Lot::default();
        };
        let units = stack.take_as(n, pick);
        if stack.count == 0 && !stack.locked {
            self.stacks.remove(&key);
        }
        units
    }

    /// How many plain units or instances of `item` the bank holds: what work,
    /// meals and upkeep may take. Rare ones are used only when the player
    /// says so.
    #[must_use]
    pub fn plain(&self, item: ItemId) -> u64 {
        let stacks = self.stacks_of(item).filter(|(key, _)| key.is_plain());
        let units: u64 = stacks.map(|(_, s)| s.count).sum();
        let singles = self.instances.values();
        let singles = singles.filter(|i| i.item == item && i.rarity == Rarity::Common);
        units.saturating_add(singles.count() as u64)
    }

    /// Whether the bank owns any unit or instance of `item`, rare ones too.
    #[must_use]
    pub fn owns(&self, item: ItemId) -> bool {
        self.stacks
            .iter()
            .any(|(k, s)| k.item == item && s.count > 0)
            || self.instances.values().any(|i| i.item == item)
    }

    /// The plain stack an input of `count` units of `item` takes from: the
    /// highest quality at or above `min_ql` holding `count`, then
    /// the lowest key.
    #[must_use]
    pub fn pick_item(&self, item: ItemId, count: u64, min_ql: Option<Ql>) -> Option<StackKey> {
        let found = self.pick_item_as(item, (count, min_ql), Pick::Best);
        found.map(|(key, _)| key)
    }

    /// [`pick_item`](Self::pick_item) for a craft that takes its units as
    /// `pick` says, and how they are taken ([`Stack::offers`]).
    #[must_use]
    pub fn pick_item_as(
        &self,
        item: ItemId,
        asks: (u64, Option<Ql>),
        pick: Pick,
    ) -> Option<(StackKey, Pick)> {
        self.choose(asks, pick, |key| key.item == item)
    }

    /// The plain stack an input of `count` units with `tag` takes from: the
    /// `pinned` stack when it qualifies, else the highest quality of the units
    /// it would take, then the lowest `ItemId` (then the lowest key).
    #[must_use]
    pub fn pick_tag(
        &self,
        content: &Content,
        tag: TagId,
        count: u64,
        min_ql: Option<Ql>,
        pinned: Option<StackKey>,
    ) -> Option<StackKey> {
        let found = self.pick_tag_as(content, tag, (count, min_ql), pinned, Pick::Best);
        found.map(|(key, _)| key)
    }

    /// [`pick_tag`](Self::pick_tag) for a craft that takes its units as `pick`
    /// says: with the worst first, the stack whose worst are the lowest.
    #[must_use]
    pub fn pick_tag_as(
        &self,
        content: &Content,
        tag: TagId,
        asks: (u64, Option<Ql>),
        pinned: Option<StackKey>,
        pick: Pick,
    ) -> Option<(StackKey, Pick)> {
        let tagged = |key: &StackKey| content.items.get(key.item).tags.contains(&tag);
        if let Some(pin) = pinned
            && pin.is_plain()
            && tagged(&pin)
            && let Some((_, way)) = self.stack(pin).and_then(|s| s.offers(asks, pick))
        {
            return Some((pin, way));
        }
        self.choose(asks, pick, tagged)
    }

    /// The plain stack a gathering's input of `count` units with `tag` takes from,
    /// whose quality changes nothing it brings: the item worth least, then
    /// its lowest quality, then the lowest key. Its units go the worst first
    /// ([`Pick::Worst`]).
    #[must_use]
    pub fn pick_plainest(&self, content: &Content, tag: TagId, count: u64) -> Option<StackKey> {
        let held = self.stacks.iter();
        held.filter(|(key, s)| key.is_plain() && s.count >= count && !s.locked)
            .filter(|(key, _)| content.items.get(key.item).tags.contains(&tag))
            .min_by_key(|(key, s)| {
                let ql = s.peek(count, Pick::Worst);
                (content.items.get(key.item).value, ql, **key)
            })
            .map(|(key, _)| *key)
    }

    /// The average quality of the `count` units of `key` that `pick` takes
    /// first; 0 when it may not take as many.
    #[must_use]
    pub fn peek(&self, key: StackKey, count: u64, pick: Pick) -> Ql {
        let stack = self.stack(key).and_then(|s| s.peek(count, pick));
        stack.unwrap_or(Ql::ZERO)
    }

    /// Of the plain stacks `wanted` keeps that offer what an input `asks` for, the
    /// highest quality of those units (the lowest, with the worst first), then
    /// the lowest key (whose first part is the item).
    fn choose(
        &self,
        asks: (u64, Option<Ql>),
        pick: Pick,
        wanted: impl Fn(&StackKey) -> bool,
    ) -> Option<(StackKey, Pick)> {
        let mut found: Option<(StackKey, Pick, Ql)> = None;
        for (key, stack) in self
            .stacks
            .iter()
            .filter(|(key, _)| key.is_plain() && wanted(key))
        {
            let Some((ql, way)) = stack.offers(asks, pick) else {
                continue;
            };
            // Keys come in ascending order: only a strictly better one
            // replaces the one found first.
            let better = |than: Ql| match pick {
                Pick::Worst => ql < than,
                _ => ql > than,
            };
            if found.is_none_or(|(_, _, than)| better(than)) {
                found = Some((*key, way, ql));
            }
        }
        found.map(|(key, way, _)| (key, way))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(puts: &[(u64, u32)]) -> Stack {
        let mut s = Stack::default();
        for &(n, q) in puts {
            s.put(n, Ql(q));
        }
        s
    }

    #[test]
    fn average_of_puts_is_exact() {
        let s = stack(&[(3, 200_000), (1, 600_000)]);
        assert_eq!(s.count, 4);
        assert_eq!(s.ql(), Ql(300_000));
        let s = stack(&[(2, 100_001), (1, 100_000)]);
        // (200_002 + 100_000) / 3 = 100_000.67: floored.
        assert_eq!(s.ql(), Ql(100_000));
        assert_eq!(s.ql_sum, 300_002);
    }

    #[test]
    fn take_is_proportional_with_one_floor() {
        let mut s = stack(&[(2, 100_001), (1, 100_000)]);
        // 300_002 x 1 / 3 = 100_000.67 -> 100_000 taken, 200_002 stays.
        assert_eq!(s.take(1), Ql(100_000));
        assert_eq!((s.count, s.ql_sum), (2, 200_002));
        assert_eq!(s.ql(), Ql(100_001));
        assert_eq!(s.take(5), Ql(100_001));
        assert_eq!((s.count, s.ql_sum), (0, 0));
        assert_eq!(s.ql(), Ql::ZERO);
        assert_eq!(s.take(1), Ql::ZERO);
    }

    #[test]
    fn one_quality_never_drifts() {
        let mut s = stack(&[(1_000, 333_333)]);
        for n in [7, 1, 300, 2, 1, 600] {
            assert_eq!(s.take(n), Ql(333_333));
            assert_eq!(s.ql(), Ql(333_333));
        }
        assert_eq!(s.count, 89);
    }

    #[test]
    fn room_counts_stacks_and_instances() {
        let mut bank = Bank {
            slots: 2,
            ..Bank::default()
        };
        let none = Content::default();
        let a = bank.put(ItemId(0), Rarity::Common, 5, Ql(100_000));
        assert!(bank.has_room_for(&none, a));
        assert!(bank.has_room_for(&none, StackKey::common(ItemId(1))));
        bank.instances
            .insert(InstanceId(0), Instance::new(ItemId(2), Ql(200_000)));
        assert_eq!(bank.used(&none), 2);
        assert!(bank.has_room_for(&none, a), "a kept stack always has room");
        assert!(!bank.has_room_for(&none, StackKey::common(ItemId(1))));
        assert!(!bank.has_room_for_instances(&none, 1));
        bank.take(a, 5);
        assert_eq!(bank.used(&none), 1, "an emptied stack goes");
    }

    #[test]
    fn a_locked_stack_keeps_its_slot_when_empty() {
        let mut bank = Bank {
            slots: 4,
            ..Bank::default()
        };
        let none = Content::default();
        let a = bank.put(ItemId(0), Rarity::Common, 1, Ql(100_000));
        if let Some(s) = bank.stacks.get_mut(&a) {
            s.locked = true;
        }
        bank.take(a, 1);
        assert_eq!(bank.count(a), 0);
        assert_eq!(bank.used(&none), 1);
    }

    #[test]
    fn splits_send_low_units_to_tier_one() {
        let mut bank = Bank {
            slots: 4,
            ..Bank::default()
        };
        bank.splits.insert(ItemId(3), Ql(300_000));
        let low = bank.put(ItemId(3), Rarity::Common, 1, Ql(299_999));
        let high = bank.put(ItemId(3), Rarity::Common, 1, Ql(300_000));
        assert_eq!((low.tier, high.tier), (1, 0));
    }

    #[test]
    fn item_inputs_take_the_highest_quality_holding_enough() {
        let mut bank = Bank {
            slots: 8,
            ..Bank::default()
        };
        let common = bank.put(ItemId(0), Rarity::Common, 5, Ql(200_000));
        bank.put(ItemId(0), Rarity::Rare, 9, Ql(500_000));
        bank.splits.insert(ItemId(0), Ql(100_000));
        let low = bank.put(ItemId(0), Rarity::Common, 9, Ql(90_000));
        assert_eq!(low.tier, 1);
        assert_eq!(bank.plain(ItemId(0)), 14);
        assert_eq!(
            bank.pick_item(ItemId(0), 1, None),
            Some(common),
            "never the rare"
        );
        assert_eq!(bank.pick_item(ItemId(0), 2, None), Some(common));
        assert_eq!(bank.pick_item(ItemId(0), 6, None), Some(low));
        assert_eq!(bank.pick_item(ItemId(0), 10, None), None);
        assert_eq!(bank.pick_item(ItemId(0), 2, Some(Ql(300_000))), None);
        assert_eq!(bank.pick_item(ItemId(1), 1, None), None);
    }
}
