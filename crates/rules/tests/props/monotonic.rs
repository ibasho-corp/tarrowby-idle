//! Monotonic (`docs/architecture.md` §14, ticket 0205): more skill or a
//! better tool never lowers an attempt's chance or quality, and never
//! makes it slower.

use proptest::prelude::*;
use rules::content::fixtures;
use rules::state::Rarity;
use rules::work::Plan;
use rules::{ActionId, Pts, Ql, Sim};

/// A world on the tiny content with logs of quality `logs_ql` in the bank,
/// woodcutting and carpentry at `skill` and every tool at quality `tool`.
fn world(seed: u64, skill: u32, tool: u32, logs_ql: u32) -> Sim {
    let mut sim = Sim::new(fixtures::tiny(), seed);
    for name in ["log_birch", "log_oak"] {
        let Some((item, _)) = sim.content.items.find(name) else {
            panic!("no item {name}");
        };
        sim.world.bank.put(item, Rarity::Common, 10, Ql(logs_ql));
    }
    sim.world.skills.fill(Pts(skill));
    for instance in sim.world.bank.instances.values_mut() {
        instance.ql = Ql(tool);
    }
    sim
}

fn plan(sim: &Sim, action: u16) -> Plan {
    let action = ActionId(action % sim.content.actions.len());
    match sim.plan(action, None) {
        Ok(plan) => plan,
        Err(refusal) => panic!("no plan for {action:?}: {refusal:?}"),
    }
}

fn no_worse(better: &Plan, worse: &Plan) -> Result<(), TestCaseError> {
    prop_assert!(better.eff >= worse.eff);
    prop_assert!(better.chance >= worse.chance, "{better:?}\n{worse:?}");
    prop_assert!(better.target >= worse.target, "{better:?}\n{worse:?}");
    prop_assert!(better.ql.0 >= worse.ql.0 && better.ql.1 >= worse.ql.1);
    prop_assert!(better.steps <= worse.steps, "{better:?}\n{worse:?}");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn more_skill_never_lowers_chance_quality_or_speed(
        seed in any::<u64>(),
        action in any::<u16>(),
        a in 0u32..=100_000_000,
        b in 0u32..=100_000_000,
        tool in 10_000u32..=1_000_000,
        logs_ql in 10_000u32..=1_000_000,
    ) {
        let (lo, hi) = (a.min(b), a.max(b));
        let worse = plan(&world(seed, lo, tool, logs_ql), action);
        let better = plan(&world(seed, hi, tool, logs_ql), action);
        no_worse(&better, &worse)?;
    }

    #[test]
    fn a_better_tool_never_lowers_chance_quality_or_speed(
        seed in any::<u64>(),
        action in any::<u16>(),
        skill in 0u32..=100_000_000,
        a in 10_000u32..=1_000_000,
        b in 10_000u32..=1_000_000,
        logs_ql in 10_000u32..=1_000_000,
    ) {
        let (lo, hi) = (a.min(b), a.max(b));
        let worse = plan(&world(seed, skill, lo, logs_ql), action);
        let better = plan(&world(seed, skill, hi, logs_ql), action);
        no_worse(&better, &worse)?;
        prop_assert!(better.tool_ql >= worse.tool_ql);
    }
}
