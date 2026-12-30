//! What stands at home counts by its quality and its rarity, a single thing and
//! a stack alike (ticket 0692): the plan, the work and the time away agree, the
//! limits hold, and an old save only gains by it. A stack knows its best unit, so
//! a poorer one more takes nothing from it (ticket 0702).

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::BankCmd;
use rules::content::fixtures::{PARTS, TINY};
use rules::content::{Content, ContentFile};
use rules::home::{self, AtHome};
use rules::in_use::{InUse, Role};
use rules::projects::ProjectCmd;
use rules::shop::ShopCmd;
use rules::state::{Activity, Instance, Lot, Pick, Rarity, Stack, StackKey, Until};
use rules::units::{Chance, Pts, Ql};
use rules::work::Plan;
use rules::{
    ActionId, Command, Event, Holding, InstanceId, ItemId, Refusal, Sim, VecSink, mods, save,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const TIERS: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Supreme,
    Rarity::Fantastic,
];

/// Single things and stacks for home, some in the same spot.
const HOME: &str = r#"(
    projects: [(id: "kiln", station: (of: "kiln", rooms: 1, room: 8), parts: [
        (id: "wall", pieces: 1, inputs: [Tag(tag: "log", count: 2)])])],
    actions: [(id: "fire_jug", skill: "carpentry", kind: Burn, tab: "saw", time: "10m", difficulty: "20",
        base_gain: "0.002", station: "kiln", inputs: [Item(item: "log_birch")], outputs: [(item: "jug")])],
    items: [
        (id: "rack", weight: "9kg", value: "0.09c", icon: "rack",
         home: (spot: "rack", mods: [(target: Speed(Kind(Gather)), op: Pct("-1%"))])),
        (id: "chair", weight: "9kg", value: "0.09c", icon: "chair",
         home: (spot: "seat", mods: [(target: Chance(Kind(Make)), op: Add("1%"))])),
        (id: "cart", weight: "9kg", value: "0.09c", icon: "cart",
         home: (spot: "cart", mods: [(target: Double(Kind(Gather)), op: Pct("4%"))])),
        (id: "clock", weight: "9kg", value: "0.09c", icon: "clock",
         home: (spot: "clock", mods: [(target: OfflineCap, op: Add("5m"))])),
        (id: "chest", weight: "9kg", value: "0.09c", icon: "chest", home: (spot: "chest", holds: 3)),
        (id: "jug", stack: true, weight: "1kg", value: "90.00c", icon: "jug",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.1%"))])),
        (id: "fine_jug", stack: true, weight: "1kg", value: "90.00c", icon: "jug",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.2%"))])),
        (id: "statue", weight: "9kg", value: "0.09c", icon: "statue",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.1%"))])),
    ],
    shops: [(id: "giver", offers: [
        (give: Item(item: "jug", ql: "50"), price: "0.01c"), (give: Item(item: "jug", ql: "60"), price: "0.01c"),
        (give: Item(item: "fine_jug", ql: "50"), price: "0.01c"), (give: Item(item: "fine_jug", ql: "70"), price: "0.01c"),
    ])],
    text: {
        "project.kiln": "Kiln", "part.wall": "Wall", "action.fire_jug": "Fire a jug",
        "shop.giver": "Giver", "item.rack": "Rack", "item.rack.about": "A rack.", "item.chair": "Chair", "item.chair.about": "A chair.",
        "item.cart": "Cart", "item.cart.about": "A cart.", "item.clock": "Clock", "item.clock.about": "A clock.",
        "item.chest": "Chest", "item.chest.about": "A chest.", "item.jug": "Jug", "item.jug.about": "A jug.",
        "item.fine_jug": "Fine jug", "item.fine_jug.about": "A jug.",
        "item.statue": "Statue", "item.statue.about": "A statue.",
    },
)"#;

/// The content with `home` in the place of [`HOME`].
fn build(home: &str) -> Result<Content, String> {
    let files = [("tiny.ron", TINY), ("parts.ron", PARTS), ("home.ron", home)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files).map_err(|e| format!("{e:?}"))
}

fn content() -> Arc<Content> {
    Arc::new(build(HOME).unwrap_or_else(|e| panic!("{e}")))
}

/// The content as it was before rarity counted at home.
fn before() -> Arc<Content> {
    let mut content = build(HOME).unwrap_or_else(|e| panic!("{e}"));
    let rarity = &mut content.tuning.rarity;
    for tier in [&mut rarity.rare, &mut rarity.supreme, &mut rarity.fantastic] {
        tier.home = 0;
    }
    Arc::new(content)
}

fn sim(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 11);
    sim.world.bank.slots = 200;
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

fn plan(sim: &Sim, id: &str) -> Plan {
    let plan = sim.plan(action(sim, id), None);
    plan.unwrap_or_else(|e| panic!("{id}: {e:?}"))
}

/// Puts the single thing `id` in the bank.
fn own(sim: &mut Sim, id: &str, tier: Rarity, ql: u32) -> InstanceId {
    let held = Instance {
        rarity: tier,
        ..Instance::new(item(sim, id), Ql(ql * Ql::SCALE))
    };
    let new = sim.world.new_instance();
    sim.world.bank.instances.insert(new, held);
    new
}

/// Puts `n` units of `id` in the bank.
fn put(sim: &mut Sim, id: &str, tier: Rarity, n: u64, ql: u32) -> StackKey {
    let item = item(sim, id);
    sim.world.bank.put(item, tier, n, Ql(ql * Ql::SCALE))
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    if let Err(why) = sim.apply_to(command, &mut sink) {
        panic!("{command:?} refused: {why:?}");
    }
    sink.events
}

fn start(sim: &mut Sim, id: &str) {
    let start = Command::Start {
        action: action(sim, id),
        target: None,
        until: Until::Forever,
    };
    run(sim, &start);
}

/// What counts in the spot `spot`: which thing, and how many times.
fn counts(sim: &Sim, spot: &str) -> Option<(Holding, i64)> {
    let best = home::best(&sim.content, &sim.world.bank);
    let stands = home::stand(&sim.content, &sim.world.bank);
    let own = best.get(spot).map(|own: &AtHome<'_>| (own.what, own.times));
    let first = stands.get(spot).and_then(|all| all.first());
    assert_eq!(own, first.map(|own| (own.what, own.times)), "{spot}");
    let role = Role::Home(spot.to_owned());
    let used = InUse::of(sim).filling(&role);
    assert_eq!(own.map(|own| own.0), used.first().copied(), "{spot}");
    own
}

/// A save of `sim`, read into `content`.
fn saved(sim: &Sim, content: &Arc<Content>) -> Sim {
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(sim, &made, &save::SaveMeta::default());
    let (back, _, notes) =
        save::from_text(content.clone(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(notes, save::LoadNotes::default());
    back
}

#[test]
fn a_tier_counts_as_one_two_or_three_tens_of_quality() {
    let content = content();
    let times = |ql: u32, tier| home::times(&content, Ql(ql * Ql::SCALE), tier);
    assert_eq!(TIERS.map(|tier| times(50, tier)), [5, 6, 7, 8]);
    assert_eq!(TIERS.map(|tier| times(59, tier)), [5, 6, 7, 8]);
    assert_eq!(TIERS.map(|tier| times(3, tier)), [0, 1, 2, 3]);
    assert_eq!(TIERS.map(|tier| times(100, tier)), [10, 11, 12, 13]);
}

#[test]
fn a_rare_thing_gives_more_in_the_plan_the_work_and_the_time_away() {
    let content = content();
    let all = TIERS.map(|tier| {
        let mut sim = sim(&content);
        sim.world.skills.fill(Pts::points(20));
        for id in ["rack", "chair", "cart", "clock"] {
            own(&mut sim, id, tier, 50);
        }
        put(&mut sim, "log_birch", Rarity::Common, 9, 50);
        sim
    });
    let mut bare = sim(&content);
    bare.world.skills.fill(Pts::points(20));
    put(&mut bare, "log_birch", Rarity::Common, 9, 50);
    let (fell, saw) = (plan(&bare, "fell_birch"), plan(&bare, "saw_plank_birch"));
    let away = rules::away::cap_seconds(&bare);
    for (sim, times) in all.into_iter().zip([5u32, 6, 7, 8]) {
        let felled = plan(&sim, "fell_birch");
        assert_eq!(felled.steps, fell.steps * 100 / (100 + times));
        assert_eq!(felled.double, Chance(40_000_000 * times));
        let sawn = plan(&sim, "saw_plank_birch");
        assert_eq!(sawn.chance.0, saw.chance.0 + 10_000_000 * times);
        assert_eq!(
            rules::away::cap_seconds(&sim),
            away + 300 * u64::from(times)
        );
        // What it doesn't name stays.
        assert_eq!((felled.chance, felled.ql), (fell.chance, fell.ql));
        assert_eq!((sawn.steps, sawn.ql), (saw.steps, saw.ql));
        // An attempt takes what the plan said.
        let mut sim = sim;
        start(&mut sim, "fell_birch");
        let before = sim.world.stats.completions;
        run(
            &mut sim,
            &Command::Advance {
                steps: felled.steps - 1,
            },
        );
        assert_eq!(sim.world.stats.completions, before);
        run(&mut sim, &Command::Advance { steps: 1 });
        assert_eq!(sim.world.stats.completions, before + 1);
    }
}

#[test]
fn the_limits_hold_with_the_best_there_is() {
    let content = content();
    let mut sim = sim(&content);
    sim.world.skills.fill(Pts::points(100));
    for id in ["rack", "chair", "cart", "clock"] {
        own(&mut sim, id, Rarity::Fantastic, 100);
    }
    put(&mut sim, "log_birch", Rarity::Common, 9, 50);
    // 13 times 4% is over half, and 98% with 13% over what is ever sure.
    let most = u32::try_from(mods::MOST_AGAIN * 100_000).unwrap_or(0);
    assert_eq!(plan(&sim, "fell_birch").double, Chance(most));
    let sawn = plan(&sim, "saw_plank_birch").chance;
    assert_eq!(sawn, rules::work::check::CHANCE_MAX);
}

#[test]
fn the_one_that_gives_most_counts_whatever_its_quality() {
    let content = content();
    let mut sim = sim(&content);
    let plain = own(&mut sim, "rack", Rarity::Common, 50);
    // As much from both: the better made.
    own(&mut sim, "rack", Rarity::Rare, 40);
    assert_eq!(
        counts(&sim, "rack"),
        Some((Holding::Instance(plain), 5)),
        "4 and 1 are no more than 5"
    );
    let gold = own(&mut sim, "rack", Rarity::Supreme, 40);
    assert_eq!(counts(&sim, "rack"), Some((Holding::Instance(gold), 6)));
    // A chest holds as many however rare it is.
    let room = sim.world.bank.room(&content);
    own(&mut sim, "chest", Rarity::Fantastic, 90);
    assert_eq!(sim.world.bank.room(&content), room + 3);
}

#[test]
fn a_stack_counts_once_by_its_best_unit() {
    let content = content();
    let mut sim = sim(&content);
    assert_eq!(counts(&sim, "shelf"), None);
    let plain = put(&mut sim, "jug", Rarity::Common, 40, 20);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(plain), 2)));
    // One good one among many poor ones.
    put(&mut sim, "jug", Rarity::Common, 1, 70);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(plain), 7)));
    let gain = |sim: &Sim| mods::gain(&content, &sim.world).0;
    assert_eq!(gain(&sim), 10_070);
    // A rare one lies in a stack of its own, and a single thing beside them.
    let rare = put(&mut sim, "jug", Rarity::Rare, 1, 70);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(rare), 8)));
    let statue = own(&mut sim, "statue", Rarity::Rare, 80);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Instance(statue), 9)));
    assert_eq!(gain(&sim), 10_090, "of a spot one thing counts");
    let fine = put(&mut sim, "fine_jug", Rarity::Common, 2, 50);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(fine), 5)));
    assert_eq!(gain(&sim), 10_100);
    assert_eq!(saved(&sim, &content).world, sim.world);
    // Locked it counts all the same; an empty one that is kept doesn't.
    let on = true;
    run(
        &mut sim,
        &Command::Bank(BankCmd::Lock {
            what: Holding::Stack(fine),
            on,
        }),
    );
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(fine), 5)));
    sim.world.bank.take(fine, 2);
    assert!(sim.world.bank.stack(fine).is_some_and(|s| s.count == 0));
    // The statue was counted since.
    let mut statues = sim.world.bank.instances.of(item(&sim, "statue"));
    let statue = Holding::Instance(statues.next().unwrap().0);
    assert_eq!(counts(&sim, "shelf"), Some((statue, 9)));
}

