//! The save format (`docs/architecture.md` §12): a string-keyed RON
//! envelope around the world, with migrations. Declared by ticket 0201;
//! filled by its system's ticket.

pub mod dto;
pub mod migrate;

/// The save format's version: it rises when a saved shape or meaning
/// changes, including `ORDER` and the draw counts.
pub const SAVE_VERSION: u32 = 1;
