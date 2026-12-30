//! Bundles: goods worth less than a copper each, set aside to be sold several
//! together (ticket 0719; `crate::bundle` makes and sells them).
//!
//! A [`Pile`] is bundles of one size. It holds its very units, with their quality, so
//! breaking bundles up gives back what went in. They go the worst first.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::InstanceId;

use super::bank::{Bank, Instance, Lot, Pick, Stack, StackKey};
use super::is_default;

/// Bundles of one size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pile {
    /// How many units each bundle has.
    pub size: u64,
    /// Their units, of an item that stacks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub units: Stack,
    /// Their things, of an item that doesn't.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub singles: BTreeMap<InstanceId, Instance>,
}

impl Pile {
    /// How many units there are in all.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.units.count.saturating_add(self.singles.len() as u64)
    }

    /// How many bundles there are.
    #[must_use]
    pub fn bundles(&self) -> u64 {
        self.count().checked_div(self.size).unwrap_or(0)
    }

    /// Puts `units` in, the best of them known by their own quality.
    pub fn put(&mut self, units: Lot) {
        self.units.put_known(units, units.ql());
    }

    /// Its things in the order they go: the worst first.
    #[must_use]
    pub fn in_order(&self) -> Vec<InstanceId> {
        let mut all: Vec<_> = self.singles.iter().map(|(id, i)| (i.ql, *id)).collect();
        all.sort_unstable();
        all.into_iter().map(|(_, id)| id).collect()
    }

    /// Its first `n` units as lots, the worst first.
    #[must_use]
    pub fn first(&self, n: u64) -> Vec<Lot> {
        let mut units = self.units;
        let mut lots = units.take_lots(n, Pick::Worst);
        let singles = self.in_order().into_iter();
        let singles = singles.take(usize::try_from(n).unwrap_or(usize::MAX));
        lots.extend(singles.filter_map(|id| self.singles.get(&id)).map(|i| Lot {
            count: 1,
            ql_sum: i.ql.0.into(),
        }));
        lots
    }

    /// Takes its first `n` bundles out, as a pile of their own.
    #[must_use]
    pub fn split(&mut self, n: u64) -> Pile {
        let count = n.saturating_mul(self.size);
        let mut out = Pile {
            size: self.size,
            ..Pile::default()
        };
        for lot in self.units.take_lots(count, Pick::Worst) {
            out.put(lot);
        }
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        for id in self.in_order().into_iter().take(count) {
            out.singles.extend(self.singles.remove_entry(&id));
        }
        out
    }

    /// Whether `other` can join it: bundles of the same size, each of units of the one
    /// same quality band, so that every bundle stays worth what it was.
    fn alike(&self, other: &Pile) -> bool {
        let band = |pile: &Pile| {
            let mut bands = pile.units.bands().map(|(band, _)| band);
            let first = bands.next();
            first.filter(|_| bands.next().is_none())
        };
        self.size == other.size && band(self).is_some() && band(self) == band(other)
    }
}

impl Bank {
    /// Sets `pile` aside as bundles of `key`.
    pub fn set_aside(&mut self, key: StackKey, pile: Pile) {
        if pile.count() == 0 {
            return;
        }
        let piles = self.bundles.entry(key).or_default();
        let Some(own) = piles.iter_mut().find(|own| own.alike(&pile)) else {
            piles.push(pile);
            return;
        };
        for (band, units) in pile.units.bands() {
            own.units.put_known(units, pile.units.best_of(band));
        }
    }

    /// Takes the first `n` bundles of `key` out, pile by pile.
    #[must_use]
    pub fn take_bundles(&mut self, key: StackKey, n: u64) -> Vec<Pile> {
        let Some(piles) = self.bundles.get_mut(&key) else {
            return Vec::new();
        };
        let (mut left, mut out) = (n, Vec::new());
        for pile in piles.iter_mut() {
            let take = left.min(pile.bundles());
            if take > 0 {
                left -= take;
                out.push(pile.split(take));
            }
        }
        piles.retain(|pile| pile.count() > 0);
        if piles.is_empty() {
            self.bundles.remove(&key);
        }
        out
    }

    /// Puts the units of `piles` back among the loose ones of `key`.
    pub fn put_back(&mut self, key: StackKey, piles: Vec<Pile>) {
        for pile in piles {
            if pile.units.count > 0 {
                self.join(key, &pile.units);
            }
            for (id, single) in pile.singles {
                self.instances.insert(id, single);
            }
        }
    }

    /// How many bundles of `key` there are, and their units in all.
    #[must_use]
    pub fn bundled(&self, key: StackKey) -> (u64, u64) {
        let piles = self.bundles.get(&key).into_iter().flatten();
        piles.fold((0, 0), |(bundles, units), pile| {
            (bundles + pile.bundles(), units + pile.count())
        })
    }
}
