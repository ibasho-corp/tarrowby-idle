//! Conservation (`docs/architecture.md` §14, tickets 0205 and 0406):
//! whatever is worked, sold or bought, each item's units at the start plus
//! those produced and bought equal those at the end plus those consumed
//! (inputs used) and sold.

use std::collections::BTreeMap;

use proptest::prelude::*;
use rules::shop::ShopCmd;
use rules::{Command, Event, ItemId, ShopId, Sim};
use shuyi_core::TurnRules;

use super::working;

/// Every unit and instance of each item the bank holds, loose or in bundles.
fn holdings(sim: &Sim) -> BTreeMap<ItemId, i128> {
    let mut held = BTreeMap::new();
    for (key, stack) in &sim.world.bank.stacks {
        *held.entry(key.item).or_insert(0) += i128::from(stack.count);
    }
    for instance in sim.world.bank.instances.values() {
        *held.entry(instance.item).or_insert(0) += 1;
    }
    for (key, piles) in &sim.world.bank.bundles {
        let units: u64 = piles.iter().map(rules::state::Pile::count).sum();
        *held.entry(key.item).or_insert(0) += i128::from(units);
    }
    held.retain(|_, n| *n != 0);
    held
}

/// Adds what `events` produced and bought, takes away what they consumed
/// and sold.
fn book(ledger: &mut BTreeMap<ItemId, i128>, events: &[Event]) {
    for e in events {
        let (item, n) = match e {
            Event::Got { key, count, .. } => (key.item, i128::from(*count)),
            Event::Made { item, .. } => (*item, 1),
            Event::Used { key, count } => (key.item, -i128::from(*count)),
            Event::Sold { item, count, .. } => (*item, -i128::from(*count)),
            Event::Bought { item, count, .. } => (*item, i128::from(*count)),
            _ => continue,
        };
        *ledger.entry(item).or_insert(0) += n;
    }
    ledger.retain(|_, n| *n != 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn start_plus_produced_and_bought_is_end_plus_consumed_and_sold(
        seed in any::<u64>(),
        logs in 0u32..30,
        action in any::<u16>(),
        picks in proptest::collection::vec(any::<u32>(), 1..12),
        // Short advances: the live sink keeps every event of each.
        steps in proptest::collection::vec(1u32..4_000, 1..12),
        // A purchase before each pick: (offer, count), refused or not.
        buys in proptest::collection::vec((0u16..3, 1u32..4), 12),
    ) {
        let mut sim = working(seed, logs, action);
        let mut ledger = holdings(&sim);
        for ((pick, steps), (offer, count)) in picks.into_iter().zip(steps).zip(buys) {
            let buy = Command::Shop(ShopCmd::Buy { shop: ShopId(0), offer, count });
            if let Ok(events) = sim.apply(&buy) {
                book(&mut ledger, &events);
            }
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
