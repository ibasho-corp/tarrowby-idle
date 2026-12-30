//! Blood draughts and the wishbone (ticket 0395): a draught helps its skill's
//! work and runs only in it, the same world however the time is cut; a wishbone
//! makes a single thing a tier rarer, once.

use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::BankCmd;
use rules::content::fixtures::{PARTS, TINY};
use rules::content::{Content, ContentFile};
use rules::draughts::{self, DraughtCmd, DraughtEvent};
use rules::rarity::{How, RareCmd, pass};
use rules::save::{self, SaveMeta};
use rules::state::{Instance, Rarity, StackKey, Until};
use rules::{Command, Event, Holding, InstanceId, ItemId, Pts, Ql, Refusal, Sim, Steps, VecSink};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u32 = 216_000;

const BLOOD: &str = r#"(
    items: [
        (id: "wood_draught", stack: true, tags: ["draught"], weight: "9g", value: "9.00c", icon: "w",
         draught: (skill: "woodcutting", lasts: "2h",
                   mods: [(target: Effective(Skill("woodcutting")), op: Add("8"))])),
        (id: "saw_draught", stack: true, tags: ["draught"], weight: "9g", value: "9.00c", icon: "s",
         draught: (skill: "carpentry", lasts: "2h",
                   mods: [(target: Effective(Skill("carpentry")), op: Add("8"))])),
        (id: "bone", stack: true, tags: ["wishbone"], weight: "9g", value: "0.01c", icon: "b"),
    ],
    text: {"item.wood_draught": "Wood", "item.wood_draught.about": "W.",
           "item.saw_draught": "Saw", "item.saw_draught.about": "S.",
           "item.bone": "Bone", "item.bone.about": "B."},
)"#;

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("parts.ron", PARTS), ("b.ron", BLOOD)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn item(sim: &Sim, name: &str) -> ItemId {
    let id = sim.content.items.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

/// A world with two of each draught and one wishbone.
fn stocked(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    for (name, n) in [("wood_draught", 2), ("saw_draught", 2), ("bone", 1)] {
        let item = item(&sim, name);
        sim.world.bank.put(item, Rarity::Common, n, Ql(300_000));
    }
    sim
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    sink.events
}

fn drink(sim: &Sim, name: &str) -> Command {
    let item = item(sim, name);
    let held = sim.world.bank.stacks_of(item).next();
    let key = held.map_or(StackKey::common(item), |(key, _)| key);
    Command::Draught(DraughtCmd::Drink(key))
}

/// Starts work of `skill` that goes on for ever: the first there is.
fn work(sim: &mut Sim, skill: &str) {
    let skill = sim.content.skills.names.get(skill).unwrap_or_default();
    let all = sim.content.actions_of_skill[&skill].clone();
    let started = all.into_iter().any(|action| {
        let start = Command::Start {
            action,
            target: None,
            until: Until::Forever,
        };
        sim.apply(&start).is_ok()
    });
    assert!(started, "nothing to do");
}

fn left(sim: &Sim) -> u32 {
    let draught = sim.world.buffs.draught;
    draught.map_or(0, |d| d.left.remaining())
}

fn reloaded(sim: &Sim) -> Sim {
    let text = save::to_text(sim, &Made::new("t", ContentHash(1)), &SaveMeta::default());
    let loaded = save::from_text(sim.content.clone(), &text);
    let (back, ..) = loaded.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(back.world, sim.world);
    back
}

#[test]
fn a_draught_helps_its_skill_and_runs_only_in_its_work() {
    let mut sim = stocked(1);
    let fell = sim.content.actions.names.get("fell_birch").unwrap();
    let skilled = |sim: &Sim| sim.plan(fell, None).unwrap().parts.eff();
    let before = skilled(&sim);
    let command = drink(&sim, "wood_draught");
    let events = run(&mut sim, &command);
    let wood = item(&sim, "wood_draught");
    assert!(events.contains(&Event::Draught(DraughtEvent::Drunk { item: wood })));
    assert_eq!(skilled(&sim).0, before.0 + 8 * Pts::SCALE);
    assert_eq!(left(&sim), 2 * HOUR);
    // Idle, and at a fight, it waits.
    run(&mut sim, &Command::Advance { steps: 3 * HOUR });
    assert_eq!(left(&sim), 2 * HOUR);
    let fight = Command::Fight(rules::combat::FightCmd::Engage {
        area: rules::AreaId(0),
        creature: None,
    });
    run(&mut sim, &fight);
    run(&mut sim, &Command::Advance { steps: HOUR });
    assert_eq!(left(&sim), 2 * HOUR);
    // In its own work it runs to its end, which is said once.
    work(&mut sim, "woodcutting");
    let events = run(
        &mut sim,
        &Command::Advance {
            steps: 2 * HOUR - 1,
        },
    );
    let over = |e: &&Event| matches!(e, Event::Draught(DraughtEvent::Over { .. }));
    assert_eq!((left(&sim), events.iter().filter(over).count()), (1, 0));
    let events = run(&mut sim, &Command::Advance { steps: HOUR });
    assert_eq!(events.iter().filter(over).count(), 1);
    assert_eq!(sim.world.buffs.draught, None);
    assert!(!sim.world.activity.is_idle(), "the work goes on");
}

#[test]
fn more_of_the_same_adds_and_another_kind_replaces() {
    let mut sim = stocked(2);
    for (name, hours) in [("wood_draught", 2), ("wood_draught", 4), ("saw_draught", 2)] {
        let command = drink(&sim, name);
        run(&mut sim, &command);
        assert_eq!(left(&sim), hours * HOUR);
    }
    let kind = sim.world.buffs.draught.map(|d| d.item);
    assert_eq!(kind, Some(item(&sim, "saw_draught")));
    // None left, no draught, and one that is locked.
    let none = drink(&sim, "wood_draught");
    assert_eq!(sim.check(&none), Err(Refusal::Unknown));
    let bone = drink(&sim, "bone");
    assert_eq!(sim.check(&bone), Err(Refusal::Unknown));
    let saw = item(&sim, "saw_draught");
    let (key, _) = sim.world.bank.stacks_of(saw).next().unwrap();
    let lock = Command::Bank(BankCmd::Lock {
        what: Holding::Stack(key),
        on: true,
    });
    run(&mut sim, &lock);
    let command = drink(&sim, "saw_draught");
    assert_eq!(
        sim.check(&command),
        Err(Refusal::Rule(draughts::REFUSED_LOCKED))
    );
}

#[test]
fn a_draught_that_ends_in_the_night_is_in_the_report() {
    let mut sim = stocked(3);
    let command = drink(&sim, "wood_draught");
    run(&mut sim, &command);
    work(&mut sim, "woodcutting");
    run(&mut sim, &Command::Away { seconds: 4 * 3_600 });
    let over = run(&mut sim, &Command::CatchUp { steps: u32::MAX });
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    let wood = item(&sim, "wood_draught");
    assert_eq!(report.ran_out.get(&wood), Some(&Steps(u64::from(2 * HOUR))));
}

/// A rare one is drunk only when it is the one picked, and lasts longer.
#[test]
fn a_rare_draught_lasts_longer() {
    let mut sim = stocked(6);
    let wood = item(&sim, "wood_draught");
    let key = sim.world.bank.put(wood, Rarity::Supreme, 1, Ql(300_000));
    run(&mut sim, &Command::Draught(DraughtCmd::Drink(key)));
    assert_eq!(left(&sim), 4 * HOUR);
    assert_eq!(sim.world.bank.count(key), 0);
    let plain = sim.world.bank.stacks_of(wood).map(|(_, s)| s.count);
    assert_eq!(plain.sum::<u64>(), 2);
}

fn thing(sim: &mut Sim, rarity: Rarity) -> InstanceId {
    let id = sim.world.new_instance();
    let mut made = Instance::new(item(sim, "saw"), Ql(400_000));
    made.rarity = rarity;
    sim.world.bank.instances.insert(id, made);
    id
}

/// The number of the only saw of `rarity`.
fn saw_of(sim: &Sim, rarity: Rarity) -> InstanceId {
    let mut saws = sim.world.bank.instances.of_with(item(sim, "saw"));
    let found = saws.find(|(_, i, _)| i.rarity == rarity);
    let (id, _, n) = found.unwrap_or_else(|| panic!("no {rarity:?} saw"));
    assert_eq!(n, 1);
    id
}

#[test]
fn a_wishbone_makes_one_thing_a_tier_rarer_and_is_used_up() {
    let mut sim = stocked(4);
    let bone = item(&sim, "bone");
    let bones = |sim: &Sim| {
        let stacks = sim.world.bank.stacks_of(bone);
        stacks.map(|(_, s)| s.count).sum::<u64>()
    };
    let raise = |id| Command::Rare(RareCmd::Raise(id));
    let first = thing(&mut sim, Rarity::Common);
    let events = run(&mut sim, &raise(first));
    let told = Event::Rarity {
        tier: Rarity::Rare,
        item: item(&sim, "saw"),
        instance: Some(first),
        how: How::Raised,
    };
    assert!(events.contains(&told), "{events:?}");
    let first = saw_of(&sim, Rarity::Rare);
    assert_eq!(bones(&sim), 0);
    assert_eq!(
        sim.check(&raise(first)),
        Err(Refusal::Rule(pass::REFUSED_NO_WISHBONE))
    );
    // Up to Masterwork: a Fabled thing comes from luck alone.
    sim.world.bank.put(bone, Rarity::Common, 5, Ql(300_000));
    run(&mut sim, &raise(first));
    let first = saw_of(&sim, Rarity::Supreme);
    let fabled = thing(&mut sim, Rarity::Fantastic);
    for id in [first, fabled] {
        let refused = sim.check(&raise(id));
        assert_eq!(refused, Err(Refusal::Rule(pass::REFUSED_RAISED)));
    }
    // Never a locked one, nor one that isn't there. One in use may be.
    let locked = thing(&mut sim, Rarity::Common);
    sim.world.bank.instances.get_mut(&locked).unwrap().locked = true;
    assert!(sim.check(&raise(locked)).is_err());
    assert_eq!(sim.check(&raise(InstanceId(999))), Err(Refusal::Unknown));
    assert_eq!(bones(&sim), 4);
}

#[test]
fn a_wishbone_is_never_sold() {
    let mut sim = stocked(5);
    let bone = item(&sim, "bone");
    let (key, _) = sim.world.bank.stacks_of(bone).next().unwrap();
    let sell = Command::Bank(BankCmd::Sell {
        what: Holding::Stack(key),
        count: 1,
    });
    assert!(sim.check(&sell).is_err());
    // Nor with all that is worth little.
    let all = Command::Bank(BankCmd::SellBelow {
        item: None,
        below: Ql::MAX,
    });
    run(&mut sim, &all);
    assert_eq!(sim.world.bank.count(key), 1);
    let plain = StackKey::common(item(&sim, "wood_draught"));
    assert_eq!(sim.world.bank.count(plain), 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Work of its skill and other work by turns, cut anywhere, live and away
    /// and through a save: the same world.
    #[test]
    fn a_draught_is_the_same_cut_anywhere(
        seed in any::<u64>(),
        turns in proptest::collection::vec((0u8..4, 60u32..400_000, 1u32..9), 1..7),
    ) {
        let mut whole = stocked(seed);
        let mut split = whole.clone();
        for (what, steps, cuts) in turns {
            let steps = steps / 60 * 60;
            for sim in [&mut whole, &mut split] {
                match what {
                    0 => work(sim, "woodcutting"),
                    1 => {
                        let _ = sim.apply(&Command::Stop);
                    }
                    n => {
                        let kind = ["wood_draught", "saw_draught"][usize::from(n - 2)];
                        let command = drink(sim, kind);
                        let _ = sim.apply(&command);
                    }
                }
            }
            run(&mut whole, &Command::Advance { steps });
            run(&mut split, &Command::Away { seconds: (steps / 60).into() });
            split = reloaded(&split);
            for _ in 0..cuts {
                let _ = split.apply(&Command::CatchUp { steps: steps / cuts });
            }
            let _ = split.apply(&Command::CatchUp { steps: u32::MAX });
            prop_assert_eq!(&split.world, &whole.world);
        }
    }
}
