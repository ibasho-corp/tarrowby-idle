//! The ranch (tickets 0355 and 0356): pens, stores, feed, the rounds,
//! breeding, taming, the beast beside the character and the harness.

use rules::combat::{self, CombatEvent, FightCmd};
use rules::content::fixtures::with_ranch;
use rules::event::{Discard, StopReason};
use rules::ranch::{self, DEN, FINENESS, RanchCmd, RanchEvent, VIGOR, YIELD, breed, herd};
use rules::state::{Activity, Lot, Stack, StackKey, Until};
use rules::units::{Coins, Mult, Pts, Ql};
use rules::{
    ActionId, AnimalId, AreaId, Command, Event, ItemId, Refusal, Sim, SpeciesId, records, save,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u32 = 216_000;
const NAMES: [&str; 4] = ["hen", "sheep", "horse", "dog"];

/// What must be there in a test.
trait Sure<T> {
    fn sure(self) -> T;
}

impl<T> Sure<T> for Option<T> {
    fn sure(self) -> T {
        self.unwrap_or_else(|| panic!("nothing there"))
    }
}

impl<T, E: std::fmt::Debug> Sure<T> for Result<T, E> {
    fn sure(self) -> T {
        self.unwrap_or_else(|why| panic!("{why:?}"))
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    sim.content.items.names.get(name).sure()
}

fn action(sim: &Sim, name: &str) -> ActionId {
    sim.content.actions.names.get(name).sure()
}

fn species(sim: &Sim, name: &str) -> SpeciesId {
    assert!(NAMES.contains(&name));
    sim.content.species.names.get(name).sure()
}

fn grant(sim: &mut Sim, name: &str, n: u32) {
    let (content, item) = (sim.content.clone(), item(sim, name));
    sim.world.grant(&content, item, n, Ql(200_000));
}

fn held(sim: &Sim, name: &str) -> u64 {
    sim.world.bank.count(StackKey::common(item(sim, name)))
}

fn run(sim: &mut Sim, cmd: RanchCmd) -> Result<Vec<Event>, Refusal> {
    sim.apply(&Command::Ranch(cmd))
}

fn pass(sim: &mut Sim, steps: u32) -> Vec<Event> {
    sim.apply(&Command::Advance { steps }).sure()
}

fn start(sim: &mut Sim, name: &str, until: Until) -> Vec<Event> {
    let action = action(sim, name);
    let target = None;
    let start = Command::Start {
        action,
        target,
        until,
    };
    sim.apply(&start).sure()
}

/// A world with three pens, nothing in them, and goods for the fourth.
fn yard() -> Sim {
    let mut sim = Sim::new(with_ranch(), 7);
    for (name, n) in [("plank_birch", 40), ("nails", 40), ("shaft", 40)] {
        grant(&mut sim, name, n);
    }
    sim.world.coins = Coins(1_000_000);
    for _ in 0..3 {
        run(&mut sim, RanchCmd::BuildPen).sure();
    }
    sim
}

/// Buys a `name` into `pen`; its numbers are 25 each and it has no trait.
fn buy(sim: &mut Sim, pen: u8, name: &str, female: bool) -> AnimalId {
    let species = species(sim, name);
    let id = AnimalId(sim.world.ranch.next);
    let buy = RanchCmd::Buy {
        pen,
        species,
        female,
    };
    run(sim, buy).sure();
    let animal = sim.world.ranch.animals.get_mut(&id).sure();
    animal.genes = [25; 3];
    animal.traits.clear();
    id
}

fn ready(sim: &Sim, id: AnimalId, n: usize) -> u64 {
    let animal = &sim.world.ranch.animals[&id];
    herd::ready(&sim.content, &sim.world, animal, n)
}

#[test]
fn a_pen_takes_its_goods_and_holds_one_kind() {
    let mut sim = yard();
    assert_eq!(held(&sim, "plank_birch"), 34);
    assert_eq!(held(&sim, "nails"), 31);
    let level = Refusal::Locked(rules::content::kinds::action::Req::Skill(
        sim.content.tuning.ranch.skill,
        Pts::points(9),
    ));
    assert_eq!(run(&mut sim, RanchCmd::BuildPen), Err(level));
    let before = sim.world.coins;
    buy(&mut sim, 0, "hen", true);
    assert_eq!(before.0 - sim.world.coins.0, 8);
    let (hen, sheep) = (species(&sim, "hen"), species(&sim, "sheep"));
    // A tenth more for each of the kind bought before, to the nearest copper.
    let price = |sim: &Sim, female| ranch::price(&sim.content, &sim.world, hen, female);
    assert_eq!(
        (price(&sim, true), price(&sim, false)),
        (Coins(9), Coins(7))
    );
    let other = RanchCmd::Buy {
        pen: 0,
        species: sheep,
        female: true,
    };
    let no_place = Err(Refusal::Rule(ranch::REFUSED_NO_PLACE));
    assert_eq!(run(&mut sim, other), no_place);
    for _ in 0..3 {
        buy(&mut sim, 0, "hen", true);
    }
    let more = RanchCmd::Buy {
        pen: 0,
        species: hen,
        female: true,
    };
    assert_eq!(run(&mut sim, more.clone()), no_place);
    run(&mut sim, RanchCmd::Widen { pen: 0 }).sure();
    run(&mut sim, more).sure();
    let wide = Err(Refusal::Rule(ranch::REFUSED_WIDE));
    assert_eq!(run(&mut sim, RanchCmd::Widen { pen: 0 }), wide);
    // The dog lives in the den and isn't sold.
    let dog = RanchCmd::Buy {
        pen: 1,
        species: species(&sim, "dog"),
        female: true,
    };
    let not_sold = Err(Refusal::Rule(ranch::REFUSED_NOT_SOLD));
    assert_eq!(run(&mut sim, dog), not_sold);
}

#[test]
fn stores_fill_with_time_by_yield_and_feed_up_to_a_day() {
    let mut sim = yard();
    let ewe = buy(&mut sim, 0, "sheep", true);
    let ram = buy(&mut sim, 0, "sheep", false);
    // Milk every 15 minutes, x0.8 at yield 25: 38.4 in 12 hours, unfed.
    pass(&mut sim, 12 * HOUR);
    assert_eq!(ready(&sim, ewe, 1), 38);
    assert_eq!((ready(&sim, ram, 0), ready(&sim, ram, 1)), (9, 0));
    // Fed it is half as much again: 57.6, and the cap is 24 hours unfed.
    let mut fed = yard();
    let ewe = buy(&mut fed, 0, "sheep", true);
    grant(&mut fed, "hay", 100);
    run(&mut fed, RanchCmd::Feed { pen: Some(0) }).sure();
    assert_eq!(held(&fed, "hay"), 76, "one appetite for 24 hours");
    pass(&mut fed, 12 * HOUR);
    assert_eq!(ready(&fed, ewe, 1), 57);
    assert_eq!(
        herd::fed_for(&fed.content, &fed.world, 0),
        Some(12 * 216_000)
    );
    pass(&mut fed, 100 * HOUR);
    assert_eq!(ready(&fed, ewe, 1), 76, "24 hours at x0.8");
    assert_eq!(herd::fed_for(&fed.content, &fed.world, 0), Some(0));
    let animal = &fed.world.ranch.animals[&ewe];
    assert_eq!(herd::most(&fed.content, &fed.world, animal, 1), 76);
}

#[test]
fn a_trough_that_runs_out_only_ends_the_bonus() {
    let mut sim = yard();
    let ewe = buy(&mut sim, 0, "sheep", true);
    grant(&mut sim, "hay", 3);
    run(&mut sim, RanchCmd::Feed { pen: None }).sure();
    assert_eq!(held(&sim, "hay"), 0);
    // 3 hours fed and 9 not: (3 x 1.5 + 9) x 4 x 0.8 = 43.2.
    pass(&mut sim, 12 * HOUR);
    assert_eq!(ready(&sim, ewe, 1), 43);
    let none = Err(Refusal::NoInputs(item(&sim, "hay")));
    assert_eq!(run(&mut sim, RanchCmd::Feed { pen: None }), none);
    // The plainest first; a full trough takes no more.
    grant(&mut sim, "good_hay", 50);
    grant(&mut sim, "hay", 6);
    run(&mut sim, RanchCmd::Feed { pen: None }).sure();
    assert_eq!((held(&sim, "hay"), held(&sim, "good_hay")), (0, 44));
    let fed = Err(Refusal::Rule(ranch::REFUSED_FED));
    assert_eq!(run(&mut sim, RanchCmd::Feed { pen: None }), fed);
}

#[test]
fn too_little_hay_is_shared_out_so_that_every_trough_lasts_alike() {
    let mut sim = yard();
    buy(&mut sim, 0, "sheep", true);
    buy(&mut sim, 1, "sheep", true);
    buy(&mut sim, 1, "sheep", false);
    grant(&mut sim, "hay", 18);
    let (takes, _) = ranch::to_fill(&sim.content, &sim.world, None);
    assert_eq!(takes.iter().map(|(_, n)| n).sum::<u64>(), 18);
    let short = ranch::feed_short(&sim.content, &sim.world, None);
    assert_eq!(short, 3 * 24 - 18, "three appetites for 24 hours");
    run(&mut sim, RanchCmd::Feed { pen: None }).sure();
    let lasts = [0, 1].map(|pen| herd::fed_for(&sim.content, &sim.world, pen));
    assert_eq!(lasts, [Some(6 * 216_000); 2]);
    assert_eq!(held(&sim, "hay"), 0);
}

#[test]
fn the_rounds_bring_in_all_there_is_and_go_back_to_the_work_before() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    let ewe = buy(&mut sim, 1, "sheep", true);
    pass(&mut sim, 20 * HOUR);
    let (eggs, wool, milk) = (
        ready(&sim, hen, 0),
        ready(&sim, ewe, 0),
        ready(&sim, ewe, 1),
    );
    assert!(eggs > 0 && wool > 0 && milk > 0);
    start(&mut sim, "fell_birch", Until::Forever);
    start(&mut sim, "do_rounds", Until::Due);
    let events = pass(&mut sim, 1_200);
    // The milk too, though milking by hand asks for more Ranching.
    let brought = ["egg", "wool"].map(|id| held(&sim, id));
    assert_eq!(brought, [eggs, wool]);
    assert!(held(&sim, "milk") >= milk);
    assert_eq!((ready(&sim, hen, 0), ready(&sim, ewe, 0)), (0, 0));
    let by_hand = sim.plan(action(&sim, "milk_ewe"), None).sure();
    assert_ne!(by_hand.missing, []);
    let working = sim.world.activity.action();
    assert_eq!(working, Some(action(&sim, "fell_birch")));
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    // The animal's fineness and condition cap the quality, not the skill.
    let quality = sim.world.bank.stack(StackKey::common(item(&sim, "egg")));
    assert!(quality.sure().ql() <= Ql(490_000));
    let again = Command::Start {
        action: action(&sim, "do_rounds"),
        target: None,
        until: Until::Due,
    };
    let nothing = Err(Refusal::Rule(rules::work::REFUSED_NOTHING_DUE));
    assert_eq!(sim.check(&again), nothing);
}

#[test]
fn the_rounds_fill_the_hold_of_a_full_bank_and_lose_nothing() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    pass(&mut sim, 20 * HOUR);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let eggs = ready(&sim, hen, 0);
    let rounds = Command::Start {
        action: action(&sim, "do_rounds"),
        target: None,
        until: Until::Due,
    };
    // The part of a unit that is left over stays in the store.
    let before = herd::stores(&sim.content, &sim.world, &sim.world.ranch.animals[&hen])[0];
    sim.apply(&rounds).sure();
    pass(&mut sim, 400);
    assert_eq!(held(&sim, "egg"), 0);
    let hold = &sim.world.bank.hold;
    assert_eq!((hold.len(), hold[0].1.count), (1, eggs));
    let after = herd::stores(&sim.content, &sim.world, &sim.world.ranch.animals[&hen])[0];
    // 45 minutes at x0.8, twice a step.
    let one = 2 * 45 * 60 * 60 * 10 / 8;
    assert!(after < one && before % one <= after, "{before} {after}");
}

