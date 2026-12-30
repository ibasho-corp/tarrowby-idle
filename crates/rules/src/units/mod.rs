//! Decimal fixed-point units (`docs/architecture.md` §5): every number in
//! the rules is an integer at a fixed decimal scale, so no float ever
//! decides a result. Content writes them as text (`dec`), curves map one
//! to another (`curve`), and products floor once (`mul_div`, `apply_mults`).

use serde::{Deserialize, Serialize};

pub mod curve;
pub mod dec;

pub use curve::Curve;
pub use dec::{Dec, DecError, SDec, Scaled};

/// Declares unit newtypes over one integer, serialized as that integer.
macro_rules! scaled {
    ($($(#[$doc:meta])* $name:ident($raw:ty);)*) => {
        $(
            $(#[$doc])*
            #[derive(
                Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize,
                Deserialize,
            )]
            #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
            #[serde(transparent)]
            pub struct $name(pub $raw);
        )*
    };
}

scaled! {
    /// Skill and characteristic points, in millionths: 0..=100.
    Pts(u32);
    /// Quality, nutrition, the character's wounds, faith, favor, a blow's
    /// damage: ten-thousandths, 0..=100.
    Ql(u32);
    /// A creature's wounds: ten-thousandths, as many as it takes.
    Wounds(u32);
    /// Enchant power: ten-thousandths, may pass 100 (at most 200).
    Power(u32);
    /// A probability in parts per billion: `Chance::ONE` is certain.
    Chance(u32);
    /// A multiplier in ten-thousandths: `Mult::ONE` is x1.0.
    Mult(u32);
    /// How content writes the wounds that kill a creature: ten-thousandths,
    /// as [`Ql`] keeps them, past 100.
    Health(u32);
    /// Time in engine steps (60 a second).
    Steps(u64);
    /// Weight in grams.
    Grams(u32);
    /// Money in the smallest coin: 100 copper = 1 silver, 100 silver = 1
    /// gold. What is in a purse, paid or got, always whole.
    Coins(u64);
    /// What a thing is worth, in hundredths of a copper: finer than any coin, so
    /// that a nail has a price. Never paid as it is: goods are sold together until
    /// they come to whole copper (`trade`, ADR-0018).
    Worth(u64);
}

impl Worth {
    /// The hundredths of a copper.
    pub const SCALE: u64 = 100;

    /// The whole copper in it: what a buyer pays.
    #[must_use]
    pub const fn copper(self) -> Coins {
        Coins(self.0 / Self::SCALE)
    }

    /// The least whole copper that covers it: what a seller asks.
    #[must_use]
    pub const fn copper_up(self) -> Coins {
        Coins(self.0.div_ceil(Self::SCALE))
    }

    /// The nearest whole copper, and one at least for what is worth anything.
    #[must_use]
    pub const fn copper_near(self) -> Coins {
        let near = self.0.saturating_add(Self::SCALE / 2) / Self::SCALE;
        Coins(if near == 0 && self.0 > 0 { 1 } else { near })
    }

    /// `coins` as worth.
    #[must_use]
    pub const fn of(coins: Coins) -> Worth {
        Worth(coins.0.saturating_mul(Self::SCALE))
    }
}

impl Pts {
    /// Raw units in one point.
    pub const SCALE: u32 = 1_000_000;
    /// No points.
    pub const ZERO: Pts = Pts(0);
    /// One point.
    pub const ONE: Pts = Pts(Self::SCALE);
    /// The most a skill or characteristic holds: 100 points.
    pub const MAX: Pts = Pts(100 * Self::SCALE);

    /// `whole` points, at most `MAX`.
    #[must_use]
    pub const fn points(whole: u32) -> Pts {
        if whole >= 100 {
            Self::MAX
        } else {
            Pts(whole * Self::SCALE)
        }
    }

    /// The whole part: what unlocks key off.
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "guarded: at most 255")]
    pub const fn whole(self) -> u8 {
        let whole = self.0 / Self::SCALE;
        if whole > 255 { 255 } else { whole as u8 }
    }

    /// `self + by`, never above `MAX`.
    #[must_use]
    pub fn add_capped(self, by: Pts) -> Pts {
        Pts(self.0.saturating_add(by.0).min(Self::MAX.0))
    }

    /// `self - other` in millionths of a point.
    #[must_use]
    pub fn diff(self, other: Pts) -> i64 {
        i64::from(self.0) - i64::from(other.0)
    }
}

impl Ql {
    /// Raw units in one quality point.
    pub const SCALE: u32 = 10_000;
    /// Raw units in a hundredth of a point, which a new single thing's quality is
    /// rounded down to.
    pub const HUNDREDTH: u32 = Self::SCALE / 100;
    /// Quality 0.
    pub const ZERO: Ql = Ql(0);
    /// The most: quality 100.
    pub const MAX: Ql = Ql(100 * Self::SCALE);
    /// The least an item is made at: quality 1.
    pub const MIN_MADE: Ql = Ql(Self::SCALE);