#[test]
fn selling_all_that_is_poorer_keeps_the_best_unit_of_a_stack_at_home() {
    let content = content();
    let mut sim = sim(&content);
    let fine = put(&mut sim, "fine_jug", Rarity::Common, 5, 40);
    put(&mut sim, "fine_jug", Rarity::Common, 1, 70);
    let spare = put(&mut sim, "jug", Rarity::Common, 5, 30);
    let all = Command::Bank(BankCmd::SellBelow {
        item: None,
        below: Ql::MAX,
    });
    run(&mut sim, &all);
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Stack(fine), 7)));
    let bank = &sim.world.bank;
    assert_eq!((bank.count(fine), bank.count(spare)), (1, 0));
    // Nothing is left to sell that way: the last one goes by itself, and what
    // it gave with it.
    let nothing = Refusal::Rule("refused.nothing_to_sell");
    assert_eq!(sim.check(&all), Err(nothing));
    let last = Command::Bank(BankCmd::Sell {
        what: Holding::Stack(fine),
        count: 1,
    });
    run(&mut sim, &last);
    assert_eq!(counts(&sim, "shelf"), None);
    assert_eq!(mods::gain(&content, &sim.world).0, 10_000);
}

#[test]
fn a_stack_that_takes_over_at_home_is_told_of_the_first_time() {
    let content = content();
    let mut sim = sim(&content);
    let told = |events: Vec<Event>| {
        let all = events.into_iter();
        all.filter(|e| matches!(e, Event::TookOver { .. })).count()
    };
    let shop = content.shops.find("giver").map(|(shop, _)| shop);
    let shop = shop.unwrap_or_else(|| panic!("no shop"));
    let mut buy = |offer: u16| {
        let buy = ShopCmd::Buy {
            shop,
            offer,
            count: 1,
        };
        told(run(&mut sim, &Command::Shop(buy)))
    };
    assert_eq!(buy(0), 0, "the first of its kind");
    assert_eq!(buy(1), 0, "a better unit of the same stack");
    assert_eq!(buy(2), 1, "a better kind");
    assert_eq!(buy(3), 0, "once");
}