/// The bank keeps fine wool apart and has room for no other: the ewe's is
/// plainer than the skill alone would make it, so it goes to the hold.
#[test]
fn what_an_animal_gives_with_no_room_at_its_quality_goes_to_the_hold() {
    let mut sim = yard();
    sim.world.skills.fill(Pts::points(100));
    let ewe = buy(&mut sim, 0, "sheep", false);
    let wool = item(&sim, "wool");
    sim.world.bank.splits.insert(wool, Ql(600_000));
    let content = sim.content.clone();
    sim.world.grant(&content, wool, 1, Ql(900_000));
    pass(&mut sim, 20 * HOUR);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let rounds = Command::Start {
        action: action(&sim, "do_rounds"),
        target: None,
        until: Until::Due,
    };
    assert_eq!(sim.check(&rounds), Ok(()));
    // With a hen's eggs due as well, those come in and the work before goes on.
    let hen = buy(&mut sim, 1, "hen", true);
    grant(&mut sim, "egg", 1);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    pass(&mut sim, 20 * HOUR);
    let (eggs, kept) = (ready(&sim, hen, 0), ready(&sim, ewe, 0));
    start(&mut sim, "groom", Until::Forever);
    sim.apply(&rounds).sure();
    pass(&mut sim, 1_200);
    assert_eq!(held(&sim, "egg"), 1 + eggs);
    let hold = &sim.world.bank.hold;
    assert_eq!((hold.len(), hold[0].0.item), (1, wool));
    assert!(ready(&sim, ewe, 0) < kept && hold[0].1.count >= kept);
    let working = sim.world.activity.action();
    assert_eq!(working, Some(action(&sim, "groom")));
}

