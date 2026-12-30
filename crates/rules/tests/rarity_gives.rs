//! What each tier does and sells for (ticket 0233, `docs/design/quality.md`
//! §7): one test a kind of thing, every tier in it.

use std::sync::Arc;

use rules::bank_cmd::{BankCmd, sale_value};
use rules::body::{self, BodyCmd};
use rules::combat::{Foe, swing};
use rules::content::{Content, ContentFile, fixtures};
use rules::rarity::worth;
use rules::state::singles::address;
use rules::state::{Instance, Rarity, StackKey, Until};
use rules::units::Worth;
use rules::{
    ActionId, Chance, Command, CreatureId, Event, Holding, InstanceId, ItemId, Mult, Pts, Ql, Sim,
    Steps, buffs, gear,
};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const TIERS: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Supreme,
    Rarity::Fantastic,
];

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

fn hold(sim: &mut Sim, name: &str, tier: Rarity, ql: u32) -> InstanceId {
    let held = Instance {
        rarity: tier,
        ..Instance::new(item(sim, name), Ql(ql))
    };
    let id = sim.world.new_instance();
    sim.world.bank.instances.insert(id, held);
    id
}

/// A world with only this `tier` of `name` at quality 50.
fn with(content: &Arc<Content>, name: &str, tier: Rarity) -> Sim {
    let mut sim = Sim::new(content.clone(), 7);
    sim.world.bank.instances.clear();
    hold(&mut sim, name, tier, 500_000);
    sim
}

#[test]
fn a_rare_tool_is_faster_even_at_the_shortest_time_and_adds_quality() {
    for level in [10, 100] {
        let plans = TIERS.map(|tier| {
            let mut sim = with(&fixtures::tiny(), "hatchet", tier);
            sim.world.skills.fill(Pts::points(level));
            sim.plan(action(&sim, "fell_birch"), None).unwrap()
        });
        let [common, rest @ ..] = &plans;
        for (plan, (faster, ql)) in rest.iter().zip([(5, 3), (10, 6), (20, 10)]) {
            assert_eq!(plan.steps, common.steps * 100 / (100 + faster));
            assert_eq!(plan.chance, common.chance);
            for (got, was) in [(plan.ql.0, common.ql.0), (plan.ql.1, common.ql.1)] {
                assert_eq!(got, was.add_capped(Ql(ql * Ql::SCALE)));
            }
            // What is made lies in what the card says.
            assert_eq!(plan.made(0), plan.ql.0);
            assert_eq!(plan.made(u32::MAX), plan.ql.1);
            assert!(plan.gain_per_hour.0.abs_diff(common.gain_per_hour.0) < 200_000);
        }
    }
}

#[test]
fn a_tool_is_picked_by_its_quality_and_its_tier() {
    let content = fixtures::tiny();
    let mut sim = with(&content, "hatchet", Rarity::Common);
    let kind = content.tool_kinds.get("felling").unwrap();
    let rare = hold(&mut sim, "hatchet", Rarity::Rare, 480_000);
    let best = |sim: &Sim| gear::best_tool(&content, &sim.world, &sim.world.bank, (kind, None));
    assert_eq!(best(&sim), Some((rare, Ql(480_000))));
    assert_eq!(gear::weapon(&content, &sim.world), best(&sim));
    let good = hold(&mut sim, "hatchet", Rarity::Common, 520_000);
    assert_eq!(best(&sim).map(|b| b.0), Some(good));
}

#[test]
fn a_rare_tool_helps_an_upgrade_as_a_better_one_would() {
    let content = fixtures::with_upgrade();
    let part = |tier, ql| {
        let mut sim = Sim::new(content.clone(), 7);
        sim.world.bank.instances.clear();
        sim.world.skills.fill(Pts::points(60));
        hold(&mut sim, "saw", tier, ql);
        let worked = hold(&mut sim, "saw", Rarity::Common, 200_000);
        let plan = sim.plan(action(&sim, "improve_wood"), Some(worked));
        plan.unwrap().upgrade.unwrap().part
    };
    let better = |ql| part(Rarity::Common, ql);
    assert_eq!(part(Rarity::Rare, 400_000), better(430_000));
    assert_eq!(part(Rarity::Supreme, 400_000), better(460_000));
    assert_eq!(part(Rarity::Fantastic, 400_000), better(500_000));
}

