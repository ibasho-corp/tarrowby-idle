//! The bank (`docs/architecture.md` §10.1): stacks by item, rarity and
//! tier, and single things, which take no slot. Declared by ticket 0201; ticket 0204 fills it.
//!
//! A stack keeps its units by fine band of quality ([`Fine`]; ticket 0725): of each,
//! the count and the sum of its units' quality, so its average is exact. Putting in
//! never rounds, and taking out of one takes a proportional share of its sum
//! with one floor, which leaves the rest with the remainder. Which units a
//! craft takes is its [`Pick`]: the best or the worst first, or one of the six bands
//! ([`Band`]) that the player sees. Tools, gear and corpses are instances, one each.
//!
//! A stack of something that helps at home knows its best unit
//! besides (ticket 0702), so that a poorer one more never lowers what the best
//! gives. That unit goes at its own quality, the others at the average of the rest.
//!
//! What was turned into bundles to sell is set aside in [`Bank::bundles`]
//! (`super::bundles`): only selling them and breaking them up touches it.
//!
//! The pantry is no store of its own: its stacks are here too, and only
//! take no slot ([`Content::in_pantry`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::allow::Rule;
use crate::content::Content;
use crate::ids::{EnchantId, ItemId};
use crate::units::{Band, Fine, Power, Ql};

use super::activity::is_zero;
use super::bundles::Pile;
use super::is_default;
use super::singles::Singles;

/// Every stack and instance the character owns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bank {
    /// Stacks of stacking items. An emptied stack goes, unless it is locked.
    pub stacks: BTreeMap<StackKey, Stack>,
    /// Item instances: tools, gear, corpses.
    pub instances: Singles,
    /// Each item's split: units below this quality go to tier 1.
    pub splits: BTreeMap<ItemId, Ql>,
    /// What is set aside in bundles, by the stack it is of; a single thing's under
    /// its item and rarity. Left out while there is none, so a world without any
    /// hashes as before there were bundles.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bundles: BTreeMap<StackKey, Vec<Pile>>,
    /// The hold ([`crate::hold`]): what came with no room for it, the oldest kind
    /// first. Nothing else here counts it. Left out while there is none, as `bundles`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hold: Vec<(StackKey, Stack)>,
    /// How many stacks the bank holds by itself, the pantry's
    /// aside ([`Bank::room`] has the chests' too).
    pub slots: u16,
    /// The items whose stacks know their best units: those that help at home
    /// (`crate::home::stacks`). The content says which, so it isn't saved.
    #[serde(skip)]
    pub best_known: BTreeSet<ItemId>,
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
    /// `count` units of quality `ql`.
    #[must_use]
    pub fn of(count: u64, ql: Ql) -> Lot {
        Lot {
            count,
            ql_sum: count.saturating_mul(ql.0.into()),
        }
    }

    /// Whether its average, floored, is below `ql`: [`ql`](Self::ql) without a division.
    #[must_use]
    fn below(&self, ql: Ql) -> bool {
        self.ql_sum < self.count.saturating_mul(ql.0.into())
    }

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

/// How units are taken from a stack: those of a span of quality, in an order. Every
/// [`Pick`] is one, and so is each fine band ([`Fine`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Way {
    /// The best first, else the worst first.
    pub best_first: bool,
    /// Units below this stay.
    pub from: Ql,
    /// Units at or above this stay.
    pub to: Ql,
}

impl Way {
    /// The worst first of all there are.
    const WORST: Way = Way {
        best_first: false,
        from: Ql::ZERO,
        to: Ql(u32::MAX),
    };

    /// Whether units of quality `ql` may go.
    #[must_use]
    pub fn holds(self, ql: Ql) -> bool {
        self.from <= ql && ql < self.to
    }

    /// The same, but units below `ql` stay as well.
    #[must_use]
    pub fn at_least(self, ql: Ql) -> Way {
        Way {
            from: self.from.max(ql),
            ..self
        }
    }
}

impl From<Pick> for Way {
    fn from(pick: Pick) -> Way {
        match pick {
            Pick::Best => Way {
                best_first: true,
                ..Way::WORST
            },
            Pick::Worst => Way::WORST,
            Pick::Only(band) => Way {
                from: Band::FROM[band.index()],
                to: *Band::FROM.get(band.index() + 1).unwrap_or(&Way::WORST.to),
                ..Way::WORST
            },
        }
    }
}