#[test]
fn work_with_animals_needs_them_and_brings_their_store_too() {
    let mut sim = yard();
    let eggs = action(&sim, "gather_eggs");
    let start_eggs = Command::Start {
        action: eggs,
        target: None,
        until: Until::Count(1),
    };
    assert_eq!(sim.check(&start_eggs), Err(Refusal::NoAnimal(eggs)));
    let hen = buy(&mut sim, 0, "hen", true);
    pass(&mut sim, 10 * HOUR);
    let waits = ready(&sim, hen, 0);
    sim.apply(&start_eggs).sure();
    pass(&mut sim, 400);
    assert_eq!(held(&sim, "egg"), waits + 1);
    // Sold while it is being looked after: the work ends, and says so.
    start(&mut sim, "gather_eggs", Until::Forever);
    run(&mut sim, RanchCmd::Sell { animal: hen }).sure();
    let events = pass(&mut sim, 400);
    let stopped = |e: &Event| {
        matches!(
            e,
            Event::Stopped {
                why: StopReason::Rule(_)
            }
        )
    };
    assert!(events.iter().any(stopped), "{events:?}");
}

#[test]
fn condition_falls_to_forty_and_grooming_brings_back_the_worst() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    let is =
        |sim: &Sim, id| herd::condition(&sim.content, &sim.world, &sim.world.ranch.animals[&id]);
    assert_eq!(is(&sim, hen), 60);
    pass(&mut sim, 8 * HOUR);
    assert_eq!(is(&sim, hen), 55, "one in 96 minutes");
    pass(&mut sim, 60 * HOUR);
    assert_eq!(is(&sim, hen), 40);
    let young = buy(&mut sim, 0, "hen", true);
    start(&mut sim, "groom", Until::Count(2));
    pass(&mut sim, 2_000);
    assert!(is(&sim, hen) >= 63, "{}", is(&sim, hen));
    assert_eq!(is(&sim, young), 59);
}

