//! How content writes a scaled value (`docs/architecture.md` §5): as text
//! (`"23.5"`, `"62%"`, `"1/1000"`, `"6s"`, `"18kg"`, `"1.20c"`) or as a
//! whole number meaning whole units. A RON float is an error that names
//! the file and line ("write decimals as text"), and more digits than a
//! unit's scale holds is an error too. Two forms round: a duration goes up
//! to a whole step, and odds such as `"1/3"` go down to a billionth.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::{self, Deserializer, Visitor};

use super::{Chance, Grams, Mult, Power, Pts, Ql, Steps, Worth, Wounds};

/// What a RON float is told: serde's "invalid type: floating point" error
/// names what was expected, and this is it (so the rules never name a
/// float type, even to refuse one).
pub const FLOAT_MESSAGE: &str = "write decimals as text: \"23.5\"";

/// A unit stored as an integer at a fixed number of decimal places.
pub trait Scaled: Copy {
    /// Decimal places: `Pts` 6, `Ql` 4, `Wounds` 4, `Power` 4, `Mult` 4, `Chance` 9 (as
    /// a fraction of certain); `Worth` 2; `Steps` and `Grams` 0.
    const DIGITS: u32;
    /// The largest raw value.
    const MAX_RAW: u64;
    /// The value of `raw` (at most `MAX_RAW`).
    fn from_raw(raw: u64) -> Self;
    /// The raw integer.
    fn raw(self) -> u64;

    /// Reads the unit's text form. Most units read a decimal
    /// (`parse_scaled`); time, weight, money and chance read their own.
    fn parse_text(text: &str) -> Result<Self, DecError> {
        parse_scaled(text, Self::DIGITS, Self::MAX_RAW).map(Self::from_raw)
    }

    /// `whole` units, as content writes a bare integer.
    fn from_whole(whole: u64) -> Result<Self, DecError> {
        whole
            .checked_mul(10u64.pow(Self::DIGITS))
            .filter(|&raw| raw <= Self::MAX_RAW)
            .map(Self::from_raw)
            .ok_or(DecError::OutOfRange)
    }
}

/// Implements `Scaled` for a unit over `u32`.
macro_rules! scaled_u32 {
    ($($name:ident: $digits:expr, $max:expr;)*) => {
        $(
            impl Scaled for $name {
                const DIGITS: u32 = $digits;
                const MAX_RAW: u64 = $max;
                fn from_raw(raw: u64) -> Self {
                    $name(u32::try_from(raw.min(Self::MAX_RAW)).unwrap_or(u32::MAX))
                }
                fn raw(self) -> u64 {
                    u64::from(self.0)
                }
            }
        )*
    };
}

scaled_u32! {
    Pts: 6, Pts::MAX.0 as u64;
    Ql: 4, Ql::MAX.0 as u64;
    Wounds: 4, u32::MAX as u64;
    Power: 4, Power::MAX.0 as u64;
    Mult: 4, u32::MAX as u64;
}

impl Scaled for Chance {
    const DIGITS: u32 = 9;
    const MAX_RAW: u64 = Chance::ONE.0 as u64;
    fn from_raw(raw: u64) -> Self {
        Chance(u32::try_from(raw.min(Self::MAX_RAW)).unwrap_or(u32::MAX))
    }
    fn raw(self) -> u64 {
        u64::from(self.0)
    }
    fn parse_text(text: &str) -> Result<Self, DecError> {
        parse_chance(text)
    }
}

impl Scaled for Steps {
    const DIGITS: u32 = 0;
    const MAX_RAW: u64 = u32::MAX as u64;
    fn from_raw(raw: u64) -> Self {
        Steps(raw.min(Self::MAX_RAW))
    }
    fn raw(self) -> u64 {
        self.0
    }
    fn parse_text(text: &str) -> Result<Self, DecError> {
        parse_duration(text).map(|steps| Steps(u64::from(steps)))
    }
    /// A bare number is refused: a duration names its unit (`"6s"`).
    fn from_whole(_whole: u64) -> Result<Self, DecError> {
        Err(DecError::BadSuffix(String::new()))
    }
}