/// Of what a world of `content` does in ten minutes with its rack taken out of
/// the bank and put back every `flip` steps: how many attempts.
fn attempts(content: &Arc<Content>, flip: Option<u32>) -> u64 {
    let mut sim = sim(content);
    let rack = own(&mut sim, "rack", Rarity::Fantastic, 100);
    let held = sim.world.bank.instances[&rack].clone();
    let whole = sim.world.clone();
    start(&mut sim, "fell_birch");
    let each = flip.unwrap_or(600);
    for n in 0..36_000 / each {
        if flip.is_some() && n % 2 == 1 {
            sim.world.bank.instances.remove(&rack);
        } else {
            sim.world.bank.instances.insert(rack, held.clone());
        }
        run(&mut sim, &Command::Advance { steps: each });
    }
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    // Out and back alone, it leaves nothing behind.
    let mut still = whole.clone();
    still.bank.instances.remove(&rack);
    still.bank.instances.insert(rack, held);
    assert_eq!(still, whole);
    sim.world.stats.completions
}

#[test]
fn nothing_is_gained_by_taking_a_thing_out_and_back() {
    let content = content();
    let always = attempts(&content, None);
    for flip in [1, 7, 60, 100, 360, 900] {
        let flipped = attempts(&content, Some(flip));
        assert!(flipped <= always, "every {flip}: {flipped} over {always}");
    }
}

