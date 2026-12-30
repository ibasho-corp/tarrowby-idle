//! The rules' properties (`docs/architecture.md` §14), one module per
//! promise. CI runs them with `PROPTEST_RNG_SEED=150`. Later tickets add
//! their modules here, one line each.

mod away;
mod bounds;
mod conservation;
mod fight;
mod monotonic;
mod ranch;
mod refusal;
mod save;
mod sink;
mod split;

use std::sync::Arc;

use rules::content::{Content, fixtures};
use rules::state::{Rarity, Until};
use rules::{ActionId, Command, Ql, Sim};
use shuyi_core::TurnRules;

/// The content of [`working`].
fn content() -> Arc<Content> {
    fixtures::dear(&[
        ("parts.ron", fixtures::PARTS),
        ("roads.ron", fixtures::ROADS),
    ])
}

/// A world on the tiny content with `logs` birch and `logs` oak logs dear enough to sell
/// one by one, as many birch planks and slabs, twenty times the grit to lay roads with
/// (enough for a bundle or two), and up to five saw
/// blades (parts that don't stack, each of its own quality) in the bank,
/// working action number `action` (wrapped to the content's actions) when it
/// can start.
pub fn working(seed: u64, logs: u32, action: u16) -> Sim {
    let mut sim = Sim::new(content(), seed);
    if logs > 0 {
        for name in ["log_birch", "log_oak", "plank_birch", "grit", "slab"] {
            let Some((item, _)) = sim.content.items.find(name) else {
                panic!("no item {name}");
            };
            let n = u64::from(logs) * if name == "grit" { 20 } else { 1 };
            sim.world.bank.put(item, Rarity::Common, n, Ql(250_000));
        }
        let Some((blade, _)) = sim.content.items.find("saw_blade") else {
            panic!("no item saw_blade");
        };
        let content = sim.content.clone();
        for n in 1..=logs.min(5) {
            sim.world.grant(&content, blade, 1, Ql(n * 70_000));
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

/// `n` steps as slices cut at `cuts` (each a share of `n` in millionths),
/// in order; they add up to `n`.
pub fn ground_pieces(n: u32, cuts: &[u32]) -> Vec<u32> {
    let share = |c: &u32| u64::from(n) * u64::from(*c) / 1_000_000;
    let mut at: Vec<u32> = cuts
        .iter()
        .map(|c| u32::try_from(share(c)).unwrap_or(n))
        .collect();
    at.extend([0, n]);
    at.sort_unstable();
    at.windows(2).map(|w| w[1] - w[0]).collect()
}