impl Scaled for Grams {
    const DIGITS: u32 = 0;
    const MAX_RAW: u64 = u32::MAX as u64;
    fn from_raw(raw: u64) -> Self {
        Grams(u32::try_from(raw).unwrap_or(u32::MAX))
    }
    fn raw(self) -> u64 {
        u64::from(self.0)
    }
    fn parse_text(text: &str) -> Result<Self, DecError> {
        parse_weight(text)
    }
}

impl Scaled for Worth {
    const DIGITS: u32 = 2;
    const MAX_RAW: u64 = u64::MAX;
    fn from_raw(raw: u64) -> Self {
        Worth(raw)
    }
    fn raw(self) -> u64 {
        self.0
    }
    fn parse_text(text: &str) -> Result<Self, DecError> {
        parse_worth(text)
    }
    /// A bare number is refused, but for none: money is written with its hundredths.
    fn from_whole(whole: u64) -> Result<Self, DecError> {
        if whole == 0 {
            Ok(Worth(0))
        } else {
            Err(DecError::NoHundredths)
        }
    }
}

/// Why a written number was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecError {
    /// Nothing was written.
    Empty,
    /// More decimal places than the unit holds (no rounding).
    TooManyDigits {
        /// The most it holds.
        max: u32,
    },
    /// Too large, or zero where zero means nothing (a duration).
    OutOfRange,
    /// Text the number doesn't end with a known unit or form: the rest.
    BadSuffix(String),
    /// A minus sign where the value can't be negative.
    Negative,
    /// Money without its hundredths of a copper: written at the scale of before
    /// ticket 0719, a hundred times too high.
    NoHundredths,
}

impl fmt::Display for DecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecError::Empty => f.write_str("a number is missing"),
            DecError::TooManyDigits { max } => {
                write!(f, "too many decimal places: at most {max}, never rounded")
            }
            DecError::OutOfRange => f.write_str("out of range"),
            DecError::BadSuffix(rest) if rest.is_empty() => {
                f.write_str("a unit is missing (\"6s\", \"18kg\", \"1.20c\")")
            }
            DecError::BadSuffix(rest) => write!(f, "can't read \"{rest}\" in a number"),
            DecError::Negative => f.write_str("can't be negative here"),
            DecError::NoHundredths => f.write_str(
                "money is written in copper with two decimals (\"0.15c\", \"20.00c\"): an amount \
                 without them is a hundred times too high",
            ),
        }
    }
}

impl std::error::Error for DecError {}

/// A decimal as text: the digits as one integer and how many were after
/// the point.
struct Decimal {
    mantissa: u128,
    places: u32,
}

/// Reads `digits[.digits]` from the front of `text`; returns it and the
/// rest.
fn split_decimal(text: &str) -> Result<(Decimal, &str), DecError> {
    let text = text.trim_start();
    if text.starts_with('-') {
        return Err(DecError::Negative);
    }
    let int_len = text.bytes().take_while(u8::is_ascii_digit).count();
    if int_len == 0 {
        return Err(if text.trim().is_empty() {
            DecError::Empty
        } else {
            DecError::BadSuffix(text.trim().to_owned())
        });
    }
    let (int, rest) = text.split_at(int_len);
    let (frac, rest) = match rest.strip_prefix('.') {
        Some(after) => {
            let frac_len = after.bytes().take_while(u8::is_ascii_digit).count();
            if frac_len == 0 {
                return Err(DecError::BadSuffix(rest.trim().to_owned()));
            }
            after.split_at(frac_len)
        }
        None => ("", rest),
    };
    let mut mantissa: u128 = 0;
    for b in int.bytes().chain(frac.bytes()) {
        mantissa = mantissa
            .checked_mul(10)
            .and_then(|m| m.checked_add(u128::from(b - b'0')))
            .ok_or(DecError::OutOfRange)?;
    }
    let places = u32::try_from(frac.len()).map_err(|_| DecError::OutOfRange)?;
    Ok((Decimal { mantissa, places }, rest))
}