#[test]
fn an_old_save_with_rare_things_at_home_only_gains() {
    let (old, new) = (before(), content());
    for tier in TIERS {
        let mut was = sim(&old);
        for id in ["rack", "chair", "cart", "clock"] {
            own(&mut was, id, tier, 50);
        }
        // A rare one that wasn't the best stays beside it.
        own(&mut was, "rack", Rarity::Rare, 45);
        own(&mut was, "chest", tier, 50);
        start(&mut was, "fell_birch");
        run(&mut was, &Command::Advance { steps: 5_000 });
        let mut now = saved(&was, &new);
        assert_eq!(now.world, was.world, "nothing is lost");
        assert_eq!(now.world.bank.room(&new), was.world.bank.room(&old));
        let (a, b) = (plan(&was, "fell_birch"), plan(&now, "fell_birch"));
        // As before, but for what stands at home.
        let same = |p: &Plan| (p.chance, p.ql, p.eff, p.refund);
        assert_eq!(same(&a), same(&b));
        // Skill comes by the time, not by the attempt.
        let hourly = [a.gain_per_hour.0, b.gain_per_hour.0];
        assert!(
            hourly[0].abs_diff(hourly[1]) < hourly[0] / 500,
            "{hourly:?}"
        );
        let cap = [&was, &now].map(rules::away::cap_seconds);
        let hour = Command::Advance { steps: 216_000 };
        run(&mut was, &hour);
        run(&mut now, &hour);
        if tier == Rarity::Common {
            assert_eq!((a, cap[0]), (b, cap[1]));
            assert_eq!(now.world, was.world, "a plain home plays the same");
        } else {
            assert!(b.steps < a.steps && b.double > a.double && cap[1] > cap[0]);
            assert!(now.world.stats.completions > was.world.stats.completions);
        }
    }
}

