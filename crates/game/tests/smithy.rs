//! The smiths' trades with the game's own content (tickets 0321, 0323 and
//! 0324): their ladders, that nothing a player made is ever lost, what a set
//! of armour, a ring and a strongbox do, and that away equals live with all
//! of it on.

use std::collections::BTreeSet;
use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::combat::{CombatEvent, FightCmd};
use rules::content::kinds::action::{ActionDef, Input, Req};
use rules::event::Discard;
use rules::gear::{self, GearCmd};
use rules::state::{Activity, Rarity, Until};
use rules::{Command, Content, Event, Holding, InstanceId, ItemId, Pts, Ql, Sim, save};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};

/// The trades that came with the tickets, and where their ladder ends.
const TRADES: [(&str, u32); 5] = [
    ("smithing", 80),
    ("weaponsmithing", 90),
    ("armoursmithing", 90),
    ("jewelry_making", 90),
    ("locksmithing", 85),
];

/// The game's content, and whether it has the smiths' trades: they are in the
/// private files, and without these there is nothing here to test.
fn content() -> (Arc<Content>, bool) {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => {
            let there = content.items.find("lump_steel").is_some();
            (Arc::new(content), there)
        }
        Err(errors) => panic!("{errors:?}"),
    }
}

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

/// A world whose every skill is at `skill`, with room for anything.
fn at(content: &Arc<Content>, seed: u64, skill: u32) -> Sim {
    let mut sim = Sim::new(content.clone(), seed);
    for points in &mut sim.world.skills {
        *points = Pts::points(skill);
    }
    sim.world.bank.slots = 900;
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// Puts one `id` of quality `q` in the bank.
fn give(sim: &mut Sim, id: &str, q: u32) -> InstanceId {
    let thing = InstanceId(sim.world.next_instance);
    let (item, content) = (item(sim, id), sim.content.clone());
    sim.world.grant(&content, item, 1, ql(q));
    thing
}

fn wear(sim: &mut Sim, id: &str, q: u32) {
    let thing = give(sim, id, q);
    done(sim.apply(&Command::Gear(GearCmd::Wear(thing))));
}

/// The level of its own skill `def` opens at.
fn opens(def: &ActionDef) -> u32 {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, level) if *skill == def.skill => Some(level.0 / Pts::SCALE),
        _ => None,
    });
    own.max().unwrap_or(0)
}

#[test]
fn each_trade_opens_something_new_all_the_way_up() {
    let (content, there_is) = content();
    if !there_is {
        return;
    }
    for (trade, end) in TRADES {
        let (skill, _) = there(content.skills.find(trade));
        let of = content.actions.iter().filter(|(_, d)| d.skill == skill);
        let levels: BTreeSet<u32> = of.map(|(_, d)| opens(d)).collect();
        let mut last = 0;
        for &level in &levels {
            assert!(
                level <= last + 12,
                "{trade}: nothing from {last} to {level}"
            );
            last = level;
        }
        assert!(last >= end, "{trade} ends at {last}");
    }
}

/// A miss may cost half of a heap, never the one ring or lock that went in.
#[test]
fn no_miss_takes_the_only_one_of_anything() {
    let (content, _) = content();
    let trades: BTreeSet<_> = TRADES
        .iter()
        .filter_map(|(id, _)| content.skills.find(id))
        .map(|(skill, _)| skill)
        .collect();
    let mut taken = 0;
    for (_, def) in content.actions.iter() {
        if !trades.contains(&def.skill) {
            continue;
        }
        for input in &def.inputs {
            let (single, count) = match input {
                Input::Item { item, count, .. } => (!content.items.get(*item).stack, *count),
                Input::Tag { tag, count, .. } => {
                    let fits = &content.items_with_tag[tag];
                    (fits.iter().any(|&i| !content.items.get(i).stack), *count)
                }
            };
            let lost = def.fail_consumes.apply(u64::from(count));
            let safe = def.never_fails || lost == 0;
            assert!(safe || !single && count > 1, "{}", def.id);
            taken += u32::from(single);
        }
    }
    assert!(content.items.find("ring_copper").is_none() || taken >= 60);
}

