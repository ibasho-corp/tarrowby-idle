//! Goblin camps against a fighter of each place's level, in the game's own
//! content (ticket 0332): each strength can be won, how long it takes, and what
//! the chests are worth beside the treasure caskets of that level.

use std::collections::BTreeSet;
use std::sync::Arc;

use fighter::{FIGHTERS, Fighter, armed, content};
use rules::caskets;
use rules::cheat::CheatCmd;
use rules::combat::{self, FightCmd};
use rules::content::kinds::action::ActionDef;
use rules::content::kinds::casket::CasketDef;
use rules::content::kinds::shop::Give;
use rules::event::{Discard, Event};
use rules::hunt::camps::{self, CampCmd, CampEvent};
use rules::state::Rarity;
use rules::{CasketId, Coins, Command, Content, Pts, Ql, Sim, VecSink, Worth, rarity};

mod fighter;

const MINUTE: u32 = 60 * 60;

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
    sink.events
}

/// `who` fighting in its place.
fn hunting(content: &Arc<Content>, who: &Fighter, seed: u64) -> Sim {
    let mut sim = armed(content, who, seed);
    let area = content.areas.names.get(who.1).unwrap_or_default();
    let creature = None;
    run(
        &mut sim,
        &Command::Fight(FightCmd::Engage { area, creature }),
    );
    sim
}

/// The minutes `who` takes for a camp of strength `grade`, or none if it gives
/// it up.
fn clears(content: &Arc<Content>, who: &Fighter, seed: u64, grade: u8) -> Option<u32> {
    let mut sim = hunting(content, who, seed);
    run(&mut sim, &Command::Cheat(CheatCmd::Camp(grade)));
    run(&mut sim, &Command::Camp(CampCmd::Clear));
    for minute in 1..=600 {
        let events = run(&mut sim, &Command::Advance { steps: MINUTE });
        for event in &events {
            match event {
                Event::Camp(CampEvent::Cleared { .. }) => return Some(minute),
                Event::Camp(CampEvent::GivenUp { .. }) => return None,
                _ => {}
            }
        }
    }
    panic!("neither cleared nor given up in ten hours");
}

/// What a kill of the chief of a camp of strength `grade` costs `who`, in percent
/// of the flee line.
fn chief(content: &Arc<Content>, who: &Fighter, grade: u8) -> u64 {
    let mut sim = hunting(content, who, 1);
    run(&mut sim, &Command::Cheat(CheatCmd::Camp(grade)));
    let camp = sim.world.hunt.camps.camp.clone();
    let camp = camp.unwrap_or_else(|| panic!("no camp"));
    let chief = camp.chief().unwrap_or_default();
    combat::cost(&sim, chief, Some(camp.grade)).unwrap_or(u64::MAX)
}

/// The levels past a place's first at which a fighter with the gear of that first
/// level goes into each strength by itself: the last before the next place is.
const PAST: [u32; 3] = [6, 10, 14];

