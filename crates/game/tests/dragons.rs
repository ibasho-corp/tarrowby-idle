//! Great beasts against a fighter of their level, and what dragons leave made
//! into armor (tickets 0333 and 0334), with the game's own content.

use std::sync::Arc;

use rules::combat::{FightCmd, pace};
use rules::content::kinds::action::{ActionKind, Input, Req};
use rules::content::kinds::creature::DmgKind;
use rules::event::Discard;
use rules::gear::{self, GearCmd};
use rules::hunt::uniques::{self, Here};
use rules::state::Rarity;
use rules::{Command, Content, CreatureId, InstanceId, ItemId, Mult, Pts, Ql, Sim};
use shuyi::core::TurnRules;

/// A great beast, the level it turns up from and two armors, a sword and a
/// shield of a player who has just become strong enough for it.
type Hunt = (
    &'static str,
    u32,
    (&'static str, &'static str),
    [&'static str; 2],
);
const HUNTS: [Hunt; 11] = [
    (
        "grey_matriarch",
        26,
        ("mail", "iron"),
        ["longsword_iron", "heater_iron"],
    ),
    (
        "cinder_whelp",
        34,
        ("plate", "iron"),
        ["longsword_steel", "heater_iron"],
    ),
    (
        "saltmaw",
        40,
        ("plate", "iron"),
        ["longsword_steel", "heater_steel"],
    ),
    (
        "hollow_whelp",
        48,
        ("mail", "steel"),
        ["longsword_steel", "heater_steel"],
    ),
    (
        "mossback_chieftain",
        54,
        ("plate", "steel"),
        ["longsword_steel", "heater_steel"],
    ),
    (
        "cinder_dragon",
        58,
        ("plate", "steel"),
        ["longsword_folded_steel", "heater_steel"],
    ),
    (
        "rime_whelp",
        62,
        ("plate", "steel"),
        ["longsword_folded_steel", "heater_folded_steel"],
    ),
    (
        "stone_eye_elder",
        68,
        ("plate", "steel"),
        ["longsword_folded_steel", "heater_folded_steel"],
    ),
    (
        "hollow_dragon",
        72,
        ("plate", "folded_steel"),
        ["longsword_folded_steel", "heater_folded_steel"],
    ),
    (
        "sunder_king",
        84,
        ("plate", "folded_steel"),
        ["longsword_sky_steel", "heater_sky_steel"],
    ),
    (
        "rime_dragon",
        89,
        ("plate", "sky_steel"),
        ["longsword_sky_steel", "heater_sky_steel"],
    ),
];
/// The fighter of the tables is this much over the level a beast turns up from.
const GROWN: u32 = 4;
const HOUR: u32 = 60 * 3_600;

/// The game's content, or none on the public files alone, which have no beasts.
fn content() -> Option<Arc<Content>> {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|errors| panic!("{errors:?}"));
    let there = content.creatures.find("rime_dragon").is_some();
    there.then(|| Arc::new(content))
}