/// `numerator / denominator` scaled by `10^digits`, exact or refused.
fn exact(
    numerator: u128,
    denominator: u128,
    digits: u32,
    max_digits: u32,
) -> Result<u128, DecError> {
    let scaled = numerator
        .checked_mul(10u128.checked_pow(digits).ok_or(DecError::OutOfRange)?)
        .ok_or(DecError::OutOfRange)?;
    if scaled % denominator == 0 {
        Ok(scaled / denominator)
    } else {
        Err(DecError::TooManyDigits { max: max_digits })
    }
}

fn pow10(n: u32) -> Result<u128, DecError> {
    10u128.checked_pow(n).ok_or(DecError::OutOfRange)
}

fn to_u64(raw: u128, max_raw: u64) -> Result<u64, DecError> {
    u64::try_from(raw)
        .ok()
        .filter(|&raw| raw <= max_raw)
        .ok_or(DecError::OutOfRange)
}

/// Reads a decimal (`"23.5"`) or a percentage (`"62%"` is 0.62) as a raw
/// integer at `digits` decimal places, at most `max_raw`. More places than
/// `digits` is refused, never rounded; so are a sign, an exponent and any
/// other suffix.
pub fn parse_scaled(text: &str, digits: u32, max_raw: u64) -> Result<u64, DecError> {
    let (dec, rest) = split_decimal(text)?;
    let (shift, max_places) = match rest.trim() {
        "" => (0, digits),
        "%" => (2, digits.saturating_sub(2)),
        other => return Err(DecError::BadSuffix(other.to_owned())),
    };
    let raw = exact(dec.mantissa, pow10(dec.places + shift)?, digits, max_places)?;
    to_u64(raw, max_raw)
}

/// Writes `raw` at `digits` decimal places as the shortest text
/// `parse_scaled` reads back to it: `"23.5"`, `"7"`.
#[must_use]
pub fn format_scaled(raw: u64, digits: u32) -> String {
    let scale = 10u64.pow(digits);
    let (whole, frac) = (raw / scale, raw % scale);
    if frac == 0 {
        return whole.to_string();
    }
    let width = usize::try_from(digits).unwrap_or(0);
    let frac = format!("{frac:0width$}");
    format!("{whole}.{}", frac.trim_end_matches('0'))
}

/// Reads a duration as engine steps, rounded up: a number and its unit,
/// `ms`, `s`, `m`, `h` or `d` (`"250ms"`, `"2.5s"`, `"12h"`). Zero, a bare
/// number and more than `u32::MAX` steps are refused.
pub fn parse_duration(text: &str) -> Result<u32, DecError> {
    let (dec, rest) = split_decimal(text)?;
    let ms_per_unit: u128 = match rest.trim() {
        "ms" => 1,
        "s" => 1_000,
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        other => return Err(DecError::BadSuffix(other.to_owned())),
    };
    let per_second = u128::from(Steps::PER_SECOND);
    let numerator = dec
        .mantissa
        .checked_mul(ms_per_unit * per_second)
        .ok_or(DecError::OutOfRange)?;
    let denominator = pow10(dec.places)?
        .checked_mul(1_000)
        .ok_or(DecError::OutOfRange)?;
    let steps = numerator.div_ceil(denominator);
    if steps == 0 {
        return Err(DecError::OutOfRange);
    }
    u32::try_from(steps).map_err(|_| DecError::OutOfRange)
}

/// Reads a chance: a percentage (`"62%"`), a fraction of certain (`"0.5"`,
/// `"1"`) or odds (`"1/1000"`, floored to parts per billion). More than
/// certain is refused.
pub fn parse_chance(text: &str) -> Result<Chance, DecError> {
    let max = u64::from(Chance::ONE.0);
    if let Some((a, b)) = text.split_once('/') {
        let a = parse_scaled(a, 0, u64::MAX)?;
        let b = parse_scaled(b, 0, u64::MAX)?;
        if b == 0 || a > b {
            return Err(DecError::OutOfRange);
        }
        let ppb = u128::from(a) * u128::from(max) / u128::from(b);
        return to_u64(ppb, max).map(Chance::from_raw);
    }
    parse_scaled(text, Chance::DIGITS, max).map(Chance::from_raw)
}

