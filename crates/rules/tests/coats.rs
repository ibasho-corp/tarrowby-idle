//! Coats (tickets 0630 and 0631): what a rare one sells for, that any number
//! sold bring the full price (ticket 0633), what the whole set of a kind gives,
//! and that a set made whole in the middle of a time is the same live, away and
//! in any slices.

use rules::away::AwayReport;
use rules::content::fixtures::with_ranch;
use rules::event::{Discard, Event};
use rules::ids::{AnimalId, SpeciesId};
use rules::mods::{self, Target};
use rules::ranch::{self, Animal, DEN, Pen, RanchCmd, RanchEvent, YIELD, beside, coats, herd};
use rules::units::{Coins, Mult, Pts};
use rules::{Command, Sim, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u32 = 216_000;

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn species(sim: &Sim, name: &str) -> SpeciesId {
    there(sim.content.species.find(name)).0
}

/// A sheep of the first pen, all its numbers 50.
fn sheep(sim: &Sim, female: bool, coat: u8) -> Animal {
    Animal {
        home: 0,
        female,
        coat,
        genes: [50; 3],
        ..Animal::beast(species(sim, "sheep"), 50)
    }
}

/// A world with two sheep of the rarest coat in a wide pen.
fn yard() -> Sim {
    let mut sim = Sim::new(with_ranch(), 11);
    sim.world.skills.fill(Pts::points(60));
    sim.world.coins = Coins(1_000_000);
    let pen = Pen {
        wide: true,
        ..Pen::default()
    };
    sim.world.ranch.pens = vec![pen; 2];
    for (n, female) in [(0, true), (1, false)] {
        let one = sheep(&sim, female, 3);
        sim.world.ranch.animals.insert(AnimalId(n), one);
    }
    sim.world.ranch.next = 2;
    sim
}

/// The herd book has these coats of `name`, a bit each.
fn book(sim: &mut Sim, name: &str, coats: u8) {
    let kind = species(sim, name);
    sim.world.ranch.book.entry(kind).or_default().coats = coats;
}

fn told(events: &[Event]) -> Vec<(SpeciesId, u8, bool)> {
    let coats = events.iter().filter_map(|e| match e {
        Event::Ranch(RanchEvent::Coat {
            species,
            coat,
            whole,
        }) => Some((*species, *coat, *whole)),
        _ => None,
    });
    coats.collect()
}

#[test]
fn a_rare_coat_sells_for_more_and_costs_the_same() {
    let sim = yard();
    let sale = |coat| ranch::sale(&sim.content, &sim.world, &sheep(&sim, true, coat)).0;
    // 10c x 20% x (50 + 150) / 100, to the nearest copper: 4, 4, 5.6, 8.
    assert_eq!([0, 1, 2, 3].map(sale), [4, 4, 6, 8]);
    let mut young = sheep(&sim, true, 3);
    young.grown = sim.world.now.0 + 1;
    assert_eq!(ranch::sale(&sim.content, &sim.world, &young).0, 4);
    // The price is asked before anyone knows the coat.
    let price = |sim: &Sim| ranch::price(&sim.content, &sim.world, species(sim, "sheep"), true);
    let before = price(&sim);
    let mut rich = sim.clone();
    book(&mut rich, "sheep", 15);
    assert_eq!(price(&rich), before);
}

#[test]
fn ranching_raises_the_price_of_a_well_bred_animal_alone() {
    let mut sim = yard();
    let skill = usize::from(sim.content.tuning.ranch.skill.0);
    let mut sale = |level, gene| {
        sim.world.skills[skill] = rules::Pts::points(level);
        let mut one = sheep(&sim, true, 0);
        one.genes = [gene; 3];
        ranch::sale(&sim.content, &sim.world, &one).0
    };
    // 10c x 20% x (50 + 150) / 100 is 4c, three times that at 100.
    assert_eq!([0, 60, 80, 100].map(|level| sale(level, 50)), [4, 4, 8, 12]);
    // The best numbers bought, 35, gain nothing: 10c x 20% x 155 / 100.
    assert_eq!([0, 60, 80, 100].map(|level| sale(level, 35)), [3; 4]);
}

#[test]
fn the_first_of_each_coat_is_told_of_once() {
    let mut sim = Sim::new(with_ranch(), 3);
    sim.world.coins = Coins(1_000_000_000);
    sim.world.ranch.pens = vec![Pen::default()];
    let hens = species(&sim, "hen");
    let mut seen = 0;
    for n in 0..200 {
        let buy = RanchCmd::Buy {
            pen: 0,
            species: hens,
            female: true,
        };
        let events = sim.apply(&Command::Ranch(buy));
        let events = events.unwrap_or_else(|e| panic!("{e:?}"));
        let animal = AnimalId(n);
        let coat = sim.world.ranch.animals[&animal].coat;
        let new = seen & (1 << coat) == 0;
        seen |= 1 << coat;
        let want = new.then_some((hens, coat, seen == 15));
        assert_eq!(told(&events), want.into_iter().collect::<Vec<_>>());
        let sold = sim.apply(&Command::Ranch(RanchCmd::Sell { animal }));
        assert!(sold.is_ok());
    }
    assert!(coats::whole(&sim.world, hens), "in 200 hens");
}

#[test]
fn a_whole_set_gives_more_for_good_and_a_part_of_one_nothing() {
    let mut sim = yard();
    sim.world.ranch.animals.retain(|_, a| a.female);
    // 5 sheep-days of milk would hide a hundredth in a floor: a rich ewe.
    there(sim.world.ranch.animals.get_mut(&AnimalId(0))).genes[YIELD] = 100;
    let most = |sim: &Sim, n| {
        let ewe = &sim.world.ranch.animals[&AnimalId(0)];
        herd::most(&sim.content, &sim.world, ewe, n)
    };
    let plain = [most(&sim, 0), most(&sim, 1)];
    assert_eq!(plain, [48, 192]);
    for part in [0b0001, 0b0111, 0b1110] {
        book(&mut sim, "sheep", part);
        assert_eq!([most(&sim, 0), most(&sim, 1)], plain);
    }
    book(&mut sim, "sheep", 15);
    // 48 x 1.03 and 192 x 1.03, floored: all that the kind gives.
    assert_eq!([most(&sim, 0), most(&sim, 1)], [49, 197]);
    // It is one of the lasting bonuses, and nothing else adds to it.
    let kind = species(&sim, "sheep");
    let own = |t: &Target| matches!(t, Target::Gives(s) if *s == kind);
    assert_eq!(mods::share(&sim.content, &sim.world, own), 300);
    assert_eq!(coats::gives(&sim.content, &sim.world, kind), Mult(10_300));
    // Another kind's set gives a ewe nothing.
    book(&mut sim, "sheep", 1);
    book(&mut sim, "hen", 15);
    assert_eq!([most(&sim, 0), most(&sim, 1)], plain);
}

#[test]
fn a_beasts_set_hits_harder_and_a_horses_helps_the_work() {
    let mut sim = yard();
    let dog = Animal::beast(species(&sim, "dog"), 50);
    assert_eq!(dog.home, DEN);
    let strike = |sim: &Sim| {
        let def = there(sim.content.species.get(dog.species).beast.as_ref());
        beside::strike_of(&sim.content, &sim.world, (&dog, def), beside::NO_GUARD)
    };
    let before = strike(&sim);
    book(&mut sim, "dog", 15);
    let after = strike(&sim);
    assert_eq!((after.hit, after.every), (before.hit, before.every));
    let want = u64::from(before.damage.1.0) * 103 / 100;
    assert!(u64::from(after.damage.1.0).abs_diff(want) <= 1);
    let faster =
        |sim: &Sim| mods::share(&sim.content, &sim.world, |t| matches!(t, Target::Speed(_)));
    assert_eq!(faster(&sim), 0);
    book(&mut sim, "horse", 15);
    assert_eq!(faster(&sim), -100, "one of the lasting bonuses");
}

/// `sim` after `steps`, in slices of `slice`.
fn live(mut sim: Sim, steps: u32, slice: u32) -> Sim {
    let mut left = steps;
    while left > 0 {
        let steps = left.min(slice);
        let done = sim.apply_to(&Command::Advance { steps }, &mut Discard);
        assert_eq!(done, Ok(()));
        left -= steps;
    }
    sim
}

#[test]
fn a_set_made_whole_in_a_time_away_is_the_same_as_live() {
    let mut sim = yard();
    // The rarest is the one missing, and both parents have it.
    book(&mut sim, "sheep", 0b0111);
    let pair = RanchCmd::Pair {
        mother: AnimalId(0),
        father: AnimalId(1),
    };
    assert!(sim.apply(&Command::Ranch(pair)).is_ok());
    let steps = 24 * HOUR;
    let whole = live(sim.clone(), steps, steps);
    let sheep = species(&sim, "sheep");
    assert!(coats::whole(&whole.world, sheep), "a lamb has its coat");
    for slice in [HOUR / 7, 5 * HOUR + 1] {
        assert_eq!(live(sim.clone(), steps, slice).hash(), whole.hash());
    }
    let mut away = sim.clone();
    let seconds = u64::from(steps) / 60;
    assert!(away.apply(&Command::Away { seconds }).is_ok());
    let mut report = None;
    while away.world.away.is_some() {
        let events = away.apply(&Command::CatchUp { steps: 7 * HOUR });
        let events = events.unwrap_or_else(|e| panic!("{e:?}"));
        report = events.into_iter().find_map(|e| match e {
            Event::AwayOver(report) => Some(report),
            _ => None,
        });
    }
    let report: AwayReport = *there(report);
    // What it credits is capped: as long live is the same world.
    let credited = u32::try_from(report.credited.0).unwrap_or(0);
    let same = live(sim, credited, credited);
    assert_eq!(away.world.ranch, same.world.ranch);
    let born = coats::whole(&away.world, sheep);
    assert_eq!(report.coats.get(&sheep).copied(), born.then_some(0b1000));
}

#[test]
fn an_old_save_with_all_four_coats_has_the_bonus_as_it_loads() {
    let mut sim = yard();
    book(&mut sim, "sheep", 15);
    let made = Made::new("test", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let back = save::from_text(sim.content.clone(), &text);
    let (back, ..) = back.unwrap_or_else(|e| panic!("{e:?}"));
    let gives = coats::gives(&back.content, &back.world, species(&back, "sheep"));
    assert_eq!(gives, Mult(10_300));
}

/// `yard` with ten plain ewes, 400 copper each.
fn flock() -> Sim {
    let mut sim = yard();
    sim.world.ranch.animals.clear();
    for n in 0..10 {
        let one = sheep(&sim, true, 0);
        sim.world.ranch.animals.insert(AnimalId(n), one);
    }
    sim
}

/// Sells animal `n` and says what it brought.
fn sell(sim: &mut Sim, n: u32) -> u64 {
    let before = sim.world.coins.0;
    let sold = sim.apply(&Command::Ranch(RanchCmd::Sell {
        animal: AnimalId(n),
    }));
    assert!(sold.is_ok(), "{sold:?}");
    sim.world.coins.0 - before
}

#[test]
fn each_one_sold_brings_the_full_price_however_many_were_sold() {
    let mut sim = flock();
    let paid: Vec<u64> = (0..10).map(|n| sell(&mut sim, n)).collect();
    assert_eq!(paid, [4; 10]);
}

/// A save from when sales lowered a price: what it noted of them is left out.
#[test]
fn a_save_that_notes_sales_still_loads() {
    let sim = flock();
    let made = Made::new("test", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    assert_eq!(text.matches("ranch:(").count(), 1, "{text}");
    let old = text.replace(
        "ranch:(",
        "ranch:(sold:{\"sheep\":(sold:3,at:77),\"gone\":(sold:1,at:5)},",
    );
    assert_ne!(old, text);
    let load = |text: &str| {
        let back = save::from_text(sim.content.clone(), text);
        back.unwrap_or_else(|e| panic!("{e:?}")).0
    };
    let mut back = load(&old);
    assert_eq!(back.hash(), load(&text).hash());
    assert_eq!(sell(&mut back, 0), 4);
}