fn item(content: &Content, id: &str) -> ItemId {
    let found = content.items.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

fn creature(content: &Content, id: &str) -> CreatureId {
    let found = content.creatures.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// The pieces of a whole armor of `weight`: a metal's, or a dragon's.
fn pieces(weight: &str, metal: &str) -> Vec<String> {
    let pieces: &[&str] = match weight {
        "dragonhide" => &["gloves", "boots", "cap", "bracers", "leggings", "jacket"],
        "dragonscale" => &["gloves", "boots", "cap", "sleeves", "leggings", "jacket"],
        "mail" => &["mitts", "boots", "coif", "sleeves", "leggings", "shirt"],
        _ => &["gauntlets", "boots", "helm", "arms", "legs", "breastplate"],
    };
    let end = if metal.is_empty() { "" } else { "_" };
    let ids = pieces.iter().map(|p| format!("{weight}_{p}{end}{metal}"));
    ids.collect()
}

/// A fighter of `level` in armor of `ql`, fed with protein if `fed`.
fn fighter(
    content: &Arc<Content>,
    seed: u64,
    level: u32,
    (armor, hands): ((&str, &str), [&str; 2]),
    fed: bool,
) -> Sim {
    let mut sim = Sim::new(content.clone(), seed);
    sim.world.skills.fill(Pts::points(level));
    // What the characteristics have grown to by then, about.
    for points in &mut sim.world.chars {
        points.0 += Pts::points(level / 4).0;
    }
    sim.world.bank.slots = 900;
    let ql = Ql(level.clamp(15, 90) * Ql::SCALE);
    let things = pieces(armor.0, armor.1).into_iter();
    for id in things.chain(hands.map(str::to_owned)) {
        let thing = InstanceId(sim.world.next_instance);
        sim.world.grant(content, item(content, &id), 1, ql);
        let worn = sim.apply(&Command::Gear(GearCmd::Wear(thing)));
        assert!(worn.is_ok(), "{id}: {worn:?}");
    }
    if fed {
        // The most protein a cook half as good can make.
        let opens = |food: ItemId| {
            let mut makes = content.actions.iter().map(|(_, def)| def);
            let level_of =
                |req: &Req| matches!(req, Req::Skill(_, at) if *at > Pts::points(level / 2));
            makes.any(|def| {
                def.kind == ActionKind::Make
                    && def.outputs.iter().any(|o| o.item == food)
                    && !def.requires.iter().any(level_of)
            })
        };
        let foods = content
            .items
            .iter()
            .filter_map(|(id, def)| Some((def.food.as_ref()?.protein, id)));
        let best = foods.filter(|&(_, id)| opens(id)).max();
        let (_, food) = best.unwrap_or_else(|| panic!("no food"));
        sim.world.bank.put(food, Rarity::Common, 200, ql);
        sim.world.body.auto_eat.insert(food);
    }
    sim
}

/// The minutes `sim` takes to beat `beast`, none if it doesn't in 12 hours.
fn beats(mut sim: Sim, beast: CreatureId) -> Option<u32> {
    let area = uniques::home(&sim.content, beast).unwrap_or_else(|| panic!("no home"));
    sim.world.hunt.uniques.here = Some(Here {
        creature: beast,
        area,
        leaves_at: sim.world.now.plus(72 * u64::from(HOUR)),
    });
    let engage = FightCmd::Engage {
        area,
        creature: Some(beast),
    };
    let begun = sim.apply(&Command::Fight(engage));
    assert!(begun.is_ok(), "{begun:?}");
    for minute in 1..=12 * 60 {
        let passed = sim.apply_to(&Command::Advance { steps: 3_600 }, &mut Discard);
        assert_eq!(passed, Ok(()));
        if sim
            .world
            .hunt
            .beasts
            .get(&beast)
            .is_some_and(|b| b.beaten > 0)
        {
            return Some(minute);
        }
    }
    None
}

/// `of` each of `all`, at the same time.
fn each<T: Sync, R: Send>(all: &[T], of: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|scope| {
        let each: Vec<_> = all.iter().map(|one| scope.spawn(|| of(one))).collect();
        let each = each.into_iter().map(std::thread::ScopedJoinHandle::join);
        each.map(|one| one.unwrap_or_else(|_| panic!("one failed")))
            .collect()
    })
}

/// A fighter four levels over what a great beast turns up from, in good armor
/// and fed, beats it within an evening; unfed it takes longer.
#[test]
fn every_great_beast_falls_to_a_fighter_of_its_level() {
    let Some(content) = content() else {
        return;
    };
    let all = each(&HUNTS, |&(id, from, armor, hands)| {
        let beast = creature(&content, id);
        let median = |fed: bool| {
            let times = (0..7).map(|seed| {
                let sim = fighter(&content, seed, from + GROWN, (armor, hands), fed);
                beats(sim, beast).unwrap_or(u32::MAX)
            });
            let mut times: Vec<u32> = times.collect();
            times.sort_unstable();
            times[3]
        };
        let sim = fighter(&content, 0, from + GROWN, (armor, hands), false);
        let told = pace::to_beat(&sim, beast).map(|steps| steps / 3_600);
        (id, median(true), median(false), told)
    });
    for (id, fed, unfed, told) in &all {
        assert!((15..=120).contains(fed), "{id}: {fed} min fed, {unfed} not");
        assert!(unfed >= fed && *unfed <= 300, "{id}: {unfed} min");
        assert!(told.is_some(), "{id}");
    }
}

/// The time a great beast's page tells is about what it takes, with a bag full
/// of dressings, with a few and with none.
#[test]
fn the_time_told_counts_the_dressings_held() {
    const SEEDS: u32 = 10;
    let Some(content) = content() else {
        return;
    };
    let hunts: Vec<_> = HUNTS.iter().step_by(5).collect();
    let cases: Vec<_> = hunts
        .iter()
        .flat_map(|hunt| [0, 8, 200].map(|dressings| (*hunt, dressings)))
        .collect();
    let all = each(&cases, |&(&(id, from, armor, hands), dressings)| {
        let beast = creature(&content, id);
        let ready = |seed: u32| {
            let mut sim = fighter(&content, seed.into(), from + GROWN, (armor, hands), false);
            if dressings > 0 {
                let ql = Ql((from + GROWN).min(90) * Ql::SCALE);
                let dressing = item(&content, "yarrow_dressing");
                sim.world.bank.put(dressing, Rarity::Common, dressings, ql);
            }
            sim
        };
        let told = pace::to_beat(&ready(0), beast).unwrap_or(u64::MAX) / 3_600;
        let took = (0..SEEDS).map(|seed| beats(ready(seed), beast).unwrap_or(720));
        (id, dressings, told, took.sum::<u32>() / SEEDS)
    });
    for (id, dressings, told, took) in &all {
        let share = told * 100 / u64::from(*took);
        let said = format!("{id}, {dressings} dressings: {told} min told, {took} taken");
        assert!((60..=165).contains(&share), "{said}: {all:?}");
    }
}

/// The kills of an hour in the Sunderings at 90, over many hours.
fn kills(content: &Arc<Content>, armor: (&str, &str)) -> u64 {
    let hours: Vec<u64> = (0..40).collect();
    let kills = each(&hours, |&seed| {
        let hands = ["longsword_sky_steel", "heater_sky_steel"];
        let mut sim = fighter(content, seed, 90, (armor, hands), false);
        let king = creature(content, "sunder_king");
        let area = uniques::home(content, king).unwrap_or_else(|| panic!("no home"));
        let engage = FightCmd::Engage {
            area,
            creature: None,
        };
        assert!(sim.apply(&Command::Fight(engage)).is_ok());
        let passed = sim.apply_to(&Command::Advance { steps: HOUR }, &mut Discard);
        assert_eq!(passed, Ok(()));
        sim.world.stats.kills
    });
    kills.iter().sum()
}

#[test]
fn scale_is_better_than_the_best_plate_by_a_little() {
    let Some(content) = content() else {
        return;
    };
    let plate = kills(&content, ("plate", "sky_steel"));
    let hide = kills(&content, ("dragonhide", ""));
    let scale = kills(&content, ("dragonscale", ""));
    let told = format!("plate {plate}, hide {hide}, scale {scale}");
    assert!((110..=125).contains(&(scale * 100 / plate)), "{told}");
    // Hide, which can be had long before, is about as good as that plate: more
    // blows get through, and none of its swings are slower.
    assert!((85..=104).contains(&(hide * 100 / plate)), "{told}");
}

/// The dragons' goods: what a miss uses up of them is nothing, two young dragons
/// make a set of hide and three grown ones one of scale, and a set sells for less
/// than three beasts pay.
#[test]
fn hide_and_scale_are_never_lost_and_a_set_takes_what_its_dragons_leave() {
    let Some(content) = content() else {
        return;
    };
    for (goods, armor, set, least, most, dragons) in [
        ("dragon_hide", "dragonhide", 12, 5, 7, "whelp"),
        ("dragon_scale", "dragonscale", 24, 8, 12, "dragon"),
    ] {
        let material = item(&content, goods);
        let takes = |def: &rules::content::kinds::action::ActionDef| {
            let of = def.inputs.iter().map(|input| match *input {
                Input::Item { item, count, .. } if item == material => count,
                _ => 0,
            });
            of.sum::<u32>()
        };
        let makes = content.actions.iter().map(|(_, def)| def);
        let makes: Vec<_> = makes.filter(|def| takes(def) > 0).collect();
        assert_eq!(makes.len(), 6, "{goods}");
        assert_eq!(makes.iter().map(|def| takes(def)).sum::<u32>(), set);
        assert!(makes.iter().all(|def| def.fail_consumes == Mult::ZERO));
        let made = makes.iter().flat_map(|def| &def.outputs);
        let made: Vec<ItemId> = made.map(|o| o.item).collect();
        for id in pieces(armor, "") {
            assert!(made.contains(&item(&content, &id)), "{id}");
        }
        let sells = |item: ItemId| content.items.get(item).value.0;
        let worth: u64 = made.iter().map(|&i| sells(i)).sum();
        let raw = sells(material) * u64::from(set);
        assert!(raw < worth && worth < raw * 3 / 2, "{goods}: {raw} {worth}");
        let of = content.creatures.iter().map(|(_, def)| def);
        let of: Vec<_> = of.filter(|def| def.id.ends_with(dragons)).collect();
        assert_eq!(of.len(), 3);
        for dragon in of {
            let loot = content.loot.get(dragon.loot);
            let row = loot.always.iter().find(|row| row.item == material);
            let row = row.unwrap_or_else(|| panic!("{}", dragon.id));
            assert_eq!(row.count, (least, most), "{}", dragon.id);
        }
    }
}

/// What a whole set takes off a blow of each kind, at quality 50: the design's
/// table (`docs/design/combat.md`). At its best it stays under the most there is.
#[test]
fn a_dragons_set_takes_what_the_table_says() {
    let Some(content) = content() else {
        return;
    };
    let kinds = [
        DmgKind::Crush,
        DmgKind::Slash,
        DmgKind::Pierce,
        DmgKind::Bite,
        DmgKind::Burn,
        DmgKind::Cold,
        DmgKind::Venom,
    ];
    for (armor, table) in [
        ("dragonhide", [22, 22, 18, 26, 25, 21, 19]),
        ("dragonscale", [32, 43, 38, 44, 42, 32, 30]),
    ] {
        let mut sim = Sim::new(content.clone(), 1);
        sim.world.bank.slots = 900;
        for id in pieces(armor, "") {
            let thing = InstanceId(sim.world.next_instance);
            let ql = Ql(50 * Ql::SCALE);
            sim.world.grant(&content, item(&content, &id), 1, ql);
            assert!(
                sim.apply(&Command::Gear(GearCmd::Wear(thing))).is_ok(),
                "{id}"
            );
        }
        let sums = |sim: &Sim| kinds.map(|kind| gear::armour(&content, &sim.world, kind).0);
        assert_eq!(sums(&sim), table.map(|share| share * 100), "{armor}");
        for thing in sim.world.bank.instances.values_mut() {
            thing.ql = Ql(100 * Ql::SCALE);
        }
        let most = sums(&sim).into_iter().max();
        assert!(most.is_some_and(|most| most <= 6_000), "{most:?}");
        let slower = rules::mods::faster_swing(&content, &sim.world, 600);
        assert_eq!(slower, 600, "{armor} slows nothing");
    }
}
