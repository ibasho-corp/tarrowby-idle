//! What every later system stands on (ticket 0309): projects and stations,
//! the loads that burn in them, errands, the one list of lasting bonuses,
//! worn armour, things at home and the records.

use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{PARTS, TINY};
use rules::content::kinds::creature::DmgKind;
use rules::content::{Content, ContentFile};
use rules::event::{Discard, StopReason};
use rules::gear::{self, GearCmd};
use rules::projects::{self, ProjectCmd, ProjectEvent};
use rules::settings::SettingCmd;
use rules::shop::ShopCmd;
use rules::state::{Activity, Pick, StackKey, Until, Work};
use rules::units::{Band, Chance, Mult, Ql};
use rules::{
    ActionId, Command, Event, InstanceId, ItemId, ProjectId, Refusal, Sim, VecSink, mods, records,
    save, work,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};
use shuyi_core::timer::Countdown;

/// A shed, a kiln of two grades, a rack and a chest, mitts and a helm.
const GROUND: &str = r#"(
    items: [
        (id: "clay", stack: true, tags: ["earth"], weight: "1kg", value: "0.01c", icon: "clay"),
        (id: "mud", stack: true, tags: ["earth"], weight: "1kg", value: "0.02c", icon: "mud"),
        (id: "brick", stack: true, weight: "1kg", value: "0.03c", icon: "brick"),
        (id: "tile", stack: true, weight: "1kg", value: "0.03c", icon: "tile"),
        (id: "urn", weight: "1kg", value: "0.09c", icon: "urn"),
        (id: "rack", weight: "9kg", value: "0.09c", icon: "rack",
         home: (spot: "rack", mods: [(target: Speed(Kind(Gather)), op: Pct("-1%"))])),
        (id: "chest", weight: "9kg", value: "9.00c", icon: "chest", home: (spot: "chest", holds: 3)),
        (id: "box", weight: "9kg", value: "0.09c", icon: "box", home: (spot: "box", holds: 5)),
        (id: "helm", weight: "2kg", value: "0.09c", icon: "helm",
         equip: (slot: "head", armour: (zone: High, reduce: {Bite: "40%"}))),
        (id: "ring", weight: "9g", value: "0.09c", icon: "ring",
         equip: (slot: "ring", counts: Every(10), mods: [
            (target: Double(Kind(Gather)), op: Pct("2%")),
            (target: Refund(Kind(Make)), op: Pct("3%")),
            (target: Effective(All), op: Add("0.5"))])),
    ],
    projects: [
        (id: "shed", slots: 4, mods: [(target: OfflineCap, op: Add("6m"))], parts: [
            (id: "posts", pieces: 2, inputs: [Tag(tag: "log", count: 2)]),
            (id: "walls", pieces: 3, inputs: [Tag(tag: "plank", count: 1), Item(item: "clay", count: 1)]),
        ]),
        (id: "kiln"),
        (id: "kiln_1", station: (of: "kiln", rooms: 1, room: 4),
         parts: [(id: "course", pieces: 2, inputs: [Item(item: "clay", count: 1)])]),
        (id: "kiln_2", slots: 2, station: (of: "kiln", grade: 2, rooms: 2, room: 10,
            opens: [Skill("carpentry", "1"), Skill("carpentry", "90")]),
         mods: [(target: Speed(Skill("carpentry")), op: Pct("-2%"))],
         parts: [(id: "course", pieces: 3, inputs: [Item(item: "clay", count: 1)])]),
    ],
    actions: [
        (id: "dig_clay", skill: "woodcutting", kind: Gather, tab: "fell", time: "5s", difficulty: "0",
         base_gain: "0.05", outputs: [(item: "clay")], never_fails: true),
        (id: "dig_mud", skill: "woodcutting", kind: Gather, tab: "fell", time: "5s", difficulty: "0",
         base_gain: "0.05", outputs: [(item: "mud")], never_fails: true),
        (id: "build_shed", skill: "carpentry", kind: Build, tab: "saw", project: "shed", time: "10s",
         difficulty: "0", base_gain: "0.05"),
        (id: "raise_kiln_1", skill: "carpentry", kind: Build, tab: "saw", project: "kiln_1", time: "10s",
         difficulty: "0", base_gain: "0.05"),
        (id: "raise_kiln_2", skill: "carpentry", kind: Build, tab: "saw", project: "kiln_2", time: "10s",
         difficulty: "0", base_gain: "0.05"),
        (id: "fire_brick", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "1h",
         difficulty: "0", base_gain: "0.002",
         inputs: [Tag(tag: "earth", count: 2), Tag(tag: "log", count: 1)],
         outputs: [(item: "brick", count: (3, 3))]),
        (id: "fire_urn", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "2h",
         difficulty: "0", base_gain: "0.002", never_fails: true,
         inputs: [Item(item: "clay", count: 1)], outputs: [(item: "urn")]),
        (id: "fire_tile", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "1h",
         difficulty: "0", base_gain: "0.002", never_fails: true,
         inputs: [Tag(tag: "earth", count: 1), Item(item: "clay", count: 1)], outputs: [(item: "tile")]),
    ],
    shops: [(id: "giver", offers: [
        (give: Item(item: "rack", ql: "50"), price: "9.00c"), (give: Item(item: "chest", ql: "50"), price: "9.00c"),
        (give: Item(item: "box", ql: "50"), price: "9.00c"), (give: Item(item: "helm", ql: "50"), price: "9.00c"),
        (give: Item(item: "ring", ql: "50"), price: "9.00c"),
    ])],
    text: {
        "item.clay": "Clay", "item.clay.about": "Clay.", "item.mud": "Mud", "item.mud.about": "Mud.",
        "item.brick": "Brick", "item.brick.about": "A brick.", "item.tile": "Tile", "item.tile.about": "A tile.", "item.urn": "Urn", "item.urn.about": "An urn.",
        "item.rack": "Rack", "item.rack.about": "A rack.", "item.chest": "Chest", "item.chest.about": "A chest.",
        "item.box": "Box", "item.box.about": "A box.", "item.helm": "Helm", "item.helm.about": "A helm.",
        "item.ring": "Ring", "item.ring.about": "A ring.",
        "project.shed": "Shed", "project.kiln": "Kiln", "project.kiln_1": "Pit kiln", "project.kiln_2": "Stone kiln",
        "part.posts": "Posts", "part.walls": "Walls", "part.course": "Courses",
        "action.dig_clay": "Dig clay", "action.dig_mud": "Dig mud", "action.build_shed": "Build the shed",
        "action.raise_kiln_1": "Raise the pit kiln", "action.raise_kiln_2": "Raise the stone kiln",
        "action.fire_brick": "Fire bricks", "action.fire_urn": "Fire an urn", "action.fire_tile": "Fire tiles", "shop.giver": "Giver",
    },
)"#;

