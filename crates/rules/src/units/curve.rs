//! Piecewise-linear integer curves (`docs/architecture.md` §5): written in
//! content as `[("x", "y"), ...]` at X's and Y's scales, x strictly
//! ascending, linear between points with one floor, flat beyond the ends.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{self, Deserializer};

use super::dec::{SDec, Scaled};

/// A curve from `X` to `Y`, as raw signed values at their scales.
#[derive(Debug)]
pub struct Curve<X: Scaled, Y: Scaled> {
    points: Vec<(i64, i64)>,
    _units: PhantomData<(X, Y)>,
}

/// Why a curve's points were refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurveError {
    /// No points.
    Empty,
    /// The x of this point (counted from 0) is not above the one before.
    NotAscending(usize),
    /// A value past `±LIMIT`.
    OutOfRange,
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CurveError::Empty => f.write_str("a curve needs at least one point"),
            CurveError::OutOfRange => f.write_str("a curve's values must stay within ±2^62 raw"),
            CurveError::NotAscending(i) => write!(
                f,
                "a curve's points must rise from left to right: point {} is not past the one before it",
                i + 1
            ),
        }
    }
}

impl std::error::Error for CurveError {}

impl<X: Scaled, Y: Scaled> Curve<X, Y> {
    /// The largest raw value a point holds, either sign: products of two
    /// differences then fit in an `i128`.
    pub const LIMIT: i64 = 1 << 62;

    /// A curve through `points` (raw x, raw y), x strictly ascending, every
    /// value within `±LIMIT`.
    pub fn new(points: Vec<(i64, i64)>) -> Result<Self, CurveError> {
        if points.is_empty() {
            return Err(CurveError::Empty);
        }
        let fits = |v: i64| (-Self::LIMIT..=Self::LIMIT).contains(&v);
        if !points.iter().all(|&(x, y)| fits(x) && fits(y)) {
            return Err(CurveError::OutOfRange);
        }
        if let Some(i) = points.windows(2).position(|w| w[1].0 <= w[0].0) {
            return Err(CurveError::NotAscending(i + 1));
        }
        Ok(Curve {
            points,
            _units: PhantomData,
        })
    }

    /// A flat curve: `y` (clamped to `±LIMIT`) everywhere.
    #[must_use]
    pub fn flat(y: i64) -> Self {
        Curve {
            points: vec![(0, y.clamp(-Self::LIMIT, Self::LIMIT))],
            _units: PhantomData,
        }
    }

    /// The points, raw.
    #[must_use]
    pub fn points(&self) -> &[(i64, i64)] {
        &self.points
    }

    /// The raw y at raw `x`: the first or last point's y beyond the ends,
    /// linear between, floored once (in `i128`: with every value within
    /// `±LIMIT`, nothing overflows).
    #[must_use]
    pub fn at_raw(&self, x: i64) -> i64 {
        let (Some(&first), Some(&last)) = (self.points.first(), self.points.last()) else {
            return 0;
        };
        if x <= first.0 {
            return first.1;
        }
        if x >= last.0 {
            return last.1;
        }
        let i = self.points.partition_point(|p| p.0 <= x);
        let ((x0, y0), (x1, y1)) = (self.points[i - 1], self.points[i]);
        let rise = i128::from(y1) - i128::from(y0);
        let run = i128::from(x1) - i128::from(x0);
        // Nearly always all of it fits half the width, and is many times as fast.
        let narrow = || {
            let up = i64::try_from(rise).ok()?.checked_mul(x.checked_sub(x0)?)?;
            y0.checked_add(up.div_euclid(i64::try_from(run).ok()?))
        };
        if let Some(y) = narrow() {
            return y;
        }
        let y = i128::from(y0) + (rise * (i128::from(x) - i128::from(x0))).div_euclid(run);
        // Between two points y lies between their two y values: it fits.
        i64::try_from(y).unwrap_or(0)
    }

    /// The y at raw `x`, clamped to `0..=Y::MAX_RAW`.
    #[must_use]
    pub fn at(&self, x: i64) -> Y {
        let raw = u64::try_from(self.at_raw(x)).unwrap_or(0);
        Y::from_raw(raw.min(Y::MAX_RAW))
    }

    /// Whether y never falls as x rises, or never rises: for validating
    /// curves declared monotonic.
    #[must_use]
    pub fn is_monotonic(&self) -> bool {
        let pairs = || self.points.windows(2);
        pairs().all(|w| w[1].1 >= w[0].1) || pairs().all(|w| w[1].1 <= w[0].1)
    }
}

impl<X: Scaled, Y: Scaled> Default for Curve<X, Y> {
    /// Zero everywhere.
    fn default() -> Self {
        Curve::flat(0)
    }
}

impl<X: Scaled, Y: Scaled> Clone for Curve<X, Y> {
    fn clone(&self) -> Self {
        Curve {
            points: self.points.clone(),
            _units: PhantomData,
        }
    }
}

impl<X: Scaled, Y: Scaled> PartialEq for Curve<X, Y> {
    fn eq(&self, other: &Self) -> bool {
        self.points == other.points
    }
}

