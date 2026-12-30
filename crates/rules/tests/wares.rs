//! Wares (tickets 0690 and 0710): the best one is used, what is made is better, it is
//! never used up, and without one nothing at all changes.

use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::BankCmd;
use rules::bundle;
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::in_use::{InUse, Role, Than};
use rules::projects::{ProjectCmd, ProjectEvent};
use rules::state::{Instance, Pick, Rarity, StackKey, Until};
use rules::units::Ql;
use rules::work::{Plan, ware};
use rules::{ActionId, Command, Event, Holding, ItemId, Pts, Sim, VecSink, save};
use shuyi_core::made::{ContentHash, Made};

/// A cook's work with a bowl and without, a kiln's and a shelf's load, and a
/// saw that brings a second one or the materials back.
const WORK: &str = r#"(
    projects: [(id: "shelf", station: (of: "shelf", rooms: 1, room: 8), parts: [
        (id: "posts", pieces: 1, inputs: [Tag(tag: "log", count: 2)])])],
    materials: [(id: "black", class: Metal, tier: 1, difficulty: "0", improve_difficulty: "0", value: "1",
        ink: "wood_pale", tool: (counts: "6", mods: [(target: Double(All), op: Pct("50%"))]))],
    items: [
        (id: "bowl", stack: true, weight: "1kg", value: "11.00c", icon: "x"),
        (id: "jar", stack: true, weight: "1kg", value: "0.19c", icon: "x"),
        (id: "soup", stack: true, weight: "1kg", value: "0.08c", icon: "x"),
        (id: "table", weight: "1kg", value: "0.08c", icon: "x"),
        (id: "tonic", stack: true, weight: "1kg", value: "0.08c", icon: "x"),
        (id: "saw_black", material: "black", weight: "1kg", value: "0.01c", icon: "x", tool: (kind: "saw")),
    ],
    actions: [
        (id: "soup", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "20",
         base_gain: "0.05", inputs: [Item(item: "log_birch")], WARE outputs: [(item: "soup")]),
        (id: "carve", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "20",
         base_gain: "0.05", tool: (kind: "saw", need: Required), inputs: [Item(item: "log_birch")],
         WARE outputs: [(item: "soup")]),
        (id: "join", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "0",
         base_gain: "0.05", never_fails: true, tool: (kind: "saw", need: Required),
         inputs: [Item(item: "log_birch")], WARE outputs: [(item: "table")]),
        (id: "steep", skill: "carpentry", kind: Burn, tab: "saw", time: "10m", difficulty: "20",
         base_gain: "0.002", station: "shelf", inputs: [Item(item: "log_birch")], JAR
         outputs: [(item: "tonic")]),
    ],
    shops: [(id: "giver", offers: [(give: Item(item: "bowl", ql: "20"), price: "0.01c"),
        (give: Item(item: "jar", ql: "20"), price: "0.01c"), (give: Item(item: "saw_black", ql: "20"), price: "0.01c")])],
    text: {
        "project.shelf": "Shelf", "part.posts": "Posts", "shop.giver": "Giver", "material.black": "Black",
        "item.bowl": "Bowl", "item.bowl.about": "", "item.jar": "Jar", "item.jar.about": "",
        "item.soup": "Soup", "item.soup.about": "", "item.table": "Table", "item.table.about": "",
        "item.tonic": "Tonic", "item.tonic.about": "", "item.saw_black": "Saw", "item.saw_black.about": "",
        "action.soup": "Soup", "action.carve": "Carve", "action.join": "Join", "action.steep": "Steep",
    },
)"#;

fn build(own: &str) -> Result<Content, String> {
    let files = [("tiny.ron", TINY), ("wares.ron", own)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files).map_err(|e| format!("{e:#?}"))
}