fn content() -> Arc<Content> {
    let files = [
        ("tiny.ron", TINY),
        ("parts.ron", PARTS),
        ("ground.ron", GROUND),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn sim() -> Sim {
    Sim::new(content(), 11)
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn project(sim: &Sim, id: &str) -> ProjectId {
    let found = sim.content.projects.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no project {id}"))
}

/// Puts `count` of `id` at quality `ql` in the bank.
fn give(sim: &mut Sim, id: &str, count: u32, ql: u32) {
    let content = Arc::clone(&sim.content);
    let item = item(sim, id);
    sim.world.grant(&content, item, count, Ql(ql * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let item = item(sim, id);
    let stacks: u64 = sim.world.bank.stacks_of(item).map(|(_, s)| s.count).sum();
    let things = sim.world.bank.instances.values();
    stacks + things.filter(|i| i.item == item).count() as u64
}

fn start(id: &str, sim: &Sim, until: Until) -> Command {
    Command::Start {
        action: action(sim, id),
        target: None,
        until,
    }
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    if let Err(why) = sim.apply_to(command, &mut sink) {
        panic!("{command:?} refused: {why:?}");
    }
    sink.events
}

fn begin(sim: &mut Sim, id: &str, until: Until) {
    let start = start(id, sim, until);
    run(sim, &start);
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    run(
        sim,
        &Command::Advance {
            steps: seconds * 60,
        },
    )
}

/// A save of `sim` is the world it is.
fn comes_back(sim: &Sim) {
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(sim, &made, &save::SaveMeta::default());
    let (back, _, notes) = save::from_text(content(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world, sim.world);
}

/// A sim with the pit kiln built.
fn with_kiln() -> Sim {
    let mut sim = sim();
    let kiln = project(&sim, "kiln_1");
    sim.world.projects.built.insert(kiln, Ql(200_000));
    sim
}

#[test]
fn a_project_is_built_piece_by_piece_and_then_helps() {
    let mut sim = sim();
    let shed = project(&sim, "shed");
    let build = start("build_shed", &sim, Until::Forever);
    assert_eq!(
        sim.check(&build),
        Err(Refusal::NoneOf(sim.content.tags.get("log").unwrap()))
    );
    give(&mut sim, "log_birch", 4, 40);
    give(&mut sim, "plank_birch", 9, 40);
    let slots = sim.world.bank.slots;
    let cap = rules::away::cap_seconds(&sim);
    run(&mut sim, &build);
    // The logs last two posts; the walls lack clay, and the work stops.
    let events = pass(&mut sim, 600);
    let clay = item(&sim, "clay");
    assert!(events.contains(&Event::Stopped {
        why: StopReason::OutOfInputs(clay)
    }));
    assert_eq!(sim.world.projects.going[&shed].done, 2);
    assert_eq!(
        (held(&sim, "log_birch"), held(&sim, "plank_birch")),
        (0, 9),
        "a miss uses nothing"
    );
    assert!(!sim.has_station(shed));
    give(&mut sim, "clay", 5, 40);
    run(&mut sim, &build);
    let events = pass(&mut sim, 600);
    let done = events.iter().find_map(|e| match e {
        Event::Project(ProjectEvent::Built { project, ql }) => Some((*project, *ql)),
        _ => None,
    });
    let (whole, ql) = done.unwrap();
    assert_eq!((whole, sim.world.projects.built[&shed]), (shed, ql));
    assert!(events.contains(&Event::Stopped {
        why: StopReason::UntilMet
    }));
    assert_eq!((held(&sim, "plank_birch"), held(&sim, "clay")), (6, 2));
    assert_eq!(sim.world.bank.slots, slots + 4);
    assert!(sim.has_station(shed) && sim.world.projects.going.is_empty());
    assert_eq!(
        sim.check(&build),
        Err(Refusal::Rule(projects::REFUSED_BUILT))
    );
    // Six minutes more away for each ten points of its quality.
    sim.world.projects.built.insert(shed, Ql(390_000));
    assert_eq!(rules::away::cap_seconds(&sim), cap + 3 * 360);
}

#[test]
fn the_highest_grade_stands_and_a_lower_one_is_never_built() {
    let mut sim = sim();
    let (kiln, first, second) = (
        project(&sim, "kiln"),
        project(&sim, "kiln_1"),
        project(&sim, "kiln_2"),
    );
    assert!(!sim.has_station(kiln));
    give(&mut sim, "clay", 50, 60);
    let slots = sim.world.bank.slots;
    begin(&mut sim, "raise_kiln_2", Until::Forever);
    pass(&mut sim, 900);
    assert_eq!(
        projects::grade(&sim.content, &sim.world, kiln),
        Some((second, 2))
    );
    assert_eq!(sim.world.bank.slots, slots + 2);
    let low = start("raise_kiln_1", &sim, Until::Forever);
    assert_eq!(
        sim.check(&low),
        Err(Refusal::Rule(projects::REFUSED_BETTER_STANDS))
    );
    assert!(!sim.world.projects.built.contains_key(&first));
    // Built again, it keeps the better quality and adds no slots twice.
    sim.world.projects.built.insert(second, Ql(990_000));
    begin(&mut sim, "raise_kiln_2", Until::Forever);
    pass(&mut sim, 900);
    assert_eq!(sim.world.projects.built[&second], Ql(990_000));
    assert_eq!(sim.world.bank.slots, slots + 2);
    // A room opens with its skill.
    assert_eq!(projects::rooms(&sim, kiln), [true, false]);
}

#[test]
fn a_load_burns_beside_other_work_and_goes_in_again() {
    let mut sim = with_kiln();
    let (kiln, bricks) = (project(&sim, "kiln"), action(&sim, "fire_brick"));
    give(&mut sim, "clay", 9, 40);
    give(&mut sim, "mud", 5, 40);
    give(&mut sim, "log_birch", 30, 40);
    // A full load of four in its hour, three bricks each, a miss too.
    let made = sim.plan(bricks, None).unwrap().made_per_hour_milli;
    assert_eq!(made, 12_000);
    let by_hand = start("fire_brick", &sim, Until::Forever);
    assert_eq!(
        sim.check(&by_hand),
        Err(Refusal::Rule(projects::REFUSED_LOAD_IT))
    );
    assert_eq!(projects::most_units(&sim, bricks), 4, "the room's size");
    begin(&mut sim, "fell_birch", Until::Forever);
    let load = Command::Project(ProjectCmd::Load {
        action: bricks,
        units: 0,
    });
    run(&mut sim, &load);
    assert_eq!(
        (held(&sim, "clay"), held(&sim, "mud")),
        (1, 5),
        "the plainest first"
    );
    assert_eq!(
        sim.check(&load),
        Err(Refusal::Rule(projects::REFUSED_ROOMS_FULL))
    );
    let events = pass(&mut sim, 3_600);
    assert!(events.contains(&Event::Project(ProjectEvent::Burnt {
        station: kiln,
        action: bricks,
        units: 4,
        waits: false,
    })));
    assert_eq!(
        held(&sim, "brick"),
        12,
        "a miss is a poor brick, never none"
    );
    // What is left makes three units more.
    let again = sim.world.projects.rooms[&kiln].loads[0].as_ref().unwrap();
    assert_eq!(again.units, 3);
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    pass(&mut sim, 3_600);
    assert_eq!(held(&sim, "brick"), 21);
    assert!(sim.world.projects.rooms.is_empty());
    comes_back(&sim);
}

#[test]
fn a_load_of_two_inputs_that_want_one_thing_is_as_large_as_it_can_be() {
    let mut sim = with_kiln();
    let action = action(&sim, "fire_tile");
    let load = Command::Project(ProjectCmd::Load { action, units: 0 });
    // A tile takes any earth and clay: one clay is not both.
    give(&mut sim, "clay", 1, 40);
    let clay = item(&sim, "clay");
    assert_eq!(projects::most_units(&sim, action), 0);
    assert_eq!(sim.check(&load), Err(Refusal::NoInputs(clay)));
    give(&mut sim, "clay", 4, 40);
    assert_eq!(projects::most_units(&sim, action), 2);
    run(&mut sim, &load);
    assert_eq!(held(&sim, "clay"), 1);
    // The next goes in by itself, as large as it can be too.
    give(&mut sim, "clay", 2, 40);
    pass(&mut sim, 3_600);
    assert_eq!((held(&sim, "tile"), held(&sim, "clay")), (2, 1));
    pass(&mut sim, 3_600);
    assert_eq!((held(&sim, "tile"), held(&sim, "clay")), (3, 1));
}

#[test]
fn a_station_with_an_empty_room_comes_back_from_a_save_as_it_was() {
    let mut sim = with_kiln();
    let station = project(&sim, "kiln");
    give(&mut sim, "clay", 4, 40);
    let action = action(&sim, "fire_urn");
    let load = Command::Project(ProjectCmd::Load { action, units: 4 });
    run(&mut sim, &load);
    comes_back(&sim);
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Unload { station, room: 0 }),
    );
    comes_back(&sim);
    assert!(sim.world.projects.rooms.is_empty());
    // What the player said of it is kept without a load.
    let on = false;
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Again { station, on }),
    );
    run(&mut sim, &load);
    pass(&mut sim, 7_200);
    assert_eq!(sim.world.projects.rooms[&station].again, Some(false));
    comes_back(&sim);
}

#[test]
fn a_full_bank_keeps_a_load_waiting_and_loses_nothing() {
    let mut sim = with_kiln();
    let kiln = project(&sim, "kiln");
    // Bricks need a slot, and there is none.
    give(&mut sim, "clay", 2, 40);
    give(&mut sim, "log_birch", 2, 40);
    let action = action(&sim, "fire_brick");
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Load { action, units: 1 }),
    );
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let events = pass(&mut sim, 7_200);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Project(ProjectEvent::Burnt { waits: true, .. })))
    );
    assert_eq!(held(&sim, "brick"), 0);
    let take = Command::Project(ProjectCmd::Take { station: kiln });
    assert_eq!(sim.check(&take), Err(Refusal::BankFull));
    sim.world.bank.slots += 1;
    run(&mut sim, &take);
    assert_eq!(held(&sim, "brick"), 3);
    assert_eq!(
        sim.check(&take),
        Err(Refusal::Rule(projects::REFUSED_NOTHING_THERE))
    );
}