#[test]
fn a_rare_weapon_deals_more() {
    let foe = Foe {
        creature: CreatureId(0),
        prefix: None,
        wounds: rules::units::Wounds::ZERO,
        swing: Countdown::new(60),
    };
    let [common, rest @ ..] = TIERS.map(|tier| {
        let sim = with(&fixtures::tiny(), "hatchet", tier);
        let (swing, ..) = swing::character(&sim.content, &sim.world, &foe).unwrap();
        swing.mults.iter().map(|m| u64::from(m.0)).product::<u64>()
    });
    // One factor more.
    assert_eq!(rest, [10_600, 11_200, 12_000].map(|by| common * by));
}

/// The tiny content with a shield, a breastplate, and a tool slow to make.
fn armed() -> Arc<Content> {
    let more = r#"(
        items: [
            (id: "buckler", weight: "1kg", value: "0.09c", icon: "buckler",
             equip: (slot: "off_hand", shield: "hatchet")),
            (id: "plate", weight: "1kg", value: "0.09c", icon: "plate",
             equip: (slot: "torso", armour: (zone: Mid, reduce: {Bite: "20%"}))),
            (id: "clock", weight: "1kg", value: "0.90c", icon: "clock", rare_sells: 3),
        ],
        text: {
            "item.buckler": "Buckler", "item.buckler.about": "A shield.",
            "item.plate": "Plate", "item.plate.about": "Armour.",
            "item.clock": "Clock", "item.clock.about": "A clock.",
        },
    )"#;
    let text = fixtures::TINY.replace(
        "plain_weight: 60,",
        r#"plain_weight: 60, block: [("0", "10%"), ("100", "10%")],"#,
    );
    assert_ne!(text, fixtures::TINY);
    let files = [("tiny.ron", text.as_str()), ("more.ron", more)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn a_rare_shield_blocks_more() {
    let content = armed();
    let chances = TIERS.map(|tier| {
        let sim = with(&content, "buckler", tier);
        swing::block(&content, &sim.world).unwrap().1.0 / 10_000_000
    });
    assert_eq!(chances, [10, 13, 16, 20]);
}

#[test]
fn rare_armour_takes_more_by_its_part() {
    let content = armed();
    let taken = TIERS.map(|tier| {
        let mut sim = with(&content, "plate", tier);
        let id = *sim.world.bank.instances.keys().next().unwrap();
        sim.apply(&Command::Gear(gear::GearCmd::Wear(id))).unwrap();
        gear::armour(
            &content,
            &sim.world,
            rules::content::kinds::creature::DmgKind::Bite,
        )
    });
    // A torso is 35% of a set: 7% of 20%, then 1.05, 2.1 and 3.5 points.
    assert_eq!(taken, [Mult(700), Mult(805), Mult(910), Mult(1_050)]);
}

#[test]
fn a_rare_bed_earns_more_rested() {
    let content = fixtures::with_food();
    let earned = TIERS.map(|tier| {
        let mut sim = with(&content, "bed", tier);
        let cap = content.tuning.core.offline_cap;
        let hour = 3_600;
        sim.apply(&Command::Away {
            seconds: cap + 6 * hour,
        })
        .unwrap();
        sim.apply(&Command::CatchUp { steps: u32::MAX }).unwrap();
        sim.world.buffs.rested_left().0
    });
    let [common, rest @ ..] = earned;
    assert!(common > 0);
    for (got, percent) in rest.into_iter().zip([125, 150, 200]) {
        assert!(got.abs_diff(common * percent / 100) <= 1);
    }
    // The best is slept in: quality and tier.
    let mut sim = with(&content, "bed", Rarity::Common);
    let rare = hold(&mut sim, "bed", Rarity::Supreme, 450_000);
    assert_eq!(buffs::bed(&content, &sim.world).unwrap().0, rare);
}

#[test]
fn a_rare_meal_gives_more_for_longer() {
    let content = fixtures::with_food();
    let meals = TIERS.map(|tier| {
        let mut sim = Sim::new(content.clone(), 7);
        let stew = item(&sim, "stew");
        let food = sim.world.bank.put(stew, tier, 1, Ql(500_000));
        sim.apply(&Command::Body(BodyCmd::Eat { food })).unwrap();
        let left = sim.world.body.meal.as_ref().unwrap().left.length();
        (body::gives(&content, &sim.world), left)
    });
    let [(common, lasts), rest @ ..] = meals;
    assert_eq!(Steps(lasts.into()), Steps::secs(1_800));
    let by = [(15_000, 6), (20_000, 12), (30_000, 48)];
    for ((gives, left), (by, hours)) in rest.into_iter().zip(by) {
        assert_eq!(gives, common.times(Mult(by)));
        assert!(gives.gain > common.gain && gives.chance > common.chance);
        assert_eq!(Steps(left.into()), Steps::secs(hours * 3_600));
    }
    // Nothing is given more than whole.
    assert_eq!(common.times(Mult(u32::MAX)).speed, Mult::ONE);
    assert_eq!(common.times(Mult(u32::MAX)).chance, Chance::ONE);
}

#[test]
fn a_rare_thing_sells_by_its_tier() {
    let content = armed();
    let sim = Sim::new(content.clone(), 7);
    let of = |name: &str, tier| worth(&content, item(&sim, name), tier, Ql(500_000), 5).0;
    // In hundredths. Five logs of 2 at 40%: 4; one hatchet 48; a clock 36.
    let sells = |name: &str| TIERS.map(|tier| of(name, tier));
    assert_eq!(sells("log_birch"), [4, 200, 2_000, 20_000]);
    assert_eq!(sells("hatchet"), [240, 2_400, 24_000, 240_000]);
    // Slow to make: its own number, and the same distance above.
    assert_eq!(sells("clock"), [180, 540, 5_400, 54_000]);
    let log = item(&sim, "log_birch");
    assert_eq!(sale_value(&content, log, Ql(500_000), 5), Worth(4));
    let food = fixtures::with_food();
    let sim = Sim::new(food.clone(), 7);
    let stew = item(&sim, "stew");
    let sells = TIERS.map(|tier| worth(&food, stew, tier, Ql(500_000), 10).0);
    assert_eq!(sells, [36, 360, 3_600, 36_000], "food as single things");
}

#[test]
fn a_sale_pays_what_the_tier_is_worth() {
    let mut sim = Sim::new(fixtures::dear(&[]), 7);
    let log = item(&sim, "log_birch");
    let key = sim.world.bank.put(log, Rarity::Rare, 1, Ql(500_000));
    hold(&mut sim, "hatchet", Rarity::Supreme, 500_000);
    // As it is counted, after a command.
    let hatchet = item(&sim, "hatchet");
    let id = address(hatchet, Rarity::Supreme, Ql(500_000)).unwrap();
    for (what, paid) in [(Holding::Stack(key), 180), (Holding::Instance(id), 48)] {
        let sell = Command::Bank(BankCmd::Sell { what, count: 1 });
        let events = sim.apply(&sell).unwrap();
        assert!(events.contains(&Event::Coins { delta: paid }), "{events:?}");
    }
    assert_eq!(sim.world.bank.count(StackKey::common(log)), 0);
}

#[test]
fn use_never_touches_the_tier() {
    let mut sim = with(&fixtures::tiny(), "hatchet", Rarity::Rare);
    let start = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap();
    sim.apply(&Command::Advance { steps: 40_000 }).unwrap();
    let held = sim.world.bank.instances.values().next().unwrap();
    assert!(held.ql < Ql(500_000));
    assert_eq!(held.rarity, Rarity::Rare);
}
