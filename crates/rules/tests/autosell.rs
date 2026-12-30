//! Goods sold as a recipe makes them (ticket 0733): below the player's mark, never what
//! he had, a bundle at a time where one is worth less than a copper, and live as away.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use rules::autosell::{AutoSell, Rule};
use rules::away::AwayReport;
use rules::bank_cmd::BankCmd;
use rules::choice::{self, Chosen, Takes};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::projects::ProjectCmd;
use rules::save::{SaveMeta, from_text, to_text};
use rules::settings::SettingCmd;
use rules::state::{Activity, Instance, Lot, Pile, Rarity, StackKey, Until};
use rules::trade::Goods;
use rules::units::{Mult, Pts, Ql};
use rules::{
    ActionId, Command, Event, Holding, ItemId, Refusal, Sim, StopReason, VecSink, bundle, work,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// A blade sells by itself, a rivet and a peg in bundles; a saw is a tool he uses.
const SMITHY: &str = r#"(
    items: [
        (id: "ore", stack: true, weight: "1kg", value: "0.01c", icon: "o"),
        (id: "blade", weight: "1kg", value: "90.00c", icon: "b"),
        (id: "rivet", weight: "1kg", value: "0.90c", icon: "r"),
        (id: "nail", weight: "1kg", value: "9.00c", icon: "n"),
        (id: "tile", stack: true, weight: "1kg", value: "9.00c", icon: "t"),
        (id: "peg", stack: true, weight: "1kg", value: "0.20c", icon: "p"),
        (id: "bar", stack: true, weight: "1kg", value: "90.00c", icon: "p"),
        (id: "slag", stack: true, weight: "1kg", value: "0.00c", icon: "s"),
        (id: "pot", weight: "1kg", value: "90.00c", icon: "p"),
    ],
    projects: [(id: "kiln", station: (of: "kiln", grade: 1, rooms: 1, room: 10))],
    actions: [
        (id: "make_blade", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "blade")], rarity: true),
        (id: "make_rivet", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "rivet")], rarity: true),
        (id: "make_nail", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "nail")], rarity: true),
        (id: "make_tile", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "tile", count: (1, 3))]),
        (id: "make_saw", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "saw")]),
        (id: "make_hatchet", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "hatchet")]),
        (id: "make_peg", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "peg", count: (2, 3))],
         rarity: true),
        (id: "make_bar", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "bar")], rarity: true),
        (id: "make_slag", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "ore")], outputs: [(item: "slag")]),
        (id: "fire_bar", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "10m",
         difficulty: "0", base_gain: "0.002", never_fails: true,
         inputs: [Item(item: "ore")], outputs: [(item: "bar")]),
        (id: "fire_pot", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "10m",
         difficulty: "0", base_gain: "0.002", never_fails: true,
         inputs: [Item(item: "ore")], outputs: [(item: "pot")]),
    ],
    text: {
        "item.ore": "Ore", "item.ore.about": "Ore.", "item.blade": "Blade",
        "item.blade.about": "A blade.", "item.rivet": "Rivet", "item.rivet.about": "A rivet.",
        "item.nail": "Nail", "item.nail.about": "A nail.", "item.tile": "Tile",
        "item.tile.about": "A tile.", "action.make_nail": "Nail", "action.make_tile": "Tile",
        "item.peg": "Peg", "item.peg.about": "A peg.", "item.bar": "Bar", "item.bar.about": "A bar.",
        "item.slag": "Slag", "item.slag.about": "Slag.", "item.pot": "Pot", "item.pot.about": "A pot.",
        "project.kiln": "Kiln",
        "action.make_blade": "Blade", "action.make_rivet": "Rivet", "action.make_saw": "Saw",
        "action.make_hatchet": "Hatchet", "action.make_peg": "Peg", "action.make_bar": "Bar",
        "action.make_slag": "Slag", "action.fire_bar": "Bar", "action.fire_pot": "Pot",
    },
)"#;

