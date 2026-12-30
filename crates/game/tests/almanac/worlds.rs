//! The game and the worlds the Almanac's tests look at.

use std::sync::Arc;

use game::Data;
use rules::{Content, Sim};
use shuyi::prelude::Ctx;

/// The game with its own content.
pub fn game() -> Ctx<Data> {
    game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"))
}

/// A new world.
pub fn fresh(content: &Arc<Content>) -> Sim {
    Sim::new(content.clone(), 1)
}

/// The same world with every dish written down.
pub fn learned(content: &Arc<Content>) -> Sim {
    let mut sim = fresh(content);
    let all = content.kitchen.hidden.iter().copied();
    sim.world.kitchen.learned.extend(all);
    sim
}
