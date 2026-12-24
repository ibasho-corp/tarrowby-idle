//! What a foe's role does (ticket 0312): a shield blocks, a healer mends the
//! others, a brute stuns.
//!
//! The ground only: ticket 0312 fills [`after_blow`]. A role draws nothing of
//! its own: a block is `d[3]` of the character's swing, a stun the crit in
//! `d[2]` of the foe's.

use super::swing::Blow;
use super::{Fight, Foe};
use crate::content::Content;
use crate::event::Sink;
use crate::state::World;
use crate::units::Chance;

/// The chance `foe` blocks a blow that hits.
#[must_use]
pub fn block(content: &Content, foe: &Foe) -> Chance {
    content.creatures.get(foe.creature).block
}

/// The foe of `fight` swung, and `blow` came of it: what heals it, and what
/// holds the character's next swing back.
pub(crate) fn after_blow(
    _content: &Content,
    _world: &World,
    _fight: &mut Fight,
    _blow: Blow,
    _sink: &mut dyn Sink,
) {
}