/// Urns are single things: they come in, whatever else there is no room for.
#[test]
fn a_full_bank_never_keeps_single_things_at_the_kiln() {
    let mut sim = with_kiln();
    give(&mut sim, "clay", 8, 40);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let action = action(&sim, "fire_urn");
    let load = Command::Project(ProjectCmd::Load { action, units: 3 });
    run(&mut sim, &load);
    let events = pass(&mut sim, 7_200);
    let waits = |e: &Event| matches!(e, Event::Project(ProjectEvent::Burnt { waits: true, .. }));
    assert!(!events.iter().any(waits), "{events:?}");
    // Nor does more clay make more of them by itself.
    assert_eq!((held(&sim, "urn"), held(&sim, "clay")), (3, 5));
}

#[test]
fn a_load_taken_out_early_gives_all_of_it_back() {
    let mut sim = with_kiln();
    give(&mut sim, "clay", 5, 40);
    give(&mut sim, "log_birch", 2, 40);
    // The first command counts the tools that are alike.
    pass(&mut sim, 1);
    let before = sim.world.bank.clone();
    let load = ProjectCmd::Load {
        action: action(&sim, "fire_brick"),
        units: 2,
    };
    run(&mut sim, &Command::Project(load));
    pass(&mut sim, 1_800);
    let station = project(&sim, "kiln");
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Unload { station, room: 0 }),
    );
    assert_eq!(sim.world.bank, before);
}

