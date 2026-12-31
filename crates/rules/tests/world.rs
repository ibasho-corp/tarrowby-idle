//! The world comes alive (ticket 0204): a new world from the start part,
//! `Start` and `Stop`, completions (ticket 0205's engine), the bank's tag picks and
//! pins, `legal_commands`' order and the cheats.

use std::sync::Arc;

use rules::allow::{Rule, Taker};
use rules::content::fixtures::{TINY, tiny};
use rules::content::kinds::action::Req;
use rules::content::{Content, ContentFile};
use rules::settings::SettingCmd;
use rules::state::{Activity, PlaySettings, StackKey, Until};
use rules::{ActionId, Command, Event, ItemId, Pts, Ql, Refusal, Sim, StopReason};
use shuyi_core::TurnRules;

fn sim() -> Sim {
    Sim::new(tiny(), 7)
}

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn start(action: ActionId) -> Command {
    Command::Start {
        action,
        target: None,
        until: Until::Forever,
    }
}

/// The tiny content with one more action, which takes two of any log.
fn with_tag_input() -> Arc<Content> {
    let extra = r#"(
        actions: [
            (id: "split_logs", skill: "carpentry", kind: Make, never_fails: true, tab: "saw", time: "1s",
             difficulty: "1", base_gain: "0.01", inputs: [Tag(tag: "log", count: 2)],
             outputs: [(item: "plank_birch")]),
        ],
        text: {"action.split_logs": "Split logs"},
    )"#;
    let files = [
        ContentFile {
            path: "tiny.ron",
            text: TINY,
        },
        ContentFile {
            path: "extra.ron",
            text: extra,
        },
    ];
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("doesn't build: {errors:?}"),
    }
}

#[test]
fn a_new_world_comes_from_the_start_part() {
    let sim = sim();
    let w = &sim.world;
    assert_eq!(w.skills.len(), usize::from(sim.content.skills.len()));
    assert_eq!(w.chars.len(), usize::from(sim.content.chars.len()));
    assert_eq!(w.chars[0], Pts::points(10), "a characteristic's own start");
    assert_eq!(w.coins, rules::Coins(50));
    assert_eq!(w.bank.slots, 24);
    let tools: Vec<_> = w.bank.instances.values().map(|i| (i.item, i.ql)).collect();
    assert_eq!(
        tools,
        vec![
            (item(&sim, "hatchet"), Ql(200_000)),
            (item(&sim, "saw"), Ql(200_000))
        ]
    );
    assert_eq!(w.next_instance, 2);
    assert_eq!(w.activity, Activity::Idle);
    assert_eq!(
        Sim::new(tiny(), 7).hash(),
        sim.hash(),
        "same seed, same world"
    );
    assert_ne!(
        Sim::new(tiny(), 8).hash(),
        sim.hash(),
        "the seed is in the world"
    );
}

/// How many attempts `events` completed, and how many succeeded.
fn completed(events: &[Event]) -> (u64, u64) {
    events.iter().fold((0, 0), |(n, ok), e| match e {
        Event::Completed { success, .. } => (n + 1, ok + u64::from(*success)),
        _ => (n, ok),
    })
}

#[test]
fn gathering_gives_items_in_the_plans_range_and_stop_goes_idle() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    let log = StackKey::common(item(&sim, "log_birch"));
    let plan = sim.plan(fell, None).unwrap();
    assert_eq!(plan.missing, Vec::new());
    assert_eq!(sim.apply(&start(fell)), Ok(Vec::new()));
    assert!(matches!(sim.world.activity, Activity::Working(ref w) if w.action == fell));
    // Nothing until the plan's last step, then one attempt.
    sim.apply(&Command::Advance {
        steps: plan.steps - 1,
    })
    .unwrap();
    assert_eq!(sim.world.stats.completions, 0);
    let events = sim.apply(&Command::Advance { steps: 1 }).unwrap();
    assert_eq!(completed(&events).0, 1);
    // Many more: one log a success (the live sink sums them), their
    // average in the plan's range.
    let events = sim.apply(&Command::Advance { steps: 30 * 60 }).unwrap();
    let (_, successes) = completed(&events);
    assert!(successes > 0);
    let got: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Got { key, count, ql } => Some((*key, *count, *ql)),
            _ => None,
        })
        .collect();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].0, got[0].1), (log, successes));
    assert!((plan.ql.0..=plan.ql.1).contains(&got[0].2));
    assert_eq!(completed(&events).0 + 1, sim.world.stats.completions);
    let logs = sim.world.bank.count(log);
    assert!(logs >= successes && logs <= successes + 1);
    assert_eq!(sim.apply(&Command::Stop), Ok(Vec::new()));
    assert_eq!(sim.world.activity, Activity::Idle);
    sim.apply(&Command::Advance { steps: 3_600 }).unwrap();
    assert_eq!(sim.world.bank.count(log), logs, "idle gathers nothing");
    assert_eq!(sim.apply(&Command::Stop), Ok(Vec::new()), "stop when idle");
}