/// Reads money as hundredths of a copper: always copper with its two decimals
/// (`"0.15c"`, `"120.00c"`), or a whole number of the hundredths (`"15%c"`), as a row
/// written for every material works them out. `"0"` is nothing. Whole coins alone
/// (`"15c"`, `"1s 20c"`) are how amounts were written before they went down to a
/// hundredth (ticket 0719), so one left behind is refused, not read as too much.
pub fn parse_worth(text: &str) -> Result<Worth, DecError> {
    let text = text.trim();
    let (dec, rest) = split_decimal(text)?;
    let raw = match (rest, dec.places) {
        ("c", 2) | ("%c", 0) => dec.mantissa,
        ("", 0) if dec.mantissa == 0 => 0,
        ("c", 3..) => return Err(DecError::TooManyDigits { max: 2 }),
        ("" | "c" | "s" | "g", _) => return Err(DecError::NoHundredths),
        (more, _) if more.starts_with(['s', 'g', ' ']) || more.starts_with("c ") => {
            return Err(DecError::NoHundredths);
        }
        (other, _) => return Err(DecError::BadSuffix(other.to_owned())),
    };
    to_u64(raw, u64::MAX).map(Worth)
}

/// Reads a weight as grams: `"18kg"`, `"1.5kg"`, `"500g"`. A gram is the
/// finest: `"0.0005kg"` is refused.
pub fn parse_weight(text: &str) -> Result<Grams, DecError> {
    let (dec, rest) = split_decimal(text)?;
    let (grams_per, max_places) = match rest.trim() {
        "kg" => (1_000, 3),
        "g" => (1, 0),
        other => return Err(DecError::BadSuffix(other.to_owned())),
    };
    let grams = exact(
        dec.mantissa
            .checked_mul(grams_per)
            .ok_or(DecError::OutOfRange)?,
        pow10(dec.places)?,
        0,
        max_places,
    )?;
    to_u64(grams, u64::from(u32::MAX)).map(Grams::from_raw)
}

/// A content value of unit `T`, read from text or a whole number, never a
/// float.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Dec<T>(pub T);

struct DecVisitor<T>(PhantomData<T>);

impl<T: Scaled> Visitor<'_> for DecVisitor<T> {
    type Value = Dec<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a number as text or a whole number ({FLOAT_MESSAGE})")
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Dec<T>, E> {
        T::from_whole(v).map(Dec).map_err(E::custom)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Dec<T>, E> {
        let v = u64::try_from(v).map_err(|_| E::custom(DecError::Negative))?;
        self.visit_u64(v)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Dec<T>, E> {
        T::parse_text(v).map(Dec).map_err(E::custom)
    }
}

impl<'de, T: Scaled> Deserialize<'de> for Dec<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(DecVisitor(PhantomData))
    }
}

/// A signed decimal at `T`'s scale (curve x values, margins): `"-40"`,
/// `"12.5"`, or a whole number. Holds the raw value.
#[derive(Debug)]
pub struct SDec<T>(pub i64, PhantomData<T>);

impl<T> SDec<T> {
    /// The signed raw value `raw` at `T`'s scale.
    #[must_use]
    pub const fn new(raw: i64) -> SDec<T> {
        SDec(raw, PhantomData)
    }
}

impl<T> Clone for SDec<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SDec<T> {}
impl<T> PartialEq for SDec<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<T> Eq for SDec<T> {}

/// Reads a signed decimal at `digits` places: `"-40"`, `"12.5"`, `"-2%"`.
pub fn parse_signed(text: &str, digits: u32) -> Result<i64, DecError> {
    let text = text.trim();
    let (negative, body) = match text.strip_prefix('-') {
        Some(body) => (true, body),
        None => (false, text),
    };
    if body.starts_with('-') {
        return Err(DecError::BadSuffix(text.to_owned()));
    }
    let raw = parse_scaled(body, digits, i64::MAX.unsigned_abs())?;
    let raw = i64::try_from(raw).map_err(|_| DecError::OutOfRange)?;
    Ok(if negative { -raw } else { raw })
}

struct SDecVisitor<T>(PhantomData<T>);

