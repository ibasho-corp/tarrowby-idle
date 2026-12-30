//! The single things of a bank are found by their item as a walk over all of them
//! finds them (ticket 0703), whatever came in, went or was put in another's place.

use std::collections::BTreeMap;

use proptest::prelude::*;
use rules::content::fixtures::tiny;
use rules::ids::InstanceId;
use rules::state::singles::{Uses, address, turn};
use rules::state::{Instance, Rarity, Singles};
use rules::{ItemId, Ql};

/// Something done to the things.
#[derive(Clone, Debug)]
enum Do {
    Put(u32, u16, u32),
    Take(u32),
    /// Keeps those of an even item, or of an odd one.
    Keep(u16),
    Change(u32, u32),
    Clear,
    Collect,
    Save,
}

fn things() -> impl Strategy<Value = Do> {
    let id = || 0u32..30;
    prop_oneof![
        12 => (id(), 0u16..12, 1u32..1_000_000).prop_map(|(id, item, ql)| Do::Put(id, item, ql)),
        6 => id().prop_map(Do::Take),
        1 => (0u16..2).prop_map(Do::Keep),
        2 => (id(), 1u32..1_000_000).prop_map(|(id, ql)| Do::Change(id, ql)),
        1 => Just(Do::Clear),
        1 => Just(Do::Collect),
        1 => Just(Do::Save),
    ]
}

proptest! {
    #[test]
    fn things_are_found_by_item_as_by_a_walk(
        all in proptest::collection::vec(things(), 1..80),
        asked in proptest::collection::btree_set(0u16..14, 0..8),
    ) {
        let asked: Vec<ItemId> = asked.into_iter().map(ItemId).collect();
        let mut own = Singles::default();
        let mut plain: BTreeMap<InstanceId, Instance> = BTreeMap::new();
        for one in all {
            match one {
                Do::Put(id, item, ql) => {
                    let (id, thing) = (InstanceId(id), Instance::new(ItemId(item), Ql(ql)));
                    prop_assert_eq!(own.insert(id, thing.clone()), plain.insert(id, thing));
                }
                Do::Take(id) => {
                    let id = InstanceId(id);
                    prop_assert_eq!(own.remove(&id), plain.remove(&id));
                }
                Do::Keep(odd) => {
                    own.retain(|_, held| held.item.0 % 2 == odd);
                    plain.retain(|_, held| held.item.0 % 2 == odd);
                }
                Do::Change(id, ql) => {
                    let id = InstanceId(id);
                    if let Some(held) = own.get_mut(&id) {
                        held.ql = Ql(ql);
                    }
                    if let Some(held) = plain.get_mut(&id) {
                        held.ql = Ql(ql);
                    }
                }
                Do::Clear => {
                    own.clear();
                    plain.clear();
                }
                Do::Collect => own = own.iter().map(|(id, held)| (*id, held.clone())).collect(),
                Do::Save => {
                    let text = ron::to_string(&own).unwrap();
                    let back: Singles = ron::from_str(&text).unwrap();
                    prop_assert_eq!(&back, &own);
                    own = back;
                }
            }
            prop_assert_eq!(own.own(), &plain);
            let walk = |is: &dyn Fn(ItemId) -> bool| {
                let held = plain.iter().filter(|(_, held)| is(held.item));
                held.map(|(id, held)| (*id, held)).collect::<Vec<_>>()
            };
            for item in (0..14).map(ItemId) {
                prop_assert_eq!(own.of(item).collect::<Vec<_>>(), walk(&|i| i == item));
            }
            // To pick one from, they come in the order in which equal ones are used.
            let mut to_pick = walk(&|i| asked.contains(&i));
            to_pick.sort_by(turn);
            prop_assert_eq!(own.of_items(&asked), to_pick);
        }
    }
}

proptest! {
    /// Hundreds taken out at once are those taken out one after another.
    #[test]
    fn many_taken_out_at_once_are_as_one_by_one(
        held in proptest::collection::vec((0u32..10_000, 1u64..4), 150..400),
        asked in proptest::collection::vec((0u32..10_000, 0u64..5), 0..200),
        best_first in any::<bool>(),
    ) {
        let id = |at| address(ItemId(3), Rarity::Rare, Ql(at * Ql::HUNDREDTH)).unwrap();
        let mut all = Singles::default();
        for &(at, n) in &held {
            let mut thing = Instance::new(ItemId(3), Ql(at * Ql::HUNDREDTH));
            thing.rarity = Rarity::Rare;
            all.add(&thing, n);
        }
        // Half of those there, and some that may not be.
        let there = held.iter().step_by(2).copied();
        let mut ids: Vec<_> = there.chain(asked).map(|(at, n)| (id(at), n)).collect();
        ids.sort_unstable();
        if best_first {
            ids.reverse();
        }
        for few in [&ids[..], &ids[..20]] {
            let (mut once, mut each) = (all.clone(), all.clone());
            let out = once.split(few);
            let mut taken = Singles::default();
            for &(id, n) in few {
                if let Some(copies) = each.remove_many(id, n) {
                    taken.add(&copies.thing, copies.count);
                }
            }
            prop_assert_eq!((&once, &out), (&each, &taken));
            let mut back = once;
            back.append(out);
            prop_assert_eq!(&back, &all);
        }
        let every: Vec<_> = all.entries().map(|(id, _, n)| (id, n)).collect();
        let out = all.split(&every);
        prop_assert!(all.is_empty() && out.entries().count() == every.len());
    }
}

#[test]
fn the_content_knows_the_tools_of_each_kind() {
    let content = tiny();
    assert_eq!(content.uses, Uses::of(&content));
    let tools = content.items.iter().filter(|(_, def)| def.tool.is_some());
    let listed: usize = content.uses.tools.values().map(Vec::len).sum();
    assert_eq!(listed, tools.count());
    assert!(listed > 0);
}

proptest! {
    /// Of some items asked for together the best of each kind of plain copies comes, as
    /// in the list of all kinds, however few or many are asked for or there.
    #[test]
    fn of_many_items_the_best_of_each_kind_comes(
        held in proptest::collection::vec((0u16..60, 0u32..100, any::<bool>()), 0..80),
        asked in proptest::collection::btree_set(0u16..60, 0..60),
    ) {
        let mut all = Singles::default();
        for &(item, ql, rare) in &held {
            let mut thing = Instance::new(ItemId(item), Ql(ql * Ql::SCALE));
            thing.rarity = if rare { Rarity::Fantastic } else { Rarity::Common };
            all.add(&thing, 1);
        }
        let asked: Vec<ItemId> = asked.into_iter().map(ItemId).collect();
        let slow = all.rows().filter(|(_, thing, _)| asked.contains(&thing.item));
        let slow: Vec<_> = slow.map(|(id, thing, _)| (id, thing)).collect();
        prop_assert_eq!(all.of_items(&asked), slow);
    }
}
