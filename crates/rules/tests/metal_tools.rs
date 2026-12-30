//! What the metal of a tool gives (ticket 0663) and which tool is used, with
//! the player's own pick (ticket 0664).

use std::fmt::Write as _;
use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{FARM, PARTS, ROADS, TINY, UPGRADE};
use rules::content::{Content, ContentFile};
use rules::farm::{self, FarmCmd, FarmEvent};
use rules::gear::{self, ToolPick};
use rules::in_use::{self, InUse, Role, Than, Thing};
use rules::settings::SettingCmd;
use rules::shop::ShopCmd;
use rules::state::singles::address;
use rules::state::{Instance, Rarity, Until};
use rules::units::{Chance, Ql};
use rules::{
    ActionId, Command, Event, Holding, InstanceId, ItemId, Pts, Refusal, Sim, SkillId, VecSink,
    save,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// The metals: its id, and what a tool of it gives.
const METALS: [(&str, &str); 6] = [
    ("iron", ""),
    (
        "bronze",
        r#"tool: (counts: "3", mods: [(target: Chance(All), op: Add("2%")), (target: Wear(All), op: Pct("-50%"))]),"#,
    ),
    (
        "steel",
        r#"tool: (counts: "6", mods: [(target: Speed(All), op: Pct("-5%"))]),"#,
    ),
    (
        "silver",
        r#"tool: (counts: "6", mods: [(target: Ql(All), op: Add("2"))]),"#,
    ),
    (
        "black",
        r#"tool: (counts: "6", mods: [(target: Double(All), op: Pct("6%"))]),"#,
    ),
    (
        "sky",
        r#"tool: (counts: "12", mods: [(target: Speed(All), op: Pct("-12%")), (target: Wear(All), op: Pct("-50%"))]),"#,
    ),
];

/// The kinds made in every metal, by the start of their items' ids.
const TOOLS: [(&str, &str); 4] = [
    ("hatchet", r#"tool: (kind: "felling")"#),
    (
        "saw",
        r#"tool: (kind: "saw"), improve: ("wood", "carpentry")"#,
    ),
    ("scythe", r#"tool: (kind: "scythe")"#),
    ("bar", ""),
];

/// Work beside the fixtures': cutting a log up as a corpse, a shed built with a
/// saw, and planing, which the carpenter does with a hatchet.
const WORK: &str = r#"
    projects: [(id: "shed", parts: [(id: "posts", pieces: 40, inputs: [Tag(tag: "log", count: 2)])]),
        (id: "hearth", station: (of: "hearth", helps: [(target: Speed(All), op: Pct("-1.1%"))]), parts: [
            (id: "posts", pieces: 1, inputs: [Tag(tag: "log", count: 2)])]),
        (id: "oven", station: (of: "oven", serves: ["carpentry"], helps: [(target: Double(All), op: Pct("1%"))]),
         parts: [(id: "posts", pieces: 1, inputs: [Tag(tag: "log", count: 2)])])],
    actions: [
        (id: "split_log", skill: "woodcutting", kind: Butcher, tab: "fell", time: "5s", difficulty: "0",
         base_gain: "0.05", never_fails: true, tool: (kind: "felling", need: Helps),
         inputs: [Item(item: "log_birch")], outputs: [(item: "plank_birch", count: (1, 1))]),
        (id: "build_shed", skill: "carpentry", kind: Build, tab: "saw", project: "shed", time: "10s",
         difficulty: "0", base_gain: "0.05", never_fails: true, tool: (kind: "saw", need: Required)),
        (id: "plane", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "0",
         base_gain: "0.05", tool: (kind: "felling", need: Required),
         inputs: [Item(item: "log_birch")], outputs: [(item: "plank_birch", count: (2, 2))]),
        (id: "smoke", skill: "carpentry", kind: Make, tab: "saw", time: "60s", difficulty: "0",
         base_gain: "0.05", station: "hearth", never_fails: true, tool: (kind: "saw", need: Required),
         inputs: [Item(item: "log_birch")], outputs: [(item: "plank_birch", count: (2, 2))]),
    ],"#;

/// The words of [`WORK`].
const WORDS: &str = r#""project.shed": "Shed", "project.hearth": "Hearth", "project.oven": "Oven", "action.smoke": "Smoke",
    "part.posts": "Posts", "action.split_log": "Split",
    "action.build_shed": "Build", "action.plane": "Plane", "shop.smith": "Smith","#;

/// The file of `metals`, their tools and [`WORK`].
fn metals(metals: &[(&str, &str)]) -> String {
    let (mut materials, mut items) = (String::new(), String::new());
    let (mut offers, mut text) = (String::new(), String::new());
    for (metal, gives) in metals {
        _ = write!(
            materials,
            r#"(id: "{metal}", class: Metal, tier: 1, difficulty: "0", improve_difficulty: "0",
                value: "1", ink: "wood_pale", {gives}),"#
        );
        _ = write!(text, r#""material.{metal}": "{metal}","#);
        for (tool, what) in TOOLS {
            let id = format!("{tool}_{metal}");
            _ = write!(
                items,
                r#"(id: "{id}", material: "{metal}", weight: "1kg", value: "0.01c", icon: "x", {what}),"#
            );
            _ = write!(
                offers,
                r#"(give: Item(item: "{id}", ql: "20"), price: "1.00c"),"#
            );
            _ = write!(
                text,
                r#""item.{id}": "{id}", "item.{id}.about": "A thing.","#
            );
        }
    }
    format!(
        r#"(materials: [{materials}], items: [{items}], {WORK}
            shops: [(id: "smith", offers: [{offers}])], text: {{ {text} {WORDS} }})"#
    )
}

fn build(own: &str) -> Result<Content, String> {
    let files = [
        ("tiny.ron", TINY),
        ("parts.ron", PARTS),
        ("upgrade.ron", UPGRADE),
        ("farm.ron", FARM),
        ("roads.ron", ROADS),
        ("metals.ron", own),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files).map_err(|e| format!("{e:#?}"))
}

fn content() -> Arc<Content> {
    Arc::new(build(&metals(&METALS)).unwrap_or_else(|e| panic!("{e}")))
}

/// A world with no single thing in it, whose character is at `level` in all.
fn world(level: u32) -> Sim {
    let mut sim = Sim::new(content(), 9);
    sim.world.bank.instances.clear();
    sim.world.skills.fill(Pts::points(level));
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn skill(sim: &Sim, id: &str) -> SkillId {
    let found = sim.content.skills.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no skill {id}"))
}

/// Puts one `id` at quality `ql` in the bank.
/// A plain copy of `id`, under the number it has while nothing happens to it.
fn hold(sim: &mut Sim, id: &str, ql: u32) -> InstanceId {
    let held = Instance::new(item(sim, id), Ql(ql * Ql::SCALE));
    sim.world.bank.instances.add(&held, 1);
    let number = address(held.item, held.rarity, held.ql);
    number.unwrap_or_else(|| panic!("no plain copy: {held:?}"))
}

/// The number the only `id` has now.
fn one(sim: &Sim, id: &str) -> InstanceId {
    let mut all = sim.world.bank.instances.of_with(item(sim, id));
    let (id, _, n) = all.next().unwrap_or_else(|| panic!("no {id}"));
    assert!(n == 1 && all.next().is_none());
    id
}

fn give(sim: &mut Sim, id: &str, count: u32) {
    let (content, item) = (Arc::clone(&sim.content), item(sim, id));
    sim.world.grant(&content, item, count, Ql(50 * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    sim.apply_to(command, &mut sink)
        .unwrap_or_else(|why| panic!("{command:?} refused: {why:?}"));
    sink.events
}

fn start(sim: &Sim, id: &str, until: Until) -> Command {
    Command::Start {
        action: action(sim, id),
        target: None,
        until,
    }
}

/// The plan of `id` with only `tool` at quality 50, by one at `level`.
fn plan(tool: &str, id: &str, level: u32) -> rules::work::Plan {
    let mut sim = world(level);
    hold(&mut sim, tool, 50);
    planned(&sim, id)
}

fn planned(sim: &Sim, id: &str) -> rules::work::Plan {
    let plan = sim.plan(action(sim, id), None);
    plan.unwrap_or_else(|why| panic!("{id}: {why:?}"))
}

#[test]
fn iron_gives_nothing_a_wooden_tool_doesnt() {
    let (iron, wood) = (
        plan("hatchet_iron", "fell_birch", 30),
        plan("hatchet", "fell_birch", 30),
    );
    assert_eq!(iron.steps, wood.steps);
    assert_eq!((iron.chance, iron.ql), (wood.chance, wood.ql));
    assert_eq!((iron.double, iron.refund), (Chance::ZERO, Chance::ZERO));
    let content = content();
    let iron = content.items.find("hatchet_iron").unwrap().0;
    assert_eq!(gear::metal(&content, iron), None);
}

#[test]
fn steel_and_sky_steel_are_faster_and_teach_as_much_an_hour() {
    let iron = plan("hatchet_iron", "fell_birch", 30);
    for (tool, by) in [("hatchet_steel", 5), ("hatchet_sky", 12)] {
        let fast = plan(tool, "fell_birch", 30);
        assert_eq!(fast.steps, iron.steps * 100 / (100 + by));
        assert_eq!((fast.chance, fast.ql), (iron.chance, iron.ql));
        let apart = fast.gain_per_hour.0.abs_diff(iron.gain_per_hour.0);
        assert!(apart < iron.gain_per_hour.0 / 100, "{apart}");
    }
}

#[test]
fn bronze_works_more_often_and_hard_silver_makes_better() {
    let iron = plan("hatchet_iron", "fell_oak", 12);
    let bronze = plan("hatchet_bronze", "fell_oak", 12);
    assert_eq!(bronze.chance.0, iron.chance.0 + Chance::ONE.0 / 50);
    assert_eq!((bronze.steps, bronze.ql), (iron.steps, iron.ql));
    let silver = plan("hatchet_silver", "fell_oak", 12);
    let two = Ql(2 * Ql::SCALE);
    assert_eq!(silver.ql.0, iron.ql.0.add_capped(two));
    assert_eq!(silver.ql.1, iron.ql.1.add_capped(two));
    assert_eq!((silver.steps, silver.chance), (iron.steps, iron.chance));
}

/// 6% in parts per billion.
fn six() -> Chance {
    Chance(Chance::ONE.0 / 100 * 6)
}

#[test]
fn black_bronze_brings_a_second_one_or_the_materials_back() {
    // Gathered, cut from a corpse and made in stacks: twice.
    for (tool, id) in [
        ("hatchet_black", "fell_birch"),
        ("hatchet_black", "split_log"),
        ("saw_black", "saw_plank_birch"),
    ] {
        let plan = plan(tool, id, 50);
        assert_eq!((plan.double, plan.refund), (six(), Chance::ZERO), "{id}");
    }
    // One single thing, or a piece of a building: the materials.
    for id in ["cut_saw_blade", "build_shed"] {
        let plan = plan("saw_black", id, 50);
        assert_eq!((plan.double, plan.refund), (Chance::ZERO, six()), "{id}");
    }
}

/// What `n` tries of `id` with `tool` leave of `what`, from 5,000 logs and
/// planks each.
fn after(tool: &str, id: &str, n: u32, what: &str) -> u64 {
    let mut sim = world(90);
    hold(&mut sim, tool, 90);
    give(&mut sim, "log_birch", 5_000);
    give(&mut sim, "plank_birch", 5_000);
    let start = start(&sim, id, Until::Count(n));
    run(&mut sim, &start);
    run(&mut sim, &Command::Advance { steps: 4_000_000 });
    held(&sim, what)
}

#[test]
fn a_second_one_comes_as_often_as_it_says() {
    // Splitting never fails and brings one.
    let more = after("hatchet_black", "split_log", 2_000, "plank_birch") - 7_000;
    assert_eq!(
        after("hatchet_iron", "split_log", 2_000, "plank_birch"),
        7_000
    );
    assert!((80..=160).contains(&more), "{more} of 2,000 at 6%");
    // A shed is 40 posts of two logs.
    let mut back = 0;
    for seed in 0..40 {
        let mut sim = world(90);
        sim.world.rng = Sim::new(content(), seed).world.rng;
        hold(&mut sim, "saw_black", 90);
        give(&mut sim, "log_birch", 5_000);
        let begin = start(&sim, "build_shed", Until::Forever);
        run(&mut sim, &begin);
        run(&mut sim, &Command::Advance { steps: 40_000 });
        back += held(&sim, "log_birch") - 4_920;
    }
    assert!((120..=270).contains(&back), "{back} of 3,200 at 6%");
}

#[test]
fn some_metals_wear_half_as_fast_whatever_they_are_used_for() {
    // A minute of use takes 1% of the quality. Splitting never fails.
    let worn = |tool: &str, id: &str, minutes: u32| {
        let mut sim = world(1);
        sim.world.settings.no_upkeep = true;
        hold(&mut sim, tool, 50);
        give(&mut sim, "log_birch", 5_000);
        let begin = start(&sim, id, Until::Forever);
        run(&mut sim, &begin);
        let steps = minutes * 3_600;
        run(&mut sim, &Command::Advance { steps });
        500_000 - sim.world.bank.instances[&one(&sim, tool)].ql.0
    };
    let minute = worn("hatchet_iron", "split_log", 2);
    assert!(minute > 0);
    for (tool, id, slow) in [
        ("hatchet_steel", "split_log", false),
        ("hatchet_bronze", "split_log", true),
        ("hatchet_sky", "split_log", true),
        ("saw_bronze", "saw_plank_birch", true),
    ] {
        let iron = tool.split('_').next().unwrap().to_owned() + "_iron";
        let as_long = if slow { 40 } else { 20 };
        let (wears, was) = (worn(tool, id, as_long), worn(&iron, id, 20));
        assert!(wears.abs_diff(was) <= minute, "{tool}: {wears} {was}");
    }
    let content = content();
    let item = |id: &str| content.items.find(id).unwrap().0;
    let every = |id| gear::metal::wear_every(&content, item(id), 3_600);
    assert_eq!(every("hatchet_bronze"), 7_200);
    assert_eq!(every("hatchet_iron"), 3_600);
    assert_eq!(every("bar_bronze"), 3_600, "no tool");
}

#[test]
fn a_thing_that_is_no_tool_gives_nothing() {
    let content = content();
    let bar = content.items.find("bar_sky").unwrap().0;
    assert_eq!(gear::metal(&content, bar), None);
    let held = Instance::new(bar, Ql(500_000));
    assert_eq!(
        gear::tool_rank(&content, &held, gear::Work::All),
        Ql(500_000)
    );
    assert_eq!(gear::more_ql(&content, &held), Ql::ZERO);
}

#[test]
fn an_upgrade_is_helped_by_the_metal_of_its_tool() {
    let part = |tool: &str, ql: u32| {
        let mut sim = world(60);
        hold(&mut sim, tool, ql);
        let worked = hold(&mut sim, "saw", 20);
        let plan = sim
            .plan(action(&sim, "improve_wood"), Some(worked))
            .unwrap();
        (plan.upgrade.unwrap().part, plan.steps)
    };
    let (iron, steps) = part("saw_iron", 40);
    assert_eq!(part("saw_silver", 40).0, part("saw_iron", 42).0);
    assert!(part("saw_silver", 40).0 > iron);
    assert!(part("saw_steel", 40).1 < steps);
}

fn oats(sim: &Sim) -> rules::CropId {
    let found = sim.content.crops.find("oats").map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no oats"))
}

/// A farmer at `level` with a ripe field of oats and only `tool`.
fn ripe(tool: &str, level: u32, seed: u64) -> Sim {
    let mut sim = world(level);
    sim.world.rng = Sim::new(content(), seed).world.rng;
    hold(&mut sim, tool, 90);
    hold(&mut sim, "rake", 90);
    give(&mut sim, "oats", 12);
    let crop = oats(&sim);
    run(&mut sim, &Command::Farm(FarmCmd::PlanAll { crop }));
    let sow = start(&sim, "work_fields", Until::Due);
    run(&mut sim, &sow);
    run(&mut sim, &Command::Advance { steps: 40_000 });
    run(&mut sim, &Command::Advance { steps: 400_000 });
    sim
}

/// The harvests of a round: how much, and how good.
fn harvested(sim: &mut Sim) -> Vec<(u64, Ql)> {
    let round = start(sim, "work_fields", Until::Due);
    let mut events = run(sim, &round);
    events.extend(run(sim, &Command::Advance { steps: 60_000 }));
    let all = events.iter().filter_map(|e| match e {
        Event::Farm(FarmEvent::Harvest { count, ql, .. }) => Some((*count, *ql)),
        _ => None,
    });
    all.collect()
}

#[test]
fn the_station_is_chosen_with_what_the_metal_gives() {
    // The hearth makes it 11% faster, the oven brings a second one 10% of the
    // time: shares of a kind add up, so a fast saw gains more at the oven.
    let at = |tool: &str| {
        let mut sim = world(50);
        hold(&mut sim, tool, 50);
        for id in ["hearth", "oven"] {
            let project = sim.content.projects.find(id).unwrap().0;
            sim.world.projects.built.insert(project, Ql(1_000_000));
        }
        let def = sim.content.actions.get(action(&sim, "smoke"));
        let at = rules::fires::at(&sim.content, &sim.world, def).unwrap();
        sim.content.projects.get(at).id.clone()
    };
    assert_eq!(at("saw_iron"), "hearth");
    assert_eq!(at("saw_sky"), "oven");
    assert_eq!(at("saw_black"), "hearth");
}

#[test]
fn a_harvest_has_what_the_scythes_metal_gives() {
    let (mut twice, mut all) = (0, 0);
    for seed in 0..60 {
        let mut iron = ripe("scythe_iron", 60, seed);
        let mut silver = ripe("scythe_silver", 60, seed);
        let mut black = ripe("scythe_black", 60, seed);
        let plot = farm::plots(&iron.content, &iron.world)[0];
        let told = |sim: &Sim| {
            let plot = farm::plots(&sim.content, &sim.world)[0];
            farm::harvest(sim, &plot, plot.grows.unwrap().cared).unwrap()
        };
        assert!(plot.grows.is_some());
        let two = Ql(2 * Ql::SCALE);
        let (was, now) = (told(&iron).ql, told(&silver).ql);
        assert_eq!(now, (was.0.add_capped(two), was.1.add_capped(two)));
        let (iron, silver) = (harvested(&mut iron), harvested(&mut silver));
        assert_eq!(iron.len(), 3);
        for (iron, silver) in iron.iter().zip(&silver) {
            assert_eq!((silver.0, silver.1), (iron.0, iron.1.add_capped(two)));
        }
        for (iron, black) in iron.iter().zip(harvested(&mut black)) {
            assert!(black.0 == iron.0 || black.0 == 2 * iron.0);
            twice += u32::from(black.0 == 2 * iron.0);
            all += 1;
        }
    }
    assert!((3..=22).contains(&twice), "{twice} of {all} at 6%");
}

/// A rare scythe betters the harvest as a rare hatchet does the logs, and one of
/// silver by its metal beside it; the forecast says so (ticket 0684).
#[test]
fn a_harvest_has_what_the_scythes_rarity_gives() {
    for (tool, seed) in [("scythe_iron", 3), ("scythe_silver", 4)] {
        let mut plain = ripe(tool, 60, seed);
        let mut rare = plain.clone();
        let scythe = one(&rare, tool);
        let scythe = rare.world.own(scythe);
        let held = rare.world.bank.instances.get_mut(&scythe);
        held.unwrap().rarity = Rarity::Rare;
        // Three, as docs/design/quality.md §2 has it.
        let more = Ql(3 * Ql::SCALE);
        let told = |sim: &Sim| {
            let plot = farm::plots(&sim.content, &sim.world)[0];
            farm::harvest(sim, &plot, plot.grows.unwrap().cared)
                .unwrap()
                .ql
        };
        let was = told(&plain);
        let better = (was.0.add_capped(more), was.1.add_capped(more));
        assert_eq!(told(&rare), better, "{tool}");
        let (plain, rare) = (harvested(&mut plain), harvested(&mut rare));
        assert_eq!(plain.len(), 3);
        for (plain, rare) in plain.iter().zip(&rare) {
            assert_eq!(*rare, (plain.0, plain.1.add_capped(more)), "{tool}");
        }
    }
}

#[test]
fn a_metal_helps_the_work_it_does_something_for() {
    let sim = world(1);
    let helps =
        |tool: &str, id: &str| gear::helps(&sim.content, item(&sim, tool), action(&sim, id));
    for id in [
        "fell_birch",
        "saw_plank_birch",
        "improve_wood",
        "build_shed",
        "work_fields",
    ] {
        assert!(
            helps("scythe_steel", id) && !helps("scythe_iron", id),
            "{id}"
        );
    }
    // What never fails has no better chance, and slow wear isn't said here.
    assert!(helps("hatchet_bronze", "fell_birch") && !helps("hatchet_bronze", "split_log"));
    // A road has no quality of its own, but its load may come back.
    assert!(!helps("saw_silver", "lay_wood_grit") && helps("saw_black", "lay_wood_grit"));
    assert!(helps("saw_silver", "build_shed") && helps("saw_silver", "improve_wood"));
    // An upgrade has no second one. A harvest has, with its own tool.
    assert!(!helps("saw_black", "improve_wood"));
    assert!(helps("scythe_black", "work_fields") && helps("scythe_silver", "work_fields"));
    assert!(!helps("saw_black", "work_fields") && !helps("saw_silver", "work_fields"));
    assert!(!helps("bar_sky", "fell_birch"));
}

#[test]
fn a_metal_that_gives_what_no_tool_can_is_refused() {
    for wrong in [
        r#"(target: Speed(All), op: Add("5"))"#,
        r#"(target: Chance(All), op: Pct("2%"))"#,
        r#"(target: Ql(Skill("carpentry")), op: Add("2"))"#,
        r#"(target: Wear(Skill("carpentry")), op: Pct("-50%"))"#,
        r#"(target: Wear(All), op: Pct("-100%"))"#,
        r#"(target: Damage, op: Pct("5%"))"#,
    ] {
        let gives = format!(r#"tool: (counts: "1", mods: [{wrong}]),"#);
        let error = build(&metals(&[("iron", &gives)])).unwrap_err();
        assert!(error.contains("material `iron`"), "{wrong}: {error}");
    }
}

// Which tool is used.

fn pick(sim: &Sim, kind: &str, of: Option<&str>, item: Option<&str>) -> Command {
    Command::Setting(SettingCmd::Tool {
        kind: (sim.content.tool_kinds.get(kind)).unwrap_or_else(|| panic!("no kind {kind}")),
        skill: of.map(|id| skill(sim, id)),
        pick: item.map(|id| match id {
            "best" => ToolPick::Best,
            id => ToolPick::Item(self::item(sim, id)),
        }),
    })
}

/// The hatchet that felling and planing use.
fn used(sim: &Sim) -> [Option<InstanceId>; 2] {
    ["fell_birch", "plane"].map(|id| planned(sim, id).tool)
}

#[test]
fn the_game_picks_by_quality_and_what_the_metal_counts_for() {
    let mut sim = world(20);
    let iron = hold(&mut sim, "hatchet_iron", 50);
    let bronze = hold(&mut sim, "hatchet_bronze", 47);
    // A tie goes to the one in use, which has use on it; of those at rest the bank
    // doesn't know which was had first: to the first by item, counted or not.
    assert!(bronze < iron);
    assert_eq!(used(&sim), [Some(bronze); 2]);
    let own = sim.world.own(iron);
    assert_eq!(used(&sim), [Some(bronze); 2]);
    sim.world.bank.instances.get_mut(&own).unwrap().used = 1;
    assert_eq!(used(&sim), [Some(own); 2]);
    sim.world.bank.instances.remove(&own);
    let steel = hold(&mut sim, "hatchet_steel", 45);
    assert_eq!(used(&sim), [Some(steel); 2], "51 beats 50");
    let sky = hold(&mut sim, "hatchet_sky", 40);
    assert_eq!(used(&sim), [Some(sky); 2], "52 beats 51");
    let iron = hold(&mut sim, "hatchet_iron", 53);
    assert_eq!(used(&sim), [Some(iron); 2]);
    assert!(sim.world.bank.instances.contains_key(&bronze));
}

#[test]
fn a_skills_own_pick_goes_before_the_one_for_all_work() {
    let mut sim = world(20);
    let iron = hold(&mut sim, "hatchet_iron", 60);
    let steel = hold(&mut sim, "hatchet_steel", 30);
    let black = hold(&mut sim, "hatchet_black", 20);
    let set = |sim: &mut Sim, of, item| {
        let cmd = pick(sim, "felling", of, item);
        assert_eq!(
            run(sim, &cmd),
            [],
            "nothing is said of the player's own pick"
        );
    };
    set(&mut sim, None, Some("hatchet_steel"));
    assert_eq!(used(&sim), [Some(steel); 2]);
    set(&mut sim, Some("woodcutting"), Some("hatchet_black"));
    assert_eq!(used(&sim), [Some(black), Some(steel)]);
    // "The best one" is a pick of its own too.
    set(&mut sim, Some("carpentry"), Some("best"));
    assert_eq!(used(&sim), [Some(black), Some(iron)]);
    // Taken back, the pick for all work holds again.
    set(&mut sim, Some("woodcutting"), None);
    assert_eq!(used(&sim), [Some(steel), Some(iron)]);
    // One for all work holds for every skill.
    set(&mut sim, None, Some("hatchet_black"));
    assert_eq!(used(&sim), [Some(black); 2]);
    set(&mut sim, Some("carpentry"), Some("hatchet_steel"));
    set(&mut sim, None, Some("best"));
    assert_eq!(used(&sim), [Some(iron); 2]);
    assert!(sim.world.settings.tools.is_empty());
}

#[test]
fn a_pick_waits_for_a_thing_that_is_gone() {
    let mut sim = world(20);
    let iron = hold(&mut sim, "hatchet_iron", 60);
    let steel = hold(&mut sim, "hatchet_steel", 30);
    let cmd = pick(&sim, "felling", None, Some("hatchet_steel"));
    run(&mut sim, &cmd);
    // The better of the same item is used, whatever is better of another.
    let better = hold(&mut sim, "hatchet_steel", 31);
    hold(&mut sim, "hatchet_sky", 90);
    assert_eq!(used(&sim), [Some(better); 2]);
    sim.world.bank.instances.remove(&better);
    assert_eq!(used(&sim), [Some(steel); 2]);
    // Worn down to nothing, or locked, it is still the one picked.
    let steel = sim.world.own(steel);
    let held = sim.world.bank.instances.get_mut(&steel).unwrap();
    (held.ql, held.locked) = (Ql::MIN_MADE, true);
    assert_eq!(used(&sim), [Some(steel); 2]);
    let sold = sim.world.bank.instances.remove(&steel).unwrap();
    assert_ne!(used(&sim), [Some(iron); 2], "the sky steel one is the best");
    assert!(used(&sim)[0].is_some());
    assert!(!sim.world.settings.tools.is_empty(), "the pick stays");
    sim.world.bank.instances.insert(steel, sold);
    assert_eq!(used(&sim), [Some(steel); 2]);
}

#[test]
fn a_pick_that_makes_no_sense_is_refused() {
    let mut sim = world(20);
    let was = sim.hash();
    for (kind, of, item) in [
        ("felling", None, Some("saw_steel")),
        ("felling", None, Some("bar_steel")),
        ("felling", Some("farming"), Some("hatchet_steel")),
        ("felling", Some("fighting"), None),
    ] {
        let cmd = pick(&sim, kind, of, item);
        assert_eq!(
            sim.apply(&cmd),
            Err(Refusal::Unknown),
            "{kind} {of:?} {item:?}"
        );
    }
    let past = |kind, skill, item: Option<u16>| {
        Command::Setting(SettingCmd::Tool {
            kind,
            skill,
            pick: item.map(|i| ToolPick::Item(ItemId(i))),
        })
    };
    let felling = sim.content.tool_kinds.get("felling").unwrap();
    for cmd in [
        past(rules::ids::ToolKind(999), None, None),
        past(felling, Some(SkillId(999)), None),
        past(felling, None, Some(9_999)),
    ] {
        assert_eq!(sim.apply(&cmd), Err(Refusal::Unknown), "{cmd:?}");
    }
    assert_eq!(sim.hash(), was);
    // One not owned yet may be picked.
    let cmd = pick(&sim, "felling", None, Some("hatchet_sky"));
    assert_eq!(sim.apply(&cmd), Ok(vec![]));
}

#[test]
fn an_upgrade_and_a_harvest_use_what_their_skill_picked() {
    let mut sim = ripe("scythe_iron", 60, 1);
    hold(&mut sim, "saw_iron", 60);
    let saw = hold(&mut sim, "saw_steel", 30);
    hold(&mut sim, "scythe_silver", 30);
    let worked = hold(&mut sim, "saw", 20);
    let own = pick(&sim, "saw", Some("carpentry"), Some("saw_steel"));
    run(&mut sim, &own);
    let plan = sim
        .plan(action(&sim, "improve_wood"), Some(worked))
        .unwrap();
    assert_eq!(plan.tool, Some(saw));
    let own = pick(&sim, "scythe", Some("farming"), Some("scythe_silver"));
    run(&mut sim, &own);
    let used = |sim: &Sim| sim.world.bank.instances[&one(sim, "scythe_silver")].used;
    let was = used(&sim);
    assert_eq!(harvested(&mut sim).len(), 3);
    assert!(used(&sim) > was);
}

#[test]
fn the_forecast_of_an_upgrade_goes_by_the_tool_picked() {
    let ahead = |saws: &[&str], picked: Option<&str>| {
        let mut sim = world(60);
        for (saw, ql) in saws.iter().zip([60, 25]) {
            hold(&mut sim, saw, if saws.len() == 1 { 25 } else { ql });
        }
        give(&mut sim, "log_birch", 500);
        let worked = hold(&mut sim, "saw", 1);
        let own = pick(&sim, "saw", Some("carpentry"), picked);
        run(&mut sim, &own);
        let to = Until::QlAtLeast(Ql(30 * Ql::SCALE));
        rules::improve::forecast(&sim, action(&sim, "improve_wood"), Some(worked), to).unwrap()
    };
    let alone = ahead(&["saw_steel"], None);
    let both = ["saw_iron", "saw_steel"];
    assert_eq!(ahead(&both, Some("saw_steel")), alone);
    assert_ne!(ahead(&both, None), alone);
}

#[test]
fn what_is_in_use_the_plan_and_the_work_name_the_same_tool() {
    let mut sim = world(40);
    let iron = hold(&mut sim, "hatchet_iron", 60);
    let steel = hold(&mut sim, "hatchet_steel", 30);
    let black = hold(&mut sim, "hatchet_black", 20);
    let felling = sim.content.tool_kinds.get("felling").unwrap();
    let (wood, planing) = (skill(&sim, "woodcutting"), skill(&sim, "carpentry"));
    let own = pick(&sim, "felling", Some("woodcutting"), Some("hatchet_black"));
    run(&mut sim, &own);
    {
        let uses = InUse::of(&sim);
        assert_eq!(uses.tool(felling, wood), Some(Holding::Instance(black)));
        assert_eq!(uses.tool(felling, planing), Some(Holding::Instance(iron)));
        let roles = uses.about(Holding::Instance(black)).used;
        assert_eq!(roles, [Role::ToolFor(felling, wood)]);
        // All other work's: not the woodcutter's any more.
        assert_eq!(
            uses.about(Holding::Instance(iron)).used,
            [Role::Tool(felling)]
        );
        assert!(!uses.works(&Role::Tool(felling)).contains(&wood));
        let spare = uses.about(Holding::Instance(steel));
        let others: Vec<_> = spare
            .others
            .iter()
            .map(|o| (o.role.clone(), o.than))
            .collect();
        assert_eq!(
            others,
            [
                (Role::Tool(felling), Than::Better),
                (Role::ToolFor(felling, wood), Than::Chosen)
            ]
        );
    }
    let begin = start(&sim, "fell_birch", Until::Forever);
    run(&mut sim, &begin);
    run(&mut sim, &Command::Advance { steps: 30_000 });
    let wear = |id| sim.world.bank.instances[&one(&sim, id)].ql.0;
    assert!(wear("hatchet_black") < 200_000);
    let others = (wear("hatchet_iron"), wear("hatchet_steel"));
    assert_eq!(others, (600_000, 300_000));
    // When every skill has its own, there is no work for all.
    let own = pick(&sim, "felling", Some("carpentry"), Some("hatchet_steel"));
    run(&mut sim, &own);
    assert_eq!(InUse::of(&sim).about(Holding::Instance(iron)).used, []);
}

#[test]
fn a_better_one_of_the_item_picked_takes_over_with_one_notice() {
    let mut sim = world(40);
    hold(&mut sim, "hatchet_iron", 60);
    let steel = hold(&mut sim, "hatchet_steel", 10);
    sim.world.coins = rules::units::Coins(10_000);
    let own = pick(&sim, "felling", None, Some("hatchet_steel"));
    run(&mut sim, &own);
    let shop = sim.content.shops.find("smith").unwrap().0;
    let offers = &sim.content.shops.get(shop).offers;
    let wanted = [item(&sim, "hatchet_steel"), item(&sim, "hatchet_sky")];
    let of = |item| {
        let at = offers.iter().position(|o| {
            matches!(o.give, rules::content::kinds::shop::Give::Item { item: i, .. } if i == item)
        });
        u16::try_from(at.unwrap()).unwrap()
    };
    let [better, other] = wanted.map(of);
    let mut buy = |offer| {
        let cmd = Command::Shop(ShopCmd::Buy {
            shop,
            offer,
            count: 1,
        });
        let events = run(&mut sim, &cmd);
        let told = events.into_iter().filter_map(|e| match e {
            Event::TookOver { role, from, to } => {
                // The notice names it by the number it has from here on.
                assert_eq!(Thing::of(&sim.world, to.what), Some(to));
                Some((role, from.what))
            }
            _ => None,
        });
        told.collect::<Vec<(Role, Holding)>>()
    };
    assert_eq!(buy(other), [], "it isn't what was picked");
    let told = buy(better);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, Holding::Instance(steel));
    assert_eq!(buy(better), [], "one more like it is no better");
}

/// Ticket 0722: a plain copy that is taken into use, locked or counted again changes
/// its number and no more: nothing took the place of anything.
#[test]
fn a_tool_that_changes_its_number_takes_over_from_nothing() {
    for copies in [1, 2, 5] {
        let mut sim = world(40);
        hold(&mut sim, "hatchet_iron", 50);
        for _ in 0..copies {
            hold(&mut sim, "hatchet_steel", 60);
        }
        let mut events = run(&mut sim, &Command::Advance { steps: 1 });
        let begin = start(&sim, "fell_birch", Until::Forever);
        events.extend(run(&mut sim, &begin));
        events.extend(run(&mut sim, &Command::Advance { steps: 30_000 }));
        let steel = item(&sim, "hatchet_steel");
        let singles = &sim.world.bank.instances;
        assert!(
            singles
                .own()
                .values()
                .any(|i| i.item == steel && i.used > 0)
        );
        let mut sim = world(40);
        hold(&mut sim, "hatchet_iron", 50);
        let what = Holding::Instance(hold(&mut sim, "hatchet_steel", 60));
        for on in [true, false] {
            // Unlocked it is counted again.
            let what = Holding::Instance(one(&sim, "hatchet_steel"));
            let lock = Command::Bank(rules::bank_cmd::BankCmd::Lock { what, on });
            events.extend(run(&mut sim, &lock));
        }
        assert_eq!(Holding::Instance(one(&sim, "hatchet_steel")), what);
        let took = |e: &Event| matches!(e, Event::TookOver { .. });
        assert!(!events.iter().any(took), "{copies}: {events:?}");
    }
}

#[test]
fn the_roles_of_a_skills_own_tool_are_kept_by_id() {
    let sim = world(1);
    let felling = sim.content.tool_kinds.get("felling").unwrap();
    let role = Role::ToolFor(felling, skill(&sim, "carpentry"));
    let id = role.id(&sim.content);
    assert_eq!(id, "tool_for.felling.carpentry");
    assert_eq!(Role::from_id(&sim.content, &id), Some(role.clone()));
    assert_eq!(
        in_use::works(&sim.content, &role),
        [skill(&sim, "carpentry")]
    );
    assert_eq!(
        Role::from_id(&sim.content, "tool_for.felling.nothing"),
        None
    );
    assert!(Thing::of(&sim.world, Holding::Instance(InstanceId(77))).is_none());
}

fn text(sim: &Sim) -> String {
    let made = Made::new("test", ContentHash(sim.content.fingerprint));
    save::to_text(sim, &made, &save::SaveMeta::default())
}

#[test]
fn picks_are_saved_and_what_no_longer_fits_is_dropped() {
    let mut sim = world(20);
    assert!(
        !text(&sim).contains("tools:["),
        "nothing is written of no pick"
    );
    for (kind, of, item) in [
        ("saw", None, "saw_steel"),
        ("felling", None, "hatchet_sky"),
        ("felling", Some("woodcutting"), "hatchet_black"),
        ("felling", Some("carpentry"), "best"),
    ] {
        let cmd = pick(&sim, kind, of, Some(item));
        run(&mut sim, &cmd);
    }
    let saved = text(&sim);
    let read = |text: &str| save::from_text(Arc::clone(&sim.content), text).unwrap().0;
    let back = read(&saved);
    assert_eq!(back.world.settings, sim.world.settings);
    assert_eq!(back.hash(), sim.hash());
    // One item gone, one of another kind, one skill gone.
    let felling = sim.content.tool_kinds.get("felling").unwrap();
    let saw = sim.content.tool_kinds.get("saw").unwrap();
    let gone = read(&saved.replace("hatchet_sky", "hatchet_tin"));
    assert_eq!(gone.world.settings.tools.for_all(felling), None);
    assert!(gone.world.settings.tools.for_all(saw).is_some());
    let other = read(&saved.replace("saw_steel", "hatchet_steel"));
    assert_eq!(other.world.settings.tools.for_all(saw), None);
    let skill = read(&saved.replace(r#"skill:"woodcutting",item"#, r#"skill:"farming",item"#));
    assert_eq!(skill.world.settings.tools.skills(felling).count(), 1);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever is picked, and of whatever metal, time split in any way or
    /// passed away is the same time.
    #[test]
    fn metal_tools_and_picks_are_the_same_live_away_and_split(
        seed in any::<u64>(),
        metals in proptest::array::uniform4(0usize..6),
        picked in proptest::option::of(0usize..6),
        own in proptest::option::of(0usize..6),
        work in 0usize..5,
        steps in 1u32..200_000,
        cuts in proptest::collection::vec(1u32..60_000, 1..6),
    ) {
        let mut live = world(30);
        live.world.rng = Sim::new(live.content.clone(), seed).world.rng;
        for (at, metal) in metals.iter().enumerate() {
            let tool = if at % 2 == 0 { "hatchet" } else { "saw" };
            let ql = 20 + u32::try_from(at).unwrap();
            hold(&mut live, &format!("{tool}_{}", METALS[*metal].0), ql);
        }
        give(&mut live, "log_birch", 400);
        give(&mut live, "plank_birch", 400);
        let id = ["fell_birch", "split_log", "plane", "saw_plank_birch", "cut_saw_blade"][work];
        let all = picked.map(|m| format!("hatchet_{}", METALS[m].0));
        let cmd = pick(&live, "felling", None, all.as_deref());
        run(&mut live, &cmd);
        let own = own.map(|m| format!("hatchet_{}", METALS[m].0));
        let cmd = pick(&live, "felling", Some("woodcutting"), own.as_deref());
        run(&mut live, &cmd);
        let begin = start(&live, id, Until::Forever);
        run(&mut live, &begin);
        let seconds = steps.div_ceil(60);
        let steps = seconds * 60;
        let (mut split, mut away) = (live.clone(), live.clone());
        run(&mut live, &Command::Advance { steps });
        let mut left = steps;
        for cut in cuts.into_iter().chain([steps]) {
            let part = cut.min(left);
            run(&mut split, &Command::Advance { steps: part });
            left -= part;
        }
        prop_assert_eq!(split.hash(), live.hash());
        run(&mut away, &Command::Away { seconds: seconds.into() });
        run(&mut away, &Command::CatchUp { steps });
        prop_assert!(away.world.away.is_none());
        prop_assert_eq!(&away.world.bank, &live.world.bank);
        prop_assert_eq!(&away.world.skills, &live.world.skills);
        prop_assert_eq!(away.world.now, live.world.now);
    }
}