impl<T: Scaled> Visitor<'_> for SDecVisitor<T> {
    type Value = SDec<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a signed number as text or a whole number ({FLOAT_MESSAGE})"
        )
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<SDec<T>, E> {
        let scale = i64::try_from(10u64.pow(T::DIGITS)).map_err(E::custom)?;
        v.checked_mul(scale)
            .map(SDec::new)
            .ok_or_else(|| E::custom(DecError::OutOfRange))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<SDec<T>, E> {
        let v = i64::try_from(v).map_err(|_| E::custom(DecError::OutOfRange))?;
        self.visit_i64(v)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<SDec<T>, E> {
        parse_signed(v, T::DIGITS).map(SDec::new).map_err(E::custom)
    }
}

impl<'de, T: Scaled> Deserialize<'de> for SDec<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SDecVisitor(PhantomData))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec<T: Scaled>(ron_text: &str) -> Result<T, String> {
        ron::from_str::<Dec<T>>(ron_text)
            .map(|d| d.0)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn decimals_at_each_scale() {
        assert_eq!(parse_scaled("23.5", 6, u64::MAX), Ok(23_500_000));
        assert_eq!(parse_scaled("0.000001", 6, u64::MAX), Ok(1));
        assert_eq!(parse_scaled("7", 4, u64::MAX), Ok(70_000));
        assert_eq!(parse_scaled(" 1.25 ", 4, u64::MAX), Ok(12_500));
        assert_eq!(parse_scaled("62%", 9, u64::MAX), Ok(620_000_000));
        assert_eq!(parse_scaled("150%", 4, u64::MAX), Ok(15_000));
        assert_eq!(parse_scaled("0.5%", 4, u64::MAX), Ok(50));
        assert_eq!(parse_scaled("-0.2%", 4, u64::MAX), Err(DecError::Negative));
    }

    #[test]
    fn refusals() {
        assert_eq!(
            parse_scaled("1.2345678", 6, u64::MAX),
            Err(DecError::TooManyDigits { max: 6 })
        );
        assert_eq!(
            parse_scaled("0.005%", 4, u64::MAX),
            Err(DecError::TooManyDigits { max: 2 })
        );
        assert_eq!(
            parse_scaled("1e3", 6, u64::MAX),
            Err(DecError::BadSuffix("e3".into()))
        );
        assert_eq!(parse_scaled("", 6, u64::MAX), Err(DecError::Empty));
        assert_eq!(parse_scaled("  ", 6, u64::MAX), Err(DecError::Empty));
        assert_eq!(parse_scaled("-3", 6, u64::MAX), Err(DecError::Negative));
        assert_eq!(
            parse_scaled("1.", 6, u64::MAX),
            Err(DecError::BadSuffix(".".into()))
        );
        assert_eq!(
            parse_scaled(".5", 6, u64::MAX),
            Err(DecError::BadSuffix(".5".into()))
        );
        assert_eq!(
            parse_scaled("+5", 6, u64::MAX),
            Err(DecError::BadSuffix("+5".into()))
        );
        assert_eq!(
            parse_scaled("101", 6, 100_000_000),
            Err(DecError::OutOfRange)
        );
        assert_eq!(
            parse_scaled("99999999999999999999999999999999999999999", 0, u64::MAX),
            Err(DecError::OutOfRange)
        );
    }

    #[test]
    fn durations_round_up_to_steps() {
        assert_eq!(parse_duration("6s"), Ok(360));
        assert_eq!(parse_duration("2.5s"), Ok(150));
        assert_eq!(parse_duration("250ms"), Ok(15));
        assert_eq!(parse_duration("1ms"), Ok(1));
        assert_eq!(parse_duration("17ms"), Ok(2));
        assert_eq!(parse_duration("45m"), Ok(162_000));
        assert_eq!(parse_duration("12h"), Ok(2_592_000));
        assert_eq!(parse_duration("3d"), Ok(15_552_000));
        assert_eq!(parse_duration("0s"), Err(DecError::OutOfRange));
        assert_eq!(parse_duration("0.0001ms"), Ok(1));
        assert_eq!(parse_duration("6"), Err(DecError::BadSuffix(String::new())));
        assert_eq!(
            parse_duration("6 parsecs"),
            Err(DecError::BadSuffix("parsecs".into()))
        );
        assert_eq!(parse_duration("1000d"), Err(DecError::OutOfRange));
        // Every place it can hold: refused, never past the integer.
        for zeros in [34, 35, 36, 37, 60] {
            let long = format!("0.{}1s", "0".repeat(zeros));
            let read = parse_duration(&long);
            assert!(read.is_err() || read == Ok(1), "{zeros}: {read:?}");
        }
        assert_eq!(parse_duration("-1s"), Err(DecError::Negative));
    }