#[test]
fn what_stacks_adds_no_slots() {
    let shelf = HOME.replace(
        r#"(id: "chest", weight"#,
        r#"(id: "chest", stack: true, weight"#,
    );
    assert_ne!(shelf, HOME);
    let why = build(&shelf).err().unwrap_or_default();
    assert!(why.contains("must not stack"), "{why}");
}

fn sell(what: StackKey, pick: Pick, count: u64) -> Command {
    let key = what;
    Command::Bank(BankCmd::SellOf { key, pick, count })
}

/// How many times what stands on the shelf counts.
fn shelf(sim: &Sim) -> i64 {
    counts(sim, "shelf").map_or(0, |(_, times)| times)
}

#[test]
fn one_poorer_jug_more_takes_nothing_from_what_the_best_gives() {
    let content = content();
    let mut sim = sim(&content);
    let jug = put(&mut sim, "jug", Rarity::Common, 1, 79);
    assert_eq!(shelf(&sim), 7);
    // In the same band of quality: their average is 69.5.
    put(&mut sim, "jug", Rarity::Common, 1, 60);
    assert_eq!(shelf(&sim), 7);
    put(&mut sim, "jug", Rarity::Common, 40, 61);
    assert_eq!(shelf(&sim), 7);
    assert_eq!(saved(&sim, &content).world, sim.world);
    // A lone one sells for what it is worth itself, whichever goes.
    let value = |ql: u32| {
        let jug = jug.item;
        rules::bank_cmd::sale_value(&content, jug, Ql(ql * Ql::SCALE), 1)
    };
    let two = |sim: &mut Sim| {
        run(sim, &sell(jug, Pick::Worst, 40));
        assert_eq!((sim.world.bank.count(jug), shelf(sim)), (2, 7));
    };
    two(&mut sim);
    let mut kept = sim.clone();
    run(&mut kept, &sell(jug, Pick::Worst, 1));
    let left = kept.world.bank.stack(jug).map(|s| (s.count, s.ql_sum));
    assert_eq!((left, shelf(&kept)), (Some((1, 790_000)), 7));
    // The good one can't be sold and what it gives kept.
    let coins = sim.world.coins.0;
    run(&mut sim, &sell(jug, Pick::Best, 1));
    assert_eq!(sim.world.coins.0, coins + value(79).copper().0);
    assert_eq!(shelf(&sim), 6);
}

/// A kiln's load comes out at once, each unit at its own quality: the stack knows
/// the best of them, in the bank and out of a load that waited for room.
#[test]
fn the_best_unit_of_a_load_is_known() {
    let content = content();
    // The same jugs where they do nothing at home.
    let bare = HOME.replacen(
        r#"icon: "jug",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.1%"))])),"#,
        r#"icon: "jug"),"#,
        1,
    );
    assert_ne!(bare, HOME);
    let bare = Arc::new(build(&bare).unwrap_or_else(|e| panic!("{e}")));
    let fired = |content: &Arc<Content>, seed: u64, wait: bool| {
        let mut sim = Sim::new(content.clone(), seed);
        sim.world.bank.slots = 200;
        sim.world.skills.fill(Pts::points(70));
        let (kiln, _) = content.projects.find("kiln").unwrap();
        sim.world.projects.built.insert(kiln, Ql(50 * Ql::SCALE));
        put(&mut sim, "log_birch", Rarity::Common, 9, 80);
        let action = action(&sim, "fire_jug");
        run(
            &mut sim,
            &Command::Project(ProjectCmd::Load { action, units: 8 }),
        );
        let slots = if wait { 0 } else { 200 };
        sim.world.bank.slots = slots;
        run(&mut sim, &Command::Advance { steps: 40_000 });
        let jug = StackKey::common(item(&sim, "jug"));
        if wait {
            assert_eq!(sim.world.bank.count(jug), 0);
            sim = saved(&sim, content);
            sim.world.bank.slots = 200;
            run(
                &mut sim,
                &Command::Project(ProjectCmd::Take { station: kiln }),
            );
        }
        sim.world.bank.stack(jug).cloned().unwrap()
    };
    let mut better = 0;
    for seed in 0..40 {
        let stack = fired(&content, seed, false);
        assert_eq!(fired(&content, seed, true), stack, "{seed}");
        let plain = fired(&bare, seed, false);
        assert_eq!((stack.count, stack.ql_sum), (8, plain.ql_sum), "{seed}");
        assert_eq!(stack.lots(), plain.lots(), "{seed}");
        let (band, all) = stack.bands().last().unwrap();
        // No two of these come out alike.
        assert_eq!(stack.best_of(band) > all.ql(), all.count > 1, "{seed}");
        let times = |ql| home::times(&content, ql, Rarity::Common);
        better += u32::from(times(stack.best_of(band)) > times(all.ql()));
    }
    assert!(better > 0, "it never counts for more");
}