#[test]
fn a_load_takes_the_quality_picked_and_gives_each_band_back() {
    let mut sim = with_kiln();
    for ql in [10, 50, 90] {
        give(&mut sim, "clay", 3, ql);
    }
    // The first command counts the tools that are alike.
    pass(&mut sim, 1);
    let before = sim.world.bank.clone();
    let action = action(&sim, "fire_urn");
    let station = project(&sim, "kiln");
    let clay = StackKey::common(item(&sim, "clay"));
    let bands = |sim: &Sim| {
        let stack = sim.world.bank.stack(clay).cloned().unwrap_or_default();
        [0, 2, 4].map(|b| stack.band(Band(b)).count)
    };
    let picks = [
        (Pick::Best, 4, [3, 2, 0]),
        (Pick::Worst, 4, [0, 2, 3]),
        (Pick::Only(Band(2)), 3, [3, 0, 3]),
    ];
    for (pick, units, left) in picks {
        run(
            &mut sim,
            &Command::Setting(SettingCmd::Pick { action, pick }),
        );
        let most = projects::most_units(&sim, action);
        assert_eq!(most.min(4), units, "{pick:?}");
        run(
            &mut sim,
            &Command::Project(ProjectCmd::Load { action, units: 4 }),
        );
        assert_eq!(bands(&sim), left, "{pick:?}");
        run(
            &mut sim,
            &Command::Project(ProjectCmd::Unload { station, room: 0 }),
        );
        assert_eq!(sim.world.bank, before);
    }
    sim.world.bank.take_as(clay, 3, Pick::Only(Band(2)));
    let load = Command::Project(ProjectCmd::Load { action, units: 0 });
    let none = Refusal::NoInputsIn(clay.item, Band(2));
    assert_eq!(sim.check(&load), Err(none));
}