    #[test]
    fn chances() {
        assert_eq!(parse_chance("62%"), Ok(Chance(620_000_000)));
        assert_eq!(parse_chance("0.5"), Ok(Chance(500_000_000)));
        assert_eq!(parse_chance("1"), Ok(Chance::ONE));
        assert_eq!(parse_chance("1/1000"), Ok(Chance(1_000_000)));
        assert_eq!(parse_chance("1/3"), Ok(Chance(333_333_333)));
        assert_eq!(
            parse_chance("0.0000000001"),
            Err(DecError::TooManyDigits { max: 9 })
        );
        assert_eq!(parse_chance("2/1"), Err(DecError::OutOfRange));
        assert_eq!(parse_chance("1/0"), Err(DecError::OutOfRange));
        assert_eq!(parse_chance("101%"), Err(DecError::OutOfRange));
    }

    #[test]
    fn worth() {
        assert_eq!(parse_worth("0.15c"), Ok(Worth(15)));
        assert_eq!(parse_worth("20.00c"), Ok(Worth(2_000)));
        assert_eq!(parse_worth("120.05c"), Ok(Worth(12_005)));
        // As a row for every material writes it.
        assert_eq!(parse_worth("115%c"), Ok(Worth(115)));
        assert_eq!(parse_worth("0"), Ok(Worth(0)));
        assert_eq!(parse_worth("0.00c"), Ok(Worth(0)));
        assert_eq!(parse_worth(""), Err(DecError::Empty));
        assert_eq!(
            parse_worth("1.234c"),
            Err(DecError::TooManyDigits { max: 2 })
        );
        assert_eq!(parse_worth("3x"), Err(DecError::BadSuffix("x".into())));
        // There was an iron coin once: a price left in it is refused.
        assert_eq!(parse_worth("50i"), Err(DecError::BadSuffix("i".into())));
        assert_eq!(parse_worth("-0.01c"), Err(DecError::Negative));
    }

    /// Whatever is left at the scale of before is caught, however it was written.
    #[test]
    fn an_amount_at_the_old_scale_is_refused() {
        for old in [
            "15c",
            "2g",
            "1s 50c",
            "1g 20s 5c",
            "1c 50i",
            "120",
            "1.5s",
            "1.5c",
        ] {
            assert_eq!(parse_worth(old), Err(DecError::NoHundredths), "{old}");
        }
        assert!(dec::<Worth>("120").unwrap_err().contains("two decimals"));
        assert!(dec::<Worth>("\"15c\"").unwrap_err().contains("0.15c"));
    }

    #[test]
    fn worth_in_whole_copper() {
        let of = |raw| {
            let worth = Worth(raw);
            (worth.copper().0, worth.copper_near().0, worth.copper_up().0)
        };
        assert_eq!(of(0), (0, 0, 0));
        assert_eq!(of(1), (0, 1, 1));
        assert_eq!(of(149), (1, 1, 2));
        assert_eq!(of(150), (1, 2, 2));
        assert_eq!(of(300), (3, 3, 3));
        assert_eq!(Worth::of(crate::units::Coins(3)), Worth(300));
    }

    #[test]
    fn weights() {
        assert_eq!(parse_weight("18kg"), Ok(Grams(18_000)));
        assert_eq!(parse_weight("1.5kg"), Ok(Grams(1_500)));
        assert_eq!(parse_weight("500g"), Ok(Grams(500)));
        assert_eq!(
            parse_weight("0.0005kg"),
            Err(DecError::TooManyDigits { max: 3 })
        );
        assert_eq!(
            parse_weight("2.5g"),
            Err(DecError::TooManyDigits { max: 0 })
        );
        assert_eq!(parse_weight("18"), Err(DecError::BadSuffix(String::new())));
    }