impl From<Fine> for Way {
    fn from(fine: Fine) -> Way {
        Way {
            from: Ql(fine.0.saturating_mul(Fine::STEP)),
            to: Ql(fine.0.saturating_add(1).saturating_mul(Fine::STEP)),
            ..Way::WORST
        }
    }
}

/// Units of one item, rarity and tier, kept by quality in one slot: a lot for each
/// fine band ([`Fine`]) that has any, the worst first. Its numbers change only through
/// its functions, which keep `count` and `ql_sum` the sums of the lots'.
///
/// A clone shares the lots until one of the two changes: a look ahead copies the
/// whole bank.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StackRepr", into = "StackRepr")]
pub struct Stack {
    /// How many units, of every quality.
    pub count: u64,
    /// The sum of every unit's raw quality: `Σ ql.0 × count`.
    pub ql_sum: u64,
    /// Kept (and its slot held) when empty, and never sold.
    pub locked: bool,
    /// The units of each fine band that has any, by their average, rising.
    lots: Arc<Vec<Lot>>,
    /// The best unit, one of the last lot's, where it is known to be better than
    /// their average; 0 where not.
    top: Ql,
}

/// A [`Stack`] as it is written: its lots only when they say more than its
/// average does.
#[derive(Serialize, Deserialize)]
struct StackRepr {
    count: u64,
    ql_sum: u64,
    locked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lots: Vec<Lot>,
    #[serde(default, skip_serializing_if = "is_default")]
    top: Ql,
}

impl From<Stack> for StackRepr {
    fn from(s: Stack) -> StackRepr {
        let more = s.lots.len() > 1;
        StackRepr {
            count: s.count,
            ql_sum: s.ql_sum,
            locked: s.locked,
            lots: if more { s.lots.to_vec() } else { Vec::new() },
            top: s.top,
        }
    }
}

impl From<StackRepr> for Stack {
    fn from(s: StackRepr) -> Stack {
        let whole = Lot {
            count: s.count,
            ql_sum: s.ql_sum,
        };
        let mut stack = Stack::of_lots(whole, &s.lots, s.top);
        stack.locked = s.locked;
        stack
    }
}

impl Stack {
    /// The average quality of all of it, floored; `Ql(0)` when empty.
    #[must_use]
    pub fn ql(&self) -> Ql {
        self.all().ql()
    }

    /// All of its units.
    #[must_use]
    pub fn all(&self) -> Lot {
        let (count, ql_sum) = (self.count, self.ql_sum);
        Lot { count, ql_sum }
    }

    /// Its units by fine band, those that have any, the worst first.
    #[must_use]
    pub fn lots(&self) -> &[Lot] {
        &self.lots
    }