#[test]
fn an_errand_goes_back_to_what_it_took_the_place_of() {
    let mut sim = with_kiln();
    give(&mut sim, "clay", 50, 60);
    begin(&mut sim, "fell_birch", Until::Count(500));
    pass(&mut sim, 30);
    begin(&mut sim, "dig_clay", Until::Due);
    assert!(work::is_errand(&sim.world, &sim.world.activity) && !sim.world.back.is_idle());
    // Another errand on top of it still goes back to the trees.
    begin(&mut sim, "raise_kiln_2", Until::Due);
    pass(&mut sim, 600);
    assert_eq!(
        sim.world.activity.action(),
        Some(action(&sim, "fell_birch"))
    );
    assert!(sim.world.back.is_idle());
    assert!(
        sim.has_station(project(&sim, "kiln_2")),
        "a build goes on to its end"
    );
    begin(&mut sim, "dig_clay", Until::Due);
    let events = pass(&mut sim, 6);
    assert_eq!(
        sim.world.activity.action(),
        Some(action(&sim, "fell_birch")),
        "one is enough"
    );
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
}

#[test]
fn lasting_bonuses_go_under_the_shortest_time() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    let def = sim.content.actions.get(fell).clone();
    let before = sim.plan(fell, None).unwrap();
    give(&mut sim, "rack", 1, 30);
    give(&mut sim, "rack", 1, 57);
    let with = sim.plan(fell, None).unwrap();
    // The better rack alone: five tens of quality, 1% each.
    assert_eq!(u64::from(with.steps), u64::from(before.steps) * 100 / 105);
    let hour = |p: &rules::work::Plan| p.gain_per_hour.0;
    assert!(
        hour(&with).abs_diff(hour(&before)) <= hour(&before) / 100,
        "the same skill an hour"
    );
    assert_eq!(
        mods::faster(&sim.content, &sim.world, &def, def.min_time),
        def.min_time * 100 / 105
    );
    let kiln = project(&sim, "kiln_2");
    sim.world.projects.built.insert(kiln, Ql::MAX);
    let saw = sim.content.actions.get(action(&sim, "saw_plank_birch"));
    // 5 + 100 / 20 times 2%: a fifth more an hour.
    assert_eq!(mods::faster(&sim.content, &sim.world, saw, 1_200), 1_000);
}