/// Pairs two hens and says the pair.
fn paired(sim: &mut Sim) -> (AnimalId, AnimalId) {
    let mother = buy(sim, 0, "hen", true);
    let father = buy(sim, 0, "hen", false);
    let pair = RanchCmd::Pair { mother, father };
    run(sim, pair).sure();
    (mother, father)
}

fn born(events: &[Event]) -> Vec<AnimalId> {
    let born = events.iter().filter_map(|e| match e {
        Event::Ranch(RanchEvent::Born { animal }) => Some(*animal),
        _ => None,
    });
    born.collect()
}

#[test]
fn young_come_after_their_time_and_grow_up() {
    let mut sim = yard();
    let (mother, father) = paired(&mut sim);
    let no_pair = Err(Refusal::Rule(ranch::REFUSED_NO_PAIR));
    let pair = RanchCmd::Pair { mother, father };
    assert_eq!(run(&mut sim, pair), no_pair, "she carries already");
    // 10 hours less 7.5% at vigor 25; the father may be sold meanwhile.
    run(&mut sim, RanchCmd::Sell { animal: father }).sure();
    let due = 10 * HOUR * 37 / 40;
    assert_eq!(born(&pass(&mut sim, due - 1)), []);
    assert_eq!(records::times(&sim.world, records::BORN), 0, "none bought");
    let young = born(&pass(&mut sim, 1));
    let count = records::times(&sim.world, records::BORN);
    assert_eq!(usize::try_from(count).sure(), young.len());
    assert!((2..=3).contains(&young.len()));
    let limit = 35;
    for id in &young {
        let animal = &sim.world.ranch.animals[id];
        assert_eq!(animal.home, 0);
        assert!(!herd::is_grown(&sim.world, animal));
        assert!(animal.genes.iter().all(|g| (20..=limit).contains(g)));
    }
    pass(&mut sim, due - 1);
    let grown = |sim: &Sim| herd::is_grown(&sim.world, &sim.world.ranch.animals[&young[0]]);
    assert!(!grown(&sim));
    pass(&mut sim, 1);
    assert!(grown(&sim));
}

#[test]
fn a_birth_with_no_room_waits_for_it() {
    let mut sim = yard();
    let (_, father) = paired(&mut sim);
    let other = buy(&mut sim, 0, "hen", true);
    buy(&mut sim, 0, "hen", true);
    pass(&mut sim, 30 * HOUR);
    assert_eq!(sim.world.ranch.animals.len(), 4);
    let events = run(&mut sim, RanchCmd::Sell { animal: other }).sure();
    assert_eq!(born(&events).len(), 1, "one place, one young");
    let events = run(
        &mut sim,
        RanchCmd::Move {
            animal: father,
            pen: 1,
        },
    )
    .sure();
    // Now the hens have a second pen, with room for all of them.
    assert_ne!(born(&events), []);
    assert!(
        sim.world
            .ranch
            .animals
            .values()
            .all(|a| a.carrying.is_none())
    );
}