/// [`WORK`] with the wares named or left out.
fn content_of(named: bool) -> Arc<Content> {
    let ware = |id: &str| {
        let line = format!("ware: \"{id}\",");
        if named { line } else { String::new() }
    };
    let own = WORK.replace("WARE", &ware("bowl"));
    let own = own.replace("JAR", &ware("jar"));
    Arc::new(build(&own).unwrap_or_else(|e| panic!("{e}")))
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn give(sim: &mut Sim, id: &str, count: u32, ql: u32) {
    let (content, item) = (Arc::clone(&sim.content), item(sim, id));
    sim.world.grant(&content, item, count, Ql(ql * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

/// A world of the content with the wares named or not, with logs, a shelf, and
/// a character at 60 in all.
fn world_of(named: bool, seed: u64) -> Sim {
    let mut sim = Sim::new(content_of(named), seed);
    sim.world.skills.fill(Pts::points(60));
    let shelf = sim.content.projects.find("shelf");
    let shelf = shelf.unwrap_or_else(|| panic!("no shelf")).0;
    sim.world.projects.built.insert(shelf, Ql(50 * Ql::SCALE));
    give(&mut sim, "log_birch", 200_000, 50);
    sim
}

fn world() -> Sim {
    world_of(true, 5)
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

fn load(sim: &Sim, units: u32) -> Command {
    let action = action(sim, "steep");
    Command::Project(ProjectCmd::Load { action, units })
}

fn plan(sim: &Sim, id: &str) -> Plan {
    let plan = sim.plan(action(sim, id), None);
    plan.unwrap_or_else(|why| panic!("{id}: {why:?}"))
}

/// The world as it is saved.
fn saved(sim: &Sim) -> String {
    let made = Made::new("test", ContentHash(sim.content.fingerprint));
    save::to_text(sim, &made, &save::SaveMeta::default())
}

#[test]
fn a_better_ware_adds_more_and_a_rare_one_as_much_more_as_a_rare_tool() {
    let content = content_of(true);
    let adds = |rarity, ql| ware::adds(&content, rarity, Ql(ql * Ql::SCALE)).0;
    for (ql, more) in [(25, 17_500), (50, 25_000), (100, 40_000)] {
        assert_eq!(adds(Rarity::Common, ql), more);
        for (tier, rare) in [
            (Rarity::Rare, 30_000),
            (Rarity::Supreme, 60_000),
            (Rarity::Fantastic, 100_000),
        ] {
            assert_eq!(adds(tier, ql), more + rare);
        }
    }
}

#[test]
fn what_is_made_is_better_and_nothing_else_changes() {
    let mut sim = world();
    let without = plan(&sim, "soup");
    assert_eq!(without.ware, None);
    give(&mut sim, "bowl", 1, 50);
    let with = plan(&sim, "soup");
    let more = Ql(25_000);
    assert_eq!(with.ware.map(|w| (w.ql, w.adds)), Some((Ql(500_000), more)));
    let better = |ql: Ql| ql.add_capped(more);
    assert_eq!(with.ql, (better(without.ql.0), better(without.ql.1)));
    let same = Plan {
        ware: None,
        more_ql: without.more_ql,
        ql: without.ql,
        ..with
    };
    assert_eq!(same, without);
}

#[test]
fn the_one_that_adds_most_is_used_locked_or_not() {
    let mut sim = world();
    let bowl = item(&sim, "bowl");
    give(&mut sim, "bowl", 5, 20);
    give(&mut sim, "bowl", 1, 80);
    let used = |sim: &Sim| plan(sim, "soup").ware.map(|w| w.ql.0 / Ql::SCALE);
    assert_eq!(used(&sim), Some(80));
    // In stacks of their own too, whichever is the better.
    sim.world.bank.stacks.clear();
    sim.world.bank.splits.insert(bowl, Ql(50 * Ql::SCALE));
    give(&mut sim, "bowl", 5, 20);
    give(&mut sim, "bowl", 5, 80);
    assert_eq!(used(&sim), Some(80));
    let good = StackKey::common(bowl);
    sim.world.bank.stacks.get_mut(&good).unwrap().locked = true;
    assert_eq!(used(&sim), Some(80), "Lock is against selling");
    // A rare one of 40 adds 2.2 and 3, a plain one of 80 adds 3.4.
    let rare = sim
        .world
        .bank
        .put(bowl, Rarity::Rare, 1, Ql(40 * Ql::SCALE));
    let with = plan(&sim, "soup").ware.unwrap();
    assert_eq!((with.key, with.adds), (rare, Ql(52_000)));
    // An empty stack that is locked holds none.
    for key in [rare, good] {
        let stack = sim.world.bank.stacks.get_mut(&key).unwrap();
        stack.locked = true;
        let all = stack.count;
        sim.world.bank.take(key, all);
    }
    assert_eq!(used(&sim), Some(20));
}

/// Two of 79 and 61 are in one band of quality: work uses the one of 79, and what is
/// made later, poorer, takes nothing away.
#[test]
fn a_poorer_one_beside_it_lowers_nothing() {
    let mut sim = world();
    give(&mut sim, "bowl", 1, 79);
    let before = plan(&sim, "soup");
    give(&mut sim, "bowl", 9, 61);
    let after = plan(&sim, "soup");
    assert_eq!(after.ware.map(|w| w.ql), Some(Ql(790_000)));
    assert_eq!((after.ware, after.ql), (before.ware, before.ql));
}

/// "Sell lower" leaves the one that is used.
#[test]
fn selling_the_poor_ones_leaves_the_best() {
    let mut sim = world();
    let bowl = item(&sim, "bowl");
    give(&mut sim, "bowl", 9, 30);
    give(&mut sim, "bowl", 1, 40);
    let sell = Command::Bank(BankCmd::SellBelow {
        item: Some(bowl),
        below: Ql(90 * Ql::SCALE),
    });
    run(&mut sim, &sell);
    assert_eq!(held(&sim, "bowl"), 1);
    assert_eq!(plan(&sim, "soup").ware.unwrap().ql, Ql(400_000));
}

/// Of cheap jars, which sell only in bundles, one is never offered to a bundle.
#[test]
fn bundling_the_jars_leaves_one_to_use() {
    let mut sim = world();
    give(&mut sim, "jar", 200, 30);
    let key = {
        let mut stacks = sim.world.bank.stacks_of(item(&sim, "jar"));
        stacks.next().unwrap_or_else(|| panic!("no jars")).0
    };
    let offer = bundle::offer(&sim, Holding::Stack(key)).unwrap_or_else(|| panic!("no offer"));
    assert_eq!(offer.loose, 199);
    // One quality band of them may go whole, unless the best is in it.
    give(&mut sim, "jar", 50, 45);
    let of = |ql: u32| {
        let band = Pick::Only(Ql(ql * Ql::SCALE).band());
        bundle::offer_of(&sim, Holding::Stack(key), band).map(|offer| offer.loose)
    };
    assert_eq!((of(30), of(45), of(70)), (Some(200), Some(49), None));
}

/// One of each does for good: 100,000 tries, a third of them misses, and hundreds of
/// loads use none up, locked, rare or plain.
#[test]
fn none_is_ever_used_up() {
    for (rarity, locked) in [
        (Rarity::Common, false),
        (Rarity::Common, true),
        (Rarity::Rare, false),
    ] {
        let mut sim = world();
        sim.world.skills.fill(Pts::points(20));
        for id in ["bowl", "jar"] {
            let item = item(&sim, id);
            let key = sim.world.bank.put(item, rarity, 1, Ql(500_000));
            sim.world.bank.stacks.get_mut(&key).unwrap().locked = locked;
        }
        let wares = |sim: &Sim| {
            let of = |id| -> Vec<_> {
                let all = sim.world.bank.stacks_of(item(sim, id));
                all.map(|(key, stack)| (key, stack.clone())).collect()
            };
            [of("bowl"), of("jar")]
        };
        let before = wares(&sim);
        let steep = load(&sim, 8);
        run(&mut sim, &steep);
        let begin = start(&sim, "soup", Until::Count(100_000));
        run(&mut sim, &begin);
        let (mut missed, mut loads) = (0, 0);
        while !sim.world.activity.is_idle() {
            sim.world.skills.fill(Pts::points(20));
            for event in run(&mut sim, &Command::Advance { steps: 1_000_000 }) {
                missed += u32::from(matches!(event, Event::Completed { success: false, .. }));
                loads += u32::from(matches!(event, Event::Project(ProjectEvent::Burnt { .. })));
            }
        }
        assert!(missed > 15_000 && loads > 100, "{missed}, {loads}");
        assert_eq!(wares(&sim), before);
    }
}

#[test]
fn one_jar_does_for_every_unit_of_a_load() {
    // The same load with no jar, with one and with eight: one makes all of them better.
    let after = |jars: u32, seed: u64| {
        let mut sim = world_of(true, seed);
        let begin = load(&sim, 8);
        run(&mut sim, &begin);
        // It needn't be there before.
        give(&mut sim, "jar", jars, 50);
        run(&mut sim, &Command::Advance { steps: 36_000 });
        assert_eq!(held(&sim, "jar"), u64::from(jars));
        let key = StackKey::common(item(&sim, "tonic"));
        let made = sim.world.bank.stack(key).cloned().unwrap();
        assert_eq!(made.count, 8);
        made.ql_sum
    };
    for seed in 0..100 {
        let (none, one) = (after(0, seed), after(1, seed));
        assert_eq!(one, after(8, seed));
        // A miss halves what the jar gave too, and what is made is whole.
        let more = one - none;
        assert!((8 * 12_500 - 8..=8 * 25_000).contains(&more), "{more}");
    }
}

/// A load draws what it draws without a jar.
#[test]
fn one_unit_with_a_jar_is_the_same_unit_made_better() {
    for seed in 0..40 {
        let made = |jars: u32| {
            let mut sim = world_of(true, seed);
            give(&mut sim, "jar", jars, 50);
            let begin = load(&sim, 1);
            run(&mut sim, &begin);
            run(&mut sim, &Command::Advance { steps: 36_000 });
            let key = StackKey::common(item(&sim, "tonic"));
            sim.world.bank.stack(key).unwrap().ql().0
        };
        // A miss halves what the jar gave too.
        let more = made(1) - made(0);
        assert!(
            [25_000, 12_500].iter().any(|m| more.abs_diff(*m) <= 1),
            "{more}"
        );
    }
}

#[test]
fn a_ware_never_fills_the_bank() {
    // The good soup goes to a stack of its own, for which there is no slot.
    let mut sim = world();
    let soup = item(&sim, "soup");
    let top = plan(&sim, "soup").ql.1;
    let line = Ql(top.0 + 10_000);
    sim.world.bank.splits.insert(soup, line);
    sim.world.bank.put(soup, Rarity::Common, 1, Ql(10_000));
    give(&mut sim, "bowl", 5, 50);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let full = plan(&sim, "soup");
    assert_eq!((full.missing.len(), full.ware), (0, None));
    sim.world.bank.slots += 1;
    let room = plan(&sim, "soup");
    assert_eq!(room.missing.len(), 0);
    assert!(room.ware.is_some() && room.ql.1 >= line);
}

#[test]
fn nor_does_a_load_wait_for_room_because_of_one() {
    let after = |seed: u64, jars: u32, slots: u16| {
        let mut sim = world_of(true, seed);
        let tonic = item(&sim, "tonic");
        sim.world.bank.splits.insert(tonic, Ql(460_000));
        sim.world.bank.put(tonic, Rarity::Common, 1, Ql(10_000));
        give(&mut sim, "jar", jars, 100);
        let begin = load(&sim, 1);
        run(&mut sim, &begin);
        sim.world.bank.slots = sim.world.bank.used(&sim.content) + slots;
        let events = run(&mut sim, &Command::Advance { steps: 36_000 });
        let waits = events.iter().any(|e| {
            let done = |e: &ProjectEvent| matches!(e, ProjectEvent::Burnt { waits: true, .. });
            matches!(e, Event::Project(e) if done(e))
        });
        let tiers = sim.world.bank.stacks_of(tonic).count();
        (waits, tiers)
    };
    let mut lifted = 0;
    for seed in 0..60 {
        let plain = after(seed, 0, 0);
        assert_eq!(after(seed, 9, 0), plain, "{seed}");
        // With a slot free the better one goes to a stack of its own.
        lifted += u32::from(plain == (false, 1) && after(seed, 9, 1) == (false, 2));
    }
    assert!(lifted > 3, "{lifted}");
}

/// The sheet of a load says it uses a jar only where some of its units do when it is done:
/// a full bank leaves the jar, unless the load itself makes room.
#[test]
fn the_sheet_of_a_load_says_whether_its_units_use_a_ware() {
    for (free, logs, uses) in [(0, 200_000, false), (1, 200_000, true), (0, 8, true)] {
        let mut sim = world();
        let steep = action(&sim, "steep");
        // Of poor logs what is made hardly varies: all of it is under the line, and over it with a jar.
        sim.world.familiarity.insert(steep, u32::MAX);
        sim.world.bank.stacks.clear();
        give(&mut sim, "log_birch", logs, 10);
        let (low, high) = plan(&sim, "steep").ql;
        give(&mut sim, "jar", 9, 100);
        let line = Ql(high.0 + 1);
        assert!(low.0 + 40_000 > line.0, "{low:?} to {high:?}");
        let tonic = item(&sim, "tonic");
        sim.world.bank.splits.insert(tonic, line);
        sim.world.bank.put(tonic, Rarity::Common, 1, Ql(10_000));
        sim.world.bank.slots = sim.world.bank.used(&sim.content) + free;
        let says = plan(&sim, "steep").ware.is_some();
        let begin = load(&sim, 8);
        run(&mut sim, &begin);
        let events = run(&mut sim, &Command::Advance { steps: 36_000 });
        let used = events.iter().any(|e| matches!(e, Event::WareUsed { .. }));
        assert_eq!((says, used), (uses, uses), "{free} free, {logs} logs");
    }
}

/// The first use of each kind is told of, once ever: live, in a load, and in the report of
/// a time away.
#[test]
fn the_first_use_of_each_ware_is_told_once() {
    let told = |events: &[Event]| -> Vec<ItemId> {
        let all = events.iter().filter_map(|e| match e {
            Event::WareUsed { item } => Some(*item),
            _ => None,
        });
        all.collect()
    };
    let report = |events: &[Event]| {
        let found = events.iter().find_map(|e| match e {
            Event::AwayOver(report) => Some(report.wares_used.clone()),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("no report"))
    };
    let mut sim = world();
    let (bowl, jar) = (item(&sim, "bowl"), item(&sim, "jar"));
    let begin = start(&sim, "soup", Until::Forever);
    run(&mut sim, &begin);
    let hour = Command::Advance { steps: 36_000 };
    assert_eq!(told(&run(&mut sim, &hour)), []);
    give(&mut sim, "bowl", 50, 50);
    let mut away = sim.clone();
    assert_eq!(told(&run(&mut sim, &hour)), [bowl]);
    assert_eq!(told(&run(&mut sim, &hour)), []);
    give(&mut sim, "jar", 50, 50);
    let steep = load(&sim, 8);
    run(&mut sim, &steep);
    assert_eq!(told(&run(&mut sim, &hour)), [jar]);

    let gone = |sim: &mut Sim| {
        run(sim, &Command::Away { seconds: 3_600 });
        report(&run(sim, &Command::CatchUp { steps: u32::MAX }))
    };
    assert_eq!(gone(&mut away).into_iter().collect::<Vec<_>>(), [bowl]);
    assert_eq!(gone(&mut away).len(), 0, "told already");
    // The save keeps it.
    let content = Arc::clone(&away.content);
    let loaded = save::from_text(content, &saved(&away));
    let (mut loaded, ..) = loaded.unwrap_or_else(|why| panic!("{why:?}"));
    assert_eq!(loaded.world.records, away.world.records);
    assert_eq!(told(&run(&mut loaded, &hour)), []);
}

/// Work with one draws no more than without.
#[test]
fn nothing_is_drawn_for_one() {
    let after = |bowls: u32| {
        let mut sim = world();
        give(&mut sim, "bowl", bowls, 50);
        let begin = start(&sim, "soup", Until::Count(50));
        run(&mut sim, &begin);
        run(&mut sim, &Command::Advance { steps: 20_000 });
        sim.world.rng
    };
    assert_eq!(after(9), after(0));
}

#[test]
fn a_tool_that_doubles_or_gives_back_and_a_ware_give_nothing_for_nothing() {
    for (id, out) in [("carve", "soup"), ("join", "table")] {
        let after = |bowls: u32| {
            let mut sim = world();
            sim.world.bank.instances.clear();
            sim.world.bank.slots = 60_000;
            let saw = Instance::new(item(&sim, "saw_black"), Ql(50 * Ql::SCALE));
            let at = sim.world.new_instance();
            sim.world.bank.instances.insert(at, saw);
            sim.world.settings.no_upkeep = true;
            give(&mut sim, "bowl", bowls, 50);
            let begin = start(&sim, id, Until::Count(2_000));
            run(&mut sim, &begin);
            run(&mut sim, &Command::Advance { steps: 2_000_000 });
            let out = item(&sim, out);
            let single = sim.world.bank.instances.values();
            let single = single.filter(|i| i.item == out).count() as u64;
            let made = sim
                .world
                .bank
                .stacks_of(out)
                .map(|(_, s)| s.count)
                .sum::<u64>();
            assert_eq!(held(&sim, "bowl"), u64::from(bowls), "{id}");
            (made + single, held(&sim, "log_birch"))
        };
        // As much is made of as much, with bowls and without.
        assert_eq!(after(500), after(0), "{id}");
    }
}

#[test]
fn a_ware_in_use_says_so() {
    let mut sim = world();
    let bowl = item(&sim, "bowl");
    let role = Role::Ware(bowl);
    assert_eq!(role.id(&sim.content), "ware.bowl");
    assert_eq!(Role::from_id(&sim.content, "ware.bowl"), Some(role.clone()));
    assert_eq!(Role::from_id(&sim.content, "ware.nothing"), None);
    sim.world.bank.splits.insert(bowl, Ql(50 * Ql::SCALE));
    give(&mut sim, "bowl", 5, 20);
    give(&mut sim, "bowl", 5, 80);
    let stack = |tier| {
        Holding::Stack(StackKey {
            tier,
            ..StackKey::common(bowl)
        })
    };
    let used = InUse::of(&sim);
    assert_eq!(used.about(stack(0)).used, std::slice::from_ref(&role));
    let poor = used.about(stack(1));
    let other = poor.instead().unwrap();
    assert_eq!((other.what, other.than), (stack(0), Than::Better));
    let carpentry = sim.content.skills.find("carpentry").unwrap().0;
    assert_eq!(used.works(&role), [carpentry]);
    // Soup is no ware.
    let soup = item(&sim, "soup");
    assert_eq!(rules::in_use::roles(&sim.content, soup), []);
}

/// A save from before ticket 0710, whose report counts what broke, loads whole.
#[test]
fn an_old_save_that_counts_what_broke_loads() {
    let mut sim = world();
    give(&mut sim, "bowl", 5, 50);
    let begin = start(&sim, "soup", Until::Forever);
    run(&mut sim, &begin);
    run(&mut sim, &Command::Away { seconds: 7_200 });
    run(&mut sim, &Command::CatchUp { steps: 1_000 });
    assert!(sim.world.away.is_some(), "still catching up");
    let now = saved(&sim);
    let new = r#"wares_used:["bowl",],"#;
    assert_eq!(now.matches(new).count(), 1, "{now}");
    let old = now.replace(new, &format!(r#"{new}wares_broke:{{"bowl":3}},"#));
    let load = |text: &str| {
        let loaded = save::from_text(Arc::clone(&sim.content), text);
        let (loaded, _, notes) = loaded.unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(notes, save::LoadNotes::default());
        loaded
    };
    let mut old = load(&old);
    assert_eq!(old.world, sim.world);
    run(&mut old, &Command::CatchUp { steps: u32::MAX });
    assert_eq!(held(&old, "bowl"), 5);
}

/// A tuning that still says how often one breaks is refused.
#[test]
fn the_tuning_knows_no_breaking() {
    let was = r#"ware: (ql: [("0", "1"), ("100", "4")]"#;
    assert_eq!(TINY.matches(was).count(), 1);
    let old = TINY.replace(was, &format!(r#"{was}, breaks: [("0", "4%")]"#));
    let file = ContentFile {
        path: "tiny.ron",
        text: &old,
    };
    let refused = Content::build(&[file]).err();
    assert!(format!("{refused:?}").contains("breaks"), "{refused:?}");
}

#[test]
fn the_loader_refuses_a_ware_that_can_not_be_one() {
    let with = |ware: &str| {
        let own = WORK.replacen("WARE", &format!("ware: \"{ware}\","), 1);
        let own = own.replace("WARE", "").replace("JAR", "");
        build(&own).err().unwrap_or_default()
    };
    assert_eq!(with("bowl"), "");
    assert!(with("saw").contains("it must stack"));
    assert!(with("log_birch").contains("input"));
    assert!(with("soup").contains("made with itself"));
    assert!(with("nothing").contains("nothing"));
    let gather = r#"(actions: [(id: "pick_up", skill: "woodcutting", kind: Gather, tab: "fell", time: "4s",
        difficulty: "0", base_gain: "0.05", ware: "plank_birch", outputs: [(item: "log_birch")])],
        text: { "action.pick_up": "Pick up" })"#;
    let refused = build(gather).err().unwrap_or_default();
    assert!(refused.contains("only a `Make` or a `Burn`"), "{refused}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// With none held a world is the same to the last draw as one whose work knows no wares.
    #[test]
    fn a_world_without_a_ware_is_as_it_always_was(
        seed in any::<u64>(), parts in proptest::collection::vec(1u32..60_000, 1..6),
    ) {
        let after = |named: bool| {
            let mut sim = world_of(named, seed);
            let mut events = Vec::new();
            for command in [load(&sim, 8), start(&sim, "soup", Until::Forever)] {
                events.extend(run(&mut sim, &command));
            }
            for &steps in &parts {
                events.extend(run(&mut sim, &Command::Advance { steps }));
            }
            // Which stacks know their best unit is the content's to say.
            sim.world.bank.best_known.clear();
            (sim.world, events)
        };
        prop_assert_eq!(after(true), after(false));
    }

    /// Live in one, live in parts and away: the same world.
    #[test]
    fn live_away_and_in_parts_are_the_same(seed in any::<u64>(), at in 1u32..3_599, bowls in 0u32..12, jars in 0u32..6) {
        let begun = || {
            let mut sim = world_of(true, seed);
            give(&mut sim, "bowl", bowls, 50);
            give(&mut sim, "jar", jars, 50);
            for command in [load(&sim, 8), start(&sim, "soup", Until::Forever)] {
                run(&mut sim, &command);
            }
            sim
        };
        let mut live = begun();
        run(&mut live, &Command::Advance { steps: 3_600 * 60 });
        let mut parts = begun();
        run(&mut parts, &Command::Advance { steps: at * 60 });
        run(&mut parts, &Command::Advance { steps: (3_600 - at) * 60 });
        prop_assert_eq!(saved(&live), saved(&parts));
        let mut away = begun();
        run(&mut away, &Command::Away { seconds: 3_600 });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: at * 20 });
        }
        prop_assert_eq!(saved(&live), saved(&away));
    }
}