    /// It rounded down to a hundredth.
    #[must_use]
    pub const fn to_hundredth(self) -> Ql {
        Ql(self.0 - self.0 % Self::HUNDREDTH)
    }

    /// `self + by`, never above `MAX`.
    #[must_use]
    pub fn add_capped(self, by: Ql) -> Ql {
        Ql(self.0.saturating_add(by.0).min(Self::MAX.0))
    }

    /// `self - by`, never below 0.
    #[must_use]
    pub const fn sub_floor(self, by: Ql) -> Ql {
        Ql(self.0.saturating_sub(by.0))
    }

    /// The band it is in.
    #[must_use]
    pub fn band(self) -> Band {
        let above = Band::FROM.iter().skip(1).filter(|&&from| self >= from);
        Band(u8::try_from(above.count()).unwrap_or(0))
    }
}

/// How many quality bands there are.
pub const BANDS: usize = 6;

/// A quality band, 0 to 5: the steps quality is told apart by in color on
/// the screens and in what a player picks of a stack.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Band(pub u8);

impl Band {
    /// Every band, the worst first.
    pub const ALL: [Band; BANDS] = [Band(0), Band(1), Band(2), Band(3), Band(4), Band(5)];
    /// The least quality of each.
    pub const FROM: [Ql; BANDS] = [
        Ql(0),
        Ql(20 * Ql::SCALE),
        Ql(40 * Ql::SCALE),
        Ql(60 * Ql::SCALE),
        Ql(80 * Ql::SCALE),
        Ql(95 * Ql::SCALE),
    ];

    /// Its place in [`Band::ALL`]: the last for a number past them.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0).min(BANDS - 1)
    }

    /// Its whole points of quality, from and to: `(20, 39)`, and `(95, 100)`.
    #[must_use]
    pub fn points(self) -> (u32, u32) {
        let next = Band::FROM.get(self.index() + 1);
        let to = next.map_or(100, |ql| ql.0 / Ql::SCALE - 1);
        (Band::FROM[self.index()].0 / Ql::SCALE, to)
    }
}

/// A fine band of quality, by its number from 0 up: what a stack of the bank tells its
/// units apart by. A [`Band`] is many of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fine(pub u32);

impl Fine {
    /// How much quality one spans, raw (ADR-0021). It divides a whole point.
    pub const STEP: u32 = Ql::SCALE;
}

impl Ql {
    /// The fine band it is in.
    #[must_use]
    pub const fn fine(self) -> Fine {
        Fine(self.0 / Fine::STEP)
    }
}

impl Wounds {
    /// Raw units in one wound.
    pub const SCALE: u32 = 10_000;
    /// Unhurt.
    pub const ZERO: Wounds = Wounds(0);

    /// `self` and the damage `by`, saturating.
    #[must_use]
    pub const fn hurt(self, by: Ql) -> Wounds {
        Wounds(self.0.saturating_add(by.0))
    }

    /// `self` without `healed`, not below none.
    #[must_use]
    pub const fn less(self, healed: Wounds) -> Wounds {
        Wounds(self.0.saturating_sub(healed.0))
    }
}

impl From<Ql> for Wounds {
    fn from(ql: Ql) -> Wounds {
        Wounds(ql.0)
    }
}

impl Power {
    /// Raw units in one power point.
    pub const SCALE: u32 = 10_000;
    /// The most: power 200.
    pub const MAX: Power = Power(200 * Self::SCALE);
}

impl Chance {
    /// Never.
    pub const ZERO: Chance = Chance(0);
    /// Certain.
    pub const ONE: Chance = Chance(1_000_000_000);
}

impl Mult {
    /// Raw units in x1.0.
    pub const SCALE: u32 = 10_000;
    /// x0.
    pub const ZERO: Mult = Mult(0);
    /// x1.0.
    pub const ONE: Mult = Mult(Self::SCALE);

    /// `x` times this multiplier, floored.
    #[must_use]
    pub const fn apply(self, x: u64) -> u64 {
        mul_div(x, self.0 as u64, Self::SCALE as u64)
    }

    /// This multiplier, then `o`: their product, floored once, at most
    /// `u32::MAX` raw.
    #[must_use]
    pub fn then(self, o: Mult) -> Mult {
        let raw = mul_div(u64::from(self.0), u64::from(o.0), u64::from(Self::SCALE));
        Mult(u32::try_from(raw).unwrap_or(u32::MAX))
    }
}

impl Steps {
    /// Engine steps in one second.
    pub const PER_SECOND: u64 = 60;

    /// `s` seconds, saturating.
    #[must_use]
    pub const fn secs(s: u64) -> Steps {
        Steps(s.saturating_mul(Self::PER_SECOND))
    }

    /// `n` steps later, saturating.
    #[must_use]
    pub const fn plus(self, n: u64) -> Steps {
        Steps(self.0.saturating_add(n))
    }

