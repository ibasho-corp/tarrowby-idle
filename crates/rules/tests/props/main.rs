//! The rules' properties (`docs/architecture.md` §14), one module per
//! promise. CI runs them with `PROPTEST_RNG_SEED=150`. Later tickets add
//! their modules here, one line each.

mod away;
mod bounds;
mod conservation;
mod fight;
mod monotonic;
mod refusal;
mod save;
mod sink;
mod split;

use rules::content::fixtures;
use rules::state::{Rarity, Until};
use rules::{ActionId, Command, Ql, Sim};
use shuyi_core::TurnRules;

/// A world on the tiny content with `logs` birch and `logs` oak logs in
/// the bank, working action number `action` (wrapped to the content's
/// actions) when it can start.
pub fn working(seed: u64, logs: u32, action: u16) -> Sim {
    let mut sim = Sim::new(fixtures::tiny(), seed);
    if logs > 0 {
        for name in ["log_birch", "log_oak"] {
            let Some((item, _)) = sim.content.items.find(name) else {
                panic!("no item {name}");
            };
            sim.world
                .bank
                .put(item, Rarity::Common, u64::from(logs), Ql(250_000));
        }
    }
    let action = ActionId(action % sim.content.actions.len());
    // Refused (locked) leaves it idle, which is a world too.
    let _ = sim.apply(&Command::Start {
        action,
        target: None,
        until: Until::Forever,
    });
    sim
}