/// Each strength is gone into some levels after its place opens, the weaker the
/// sooner, never on the place's first level, and what is gone into is cleared
/// nearly always, in five minutes to an hour and a half: also at the first level
/// at which it is, where the odds are worst, as a fighter that grows goes in then.
#[test]
fn a_fighter_clears_the_camps_it_goes_into() {
    const SEEDS: u32 = 12;
    let Some(content) = content() else {
        return;
    };
    // The first gear of each place.
    let mut places: Vec<Fighter> = Vec::new();
    for who in FIGHTERS {
        if places.last().is_none_or(|last| last.1 != who.1) {
            places.push(who);
        }
    }
    assert_eq!(places.len(), content.areas.iter().count());
    let (mut all_told, mut wrong) = (Vec::new(), Vec::new());
    for first in &places {
        assert!(chief(&content, first, 0) > camps::DARES, "{}", first.1);
        for (grade, past) in (0u8..).zip(PAST) {
            let grown = |by: u32| {
                let mut who = *first;
                who.0 += by;
                who
            };
            let dares = |by: &u32| chief(&content, &grown(*by), grade) <= camps::DARES;
            let soonest = (1..=past).find(dares).unwrap_or(past);
            for by in [soonest, past] {
                let who = grown(by);
                let cost = chief(&content, &who, grade);
                let of = |n: u32| clears(&content, &who, n.into(), grade);
                let all: Vec<u32> = (0..SEEDS).filter_map(of).collect();
                let won = u32::try_from(all.len()).unwrap_or(0);
                let took = all.iter().sum::<u32>() / won.max(1);
                let told = format!(
                    "{} at {}, strength {grade}: the chief costs {cost}%, won {won} of {SEEDS}, {took} minutes",
                    who.1, who.0
                );
                all_told.push(told.clone());
                if !(cost <= camps::DARES && won >= SEEDS - 2 && (5..=90).contains(&took)) {
                    wrong.push(told);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?} of {all_told:#?}");
}

/// The average worth of what is in `casket`, in hundredths of a copper: its money, and its goods
/// at what they are worth.
fn worth(content: &Arc<Content>, casket: CasketId) -> u64 {
    const TIMES: u64 = 200;
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.slots = 60_000;
    let had: Vec<_> = sim.world.bank.instances.keys().copied().collect();
    let coins = sim.world.coins.0;
    sim.world.veins.caskets.held.insert(casket, 400);
    let open = Command::Bank(rules::bank_cmd::BankCmd::Open(casket));
    for _ in 0..TIMES {
        // A map's trail is worth something else.
        sim.world.veins.caskets.trail = None;
        sim.apply_to(&open, &mut Discard)
            .unwrap_or_else(|e| panic!("{e:?}"));
    }
    let price = |item, rarity, ql: Ql, n| rarity::worth(content, item, rarity, ql, n).0;
    let stacks = sim.world.bank.stacks.iter();
    let stacks = stacks.map(|(key, s)| price(key.item, key.rarity, s.ql(), s.count));
    let things = sim.world.bank.instances.iter();
    let things = things.filter(|(id, _)| !had.contains(id));
    let things = things.map(|(_, i)| price(i.item, Rarity::Common, i.ql, 1));
    let paid = Worth::of(Coins(sim.world.coins.0 - coins)).0;
    (paid + stacks.sum::<u64>() + things.sum::<u64>()) / TIMES
}

/// A chest is worth, on average, 0.6 to 1.4 times the treasure casket digging of the place's
/// level turns up.
#[test]
fn a_chest_is_worth_about_a_casket_of_its_level() {
    let Some(content) = content() else {
        return;
    };
    let from = |c: &CasketDef| c.from.map(|(_, level)| level);
    for (_, area) in content.areas.iter() {
        let camp = area.camp.as_ref().unwrap_or_else(|| panic!("{}", area.id));
        let found = content.caskets.iter();
        let found = found.filter_map(|(id, c)| Some((from(c)?, id)));
        // Digging's best starts a little later than the crags open.
        let at = Pts(area.level().0 + Pts::points(5).0);
        let beside = found.filter(|&(level, _)| level <= at).max();
        let (_, casket) = beside.unwrap_or_else(|| panic!("no casket at {at:?}"));
        let casket = worth(&content, casket);
        // By how often each comes: a camp's strength and its chests.
        let grades = &content.tuning.hunt.camps.grades;
        let (mut sum, mut of) = (0, 0);
        for (&(_, weight, chests), chest) in grades.iter().zip(camp.chests) {
            assert!(camps::is_chest(&content, chest));
            let often = u64::from(weight) * u64::from(chests);
            sum += worth(&content, chest) * often;
            of += often;
        }
        let chest = sum / of;
        let told = format!("{}: a chest {chest}c, a casket {casket}c", area.id);
        assert!((55..=145).contains(&(chest * 100 / casket)), "{told}");
    }
    // Nothing that work turns up is a camp's.
    let mut works = content.actions.iter().map(|(_, def)| def);
    assert!(works.all(|def| {
        caskets::from_work(&content, def).is_none_or(|c| !camps::is_chest(&content, c))
    }));
}

/// What is found only in camps is never made or sold by a shop; a goblin's
/// weapon hits 5% harder than ours of its kind and metal, sells for as much and
/// can be upgraded.
#[test]
fn what_only_camps_give_comes_from_nowhere_else() {
    let Some(content) = content() else {
        return;
    };
    let tables = content.caskets.iter().filter_map(|(_, c)| c.only);
    let prizes = tables.flat_map(|(_, table)| &content.loot.get(table).entries);
    let prizes: BTreeSet<_> = prizes.map(|row| row.item).collect();
    assert!(prizes.len() >= 18, "{}", prizes.len());
    for &item in &prizes {
        let def = content.items.get(item);
        let made = |a: &ActionDef| a.outputs.iter().any(|o| o.item == item);
        assert!(!content.actions.iter().any(|(_, a)| made(a)), "{}", def.id);
        let sells = |give: &Give| matches!(give, Give::Item { item: sold, .. } if *sold == item);
        let mut shops = content.shops.iter();
        assert!(!shops.any(|(_, s)| s.offers.iter().any(|o| sells(&o.give))));
        let Some(weapon) = def.equip.as_ref().and_then(|e| e.weapon.as_ref()) else {
            continue;
        };
        assert!(rules::improve::action_for(&content, item).is_some());
        let ours = def.id.replace("goblin_cleaver", "broadaxe");
        let ours = ours.replace("goblin_", "");
        let ours = content.items.get(fighter::item(&content, &ours));
        assert_eq!(ours.value, def.value, "{}", def.id);
        let plain = ours.equip.as_ref().and_then(|e| e.weapon.as_ref());
        let plain = plain.unwrap_or_else(|| panic!("{} is no weapon", ours.id));
        assert_eq!((plain.skill, plain.kind), (weapon.skill, weapon.kind));
        assert_eq!(plain.swing, weapon.swing);
        let more = |a: Ql, b: Ql| u64::from(b.0) * 1_000 / u64::from(a.0);
        for (ours, its) in [
            (plain.damage.0, weapon.damage.0),
            (plain.damage.1, weapon.damage.1),
        ] {
            assert!((1_040..=1_060).contains(&more(ours, its)), "{}", def.id);
        }
    }
}