#[test]
fn no_young_passes_the_limit_and_the_preview_holds() {
    let mut sim = yard();
    sim.world.skills[usize::from(sim.content.tuning.ranch.skill.0)] = Pts::points(50);
    let (mother, father) = (
        buy(&mut sim, 0, "hen", true),
        buy(&mut sim, 0, "hen", false),
    );
    let ranch = &mut sim.world.ranch;
    ranch.animals.get_mut(&mother).sure().genes = [70, 30, 90];
    ranch.animals.get_mut(&father).sure().genes = [74, 50, 60];
    let animals = &sim.world.ranch.animals;
    let (m, f) = (&animals[&mother], &animals[&father]);
    let may = breed::may(&sim.content, &sim.world, m, f);
    assert_eq!(may.genes[YIELD], (67, 75));
    assert_eq!(may.genes[FINENESS], (35, 47));
    // The better parent's own stands over the limit.
    assert_eq!(may.genes[VIGOR], (70, 78));
    let whole: u32 = may.coats.iter().map(|c| c.0).sum();
    assert!((999_999_990..=1_000_000_000).contains(&whole));
    for seed in 0..60 {
        let mut one = sim.clone();
        one.world.seed = seed;
        one.world.ranch.rng = None;
        run(&mut one, RanchCmd::Pair { mother, father }).sure();
        for id in born(&pass(&mut one, 10 * HOUR)) {
            let genes = one.world.ranch.animals[&id].genes;
            for (gene, (lo, hi)) in genes.into_iter().zip(may.genes) {
                assert!((lo..=hi).contains(&gene), "{genes:?} {:?}", may.genes);
            }
        }
    }
}

#[test]
fn what_is_kept_carrying_or_at_work_is_not_sold() {
    let mut sim = yard();
    let (mother, father) = paired(&mut sim);
    let horse = buy(&mut sim, 1, "horse", true);
    let stays = Err(Refusal::Rule(ranch::REFUSED_STAYS));
    assert_eq!(run(&mut sim, RanchCmd::Sell { animal: mother }), stays);
    let keep = |on| RanchCmd::Keep { animal: father, on };
    run(&mut sim, keep(true)).sure();
    assert_eq!(run(&mut sim, RanchCmd::Sell { animal: father }), stays);
    run(&mut sim, keep(false)).sure();
    let animal = Some(horse);
    run(&mut sim, RanchCmd::Harness { animal }).sure();
    assert_eq!(run(&mut sim, RanchCmd::Sell { animal: horse }), stays);
    // 6c x 20% x (50 + 75)/100, grown: 1.5c, to the nearest copper.
    let before = sim.world.coins;
    run(&mut sim, RanchCmd::Sell { animal: father }).sure();
    assert_eq!(sim.world.coins.0 - before.0, 2);
    let not = Err(Refusal::Rule(ranch::REFUSED_NOT_THAT_ONE));
    let animal = Some(mother);
    assert_eq!(run(&mut sim, RanchCmd::Harness { animal }), not);
    assert_eq!(run(&mut sim, RanchCmd::Beside { animal }), not);
}

#[test]
fn a_horse_in_harness_makes_the_woods_faster() {
    let mut sim = yard();
    let horse = buy(&mut sim, 0, "horse", true);
    sim.world.ranch.animals.get_mut(&horse).sure().genes[VIGOR] = 50;
    let fell = action(&sim, "fell_birch");
    let before = sim.plan(fell, None).sure().steps;
    let animal = Some(horse);
    run(&mut sim, RanchCmd::Harness { animal }).sure();
    // 2% and 6 hundredths of one for each point of vigor: 5% faster.
    let after = sim.plan(fell, None).sure().steps;
    assert_eq!(after, before * 100 / 105);
    let saw = action(&sim, "saw_plank_birch");
    let sawing = sim.plan(saw, None).sure().steps;
    run(&mut sim, RanchCmd::Harness { animal: None }).sure();
    assert_eq!(sim.plan(saw, None).sure().steps, sawing);
}

#[test]
fn trust_brings_a_beast_home_once_there_is_room() {
    let mut sim = yard();
    start(&mut sim, "tame_dog", Until::Forever);
    let events = pass(&mut sim, 3 * 360);
    let joined = |e: &Event| matches!(e, Event::Ranch(RanchEvent::Joined { .. }));
    assert_eq!(events.iter().filter(|e| joined(e)).count(), 1);
    let (id, dog) = sim.world.ranch.animals.iter().next().sure();
    assert_eq!((dog.home, *id), (DEN, AnimalId(0)));
    assert!((10..=40).contains(&dog.genes[VIGOR]));
    // The den is full: the work goes on and the next one waits.
    let events = pass(&mut sim, 30 * 360);
    assert!(!events.iter().any(joined));
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    let dogs = species(&sim, "dog");
    assert_eq!(breed::trust(&sim.content, &sim.world, dogs), (3, 3));
    let events = run(
        &mut sim,
        RanchCmd::Sell {
            animal: AnimalId(0),
        },
    )
    .sure();
    assert!(events.iter().any(joined), "let go for nothing: {events:?}");
    assert!(!events.iter().any(|e| matches!(e, Event::Coins { .. })));
    // Wild stock comes to a pen, an empty one if it must.
    start(&mut sim, "catch_horse", Until::Forever);
    pass(&mut sim, 2 * 360);
    let horse = species(&sim, "horse");
    assert_eq!(ranch::holds(&sim.world, 0), Some(horse));
    assert_eq!(records::times(&sim.world, records::BORN), 0, "none tamed");
}

