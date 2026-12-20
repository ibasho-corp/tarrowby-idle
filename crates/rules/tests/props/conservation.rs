//! Conservation (`docs/architecture.md` §14, ticket 0205): whatever is
//! worked, each item's units at the start plus those produced equal those
//! at the end plus those consumed (inputs used, tools broken).

use std::collections::BTreeMap;

use proptest::prelude::*;
use rules::{Command, Event, ItemId, Sim};
use shuyi_core::TurnRules;

use super::working;

/// Every unit and instance of each item the bank holds.
fn holdings(sim: &Sim) -> BTreeMap<ItemId, i128> {
    let mut held = BTreeMap::new();
    for (key, stack) in &sim.world.bank.stacks {
        *held.entry(key.item).or_insert(0) += i128::from(stack.count);
    }
    for instance in sim.world.bank.instances.values() {
        *held.entry(instance.item).or_insert(0) += 1;
    }
    held.retain(|_, n| *n != 0);
    held
}

/// Adds what `events` produced and takes away what they consumed.
fn book(ledger: &mut BTreeMap<ItemId, i128>, events: &[Event]) {
    for e in events {
        let (item, n) = match e {
            Event::Got { key, count, .. } => (key.item, i128::from(*count)),
            Event::Made { item, .. } => (*item, 1),
            Event::Used { key, count } => (key.item, -i128::from(*count)),
            Event::Broke { item } => (*item, -1),
            _ => continue,
        };
        *ledger.entry(item).or_insert(0) += n;
    }
    ledger.retain(|_, n| *n != 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn start_plus_produced_is_end_plus_consumed(
        seed in any::<u64>(),
        logs in 0u32..30,
        action in any::<u16>(),
        picks in proptest::collection::vec(any::<u32>(), 1..12),
        // Short advances: the live sink keeps every event of each.
        steps in proptest::collection::vec(1u32..4_000, 1..12),
    ) {
        let mut sim = working(seed, logs, action);
        let mut ledger = holdings(&sim);
        for (pick, steps) in picks.into_iter().zip(steps) {
            let legal = sim.legal_commands();
            let n = u32::try_from(legal.len()).unwrap();
            let command = legal[usize::try_from(pick % n).unwrap()].clone();
            if !matches!(command, Command::Advance { .. }) {
                let events = sim.apply(&command).unwrap();
                book(&mut ledger, &events);
            }
            let events = sim.apply(&Command::Advance { steps }).unwrap();
            book(&mut ledger, &events);
            prop_assert_eq!(&ledger, &holdings(&sim));
        }
    }
}