#[test]
fn making_consumes_inputs_and_stops_when_they_run_out() {
    let mut sim = sim();
    let saw = action(&sim, "saw_plank_birch");
    let log = item(&sim, "log_birch");
    let plank = StackKey::common(item(&sim, "plank_birch"));
    assert_eq!(sim.check(&start(saw)), Err(Refusal::NoInputs(log)));
    sim.world
        .bank
        .put(log, rules::state::Rarity::Common, 2, Ql(300_000));
    let plan = sim.plan(saw, None).unwrap();
    assert_eq!(plan.takes.len(), 1);
    assert_eq!(plan.takes[0].ql, Ql(300_000));
    sim.apply(&start(saw)).unwrap();
    let events = sim.apply(&Command::Advance { steps: 10_000 }).unwrap();
    // Each success takes one log and gives four planks (a failure keeps it:
    // half of one, floored); the second takes the last log, so it stops at
    // once.
    let (attempts, successes) = completed(&events);
    assert!(attempts >= 2);
    assert_eq!(successes, 2);
    assert_eq!(sim.world.bank.count(plank), 4 * successes);
    if successes > 0 {
        let ql = sim.world.bank.stack(plank).unwrap().ql();
        assert!((plan.ql.0..=plan.ql.1).contains(&ql));
    }
    assert_eq!(sim.world.bank.count(StackKey::common(log)), 0);
    assert_eq!(sim.world.activity, Activity::Idle);
    assert_eq!(
        events.last(),
        Some(&Event::Stopped {
            why: StopReason::OutOfInputs(log)
        })
    );
    assert!(events.contains(&Event::Used {
        key: StackKey::common(log),
        count: 2
    }));
    assert_eq!(sim.world.now, rules::Steps(10_000));
}

#[test]
fn until_count_stops_after_that_many() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    let log = StackKey::common(item(&sim, "log_birch"));
    sim.apply(&Command::Start {
        action: fell,
        target: None,
        until: Until::Count(3),
    })
    .unwrap();
    let events = sim.apply(&Command::Advance { steps: 100_000 }).unwrap();
    let (attempts, successes) = completed(&events);
    assert_eq!(attempts, 3);
    assert_eq!(sim.world.bank.count(log), successes);
    assert_eq!(
        events.last(),
        Some(&Event::Stopped {
            why: StopReason::UntilMet
        })
    );
    let events = sim
        .apply(&Command::Start {
            action: fell,
            target: None,
            until: Until::Count(0),
        })
        .unwrap();
    assert_eq!(
        events,
        vec![Event::Stopped {
            why: StopReason::UntilMet
        }]
    );
    assert_eq!(sim.world.activity, Activity::Idle);
}

#[test]
fn a_full_bank_stops_no_gathering() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    sim.world.bank.slots = 0;
    assert_eq!(sim.check(&start(fell)), Ok(()));
    sim.world.bank.slots = 1;
    sim.apply(&start(fell)).unwrap();
    sim.apply(&Command::Advance { steps: 720 }).unwrap();
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    // The oak log's stack takes the last slot: the birch logs go to the hold.
    let oak = item(&sim, "log_oak");
    sim.world
        .bank
        .put(oak, rules::state::Rarity::Common, 1, Ql(100_000));
    sim.world
        .bank
        .take(StackKey::common(item(&sim, "log_birch")), 2);
    let events = sim.apply(&Command::Advance { steps: 3_600 }).unwrap();
    let birch = item(&sim, "log_birch");
    let held = |e: &Event| matches!(e, Event::Held { item, .. } if *item == birch);
    assert!(events.iter().any(held), "{events:?}");
    assert!(matches!(sim.world.activity, Activity::Working(_)));
}

#[cfg(feature = "cheats")]
#[test]
fn a_cheat_gives_food_to_a_full_bank_and_nothing_else() {
    use rules::cheat::CheatCmd;
    let content = rules::content::fixtures::with_pantry();
    let mut sim = Sim::new(content, 5);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    for (name, fits) in [("salt", Ok(())), ("stone", Err(Refusal::BankFull))] {
        let item = item(&sim, name);
        let (rarity, ql) = (rules::state::Rarity::Common, Ql(200_000));
        let grant = CheatCmd::Grant { item, count: 2, ql };
        let stock = CheatCmd::Stock {
            item,
            rarity,
            count: 2,
            ql,
            best: ql,
        };
        for cheat in [grant, stock] {
            let done = sim.apply(&Command::Cheat(cheat)).map(|_| ());
            assert_eq!(done, fits, "{name}");
        }
        // A rare one takes no slot.
        let rare = CheatCmd::Stock {
            item,
            rarity: rules::state::Rarity::Rare,
            count: 2,
            ql,
            best: ql,
        };
        assert!(sim.apply(&Command::Cheat(rare)).is_ok(), "{name}");
    }
}

