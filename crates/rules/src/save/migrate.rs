//! The `ron::Value` migration chain, one version at a time (`docs/architecture.md` §12).
//!
//! A save of an older version is read as a `ron::Value` (which keeps
//! structs, maps, sequences, options, strings and numbers, never enum
//! variants: the save's shapes have none) and moved up one version per
//! step, each step a pure function from the old shape to the next. Version 2
//! only has more in it than version 1, all of it with a default: its step
//! changes nothing, and golden fixtures of version 1 prove it. Version 3 has money at a
//! hundredth of what it was (ticket 0719): its step divides what is in the purse and in
//! the report of a time away, once, since what is written after says version 3. Engine
//! ticket 2110's `Migrate` replaces this chain when it lands; the
//! fixtures stay.

use ron::Value;

use super::{SAVE_VERSION, SaveError};

/// The oldest version this build reads.
pub const OLDEST: u32 = 1;

/// Moves `value`, a whole save of version `from`, up to [`SAVE_VERSION`]
/// one step at a time. A version before [`OLDEST`] is `TooOld`, one after
/// this build's is `Newer`; the current version comes back as it went in.
pub fn migrate(from: u32, value: Value) -> Result<Value, SaveError> {
    if from < OLDEST {
        return Err(SaveError::TooOld { version: from });
    }
    if from > SAVE_VERSION {
        return Err(SaveError::Newer { version: from });
    }
    let mut value = value;
    for version in from..SAVE_VERSION {
        value = step(version, value)?;
    }
    Ok(value)
}

/// One step: a save of `version` to `version + 1`.
fn step(version: u32, value: Value) -> Result<Value, SaveError> {
    match version {
        // What version 2 added has a default.
        1 => Ok(value),
        2 => Ok(money_at_a_hundredth(value)),
        _ => Err(SaveError::TooOld { version }),
    }
}

/// `value` with every amount of money it holds at a hundredth. A part of a copper in the
/// purse is made whole.
fn money_at_a_hundredth(mut value: Value) -> Value {
    if let Some(world) = field(&mut value, "world") {
        if let Some(coins) = field(world, "coins") {
            hundredth(coins);
        }
        let report = field(world, "away").and_then(some);
        if let Some(report) = report.and_then(|away| field(away, "report")) {
            // The coins are what patients paid and the rest: each part is moved, so that
            // what is over of one never shows as spent in the other.
            let (mut was, mut now) = (0, 0);
            if let Some(Value::Map(paid)) = field(report, "paid") {
                for paid in paid.values_mut() {
                    was += amount(paid);
                    hundredth(paid);
                    now += amount(paid);
                }
            }
            if let Some(coins) = field(report, "coins") {
                let rest = amount(coins) - was;
                let coin = i64::try_from(now + at_a_hundredth(rest)).unwrap_or(i64::MAX);
                *coins = Value::from(coin);
            }
        }
    }
    value
}

/// The field `name` of the struct or map `value`.
fn field<'a>(value: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    let Value::Map(fields) = value else {
        return None;
    };
    let found = fields.iter_mut();
    let mut found = found.filter(|(key, _)| matches!(key, Value::String(key) if key == name));
    found.next().map(|(_, value)| value)
}

/// What is in the option `value`.
fn some(value: &mut Value) -> Option<&mut Value> {
    match value {
        Value::Option(inner) => inner.as_deref_mut(),
        other => Some(other),
    }
}

/// The whole number `value` is; none is nothing.
fn amount(value: &Value) -> i128 {
    let unsigned = value.clone().into_rust::<u64>().map(i128::from);
    let whole = unsigned.or_else(|_| value.clone().into_rust::<i64>().map(i128::from));
    whole.unwrap_or(0)
}

/// `amount` at a hundredth, rounded up: what is left over is the player's.
fn at_a_hundredth(amount: i128) -> i128 {
    -(-amount).div_euclid(100)
}

/// [`at_a_hundredth`] of what is held or was paid, never less than nothing. What is no
/// such number stays, for the reader to refuse.
fn hundredth(value: &mut Value) {
    if value.clone().into_rust::<u64>().is_ok() {
        let coins = u64::try_from(at_a_hundredth(amount(value))).unwrap_or(u64::MAX);
        *value = Value::from(coins);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_version_passes_through() {
        let value = Value::String("a save".to_owned());
        assert_eq!(migrate(SAVE_VERSION, value.clone()), Ok(value));
    }

    #[test]
    fn versions_out_of_the_chain_are_refused() {
        assert_eq!(
            migrate(0, Value::Unit),
            Err(SaveError::TooOld { version: 0 })
        );
        assert_eq!(
            migrate(SAVE_VERSION + 1, Value::Unit),
            Err(SaveError::Newer {
                version: SAVE_VERSION + 1
            })
        );
    }

    #[test]
    fn a_step_there_is_not_is_refused() {
        assert_eq!(step(1, Value::Unit), Ok(Value::Unit));
        assert_eq!(step(9, Value::Unit), Err(SaveError::TooOld { version: 9 }));
    }
}