#[test]
fn a_ring_brings_double_gives_back_and_helps_the_skill() {
    let mut sim = sim();
    let (fell, cut) = (action(&sim, "fell_birch"), action(&sim, "cut_saw_blade"));
    let bare = sim.plan(fell, None).unwrap();
    assert_eq!((bare.double, bare.refund), (Chance::ZERO, Chance::ZERO));
    give(&mut sim, "ring", 1, 99);
    let ring = *sim.world.bank.instances.keys().last().unwrap();
    run(&mut sim, &Command::Gear(GearCmd::Wear(ring)));
    let worn = sim.plan(fell, None).unwrap();
    // 1 + 99 / 10 times.
    assert_eq!(worn.double, Chance(200_000_000));
    assert_eq!(worn.eff.0 - bare.eff.0, 5_000_000);
    assert_eq!(sim.plan(cut, None).unwrap().refund, Chance(300_000_000));
    give(&mut sim, "plank_birch", 4_000, 40);
    sim.world.bank.slots = 5_000;
    begin(&mut sim, "cut_saw_blade", Until::Count(1_000));
    let blades = held(&sim, "saw_blade");
    let events = pass(&mut sim, 6_000);
    let of = |good: bool| {
        let is = |e: &&Event| matches!(e, Event::Completed { success, .. } if *success == good);
        events.iter().filter(is).count() as u64
    };
    let (made, missed) = (of(true), of(false));
    assert_eq!(
        held(&sim, "saw_blade") - blades,
        made,
        "never two of a thing"
    );
    // Two planks each time, but for three in ten of the blades made; one for
    // a miss.
    let used = 4_000 - held(&sim, "plank_birch");
    let share = (2 * made + missed - used) / 2 * 100 / made;
    assert!((25..=35).contains(&share), "{share} in a hundred");
}

#[test]
fn worn_armour_takes_its_part_of_a_blow() {
    let mut sim = sim();
    assert_eq!(
        gear::armour(&sim.content, &sim.world, DmgKind::Bite),
        Mult::ZERO
    );
    for (ql, taken) in [(100, 900), (50, 600), (1, 306)] {
        give(&mut sim, "helm", 1, ql);
        let helm = rules::InstanceId(sim.world.next_instance - 1);
        run(&mut sim, &Command::Gear(GearCmd::Wear(helm)));
        // 15% of the body x 40% x (0.5 + quality / 100).
        assert_eq!(
            gear::armour(&sim.content, &sim.world, DmgKind::Bite),
            Mult(taken)
        );
        assert_eq!(
            gear::armour(&sim.content, &sim.world, DmgKind::Crush),
            Mult::ZERO
        );
        assert!(gear::fights_with(&sim.content, &sim.world).contains(&helm));
    }
    let slot = sim.content.slots.get("head").unwrap();
    run(&mut sim, &Command::Gear(GearCmd::TakeOff(slot)));
    assert_eq!(
        gear::armour(&sim.content, &sim.world, DmgKind::Bite),
        Mult::ZERO
    );
    assert_eq!(
        sim.check(&Command::Gear(GearCmd::TakeOff(slot))),
        Err(Refusal::Unknown)
    );
    let parts: u32 = gear::BODY.iter().map(|(_, part)| part.0).sum();
    assert_eq!(parts, Mult::SCALE);
}

#[test]
fn chests_add_room_up_to_eight_and_selling_one_loses_nothing() {
    let mut sim = sim();
    let slots = sim.world.bank.slots;
    let room = |sim: &Sim| sim.world.bank.room(&sim.content);
    give(&mut sim, "box", 3, 50);
    assert_eq!(room(&sim), slots + 5, "of a box, the best one");
    give(&mut sim, "chest", 9, 50);
    assert_eq!(room(&sim), slots + 5 + 8 * 3);
    // Counted, being alike, they give as much, and those that count are not sold.
    run(&mut sim, &Command::Advance { steps: 1 });
    assert_eq!(room(&sim), slots + 5 + 8 * 3, "nine alike");
    let mut sold = sim.clone();
    let key = StackKey::common(item(&sim, "chest"));
    let all = rules::bank_cmd::BankCmd::SellOf {
        key,
        pick: rules::state::Pick::Worst,
        count: u64::MAX,
    };
    let _ = sold.apply(&Command::Bank(all));
    assert_eq!(room(&sold), slots + 5 + 8 * 3, "what is in use stays");
    let before = sim.world.bank.instances.len();
    sim.world.bank.slots = 0;
    let chest = item(&sim, "chest");
    let (chest, _) = sim.world.bank.instances.of(chest).last().unwrap();
    let what = rules::command::Holding::Instance(chest);
    run(
        &mut sim,
        &Command::Bank(rules::bank_cmd::BankCmd::Sell { what, count: 1 }),
    );
    assert_eq!(sim.world.bank.instances.len(), before - 1);
}

