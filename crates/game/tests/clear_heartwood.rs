//! How many days a clear heartwood takes with every place full of old trees (ticket
//! 0783), in the game's own content. A build without the private files has none.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows how many days each takes"
)]

use std::sync::Arc;

use rules::event::Discard;
use rules::grove::{self, GroveCmd};
use rules::state::Until;
use rules::units::{Pts, Ql};
use rules::{ActionId, Command, Sim};

/// The days played for a find.
const DAYS: u32 = 600;

/// The days for a clear heartwood at `level` of Forestry, with trees of the `nth` hardest wood
/// it opens at every place, seen to every half hour.
fn days(level: u32, nth: usize) -> Option<(String, f64)> {
    let content = Arc::new(game::content_files::build(&game::game().bundle()).ok()?);
    let mut sim = Sim::new(Arc::clone(&content), 7);
    sim.world.bank.slots = 5_000;
    let round = grove::round(&content)?;
    sim.world.skills[usize::from(content.actions.get(round).skill.0)] = Pts::points(level);
    let skills = sim.world.skills.clone();
    let woods = content.actions.iter().filter(|(_, def)| def.tree.is_some());
    let mut woods: Vec<ActionId> = woods.map(|(id, _)| id).collect();
    woods.retain(|&wood| sim.unlocked(wood));
    woods.sort_by_key(|&wood| std::cmp::Reverse(grove::grows(&content, wood)));
    let wood = *woods.get(nth)?;
    let (clear, _) = grove::clear_odds(&content, wood)?;
    let cutting = grove::cutting(&content, wood)?;
    sim.world.grant(&content, cutting, 999, Ql(50 * Ql::SCALE));
    for place in 0..u8::try_from(grove::open(&content, &sim.world)).ok()? {
        let wood = Some(wood);
        for cmd in [
            GroveCmd::Wish { place, wood },
            GroveCmd::Old { place, old: true },
        ] {
            sim.apply_to(&Command::Grove(cmd), &mut Discard).ok()?;
        }
    }
    for _ in 0..DAYS * 48 {
        if !grove::due(&sim).is_empty() {
            let start = Command::Start {
                action: round,
                target: None,
                until: Until::Due,
            };
            sim.apply_to(&start, &mut Discard).ok()?;
        }
        let pass = Command::Advance { steps: 30 * 3_600 };
        sim.apply_to(&pass, &mut Discard).ok()?;
        sim.world.skills.clone_from(&skills);
    }
    let found: u64 = sim.world.bank.stacks_of(clear).map(|(_, s)| s.count).sum();
    let found = u32::try_from(found).ok()?;
    let name = content.actions.names.name(wood).to_owned();
    Some((name, f64::from(DAYS) / f64::from(found)))
}

#[test]
fn a_clear_heartwood_takes_three_days_at_first_and_one_with_twelve_places() {
    if !game::has_private_files() {
        return;
    }
    for (level, plan) in [(1, 3.0), (40, 1.5), (80, 1.0)] {
        for nth in [0, 2] {
            let Some((name, days)) = days(level, nth) else {
                assert!(level == 1 && nth > 0, "no wood at {level}");
                continue;
            };
            println!("Forestry {level:>2}, {name}: {days:.2} days");
            assert!(
                (plan * 0.8..=plan * 1.25).contains(&days),
                "{name} at {level}: {days:.2} days, not about {plan}"
            );
        }
    }
}
