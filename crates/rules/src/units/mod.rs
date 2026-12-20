//! Decimal fixed-point units (`docs/architecture.md` §5): every number in
//! the rules is an integer at a fixed decimal scale, so no float ever
//! decides a result. Ticket 0202 gives them their scales, arithmetic and
//! parsing; ticket 0201 declares the names the state needs.

use serde::{Deserialize, Serialize};

pub mod curve;
pub mod dec;

/// Declares unit newtypes over one integer, serialized as that integer.
macro_rules! unit {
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

unit! {
    /// Skill and characteristic points, in millionths: 0..=100.
    Pts(u32);
    /// Quality, damage, stamina, hunger, nutrition, wounds: ten-thousandths, 0..=100.
    Ql(u32);
    /// Enchant power: ten-thousandths, may pass 100.
    Power(u32);
    /// A probability in parts per billion.
    Chance(u32);
    /// A multiplier in ten-thousandths.
    Mult(u32);
    /// Time in engine steps (60 a second).
    Steps(u64);
    /// Weight in grams.
    Grams(u32);
    /// Money in the smallest coin.
    Coins(u64);
}