/// A steel lump is worth more than what went in it, a sword more than its lumps.
#[test]
fn what_is_made_is_worth_more_than_what_it_takes() {
    let (content, _) = content();
    let value = |item: ItemId| content.items.get(item).value.0;
    for (trade, _) in TRADES {
        let (skill, _) = there(content.skills.find(trade));
        let ours = content.actions.iter().filter(|(_, d)| d.skill == skill);
        // Melting ore is the game's own, from before the trades.
        let ours = ours.filter(|(_, d)| !d.id.starts_with("smelt_"));
        for (_, def) in ours {
            let cost: u64 = def
                .inputs
                .iter()
                .map(|input| match input {
                    Input::Item { item, count, .. } => value(*item) * u64::from(*count),
                    Input::Tag { tag, count, .. } => {
                        let fits = content.items_with_tag[tag].iter();
                        let least = fits.map(|&i| value(i)).min().unwrap_or(0);
                        least * u64::from(*count)
                    }
                })
                .sum();
            let out = def.outputs.iter();
            let out = out.map(|o| value(o.item) * u64::from(o.count.0 + o.count.1) / 2);
            let out: u64 = out.sum();
            assert!(
                out > cost || def.outputs.is_empty(),
                "{}: {cost} to {out}",
                def.id
            );
        }
    }
}

#[test]
fn a_stone_set_in_a_ring_makes_the_work_it_is_for_faster() {
    let (content, there_is) = content();
    if !there_is {
        return;
    }
    let mut sim = at(&content, 3, 40);
    let (ring, _) = there(content.actions.find("set_topaz_ring_silver"));
    give(&mut sim, "ring_silver", 60);
    let stone = item(&sim, "cut_topaz");
    sim.world.grant(&content, stone, 1, ql(60));
    let (fell, _) = there(content.actions.find("fell_birch"));
    let (saw, _) = there(content.actions.find("saw_plank_birch"));
    let each = |sim: &Sim, action| there(sim.plan(action, None).ok()).steps;
    let before = (each(&sim, fell), each(&sim, saw));
    done(sim.apply(&Command::Start {
        action: ring,
        target: None,
        until: Until::Count(1),
    }));
    done(sim.apply(&Command::Advance { steps: 60 * 60 }));
    // It went on by itself: the finger was bare.
    let slot = there(content.slots.get("ring"));
    let worn = &sim.world.bank.instances[&sim.world.equipped[&slot]];
    assert_eq!(worn.item, item(&sim, "topaz_ring_silver"));
    assert!(each(&sim, fell) < before.0, "gathering is faster");
    assert_eq!(each(&sim, saw), before.1, "nothing else is");
}

#[test]
fn only_the_best_strongbox_counts_and_selling_it_drops_nothing() {
    let (content, there_is) = content();
    if !there_is {
        return;
    }
    let mut sim = at(&content, 3, 40);
    sim.world.bank.slots = 20;
    let room = |sim: &Sim| sim.world.bank.room(&sim.content);
    assert_eq!(room(&sim), 20);
    give(&mut sim, "cash_box", 30);
    assert_eq!(room(&sim), 23);
    let chest = give(&mut sim, "iron_chest", 10);
    assert_eq!(room(&sim), 29);
    while sim.world.bank.free(&content) > 0 {
        give(&mut sim, "dagger_iron", 20);
    }
    let held = sim.world.bank.instances.len();
    done(sim.apply(&Command::Bank(BankCmd::Sell {
        what: Holding::Instance(chest),
        count: 1,
    })));
    assert_eq!(room(&sim), 23);
    assert_eq!(sim.world.bank.instances.len(), held - 1);
}

