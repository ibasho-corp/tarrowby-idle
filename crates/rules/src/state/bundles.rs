//! Bundles: goods worth less than a copper each, set aside to be sold several
//! together (ticket 0719; `crate::bundle` makes and sells them).
//!
//! A [`Pile`] is bundles of one size. It holds its very units, with their quality, so
//! breaking bundles up gives back what went in. They go the worst first.

use serde::{Deserialize, Serialize};

use crate::ids::InstanceId;
use crate::units::Ql;

use super::bank::{Bank, Lot, Pick, Stack, StackKey};
use super::{Singles, is_default};

/// Bundles of one size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pile {
    /// How many units each bundle has.
    pub size: u64,
    /// Their units, of an item that stacks.
    #[serde(default, skip_serializing_if = "is_default")]
    pub units: Stack,
    /// Their things, of an item that doesn't.
    #[serde(default, skip_serializing_if = "Singles::is_empty")]
    pub singles: Singles,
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

    /// Puts all of `other` in, whatever its size.
    pub(crate) fn join(&mut self, other: Pile) {
        self.units.join_known(&other.units);
        self.singles.append(other.singles);
    }

    /// Its things in the order they go, with how many each is: the worst first.
    #[must_use]
    pub fn in_order(&self) -> Vec<(InstanceId, u64)> {
        let all = self.ordered().into_iter();
        all.map(|(_, id, n)| (id, n)).collect()
    }

    /// [`Pile::in_order`], each with its quality.
    fn ordered(&self) -> Vec<(Ql, InstanceId, u64)> {
        let all = self.singles.entries();
        let mut all: Vec<_> = all.map(|(id, i, n)| (i.ql, id, n)).collect();
        all.sort_unstable_by_key(|&(ql, id, _)| (ql, id));
        all
    }

    /// Its first `n` units as lots, the worst first.
    #[must_use]
    pub fn first(&self, n: u64) -> Vec<Lot> {
        let mut lots = self.units.first(n, Pick::Worst, |_| true);
        let mut left = n;
        let singles = self.ordered().into_iter().map(|(ql, _, n)| {
            let n = n.min(left);
            left -= n;
            Lot::of(n, ql)
        });
        lots.extend(singles.take_while(|lot| lot.count > 0));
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
        out.singles = self.singles.split(&first(self.in_order(), count));
        out
    }

    /// Takes out what isn't below `mark`, as a pile of its own.
    #[must_use]
    pub(crate) fn split_from(&mut self, mark: Ql) -> Pile {
        let mut out = Pile {
            size: self.size,
            ..Pile::default()
        };
        for lot in self
            .units
            .take_lots_of(u64::MAX, Pick::Worst, |ql| ql >= mark)
        {
            out.put(lot);
        }
        let things = self.ordered().into_iter().filter(|(ql, ..)| *ql >= mark);
        let things: Vec<_> = things.map(|(_, id, n)| (id, n)).collect();
        if !things.is_empty() {
            out.singles = self.singles.split(&things);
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

/// The first `n` of `ids`, each with how many it is.
pub(crate) fn first(ids: Vec<(InstanceId, u64)>, n: u64) -> Vec<(InstanceId, u64)> {
    let mut left = n;
    let some = ids.into_iter().map(|(id, n)| {
        let n = n.min(left);
        left -= n;
        (id, n)
    });
    some.take_while(|&(_, n)| n > 0).collect()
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
        own.units.join_known(&pile.units);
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
        // With its worst units gone what is left of one may be like another now, which a
        // save and a load would join.
        for pile in self.bundles.remove(&key).unwrap_or_default() {
            self.set_aside(key, pile);
        }
        out
    }

    /// Puts the units of `piles` back among the loose ones of `key`.
    pub fn put_back(&mut self, key: StackKey, piles: Vec<Pile>) {
        for pile in piles {
            if pile.units.count > 0 {
                self.join(key, &pile.units);
            }
            self.instances.append(pile.singles);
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