    /// The count as a `u32` (a clock's length or an `Advance`), at most
    /// `u32::MAX`.
    #[must_use]
    pub fn clamp_u32(self) -> u32 {
        u32::try_from(self.0).unwrap_or(u32::MAX)
    }
}

/// `floor(a * b / d)` through `u128`; saturates at `u64::MAX`; `d == 0`
/// gives 0.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "guarded: at most u64::MAX")]
pub const fn mul_div(a: u64, b: u64, d: u64) -> u64 {
    if d == 0 {
        return 0;
    }
    let q = (a as u128 * b as u128) / d as u128;
    if q > u64::MAX as u128 {
        u64::MAX
    } else {
        q as u64
    }
}

/// `x` times every multiplier, with one floor at the end: the product is
/// kept exact in a `u128` and divided by `10_000^n` once. Only when it
/// would pass `u128` (more than three huge multipliers) is the product so
/// far floored first, so the result stays deterministic. Saturates at
/// `u64::MAX`.
#[must_use]
pub fn apply_mults(x: u64, ms: &[Mult]) -> u64 {
    let scale = u128::from(Mult::SCALE);
    let mut num = u128::from(x);
    let mut den: u128 = 1;
    for m in ms {
        let m = u128::from(m.0);
        if let (Some(n), Some(d)) = (num.checked_mul(m), den.checked_mul(scale)) {
            num = n;
            den = d;
        } else {
            num = (num / den).saturating_mul(m);
            den = scale;
        }
    }
    u64::try_from(num / den).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_div_floors_saturates_and_survives_zero() {
        assert_eq!(mul_div(7, 3, 2), 10);
        assert_eq!(mul_div(0, u64::MAX, 3), 0);
        assert_eq!(mul_div(u64::MAX, u64::MAX, 1), u64::MAX);
        assert_eq!(mul_div(u64::MAX, u64::MAX, u64::MAX), u64::MAX);
        assert_eq!(mul_div(u64::MAX, 2, 4), u64::MAX / 2);
        assert_eq!(mul_div(5, 5, 0), 0);
    }

    #[test]
    fn apply_mults_floors_once() {
        assert_eq!(apply_mults(100, &[]), 100);
        assert_eq!(apply_mults(0, &[Mult(30_000)]), 0);
        // 10 x 1.05 x 1.05 = 11.025: one floor gives 11, two would give 10.
        assert_eq!(apply_mults(10, &[Mult(10_500), Mult(10_500)]), 11);
        // 3 x 0.5 x 3 = 4.5: floored at the end, 4 (floored early, 3).
        assert_eq!(apply_mults(3, &[Mult(5_000), Mult(30_000)]), 4);
        assert_eq!(apply_mults(1_000, &[Mult::ZERO, Mult(u32::MAX)]), 0);
    }

    #[test]
    fn apply_mults_saturates_and_stays_exact_with_many_ones() {
        assert_eq!(apply_mults(u64::MAX, &[Mult(u32::MAX)]), u64::MAX);
        assert_eq!(apply_mults(u64::MAX, &[Mult::ONE; 12]), u64::MAX);
        assert_eq!(apply_mults(123_456_789, &[Mult::ONE; 12]), 123_456_789);
        assert_eq!(apply_mults(u64::MAX, &[Mult(u32::MAX); 6]), u64::MAX);
    }

    #[test]
    fn mult_apply_and_then() {
        assert_eq!(Mult(15_000).apply(10), 15);
        assert_eq!(Mult(5_000).apply(3), 1);
        assert_eq!(Mult(15_000).then(Mult(15_000)), Mult(22_500));
        assert_eq!(Mult(u32::MAX).then(Mult(u32::MAX)), Mult(u32::MAX));
        assert_eq!(Mult::ONE.then(Mult(12_345)), Mult(12_345));
    }

    #[test]
    fn points_whole_and_caps() {
        assert_eq!(Pts::points(23), Pts(23_000_000));
        assert_eq!(Pts::points(250), Pts::MAX);
        assert_eq!(Pts(23_999_999).whole(), 23);
        assert_eq!(Pts::MAX.whole(), 100);
        assert_eq!(Pts(u32::MAX).whole(), 255);
        assert_eq!(Pts(99_500_000).add_capped(Pts::ONE), Pts::MAX);
        assert_eq!(Pts(1).diff(Pts(3)), -2);
        assert_eq!(Ql(990_000).add_capped(Ql(20_000)), Ql::MAX);
        assert_eq!(Ql(5).sub_floor(Ql(9)), Ql::ZERO);
    }

    #[test]
    fn steps() {
        assert_eq!(Steps::secs(6), Steps(360));
        assert_eq!(Steps::secs(u64::MAX), Steps(u64::MAX));
        assert_eq!(Steps(10).plus(5), Steps(15));
        assert_eq!(Steps(u64::MAX).plus(1), Steps(u64::MAX));
        assert_eq!(Steps(u64::MAX).clamp_u32(), u32::MAX);
        assert_eq!(Steps(7).clamp_u32(), 7);
    }
}
