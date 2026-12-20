//! The `ron::Value` migration chain, one version at a time (`docs/architecture.md` §12).
//!
//! A save of an older version is read as a `ron::Value` (which keeps
//! structs, maps, sequences, options, strings and numbers, never enum
//! variants: the save's shapes have none) and moved up one version per
//! step, each step a pure function from the old shape to the next. The
//! chain is empty while version 1 is the only one: the first step,
//! `v1_to_v2`, comes with the first change to a saved shape after version
//! 1 is frozen, with a golden fixture of version 1 proving it. Engine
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

/// One step: a save of `version` to `version + 1`. No step exists yet.
fn step(version: u32, _value: Value) -> Result<Value, SaveError> {
    Err(SaveError::TooOld { version })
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
    fn no_step_exists_yet() {
        assert_eq!(step(1, Value::Unit), Err(SaveError::TooOld { version: 1 }));
    }
}