/// The wounds a kill of `creature` costs in the first area, over two hours of
/// some seeds each: most of it is rests.
fn hurt(content: &Arc<Content>, creature: &str, skill: u32, gear: &[(&str, u32)]) -> u64 {
    const SEEDS: u64 = 12;
    let (foe, _) = there(content.creatures.find(creature));
    let (area, _) = there(content.areas.find("woodland_edge"));
    let (mut wounds, mut kills) = (0, 0);
    for seed in 0..SEEDS {
        let mut sim = at(content, seed, skill);
        for &(id, q) in gear {
            wear(&mut sim, id, q);
        }
        done(sim.apply(&Command::Fight(FightCmd::Engage {
            area,
            creature: Some(foe),
        })));
        let mut events = Vec::new();
        for _ in 0..12 {
            events.extend(done(sim.apply(&Command::Advance { steps: 10 * 3_600 })));
        }
        for event in &events {
            match event {
                Event::Combat(CombatEvent::Killed { .. }) => kills += 1,
                Event::Combat(CombatEvent::Struck {
                    hit: true, damage, ..
                }) => {
                    wounds += u64::from(damage.0);
                }
                _ => {}
            }
        }
    }
    wounds / kills.max(1)
}

#[test]
fn each_better_set_leaves_the_same_wolf_less_to_do() {
    let (content, there_is) = content();
    if !there_is {
        return;
    }
    let set = |weight: &str, pieces: &[&str], metal: &str, q| {
        let ids = pieces.iter().map(|p| format!("{weight}_{p}_{metal}"));
        ids.map(|id| (id, q)).collect::<Vec<_>>()
    };
    let banded = ["gloves", "boots", "cap", "sleeves", "leggings", "jacket"];
    let mail = ["mitts", "boots", "coif", "sleeves", "leggings", "shirt"];
    let plate = ["gauntlets", "boots", "helm", "arms", "legs", "breastplate"];
    let mut last = u64::MAX;
    for all in [
        Vec::new(),
        set("banded", &banded, "iron", 30),
        set("mail", &mail, "iron", 30),
        set("plate", &plate, "steel", 45),
    ] {
        let mut gear: Vec<(&str, u32)> = all.iter().map(|(id, q)| (id.as_str(), *q)).collect();
        gear.push(("longsword_iron", 30));
        let now = hurt(&content, "black_wolf", 30, &gear);
        assert!(now < last, "{gear:?}: {now}, before {last}");
        last = now;
    }
}

/// A fight and a night's forging in full dress: any split, one world, and a
/// save of it comes back whole.
#[test]
fn away_equals_live_in_full_dress() {
    let (content, there_is) = content();
    if !there_is {
        return;
    }
    let dressed = || {
        let mut sim = at(&content, 11, 45);
        for id in [
            "mail_mitts_steel",
            "mail_boots_steel",
            "mail_coif_iron",
            "mail_sleeves_iron",
            "mail_leggings_steel",
            "mail_shirt_iron",
            "greatsword_steel",
            "garnet_ring_silver",
            "amethyst_ring_brass",
            "topaz_necklace_silver",
        ] {
            wear(&mut sim, id, 55);
        }
        let lump = item(&sim, "lump_steel");
        sim.world.bank.put(lump, Rarity::Common, 5_000, ql(50));
        sim
    };
    let (links, _) = there(content.actions.find("make_mail_links_steel"));
    let (area, _) = there(content.areas.find("woodland_edge"));
    let work = Command::Start {
        action: links,
        target: None,
        until: Until::Forever,
    };
    let fight = Command::Fight(FightCmd::Engage {
        area,
        creature: None,
    });
    for start in [work, fight] {
        let (mut one, mut many) = (dressed(), dressed());
        done(one.apply(&start));
        done(many.apply(&start));
        done(one.apply_to(&Command::Advance { steps: 2 * 216_000 }, &mut Discard));
        for steps in [1, 59, 216_000 - 60, 7_777, 216_000 - 7_777] {
            done(many.apply_to(&Command::Advance { steps }, &mut Discard));
        }
        assert_eq!(one.hash(), many.hash());
        // Links are still made; the fight went as far as the wounds let it.
        let busy = matches!(one.world.activity, Activity::Working(_));
        assert!(busy || !one.world.records.kills.is_empty(), "{start:?}");
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let text = save::to_text(&one, &made, &save::SaveMeta::default());
        let (back, _, notes) = done(save::from_text(content.clone(), &text));
        assert_eq!(notes, save::LoadNotes::default());
        assert_eq!(back.world, one.world);
        assert_eq!(gear::fights_with(&content, &back.world).len(), 7);
    }
}
