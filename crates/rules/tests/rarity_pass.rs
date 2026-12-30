//! Using rare material (ticket 0234, `docs/design/quality.md` §7): the
//! chance, what a try takes, what it teaches, and that rare things never grow
//! in number but by a lucky moment.

use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::{Content, ContentFile, fixtures};
use rules::rarity::{How, Picked, RareCmd, pass};
use rules::state::{Activity, Instance, Pile, Rarity, StackKey, Until};
use rules::work::Source;
use rules::{
    ActionId, AreaId, Chance, Command, Event, Holding, InstanceId, ItemId, Pts, Ql, Refusal, Sim,
    StopReason,
};
use shuyi_core::TurnRules;

/// The fixtures' parts, whose saw keeps its blade's rarity, and a lump cast
/// of two ores over fuel.
fn content() -> Arc<Content> {
    let tiny = fixtures::TINY.replace(
        r#"(id: "saw", tags: ["tool"],"#,
        r#"(id: "saw", keeps_rarity_of: "saw_blade", tags: ["tool"],"#,
    );
    assert_ne!(tiny, fixtures::TINY);
    let more = r#"(
        items: [
            (id: "ore", stack: true, tags: ["fuel"], weight: "1kg", value: "0.02c", icon: "ore"),
            (id: "lump", stack: true, weight: "1kg", value: "0.05c", icon: "lump"),
        ],
        actions: [
            (id: "cast_lump", skill: "carpentry", kind: Make, tab: "saw", time: "4s",
             difficulty: "3", base_gain: "0.05",
             inputs: [Item(item: "ore", count: 2), Tag(tag: "fuel", count: 1)],
             outputs: [(item: "lump")]),
            (id: "join_board", skill: "carpentry", kind: Make, tab: "saw", time: "4s",
             difficulty: "3", base_gain: "0.05", rarity: false,
             inputs: [Tag(tag: "plank", count: 6)], outputs: [(item: "lump")]),
            (id: "build_box", skill: "carpentry", kind: Make, tab: "saw", time: "4s",
             difficulty: "3", base_gain: "0.05", fail_consumes: "50%",
             inputs: [Tag(tag: "plank", count: 6)], outputs: [(item: "lump")]),
        ],
        text: {
            "item.ore": "Ore", "item.ore.about": "Ore.",
            "item.lump": "Lump", "item.lump.about": "A lump.",
            "action.cast_lump": "Cast a lump", "action.join_board": "Join a board",
            "action.build_box": "Build a box",
        },
    )"#;
    let files = [
        ("tiny.ron", tiny.as_str()),
        ("parts.ron", fixtures::PARTS),
        ("more.ron", more),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(e) => panic!("{e:?}"),
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

/// A world at `level` in everything.
fn world(content: &Arc<Content>, seed: u64, level: u32) -> Sim {
    let mut sim = Sim::new(content.clone(), seed);
    sim.world.skills.fill(Pts::points(level));
    sim.world.bank.slots = 40;
    sim
}

fn stack(sim: &mut Sim, name: &str, tier: Rarity, n: u64) -> Holding {
    let id = item(sim, name);
    Holding::Stack(sim.world.bank.put(id, tier, n, Ql(300_000)))
}

fn single(sim: &mut Sim, name: &str, tier: Rarity) -> InstanceId {
    let held = Instance {
        rarity: tier,
        ..Instance::new(item(sim, name), Ql(300_000))
    };
    let id = sim.world.new_instance();
    sim.world.bank.instances.insert(id, held);
    id
}

fn count(sim: &Sim, what: Holding) -> u64 {
    match what {
        Holding::Stack(key) => sim.world.bank.count(key),
        Holding::Instance(id) => u64::from(sim.world.bank.instances.contains_key(&id)),
    }
}

fn use_it(sim: &Sim, name: &str, with: &[(Holding, u32)]) -> Command {
    Command::Rare(RareCmd::Use {
        action: action(sim, name),
        with: with.to_vec(),
    })
}

/// The chances of `name` with `with`, in thousandths of a percent.
fn chances(sim: &Sim, name: &str, with: &[(Holding, u32)]) -> [u32; 3] {
    let plan = sim
        .plan_with(action(sim, name), with)
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(plan.missing, [], "{name}");
    plan.rare.passes.map(|c| c.0 / 10_000)
}

#[test]
fn the_chance_is_the_rare_share_of_the_units() {
    let mut sim = world(&content(), 1, 60);
    let log = stack(&mut sim, "log_birch", Rarity::Rare, 1);
    assert_eq!(
        chances(&sim, "saw_plank_birch", &[(log, 1)]),
        [20_000, 0, 0]
    );
    // A blade's plank is fitted to it.
    let plank = stack(&mut sim, "plank_birch", Rarity::Rare, 9);
    stack(&mut sim, "plank_oak", Rarity::Common, 9);
    let blade = Holding::Instance(single(&mut sim, "saw_blade", Rarity::Rare));
    assert_eq!(chances(&sim, "fit_saw", &[(blade, 1)]), [40_000, 0, 0]);
    assert_eq!(
        chances(&sim, "fit_saw", &[(blade, 1), (plank, 1)]),
        [80_000, 0, 0]
    );
    // One of two ores, and both: the fuel is no part of it.
    let ore = stack(&mut sim, "ore", Rarity::Supreme, 9);
    stack(&mut sim, "ore", Rarity::Common, 9);
    assert_eq!(chances(&sim, "cast_lump", &[(ore, 1)]), [0, 10_000, 0]);
    assert_eq!(chances(&sim, "cast_lump", &[(ore, 2)]), [0, 20_000, 0]);
    // Two of one tier and one of another, of six.
    let better = stack(&mut sim, "plank_birch", Rarity::Supreme, 1);
    let mixed = chances(&sim, "build_box", &[(plank, 2), (better, 1)]);
    assert_eq!(mixed, [6_666, 3_333, 0]);
}

#[test]
fn a_draw_goes_to_the_highest_tier_first() {
    let passes = [Chance(200_000_000), Chance(100_000_000), Chance(50_000_000)];
    let at = |share: u32| pass::roll(passes, u32::MAX / 1_000 * share);
    assert_eq!(at(49), Some(Rarity::Fantastic));
    assert_eq!(at(51), Some(Rarity::Supreme));
    assert_eq!(at(149), Some(Rarity::Supreme));
    assert_eq!(at(151), Some(Rarity::Rare));
    assert_eq!(at(349), Some(Rarity::Rare));
    assert_eq!(at(351), None);
}

#[test]
fn a_pick_with_no_place_is_refused() {
    let mut sim = world(&content(), 1, 60);
    let no_place = Err(Refusal::Rule(pass::REFUSED_NO_PLACE));
    let plain = stack(&mut sim, "log_birch", Rarity::Common, 5);
    let log = stack(&mut sim, "log_birch", Rarity::Rare, 2);
    let ore = stack(&mut sim, "ore", Rarity::Rare, 5);
    let plank = stack(&mut sim, "plank_birch", Rarity::Rare, 6);
    let before = sim.hash();
    for (name, with) in [
        ("saw_plank_birch", vec![]),
        ("saw_plank_birch", vec![(plain, 1)]),
        // More than the job takes, and more than there is.
        ("saw_plank_birch", vec![(log, 2)]),
        ("saw_plank_oak", vec![(log, 1)]),
        // The third would burn.
        ("cast_lump", vec![(ore, 3)]),
        ("fell_birch", vec![(log, 1)]),
        ("join_board", vec![(plank, 1)]),
    ] {
        let command = use_it(&sim, name, &with);
        assert_eq!(
            sim.apply(&command).map(|_| ()),
            no_place,
            "{name}: {with:?}"
        );
    }
    let Holding::Stack(key) = log else { panic!() };
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = true;
    let command = use_it(&sim, "saw_plank_birch", &[(log, 1)]);
    assert_eq!(sim.apply(&command), Err(Refusal::Rule("refused.locked")));
    sim.world.bank.stacks.get_mut(&key).unwrap().locked = false;
    assert_eq!(sim.hash(), before);
    // The one log there is plain wood for nothing else.
    assert!(sim.apply(&command).is_ok());
}

/// Plays `sim` until its rare work is over; says what happened.
fn finish(sim: &mut Sim) -> Vec<Event> {
    let mut all = Vec::new();
    while matches!(&sim.world.activity, Activity::Working(w) if !w.rare.is_empty()) {
        all.extend(
            sim.apply(&Command::Advance { steps: 1 })
                .unwrap_or_else(|e| panic!("{e:?}")),
        );
    }
    all
}

#[test]
fn it_is_tried_until_it_works_and_only_that_uses_the_rare_units() {
    let content = content();
    let (mut passed, mut failed) = (0, 0);
    let worlds = 400u32;
    for seed in 0..worlds {
        let mut sim = world(&content, seed.into(), 3);
        stack(&mut sim, "plank_birch", Rarity::Common, 200);
        let rare = stack(&mut sim, "plank_birch", Rarity::Rare, 3);
        let command = use_it(&sim, "build_box", &[(rare, 3)]);
        sim.apply(&command).unwrap();
        let events = finish(&mut sim);
        let tries = events
            .iter()
            .filter(|e| matches!(e, Event::Completed { .. }))
            .count();
        failed += tries - 1;
        assert_eq!(count(&sim, rare), 0);
        // Three plain ones went in with it, and half of them a failure.
        let plank = item(&sim, "plank_birch");
        let left = sim.world.bank.plain(plank);
        assert_eq!(left, 200 - 3 - (tries as u64 - 1));
        assert_eq!(sim.world.activity, Activity::Idle);
        let lump = item(&sim, "lump");
        let came: u64 = sim.world.bank.stacks_of(lump).map(|(_, s)| s.count).sum();
        assert_eq!(came, 1, "one, rare or not");
        let rare_one = events.iter().any(|e| {
            matches!(e, Event::Rarity { tier: Rarity::Rare, item, how: How::Passed, .. }
                if *item == lump)
        });
        let plain_one = events.contains(&Event::NotPassed { item: lump });
        assert_ne!(rare_one, plain_one, "{events:?}");
        assert_eq!(rare_one, sim.world.bank.plain(lump) == 0);
        assert_eq!(rare_one, sim.world.finds.contains_key(&lump));
        passed += u32::from(rare_one);
    }
    assert!(failed > 0, "some tries failed");
    // Three of six at 20%: a tenth, give or take.
    assert!((22..=60).contains(&passed), "{passed} of {worlds}");
}

#[test]
fn a_failed_try_gives_the_rare_material_back() {
    let content = content();
    let found = (0..200).any(|seed| {
        let mut sim = world(&content, seed, 1);
        let log = stack(&mut sim, "log_birch", Rarity::Rare, 1);
        let command = use_it(&sim, "saw_plank_birch", &[(log, 1)]);
        sim.apply(&command).unwrap();
        loop {
            let events = sim.apply(&Command::Advance { steps: 1 }).unwrap();
            let end = events.iter().find_map(|e| match e {
                Event::Completed { success, .. } => Some(*success),
                _ => None,
            });
            if let Some(success) = end {
                assert_eq!(count(&sim, log), u64::from(!success));
                assert_eq!(sim.world.activity.is_idle(), success);
                return !success;
            }
        }
    });
    assert!(found, "no try failed");
}

#[test]
fn the_work_before_it_goes_on() {
    let content = content();
    let fell = |sim: &Sim| Command::Start {
        action: action(sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    let engage = |_: &Sim| {
        Command::Fight(FightCmd::Engage {
            area: AreaId(0),
            creature: None,
        })
    };
    let starts: [&dyn Fn(&Sim) -> Command; 2] = [&fell, &engage];
    for before in starts {
        let mut sim = world(&content, 3, 50);
        let log = stack(&mut sim, "log_birch", Rarity::Rare, 1);
        sim.apply(&before(&sim)).unwrap();
        sim.apply(&Command::Advance { steps: 40 }).unwrap();
        let command = use_it(&sim, "saw_plank_birch", &[(log, 1)]);
        sim.apply(&command).unwrap();
        let events = finish(&mut sim);
        let stopped = events.iter().any(|e| matches!(e, Event::Stopped { .. }));
        assert!(!stopped, "nothing stopped: {events:?}");
        match before(&sim) {
            Command::Start { action, .. } => {
                assert_eq!(sim.world.activity.action(), Some(action));
            }
            _ => assert!(matches!(sim.world.activity, Activity::Fighting(_))),
        }
    }
}

#[test]
fn running_out_leaves_the_rare_material_and_says_so() {
    let content = content();
    let left = (0..200).find_map(|seed| {
        let mut sim = world(&content, seed, 1);
        let blade = single(&mut sim, "saw_blade", Rarity::Supreme);
        stack(&mut sim, "plank_birch", Rarity::Common, 1);
        let what = Holding::Instance(blade);
        let command = use_it(&sim, "fit_saw", &[(what, 1)]);
        sim.apply(&command).unwrap();
        // A miss leaves a plank whole; sold since, there is none.
        sim.world.bank.stacks.retain(|key, _| !key.is_plain());
        let events = finish(&mut sim);
        let left = events.iter().find_map(|e| match e {
            Event::RareLeft { item, tier, why } => Some((*item, *tier, why.clone())),
            _ => None,
        })?;
        let blades = sim.world.bank.instances.of_with(item(&sim, "saw_blade"));
        let blades: Vec<_> = blades.map(|(_, i, n)| (i.rarity, n)).collect();
        assert_eq!(blades, [(Rarity::Supreme, 1)]);
        assert!(sim.world.activity.is_idle());
        Some((sim, left))
    });
    let (sim, (what, tier, why)) = left.unwrap();
    assert_eq!((what, tier), (item(&sim, "saw_blade"), Rarity::Supreme));
    let plank = sim.content.tags.get("plank").unwrap();
    assert_eq!(why, StopReason::OutOfAny(plank));
}

#[test]
fn rare_units_make_it_better_up_to_what_skill_allows() {
    let mut sim = world(&content(), 1, 60);
    stack(&mut sim, "plank_birch", Rarity::Common, 6);
    let before = sim.plan(action(&sim, "build_box"), None).unwrap();
    for (tier, more) in [
        (Rarity::Rare, 5),
        (Rarity::Supreme, 10),
        (Rarity::Fantastic, 15),
    ] {
        let rare = stack(&mut sim, "plank_birch", tier, 3);
        let plan = sim.plan_with(action(&sim, "build_box"), &[(rare, 3)]);
        let plan = plan.unwrap();
        // Half of the units, as good as the plain ones otherwise.
        assert_eq!(plan.target, before.target.add_capped(Ql(more * Ql::SCALE)));
        assert!(matches!(plan.takes[0].from, Source::Stack(key) if key.rarity == tier));
        assert_eq!(plan.takes.iter().map(|t| t.count).sum::<u32>(), 6);
    }
    sim.world.skills.fill(Pts::points(20));
    let cap = sim.content.tuning.core.ql_cap_make.clone();
    let rare = stack(&mut sim, "plank_birch", Rarity::Fantastic, 6);
    let with = [(rare, 6)];
    let plan = sim.plan_with(action(&sim, "build_box"), &with).unwrap();
    assert_eq!(plan.target, cap.at(i64::from(plan.eff.0)));
}

/// What a job with one `tier` log teaches Carpentry from `level`.
fn lesson(content: &Arc<Content>, level: u32, tier: Rarity) -> u32 {
    let mut sim = world(content, 5, level);
    let log = stack(&mut sim, "log_birch", tier, 1);
    let with: Picked = vec![(log, 1)];
    let command = use_it(&sim, "saw_plank_birch", &with);
    sim.apply(&command).unwrap_or_else(|e| panic!("{e:?}"));
    finish(&mut sim);
    let (carpentry, _) = content
        .skills
        .find("carpentry")
        .unwrap_or_else(|| panic!("nothing there"));
    sim.world.skill(carpentry).0 - Pts::points(level).0
}

#[test]
fn a_lesson_is_worth_its_time_and_stops_at_ten_levels() {
    let content = content();
    for level in [20, 50, 80] {
        let sim = {
            let mut sim = world(&content, 5, level);
            stack(&mut sim, "log_birch", Rarity::Common, 1);
            sim
        };
        let hour = sim.plan(action(&sim, "saw_plank_birch"), None).unwrap();
        let quarter = hour.gain_per_hour.0 / 4;
        let taught = lesson(&content, level, Rarity::Rare);
        // Slower as the skill rises, and a try or two of its own.
        assert!(
            taught.abs_diff(quarter) * 10 <= quarter,
            "{level}: {taught} for {quarter}"
        );
        let [two_hours, day] =
            [Rarity::Supreme, Rarity::Fantastic].map(|tier| lesson(&content, level, tier));
        assert!(taught < two_hours && two_hours <= day);
        assert!(day <= Pts::points(10).0 + 100_000, "{level}: {day}");
    }
}

#[test]
fn a_lucky_moment_on_the_same_job_still_brings_one() {
    let content = content();
    for seed in 0..60 {
        let mut sim = world(&content, seed, 90);
        let log = stack(&mut sim, "log_birch", Rarity::Rare, 1);
        let command = use_it(&sim, "saw_plank_birch", &[(log, 1)]);
        sim.apply(&command).unwrap();
        sim.world.rarity.lucky = true;
        let events = finish(&mut sim);
        let rare = events
            .iter()
            .filter(|e| matches!(e, Event::Rarity { .. }))
            .count();
        assert!(rare <= 1);
        let plank = item(&sim, "plank_birch");
        let all: u64 = sim.world.bank.stacks_of(plank).map(|(_, s)| s.count).sum();
        assert_eq!(all, 4);
        assert_eq!(sim.world.bank.plain(plank), 4 - rare as u64);
    }
}

/// Every rare unit in the bank.
fn rares(sim: &Sim) -> u64 {
    let bank = &sim.world.bank;
    let stacks = bank.stacks.iter().filter(|(key, _)| !key.is_plain());
    let singles = bank.instances.values();
    // Those in bundles are there still.
    let piles = bank.bundles.iter().filter(|(key, _)| !key.is_plain());
    let aside = piles.flat_map(|(_, piles)| piles).map(Pile::count);
    stacks.map(|(_, s)| s.count).sum::<u64>()
        + singles.filter(|i| i.rarity != Rarity::Common).count() as u64
        + aside.sum::<u64>()
}

/// A world with rare and plain things of each kind.
fn stocked(seed: u64, n: u64) -> Sim {
    let mut sim = world(&content(), seed, 30);
    for tier in [Rarity::Common, Rarity::Rare, Rarity::Fantastic] {
        for name in ["log_birch", "log_oak", "plank_birch", "ore"] {
            stack(&mut sim, name, tier, n);
        }
        single(&mut sim, "saw_blade", tier);
    }
    sim
}

/// A pick of the bank's rare things for some action, by the number `x`.
fn some_use(sim: &Sim, x: u32) -> Command {
    let bank = &sim.world.bank;
    let stacks = bank.stacks.keys().filter(|key| !key.is_plain());
    let stacks = stacks.map(|key| Holding::Stack(*key));
    let singles = bank.instances.iter();
    let singles = singles.filter(|(_, i)| i.rarity != Rarity::Common);
    let all: Vec<Holding> = stacks
        .chain(singles.map(|(id, _)| Holding::Instance(*id)))
        .collect();
    let actions = u32::from(sim.content.actions.len());
    let action = ActionId(u16::try_from(x % actions).unwrap_or_else(|e| panic!("{e:?}")));
    let x = x / actions;
    let with = if all.is_empty() {
        Vec::new()
    } else {
        let at = usize::try_from(x).unwrap_or_else(|e| panic!("{e:?}")) % all.len();
        vec![(all[at], 1 + x % 3)]
    };
    Command::Rare(RareCmd::Use { action, with })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn rare_things_grow_only_by_a_lucky_moment(
        seed in any::<u64>(),
        n in 0u64..6,
        picks in proptest::collection::vec((any::<u32>(), 1u32..3_000), 1..14),
    ) {
        let mut sim = stocked(seed, n);
        for (x, steps) in picks {
            let command = if x % 3 == 0 {
                let legal = sim.legal_commands();
                legal[usize::try_from(x / 3).unwrap() % legal.len()].clone()
            } else {
                some_use(&sim, x / 3)
            };
            for command in [command, Command::Advance { steps }] {
                let before = rares(&sim);
                let sells = matches!(command, Command::Bank(_));
                let Ok(events) = sim.apply(&command) else { continue };
                let lucky = events.iter().filter(|e| {
                    matches!(e, Event::Rarity { how: How::Luck, .. })
                });
                let used = events.iter().map(|e| match e {
                    Event::Used { key, count } if !key.is_plain() => *count,
                    _ => 0,
                });
                let (lucky, used) = (lucky.count() as u64, used.sum::<u64>());
                prop_assert!(rares(&sim) <= before + lucky);
                if !sells {
                    prop_assert!(rares(&sim) + used >= before + lucky);
                }
            }
        }
    }

    #[test]
    fn a_job_with_rare_material_splits_as_any_other(
        seed in any::<u64>(),
        x in any::<u32>(),
        n in 1u32..400_000,
        cut in 0u32..=1_000,
    ) {
        let mut whole = stocked(seed, 4);
        let fell = Command::Start {
            action: action(&whole, "fell_birch"),
            target: None,
            until: Until::Forever,
        };
        whole.apply(&fell).unwrap();
        let _ = whole.apply(&some_use(&whole, x));
        let (mut split, mut away) = (whole.clone(), whole.clone());
        let steps = n - n % 60;
        whole.apply(&Command::Advance { steps }).unwrap();
        let first = u32::try_from(u64::from(steps) * u64::from(cut) / 1_000).unwrap();
        for steps in [first, steps - first] {
            split.apply(&Command::Advance { steps }).unwrap();
        }
        prop_assert_eq!(split.hash(), whole.hash());
        away.apply(&Command::Away { seconds: u64::from(steps / 60) }).unwrap();
        for steps in [first, u32::MAX] {
            if away.world.away.is_some() {
                away.apply(&Command::CatchUp { steps }).unwrap();
            }
        }
        prop_assert_eq!(&away.world, &whole.world);
    }
}

#[test]
fn work_by_itself_never_takes_a_rare_thing() {
    // Every action of the content, hours of each.
    let names = content().actions.len();
    for n in 0..names {
        let mut sim = stocked(u64::from(n), 6);
        let before = rares(&sim);
        let start = Command::Start {
            action: ActionId(n),
            target: None,
            until: Until::Forever,
        };
        if sim.apply(&start).is_ok() {
            sim.world.finds.insert(ItemId(0), [1, 0, 0]);
            sim.apply(&Command::Advance { steps: 600_000 }).unwrap();
        }
        assert!(rares(&sim) >= before, "{n}");
    }
    let key = StackKey::common(ItemId(0));
    assert!(key.is_plain());
}