impl<X: Scaled, Y: Scaled> Eq for Curve<X, Y> {}

impl<'de, X: Scaled, Y: Scaled> Deserialize<'de> for Curve<X, Y> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Vec::<(SDec<X>, SDec<Y>)>::deserialize(deserializer)?;
        Curve::new(raw.into_iter().map(|(x, y)| (x.0, y.0)).collect()).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{Chance, Mult, Pts};

    #[test]
    fn a_curve_as_wide_as_one_can_be_is_as_exact() {
        let most = Curve::<Pts, Mult>::LIMIT;
        for (a, b) in [((-most, most), (most, -most)), ((-7, 3), (most, -most))] {
            let c = curve(&[a, b]);
            for x in [a.0 + 1, 0, 5, most / 3, b.0 - 1] {
                let wide = |n: i64| i128::from(n);
                let rise = (wide(b.1) - wide(a.1)) * (wide(x) - wide(a.0));
                let y = wide(a.1) + rise.div_euclid(wide(b.0) - wide(a.0));
                assert_eq!(wide(c.at_raw(x)), y, "{a:?} {b:?} at {x}");
            }
        }
    }

    fn curve(points: &[(i64, i64)]) -> Curve<Pts, Mult> {
        Curve::new(points.to_vec()).unwrap()
    }

    #[test]
    fn linear_between_flat_beyond() {
        let c = curve(&[(0, 10_000), (50, 5_000), (100, 0)]);
        assert_eq!(c.at_raw(-1_000), 10_000);
        assert_eq!(c.at_raw(0), 10_000);
        assert_eq!(c.at_raw(25), 7_500);
        assert_eq!(c.at_raw(50), 5_000);
        assert_eq!(c.at_raw(75), 2_500);
        assert_eq!(c.at_raw(100), 0);
        assert_eq!(c.at_raw(i64::MAX), 0);
    }

    #[test]
    fn floors_once_downwards() {
        // y = x / 3 between (0, 0) and (3, 1): 1/3 and 2/3 floor to 0.
        let up = curve(&[(0, 0), (3, 1)]);
        assert_eq!((up.at_raw(1), up.at_raw(2)), (0, 0));
        // y = -x / 3: floor goes down, to -1.
        let down = curve(&[(0, 0), (3, -1)]);
        assert_eq!((down.at_raw(1), down.at_raw(2)), (-1, -1));
    }

    #[test]
    fn huge_values_do_not_overflow() {
        let max = Curve::<Pts, Mult>::LIMIT;
        let c = curve(&[(-max, -max), (max, max)]);
        assert_eq!(c.at_raw(0), 0);
        assert_eq!(c.at_raw(1), 1);
        assert_eq!(c.at_raw(max - 1), max - 1);
        let steep = curve(&[(-max, max), (-max + 1, -max)]);
        assert_eq!(steep.at_raw(i64::MIN), max);
        assert_eq!(
            Curve::<Pts, Mult>::new(vec![(0, i64::MAX)]),
            Err(CurveError::OutOfRange)
        );
    }

    #[test]
    fn at_clamps_to_the_unit() {
        let c = Curve::<Pts, Chance>::new(vec![(0, -5), (10, 2_000_000_000)]).unwrap();
        assert_eq!(c.at(-3), Chance(0));
        assert_eq!(c.at(10), Chance::ONE);
    }

    #[test]
    fn refuses_out_of_order_and_empty() {
        assert_eq!(
            Curve::<Pts, Mult>::new(vec![(0, 1), (0, 2)]),
            Err(CurveError::NotAscending(1))
        );
        assert_eq!(
            Curve::<Pts, Mult>::new(vec![(0, 1), (5, 2), (4, 3)]),
            Err(CurveError::NotAscending(2))
        );
        assert_eq!(Curve::<Pts, Mult>::new(vec![]), Err(CurveError::Empty));
        assert_eq!(curve(&[(4, 9)]).at_raw(-7), 9);
    }

    #[test]
    fn monotonic() {
        assert!(curve(&[(0, 1), (1, 1), (2, 5)]).is_monotonic());
        assert!(curve(&[(0, 9), (1, 1)]).is_monotonic());
        assert!(!curve(&[(0, 1), (1, 5), (2, 2)]).is_monotonic());
    }

    #[test]
    fn reads_from_content_text() {
        let c: Curve<Pts, Chance> =
            ron::from_str(r#"[("-40", "2%"), ("0", "50%"), ("40", "98%")]"#).unwrap();
        assert_eq!(c.at(0), Chance(500_000_000));
        assert_eq!(c.at(-20_000_000), Chance(260_000_000));
        assert_eq!(c.at(-100_000_000), Chance(20_000_000));
        let bad = ron::from_str::<Curve<Pts, Chance>>(r#"[("10", "2%"), ("0", "50%")]"#);
        assert!(
            bad.unwrap_err()
                .to_string()
                .contains("must rise from left to right")
        );
        let float = ron::from_str::<Curve<Pts, Chance>>(r#"[(1.5, "2%")]"#);
        assert!(
            float
                .unwrap_err()
                .to_string()
                .contains("write decimals as text")
        );
    }
}
