//! Great beasts against a fighter of their level, and what dragons leave made
//! into armor (tickets 0333 and 0334), with the game's own content.

#![expect(clippy::print_stdout, reason = "`--nocapture` shows what a trap saves")]

use std::sync::Arc;

use rules::combat::threat::threat;
use rules::combat::{self, FightCmd, odds, pace};
use rules::content::kinds::action::{ActionKind, Input, Req};
use rules::content::kinds::creature::DmgKind;
use rules::event::Discard;
use rules::gear::{self, GearCmd};
use rules::hunt::uniques::{self, Here};
use rules::ids::AnimalId;
use rules::ranch::{Animal, RanchCmd};
use rules::state::{Activity, Rarity};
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

/// The minutes `sim` takes to beat `beast`, none if it loses or takes 12 hours.
fn beats(mut sim: Sim, beast: CreatureId) -> Option<u32> {
    let area = uniques::home(&sim.content, beast).unwrap_or_else(|| panic!("no home"));
    turns_up(&mut sim, beast);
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
        let on = match &sim.world.activity {
            Activity::Fighting(fight) => Some(fight),
            Activity::Dead { fight, .. } => fight.as_ref(),
            _ => None,
        };
        if on.is_none_or(|fight| fight.pick != Some(beast)) {
            return None;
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

/// A trap a round takes some off the time a great beast stands, each kind, and the
/// page tells about as much; none makes a fight of its level short.
#[test]
fn traps_help_against_a_great_beast_as_its_page_tells() {
    const SEEDS: u32 = 12;
    const KINDS: [&str; 4] = ["", "spike", "jaw", "net"];
    let Some(content) = content() else {
        return;
    };
    let hunts: Vec<_> = HUNTS.iter().step_by(3).collect();
    let cases: Vec<_> = hunts
        .iter()
        .flat_map(|hunt| KINDS.map(|kind| (*hunt, kind)))
        .collect();
    let all = each(&cases, |&(&(id, from, armor, hands), kind)| {
        let beast = creature(&content, id);
        let level = from + GROWN;
        let ready = |seed: u32| {
            let mut sim = fighter(&content, seed.into(), level, (armor, hands), false);
            if !kind.is_empty() {
                let metal = match level {
                    ..33 => "iron",
                    33..72 => "steel",
                    _ => "sky_steel",
                };
                let trap = item(&content, &format!("{kind}_trap_{metal}"));
                let ql = Ql(level.min(90) * Ql::SCALE);
                sim.world.bank.put(trap, Rarity::Common, 40, ql);
                let set = sim.apply(&Command::Fight(FightCmd::Trap(Some(trap))));
                assert!(set.is_ok(), "{set:?}");
            }
            sim
        };
        turns_up(&mut ready(0), beast);
        let told = pace::to_beat(&ready(0), beast).unwrap_or(u64::MAX) / 3_600;
        let odds = odds::odds(&ready(0), beast).unwrap_or(0);
        // The word a trap's setting goes by is without one.
        let bare = threat(
            &fighter(&content, 0, level, (armor, hands), false),
            beast,
            None,
        );
        assert_eq!(threat(&ready(0), beast, None), bare, "{id} {kind}");
        let took = (0..SEEDS).map(|seed| beats(ready(seed), beast).unwrap_or(720));
        (took.sum::<u32>() / SEEDS, told, odds)
    });
    let mut saved = [0; 4];
    for ((id, ..), all) in hunts.iter().zip(all.chunks(KINDS.len())) {
        for (n, (took, told, odds)) in all.iter().enumerate() {
            println!("{id} {:>5}: {took} min, {told} told, {odds}%", KINDS[n]);
            saved[n] += took * 100 / all[0].0.max(1);
            assert!(told <= &all[0].1 && odds >= &all[0].2, "{id}: {all:?}");
            assert!(*took >= 10, "{id}: {all:?}");
        }
    }
    let of = u32::try_from(hunts.len()).unwrap_or(1);
    let share = saved.map(|all| all / of);
    println!("a fight takes {share:?}% of what it did");
    assert!(
        share[1..].iter().all(|n| (50..100).contains(n)),
        "{share:?}"
    );
}

/// The great beast `beast` is where it turns up, for `sim`'s next three days.
fn turns_up(sim: &mut Sim, beast: CreatureId) {
    let area = uniques::home(&sim.content, beast).unwrap_or_else(|| panic!("no home"));
    sim.world.hunt.uniques.here = Some(Here {
        creature: beast,
        area,
        leaves_at: sim.world.now.plus(72 * u64::from(HOUR)),
    });
}

/// How a fighter is armed for [`GRADES`]: plain iron, or the things of its level.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Things {
    Iron,
    Own,
}

/// Poor, ordinary and good gear: what it is, and its quality in percent of the
/// fighter's level. Each has eaten.
const GRADES: [(Things, u32); 3] = [(Things::Iron, 40), (Things::Own, 70), (Things::Own, 110)];

/// A fighter of `level` in gear of a grade, with a meal in it.
fn in_grade(
    content: &Arc<Content>,
    seed: u64,
    level: u32,
    own: ((&str, &str), [&str; 2]),
    (things, percent): (Things, u32),
) -> Sim {
    let gear = match things {
        Things::Iron => (("mail", "iron"), ["longsword_iron", "heater_iron"]),
        Things::Own => own,
    };
    let mut sim = fighter(content, seed, level, gear, true);
    let ql = Ql((level * percent / 100).clamp(10, 90) * Ql::SCALE);
    for thing in sim.world.bank.instances.values_mut() {
        (thing.ql, thing.best) = (ql, ql);
    }
    // It eats as it goes for a first foe.
    let area = combat::first_area(content).unwrap_or_else(|| panic!("no place"));
    let begin = FightCmd::Engage {
        area,
        creature: None,
    };
    for command in [begin, FightCmd::Flee] {
        assert!(sim.apply(&Command::Fight(command)).is_ok());
    }
    sim
}

/// Gear decides (ticket 0621). At the level it turns up from, a grown dragon beats a
/// fighter in poor gear, is an even fight in ordinary gear and falls to good gear;
/// the other great beasts lean the same way, less. The odds told before the fight
/// are about what comes of it.
#[test]
fn gear_decides_a_fight_with_a_great_beast() {
    const SEEDS: u64 = 40;
    let Some(content) = content() else {
        return;
    };
    let all = each(&HUNTS, |&(id, from, armor, hands)| {
        let beast = creature(&content, id);
        GRADES.map(|grade| {
            let ready = |seed| {
                let mut sim = in_grade(&content, seed, from, (armor, hands), grade);
                turns_up(&mut sim, beast);
                sim
            };
            let told = odds::odds(&ready(0), beast).unwrap_or_else(|| panic!("no odds"));
            let wins = (0..SEEDS).filter(|&seed| beats(ready(seed), beast).is_some());
            let won = u64::try_from(wins.count()).unwrap_or(0) * 100 / SEEDS;
            (won, u64::from(told))
        })
    });
    for ((id, ..), [poor, ordinary, good]) in HUNTS.iter().zip(&all) {
        let said = format!("{id}: {poor:?} {ordinary:?} {good:?}, won and told");
        if id.ends_with("dragon") {
            assert!(poor.0 <= 5, "{said}");
            assert!((25..=75).contains(&ordinary.0), "{said}");
        } else {
            assert!(ordinary.0 >= 90, "{said}");
        }
        assert!(good.0 >= 95, "{said}");
        for (won, told) in [poor, ordinary, good] {
            assert!(won.abs_diff(*told) <= 25, "{said}");
        }
    }
    // Some of the others are lost in poor gear, and all are harder.
    let milder = HUNTS
        .iter()
        .zip(&all)
        .filter(|((id, ..), _)| !id.ends_with("dragon"));
    let poor: Vec<u64> = milder.map(|(_, grades)| grades[0].0).collect();
    let mean = poor.iter().sum::<u64>() / poor.len() as u64;
    assert!((20..=70).contains(&mean), "{poor:?}");
}

/// The wounds the player picks to step back at move nothing against a great beast: not
/// the chance told, nor the time, nor what comes of the fight (ticket 0757).
#[test]
fn the_wounds_chosen_to_step_back_at_move_no_great_beast() {
    let Some(content) = content() else {
        return;
    };
    let same = each(&HUNTS, |&(id, from, armor, hands)| {
        let beast = creature(&content, id);
        let all = [None, Some(50), Some(70), Some(90)].map(|line| {
            let ready = |seed| {
                let mut sim = in_grade(&content, seed, from, (armor, hands), GRADES[1]);
                turns_up(&mut sim, beast);
                if let Some(line) = line {
                    let chosen = sim.apply(&Command::Fight(FightCmd::StepBack(line)));
                    assert!(chosen.is_ok(), "{chosen:?}");
                }
                sim
            };
            let sim = ready(0);
            let told = (odds::odds(&sim, beast), pace::to_beat(&sim, beast));
            let word = combat::threat::threat(&sim, beast, None);
            let took: Vec<_> = (0..6).map(|seed| beats(ready(seed), beast)).collect();
            (told, word, took)
        });
        all.iter().all(|one| *one == all[0])
    });
    for ((id, ..), same) in HUNTS.iter().zip(same) {
        assert!(same, "{id}");
    }
}

/// A tamed beast beside the character is in the chance told and in what comes of it:
/// each kind of beast there is, against the grown dragons in ordinary gear.
#[test]
fn the_odds_count_the_beast_beside_the_character() {
    const SEEDS: u64 = 20;
    let Some(content) = content() else {
        return;
    };
    let kinds = content.species.iter();
    let kinds: Vec<_> = kinds.filter(|(_, def)| def.beast.is_some()).collect();
    assert!(kinds.len() > 3);
    let dragons = HUNTS.iter().filter(|(id, ..)| id.ends_with("dragon"));
    let cases: Vec<_> = dragons
        .flat_map(|hunt| kinds.iter().map(move |&(species, _)| (hunt, species)))
        .collect();
    let all = each(&cases, |&(&(id, from, armor, hands), species)| {
        let dragon = creature(&content, id);
        let ready = |seed, beside: bool| {
            let mut sim = in_grade(&content, seed, from, (armor, hands), GRADES[1]);
            turns_up(&mut sim, dragon);
            if beside {
                let beast = AnimalId(0);
                sim.world
                    .ranch
                    .animals
                    .insert(beast, Animal::beast(species, 50));
                let along = Command::Ranch(RanchCmd::Beside {
                    animal: Some(beast),
                });
                assert_eq!(sim.apply_to(&along, &mut Discard), Ok(()));
            }
            sim
        };
        let [alone, both] = [false, true].map(|beside| odds::odds(&ready(0, beside), dragon));
        let wins = (0..SEEDS).filter(|&seed| beats(ready(seed, true), dragon).is_some());
        let won = u64::try_from(wins.count()).unwrap_or(0) * 100 / SEEDS;
        (id, alone.unwrap_or(0), both.unwrap_or(0), won)
    });
    for (id, alone, both, won) in &all {
        assert!(both > alone, "{id}: {all:?}");
        assert!(won.abs_diff(u64::from(*both)) <= 25, "{id}: {all:?}");
    }
}

/// What would help is told, the most first, and does help; there is nothing to tell
/// once a fight is as good as won.
#[test]
fn what_would_help_is_told_and_helps() {
    let Some(content) = content() else {
        return;
    };
    let mut named = std::collections::BTreeSet::new();
    for (id, from, armor, hands) in HUNTS {
        let beast = creature(&content, id);
        let at = |level, grade, fed: bool| {
            let mut sim = in_grade(&content, 1, level, (armor, hands), grade);
            if !fed {
                sim.world.body.meal = None;
            }
            turns_up(&mut sim, beast);
            sim
        };
        let bare = at(from, GRADES[0], false);
        let fed = at(from, GRADES[0], true);
        let helps = odds::helps(&bare, beast);
        assert!(helps.contains(&odds::Help::Meal), "{id}: {helps:?}");
        assert!(odds::odds(&fed, beast) >= odds::odds(&bare, beast), "{id}");
        assert!(!odds::helps(&fed, beast).contains(&odds::Help::Meal));
        named.extend(helps);
        // Far past it there is nothing left to say.
        let past = at((from + 20).min(99), GRADES[2], true);
        assert_eq!(odds::helps(&past, beast), [], "{id}");
        assert!(odds::odds(&past, beast) >= Some(odds::SURE), "{id}");
    }
    assert_eq!(named.len(), odds::Help::ALL.len(), "{named:?}");
    // Next to a sword far below the fighter nothing helps more than a better one,
    // and who holds a weapon in both hands hears nothing of shields.
    let (id, from, armor, hands) = HUNTS[5];
    let beast = creature(&content, id);
    let mut sim = in_grade(&content, 1, from, (armor, hands), GRADES[1]);
    let sword = item(&content, hands[0]);
    for thing in sim.world.bank.instances.values_mut() {
        if thing.item == sword {
            (thing.ql, thing.best) = (Ql(Ql::SCALE), Ql(Ql::SCALE));
        }
    }
    let helps = odds::helps(&sim, beast);
    assert_eq!(helps.first(), Some(&odds::Help::Weapon), "{helps:?}");
    let mut two = content.items.iter().filter(|(_, def)| {
        let weapon = def.equip.as_ref().and_then(|e| e.weapon.as_ref());
        weapon.is_some_and(|w| w.two_handed)
    });
    let maul = two.next().unwrap_or_else(|| panic!("none for two hands")).0;
    let id = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, maul, 1, Ql(10 * Ql::SCALE));
    let worn = sim.apply(&Command::Gear(GearCmd::Wear(id)));
    assert!(worn.is_ok(), "{worn:?}");
    let helps = odds::helps(&sim, beast);
    assert!(!helps.contains(&odds::Help::Shield), "{helps:?}");
    assert_ne!(helps, []);
}

