//! Blood draughts and the wishbone in words (ticket 0395).
//!
//! The ground only: there is nothing to tell yet.

use rules::{Event, Sim};

use crate::text::Text;

/// What `event` is in words, with its icon.
pub fn news(_event: &Event, _sim: &Sim, _text: &Text<'_>) -> Option<(String, String)> {
    None
}