    /// The lots `way` may take, in the order it does.
    pub fn lots_of(&self, way: impl Into<Way>) -> impl Iterator<Item = &Lot> + '_ {
        let way = way.into();
        let mut lots = self.lots[self.span(way)].iter();
        std::iter::from_fn(move || {
            if way.best_first {
                lots.next_back()
            } else {
                lots.next()
            }
        })
    }

    /// The lots whose units `way` may take.
    fn span(&self, way: Way) -> std::ops::Range<usize> {
        let below = |ql: Ql| self.lots.partition_point(|lot| lot.below(ql));
        if way.from == Ql::ZERO && way.to > Ql::MAX {
            return 0..self.lots.len();
        }
        let from = below(way.from);
        from..below(way.to).max(from)
    }

    /// The units of `band`.
    #[must_use]
    pub fn band(&self, band: Band) -> Lot {
        let mut all = Lot::default();
        for lot in &self.lots[self.span(Pick::Only(band).into())] {
            all.put(*lot);
        }
        all
    }

    /// The bands that have units, the worst first.
    pub fn bands(&self) -> impl Iterator<Item = (Band, Lot)> + '_ {
        let mut left = &self.lots[..];
        let all = Band::ALL.into_iter().map(move |band| {
            let next = Band::FROM.get(band.index() + 1);
            let here = left
                .iter()
                .take_while(|lot| next.is_none_or(|to| lot.below(*to)));
            let (mut units, mut n) = (Lot::default(), 0);
            for lot in here {
                units.put(*lot);
                n += 1;
            }
            left = &left[n..];
            (band, units)
        });
        all.filter(|(_, units)| units.count > 0)
    }

    /// How many units `way` may take.
    #[must_use]
    pub fn count_of(&self, way: impl Into<Way>) -> u64 {
        let span = self.span(way.into());
        if span.len() == self.lots.len() {
            return self.count;
        }
        self.lots[span].iter().map(|lot| lot.count).sum()
    }

    /// Puts in `n` units of quality `ql`.
    pub fn put(&mut self, n: u64, ql: Ql) {
        self.put_lot(Lot::of(n, ql));
    }

    /// Puts in the `units`, in the fine band of their average.
    pub fn put_lot(&mut self, units: Lot) {
        if units.count == 0 {
            return;
        }
        let fine = units.ql().fine();
        let lots = Arc::make_mut(&mut self.lots);
        // Most often it is the last put in once more, or near the best.
        match lots.binary_search_by_key(&fine, |lot| lot.ql().fine()) {
            Ok(at) => lots[at].put(units),
            Err(at) => lots.insert(at, units),
        }
        self.count = self.count.saturating_add(units.count);
        self.ql_sum = self.ql_sum.saturating_add(units.ql_sum);
        if self.top > Ql::ZERO {
            self.note(self.top.max(units.ql()));
        }
    }

    /// [`put_lot`](Self::put_lot) in a stack that knows its best unit: `best`
    /// is the best of these.
    pub(crate) fn put_known(&mut self, mut units: Lot, best: Ql) {
        if units.count == 0 {
            return;
        }
        let most = self.best().max(best);
        if best.fine() > units.ql().fine() {
            // It is no unit of the others' fine band: it goes to its own.
            let one = Lot::of(1, best);
            units.count -= 1;
            units.ql_sum = units.ql_sum.saturating_sub(one.ql_sum);
            self.put_lot(one);
        }
        self.put_lot(units);
        self.note(most);
    }

    /// The best unit known: the average of the best fine band where none is known to
    /// be better.
    #[must_use]
    pub fn best(&self) -> Ql {
        self.lots
            .last()
            .map_or(Ql::ZERO, |lot| lot.ql().max(self.top))
    }

    /// The best unit known of `band`.
    #[must_use]
    pub fn best_of(&self, band: Band) -> Ql {
        let span = self.span(Pick::Only(band).into());
        if span.end == self.lots.len() && !span.is_empty() {
            return self.best();
        }
        self.lots[span].last().map_or(Ql::ZERO, Lot::ql)
    }

    /// Notes that the best unit, one of the last lot's, is of quality `best`.
    fn note(&mut self, best: Ql) {
        let better = self.lots.last().is_some_and(|lot| best > lot.ql());
        self.top = if better { best } else { Ql::ZERO };
    }

    /// The units of the lot at `at` but for the best one known, and that one; all of
    /// them and none where it isn't known.
    fn parts(&self, at: usize) -> [Lot; 2] {
        let all = self.lots[at];
        if self.top == Ql::ZERO || at + 1 < self.lots.len() {
            return [all, Lot::default()];
        }
        let top = Lot::of(1, self.top);
        let rest = Lot {
            count: all.count.saturating_sub(1),
            ql_sum: all.ql_sum.saturating_sub(top.ql_sum),
        };
        [rest, top]
    }

    /// Puts in all of `other`, each unit in its fine band; locked if either was. The
    /// bank's own stacks join by [`Bank::join`], which keeps the best unit known.
    pub fn join(&mut self, other: &Stack) {
        if self.lots.is_empty() {
            let locked = self.locked;
            *self = other.clone();
            self.locked |= locked;
            self.top = Ql::ZERO;
            return;
        }
        for units in other.lots.iter() {
            self.put_lot(*units);
        }
        self.locked |= other.locked;
    }

    /// [`join`](Self::join), and the best unit of both is known.
    pub(crate) fn join_known(&mut self, other: &Stack) {
        let best = self.best().max(other.best());
        self.join(other);
        self.note(best);
    }

    /// Takes out `n` units (at most all of them), the best first, and says
    /// their average quality.
    pub fn take(&mut self, n: u64) -> Ql {
        self.take_as(n, Pick::Best).ql()
    }

    /// Takes out `n` units (at most what `way` may take) and says what they
    /// were.
    pub fn take_as(&mut self, n: u64, way: impl Into<Way>) -> Lot {
        let mut out = Lot::default();
        for lot in self.take_lots(n, way) {
            out.put(lot);
        }
        out
    }

    /// [`take_as`](Self::take_as), each fine band's by itself, in the order they
    /// are taken. The best unit known is a lot of its own: the first to go with the
    /// best first, else the last.
    pub fn take_lots(&mut self, n: u64, way: impl Into<Way>) -> Vec<Lot> {
        self.take_lots_of(n, way, |_| true)
    }

    /// [`take_lots`](Self::take_lots) of only the units whose quality `may` go, by
    /// the average of their fine band; the best one known by its own.
    pub fn take_lots_of(
        &mut self,
        n: u64,
        way: impl Into<Way>,
        may: impl Fn(Ql) -> bool,
    ) -> Vec<Lot> {
        let way = way.into();
        let mut gone: Vec<(usize, Lot)> = Vec::new();
        let mut best = self.best();
        self.walk(n, way, may, |at, top, lot| {
            gone.push((at, lot));
            if top {
                best = Ql::ZERO;
            }
        });
        if gone.is_empty() {
            return Vec::new();
        }
        let ends = [gone[0].0, gone[gone.len() - 1].0];
        let (first, last) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let lots = Arc::make_mut(&mut self.lots);
        for (at, lot) in &gone {
            let own = &mut lots[*at];
            own.count -= lot.count;
            own.ql_sum -= lot.ql_sum;
        }
        if self.count == u64::MAX || self.ql_sum == u64::MAX {
            // They stand at their cap, and the lots may come to more: added up anew.
            let mut all = Lot::default();
            for lot in lots.iter() {
                all.put(*lot);
            }
            (self.count, self.ql_sum) = (all.count, all.ql_sum);
        } else {
            for (_, lot) in &gone {
                self.count -= lot.count;
                self.ql_sum -= lot.ql_sum;
            }
        }
        let whole = last + 1 == lots.len();
        // What is left between the two ends moves together once.
        let mut at = first;
        for i in first..=last {
            if lots[i].count > 0 {
                lots[at] = lots[i];
                at += 1;
            }
        }
        lots.drain(at..=last);
        // The average of what is left of a lot of mixed units can reach the next.
        let near = first.saturating_sub(1)..(at + 1).min(lots.len());
        if !lots[near].is_sorted_by(|a, b| a.ql().fine() < b.ql().fine()) {
            for lot in std::mem::take(lots) {
                match lots.binary_search_by_key(&lot.ql().fine(), |own| own.ql().fine()) {
                    Ok(at) => lots[at].put(lot),
                    Err(at) => lots.insert(at, lot),
                }
            }
        }
        if self.top > Ql::ZERO && whole {
            self.note(best);
        }
        gone.into_iter().map(|(_, lot)| lot).collect()
    }

    /// What [`take_lots_of`](Self::take_lots_of) would take.
    #[must_use]
    pub fn first(&self, n: u64, way: impl Into<Way>, may: impl Fn(Ql) -> bool) -> Vec<Lot> {
        let mut lots = Vec::new();
        self.walk(n, way.into(), may, |_, _, lot| lots.push(lot));
        lots
    }

    /// Goes over the `n` units `way` takes first of those that `may` go: says the
    /// place of each lot, whether it is the best unit known, and what goes of it.
    fn walk(
        &self,
        n: u64,
        way: Way,
        may: impl Fn(Ql) -> bool,
        mut goes: impl FnMut(usize, bool, Lot),
    ) {
        let mut left = n;
        let mut of = |at: usize| {
            let [rest, top] = self.parts(at);
            let mut both = [(false, rest), (true, top)];
            if way.best_first {
                both.reverse();
            }
            for (top, mut lot) in both {
                if left > 0 && lot.count > 0 && may(lot.ql()) {
                    let out = lot.take(left);
                    left -= out.count;
                    goes(at, top, out);
                }
            }
            left > 0
        };
        let mut span = self.span(way);
        if way.best_first {
            span.rev().all(&mut of);
        } else {
            span.all(&mut of);
        }
    }

    /// How many units are in fine bands whose average is below `ql`; the best one
    /// known counts by its own quality.
    #[must_use]
    pub fn count_below(&self, ql: Ql) -> u64 {
        self.count_if(|own| own < ql)
    }

    /// How many units are of a quality that `may`, told as in
    /// [`take_lots_of`](Self::take_lots_of).
    #[must_use]
    pub fn count_if(&self, may: impl Fn(Ql) -> bool) -> u64 {
        self.count_where(Pick::Worst, may)
    }

    /// [`count_if`](Self::count_if) of what `way` may take.
    #[must_use]
    pub fn count_where(&self, way: impl Into<Way>, may: impl Fn(Ql) -> bool) -> u64 {
        let mut all = 0;
        self.walk(u64::MAX, way.into(), may, |_, _, lot| all += lot.count);
        all
    }

    /// The average quality of the `n` units `way` takes first; `None` when it
    /// may not take as many.
    #[must_use]
    pub fn peek(&self, n: u64, way: impl Into<Way>) -> Option<Ql> {
        let mut all = Lot::default();
        self.walk(n, way.into(), |_| true, |_, _, lot| all.put(lot));
        (all.count == n).then(|| all.ql())
    }

    /// [`peek`](Self::peek) for an input that asks for `min_ql`, and how the
    /// units are taken then: as `pick` says, but where the worst are too poor,
    /// from the worst that will do. None of a locked stack: work never
    /// uses up what is.
    #[must_use]
    pub fn offers(&self, (n, min_ql): (u64, Option<Ql>), pick: Pick) -> Option<(Ql, Way)> {
        if self.locked {
            return None;
        }
        let min = min_ql.unwrap_or(Ql::ZERO);
        let will_do = |way: Way| {
            let ql = self.peek(n, way).filter(|ql| *ql >= min)?;
            Some((ql, way))
        };
        let way = Way::from(pick);
        let as_said = will_do(way);
        if as_said.is_some() || way.best_first || min_ql.is_none() {
            return as_said;
        }
        // The higher they start, the better they are: the lowest start that will do.
        let span = self.span(way);
        let starts = |at: usize| Way {
            from: self.lots[at].ql(),
            ..way
        };
        let (mut low, mut high) = (span.start, span.end);
        while low < high {
            let mid = low.midpoint(high);
            let poor = self.peek(n, starts(mid)).is_some_and(|ql| ql < min);
            if poor {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let good = (low < span.end).then(|| will_do(starts(low))).flatten();
        let best = Way {
            best_first: true,
            ..way
        };
        good.or_else(|| will_do(best))
    }

    /// The best unit it knows to be better than the last of its lots says.
    #[must_use]
    pub fn top(&self) -> Option<Ql> {
        Some(self.top).filter(|top| *top > Ql::ZERO)
    }

    /// The stack of the units `whole` that is made of `lots`: all in the fine band of
    /// their average when there are none, or when they don't add up. A `top` that
    /// can't be among the best of them is left out.
    #[must_use]
    pub fn of_lots(whole: Lot, lots: &[Lot], top: Ql) -> Stack {
        let mut stack = Stack::default();
        for lot in lots {
            stack.put_lot(*lot);
        }
        if stack.all() != whole {
            stack = Stack::default();
            stack.put_lot(whole);
        }
        let Some(last) = stack.lots.last() else {
            return stack;
        };
        let fine = last.ql().fine();
        if last.count > 1 && top.fine() == fine && top > last.ql() {
            let mut one = stack.clone();
            one.note(top);
            let [rest, _] = one.parts(one.lots.len() - 1);
            if rest.ql().fine() == fine {
                return one;
            }
        }
        stack
    }

    /// The stack of `count` units and quality `ql_sum` of a save from before the fine
    /// bands: `rows` are its six bands, `(band, count, ql_sum)`, each now a lot at its
    /// average, and `tops` the best unit known of one, now a lot of its own or, in the
    /// best lot, known beside the rest.
    /// Nothing is lost or gained: all are in one lot when the rows don't add up.
    #[must_use]
    pub fn of_bands(whole: Lot, rows: &[(u8, u64, u64)], tops: &[(u8, u32)]) -> Stack {
        let one = [(whole.ql().band().0, whole.count, whole.ql_sum)];
        let sum = |rows: &[(u8, u64, u64)]| {
            let mut all = Lot::default();
            for &(_, count, ql_sum) in rows {
                all.put(Lot { count, ql_sum });
            }
            all
        };
        let rows = if sum(rows) == whole { rows } else { &one };
        let (mut stack, mut best) = (Stack::default(), Ql::ZERO);
        for &(band, count, ql_sum) in rows {
            let mut rest = Lot { count, ql_sum };
            let (own, at) = (rest.ql(), Band(band));
            let known = tops.iter().find(|(of, _)| *of == band);
            if let Some(&(_, top)) = known.filter(|(_, top)| *top > own.0 && count > 1) {
                let less = Lot {
                    count: count - 1,
                    ql_sum: ql_sum.saturating_sub(top.into()),
                };
                if Ql(top).band() == at && less.ql().band() == at {
                    stack.put(1, Ql(top));
                    best = best.max(Ql(top));
                    rest = less;
                }
            }
            stack.put_lot(rest);
        }
        if stack
            .lots
            .last()
            .is_some_and(|lot| lot.ql().fine() == best.fine())
        {
            stack.note(best);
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
    /// A new, common `item` of quality `ql`, rounded down to a hundredth.
    #[must_use]
    pub fn new(item: ItemId, ql: Ql) -> Instance {
        let ql = ql.to_hundredth();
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

    /// Whether it has nothing to remember but its item, rarity and quality, so
    /// that it may be counted with others alike (`super::singles`).
    #[must_use]
    pub fn is_plain(&self) -> bool {
        let as_made = self.best == self.ql && self.used == 0 && self.pass.is_none();
        as_made && !self.locked && self.enchants.is_empty()
    }

    /// The quality use has taken since it was at its best.
    #[must_use]
    pub const fn lost(&self) -> Ql {
        self.best.sub_floor(self.ql)
    }
}

impl Bank {
    /// Whether units of `key` take a slot: neither the pantry's do nor rare ones.
    #[must_use]
    pub fn takes_slot(content: &Content, key: StackKey) -> bool {
        key.is_plain() && !content.in_pantry(key.item)
    }

    /// Slots in use: every stack kept (empty locked ones too) but the pantry's and
    /// rare ones.
    /// What is in bundles sits with its own stack, or in the slot that stack would
    /// have. Single things (tools, weapons, armor and their parts) take none.
    #[must_use]
    pub fn used(&self, content: &Content) -> u16 {
        let slotted = |key: &StackKey| Bank::takes_slot(content, *key);
        let stacks = self.stacks.keys().filter(|key| slotted(key));
        let alone = self.bundles.iter().filter(|(key, piles)| {
            let stacks = piles.iter().any(|pile| pile.units.count > 0);
            stacks && !self.stacks.contains_key(key) && slotted(key)
        });
        let n = stacks.count().saturating_add(alone.count());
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

    /// Whether units of `key` fit: they take no slot, their stack is
    /// kept already, or a slot is free.
    #[must_use]
    pub fn has_room_for(&self, content: &Content, key: StackKey) -> bool {
        self.has_place(content, key) || self.free(content) > 0
    }

    /// Whether units of `key` need no slot of their own: they take none, or their
    /// stack is kept already.
    pub(crate) fn has_place(&self, content: &Content, key: StackKey) -> bool {
        !Bank::takes_slot(content, key)
            || self.stacks.contains_key(&key)
            || self.bundles.contains_key(&key)
    }

    /// Whether all of `units` fit together, each in the tier its quality says.
    #[must_use]
    pub fn has_room_for_all(
        &self,
        content: &Content,
        units: impl IntoIterator<Item = (StackKey, Lot)>,
    ) -> bool {
        let new: BTreeSet<StackKey> = units
            .into_iter()
            .map(|(key, lot)| StackKey {
                tier: self.tier_of(key.item, lot.ql()),
                ..key
            })
            .filter(|key| !self.has_place(content, *key))
            .collect();
        self.has_slots(content, new.len() as u64)
    }

    /// Whether `n` more slots are free. None always are, even in a bank over
    /// full (one of an old save whose items the bank now keeps).
    #[must_use]
    pub fn has_slots(&self, content: &Content, n: u64) -> bool {
        n == 0 || u64::from(self.used(content)).saturating_add(n) <= u64::from(self.room(content))
    }

    /// The stack of `key`, if kept.
    #[must_use]
    pub fn stack(&self, key: StackKey) -> Option<&Stack> {
        self.stacks.get(&key)
    }

    /// The stacks of `item`, of every rarity and tier.
    pub fn stacks_of(&self, item: ItemId) -> impl Iterator<Item = (StackKey, &Stack)> + '_ {
        let last = StackKey {
            item,
            rarity: Rarity::Fantastic,
            tier: u8::MAX,
        };
        let stacks = self.stacks.range(StackKey::common(item)..=last);
        stacks.map(|(key, stack)| (*key, stack))
    }

    /// The stacks of all of `items`; of items in ascending order, by their keys.
    pub fn stacks_of_all<'a>(
        &'a self,
        items: impl IntoIterator<Item = &'a ItemId, IntoIter: 'a>,
    ) -> impl Iterator<Item = (StackKey, &'a Stack)> + 'a {
        let items = items.into_iter();
        items.flat_map(|&item| self.stacks_of(item))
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
        let ql_sum = n.saturating_mul(u64::from(ql.0));
        self.put_lot(key, Lot { count: n, ql_sum });
        key
    }

    /// Puts the `units` in the stack of `key`. The caller checked the room.
    pub fn put_lot(&mut self, key: StackKey, units: Lot) {
        let stack = self.stacks.entry(key).or_default();
        if self.best_known.contains(&key.item) {
            stack.put_known(units, units.ql());
        } else {
            stack.put_lot(units);
        }
    }

    /// Puts all of `other` in the stack of `key`, each unit in its band; locked
    /// if either was.
    pub fn join(&mut self, key: StackKey, other: &Stack) {
        let stack = self.stacks.entry(key).or_default();
        if !self.best_known.contains(&key.item) {
            stack.join(other);
            return;
        }
        stack.join_known(other);
    }

    /// Takes `n` units from the stack of `key`, the best first, and says their
    /// average quality; an emptied stack goes unless it is locked.
    pub fn take(&mut self, key: StackKey, n: u64) -> Ql {
        self.take_as(key, n, Pick::Best).ql()
    }

    /// Takes `n` units from the stack of `key` (at most what `way` may take)
    /// and says what they were; an emptied stack goes unless it is locked.
    pub fn take_as(&mut self, key: StackKey, n: u64, way: impl Into<Way>) -> Lot {
        let mut units = Lot::default();
        for lot in self.take_lots_of(key, n, way, |_| true) {
            units.put(lot);
        }
        units
    }

    /// Takes `n` units from the stack of `key` as [`Stack::take_lots_of`] does; an
    /// emptied stack goes unless it is locked.
    pub fn take_lots_of(
        &mut self,
        key: StackKey,
        n: u64,
        way: impl Into<Way>,
        may: impl Fn(Ql) -> bool,
    ) -> Vec<Lot> {
        let Some(stack) = self.stacks.get_mut(&key) else {
            return Vec::new();
        };
        let units = stack.take_lots_of(n, way, may);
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
        let singles = self.instances.of(item);
        let singles = singles.filter(|(_, i)| i.rarity == Rarity::Common);
        units.saturating_add(singles.count() as u64)
    }

    /// Whether the bank owns any unit or instance of `item`, rare ones too.
    #[must_use]
    pub fn owns(&self, item: ItemId) -> bool {
        self.stacks_of(item).any(|(_, s)| s.count > 0)
            || self.instances.of(item).next().is_some()
            || self.bundles.keys().any(|key| key.item == item)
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
    ) -> Option<(StackKey, Way)> {
        choose(self.stacks_of(item), asks, pick)
    }

    /// The plain stack an input of `count` units by a tag takes from, of what its
    /// `rule` lets it use: the `pinned` stack when it qualifies, else the highest quality of the units
    /// it would take, then the lowest `ItemId` (then the lowest key).
    #[must_use]
    pub fn pick_tag(
        &self,
        rule: &Rule<'_>,
        count: u64,
        min_ql: Option<Ql>,
        pinned: Option<StackKey>,
    ) -> Option<StackKey> {
        let found = self.pick_tag_as(rule, (count, min_ql), pinned, Pick::Best);
        found.map(|(key, _)| key)
    }

    /// [`pick_tag`](Self::pick_tag) for a craft that takes its units as `pick`
    /// says: with the worst first, the stack whose worst are the lowest.
    #[must_use]
    pub fn pick_tag_as(
        &self,
        rule: &Rule<'_>,
        asks: (u64, Option<Ql>),
        pinned: Option<StackKey>,
        pick: Pick,
    ) -> Option<(StackKey, Way)> {
        if let Some(pin) = pinned
            && pin.is_plain()
            && rule.fits(pin.item)
            && let Some((_, way)) = self.stack(pin).and_then(|s| s.offers(asks, pick))
        {
            return Some((pin, way));
        }
        let held = self.stacks.iter().filter(|(key, _)| rule.may(key.item));
        choose(held.map(|(key, stack)| (*key, stack)), asks, pick)
    }

    /// The plain stack a gathering's input of `count` units by a tag takes from, of
    /// what its `rule` lets it use, whose quality changes nothing it brings: the item worth least, then
    /// its lowest quality, then the lowest key. Its units go the worst first
    /// ([`Pick::Worst`]).
    #[must_use]
    pub fn pick_plainest(
        &self,
        content: &Content,
        rule: &Rule<'_>,
        count: u64,
    ) -> Option<StackKey> {
        let held = self.stacks.iter();
        held.filter(|(key, s)| key.is_plain() && s.count >= count && !s.locked)
            .filter(|(key, _)| rule.may(key.item))
            .min_by_key(|(key, s)| {
                let ql = s.peek(count, Pick::Worst);
                (content.items.get(key.item).value, ql, **key)
            })
            .map(|(key, _)| *key)
    }

    /// The average quality of the `count` units of `key` that `way` takes
    /// first; 0 when it may not take as many.
    #[must_use]
    pub fn peek(&self, key: StackKey, count: u64, way: impl Into<Way>) -> Ql {
        let stack = self.stack(key).and_then(|s| s.peek(count, way));
        stack.unwrap_or(Ql::ZERO)
    }
}

/// Of the plain stacks among `held`, in the order of their keys, that offer what an
/// input `asks` for, the highest quality of those units (the lowest, with the worst
/// first), then the lowest key (whose first part is the item).
fn choose<'a>(
    held: impl Iterator<Item = (StackKey, &'a Stack)>,
    asks: (u64, Option<Ql>),
    pick: Pick,
) -> Option<(StackKey, Way)> {
    let mut found: Option<(StackKey, Way, Ql)> = None;
    for (key, stack) in held.filter(|(key, _)| key.is_plain()) {
        let Some((ql, way)) = stack.offers(asks, pick) else {
            continue;
        };
        // Keys come in ascending order: only a strictly better one
        // replaces the one found first.
        let better = |than: Ql| match pick {
            Pick::Best => ql > than,
            Pick::Worst | Pick::Only(_) => ql < than,
        };
        if found.is_none_or(|(_, _, than)| better(than)) {
            found = Some((key, way, ql));
        }
    }
    found.map(|(key, way, _)| (key, way))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::InstanceId;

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
    fn room_counts_stacks_and_no_single_things() {
        let mut bank = Bank {
            slots: 1,
            ..Bank::default()
        };
        let none = Content::default();
        let a = bank.put(ItemId(0), Rarity::Common, 5, Ql(100_000));
        assert!(bank.has_room_for(&none, a));
        assert!(!bank.has_room_for(&none, StackKey::common(ItemId(1))));
        bank.slots = 2;
        bank.instances
            .insert(InstanceId(0), Instance::new(ItemId(2), Ql(200_000)));
        assert_eq!(bank.used(&none), 1, "a single thing takes no slot");
        assert!(bank.has_room_for(&none, StackKey::common(ItemId(1))));
        bank.slots = 1;
        assert!(bank.has_room_for(&none, a), "a kept stack always has room");
        assert!(!bank.has_room_for(&none, StackKey::common(ItemId(1))));
        bank.take(a, 5);
        assert_eq!(bank.used(&none), 0, "an emptied stack goes");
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
    fn the_worst_that_will_do_are_offered_together() {
        let s = stack(&[(4, 200_000), (4, 300_000), (4, 400_000), (4, 500_000)]);
        let offers = |n, min: u32, pick| {
            let (ql, way) = s.offers((n, Some(Ql(min))), pick)?;
            let mut left = s.clone();
            assert_eq!(left.take_as(n, way).ql(), ql, "what is offered is taken");
            Some(ql.0)
        };
        assert_eq!(offers(4, 100_000, Pick::Worst), Some(200_000));
        // Not the 20s, though the best of all would do as well.
        assert_eq!(offers(4, 250_000, Pick::Worst), Some(300_000));
        // From the 30s on, 6 are 33.3 on average, from the 40s 43.3.
        assert_eq!(offers(6, 330_000, Pick::Worst), Some(333_333));
        assert_eq!(offers(6, 340_000, Pick::Worst), Some(433_333));
        // From the 50s on there are 4: the best 8 are 45.
        assert_eq!(offers(8, 450_000, Pick::Worst), Some(450_000));
        assert_eq!(offers(8, 450_001, Pick::Worst), None);
        assert_eq!(offers(4, 100_000, Pick::Best), Some(500_000));
        // One group is taken as the worst are, and never another's.
        let one = Pick::Only(Ql(400_000).band());
        assert_eq!(offers(4, 350_000, one), Some(400_000));
        assert_eq!(offers(4, 590_000, one), None);
    }

    #[test]
    fn units_a_point_apart_are_told_apart() {
        let point = Fine::STEP;
        let mut s = stack(&[(1, 10 * point), (2, 11 * point - 1), (3, 11 * point)]);
        assert_eq!(s.lots().len(), 2);
        assert_eq!(s.take_lots(3, Pick::Best), [Lot::of(3, Ql(11 * point))]);
        assert_eq!(s.lots().len(), 1);
        assert_eq!((s.count, s.ql_sum), (3, u64::from(32 * point - 2)));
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
