//! What stands at home counts by its quality and its rarity, a single thing and
//! a stack alike (ticket 0692): the plan, the work and the time away agree, the
//! limits hold, and an old save only gains by it.

use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::content::fixtures::{PARTS, TINY};
use rules::content::{Content, ContentFile};
use rules::home::{self, AtHome};
use rules::in_use::{InUse, Role};
use rules::shop::ShopCmd;
use rules::state::{Activity, Instance, Rarity, StackKey, Until};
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
    items: [
        (id: "rack", weight: "9kg", value: "9c", icon: "rack",
         home: (spot: "rack", mods: [(target: Speed(Kind(Gather)), op: Pct("-1%"))])),
        (id: "chair", weight: "9kg", value: "9c", icon: "chair",
         home: (spot: "seat", mods: [(target: Chance(Kind(Make)), op: Add("1%"))])),
        (id: "cart", weight: "9kg", value: "9c", icon: "cart",
         home: (spot: "cart", mods: [(target: Double(Kind(Gather)), op: Pct("4%"))])),
        (id: "clock", weight: "9kg", value: "9c", icon: "clock",
         home: (spot: "clock", mods: [(target: OfflineCap, op: Add("5m"))])),
        (id: "chest", weight: "9kg", value: "9c", icon: "chest", home: (spot: "chest", holds: 3)),
        (id: "jug", stack: true, weight: "1kg", value: "9c", icon: "jug",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.1%"))])),
        (id: "fine_jug", stack: true, weight: "1kg", value: "9c", icon: "jug",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.2%"))])),
        (id: "statue", weight: "9kg", value: "9c", icon: "statue",
         home: (spot: "shelf", mods: [(target: Gain(All), op: Pct("0.1%"))])),
    ],
    shops: [(id: "giver", offers: [
        (give: Item(item: "jug", ql: "50"), price: "1c"), (give: Item(item: "jug", ql: "60"), price: "1c"),
        (give: Item(item: "fine_jug", ql: "50"), price: "1c"), (give: Item(item: "fine_jug", ql: "70"), price: "1c"),
    ])],
    text: {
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
    assert_eq!(counts(&sim, "shelf"), Some((Holding::Instance(statue), 9)));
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