#[test]
fn records_count_what_work_brings_and_no_purchase() {
    let mut sim = sim();
    let log = item(&sim, "log_birch");
    give(&mut sim, "log_birch", 3, 90);
    begin(&mut sim, "fell_birch", Until::Forever);
    pass(&mut sim, 600);
    let had = sim.world.records.things[&log];
    assert_eq!(had.count, held(&sim, "log_birch") - 3);
    assert!(had.best > Ql::ZERO && had.best < Ql(900_000));
    let (shop, _) = sim.content.shops.find("giver").unwrap();
    let buy = ShopCmd::Buy {
        shop,
        offer: 1,
        count: 1,
    };
    run(&mut sim, &Command::Shop(buy));
    assert_eq!(held(&sim, "chest"), 1);
    assert!(!sim.world.records.things.contains_key(&item(&sim, "chest")));
    records::did(&mut sim.world, "sang");
    records::did(&mut sim.world, "sang");
    assert_eq!(
        (
            records::times(&sim.world, "sang"),
            records::times(&sim.world, "slept")
        ),
        (2, 0)
    );
}

/// A world with a kiln burning, a shed half built, an errand under way and a
/// ring on.
fn busy(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    let kiln = project(&sim, "kiln_2");
    sim.world.projects.built.insert(kiln, Ql(700_000));
    give(&mut sim, "clay", 400, 40);
    give(&mut sim, "log_birch", 300, 30);
    give(&mut sim, "plank_birch", 300, 30);
    give(&mut sim, "ring", 1, 70);
    let ring = InstanceId(sim.world.next_instance - 1);
    run(&mut sim, &Command::Gear(GearCmd::Wear(ring)));
    let action = action(&sim, "fire_brick");
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Load { action, units: 0 }),
    );
    begin(&mut sim, "fell_birch", Until::Forever);
    begin(&mut sim, "build_shed", Until::Due);
    sim
}

#[test]
fn a_save_in_the_middle_of_it_all_comes_back_whole() {
    let mut sim = busy(3);
    pass(&mut sim, 25);
    let going = !sim.world.projects.going.is_empty() || !sim.world.projects.built.is_empty();
    assert!(going && work::is_errand(&sim.world, &sim.world.activity));
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (mut back, _, notes) = save::from_text(content(), &text).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world, sim.world);
    assert_eq!(pass(&mut back, 9_000), pass(&mut sim, 9_000));
    assert_eq!(back.hash(), sim.hash());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Any split of a day gives the world one `Advance` of it does, and so
    /// does the same time away.
    #[test]
    fn loads_builds_and_errands_split_anywhere(seed in 0u64..999, cuts in prop::collection::vec(1u32..500_000, 1..12)) {
        let mut whole = busy(seed);
        let mut parts = whole.clone();
        let mut away = whole.clone();
        let steps: u32 = cuts.iter().sum::<u32>() / 60 * 60;
        whole.apply_to(&Command::Advance { steps }, &mut Discard).unwrap();
        let mut left = steps;
        for cut in cuts {
            let n = cut.min(left);
            parts.apply_to(&Command::Advance { steps: n }, &mut Discard).unwrap();
            left -= n;
        }
        prop_assert_eq!(whole.hash(), parts.hash());
        away.apply_to(&Command::Away { seconds: u64::from(steps / 60) }, &mut Discard).unwrap();
        while away.world.away.is_some() {
            away.apply_to(&Command::CatchUp { steps: 77_777 }, &mut Discard).unwrap();
        }
        if u64::from(steps / 60) <= rules::away::cap_seconds(&busy(seed)) {
            prop_assert_eq!(&whole.world, &away.world);
        }
    }

    /// What goes in a load comes out of it or back.
    #[test]
    fn a_load_keeps_count(clay in 0u32..60, slots in 0u16..6) {
        let mut sim = with_kiln();
        give(&mut sim, "clay", clay, 40);
        sim.world.bank.slots = sim.world.bank.used(&sim.content) + slots;
        let load = ProjectCmd::Load { action: action(&sim, "fire_urn"), units: 0 };
        let _ = sim.apply_to(&Command::Project(load), &mut Discard);
        for _ in 0..5 {
            pass(&mut sim, 7_200);
            let rooms = sim.world.projects.rooms.values();
            let inside: u64 = rooms
                .flat_map(|r| r.loads.iter().flatten())
                .map(|l| l.out.iter().chain(l.taken.iter().filter(|_| !l.done)).map(|u| u.count).sum::<u64>())
                .sum();
            prop_assert_eq!(held(&sim, "clay") + held(&sim, "urn") + inside, u64::from(clay));
        }
    }
}