/// A world fighting with a dog beside, `with` it or not.
fn hunting(with: bool) -> Sim {
    let mut sim = yard();
    start(&mut sim, "tame_dog", Until::Forever);
    pass(&mut sim, 3 * 360);
    let animal = with.then_some(AnimalId(0));
    run(&mut sim, RanchCmd::Beside { animal }).sure();
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    });
    sim.apply(&engage).sure();
    sim
}

#[test]
fn a_beast_strikes_while_a_foe_stands_and_its_kills_count_once() {
    let (mut alone, mut both) = (hunting(false), hunting(true));
    let taming = both.content.tuning.ranch.skill;
    let before = both.world.skill(taming);
    assert_eq!(combat::foe(&both.world).sure().wounds, Ql::ZERO.into());
    let mut strikes = 0;
    let mut kills = 0;
    for _ in 0..600 {
        let events = pass(&mut both, 60);
        for e in &events {
            match e {
                Event::Ranch(RanchEvent::Struck { hit, damage }) => {
                    assert_eq!(*hit, *damage > Ql::ZERO);
                    strikes += 1;
                }
                Event::Combat(CombatEvent::Killed { .. }) => kills += 1,
                _ => {}
            }
        }
    }
    pass(&mut alone, 600 * 60);
    assert_eq!(both.world.stats.kills, kills);
    assert!(kills > alone.world.stats.kills, "{kills}");
    assert!(strikes > 100);
    assert!(both.world.skill(taming) > before);
    let dog = &both.world.ranch.animals[&AnimalId(0)];
    assert!(ranch::beside::bond(&both.content, dog) >= Pts::points(90));
    let stays = Err(Refusal::Rule(ranch::REFUSED_STAYS));
    let sell = RanchCmd::Sell {
        animal: AnimalId(0),
    };
    assert_eq!(run(&mut both, sell), stays);
}

#[test]
fn the_book_keeps_what_was_owned() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    let hens = species(&sim, "hen");
    let line = sim.world.ranch.book[&hens];
    assert_eq!(line.coats.count_ones(), 1);
    assert!(line.best.iter().all(|&b| (15..=35).contains(&b)));
    run(&mut sim, RanchCmd::Sell { animal: hen }).sure();
    assert_eq!(sim.world.ranch.book[&hens], line);
}

#[test]
fn a_ranch_saves_and_loads_as_it_was() {
    let mut sim = hunting(true);
    paired_in(&mut sim);
    grant(&mut sim, "hay", 9);
    run(&mut sim, RanchCmd::Feed { pen: None }).sure();
    pass(&mut sim, 1_000);
    let made = Made::new("test", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, ..) = save::from_text(sim.content.clone(), &text).sure();
    assert_eq!(back.hash(), sim.hash());
    let (mut a, mut b, mut away) = (sim, back.clone(), back);
    a.apply_to(&Command::Advance { steps: 40 * HOUR }, &mut Discard)
        .sure();
    b.apply_to(&Command::Advance { steps: 40 * HOUR }, &mut Discard)
        .sure();
    assert_eq!(a.hash(), b.hash());
    // The young born meanwhile are counted, the same while the player is away, a night
    // at a time.
    for _ in 0..4 {
        let seconds = 10 * 3_600;
        away.apply_to(&Command::Away { seconds }, &mut Discard)
            .sure();
        while away.world.away.is_some() {
            away.apply_to(&Command::CatchUp { steps: HOUR + 1 }, &mut Discard)
                .sure();
        }
    }
    assert!(records::times(&a.world, records::BORN) > 0);
    assert_eq!(away.world.records, a.world.records);
    assert_eq!(away.hash(), a.hash());
}

/// Two sheep on their way to a third, in the second pen.
fn paired_in(sim: &mut Sim) {
    let mother = buy(sim, 1, "sheep", true);
    let father = buy(sim, 1, "sheep", false);
    run(sim, RanchCmd::Pair { mother, father }).sure();
}

