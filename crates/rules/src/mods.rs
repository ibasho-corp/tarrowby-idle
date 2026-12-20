//! Modifiers (`docs/architecture.md` §10.2): one fold of every bonus
//! (characteristics, gear, rarity, enchants, buffs, stations, tracks,
//! familiarity), with the breakdown a tooltip shows.
//!
//! Declared by ticket 0201 as a stub that folds nothing (§3, §10.2); filled
//! by its system's ticket.

use crate::sim::Sim;

/// Every modifier in force: none until its ticket lands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mods {}

impl Mods {
    /// The modifiers in force in `sim`: none yet, so every value is its base.
    #[must_use]
    pub fn of(_sim: &Sim) -> Mods {
        Mods {}
    }
}
