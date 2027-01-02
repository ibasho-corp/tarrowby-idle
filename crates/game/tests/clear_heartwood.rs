//! How many days a clear heartwood takes with every place full of ancient trees (tickets
//! 0783 and 0791), and what that costs in logs, in the game's own content. A build without the private files has none.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows how many days each takes"
)]

use std::sync::Arc;

use rules::event::Discard;
use rules::grove::{self, Fell, GroveCmd};
use rules::state::Until;
use rules::units::{Pts, Ql};
use rules::{ActionId, Command, Sim};

/// The days played for a find.
const DAYS: u32 = 600;

/// What the grove brought in [`DAYS`]: its wood, the clear heartwood and the logs.
struct Brought {
    wood: String,
    clear: u32,
    logs: u32,
}

/// The same at `level` of Forestry, with trees of the `nth` hardest wood it opens at every
/// place, felled at `when` and seen to every half hour.
fn brought(level: u32, nth: usize, when: Fell) -> Option<Brought> {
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
            GroveCmd::Fell { place, when },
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
    let held = |item| {
        let stacks = sim.world.bank.stacks_of(item);
        u32::try_from(stacks.map(|(_, s)| s.count).sum::<u64>()).ok()
    };
    Some(Brought {
        wood: content.actions.names.name(wood).to_owned(),
        clear: held(clear)?,
        logs: held(content.actions.get(wood).tree.as_ref()?.log)?,
    })
}

#[test]
fn a_clear_heartwood_takes_a_day_of_twelve_ancient_trees_for_fewer_logs() {
    if !game::has_private_files() {
        return;
    }
    let there = |level, nth, when| {
        brought(level, nth, when).unwrap_or_else(|| panic!("no wood {nth} at {level}"))
    };
    // The slowest wood, one between and the quickest: as many of each.
    for nth in [0, 5, 11] {
        let ancient = there(92, nth, Fell::Ancient);
        let old = there(92, nth, Fell::Old);
        let days = f64::from(DAYS) / f64::from(ancient.clear);
        let share = f64::from(ancient.logs) / f64::from(old.logs);
        let name = &ancient.wood;
        println!("{name}: {days:.2} days, {share:.2} of the logs of old trees");
        assert!((0.8..=1.25).contains(&days), "{name}: {days:.2} days");
        assert!((0.5..=0.8).contains(&share), "{name}: {share:.2}");
        assert_eq!(old.clear, 0, "{name}: an old tree gives none");
    }
}

#[test]
fn no_clear_heartwood_comes_below_92() {
    if !game::has_private_files() {
        return;
    }
    let low = brought(91, 0, Fell::Old).unwrap_or_else(|| panic!("no wood"));
    assert_eq!(low.clear, 0);
    assert!(low.logs > 0);
    assert!(brought(91, 0, Fell::Ancient).is_none(), "it is refused");
}