#[test]
fn an_animal_of_a_kind_this_content_lacks_is_kept_aside() {
    use rules::save::dto::{Loader, SavePart};
    let mut sim = yard();
    buy(&mut sim, 0, "hen", true);
    let mut dto = sim.world.to_dto(&sim.content);
    dto.ranch.animals[0].species = "unicorn".to_owned();
    let mut load = Loader::new(&sim.content);
    let world = rules::World::from_dto(dto.clone(), &mut load);
    assert!(world.ranch.animals.is_empty());
    assert_eq!(world.ranch.next, 1, "its number is never handed out again");
    let orphans = std::mem::take(&mut load.orphans);
    assert!(orphans.contains_key("animal:0"), "{orphans:?}");
    let mut later = world.to_dto(&sim.content);
    assert!(later.adopt(orphans).is_empty());
    assert_eq!(later.ranch.animals, dto.ranch.animals);
}

#[test]
fn a_world_without_a_ranch_is_as_it_was() {
    let sim = Sim::new(with_ranch(), 7);
    let text = ron::to_string(&sim.world.ranch).sure();
    assert_eq!(text, "()");
    assert_eq!(Mult::ONE, Mult(10_000));
}

#[test]
fn the_rounds_of_the_fullest_yard_end() {
    let mut sim = yard();
    sim.world.skills.fill(Pts::points(100));
    grant(&mut sim, "plank_birch", 400);
    grant(&mut sim, "nails", 400);
    grant(&mut sim, "shaft", 400);
    grant(&mut sim, "good_hay", 900);
    sim.world.coins = Coins(1_000_000_000);
    run(&mut sim, RanchCmd::BuildPen).sure();
    for pen in 0..4 {
        run(&mut sim, RanchCmd::Widen { pen }).sure();
        for _ in 0..6 {
            let ewe = buy(&mut sim, pen, "sheep", true);
            sim.world.ranch.animals.get_mut(&ewe).sure().genes = [100; 3];
        }
    }
    run(&mut sim, RanchCmd::Feed { pen: None }).sure();
    pass(&mut sim, 12 * HOUR);
    start(&mut sim, "cut_hay", Until::Forever);
    start(&mut sim, "do_rounds", Until::Due);
    // 48 stores, some of which fill again meanwhile.
    pass(&mut sim, 80 * 360);
    let working = sim.world.activity.action();
    assert_eq!(working, Some(action(&sim, "cut_hay")));
}