#[test]
fn the_last_of_an_input_gives_its_slot_to_what_it_becomes() {
    let mut sim = sim();
    let (saw, log) = (action(&sim, "saw_plank_birch"), item(&sim, "log_birch"));
    let content = sim.content.clone();
    sim.world.bank.stacks.clear();
    sim.world.grant(&content, log, 1, Ql(100_000));
    sim.world.bank.slots = sim.world.bank.used(&content);
    assert_eq!(sim.check(&start(saw)), Ok(()));
    // Locked, it is never used up; nor does it give its slot while one is left.
    let key = StackKey::common(log);
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = true;
    assert_eq!(sim.check(&start(saw)), Err(Refusal::NoInputs(log)));
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = false;
    sim.world.grant(&content, log, 1, Ql(100_000));
    assert_eq!(sim.check(&start(saw)), Err(Refusal::BankFull));
}

#[test]
fn starting_checks_requirements_tools_and_ids() {
    let mut sim = sim();
    let oak = action(&sim, "fell_oak");
    let woodcutting = sim.content.skills.find("woodcutting").unwrap().0;
    let refused = sim.check(&start(oak));
    assert_eq!(
        refused,
        Err(Refusal::Locked(Req::Skill(woodcutting, Pts::points(10))))
    );
    assert!(!sim.unlocked(oak));
    sim.world.skills[usize::from(woodcutting.0)] = Pts::points(10);
    assert!(sim.unlocked(oak));
    assert_eq!(sim.check(&start(oak)), Ok(()));
    sim.world.bank.instances.clear();
    let felling = sim.content.tool_kinds.get("felling").unwrap();
    assert_eq!(sim.check(&start(oak)), Err(Refusal::NoTool(felling)));
    assert_eq!(
        sim.check(&start(ActionId(sim.content.actions.len()))),
        Err(Refusal::Unknown)
    );
}

#[test]
fn legal_commands_come_in_a_fixed_order() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    // Idle, no logs, woodcutting 0: only birch can be felled; the edge of
    // the wood can be fought in with the hatchet.
    let engage = Command::Fight(rules::combat::FightCmd::Engage {
        area: rules::AreaId(0),
        creature: None,
    });
    assert_eq!(
        sim.legal_commands(),
        vec![
            start(fell),
            engage.clone(),
            Command::Advance { steps: 36_000 }
        ]
    );
    sim.apply(&start(fell)).unwrap();
    let log = StackKey::common(item(&sim, "log_birch"));
    while sim.world.bank.count(log) == 0 {
        sim.apply(&Command::Advance { steps: 60 }).unwrap();
    }
    let saw = action(&sim, "saw_plank_birch");
    assert_eq!(
        sim.legal_commands(),
        vec![
            Command::Stop,
            start(saw),
            engage,
            Command::Advance { steps: 36_000 }
        ]
    );
    for command in sim.legal_commands() {
        assert_eq!(sim.check(&command), Ok(()), "{command:?}");
    }
}

#[test]
fn tag_inputs_take_the_pin_else_the_highest_quality_then_the_lowest_item() {
    let content = with_tag_input();
    let mut sim = Sim::new(content.clone(), 3);
    let split = action(&sim, "split_logs");
    let log_tag = content.tags.get("log").unwrap();
    let birch = item(&sim, "log_birch");
    let oak = item(&sim, "log_oak");
    let common = rules::state::Rarity::Common;
    let settings = PlaySettings::default();
    let any_log = Rule::new(&content, &settings, (Taker::Any, log_tag));
    let bank = &mut sim.world.bank;
    let birch_key = bank.put(birch, common, 5, Ql(300_000));
    let oak_key = bank.put(oak, common, 5, Ql(300_000));
    assert_eq!(
        bank.pick_tag(&any_log, 2, None, None),
        Some(birch_key),
        "a tie in quality: the lower item"
    );
    bank.put(oak, common, 1, Ql(900_000));
    assert_eq!(
        bank.pick_tag(&any_log, 2, None, None),
        Some(oak_key),
        "the higher quality"
    );
    assert_eq!(
        bank.pick_tag(&any_log, 7, None, None),
        None,
        "no one stack holds seven"
    );
    // A pin wins while it qualifies.
    let pin = Command::Setting(SettingCmd::Pin {
        action: split,
        tag: log_tag,
        stack: Some(birch_key),
    });
    sim.apply(&pin).unwrap();
    sim.apply(&start(split)).unwrap();
    sim.apply(&Command::Advance { steps: 60 }).unwrap();
    assert_eq!(sim.world.bank.count(birch_key), 3);
    assert_eq!(sim.world.bank.count(oak_key), 6);
    // A pin on a stack of an item without the tag, or an action without
    // the tag input, is refused and changes nothing.
    let before = sim.hash();
    let plank = StackKey::common(item(&sim, "plank_birch"));
    for bad in [
        SettingCmd::Pin {
            action: split,
            tag: log_tag,
            stack: Some(plank),
        },
        SettingCmd::Pin {
            action: action(&sim, "fell_birch"),
            tag: log_tag,
            stack: None,
        },
    ] {
        assert_eq!(
            sim.apply(&Command::Setting(bad.clone())),
            Err(Refusal::Unknown),
            "{bad:?}"
        );
    }
    assert_eq!(sim.hash(), before);
    sim.apply(&Command::Setting(SettingCmd::Pin {
        action: split,
        tag: log_tag,
        stack: None,
    }))
    .unwrap();
    assert!(sim.world.settings.pins.is_empty());
}

