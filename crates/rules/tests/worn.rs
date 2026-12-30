//! What is worn and what it does (ticket 0320): the slots, armour by its
//! parts, metals and sets, weapons for both hands, what a weapon is good at,
//! rings and what their quality gives.

use std::sync::Arc;

use proptest::prelude::*;
use rules::combat::{FightCmd, Foe, swing};
use rules::content::fixtures::TINY;
use rules::content::kinds::creature::DmgKind;
use rules::content::{Content, ContentFile};
use rules::event::Discard;
use rules::gear::{self, GearCmd};
use rules::state::Rarity;
use rules::state::singles::address;
use rules::units::{Chance, Mult, Ql, Wounds};
use rules::{AreaId, Command, InstanceId, ItemId, Sim, SlotId, body, mods, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// Two sets of armour, a metal's share of a plate, weapons good at something,
/// a shield, two rings and a necklace.
fn content() -> Arc<Content> {
    let mail = |id: &str, slot: &str| {
        format!(
            r#"(id: "{id}", weight: "1kg", value: "0.09c", icon: "{id}", equip: (slot: "{slot}",
             armour: (zone: Mid, set: "mail", slows: "4%", reduce: {{Slash: "30%", Bite: "20%"}}))),"#
        )
    };
    let arm = |id: &str, more: &str| {
        format!(
            r#"(id: "{id}", weight: "1kg", value: "0.09c", icon: "{id}", equip: (slot: "main_hand", {more})),"#
        )
    };
    let ring = |id: &str, value: &str, slot: &str, mods: &str| {
        format!(
            r#"(id: "{id}", weight: "9g", value: "{value}", icon: "{id}",
             equip: (slot: {slot}, counts: Every(10), mods: [{mods}])),"#
        )
    };
    let items: String = [
        mail("coif", "head"),
        mail("shirt", "torso"),
        mail("sleeves", "arms"),
        mail("mitts", "hands"),
        mail("hose", "legs"),
        mail("boots", "feet"),
        r#"(id: "steel_plate", weight: "9kg", value: "0.09c", icon: "p", equip: (slot: "torso",
            armour: (zone: Mid, set: "plate", mult: "1.5", reduce: {Slash: "30%"}))),
           (id: "iron_dome", weight: "9kg", value: "0.09c", icon: "p", equip: (slot: "torso",
            armour: (zone: Mid, reduce: {Slash: "300%"}))),"#
            .to_owned(),
        arm("maul", r#"mods: [(target: Through, op: Add("50%"))],
            weapon: (skill: "hatchet", damage: ("2", "6"), kind: Bite, swing: "3s")"#),
        arm("knife", r#"mods: [(target: Crit, op: Add("8%"))],
            weapon: (skill: "hatchet", damage: ("2", "6"), kind: Slash, swing: "3s")"#),
        arm("greatsword", r#"weapon: (skill: "hatchet", damage: ("4", "10"), mult: "1.25",
            two_handed: true, kind: Slash, swing: "3s")"#),
        r#"(id: "targe", weight: "2kg", value: "0.09c", icon: "t", equip: (slot: "off_hand", shield: "hatchet",
            mods: [(target: Shield, op: Add("3%")), (target: SwingSpeed, op: Pct("4%"))])),"#
            .to_owned(),
        ring("tin_ring", "0.05c", r#""ring", also: "ring_2""#, r#"(target: Speed(All), op: Pct("-1%"))"#),
        ring("gold_ring", "0.50c", r#""ring", also: "ring_2""#, r#"(target: Speed(All), op: Pct("-2%"))"#),
        ring("chain", "0.09c", r#""neck""#, r#"(target: Healing, op: Pct("5%"))"#),
    ]
    .concat();
    let ids = [
        "coif",
        "shirt",
        "sleeves",
        "mitts",
        "hose",
        "boots",
        "steel_plate",
        "iron_dome",
        "maul",
        "knife",
        "greatsword",
        "targe",
        "tin_ring",
        "gold_ring",
        "chain",
    ];
    let words: String = ids
        .iter()
        .map(|id| format!(r#""item.{id}": "Thing", "item.{id}.about": "A thing.","#))
        .collect::<Vec<_>>()
        .concat();
    let offers: String = ids
        .iter()
        .map(|id| format!(r#"(give: Item(item: "{id}", ql: "50"), price: "0.01c"),"#))
        .collect::<Vec<_>>()
        .concat();
    let gear = format!(
        r#"(items: [{items}], shops: [(id: "giver", offers: [{offers}])], text: {{ {words} "shop.giver": "Giver" }})"#
    );
    //Two sets, the second whole with one piece.
    let tiny = TINY.replace(
        r#"flee_at: "70""#,
        r#"flee_at: "70", block: [("0", "10%"), ("100", "50%")], sets: [
            ("mail", 6, [(target: Defense, op: Add("3"))]),
            ("plate", 1, [(target: Armour(Slash), op: Add("4%"))])]"#,
    );
    // A hide that takes 40% off a cut and off a bite.
    let hide = r#"armour: {Slash: "40%", Bite: "40%"}"#;
    let tiny = tiny.replacen(r#"armour: {Crush: "5%"}"#, hide, 1);
    assert_eq!(
        tiny.matches("sets: [").count() + tiny.matches(hide).count(),
        2
    );
    let files = [("tiny.ron", tiny.as_str()), ("gear.ron", gear.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

const MAIL: [&str; 6] = ["coif", "shirt", "sleeves", "mitts", "hose", "boots"];

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id);
    found.unwrap_or_else(|| panic!("no item {id}")).0
}

fn slot(sim: &Sim, id: &str) -> SlotId {
    let found = sim.content.slots.get(id);
    found.unwrap_or_else(|| panic!("no slot {id}"))
}

/// A new `id` of quality `ql` in the bank.
fn give(sim: &mut Sim, id: &str, ql: u32) -> InstanceId {
    let thing = InstanceId(sim.world.next_instance);
    let content = Arc::clone(&sim.content);
    let item = item(sim, id);
    sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
    thing
}

fn gear_cmd(sim: &mut Sim, cmd: GearCmd) {
    let done = sim.apply(&Command::Gear(cmd));
    assert!(done.is_ok(), "{done:?}");
}

/// The number of an `id` of quality `ql` that isn't worn: a plain copy.
fn off(sim: &Sim, id: &str, ql: u32) -> InstanceId {
    let number = address(item(sim, id), Rarity::Common, Ql(ql * Ql::SCALE));
    number.unwrap_or_else(|| panic!("no {id} of {ql}"))
}

/// What `id` is, and its quality in whole points.
fn what(sim: &Sim, id: InstanceId) -> (ItemId, u32) {
    let held = &sim.world.bank.instances[&id];
    (held.item, held.ql.0 / Ql::SCALE)
}

/// A new `id` of quality `ql`, worn.
fn wear(sim: &mut Sim, id: &str, ql: u32) -> InstanceId {
    let thing = give(sim, id, ql);
    gear_cmd(sim, GearCmd::Wear(thing));
    thing
}

fn sim() -> Sim {
    Sim::new(content(), 5)
}

/// The rat, unprefixed.
fn rat() -> Foe {
    Foe {
        creature: rules::CreatureId(0),
        prefix: None,
        wounds: Wounds::ZERO,
        swing: shuyi_core::timer::Countdown::new(1),
    }
}

fn mine(sim: &Sim) -> swing::Swing {
    let swing = swing::character(&sim.content, &sim.world, &rat());
    swing.unwrap_or_else(|| panic!("no weapon")).0
}

#[test]
fn a_whole_set_takes_what_it_says_and_gives_its_bonus() {
    let mut sim = sim();
    let taken = |sim: &Sim, kind| gear::armour(&sim.content, &sim.world, kind);
    let defense = |sim: &Sim| swing::foe(&sim.content, &sim.world, &rat()).defense.0;
    let bare = (defense(&sim), mine(&sim).steps);
    for (n, id) in MAIL.iter().enumerate() {
        assert_eq!(defense(&sim), bare.0, "five of six give nothing yet");
        wear(&mut sim, id, 50);
        let worn = gear::sets(&sim.content, &sim.world);
        assert_eq!(worn[0].1 as usize, n + 1);
    }
    assert_eq!(taken(&sim, DmgKind::Slash), Mult(3_000));
    assert_eq!(taken(&sim, DmgKind::Bite), Mult(2_000));
    assert_eq!(taken(&sim, DmgKind::Crush), Mult::ZERO);
    assert_eq!(defense(&sim), bare.0 + 3_000_000);
    // 4% slower, whatever its quality.
    assert_eq!(mine(&sim).steps, bare.1 * 104 / 100);
    // A piece of another set takes the place of one, and the bonus goes.
    wear(&mut sim, "steel_plate", 50);
    assert_eq!(defense(&sim), bare.0);
    // 65% of the mail's 30%, 35% of 30% x 1.5 for its metal, and 4%.
    assert_eq!(taken(&sim, DmgKind::Slash), Mult(1_950 + 1_575 + 400));
}

#[test]
fn nothing_worn_takes_more_than_the_limit() {
    let mut sim = sim();
    wear(&mut sim, "iron_dome", 100);
    let taken = gear::armour(&sim.content, &sim.world, DmgKind::Slash);
    assert_eq!(taken, gear::ARMOUR_MOST);
}

#[test]
fn a_weapon_for_both_hands_leaves_the_shield_unused_where_it_is() {
    let mut sim = sim();
    let shield = wear(&mut sim, "targe", 50);
    let block = |sim: &Sim| swing::block(&sim.content, &sim.world).map(|b| b.1);
    let fights = |sim: &Sim| gear::fights_with(&sim.content, &sim.world);
    // The shield's own 3% is on top of what the skill gives.
    let (skill, whole) = swing::block(&sim.content, &sim.world).unwrap();
    let plain = swing::block_with(&sim.content, &sim.world, skill, Ql(50 * Ql::SCALE));
    assert_eq!(whole, Chance(plain.0 + 30_000_000));
    let slow = mine(&sim).steps;
    let sword = wear(&mut sim, "greatsword", 50);
    assert_eq!(block(&sim), None);
    assert_eq!(fights(&sim), [sword]);
    assert_eq!(sim.world.equipped[&slot(&sim, "off_hand")], shield);
    // Nor does it slow the swing now; the metal's share is in the damage.
    assert_eq!((slow, mine(&sim).steps), (187, 180));
    assert_eq!(mine(&sim).damage, (Ql(50_000), Ql(125_000)));
    wear(&mut sim, "knife", 50);
    assert_eq!(block(&sim), Some(whole));
    assert!(fights(&sim).contains(&shield));
}

#[test]
fn each_weapon_is_good_at_its_own_thing_and_no_other() {
    let mut sim = sim();
    let numbers = |sim: &Sim| (mine(sim).crit, mine(sim).mults[2]);
    let plain = Chance(50_000_000);
    assert_eq!(numbers(&sim), (plain, Mult(6_000)));
    wear(&mut sim, "maul", 50);
    assert_eq!(numbers(&sim), (plain, Mult(8_000)));
    wear(&mut sim, "knife", 50);
    assert_eq!(numbers(&sim), (Chance(130_000_000), Mult(6_000)));
}

#[test]
fn rings_fill_both_hands_then_take_the_place_of_the_worse() {
    let mut sim = sim();
    let (one, two) = (slot(&sim, "ring"), slot(&sim, "ring_2"));
    let tin = wear(&mut sim, "tin_ring", 50);
    // Put on again, it stays the one ring.
    gear_cmd(&mut sim, GearCmd::Wear(tin));
    assert_eq!(sim.world.equipped.get(&two), None);
    let gold = wear(&mut sim, "gold_ring", 10);
    assert_eq!(
        (sim.world.equipped[&one], sim.world.equipped[&two]),
        (tin, gold)
    );
    // Gold of quality 10 sells for 14c, tin of 50 for 5c.
    let better = wear(&mut sim, "gold_ring", 60);
    assert_eq!(
        (sim.world.equipped[&one], sim.world.equipped[&two]),
        (better, gold)
    );
    // Two of a kind add up.
    let share = mods::share(&sim.content, &sim.world, |t| {
        matches!(t, mods::Target::Speed(_))
    });
    assert_eq!(share, -200 * (7 + 2));
    // On the hand that is picked, whatever the ring there is worth.
    let tin = off(&sim, "tin_ring", 50);
    gear_cmd(&mut sim, GearCmd::WearIn(tin, one));
    let tin = sim.world.equipped[&one];
    assert_eq!(what(&sim, tin), (item(&sim, "tin_ring"), 50));
    assert_eq!(sim.world.equipped[&two], gold);
    // In a slot it doesn't go in, it goes where it would by itself.
    let neck = slot(&sim, "neck");
    let better = off(&sim, "gold_ring", 60);
    gear_cmd(&mut sim, GearCmd::WearIn(better, neck));
    assert_eq!(sim.world.equipped.get(&neck), None);
    let better = sim.world.equipped[&one];
    assert_eq!(what(&sim, better), (item(&sim, "gold_ring"), 60));
    // Rings don't fight, so they never wear.
    assert!(!gear::fights_with(&sim.content, &sim.world).contains(&gold));
    gear_cmd(&mut sim, GearCmd::TakeOff(two));
    assert_eq!(sim.world.equipped.get(&two), None);
    let gold = off(&sim, "gold_ring", 10);
    assert!(sim.world.bank.instances.contains_key(&gold));
    // A bare hand comes first; of two bare ones, the one picked.
    gear_cmd(&mut sim, GearCmd::WearIn(gold, one));
    assert_eq!(sim.world.equipped[&one], better);
    let gold = sim.world.equipped[&two];
    assert_eq!(what(&sim, gold), (item(&sim, "gold_ring"), 10));
    gear_cmd(&mut sim, GearCmd::TakeOff(one));
    gear_cmd(&mut sim, GearCmd::TakeOff(two));
    let tin = off(&sim, "tin_ring", 50);
    gear_cmd(&mut sim, GearCmd::WearIn(tin, two));
    assert_eq!(sim.world.equipped.get(&one), None);
    let tin = sim.world.equipped[&two];
    assert_eq!(what(&sim, tin), (item(&sim, "tin_ring"), 50));
}

#[test]
fn quality_gives_a_step_for_each_ten_points() {
    let mut sim = sim();
    let every = body::heal_every(&sim.content, &sim.world);
    for (ql, steps) in [(0, 1), (9, 1), (10, 2), (50, 6), (100, 11)] {
        wear(&mut sim, "chain", ql);
        let share = mods::share(&sim.content, &sim.world, |t| {
            matches!(t, mods::Target::Healing)
        });
        assert_eq!(share, 500 * steps, "at quality {ql}");
        let faster = u32::try_from(100 + 5 * steps).unwrap();
        assert_eq!(
            body::heal_every(&sim.content, &sim.world),
            every * 100 / faster
        );
    }
}

/// A fighter in a whole set, a shield and rings, in a fight.
fn dressed(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    for id in MAIL
        .iter()
        .chain(&["targe", "knife", "tin_ring", "gold_ring", "chain"])
    {
        wear(&mut sim, id, 40);
    }
    for points in &mut sim.world.skills {
        *points = rules::Pts::points(20);
    }
    let engage = FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    };
    assert_eq!(sim.apply_to(&Command::Fight(engage), &mut Discard), Ok(()));
    sim
}

#[test]
fn a_dressed_fighter_is_saved_and_comes_back_whole() {
    let mut sim = dressed(3);
    sim.apply_to(&Command::Advance { steps: 50_000 }, &mut Discard)
        .unwrap();
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, _, notes) = save::from_text(content(), &text).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world, sim.world);
    // The armour wore a little, the jewelry not.
    let quality = |id: &str| {
        let id = item(&sim, id);
        let mut all = sim.world.bank.instances.values();
        all.find(|i| i.item == id).map(|i| i.ql)
    };
    assert!(quality("coif") < Some(Ql(400_000)));
    assert_eq!(quality("tin_ring"), Some(Ql(400_000)));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// A fight in full dress is the same live, split anywhere, and away.
    #[test]
    fn a_dressed_fight_splits_anywhere(seed in 0u64..999, cuts in prop::collection::vec(1u32..100_000, 1..8)) {
        let mut whole = dressed(seed);
        let (mut parts, mut away) = (whole.clone(), whole.clone());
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
        prop_assert_eq!(&whole.world, &away.world);
    }
}

#[test]
fn armour_that_names_no_set_there_is_is_a_problem() {
    let bad = r#"(items: [(id: "cap", weight: "1kg", value: "0.01c", icon: "c",
        equip: (slot: "head", armour: (zone: High, set: "nope")))],
        text: {"item.cap": "Cap", "item.cap.about": "A cap."})"#;
    let files = [("tiny.ron", TINY), ("bad.ron", bad)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let errors = Content::build(&files).err().unwrap_or_default();
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("no set of armour `nope`")),
        "{errors:?}"
    );
}