#[test]
fn selling_lower_sells_the_poorer_of_one_band_and_keeps_the_best() {
    let content = content();
    let mut sim = sim(&content);
    let jug = put(&mut sim, "jug", Rarity::Common, 1, 79);
    put(&mut sim, "jug", Rarity::Common, 3, 62);
    let below = |ql: u32| {
        Command::Bank(BankCmd::SellBelow {
            item: Some(jug.item),
            below: Ql(ql * Ql::SCALE),
        })
    };
    let nothing = Refusal::Rule("refused.nothing_to_sell");
    assert_eq!(sim.check(&below(62)), Err(nothing));
    // In use at home or a spare, the good one is no poorer for the others.
    let mut spare = sim.clone();
    own(&mut spare, "statue", Rarity::Common, 90);
    for sim in [&mut sim, &mut spare] {
        run(sim, &below(70));
        assert_eq!(sim.world.bank.peek(jug, 1, Pick::Best), Ql(790_000));
        assert_eq!(sim.world.bank.count(jug), 1);
        // Nor are the others better for it: 60 is below 65, their average isn't.
        put(sim, "jug", Rarity::Common, 1, 60);
        run(sim, &below(65));
        assert_eq!(sim.world.bank.count(jug), 1);
    }
    assert_eq!((shelf(&sim), shelf(&spare)), (7, 9));
}

#[test]
fn a_split_and_its_end_keep_the_best_known() {
    let content = content();
    let mut sim = sim(&content);
    let item = item(&sim, "jug");
    let split = |below: Option<u32>| {
        let below = below.map(|ql| Ql(ql * Ql::SCALE));
        Command::Bank(BankCmd::Split { item, below })
    };
    run(&mut sim, &split(Some(76)));
    let high = put(&mut sim, "jug", Rarity::Common, 1, 76);
    let low = put(&mut sim, "jug", Rarity::Common, 1, 70);
    put(&mut sim, "jug", Rarity::Common, 9, 61);
    assert_eq!((high.tier, low.tier, shelf(&sim)), (0, 1, 7));
    // The low stack's own best stands once the high one is gone.
    let mut low_only = sim.clone();
    run(&mut low_only, &sell(high, Pick::Worst, 1));
    assert_eq!(counts(&low_only, "shelf"), Some((Holding::Stack(low), 7)));
    run(&mut low_only, &split(None));
    assert_eq!(counts(&low_only, "shelf"), Some((Holding::Stack(high), 7)));
    run(&mut sim, &split(None));
    let best = sim.world.bank.peek(high, 1, Pick::Best);
    assert_eq!((best, shelf(&sim)), (Ql(760_000), 7));
}

/// A stack of a save from before ticket 0702 says no more than its average: it
/// counts as it did, all of it one lot, and no poorer one lowers it from then on.
#[test]
fn an_old_stack_counts_by_its_average_and_falls_no_more() {
    let content = content();
    let was = sim(&content);
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut file = save::SaveFile::of(&was, &made, &save::SaveMeta::default());
    // One of 79 and one of 63, as they were written then.
    file.world.bank.stacks = vec![save::dto::StackDto {
        item: "jug".to_owned(),
        rarity: "common".to_owned(),
        count: 2,
        ql_sum: 1_420_000,
        ..save::dto::StackDto::default()
    }];
    let text = file.to_text();
    assert!(
        !text.contains(",tops:") && !text.contains(",lots:"),
        "as before"
    );
    let (mut now, ..) = save::from_text(content.clone(), &text).unwrap();
    let jug = StackKey::common(item(&now, "jug"));
    assert_eq!(
        now.world.bank.stacks[&jug].lots(),
        [Lot::of(2, Ql(710_000))]
    );
    assert_eq!(shelf(&now), 7, "71 on average");
    // Poorer ones, and one of its own fine band.
    put(&mut now, "jug", Rarity::Common, 5, 60);
    now.world.bank.put(jug.item, jug.rarity, 9, Ql(710_050));
    now.world.bank.put(jug.item, jug.rarity, 9, Ql(710_010));
    assert_eq!(shelf(&now), 7);
    assert_eq!(now.world.bank.peek(jug, 1, Pick::Best), Ql(710_050));
}

