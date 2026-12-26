//! Refusal is pure (`docs/architecture.md` §7.1): a refused command leaves
//! the hash unchanged, `check` never changes anything, and `check` says
//! what `apply` does.

use proptest::prelude::*;
use rules::gear::ToolPick;
use rules::ids::ToolKind;
use rules::settings::SettingCmd;
use rules::state::{Rarity, StackKey, Until};
use rules::{ActionId, Command, InstanceId, ItemId, Ql, SkillId, TagId};
use shuyi_core::TurnRules;

use super::working;

/// Any command the rules have, with ids in and past the content's range.
fn command() -> impl Strategy<Value = Command> {
    let until = prop_oneof![
        Just(Until::Forever),
        (0u32..5).prop_map(Until::Count),
        (0u32..=1_000_000).prop_map(|q| Until::QlAtLeast(Ql(q))),
    ];
    let key = (0u16..8, 0u8..2).prop_map(|(i, t)| StackKey {
        item: ItemId(i),
        rarity: Rarity::Common,
        tier: t,
    });
    prop_oneof![
        (0u32..2_000).prop_map(|steps| Command::Advance { steps }),
        (0u16..6, proptest::option::of(0u32..4), until).prop_map(|(a, t, until)| {
            Command::Start {
                action: ActionId(a),
                target: t.map(InstanceId),
                until,
            }
        }),
        Just(Command::Stop),
        (any::<u64>()).prop_map(|seconds| Command::Away { seconds }),
        (any::<u32>()).prop_map(|steps| Command::CatchUp { steps }),
        (0u16..6, 0u16..4, proptest::option::of(key)).prop_map(|(a, t, stack)| {
            Command::Setting(SettingCmd::Pin {
                action: ActionId(a),
                tag: TagId(t),
                stack,
            })
        }),
        (0u16..4, proptest::option::of(0u16..4), tool_pick()).prop_map(|(kind, skill, pick)| {
            Command::Setting(SettingCmd::Tool {
                kind: ToolKind(kind),
                skill: skill.map(SkillId),
                pick,
            })
        }),
        cheat(),
    ]
}

fn tool_pick() -> impl Strategy<Value = Option<ToolPick>> {
    prop_oneof![
        Just(None),
        Just(Some(ToolPick::Best)),
        (0u16..12).prop_map(|i| Some(ToolPick::Item(ItemId(i)))),
    ]
}

#[cfg(feature = "cheats")]
fn cheat() -> impl Strategy<Value = Command> {
    use rules::cheat::CheatCmd;
    prop_oneof![
        (0u16..8, 0u32..40, 0u32..=1_200_000).prop_map(|(i, count, q)| {
            Command::Cheat(CheatCmd::Grant {
                item: ItemId(i),
                count,
                ql: Ql(q),
            })
        }),
        (0u16..3, any::<u32>()).prop_map(|(s, to)| {
            Command::Cheat(CheatCmd::SetSkill {
                skill: rules::SkillId(s),
                to: rules::Pts(to),
            })
        }),
    ]
}

#[cfg(not(feature = "cheats"))]
fn cheat() -> impl Strategy<Value = Command> {
    Just(Command::Stop)
}

proptest! {
    #[test]
    fn a_refused_command_changes_nothing(
        seed in any::<u64>(),
        logs in 0u32..3,
        action in any::<u16>(),
        slots in 0u16..6,
        commands in proptest::collection::vec(command(), 1..24),
    ) {
        let mut sim = working(seed, logs, action);
        if slots > 0 {
            // A nearly full bank, so room refusals come up too.
            sim.world.bank.slots = sim.world.bank.used(&sim.content) + slots - 1;
        }
        for command in commands {
            let before = sim.hash();
            let world = sim.world.clone();
            let checked = sim.check(&command);
            prop_assert_eq!(sim.hash(), before, "check changed the world: {:?}", command);
            match sim.apply(&command) {
                Ok(_) => prop_assert_eq!(checked, Ok(()), "{:?}", command),
                Err(refusal) => {
                    prop_assert_eq!(checked, Err(refusal), "{:?}", command);
                    prop_assert_eq!(sim.hash(), before, "{:?}", command);
                    prop_assert_eq!(&sim.world, &world);
                }
            }
        }
    }
}