    #[test]
    fn signed() {
        assert_eq!(parse_signed("-40", 6), Ok(-40_000_000));
        assert_eq!(parse_signed("12.5", 6), Ok(12_500_000));
        assert_eq!(parse_signed("-0.2%", 4), Ok(-20));
        assert_eq!(
            parse_signed("--1", 6),
            Err(DecError::BadSuffix("--1".into()))
        );
    }

    #[test]
    fn format_round_trips() {
        assert_eq!(format_scaled(23_500_000, 6), "23.5");
        assert_eq!(format_scaled(70_000, 4), "7");
        assert_eq!(format_scaled(1, 6), "0.000001");
        assert_eq!(format_scaled(120, 0), "120");
    }

    #[test]
    fn ron_reads_text_and_whole_numbers_never_floats() {
        assert_eq!(dec::<Pts>("\"23.5\""), Ok(Pts(23_500_000)));
        assert_eq!(dec::<Pts>("23"), Ok(Pts(23_000_000)));
        assert_eq!(dec::<Ql>("\"62%\""), Ok(Ql(6_200)));
        assert_eq!(dec::<Chance>("\"1/1000\""), Ok(Chance(1_000_000)));
        assert_eq!(dec::<Steps>("\"6s\""), Ok(Steps(360)));
        assert_eq!(dec::<Grams>("\"18kg\""), Ok(Grams(18_000)));
        assert_eq!(dec::<Worth>("\"1.20c\""), Ok(Worth(120)));
        assert_eq!(dec::<Worth>("0"), Ok(Worth(0)));
        let float = dec::<Pts>("23.5").unwrap_err();
        assert!(float.contains("write decimals as text"), "{float}");
        assert!(float.contains("1:"), "names the line: {float}");
        assert!(dec::<Pts>("-3").unwrap_err().contains("negative"));
        assert!(dec::<Steps>("6").unwrap_err().contains("unit"));
        assert!(
            dec::<Pts>("\"1.2345678\"")
                .unwrap_err()
                .contains("decimal places")
        );
        assert!(dec::<Pts>("101").unwrap_err().contains("out of range"));
    }

    #[test]
    fn sdec_reads_signs_and_refuses_floats() {
        let read = |t: &str| {
            ron::from_str::<SDec<Pts>>(t)
                .map(|s| s.0)
                .map_err(|e| e.to_string())
        };
        assert_eq!(read("\"-40\""), Ok(-40_000_000));
        assert_eq!(read("-40"), Ok(-40_000_000));
        assert_eq!(read("12"), Ok(12_000_000));
        assert!(read("-4.5").unwrap_err().contains("write decimals as text"));
    }

    proptest::proptest! {
        #[test]
        fn text_round_trips_at_every_scale(raw in 0u64..=u64::MAX) {
            for (digits, max) in [(0, u64::MAX), (4, u64::from(u32::MAX)), (6, 100_000_000), (9, 1_000_000_000)] {
                let raw = if max == u64::MAX { raw } else { raw % (max + 1) };
                proptest::prop_assert_eq!(parse_scaled(&format_scaled(raw, digits), digits, max), Ok(raw));
            }
        }

        #[test]
        fn every_unit_reads_its_raw_back(pts in 0u32..=100_000_000, ql in 0u32..=1_000_000, chance in 0u32..=1_000_000_000) {
            let back = |raw: u32, digits| parse_scaled(&format_scaled(u64::from(raw), digits), digits, u64::MAX);
            proptest::prop_assert_eq!(back(pts, Pts::DIGITS), Ok(u64::from(pts)));
            proptest::prop_assert_eq!(back(ql, Ql::DIGITS), Ok(u64::from(ql)));
            proptest::prop_assert_eq!(back(chance, Chance::DIGITS), Ok(u64::from(chance)));
        }
    }
}