/// What a stack says of its best unit is believed only where it can be so.
#[test]
fn a_best_unit_that_can_not_be_is_not_read() {
    let content = content();
    let mut sim = sim(&content);
    let item = item(&sim, "jug");
    let bank = &mut sim.world.bank;
    let jug = bank.put(item, Rarity::Common, 1, Ql(790_600));
    bank.put(item, Rarity::Common, 1, Ql(790_000));
    bank.put(item, Rarity::Common, 3, Ql(610_000));
    let stack = bank.stacks[&jug].clone();
    assert_eq!(stack.top(), Some(Ql(790_600)));
    let read = |top: u32| Stack::of_lots(stack.all(), stack.lots(), Ql(top));
    assert_eq!(read(790_600), stack);
    // Above its fine band, under the average, or more than leaves the other in its
    // band; and of a band with no units.
    for top in [990_000, 791_000, 790_100, 790_700, 610_500, 850_000, 1] {
        assert_eq!(read(top), read(0), "{top}");
    }
    assert_eq!((read(0).top(), read(0).all()), (None, stack.all()));
    // What doesn't add up is one lot at the average of all.
    let thin = Lot::of(2, Ql(695_000));
    let read = Stack::of_lots(thin, stack.lots(), Ql(790_600));
    assert_eq!((read.lots(), read.top()), (&[thin][..], None));
}

/// Something done to the jugs.
#[derive(Clone, Debug)]
enum Do {
    Put(Rarity, u64, u32),
    SellWorst(usize, u64),
    SellBelow(u32),
    Split(Option<u32>),
    Save,
}

fn things() -> impl Strategy<Value = Do> {
    let ql = || 10_000u32..=1_000_000;
    prop_oneof![
        6 => (0usize..4, 1u64..4, ql()).prop_map(|(t, n, ql)| Do::Put(TIERS[t.saturating_sub(1)], n, ql)),
        3 => (0usize..8, 1u64..5).prop_map(|(at, n)| Do::SellWorst(at, n)),
        1 => ql().prop_map(Do::SellBelow),
        1 => proptest::option::of(ql()).prop_map(Do::Split),
        1 => Just(Do::Save),
    ]
}

proptest! {
    /// Beside a list of every single jug: while the poorest go first, a stack's best is
    /// the best there is, however it was filled, split, joined, sold from and saved. No
    /// jug put in lowers what the shelf gives, and quality comes from nowhere.
    #[test]
    fn a_stack_knows_its_best_unit(all in proptest::collection::vec(things(), 1..40)) {
        let content = content();
        let mut sim = sim(&content);
        let jug = item(&sim, "jug");
        let mut units: BTreeMap<StackKey, Vec<u32>> = BTreeMap::new();
        for one in all {
            match one {
                Do::Put(tier, n, ql) => {
                    let before = shelf(&sim);
                    let key = sim.world.bank.put(jug, tier, n, Ql(ql));
                    prop_assert!(shelf(&sim) >= before);
                    let own = units.entry(key).or_default();
                    own.extend((0..n).map(|_| ql));
                    own.sort_unstable();
                }
                Do::SellWorst(at, n) => {
                    let Some(key) = units.keys().copied().nth(at) else {
                        continue;
                    };
                    run(&mut sim, &sell(key, Pick::Worst, n));
                    let own = units.get_mut(&key).unwrap();
                    let n = usize::try_from(n).unwrap().min(own.len());
                    own.drain(..n);
                }
                Do::SellBelow(ql) => {
                    let (item, below) = (Some(jug), Ql(ql));
                    let sale = Command::Bank(BankCmd::SellBelow { item, below });
                    let given = shelf(&sim);
                    if sim.check(&sale).is_ok() {
                        run(&mut sim, &sale);
                    }
                    prop_assert_eq!(shelf(&sim), given);
                    for (key, own) in &mut units {
                        let left = usize::try_from(sim.world.bank.count(*key)).unwrap();
                        own.drain(..own.len() - left);
                    }
                }
                Do::Split(below) => {
                    let below = below.map(Ql);
                    run(&mut sim, &Command::Bank(BankCmd::Split { item: jug, below }));
                    if below.is_none() {
                        for (key, own) in std::mem::take(&mut units) {
                            let kept = units.entry(StackKey { tier: 0, ..key }).or_default();
                            kept.extend(own);
                            kept.sort_unstable();
                        }
                    }
                }
                Do::Save => {
                    let back = saved(&sim, &content);
                    prop_assert_eq!(&back.world, &sim.world);
                    sim = back;
                }
            }
            units.retain(|_, own| !own.is_empty());
            for (key, own) in &units {
                let stack = &sim.world.bank.stacks[key];
                prop_assert_eq!(stack.count, own.len() as u64);
                prop_assert_eq!(stack.peek(1, Pick::Best), own.last().map(|&ql| Ql(ql)));
                let real: u64 = own.iter().map(|&ql| u64::from(ql)).sum();
                // What went was the average of the poorer ones: never less.
                prop_assert!(stack.ql_sum <= real + own.len() as u64);
            }
            prop_assert_eq!(sim.world.bank.stacks.len(), units.len());
        }
    }
}