#[cfg(feature = "cheats")]
#[test]
fn cheats_grant_items_and_set_skills() {
    use rules::Holding;
    use rules::cheat::CheatCmd;
    let mut sim = sim();
    let log = item(&sim, "log_oak");
    let saw = item(&sim, "saw");
    let events = sim
        .apply(&Command::Cheat(CheatCmd::Grant {
            item: log,
            count: 4,
            ql: Ql(0),
        }))
        .unwrap();
    assert_eq!(
        events,
        vec![Event::Got {
            key: StackKey::common(log),
            count: 4,
            ql: Ql::MIN_MADE
        }]
    );
    let events = sim
        .apply(&Command::Cheat(CheatCmd::Grant {
            item: saw,
            count: 2,
            ql: Ql(500_000),
        }))
        .unwrap();
    // Both, and the first in the place of the poorer saw there was.
    let [
        Event::Made { instance, .. },
        Event::Made { .. },
        Event::TookOver { from, to, .. },
    ] = &events[..]
    else {
        panic!("{events:?}");
    };
    assert_eq!((from.item, from.ql), (saw, Ql(200_000)));
    assert!(!sim.world.bank.instances.own().contains_key(instance));
    // Two alike are counted, by one number.
    let Holding::Instance(now) = to.what else {
        panic!("{to:?}");
    };
    assert_eq!((to.item, to.ql), (saw, Ql(500_000)));
    assert_eq!(sim.world.bank.instances.count(now), 2);
    assert_eq!(sim.world.bank.instances.len(), 4);
    let skill = rules::SkillId(1);
    sim.apply(&Command::Cheat(CheatCmd::SetSkill {
        skill,
        to: Pts(u32::MAX),
    }))
    .unwrap();
    assert_eq!(sim.world.skill(skill), Pts::MAX);
    assert_eq!(
        sim.apply(&Command::Cheat(CheatCmd::Grant {
            item: ItemId(999),
            count: 1,
            ql: Ql::MAX
        })),
        Err(Refusal::Unknown)
    );
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let content = sim.content.clone();
    let mut stacks = content.items.iter().filter(|(_, def)| def.stack);
    let new = stacks.find(|(item, _)| !sim.world.bank.owns(*item));
    let (new, _) = new.expect("something not held");
    assert_eq!(
        sim.apply(&Command::Cheat(CheatCmd::Grant {
            item: new,
            count: 1,
            ql: Ql::MAX
        })),
        Err(Refusal::BankFull)
    );
}

/// A lock keeps a thing from being used up too, by any input of work; what
/// isn't locked goes on being used.
#[test]
fn work_never_uses_up_what_is_locked() {
    let mut sim = sim();
    let (saw, log) = (action(&sim, "saw_plank_birch"), item(&sim, "log_birch"));
    let content = sim.content.clone();
    sim.world.bank.stacks.clear();
    sim.world.bank.splits.insert(log, Ql(300_000));
    sim.world.grant(&content, log, 40, Ql(500_000));
    sim.world.grant(&content, log, 2, Ql(100_000));
    let fine = StackKey::common(log);
    sim.world.bank.stacks.get_mut(&fine).unwrap().locked = true;
    sim.apply(&start(saw)).unwrap();
    for _ in 0..100 {
        sim.apply(&Command::Advance { steps: 600 }).unwrap();
    }
    assert_eq!(sim.world.bank.count(fine), 40);
    assert_eq!(sim.world.activity, Activity::Idle, "out of the plain ones");
    assert_eq!(sim.check(&start(saw)), Err(Refusal::NoInputs(log)));
}
