//! Save round trip (`docs/architecture.md` §12, §14): any world comes back
//! from its save text with the same hash and the same state, and saving
//! it again writes the same text (`to_text` is a fixed point).

use std::collections::BTreeMap;

use proptest::prelude::*;
use rules::save::{LoadNotes, SaveMeta, from_text, to_text};
use rules::state::{Activity, Instance, Rarity, StackKey};
use rules::{ActionId, Command, InstanceId, ItemId, Ql, Sim, TagId};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};
use shuyi_core::timer::Countdown;

use super::working;

/// The rarity of `n`.
fn rarity(n: u8) -> Rarity {
    match n % 4 {
        0 => Rarity::Common,
        1 => Rarity::Rare,
        2 => Rarity::Supreme,
        _ => Rarity::Fantastic,
    }
}

/// A world with every saved part filled from the numbers: work under way,
/// stacks of each rarity and tier (one locked), a split, a pin, a worn
/// instance, familiarity, coins, and the activity swapped for dead.
#[expect(clippy::too_many_arguments, reason = "one number per saved part")]
fn world(
    seed: u64,
    logs: u32,
    action: u16,
    steps: u32,
    r: u8,
    tier: u8,
    lock: bool,
    split: u32,
    lost: u32,
    wrap: u8,
) -> Sim {
    let mut sim = working(seed, logs, action);
    let _ = sim.apply(&Command::Advance { steps });
    let items = sim.content.items.len();
    let item = ItemId(u16::from(r) % items);
    let key = StackKey {
        item,
        rarity: rarity(r),
        tier: tier % 2,
    };
    let stack = sim.world.bank.stacks.entry(key).or_default();
    stack.put(u64::from(logs) + 1, Ql(split));
    stack.locked = lock;
    sim.world.bank.splits.insert(item, Ql(split));
    let actions = sim.content.actions.len();
    let pin_action = ActionId(u16::from(r) % actions);
    sim.world
        .settings
        .pins
        .entry(pin_action)
        .or_default()
        .insert(TagId(0), key);
    sim.world.familiarity.insert(pin_action, steps);
    let id = sim.world.new_instance();
    // Of what doesn't stack: a stacking one would load onto its stack.
    let singles = sim.content.items.iter().filter(|(_, def)| !def.stack);
    let singles: Vec<ItemId> = singles.map(|(id, _)| id).collect();
    let single = singles[usize::from(r) % singles.len()];
    let mut instance = Instance::new(single, Ql(split.max(10_000)));
    instance.best = instance.ql.add_capped(Ql(lost));
    instance.used = lost;
    instance.rarity = rarity(r / 4);
    instance.locked = lock;
    sim.world.bank.instances.insert(id, instance);
    sim.world.coins.0 += u64::from(steps);
    let clock = {
        let mut t = Countdown::new(steps.max(1));
        t.advance(steps / 2);
        t
    };
    sim.world.activity = match wrap % 2 {
        0 => sim.world.activity.clone(),
        _ => Activity::Dead {
            timer: clock,
            fight: None,
        },
    };
    sim
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_world_comes_back_from_its_save(
        seed in any::<u64>(),
        logs in 0u32..50,
        action in 0u16..8,
        steps in 0u32..20_000,
        r in any::<u8>(),
        tier in any::<u8>(),
        lock in any::<bool>(),
        split in 0u32..=1_000_000,
        lost in 0u32..=1_000_000,
        wrap in any::<u8>(),
        saved_at in any::<u64>(),
    ) {
        let sim = world(seed, logs, action, steps, r, tier, lock, split, lost, wrap);
        let made = Made::new("props", ContentHash(sim.content.fingerprint));
        let meta = SaveMeta {
            saved_at_ms: saved_at,
            newest_wall_ms: saved_at,
            orphans: BTreeMap::new(),
            opened: String::new(),
            guide: seed.to_string(),
        };
        let text = to_text(&sim, &made, &meta);
        let (back, back_meta, notes) = match from_text(sim.content.clone(), &text) {
            Ok(loaded) => loaded,
            Err(e) => return Err(TestCaseError::fail(format!("{e:?}"))),
        };
        prop_assert_eq!(back.hash(), sim.hash());
        prop_assert_eq!(&back.world, &sim.world);
        prop_assert_eq!(&back_meta, &meta);
        prop_assert_eq!(notes, LoadNotes::default());
        prop_assert_eq!(to_text(&back, &made, &back_meta), text);
        prop_assert!(back.world.bank.instances.contains_key(&InstanceId(back.world.next_instance - 1)));
    }
}