/// Something done to one stack of jugs, or to the two that a split makes.
#[derive(Clone, Debug)]
enum Moved {
    Put(u64, u32),
    /// Taken by the best first, the worst first or of one band.
    Take(u8, u64),
    /// Two stacks become one: the first is filled apart.
    Join(Vec<(u64, u32)>),
    Lock,
    Save,
}

fn moves() -> impl Strategy<Value = Moved> {
    // Many of one band, where the best one and the average part.
    let ql = || prop_oneof![600_000u32..800_000, 10_000u32..=1_000_000];
    prop_oneof![
        4 => (1u64..5, ql()).prop_map(|(n, ql)| Moved::Put(n, ql)),
        4 => (0u8..8, 1u64..6).prop_map(|(pick, n)| Moved::Take(pick, n)),
        1 => proptest::collection::vec((1u64..4, ql()), 1..5).prop_map(Moved::Join),
        1 => Just(Moved::Lock),
        1 => Just(Moved::Save),
    ]
}

proptest! {
    /// In whatever order the units go, all the quality that went in is what came out and
    /// what is there, to the last part: the best one is counted once. None is better than
    /// the best ever put in, and a look at the best says what then comes.
    #[test]
    fn a_stack_gives_back_what_went_in(all in proptest::collection::vec(moves(), 1..60)) {
        let content = content();
        let mut sim = sim(&content);
        let jug = StackKey { item: item(&sim, "jug"), rarity: Rarity::Rare, tier: 0 };
        let (mut held, mut most) = ((0u64, 0u64), 0u32);
        for one in all {
            match one {
                Moved::Put(n, ql) => {
                    sim.world.bank.put(jug.item, jug.rarity, n, Ql(ql));
                    held = (held.0 + n, held.1 + n * u64::from(ql));
                    most = most.max(ql);
                }
                Moved::Take(pick, n) => {
                    let pick = match pick {
                        0 => Pick::Best,
                        1 => Pick::Worst,
                        band => Pick::Only(rules::units::Band(band - 2)),
                    };
                    let Some(stack) = sim.world.bank.stacks.get_mut(&jug) else {
                        continue;
                    };
                    let first = stack.peek(1, pick);
                    let lots = stack.take_lots(n, pick);
                    let first = first.filter(|_| pick == Pick::Best);
                    if let (Some(first), Some(lot)) = (first, lots.first()) {
                        prop_assert_eq!(lot.ql(), first);
                    }
                    for lot in lots {
                        prop_assert!(lot.ql() <= Ql(most));
                        held = (held.0 - lot.count, held.1 - lot.ql_sum);
                    }
                }
                Moved::Join(units) => {
                    let mut apart = Sim::new(content.clone(), 1).world.bank;
                    apart.stacks.clear();
                    for (n, ql) in units {
                        apart.put(jug.item, jug.rarity, n, Ql(ql));
                        held = (held.0 + n, held.1 + n * u64::from(ql));
                        most = most.max(ql);
                    }
                    sim.world.bank.join(jug, &apart.stacks[&jug]);
                }
                Moved::Lock => {
                    if let Some(stack) = sim.world.bank.stacks.get_mut(&jug) {
                        stack.locked = !stack.locked;
                    }
                }
                Moved::Save => {
                    let back = saved(&sim, &content);
                    let was = sim.world.bank.stack(jug).cloned().unwrap_or_default();
                    let is = back.world.bank.stack(jug).cloned().unwrap_or_default();
                    prop_assert_eq!((is.count, is.ql_sum), (was.count, was.ql_sum));
                    prop_assert_eq!((is.lots(), is.top()), (was.lots(), was.top()));
                    prop_assert_eq!(is, was);
                    sim = back;
                }
            }
            let stack = sim.world.bank.stack(jug).cloned().unwrap_or_default();
            prop_assert_eq!((stack.count, stack.ql_sum), held);
            let bands = stack.bands().map(|(_, lot)| (lot.count, lot.ql_sum));
            let bands = bands.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            prop_assert_eq!(bands, held);
            prop_assert!(stack.peek(1, Pick::Best).unwrap_or_default() <= Ql(most));
        }
    }
}