#[test]
fn an_upgrade_is_no_errand_unless_it_only_restores() {
    let mut sim = sim();
    let hatchet = *sim.world.bank.instances.keys().next().unwrap();
    let held = sim.world.bank.instances.get_mut(&hatchet).unwrap();
    (held.ql, held.best) = (Ql(150_000), Ql(200_000));
    let errand = |until| {
        let work = Work {
            action: action(&sim, "fell_birch"),
            target: Some(hatchet),
            timer: Countdown::new(60),
            until,
            done: 0,
            step: None,
            upkeep: 0,
            rare: Vec::new(),
            without: false,
        };
        work::errand(&sim.world, &work)
    };
    assert!(errand(Until::QlAtLeast(Ql(200_000))), "back to its best");
    assert!(!errand(Until::QlAtLeast(Ql(200_001))), "past it");
    assert!(!errand(Until::Forever) && !errand(Until::Count(1)));
    assert!(errand(Until::Due));
}

#[test]
fn a_lower_grade_half_built_is_paid_back_when_a_better_one_is_finished() {
    let mut sim = sim();
    let (first, second) = (project(&sim, "kiln_1"), project(&sim, "kiln_2"));
    give(&mut sim, "clay", 50, 60);
    begin(&mut sim, "raise_kiln_1", Until::Forever);
    while !sim.world.projects.going.contains_key(&first) {
        pass(&mut sim, 1);
    }
    begin(&mut sim, "raise_kiln_2", Until::Forever);
    let before = held(&sim, "clay");
    // A full bank is no reason to lose any of it.
    sim.world.bank.slots = 0;
    let events = pass(&mut sim, 900);
    assert!(sim.world.projects.built.contains_key(&second));
    assert!(sim.world.projects.going.is_empty());
    let count = |f: fn(&Event) -> Option<u64>| events.iter().filter_map(f).sum::<u64>();
    let used = count(|e| match e {
        Event::Used { count, .. } => Some(*count),
        _ => None,
    });
    let back = count(|e| match e {
        Event::Got { count, .. } => Some(*count),
        _ => None,
    });
    assert_eq!(back, 1, "one course of the pit kiln");
    assert_eq!(held(&sim, "clay"), before - used + back);
}

#[test]
fn a_station_with_nothing_left_to_load_says_so_once() {
    let mut sim = with_kiln();
    let kiln = project(&sim, "kiln");
    give(&mut sim, "clay", 25, 40);
    let action = action(&sim, "fire_tile");
    let dry = |events: &[Event]| {
        let dry = |e: &&Event| matches!(e, Event::Project(ProjectEvent::Dry { .. }));
        events.iter().filter(dry).count()
    };
    // A full load of 10, then what is left, then nothing.
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Load { action, units: 0 }),
    );
    let mut away = sim.clone();
    let events = pass(&mut sim, 12 * 3_600);
    assert_eq!(dry(&events), 1);
    run(
        &mut away,
        &Command::Away {
            seconds: 12 * 3_600,
        },
    );
    let events = run(&mut away, &Command::CatchUp { steps: u32::MAX });
    assert_eq!(away.hash(), sim.hash());
    let Some(Event::AwayOver(report)) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(report.ran_dry, std::collections::BTreeSet::from([kiln]));
    // Switched off, an end is what was asked for.
    give(&mut sim, "clay", 2, 40);
    let off = ProjectCmd::Again {
        station: kiln,
        on: false,
    };
    run(&mut sim, &Command::Project(off));
    run(
        &mut sim,
        &Command::Project(ProjectCmd::Load { action, units: 0 }),
    );
    assert_eq!(dry(&pass(&mut sim, 12 * 3_600)), 0);
}