fn content() -> Arc<Content> {
    let tiny = TINY.replace(
        "Start((tools",
        r#"Start((stations: ["kiln"], bank_slots: 60, tools"#,
    );
    let files = [("tiny.ron", tiny.as_str()), ("smithy.ron", SMITHY)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn done<T>(value: Result<T, Refusal>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

/// Carpentry 40 and ore at quality 60 without end: what comes out is around 30 to 40.
fn sim(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    let skill = there(sim.content.skills.names.get("carpentry"));
    sim.world.skills[usize::from(skill.0)] = Pts::points(40);
    let ore = item(&sim, "ore");
    let q60 = Ql(600_000);
    sim.world.bank.put(ore, Rarity::Common, 1_000_000, q60);
    sim
}

fn item(sim: &Sim, name: &str) -> ItemId {
    there(sim.content.items.find(name)).0
}

fn action(sim: &Sim, name: &str) -> ActionId {
    there(sim.content.actions.find(name)).0
}

const fn ql(points: u32) -> Ql {
    Ql(points * 10_000)
}

fn say(sim: &mut Sim, name: &str, what: AutoSell) -> Result<(), Refusal> {
    let action = action(sim, name);
    let cmd = SettingCmd::AutoSell { action, what };
    sim.apply(&Command::Setting(cmd)).map(|_| ())
}

fn below(sim: &mut Sim, name: &str, points: u32) {
    done(say(sim, name, AutoSell::Below(Some(ql(points)))));
}

fn start(sim: &mut Sim, name: &str) {
    let action = action(sim, name);
    done(sim.apply(&Command::Start {
        action,
        target: None,
        until: Until::Forever,
    }));
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let steps = seconds * 60;
    // All of them: `Sim::apply` says only the first.
    let mut sink = VecSink::default();
    done(sim.apply_to(&Command::Advance { steps }, &mut sink));
    sink.events
}

/// What the events say was sold of `item`: how many, and what they paid.
fn sold(events: &[Event], item: ItemId) -> (u64, u64) {
    events.iter().fold((0, 0), |(n, paid), event| match event {
        Event::AutoSold {
            item: own,
            count,
            coins,
        } if *own == item => (n + count, paid + coins.0),
        _ => (n, paid),
    })
}

/// How many of `item` came, by the events.
fn made(events: &[Event], item: ItemId) -> u64 {
    let of = |event: &Event| match event {
        Event::Made { item: own, .. } if *own == item => 1,
        Event::Got { key, count, .. } if key.item == item => *count,
        _ => 0,
    };
    events.iter().map(of).sum()
}

/// What of `item` the bank has: each quality and how many, whatever its rarity.
fn held(sim: &Sim, item: ItemId) -> BTreeMap<(Rarity, Ql), u64> {
    let mut all = BTreeMap::new();
    for (_, i, n) in sim.world.bank.instances.of_with(item) {
        *all.entry((i.rarity, i.ql)).or_default() += n;
    }
    all
}

/// How many of `item` are saved up with the recipe `name`.
fn saved(sim: &Sim, name: &str, item: ItemId) -> u64 {
    let rule = sim.world.autosell.get(&action(sim, name));
    let piles = rule.into_iter().flat_map(|rule| &rule.saved);
    let of = piles.filter(|(key, _)| key.item == item);
    of.map(|(_, pile)| pile.count()).sum()
}

#[test]
fn it_is_off_at_first_and_keeps_rare_goods() {
    let mut sim = sim(1);
    assert!(sim.world.autosell.is_empty());
    let blade = item(&sim, "blade");
    start(&mut sim, "make_blade");
    let events = pass(&mut sim, 600);
    assert_eq!(sold(&events, blade), (0, 0));
    assert_eq!(
        held(&sim, blade).values().sum::<u64>(),
        made(&events, blade)
    );
    // Set and unset, nothing is left of it, nor in the save.
    below(&mut sim, "make_blade", 30);
    assert!(!there(sim.world.autosell.values().next()).sell_rare);
    done(say(&mut sim, "make_blade", AutoSell::Below(None)));
    assert!(sim.world.autosell.is_empty());
}

#[test]
fn only_a_recipe_whose_goods_pay_has_it() {
    let mut sim = sim(1);
    let set = AutoSell::Below(Some(ql(30)));
    for name in ["make_slag", "fell_birch"] {
        assert_eq!(say(&mut sim, name, set), Err(Refusal::Unknown), "{name}");
    }
    for name in ["make_blade", "make_peg", "fire_bar"] {
        assert_eq!(say(&mut sim, name, set), Ok(()), "{name}");
    }
}

#[test]
fn what_is_below_the_mark_is_sold_at_once_and_the_rest_stays() {
    let mut sim = sim(2);
    let blade = item(&sim, "blade");
    below(&mut sim, "make_blade", 35);
    start(&mut sim, "make_blade");
    let coins = sim.world.coins.0;
    let events = pass(&mut sim, 3_600);
    let (n, paid) = sold(&events, blade);
    let kept = held(&sim, blade);
    assert!(n > 50 && !kept.is_empty(), "{n} sold, {kept:?} kept");
    assert!(kept.keys().all(|&(_, own)| own >= ql(35)), "{kept:?}");
    assert_eq!(n + kept.values().sum::<u64>(), made(&events, blade));
    assert_eq!(sim.world.coins.0, coins + paid);
    // Each paid what the bank pays for one alone.
    let content = sim.content.clone();
    let alone = |own: Ql| {
        let goods = [Lot::of(1, own)];
        let common = (blade, Rarity::Common);
        Goods::new(&content, common, Mult::ONE, goods).pays().0
    };
    let qls = events.iter().filter_map(|event| match event {
        Event::Made { item, ql, .. } if *item == blade => Some(*ql),
        _ => None,
    });
    let should: u64 = qls.filter(|&own| own < ql(35)).map(alone).sum();
    assert_eq!(paid, should);
}

#[test]
fn all_else_is_as_if_it_was_kept() {
    for (name, seconds) in [
        ("make_blade", 7_200),
        ("make_rivet", 7_200),
        ("make_peg", 7_200),
    ] {
        let (mut own, mut twin) = (sim(3), sim(3));
        below(&mut own, name, 100);
        for sim in [&mut own, &mut twin] {
            start(sim, name);
            pass(sim, seconds);
        }
        let (own, twin) = (&own.world, &twin.world);
        assert_ne!(own.coins, twin.coins, "{name}");
        assert_eq!(own.skills, twin.skills, "{name}");
        assert_eq!(own.chars, twin.chars, "{name}");
        assert_eq!(own.rng, twin.rng, "{name}");
        assert_eq!(own.stats, twin.stats, "{name}");
        assert_eq!(own.records, twin.records, "{name}");
        assert_eq!(own.finds, twin.finds, "{name}");
        assert_eq!(own.familiarity, twin.familiarity, "{name}");
        assert_eq!(own.next_instance, twin.next_instance, "{name}");
    }
}

/// Has the job under way be a lucky one.
fn lucky(sim: &mut Sim) {
    sim.world.rarity.lucky = true;
}

#[test]
fn a_rare_one_stays_unless_the_player_says_no() {
    for (name, goods) in [
        ("make_blade", "blade"),
        ("make_bar", "bar"),
        ("make_peg", "peg"),
    ] {
        for keep in [true, false] {
            let mut sim = sim(4);
            let goods = item(&sim, goods);
            below(&mut sim, name, 100);
            done(say(&mut sim, name, AutoSell::KeepRare(keep)));
            let mut rare = 0;
            start(&mut sim, name);
            for _ in 0..20 {
                lucky(&mut sim);
                let events = pass(&mut sim, 5);
                let found = |e: &&Event| matches!(e, Event::Rarity { item, .. } if *item == goods);
                rare += events.iter().filter(found).count() as u64;
            }
            assert!(rare > 3, "{name}: {rare} rare");
            let bank = &sim.world.bank;
            let single = held(&sim, goods).into_iter();
            let single = single.map(|((rarity, _), n)| (rarity, n));
            let stacks = bank.stacks_of(goods).map(|(key, s)| (key.rarity, s.count));
            let all: Vec<_> = single.chain(stacks).collect();
            assert!(
                all.iter().all(|(rarity, _)| *rarity != Rarity::Common),
                "{all:?}"
            );
            let kept: u64 = all.iter().map(|(_, n)| n).sum();
            assert_eq!(kept, if keep { rare } else { 0 }, "{name}");
        }
    }
}

#[test]
fn a_rare_unit_sold_is_never_one_he_had() {
    let mut sim = sim(4);
    let bar = item(&sim, "bar");
    let old = Rarity::Supreme;
    for (rarity, own) in [(Rarity::Rare, 20), (old, 90), (Rarity::Fantastic, 10)] {
        sim.world.bank.put(bar, rarity, 7, ql(own));
    }
    let of = |sim: &Sim| -> Vec<_> {
        let held = sim.world.bank.stacks_of(bar);
        held.map(|(key, stack)| (key, stack.clone())).collect()
    };
    let had = of(&sim);
    below(&mut sim, "make_bar", 100);
    done(say(&mut sim, "make_bar", AutoSell::KeepRare(false)));
    start(&mut sim, "make_bar");
    for _ in 0..20 {
        lucky(&mut sim);
        pass(&mut sim, 5);
    }
    assert_eq!(of(&sim), had);
}

#[test]
fn cheap_ones_are_saved_up_and_sold_a_bundle_at_a_time() {
    for (name, goods) in [("make_rivet", "rivet"), ("make_peg", "peg")] {
        let mut sim = sim(5);
        let goods = item(&sim, goods);
        below(&mut sim, name, 100);
        start(&mut sim, name);
        let (mut waits, mut bundles) = (0, 0);
        for _ in 0..400 {
            let had = saved(&sim, name, goods);
            let events = pass(&mut sim, 5);
            let (sold, paid) = sold(&events, goods);
            let new = made(&events, goods);
            let now = saved(&sim, name, goods);
            assert_eq!(had + new, now + sold, "{name}");
            if sold == 0 {
                assert_eq!(paid, 0);
                waits += u32::from(now > 0);
                continue;
            }
            bundles += 1;
            assert!(sold > 1 && paid > 0, "{name}: {sold} for {paid}");
        }
        assert!(waits > 50 && bundles > 3, "{name}: {waits}, {bundles}");
        // Never enough for a bundle by the bank's own count.
        let rule = &sim.world.autosell[&action(&sim, name)];
        for pile in rule.saved.values() {
            let lots = pile.first(u64::MAX);
            let goods = Goods::new(&sim.content, (goods, Rarity::Common), Mult::ONE, lots);
            assert_eq!(goods.bundle(), Some(pile.size));
            assert!(pile.count() < pile.size);
        }
        // The bank has none of them.
        assert!(held(&sim, goods).is_empty() && !sim.world.bank.owns(goods));
    }
}

/// What is saved up is the recipe's: no choice of the bank's slots holds it, sells it or
/// puts it in a bundle (ticket 0735).
#[test]
fn what_is_saved_up_is_in_no_choice_of_the_bank() {
    let mut sim = sim(5);
    let goods = item(&sim, "rivet");
    below(&mut sim, "make_rivet", 100);
    start(&mut sim, "make_rivet");
    for _ in 0..400 {
        if saved(&sim, "make_rivet", goods) > 0 {
            break;
        }
        pass(&mut sim, 5);
    }
    let waits = saved(&sim, "make_rivet", goods);
    assert!(waits > 0);
    let all = |packed| Chosen {
        what: Holding::Stack(StackKey::common(goods)),
        packed,
        from: ql(0),
        to: Ql(u32::MAX),
        count: u64::MAX,
    };
    let chosen = vec![all(false), all(true)];
    assert_eq!(choice::takes(&sim, &chosen), Takes::default());
    for cmd in [
        BankCmd::SellMany(chosen.clone()),
        BankCmd::BundleMany(chosen),
    ] {
        assert!(sim.apply(&Command::Bank(cmd)).is_err());
    }
    assert_eq!(saved(&sim, "make_rivet", goods), waits);
}

/// Goods that sell one by one for a few copper: a sale of one alone would lose the parts
/// of a copper.
#[test]
fn goods_worth_a_few_copper_wait_and_are_sold_ten_at_once() {
    for (name, goods) in [("make_nail", "nail"), ("make_tile", "tile")] {
        let mut sim = sim(9);
        let goods = item(&sim, goods);
        below(&mut sim, name, 100);
        start(&mut sim, name);
        let content = sim.content.clone();
        let bank = |lots: &[Lot]| {
            let kind = (goods, Rarity::Common);
            Goods::new(&content, kind, Mult::ONE, lots.iter().copied())
        };
        let (mut waiting, mut sales, mut paid, mut alone, mut by_ten) = (vec![], 0, 0, 0, 0);
        let mut all = Vec::new();
        for _ in 0..600 {
            let events = pass(&mut sim, 5);
            for event in &events {
                let one = match event {
                    Event::Made { item, ql, .. } if *item == goods => Lot::of(1, *ql),
                    Event::Got { key, count, ql } if key.item == goods => Lot::of(*count, *ql),
                    _ => continue,
                };
                let each = bank(&[Lot::of(1, one.ql())]).pays().0;
                assert!((1..10).contains(&each), "{name}: {each}c");
                alone += each * one.count;
                for _ in 0..one.count {
                    waiting.push(Lot::of(1, one.ql()));
                }
            }
            let (count, coins) = sold(&events, goods);
            assert_eq!(count % 10, 0, "{name}");
            paid += coins;
            // The worst ten of those that wait, as the bank sells them.
            if waiting.len() >= 10 {
                waiting.sort_by_key(Lot::ql);
                let ten: Vec<Lot> = waiting.drain(..10).collect();
                assert_eq!((count, coins), (10, bank(&ten).pays().0), "{name}");
                by_ten += coins;
                all.extend(ten);
                sales += 1;
            }
            assert_eq!(saved(&sim, name, goods), waiting.len() as u64, "{name}");
        }
        assert!(sales > 30, "{name}: {sales}");
        // No less than the bank's own sales, more than one by one, and within a copper a
        // sale of what a single great sale pays.
        assert_eq!(paid, by_ten);
        assert!(paid > alone, "{name}: {paid}c, one by one {alone}c");
        assert!(paid + sales >= bank(&all).pays().0, "{name}: {paid}c");
    }
}

#[test]
fn a_bundle_is_of_the_size_and_pay_the_bank_gives() {
    let mut sim = sim(6);
    let rivet = item(&sim, "rivet");
    below(&mut sim, "make_rivet", 100);
    start(&mut sim, "make_rivet");
    // Up to the first bundle.
    let mut qls = Vec::new();
    let (count, paid) = loop {
        let events = pass(&mut sim, 5);
        for event in &events {
            if let Event::Made { ql, .. } = event {
                qls.push(*ql);
            }
        }
        let all = sold(&events, rivet);
        if all.0 > 0 {
            break all;
        }
    };
    // The same, made into a bundle and sold by hand.
    let mut hand = self::sim(6);
    for own in &qls {
        let one = Instance::new(rivet, *own);
        hand.world.bank.instances.add(&one, 1);
    }
    let key = StackKey::common(rivet);
    let offer = there(bundle::offer(&hand, Holding::Stack(key)));
    assert_eq!((offer.size, offer.most()), (count, 1));
    let coins = hand.world.coins.0;
    let what = Holding::Stack(key);
    done(hand.apply(&Command::Bank(BankCmd::Bundle { what, count: 1 })));
    done(hand.apply(&Command::Bank(BankCmd::SellBundles { key, count: 1 })));
    assert_eq!(hand.world.coins.0 - coins, paid);
}

#[test]
fn what_is_saved_up_can_be_taken_back() {
    for (name, goods) in [("make_rivet", "rivet"), ("make_peg", "peg")] {
        let mut sim = sim(7);
        let goods = item(&sim, goods);
        below(&mut sim, name, 100);
        start(&mut sim, name);
        while saved(&sim, name, goods) == 0 {
            pass(&mut sim, 5);
        }
        done(sim.apply(&Command::Stop));
        let n = saved(&sim, name, goods);
        let mut off = sim.clone();
        done(say(&mut sim, name, AutoSell::TakeBack));
        done(say(&mut off, name, AutoSell::Below(None)));
        for (sim, on) in [(&sim, true), (&off, false)] {
            let bank = held(sim, goods).values().sum::<u64>();
            let stacks: u64 = sim.world.bank.stacks_of(goods).map(|(_, s)| s.count).sum();
            assert_eq!((saved(sim, name, goods), bank + stacks), (0, n), "{name}");
            assert_eq!(!sim.world.autosell.is_empty(), on);
        }
        // Another mark judges only what is made from then on.
        below(&mut sim, name, 1);
        pass(&mut sim, 60);
        assert_eq!(saved(&sim, name, goods), 0);
    }
}

/// Units of many qualities come back as they went in, none at an average of the others.
#[test]
fn what_is_taken_back_has_the_quality_it_was_made_with() {
    let mut sim = sim(4);
    let peg = item(&sim, "peg");
    below(&mut sim, "make_peg", 100);
    let id = action(&sim, "make_peg");
    let mut pile = Pile::default();
    for points in [3, 4, 7, 12, 13] {
        pile.put(Lot::of(2, ql(points)));
    }
    let was = pile.units.lots().to_vec();
    assert_eq!(was.len(), 5);
    let rule = there(sim.world.autosell.get_mut(&id));
    rule.saved.insert(StackKey::common(peg), pile);
    done(say(&mut sim, "make_peg", AutoSell::TakeBack));
    let got = there(sim.world.bank.stack(StackKey::common(peg)));
    assert_eq!(got.lots(), was);
}

#[test]
fn what_is_saved_up_waits_for_room_in_the_bank() {
    let mut sim = sim(7);
    let (tile, bar) = (item(&sim, "tile"), item(&sim, "bar"));
    below(&mut sim, "make_tile", 100);
    start(&mut sim, "make_tile");
    while saved(&sim, "make_tile", tile) == 0 {
        pass(&mut sim, 5);
    }
    done(sim.apply(&Command::Stop));
    let n = saved(&sim, "make_tile", tile);
    let used = sim.world.bank.used(&sim.content);
    sim.world.bank.slots = used;
    let back = say(&mut sim, "make_tile", AutoSell::TakeBack);
    assert_eq!(back, Err(Refusal::BankFull));
    // Off, it is still the player's, over a save too.
    done(say(&mut sim, "make_tile", AutoSell::Below(None)));
    assert_eq!(saved(&sim, "make_tile", tile), n);
    let mut sim = reopened(&sim);
    assert_eq!(saved(&sim, "make_tile", tile), n);
    sim.world.bank.slots = used + 1;
    done(say(&mut sim, "make_tile", AutoSell::TakeBack));
    assert!(sim.world.autosell.is_empty());
    let stacks: u64 = sim.world.bank.stacks_of(tile).map(|(_, s)| s.count).sum();
    assert_eq!(stacks, n);
    // Single things take no slot.
    below(&mut sim, "make_nail", 100);
    start(&mut sim, "make_nail");
    pass(&mut sim, 60);
    done(sim.apply(&Command::Stop));
    sim.world.bank.slots = 0;
    done(say(&mut sim, "make_nail", AutoSell::TakeBack));
    assert!(
        sim.world
            .autosell
            .values()
            .all(|rule| rule.saved.is_empty())
    );
    assert!(!sim.world.bank.owns(bar));
}

#[test]
fn a_locked_stack_keeps_what_it_gets() {
    let mut sim = sim(8);
    let bar = item(&sim, "bar");
    let key = sim.world.bank.put(bar, Rarity::Common, 1, ql(50));
    let what = Holding::Stack(key);
    done(sim.apply(&Command::Bank(BankCmd::Lock { what, on: true })));
    below(&mut sim, "make_bar", 100);
    start(&mut sim, "make_bar");
    let events = pass(&mut sim, 300);
    assert_eq!(sold(&events, bar), (0, 0));
    assert_eq!(sim.world.bank.count(key), 1 + made(&events, bar));
}

#[test]
fn the_best_of_a_tool_he_uses_is_never_sold() {
    let mut sim = sim(9);
    let saw = item(&sim, "saw");
    // The one he starts with is worse than all he makes.
    below(&mut sim, "make_saw", 100);
    start(&mut sim, "make_saw");
    let mut best = Ql(200_000);
    for _ in 0..200 {
        let events = pass(&mut sim, 5);
        for event in &events {
            let Event::Made { item, ql, .. } = event else {
                continue;
            };
            let gone = saved(&sim, "make_saw", saw);
            let ql = &ql.to_hundredth();
            let there = held(&sim, saw).keys().any(|&(_, own)| own == *ql);
            assert!(
                *item == saw && (*ql <= best || there),
                "{ql:?} of {best:?}, {gone}"
            );
            best = best.max(*ql);
        }
    }
    // Each is better than those before it, and the one in his hand is the best made.
    assert_eq!(
        held(&sim, saw).keys().map(|&(_, own)| own).max(),
        Some(best)
    );
    assert!(held(&sim, saw).len() < 12, "{:?}", held(&sim, saw));
}

#[test]
fn the_first_of_a_tool_he_has_none_of_stays() {
    let mut sim = sim(9);
    let hatchet = item(&sim, "hatchet");
    sim.world.bank.instances.retain(|_, i| i.item != hatchet);
    sim.world.equipped.clear();
    below(&mut sim, "make_hatchet", 100);
    start(&mut sim, "make_hatchet");
    while held(&sim, hatchet).is_empty() {
        assert_eq!(saved(&sim, "make_hatchet", hatchet), 0);
        pass(&mut sim, 5);
    }
    let events = pass(&mut sim, 600);
    let kept = held(&sim, hatchet).values().sum::<u64>();
    assert!(made(&events, hatchet) > 3 * kept, "{kept} kept");
}

#[test]
fn a_full_bank_stops_no_work_whose_goods_are_sold() {
    let mut full = sim(10);
    // The ore holds the one slot there is.
    full.world.bank.slots = 1;
    let job = |sim: &Sim, name: &str| (action(sim, name), None, Until::Forever);
    for name in ["make_bar", "make_peg"] {
        let mut sim = full.clone();
        let barred = |sim: &Sim| {
            let plan = done(sim.plan(action(sim, name), None));
            plan.missing.contains(&Refusal::BankFull)
        };
        assert!(barred(&sim), "{name}");
        below(&mut sim, name, 100);
        // Now the ore ends it, and that far away.
        let ore = item(&sim, "ore");
        let key = StackKey::common(ore);
        sim.world.bank.take(key, 1_000_000 - 500);
        let ends = there(work::ends::ends(&sim, job(&sim, name), &[]));
        assert_eq!(ends.why, StopReason::OutOfInputs(ore), "{name}");
        start(&mut sim, name);
        let mut steps = 0_u64;
        while matches!(sim.world.activity, Activity::Working(_)) {
            pass(&mut sim, 5);
            steps += 300;
        }
        let off = steps.abs_diff(ends.steps);
        assert!(
            off * 20 < steps,
            "{name}: {} said, {steps} played",
            ends.steps
        );
        assert!(sim.world.bank.used(&sim.content) <= 1);
        // With a mark that some pass, there must be room for those.
        let mut sim = full.clone();
        below(&mut sim, name, 35);
        assert!(barred(&sim), "{name}");
    }
}

#[test]
fn what_a_kiln_fires_is_judged_piece_by_piece() {
    for (name, goods) in [("fire_bar", "bar"), ("fire_pot", "pot")] {
        let mut sim = sim(11);
        let goods = item(&sim, goods);
        let load = ProjectCmd::Load {
            action: action(&sim, name),
            units: 0,
        };
        done(sim.apply(&Command::Project(load.clone())));
        let mut twin = sim.clone();
        let events = pass(&mut twin, 601);
        let mut all: Vec<Ql> = events
            .iter()
            .filter_map(|e| match e {
                Event::Made { ql, .. } => Some(*ql),
                _ => None,
            })
            .collect();
        all.sort_unstable();
        let mark = if all.is_empty() {
            40
        } else {
            all[all.len() / 2].0 / 10_000
        };
        below(&mut sim, name, mark);
        let events = pass(&mut sim, 601);
        assert_eq!(made(&events, goods), 10, "{name}");
        let (n, paid) = sold(&events, goods);
        assert!(n > 0 && paid > 0, "{name}: {n} for {paid}");
        let kept = held(&sim, goods).values().sum::<u64>();
        let stacks: u64 = sim.world.bank.stacks_of(goods).map(|(_, s)| s.count).sum();
        assert_eq!(n + kept + stacks, 10, "{name}");
        assert_eq!(sim.world.rng, twin.world.rng);
        assert_eq!(sim.world.skills, twin.world.skills);
    }
}

/// `seconds` away, caught up in slices of `slice` steps, and the report.
fn away(sim: &mut Sim, seconds: u64, slice: u32) -> AwayReport {
    done(sim.apply(&Command::Away { seconds }));
    loop {
        let events = done(sim.apply(&Command::CatchUp { steps: slice }));
        for event in events {
            if let Event::AwayOver(report) = event {
                return *report;
            }
        }
    }
}

#[test]
fn hours_away_are_hours_at_the_screen_and_the_report_counts_the_sales() {
    for name in ["make_blade", "make_rivet", "make_peg", "make_saw"] {
        let mut live = sim(12);
        below(&mut live, name, 33);
        start(&mut live, name);
        let mut gone = live.clone();
        let mut closed = live.clone();
        let mut events = Vec::new();
        for _ in 0..60 {
            events.extend(pass(&mut live, 300));
        }
        let report = away(&mut gone, 18_000, 7_777);
        assert_eq!(live.world, gone.world, "{name}");
        let of = there(
            live.content
                .actions
                .get(action(&live, name))
                .outputs
                .first(),
        )
        .item;
        let all = sold(&events, of);
        assert!(all.0 > 100, "{name}: {all:?}");
        assert_eq!(report.sold, BTreeMap::from([(of, all)]), "{name}");
        assert_eq!(report.coins, i64::try_from(all.1).unwrap_or(0), "{name}");
        // Saved and opened again on the way, it goes on the same.
        for _ in 0..5 {
            pass(&mut closed, 3_600);
            closed = reopened(&closed);
        }
        assert_eq!(live.world, closed.world, "{name}");
    }
}

fn reopened(sim: &Sim) -> Sim {
    let made = Made::new("tests", ContentHash::default());
    let text = to_text(sim, &made, &SaveMeta::default());
    let opened = from_text(sim.content.clone(), &text);
    opened.unwrap_or_else(|e| panic!("{e:?}")).0
}

#[test]
fn it_is_kept_in_the_save_and_a_recipe_that_is_gone_gives_back() {
    let mut sim = sim(13);
    let rivet = item(&sim, "rivet");
    below(&mut sim, "make_rivet", 37);
    done(say(&mut sim, "make_rivet", AutoSell::KeepRare(false)));
    start(&mut sim, "make_rivet");
    while saved(&sim, "make_rivet", rivet) < 2 {
        pass(&mut sim, 5);
    }
    let again = reopened(&sim);
    assert_eq!(again.world, sim.world);
    let rule = &again.world.autosell[&action(&sim, "make_rivet")];
    assert_eq!((rule.below, rule.sell_rare), (Some(ql(37)), true));
    // Without the recipe, what waited is in the bank.
    let n = saved(&sim, "make_rivet", rivet) + held(&sim, rivet).values().sum::<u64>();
    done(sim.apply(&Command::Stop));
    let made = Made::new("tests", ContentHash::default());
    let text = to_text(&sim, &made, &SaveMeta::default());
    let smithy = SMITHY.replace("make_rivet", "beat_rivet");
    let tiny = TINY.replace(
        "Start((tools",
        r#"Start((stations: ["kiln"], bank_slots: 60, tools"#,
    );
    let files = [("tiny.ron", tiny.as_str()), ("smithy.ron", smithy.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")));
    let opened = from_text(content, &text)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .0;
    assert!(opened.world.autosell.is_empty());
    assert_eq!(held(&opened, rivet).values().sum::<u64>(), n);
}

/// `n` of `name` of quality `at`, saved up for a recipe.
fn pile(sim: &Sim, name: &str, n: u64, at: Ql) -> (StackKey, Pile) {
    let item = item(sim, name);
    let mut pile = Pile::default();
    if sim.content.items.get(item).stack {
        pile.put(Lot::of(n, at));
    } else {
        pile.singles.add(&Instance::new(item, at), n);
    }
    (StackKey::common(item), pile)
}

/// `sim`, saved and opened by a game in which each first name is the second.
fn renamed(sim: &Sim, names: &[(&str, &str)]) -> Sim {
    let made = Made::new("tests", ContentHash::default());
    let mut text = to_text(sim, &made, &SaveMeta::default());
    for (old, new) in names {
        assert!(text.contains(old), "{old}");
        text = text.replace(old, new);
    }
    let opened = from_text(sim.content.clone(), &text);
    opened.unwrap_or_else(|e| panic!("{e:?}")).0
}

#[test]
fn two_recipes_that_became_one_keep_what_both_saved_up() {
    for (one, other) in [("rivet", "nail"), ("peg", "tile")] {
        let mut sim = sim(17);
        let (first, second) = (format!("make_{one}"), format!("make_{other}"));
        for (name, action, (n, at), below, sell_rare) in [
            (one, &first, (2, 20), 40, true),
            (other, &second, (3, 12), 25, false),
        ] {
            let rule = Rule {
                below: Some(ql(below)),
                sell_rare,
                saved: BTreeMap::from([pile(&sim, name, n, ql(at))]),
            };
            let action = self::action(&sim, action);
            sim.world.autosell.insert(action, rule);
        }
        let to = if one == "peg" { '=' } else { '/' };
        let names = [
            (format!("{second}:"), format!("{first}:")),
            (format!(" {other}{to}"), format!(" {one}{to}")),
        ];
        let names = names.each_ref().map(|(a, b)| (a.as_str(), b.as_str()));
        let opened = renamed(&sim, &names);
        let item = item(&sim, one);
        assert_eq!(opened.world.autosell.len(), 1);
        assert_eq!(saved(&opened, &first, item), 5, "{one}");
        let rule = &opened.world.autosell[&action(&sim, &first)];
        // Of the two marks the one that sells less.
        assert_eq!((rule.below, rule.sell_rare), (Some(ql(25)), false));
        let pile = &rule.saved[&StackKey::common(item)];
        let sum: u64 = pile.first(u64::MAX).iter().map(|lot| lot.ql_sum).sum();
        assert_eq!(sum, 2 * u64::from(ql(20).0) + 3 * u64::from(ql(12).0));
        // It is as large as one that was never apart, and sells as that does.
        assert!(pile.size > 0);
        assert_eq!(reopened(&opened).world, opened.world);
    }
}

#[test]
fn a_recipe_with_no_mark_sells_nothing_once_it_is_one_with_another() {
    let mut sim = sim(18);
    below(&mut sim, "make_rivet", 40);
    let none = Rule {
        saved: BTreeMap::from([pile(&sim, "nail", 3, ql(20))]),
        ..Rule::default()
    };
    let nail = action(&sim, "make_nail");
    sim.world.autosell.insert(nail, none);
    let opened = renamed(&sim, &[("make_nail:", "make_rivet:")]);
    let rule = &opened.world.autosell[&action(&sim, "make_rivet")];
    assert_eq!(rule.below, None);
    assert_eq!(saved(&opened, "make_rivet", item(&sim, "nail")), 3);
}

#[test]
fn two_items_that_became_one_are_in_one_pile() {
    let mut sim = sim(19);
    let both = Rule {
        below: Some(ql(40)),
        sell_rare: false,
        saved: BTreeMap::from([
            pile(&sim, "rivet", 2, ql(20)),
            pile(&sim, "nail", 2, ql(20)),
        ]),
    };
    let rivet = action(&sim, "make_rivet");
    sim.world.autosell.insert(rivet, both);
    let opened = renamed(&sim, &[(" nail/", " rivet/")]);
    assert_eq!(saved(&opened, "make_rivet", item(&sim, "rivet")), 4);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever he had, whatever the mark: all of it is still there, and what came to it
    /// is not below the mark but for the best of what he uses.
    #[test]
    fn no_older_copy_is_ever_sold(
        seed in 0u64..1_000,
        which in 0usize..4,
        mark in 1u32..60,
        keep in any::<bool>(),
        had in proptest::collection::vec((100u32..10_000, 1u32..4), 0..12),
        minutes in 1u32..60,
    ) {
        let names = [("make_blade", "blade"), ("make_rivet", "rivet"), ("make_saw", "saw"),
                     ("make_peg", "peg")];
        let (name, goods) = names[which];
        let mut sim = sim(seed);
        let goods = item(&sim, goods);
        let stack = sim.content.items.get(goods).stack;
        for (own, n) in had {
            let own = Ql(own * Ql::HUNDREDTH);
            sim.world.grant(&sim.content.clone(), goods, n, own);
        }
        let old = held(&sim, goods);
        let units = sim.world.bank.stacks_of(goods);
        let units: Vec<_> = units.map(|(key, stack)| (key, stack.clone())).collect();
        below(&mut sim, name, mark);
        done(say(&mut sim, name, AutoSell::KeepRare(keep)));
        start(&mut sim, name);
        let events = pass(&mut sim, minutes * 60);
        let new = held(&sim, goods);
        let (sold, _) = sold(&events, goods);
        let waits = saved(&sim, name, goods);
        if stack {
            let bank = &sim.world.bank;
            for (key, was) in &units {
                let now = bank.stack(*key).cloned().unwrap_or_default();
                prop_assert!(now.count >= was.count);
                for lot in was.lots() {
                    let mut there = Lot::default();
                    now.lots_of(lot.ql().fine()).for_each(|own| there.put(*own));
                    prop_assert!(there.count >= lot.count && there.ql_sum >= lot.ql_sum);
                }
            }
            let before: u64 = units.iter().map(|(_, s)| s.count).sum();
            let after: u64 = bank.stacks_of(goods).map(|(_, s)| s.count).sum();
            prop_assert_eq!(before + made(&events, goods), after + sold + waits);
            return Ok(());
        }
        let used = name == "make_saw";
        for (kind, n) in &old {
            // The one he saws with is kept up, not sold.
            let there = new.get(kind).copied().unwrap_or(0);
            prop_assert!(there >= *n || used && there + 1 >= *n, "{kind:?}: {there} of {n}");
        }
        let all = |of: &BTreeMap<_, u64>| of.values().sum::<u64>();
        prop_assert_eq!(all(&old) + made(&events, goods), all(&new) + sold + waits);
        let came = new.iter().filter(|(kind, n)| old.get(kind).is_none_or(|had| had < n));
        for ((rarity, own), _) in came {
            let good = *own >= ql(mark) || keep && *rarity != Rarity::Common;
            prop_assert!(good || used, "{own:?} below {mark}");
        }
    }

    /// Reading what is saved up back gives it unchanged.
    #[test]
    fn a_pile_is_saved_as_it_is(
        qls in proptest::collection::vec(100u32..3_000, 0..8),
        units in proptest::collection::vec((100u32..3_000, 1u64..9), 0..8),
    ) {
        let mut sim = sim(1);
        let peg = item(&sim, "peg");
        below(&mut sim, "make_peg", 50);
        let mut pile = Pile::default();
        for (own, n) in &units {
            pile.put(Lot::of(*n, Ql(own * Ql::HUNDREDTH)));
        }
        let goods = Goods::new(&sim.content, (peg, Rarity::Common), Mult::ONE, pile.first(u64::MAX));
        pile.size = goods.bundle().unwrap_or(0);
        if !units.is_empty() {
            let id = action(&sim, "make_peg");
            let rule: &mut Rule = there(sim.world.autosell.get_mut(&id));
            rule.saved.insert(StackKey::common(peg), pile);
        }
        let rivet = item(&sim, "rivet");
        below(&mut sim, "make_rivet", 50);
        let id = action(&sim, "make_rivet");
        let mut pile = Pile::default();
        for own in &qls {
            pile.singles.add(&Instance::new(rivet, Ql(own * Ql::HUNDREDTH)), 1);
        }
        let lots = pile.first(u64::MAX);
        let goods = Goods::new(&sim.content, (rivet, Rarity::Common), Mult::ONE, lots);
        pile.size = goods.bundle().unwrap_or(0);
        if !qls.is_empty() {
            let rule: &mut Rule = there(sim.world.autosell.get_mut(&id));
            rule.saved.insert(StackKey::common(rivet), pile);
        }
        prop_assert_eq!(&reopened(&sim).world, &sim.world);
    }
}

#[test]
fn a_sale_is_said_to_any_sink_once() {
    let mut sim = sim(2);
    below(&mut sim, "make_blade", 100);
    start(&mut sim, "make_blade");
    let mut sink = VecSink::default();
    while sink.events.is_empty()
        || !sink
            .events
            .iter()
            .any(|e| matches!(e, Event::AutoSold { .. }))
    {
        done(sim.apply_to(&Command::Advance { steps: 300 }, &mut sink));
    }
    let plain = |e: &Event| matches!(e, Event::Sold { .. } | Event::Coins { .. });
    assert!(!sink.events.iter().any(plain));
}

/// Goods saved up under the old mark are not sold under a lower one: nine of quality 90
/// go back when the mark comes down to 44, and with no room they wait and never sell.
#[test]
fn what_is_over_a_lowered_mark_is_never_sold() {
    for (name, goods) in [("make_nail", "nail"), ("make_tile", "tile")] {
        for (room, off) in [(true, false), (false, false), (true, true), (false, true)] {
            let mut sim = sim(9);
            let of = item(&sim, goods);
            let single = !sim.content.items.get(of).stack;
            below(&mut sim, name, 100);
            let (key, nine) = pile(&sim, goods, 9, ql(90));
            let id = action(&sim, name);
            there(sim.world.autosell.get_mut(&id))
                .saved
                .insert(key, nine);
            if !room {
                sim.world.bank.slots = sim.world.bank.used(&sim.content);
            }
            if off {
                done(say(&mut sim, name, AutoSell::Below(None)));
            }
            below(&mut sim, name, 44);
            // Single things take no slot, so they always go back.
            let returned = room || single;
            assert_eq!(
                saved(&sim, name, of),
                if returned { 0 } else { 9 },
                "{name}"
            );
            let sim = reopened(&sim);
            let mut live = sim.clone();
            let mut gone = sim.clone();
            for sim in [&mut live, &mut gone] {
                start(sim, name);
            }
            let mut events = Vec::new();
            for _ in 0..12 {
                events.extend(pass(&mut live, 300));
            }
            let report = away(&mut gone, 3_600, 7_777);
            assert_eq!(live.world, gone.world, "{name}");
            assert_eq!(reopened(&live).world, live.world, "{name}");
            let all = sold(&events, of);
            assert!(all.0 > 100, "{name}: {all:?}");
            assert_eq!(report.sold[&of], all, "{name}");
            // The nine are all still his, wherever they are: none he makes is as good.
            let good = |at: Ql| at >= ql(89);
            let bank = &live.world.bank;
            let stacks = bank.stacks_of(of).map(|(_, s)| s.count_if(good));
            let singles = held(&live, of).into_iter();
            let singles = singles.filter(|((_, at), _)| good(*at)).map(|(_, n)| n);
            let rule = there(live.world.autosell.get(&id));
            let lots = rule.saved.values().flat_map(|pile| pile.first(u64::MAX));
            let lots = lots.filter(|lot| good(lot.ql())).map(|lot| lot.count);
            let nine = stacks.chain(singles).chain(lots).sum::<u64>();
            assert_eq!(nine, 9, "{name}, room {room}, off {off}");
            // Under a mark over them they go again, all that make a sale at once.
            if !returned {
                let mut sim = live.clone();
                below(&mut sim, name, 100);
                assert!(saved(&sim, name, of) < 10);
                assert_eq!(reopened(&sim).world, sim.world, "{name}");
            }
        }
    }
}