/// Better gear is worth having against everything there is to fight: each step up,
/// of the weapon, of the armor or of the shield alone, makes every creature of the
/// game cost a fighter of its level less, and all of them together much less.
#[test]
fn better_gear_helps_against_every_foe() {
    let Some(content) = content() else {
        return;
    };
    let of_level = |level: u32| {
        let mut hunts = HUNTS.iter().filter(|(_, from, ..)| *from <= level.max(26));
        let last = hunts.next_back().unwrap_or_else(|| panic!("no gear"));
        (last.2, last.3)
    };
    let mut seen = 0;
    for (creature, def) in content.creatures.iter() {
        for past in [0, 10] {
            let level = (def.match_for.0 / Pts::SCALE + past).clamp(5, 95);
            let at = |grade| in_grade(&content, 1, level, of_level(level), grade);
            let cost = |sim: &Sim| {
                let cost = combat::cost(sim, creature, None);
                cost.unwrap_or_else(|| panic!("no weapon"))
            };
            let [poor, ordinary, good] = GRADES.map(|grade| cost(&at(grade)));
            let said = format!("{} at {level}: {poor} {ordinary} {good}", def.id);
            // What costs nothing to begin with can't cost less.
            assert!(good <= ordinary && ordinary <= poor, "{said}");
            // Below that the first things are the best there are.
            if poor >= 10 && level >= HUNTS[0].1 {
                assert!(good * 100 <= poor * 80, "{said}");
                seen += 1;
            }
            // Each alone, from ordinary things on.
            for main in [true, false] {
                let mut sim = at(GRADES[1]);
                let sword = item(&content, of_level(level).1[0]);
                for thing in sim.world.bank.instances.values_mut() {
                    if (thing.item == sword) == main {
                        let better = Ql(thing.ql.0 + 20 * Ql::SCALE).min(Ql::MAX);
                        (thing.ql, thing.best) = (better, better);
                    }
                }
                let alone = cost(&sim);
                assert!(alone <= ordinary, "{said}, {main}: {alone}");
                if ordinary >= 20 {
                    assert!(alone < ordinary, "{said}, {main}: {alone}");
                }
            }
        }
    }
    assert!(seen > usize::from(content.creatures.len()), "{seen}");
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
    // Hide, whose set is whole before that plate's, is about as good as that plate: more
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
