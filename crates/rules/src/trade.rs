//! What goods bring when they are sold together (`docs/design/economy.md` §2,
//! ADR-0018, ticket 0719).
//!
//! A thing's worth is counted finer than any coin ([`Worth`]); what is paid is whole
//! copper. So goods sold at once are added up and the sum is floored once: many at once
//! pay at least what they pay in parts.
//!
//! What is worth a copper or more sells by itself. What is worth less ([`cheap`]) sells
//! only in bundles, which are made first (`crate::bundle`): [`Goods::bundle`] says how
//! many go in one. Whether a thing is cheap and how large its bundles are is by its
//! kind, rarity and quality alone: no bonus to prices changes it.

use crate::content::Content;
use crate::ids::ItemId;
use crate::rarity;
use crate::state::{Lot, Rarity};
use crate::units::{Coins, Mult, Ql, Worth};

/// The parts of a hundredth of a copper a sum is kept in until it is paid, so that
/// many small lots lose nothing.
const PARTS: u64 = 1_000;
/// The parts of a copper.
const COPPER: u64 = PARTS * Worth::SCALE;
/// The most units a bundle has: what would take more is worth nothing.
const LARGEST: u64 = 1 << 20;

/// Units sold together and what they pay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sale {
    /// How many units go.
    pub count: u64,
    /// What they pay.
    pub pays: Coins,
}

/// Whether one of `kind` of quality `ql` sells for less than a copper, so only in a
/// bundle. What is worth nothing at all, as a crude tool, isn't: it goes for nothing.
#[must_use]
pub fn cheap(content: &Content, kind: (ItemId, Rarity), ql: Ql) -> bool {
    let one = rarity::sells_for(content, kind, ql, PARTS, Mult::ONE).0;
    one < COPPER && content.items.get(kind.0).value > Worth(0)
}

/// [`cheap`] of `kind`, to ask of many qualities: a price never falls as quality rises, so
/// the lowest that isn't cheap is looked for once.
pub fn cheap_ones(content: &Content, kind: (ItemId, Rarity)) -> impl Fn(Ql) -> bool + Copy {
    let (mut low, mut high) = (0, Ql::MAX.0 + 1);
    if !cheap(content, kind, Ql::ZERO) {
        high = 0;
    } else if cheap(content, kind, Ql::MAX) {
        low = high;
    }
    while low < high {
        let mid = low.midpoint(high);
        if cheap(content, kind, Ql(mid)) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    move |ql| ql.0 < low
}

/// Units of one item and rarity, in the order they are sold.
#[derive(Clone, Debug)]
pub struct Goods<'a> {
    content: &'a Content,
    kind: (ItemId, Rarity),
    /// How many times the price ([`crate::mods::prices`]).
    better: Mult,
    /// How many of which quality.
    lots: Vec<(u64, Ql)>,
}

impl<'a> Goods<'a> {
    /// `lots` of `kind`, sold at `better` times the price.
    #[must_use]
    pub fn new(
        content: &'a Content,
        kind: (ItemId, Rarity),
        better: Mult,
        lots: impl IntoIterator<Item = Lot>,
    ) -> Goods<'a> {
        let lots = lots.into_iter().filter(|lot| lot.count > 0);
        Goods {
            content,
            kind,
            better,
            lots: lots.map(|lot| (lot.count, lot.ql())).collect(),
        }
    }

    /// How many units there are.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.lots.iter().map(|(n, _)| n).sum()
    }

    /// The parts of a copper the first `n` units are worth; past the last, as if there
    /// were more like it.
    fn parts(&self, n: u64) -> u64 {
        let (mut left, mut sum) = (n, 0_u64);
        for (i, &(count, ql)) in self.lots.iter().enumerate() {
            // There may be thousands more after them.
            if left == 0 {
                break;
            }
            let last = i + 1 == self.lots.len();
            let take = if last { left } else { left.min(count) };
            left -= take;
            let take = take.saturating_mul(PARTS);
            let lot = rarity::sells_for(self.content, self.kind, ql, take, self.better).0;
            sum = sum.saturating_add(lot);
        }
        sum
    }

    /// What all of them are worth, for an order or a sum: nobody pays it.
    #[must_use]
    pub fn worth(&self) -> Worth {
        Worth(self.parts(self.count()) / PARTS)
    }

    /// What all of them pay, sold at once.
    #[must_use]
    pub fn pays(&self) -> Coins {
        Coins(self.parts(self.count()) / COPPER)
    }

    /// The fewest first units worth `copper`, if any number is.
    fn fewest(&self, copper: u64) -> Option<u64> {
        let enough = |n| self.parts(n) / COPPER >= copper;
        let mut hi = 1_u64;
        while !enough(hi) {
            hi = Some(hi * 2).filter(|&n| n <= LARGEST)?;
        }
        let mut lo = hi / 2;
        while hi - lo > 1 {
            let mid = lo.midpoint(hi);
            if enough(mid) { hi = mid } else { lo = mid }
        }
        Some(hi)
    }

    /// How many go in a bundle: the fewest first units that pay a copper and at least two
    /// thirds of what they are worth, a large number made round. It may be more than there
    /// are ([`Goods::count`]). None for what is worth nothing.
    #[must_use]
    pub fn bundle(&self) -> Option<u64> {
        if self.lots.is_empty() {
            return None;
        }
        let mut copper = 1;
        loop {
            let count = self.fewest(copper)?;
            let parts = self.parts(count);
            let pays = parts / COPPER;
            // What one more unit adds shrinks beside the sum: this ends soon.
            if u128::from(pays) * u128::from(COPPER) * 3 >= u128::from(parts) * 2 {
                return Some(round(count));
            }
            copper = pays + 1;
        }
    }
}

/// `count` up to a round number, so that bundles of nearly the same goods are alike.
fn round(count: u64) -> u64 {
    let to = match count {
        0..50 => 1,
        50..200 => 5,
        200..1_000 => 25,
        _ => 100,
    };
    count.div_ceil(to) * to
}