/// Names for females and males: every animal that is bought or born has one that
/// fits it, and one from an older save gets one, the same each time.
#[test]
fn every_animal_has_a_name_that_fits_it() {
    let mut content = (*with_ranch()).clone();
    content.tuning.ranch.names = 12;
    content.tuning.ranch.names_of = (vec![0, 1, 2, 3], vec![4, 5, 6]);
    let content = std::sync::Arc::new(content);
    let fits = |sim: &Sim| {
        let t = &sim.content.tuning.ranch;
        let mut all = sim.world.ranch.animals.values();
        all.all(|a| t.name_fits(a.name, a.female))
    };
    let mut sim = yard();
    sim.content = content.clone();
    for (n, female) in [(0, true), (0, false), (1, false), (1, true)] {
        let kind = if n == 0 { "hen" } else { "sheep" };
        for _ in 0..2 {
            buy(&mut sim, n, kind, female);
        }
    }
    let names: std::collections::BTreeSet<u8> =
        sim.world.ranch.animals.values().map(|a| a.name).collect();
    assert_eq!(names.len(), 8, "each its own");
    assert!(fits(&sim));
    // Born ones too.
    let of = |sim: &Sim, female: bool| {
        let mut all = sim.world.ranch.animals.iter();
        *all.find(|(_, a)| a.female == female && a.home == 0)
            .sure()
            .0
    };
    let (mother, father) = (of(&sim, true), of(&sim, false));
    let rooster = father;
    run(
        &mut sim,
        RanchCmd::Sell {
            animal: AnimalId(rooster.0 + 1),
        },
    )
    .sure();
    run(&mut sim, RanchCmd::Pair { mother, father }).sure();
    pass(&mut sim, 12 * HOUR);
    assert!(sim.world.ranch.animals.len() > 7);
    assert!(fits(&sim));
    // A save from when one list served both.
    let kept = sim.world.ranch.animals[&mother].name;
    sim.world.ranch.animals.get_mut(&father).sure().name = 0;
    sim.world
        .ranch
        .animals
        .get_mut(&AnimalId(mother.0 + 1))
        .sure()
        .name = 200;
    assert!(!fits(&sim));
    let made = Made::new("test", ContentHash(content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let load = |text: &str| save::from_text(content.clone(), text).sure().0;
    let (once, twice) = (load(&text), load(&text));
    assert!(fits(&once));
    assert_eq!(once.world.ranch.animals, twice.world.ranch.animals);
    assert_eq!(once.world.ranch.animals[&mother].name, kept, "it fitted");
    let text = save::to_text(&once, &made, &save::SaveMeta::default());
    assert_eq!(load(&text).world.ranch.animals, once.world.ranch.animals);
}

/// What the page says before a pair is made: how many places there are for
/// young of the kind, and how many are on their way to them.
#[test]
fn the_room_for_young_is_counted_with_those_on_their_way() {
    let mut sim = yard();
    let hen = species(&sim, "hen");
    assert_eq!(breed::room(&sim.content, &sim.world, hen), (0, 0));
    assert!(!breed::has_paired(&sim.content, &sim.world));
    let mother = buy(&mut sim, 0, "hen", true);
    let father = buy(&mut sim, 0, "hen", false);
    assert_eq!(breed::room(&sim.content, &sim.world, hen), (2, 0));
    assert!(!breed::has_paired(&sim.content, &sim.world));
    run(&mut sim, RanchCmd::Pair { mother, father }).sure();
    let (free, coming) = breed::room(&sim.content, &sim.world, hen);
    assert!(free == 2 && (2..=4).contains(&coming), "{coming}");
    assert!(breed::has_paired(&sim.content, &sim.world));
    pass(&mut sim, 30 * HOUR);
    assert_eq!(breed::room(&sim.content, &sim.world, hen).0, 0);
    assert!(
        breed::has_paired(&sim.content, &sim.world),
        "grown, and more than bought"
    );
}

/// Fills the hold with ten kinds of `filler`.
fn hold_full(sim: &mut Sim, filler: ItemId) -> Vec<(StackKey, Stack)> {
    let kinds = usize::from(sim.content.tuning.start.hold_kinds);
    let kinds = (0..=u8::MAX).take(kinds).map(|tier| StackKey {
        tier,
        ..StackKey::common(filler)
    });
    let one = Lot::of(1, Ql(200_000));
    let one = Stack::of_lots(one, &[one], Ql(200_000));
    sim.world.bank.hold = kinds.map(|key| (key, one.clone())).collect();
    sim.world.bank.hold.clone()
}

#[test]
fn what_an_animal_gave_waits_while_the_hold_is_full_too() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    pass(&mut sim, 20 * HOUR);
    let eggs = ready(&sim, hen, 0);
    assert!(eggs > 0);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let wool = item(&sim, "wool");
    let hold = hold_full(&mut sim, wool);
    let begin = |name, until| Command::Start {
        action: action(&sim, name),
        target: None,
        until,
    };
    let rounds = begin("do_rounds", Until::Due);
    for work in [&rounds, &begin("gather_eggs", Until::Forever)] {
        assert_eq!(sim.check(work), Err(Refusal::BankFull));
    }
    // Filled while they go on, here and away: they end there.
    let mut played = sim.clone();
    played.world.bank.hold.pop();
    played.apply(&rounds).sure();
    played.world.bank.hold = hold.clone();
    let mut away = played.clone();
    let events = pass(&mut played, HOUR);
    let why = StopReason::BankFull;
    assert!(events.contains(&Event::Stopped { why }), "{events:?}");
    let seconds = HOUR / 60;
    away.apply(&Command::Away {
        seconds: seconds.into(),
    })
    .sure();
    away.apply(&Command::CatchUp { steps: HOUR }).sure();
    assert_eq!(away.hash(), played.hash());
    assert!(ready(&played, hen, 0) >= eggs);
    assert_eq!(played.world.bank.hold, hold);
    // With a kind less in the hold there is room.
    sim.world.bank.hold.pop();
    sim.apply(&rounds).sure();
    pass(&mut sim, 400);
    assert_eq!(sim.world.bank.hold.last().unwrap().1.count, eggs);
}

/// Work with no output of its own, only finds and an animal's store, says so too when
/// what the animal gave has no room.
#[test]
fn work_that_only_finds_says_that_an_animals_goods_have_no_room() {
    let mut sim = yard();
    let hen = buy(&mut sim, 0, "hen", true);
    grant(&mut sim, "hay", 1);
    pass(&mut sim, 20 * HOUR);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let wool = item(&sim, "wool");
    let hold = hold_full(&mut sim, wool);
    let seek = Command::Start {
        action: action(&sim, "seek_eggs"),
        target: None,
        until: Until::Forever,
    };
    assert_eq!(sim.check(&seek), Err(Refusal::BankFull));
    // The hold fills while it goes on: it ends, here and away.
    sim.world.bank.hold.pop();
    sim.apply(&seek).sure();
    sim.world.bank.hold = hold;
    let eggs = ready(&sim, hen, 0);
    let mut away = sim.clone();
    let events = pass(&mut sim, HOUR);
    let why = StopReason::BankFull;
    assert!(events.contains(&Event::Stopped { why }), "{events:?}");
    assert!(eggs > 0 && ready(&sim, hen, 0) >= eggs);
    let seconds = u64::from(HOUR / 60);
    away.apply(&Command::Away { seconds }).sure();
    away.apply(&Command::CatchUp { steps: HOUR }).sure();
    assert_eq!(away.hash(), sim.hash());
}
