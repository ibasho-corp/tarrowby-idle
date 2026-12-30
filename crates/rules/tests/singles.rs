//! The single things of a bank are found by their item as a walk over all of them
//! finds them (ticket 0703), whatever came in, went or was put in another's place.

use std::collections::BTreeMap;

use proptest::prelude::*;
use rules::content::fixtures::tiny;
use rules::ids::InstanceId;
use rules::state::singles::Uses;
use rules::state::{Instance, Singles};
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
            prop_assert_eq!(own.of_items(&asked), walk(&|i| asked.contains(&i)));
        }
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
