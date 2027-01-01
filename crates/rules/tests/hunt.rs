//! What a fighter comes back for (tickets 0330 and 0331): corpses cut between
//! foes and all through a rest, foes given up, great beasts worn down over
//! several bouts, alphas, the ways to fight, and the same world
//! live and away with all of it running.

use rules::combat::{self, CombatEvent, FightCmd, FightMode, Foe, rest, swing};
use rules::content::fixtures::with_hunt;
use rules::hunt;
use rules::hunt::uniques::{BeastEvent, Here, Uniques};
use rules::ids::{ActionId, PrefixId};
use rules::settings::SettingCmd;
use rules::state::{Activity, Until};
use rules::units::Wounds;
use rules::{
    AreaId, Chance, Command, CreatureId, Event, ItemId, Mult, Pts, Ql, Refusal, Sim, Sink, Steps,
    StopReason,
};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const HOUR: u32 = 60 * 60 * 60;

#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All::default();
    let passed = sim.apply_to(&Command::Advance { steps }, &mut all);
    assert_eq!(passed, Ok(()));
    all.0
}

fn area(sim: &Sim, name: &str) -> AreaId {
    sim.content
        .areas
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn creature(sim: &Sim, name: &str) -> CreatureId {
    sim.content
        .creatures
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn item(sim: &Sim, name: &str) -> ItemId {
    sim.content
        .items
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    sim.content
        .actions
        .names
        .get(name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn held(sim: &Sim, name: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, name));
    stacks.map(|(_, s)| s.count).sum()
}

/// A world whose skills are all `level`.
fn at(level: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(with_hunt(), seed);
    sim.world.skills.fill(Pts::points(level));
    sim
}

fn engage(sim: &Sim, pick: Option<&str>) -> Command {
    Command::Fight(FightCmd::Engage {
        area: area(sim, "wood"),
        creature: pick.map(|c| creature(sim, c)),
    })
}

/// [`at`], fighting `pick` in the wood.
fn fighting(level: u32, seed: u64, pick: Option<&str>) -> Sim {
    let mut sim = at(level, seed);
    let command = engage(&sim, pick);
    if let Err(why) = sim.apply(&command) {
        panic!("refused: {why:?}");
    }
    sim
}

fn fight(sim: &Sim) -> &combat::Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("not fighting: {other:?}"),
    }
}

fn count(events: &[Event], of: impl Fn(&CombatEvent) -> bool) -> usize {
    let all = events.iter();
    all.filter(|e| matches!(e, Event::Combat(c) if of(c)))
        .count()
}

/// [`at`], with the wood's great beast in it.
fn beast_here(level: u32, seed: u64) -> Sim {
    let mut sim = at(level, seed);
    comes(&mut sim);
    sim
}

/// The wood's great beast turns up.
fn comes(sim: &mut Sim) {
    let here = Here {
        creature: creature(sim, "old_boar"),
        area: area(sim, "wood"),
        leaves_at: sim.world.now.plus(72 * 216_000),
    };
    sim.world.hunt.beasts.entry(here.creature).or_default().last = 1;
    let uniques = &mut sim.world.hunt.uniques;
    (uniques.shown, uniques.here) = (1, Some(here));
}

#[test]
fn corpses_are_cut_between_foes_and_none_is_lost() {
    let mut sim = fighting(20, 7, None);
    let events = advance(&mut sim, HOUR);
    let mut corpses = [0, 0];
    let mut cuts = [(0, 0), (0, 0)];
    for event in &events {
        for (at, name) in ["hare", "boar"].iter().enumerate() {
            let corpse = item(&sim, &format!("corpse_{name}"));
            let cut = action(&sim, &format!("cut_{name}"));
            match event {
                Event::Got { key, count, ql } if key.item == corpse => {
                    corpses[at] += count;
                    assert!(
                        *ql >= Ql(300_000) && *ql <= Ql(400_000),
                        "the area's: {ql:?}"
                    );
                }
                Event::Completed { action, success } if *action == cut => {
                    cuts[at].0 += u64::from(*success);
                    cuts[at].1 += u64::from(!*success);
                }
                _ => {}
            }
        }
    }
    assert!(corpses[0] > 20 && corpses[1] > 10, "{corpses:?}");
    // The hare's file has a price, which only a great beast's pays.
    assert!(!events.iter().any(|e| matches!(e, Event::Coins { .. })));
    assert!(cuts[1].1 > 0, "a boar is missed now and then: {cuts:?}");
    // Every corpse was cut or is still held: a miss keeps it.
    assert_eq!(corpses[0], cuts[0].0 + held(&sim, "corpse_hare"));
    assert_eq!(corpses[1], cuts[1].0 + held(&sim, "corpse_boar"));
    assert!(held(&sim, "venison") > 0 && held(&sim, "hide") > 0);
    let butchering = sim.content.skills.names.get("butchering").unwrap();
    assert!(sim.world.skill(butchering) > Pts::points(20));
}

#[test]
fn a_cut_lengthens_the_wait_only_past_the_next_foes_own() {
    let kill = |butcher: bool| {
        let mut sim = fighting(40, 7, Some("hare"));
        let on = Command::Setting(SettingCmd::Butcher(butcher));
        assert_eq!(sim.apply(&on), Ok(Vec::new()));
        while count(&advance(&mut sim, 1), |c| {
            matches!(c, CombatEvent::Killed { .. })
        }) == 0
        {}
        let steps = sim.plan(action(&sim, "cut_hare"), None).unwrap().steps;
        (
            fight(&sim).between.length(),
            steps,
            held(&sim, "corpse_hare"),
        )
    };
    let (wait, cut, corpses) = kill(true);
    // Three seconds until the next hare; a cut takes longer.
    assert!(cut > 180 && wait.abs_diff(cut) <= 1, "{wait} {cut}");
    assert_eq!(corpses, 0);
    // The player's say: it stays, and nothing waits for it.
    let (wait, _, corpses) = kill(false);
    assert_eq!((wait, corpses), (180, 1));
}

/// The corpses it missed, and a heap from before, go down as it fights on: none
/// piles up (ticket 0654).
#[test]
fn a_heap_of_corpses_goes_down_between_foes() {
    let mut sim = fighting(40, 7, Some("hare"));
    let content = sim.content.clone();
    let hare = item(&sim, "corpse_hare");
    sim.world.grant(&content, hare, 60, Ql(300_000));
    assert_eq!(rules::butchery::waiting(&sim), 60);
    let events = advance(&mut sim, HOUR);
    let missed = events
        .iter()
        .filter(|e| matches!(e, Event::Butchered { success: false, .. }));
    assert!(missed.count() > 0, "some are missed");
    let kills = sim.world.stats.kills;
    assert!(kills > 60, "{kills}");
    // The last kill's may have been missed twice.
    assert!(
        rules::butchery::waiting(&sim) <= 3,
        "{}",
        held(&sim, "corpse_hare")
    );
    // The fight counts them, a time away's too.
    let cut = fight(&sim).cut;
    assert_eq!(u64::from(cut) + held(&sim, "corpse_hare"), kills + 60);
}

/// The cut made is the likeliest of all that can be done, as when each is planned whole:
/// whatever corpses, knives, skill and room there are.
#[test]
fn the_best_cut_is_the_likeliest_of_all_plans() {
    let slow = |sim: &Sim| {
        let mut best: Option<(Chance, ActionId)> = None;
        for &cut in &sim.content.cuts {
            let plan = sim.plan(cut, None).unwrap();
            let can = plan.missing.is_empty() && plan.chance >= rules::butchery::LEAST;
            if can && best.is_none_or(|(chance, _)| plan.chance > chance) {
                best = Some((plan.chance, cut));
            }
        }
        best.map(|(_, cut)| cut)
    };
    let mut luck = shuyi_core::rng::SimRng::stream(5, "cuts");
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..300 {
        let mut below = |n: u32| luck.next_u32() % n;
        let mut sim = at([1, 8, 30, 90][below(4) as usize], seed);
        let content = sim.content.clone();
        for &cut in &content.cuts {
            for input in &content.actions.get(cut).inputs {
                if let rules::content::kinds::action::Input::Item { item, .. } = input
                    && below(3) > 0
                {
                    sim.world.grant(&content, *item, below(3), Ql(300_000));
                }
            }
            sim.world.familiarity.insert(cut, below(400));
        }
        for (item, def) in content.items.iter() {
            if (def.tool.is_some() || def.equip.is_some()) && below(4) == 0 {
                sim.world
                    .grant(&content, item, 1, Ql(below(90) * Ql::SCALE));
            }
        }
        if below(3) == 0 {
            sim.world.bank.slots = 0;
        }
        for stack in sim.world.bank.stacks.values_mut() {
            stack.locked = below(4) == 0;
        }
        let best = rules::butchery::best(&sim);
        assert_eq!(best, slow(&sim), "{seed}");
        seen.insert(best);
    }
    // None at all, and each of the cuts there are.
    let content = with_hunt();
    assert_eq!(seen.len(), content.cuts.len() + 1, "{seen:?}");
}

#[test]
fn a_hopeless_corpse_waits_for_a_better_hand() {
    let mut sim = at(2, 7);
    let boar = item(&sim, "corpse_boar");
    let content = sim.content.clone();
    sim.world.grant(&content, boar, 2, Ql(300_000));
    let cut = action(&sim, "cut_boar");
    let chance = sim.plan(cut, None).unwrap().chance;
    assert!(chance < rules::butchery::LEAST, "{chance:?}");
    assert_eq!(rules::butchery::best(&sim), None);
    let hare = item(&sim, "corpse_hare");
    sim.world.grant(&content, hare, 1, Ql(300_000));
    assert_eq!(rules::butchery::best(&sim), Some(action(&sim, "cut_hare")));
}

#[test]
fn a_cut_golden() {
    let mut sim = at(20, 7);
    let content = sim.content.clone();
    sim.world
        .grant(&content, item(&sim, "corpse_boar"), 1, Ql(300_000));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    // success(20 - 30) = 50% - 48% x 10 / 40
    assert_eq!(plan.chance, Chance(380_000_000));
    // The corpse's quality, or what the skill allows: 5 + 95 x 20%.
    assert_eq!(plan.target, Ql(240_000));
    sim.world.skills.fill(Pts::points(90));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    assert_eq!(plan.target, Ql(300_000));
    // A knife helps: tool_bonus(QL 50) 5 points, and 5 of quality.
    let knife = item(&sim, "flayer");
    sim.world.grant(&content, knife, 1, Ql(500_000));
    let plan = sim.plan(action(&sim, "cut_boar"), None).unwrap();
    assert_eq!(plan.target, Ql(350_000));
}

#[test]
fn butchering_with_no_end_goes_through_every_kind() {
    let mut sim = at(90, 3);
    let content = sim.content.clone();
    for (name, n) in [("corpse_hare", 6), ("corpse_boar", 5)] {
        sim.world.grant(&content, item(&sim, name), n, Ql(300_000));
    }
    let best = rules::butchery::best(&sim).unwrap();
    let start = |until| Command::Start {
        action: best,
        target: None,
        until,
    };
    // So many of one kind stay with it.
    let mut one = sim.clone();
    one.apply(&start(Until::Count(50))).unwrap();
    advance(&mut one, HOUR);
    assert_eq!(
        (held(&one, "corpse_boar"), held(&one, "corpse_hare")),
        (0, 6)
    );
    sim.apply(&start(Until::Forever)).unwrap();
    let events = advance(&mut sim, HOUR);
    assert_eq!(held(&sim, "corpse_hare") + held(&sim, "corpse_boar"), 0);
    assert_eq!(sim.world.activity, Activity::Idle);
    let stops = events.iter().filter(|e| matches!(e, Event::Stopped { .. }));
    assert_eq!(stops.count(), 1);
}

#[test]
fn corpses_take_no_slot_and_a_full_bank_never_ends_a_fight() {
    let mut sim = fighting(20, 5, Some("hare"));
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let events = advance(&mut sim, 2 * HOUR);
    assert!(sim.world.stats.kills > 50);
    let left = |events: &[Event]| -> u64 {
        let counts = events.iter().map(|e| match e {
            Event::Held { count, .. } => *count,
            _ => 0,
        });
        counts.sum()
    };
    assert_eq!(left(&events), 0);
    // Venison is no pantry food here: no room to cut, so they wait.
    assert!(
        held(&sim, "corpse_hare") > 20,
        "{}",
        held(&sim, "corpse_hare")
    );
    // The rats' logs go to the hold, and the fight goes on.
    let edge = Command::Fight(FightCmd::Engage {
        area: area(&sim, "edge"),
        creature: None,
    });
    sim.apply(&edge).unwrap();
    let events = advance(&mut sim, 2 * HOUR);
    assert!(left(&events) > 0);
    assert_eq!(held(&sim, "log_birch"), 0);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
}

#[test]
fn a_rest_heals_by_the_table() {
    // Minutes from 70 to 20: four wounds a minute, twice that in a rest, and
    // on a meal of protein by 1.25 and by 2 + 3 more.
    for (food, steps) in [(None, 450), (Some("stew"), 255), (Some("steak"), 144)] {
        let mut sim = at(20, 3);
        sim.world.body.wounds = Ql(700_000);
        sim.world.body.heal = Countdown::new(900);
        let content = sim.content.clone();
        if let Some(food) = food {
            let food = item(&sim, food);
            sim.world.grant(&content, food, 1, Ql(500_000));
            sim.world.body.auto_eat.insert(food);
        }
        let command = engage(&sim, None);
        sim.apply(&command).unwrap();
        // The first period began before the meal was eaten.
        let first = sim.world.body.heal.remaining();
        advance(&mut sim, first + 48 * steps);
        assert!(fight(&sim).resting, "{food:?}: {:?}", sim.world.body);
        assert_eq!(rules::body::heal_every(&content, &sim.world), steps);
        advance(&mut sim, steps);
        assert!(!fight(&sim).resting, "{food:?}: {:?}", sim.world.body);
        assert_eq!(sim.world.body.wounds, Ql(200_000));
    }
}

#[test]
fn in_a_fight_the_food_with_the_most_protein_goes_first() {
    let mut sim = at(20, 3);
    let content = sim.content.clone();
    for food in ["stew", "steak", "bread"] {
        let food = item(&sim, food);
        sim.world.grant(&content, food, 1, Ql(500_000));
        sim.world.body.auto_eat.insert(food);
    }
    let next = |sim: &Sim| rules::body::next_food(sim).map(|key| key.item);
    // At work the stew: it has the most in it.
    assert_eq!(next(&sim), Some(item(&sim, "stew")));
    let command = engage(&sim, None);
    sim.apply(&command).unwrap();
    assert_eq!(
        sim.world.body.meal.as_ref().map(|m| m.item),
        Some(item(&sim, "steak"))
    );
}

/// A blow that fells no one but beats the character back at once.
fn beaten_back(sim: &mut Sim) -> Vec<Event> {
    let mut all = Vec::new();
    while fight(sim).foe.is_none() {
        all.extend(advance(sim, 1));
    }
    while matches!(&sim.world.activity, Activity::Fighting(f) if f.foe.is_some()) {
        sim.world.body.wounds = Ql(699_999);
        all.extend(advance(sim, 1));
        if let Activity::Fighting(fight) = &mut sim.world.activity
            && let Some(foe) = &mut fight.foe
        {
            // It never falls.
            foe.wounds = Wounds::ZERO;
        }
    }
    all
}

#[test]
fn a_foe_too_hard_is_dropped_for_the_easiest_and_that_one_stops_it() {
    let mut sim = fighting(2, 9, Some("boar"));
    let (hare, boar) = (creature(&sim, "hare"), creature(&sim, "boar"));
    for n in 1..rest::TRIES {
        beaten_back(&mut sim);
        assert_eq!((fight(&sim).beaten, fight(&sim).pick), (n, Some(boar)));
    }
    let events = beaten_back(&mut sim);
    let settled = CombatEvent::Settled {
        from: boar,
        to: hare,
    };
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).beaten, fight(&sim).pick), (0, Some(hare)));
    beaten_back(&mut sim);
    assert_eq!(fight(&sim).beaten, 1);
    // A kill forgets it.
    let kills = sim.world.stats.kills;
    while sim.world.stats.kills == kills {
        advance(&mut sim, 1);
    }
    assert_eq!(fight(&sim).beaten, 0);
    // Then the easiest of the place before, and only then nothing.
    let (edge, rat) = (area(&sim, "edge"), creature(&sim, "large_rat"));
    let mut events = Vec::new();
    for _ in 0..rest::TRIES {
        events = beaten_back(&mut sim);
    }
    let settled = CombatEvent::Settled {
        from: hare,
        to: rat,
    };
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).area, fight(&sim).pick), (edge, Some(rat)));
    for _ in 0..rest::TRIES {
        events = beaten_back(&mut sim);
    }
    assert_eq!(sim.world.activity, Activity::Idle);
    let why = StopReason::Rule(combat::STOPPED_BEATEN.into());
    assert!(events.contains(&Event::Stopped { why }));
}

#[test]
fn twelve_hours_with_a_great_beast_end_in_a_fight() {
    // Won over some bouts or given up: something falls all night.
    let mut sim = beast_here(12, 3);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&command).unwrap();
    let events = advance(&mut sim, 12 * HOUR);
    assert!(count(&events, |c| matches!(c, CombatEvent::Settled { .. })) <= 1);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
    assert!(sim.world.stats.kills > 100, "{}", sim.world.stats.kills);
}

/// What an away report and the page tell of a fight lost to a great beast.
fn lost(events: &[Event]) -> usize {
    let lost = |e: &&Event| matches!(e, Event::Beast(BeastEvent::Lost { .. }));
    events.iter().filter(lost).count()
}

#[test]
fn a_great_beast_not_beaten_in_its_rounds_has_won() {
    let mut sim = beast_here(12, 3);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&command).unwrap();
    let (hare, old) = (creature(&sim, "hare"), creature(&sim, "old_boar"));
    let visit = sim.world.hunt.uniques.here;
    let most = sim.content.tuning.hunt.uniques.rounds;
    for n in 1..most {
        let events = beaten_back(&mut sim);
        assert_eq!((lost(&events), fight(&sim).pick), (0, Some(old)));
        assert_eq!(rules::hunt::rounds(&sim.world, old), n);
        // Leaving and coming back wins no new ones, nor does loading.
        if n == 3 {
            sim.apply(&Command::Fight(FightCmd::Flee)).unwrap();
            sim.apply(&command).unwrap();
            assert_eq!(rules::hunt::rounds(&sim.world, old), n);
        }
    }
    let settled = CombatEvent::Settled {
        from: old,
        to: hare,
    };
    let events = beaten_back(&mut sim);
    assert_eq!(lost(&events), 1);
    assert_eq!(count(&events, |c| *c == settled), 1);
    assert_eq!((fight(&sim).beaten, fight(&sim).pick), (0, Some(hare)));
    // It is whole again, and stays its time.
    assert_eq!(rules::hunt::rounds(&sim.world, old), 0);
    assert_eq!(
        rules::hunt::wounds(&sim.content, &sim.world, old),
        Wounds::ZERO
    );
    assert_eq!(sim.world.hunt.uniques.here, visit);
    assert_eq!(sim.check(&command), Ok(()));
}

/// Leaving while the beast stands costs the round, however it is left: stepping back
/// by hand just before the line wins no more rounds than there are.
#[test]
fn leaving_a_great_beast_that_stands_costs_the_round() {
    let mut sim = beast_here(12, 3);
    let command = engage(&sim, Some("old_boar"));
    let old = creature(&sim, "old_boar");
    let most = sim.content.tuning.hunt.uniques.rounds;
    let work = Command::Start {
        action: action(&sim, "fell_oak"),
        target: None,
        until: Until::Forever,
    };
    let ways = [Command::Fight(FightCmd::Flee), Command::Stop, work];
    let mut events = Vec::new();
    for n in 1..=most {
        sim.apply(&command).unwrap();
        while fight(&sim).foe.is_none() {
            advance(&mut sim, 1);
        }
        // Engaging it again changes nothing.
        sim.apply(&command).unwrap();
        assert_eq!(rules::hunt::rounds(&sim.world, old), n - 1);
        let mut all = All::default();
        let way = &ways[usize::from(n) % ways.len()];
        sim.apply_to(way, &mut all).unwrap();
        events.extend(all.0);
        assert_eq!(rules::hunt::rounds(&sim.world, old), n % most, "{way:?}");
        assert_eq!(lost(&events), usize::from(n == most));
    }
    // Left in a rest it costs nothing more.
    sim.apply(&command).unwrap();
    beaten_back(&mut sim);
    sim.apply(&Command::Fight(FightCmd::Flee)).unwrap();
    assert_eq!(rules::hunt::rounds(&sim.world, old), 1);
}

/// Won or lost, the character goes back to what it did before a great beast: its
/// work, or its hunt in another place.
#[test]
fn after_a_great_beast_the_character_goes_back_to_what_it_did() {
    let work = |sim: &Sim| Command::Start {
        action: action(sim, "fell_oak"),
        target: None,
        until: Until::Forever,
    };
    let rats = |sim: &Sim| {
        Command::Fight(FightCmd::Engage {
            area: area(sim, "edge"),
            creature: None,
        })
    };
    for hunts in [false, true] {
        for wins in [false, true] {
            let mut sim = beast_here(12, 3);
            let before = if hunts { rats(&sim) } else { work(&sim) };
            sim.apply(&before).unwrap();
            let command = engage(&sim, Some("old_boar"));
            sim.apply(&command).unwrap();
            let old = creature(&sim, "old_boar");
            // Through every round, and a save.
            assert_eq!(sim.world.waiting().count(), 1);
            let mut events = Vec::new();
            if wins {
                while fight(&sim).foe.is_none() {
                    advance(&mut sim, 1);
                }
                let mut all = All::default();
                combat::struck(&mut sim, Ql(u32::MAX / 2), &mut all);
                assert_eq!(sim.world.hunt.beasts[&old].beaten, 1);
            } else {
                for _ in 0..sim.content.tuning.hunt.uniques.rounds {
                    assert_eq!(fight(&sim).pick, Some(old));
                    events.extend(beaten_back(&mut sim));
                }
                assert_eq!(lost(&events), 1);
                assert_eq!(
                    count(&events, |c| matches!(c, CombatEvent::Settled { .. })),
                    0
                );
            }
            assert_eq!(sim.world.waiting().count(), 0, "{hunts} {wins}");
            match (&sim.world.activity, hunts) {
                (Activity::Working(work), false) => {
                    assert_eq!(work.action, action(&sim, "fell_oak"));
                }
                (Activity::Fighting(fight), true) => {
                    assert_eq!((fight.area, fight.pick), (area(&sim, "edge"), None));
                }
                (other, _) => panic!("{hunts} {wins}: {other:?}"),
            }
        }
    }
}

#[test]
fn a_great_beast_falls_over_several_bouts_and_is_gone() {
    let mut sim = at(20, 7);
    let old = creature(&sim, "old_boar");
    let command = engage(&sim, Some("old_boar"));
    assert_eq!(
        sim.apply(&command),
        Err(Refusal::Rule(combat::REFUSED_AWAY))
    );
    let mut sim = beast_here(20, 7);
    let before = sim.world.clone();
    let damage = |sim: &Sim| {
        let foe = Foe {
            creature: old,
            prefix: None,
            wounds: Wounds::ZERO,
            swing: Countdown::new(1),
        };
        let (swing, ..) = swing::character(&sim.content, &sim.world, &foe).unwrap();
        swing.mults[1]
    };
    let plain = damage(&sim);
    sim.apply(&command).unwrap();
    let mut events = Vec::new();
    while sim.world.hunt.beasts[&old].beaten == 0 {
        events.extend(advance(&mut sim, 60));
        assert!(
            sim.world.now.0 < before.now.0 + u64::from(12 * HOUR),
            "never"
        );
    }
    let bouts = count(&events, |c| matches!(c, CombatEvent::Fled));
    assert!(bouts >= 1, "{bouts}");
    // It pays its prize, once; no other creature pays.
    let coins = sim.content.creatures.get(old).prize;
    assert!(coins.0 > 0);
    let paid = CombatEvent::BeastBeaten { beast: old, coins };
    assert_eq!(count(&events, |c| *c == paid), 1);
    assert_eq!(sim.world.coins.0, before.coins.0 + coins.0);
    // Its trophy came in locked, and what it gives holds for good.
    let jaw = item(&sim, "jaw");
    let mut owned = sim.world.bank.instances.values().filter(|i| i.item == jaw);
    assert!(owned.next().is_some_and(|i| i.locked));
    assert_eq!(damage(&sim).0, plain.0 + 200);
    // The fight goes on with anything else, and the next one is a while off.
    assert_eq!(fight(&sim).pick, None);
    let Uniques { next_at, here, .. } = &sim.world.hunt.uniques;
    assert_eq!(*here, None);
    let wait = next_at.0 - sim.world.now.0;
    assert!((23 * 216_000..=60 * 216_000).contains(&wait), "{wait}");
    assert_eq!(
        sim.check(&command),
        Err(Refusal::Rule(combat::REFUSED_AWAY))
    );
}

#[test]
fn a_great_beast_heals_while_it_is_left() {
    let mut sim = beast_here(20, 7);
    let old = creature(&sim, "old_boar");
    let hurt = hunt::Beast {
        wounds: Wounds(3_000_000),
        ..hunt::Beast::default()
    };
    sim.world.hunt.beasts.insert(old, hurt);
    let wounds = |minutes: u64| {
        let mut sim = sim.clone();
        sim.world.now = Steps::secs(60 * minutes);
        hunt::wounds(&sim.content, &sim.world, old)
    };
    // One in a hundred of 650 a minute.
    assert_eq!(wounds(0), Wounds(3_000_000));
    assert_eq!(wounds(10), Wounds(3_000_000 - 650_000));
    assert_eq!(wounds(50), Wounds::ZERO);
    // Its wounds are kept through a save.
    let command = engage(&sim, Some("old_boar"));
    sim.world.now = Steps::secs(600);
    sim.apply(&command).unwrap();
    assert_eq!(fight(&sim).foe.as_ref().unwrap().wounds, Wounds(2_350_000));
    assert_eq!(saved(&sim).world, sim.world);
}

#[test]
fn an_alpha_has_more_health_and_leaves_twice_as_much() {
    let mut sim = fighting(40, 7, Some("boar"));
    let alpha = sim.content.prefixes.names.get("alpha").unwrap();
    let Activity::Fighting(fight) = &mut sim.world.activity else {
        panic!("not fighting");
    };
    let foe = fight.foe.as_mut().unwrap();
    foe.prefix = Some(alpha);
    assert_eq!(combat::health(&sim.content, foe), Wounds(450_000));
    foe.wounds = Wounds(449_999);
    while sim.world.stats.kills == 0 {
        advance(&mut sim, 1);
    }
    let cut = held(&sim, "venison") > 0;
    assert_eq!(held(&sim, "corpse_boar"), if cut { 1 } else { 2 });
    assert_eq!(held(&sim, "ear"), 1);
    assert_eq!(rules::records::times(&sim.world, "alpha"), 1);
}

#[test]
fn a_style_changes_both_sides_and_trains_characteristics_of_its_own() {
    let mut sim = at(20, 7);
    let style = |mode| Command::Fight(FightCmd::Style(mode));
    let foe = |prefix: Option<PrefixId>, sim: &Sim| Foe {
        creature: creature(sim, "boar"),
        prefix,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let sides = |sim: &Sim| {
        let foe = foe(None, sim);
        let (mine, ..) = swing::character(&sim.content, &sim.world, &foe).unwrap();
        let its = swing::foe(&sim.content, &sim.world, &foe);
        (mine.eff.0 / 100_000, mine.mults[1], its.defense.0 / 100_000)
    };
    // 30 + 60% of 20; Slash finds a boar soft.
    assert_eq!(sides(&sim), (240, Mult(10_000), 420));
    let (mine, ..) = swing::character(&sim.content, &sim.world, &foe(None, &sim)).unwrap();
    assert_eq!(mine.mults[2], Mult(12_500));
    sim.apply(&style(FightMode::Onslaught)).unwrap();
    assert_eq!(sides(&sim), (290, Mult(12_000), 320));
    sim.apply(&style(FightMode::Guard)).unwrap();
    assert_eq!(sides(&sim), (210, Mult(8_000), 520));
    // One swing in each: the same Fighting, and what the style trains.
    let reason = sim.content.chars.find("reason").unwrap().0;
    let fighting = sim.content.skills.names.get("fighting").unwrap();
    let a_swing = |mode| {
        let mut sim = sim.clone();
        sim.world.hunt.style = mode;
        let command = engage(&sim, Some("boar"));
        sim.apply(&command).unwrap();
        let events = until_swung(&mut sim);
        let gained = |e: &Event| match e {
            Event::CharGained { ch, by } if *ch == reason => Some(by.0),
            _ => None,
        };
        let taught = sim.world.skill(fighting).0 - Pts::points(20).0;
        (taught, events.iter().filter_map(gained).sum::<u32>())
    };
    let [plain, guard] = [FightMode::Normal, FightMode::Guard].map(a_swing);
    assert!(plain.0 > 0 && guard.0 > 0, "{plain:?} {guard:?}");
    // Fighting trains Reason too, by 1% of 0.031; Guard by 2% of 0.03 beside it.
    assert!(guard.1 > 2 * plain.1, "{plain:?} {guard:?}");
    // Not open yet.
    let mut young = at(14, 7);
    assert_eq!(
        young.apply(&style(FightMode::Guard)),
        Err(Refusal::Rule(combat::REFUSED_STYLE))
    );
    // A new weapon is three fifths as good as its fighter.
    let hatchet = young.content.skills.names.get("hatchet").unwrap();
    young.world.skills.fill(Pts::points(50));
    young.world.skills[usize::from(hatchet.0)] = Pts::points(1);
    // 30 + 50 / 10 + the hatchet's 2
    assert_eq!(sides(&young).0, 370);
}

/// The events up to the character's first swing, its own in.
fn until_swung(sim: &mut Sim) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..10_000 {
        all.extend(advance(sim, 1));
        if all
            .iter()
            .any(|e| matches!(e, Event::Combat(CombatEvent::Swung { .. })))
        {
            return all;
        }
    }
    panic!("no swing");
}

fn saved(sim: &Sim) -> Sim {
    loaded(&save_text(sim))
}

fn save_text(sim: &Sim) -> String {
    let made = shuyi_core::made::Made::new("tests", shuyi_core::made::ContentHash(1));
    let meta = rules::save::SaveMeta {
        saved_at_ms: 0,
        newest_wall_ms: 0,
        orphans: std::collections::BTreeMap::default(),
        opened: String::new(),
        guide: String::new(),
    };
    rules::save::to_text(sim, &made, &meta)
}

fn loaded(text: &str) -> Sim {
    let (back, _, notes) =
        rules::save::from_text(with_hunt(), text).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!notes.stopped);
    back
}

/// A save from when there were bounties holds a board, a time to swap and a
/// count in its away report: it loads, and only those are gone.
#[test]
fn a_save_with_bounties_loads_without_them() {
    let mut sim = beast_here(20, 7);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&Command::Fight(FightCmd::Style(FightMode::Guard)))
        .unwrap();
    sim.apply(&command).unwrap();
    advance(&mut sim, 6_000);
    sim.apply(&Command::Away { seconds: 6 * 3_600 }).unwrap();
    sim.apply(&Command::CatchUp { steps: 200_000 }).unwrap();
    let now = save_text(&sim);
    let hunt = r#"hunt:(board:[(creature:Some("hare"),done:3,of:20,next:(left:0,length:0)),
        (creature:None,done:0,of:0,next:(left:9,length:432000))],swap_at:999999,"#;
    let old = now.replacen("hunt:(", hunt, 1);
    assert_ne!(old, now, "no hunt in {now}");
    let with_count = old.replacen("deaths:", "bounties:4,deaths:", 1);
    assert_ne!(with_count, old, "no report in {now}");
    let back = loaded(&with_count);
    assert!(!sim.world.hunt.beasts.is_empty());
    assert_eq!(back.world, sim.world);
    assert_eq!(back.hash(), sim.hash());
}

#[test]
fn a_night_with_all_of_it_is_the_same_live_away_split_and_saved() {
    for (level, seed) in [(12, 1), (20, 2), (45, 3)] {
        let mut live = beast_here(level, seed);
        // Fragile enough to fall now and then.
        live.world.body.wounds = Ql(500_000);
        let command = engage(&live, Some("old_boar"));
        live.apply(&command).unwrap();
        let mut away = live.clone();
        let mut split = live.clone();
        let events = advance(&mut live, 6 * HOUR);
        away.apply(&Command::Away { seconds: 6 * 3_600 }).unwrap();
        let mut report = None;
        for steps in [1, 70_001, 200_000, 3, 6 * HOUR] {
            away = saved(&away);
            for e in away.apply(&Command::CatchUp { steps }).unwrap() {
                if let Event::AwayOver(r) = e {
                    report = Some(*r);
                }
            }
        }
        assert_eq!(away.hash(), live.hash());
        for n in 0..6 * 60 {
            split.apply(&Command::Advance { steps: 3_600 }).unwrap();
            if n % 50 == 0 {
                split = saved(&split);
            }
        }
        assert_eq!(split.hash(), live.hash());
        let report = report.unwrap();
        let of = |f: fn(&CombatEvent) -> bool| u32::try_from(count(&events, f)).unwrap();
        assert_eq!(report.rests, of(|c| matches!(c, CombatEvent::Fled)));
        assert!(report.rests > 0, "level {level}");
        // The run was saved and loaded on its way: none of its cuts is lost.
        let tries = |hit| {
            let all = events.iter();
            let all =
                all.filter(|e| matches!(e, Event::Butchered { success, .. } if *success == hit));
            u32::try_from(all.count()).unwrap()
        };
        let told = report.butchered.values();
        let told = told.fold((0, 0), |n, b| (n.0 + b.cut, n.1 + b.missed));
        assert!(told.0 > 0, "level {level}");
        assert_eq!(told, (tries(true), tries(false)));
    }
}

/// A file beside the wood: a bow, its arrows and the skill of both.
const BOW: &str = r#"(
    skills: [(id: "archery", kind: Combat, chars: [("might", "2%")], page: "woodland", icon: "a")],
    items: [
        (id: "bow", weight: "1kg", value: "0.09c", icon: "b", shoots: (skill: "archery", damage: ("8", "9"), draw: "1.5s")),
        (id: "arrow", stack: true, weight: "9g", value: "0.01c", icon: "r", shoots: (damage: ("1", "1"))),
    ],
    actions: [(id: "carve_bow", skill: "woodcutting", kind: Make, tab: "fell", time: "5s", difficulty: "0",
               base_gain: "0.05", inputs: [Item(item: "log_birch")], outputs: [(item: "bow"), (item: "arrow")])],
    text: {"skill.archery": "Archery", "item.bow": "Bow", "item.bow.about": "A bow.",
           "item.arrow": "Arrow", "item.arrow.about": "An arrow.", "action.carve_bow": "Bow"},
)"#;

/// [`beast_here`], slower with its blows than the character, who has a bow and
/// more arrows than are ever shot if `archer`.
fn slow_beast(level: u32, seed: u64, archer: bool) -> Sim {
    use rules::content::{Content, ContentFile, fixtures};
    let swing = r#"defense: "5", swing: "2.6s",
         damage: ("1", "4")"#;
    let hunt = fixtures::HUNT.replace(swing, &swing.replace("2.6s", "4.4s"));
    assert_ne!(hunt, fixtures::HUNT);
    let files = [
        ("tiny.ron", fixtures::TINY),
        ("hunt.ron", &hunt),
        ("bow.ron", BOW),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = std::sync::Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
    let mut sim = Sim::new(content.clone(), seed);
    sim.world.skills.fill(Pts::points(level));
    comes(&mut sim);
    if archer {
        for (id, count) in [("bow", 1), ("arrow", 100_000)] {
            let item = item(&sim, id);
            sim.world.grant(&content, item, count, Ql(500_000));
        }
    }
    sim
}

/// `command` applied, which is never refused here.
fn run(sim: &mut Sim, command: &Command) {
    if let Err(why) = sim.apply(command) {
        panic!("refused: {why:?}");
    }
}

/// The harm done to the wood's great beast in `sim`, and how often it struck, by
/// fighting it `steps` at a time and leaving, until it struck `strikes` times.
/// The same goes for one who is away in every stretch.
fn worn_down(mut sim: Sim, steps: u32, strikes: usize) -> (u32, usize) {
    let old = creature(&sim, "old_boar");
    let (go, flee) = (
        engage(&sim, Some("old_boar")),
        Command::Fight(FightCmd::Flee),
    );
    let mut away = sim.clone();
    let (mut harm, mut struck, mut kept) = (0, 0, Wounds::ZERO);
    for _ in 0..400 {
        run(&mut sim, &go);
        run(&mut away, &go);
        // It heals while it is left: only what the bout did counts.
        let before = hunt::wounds(&sim.content, &sim.world, old);
        assert!(before <= kept, "gained by leaving");
        let events = advance(&mut sim, steps);
        pass_away(&mut away, steps);
        assert_eq!(away.world.hunt, sim.world.hunt, "after {steps}");
        struck += count(&events, |c| matches!(c, CombatEvent::Struck { .. }));
        run(&mut sim, &flee);
        run(&mut away, &flee);
        kept = hunt::wounds(&sim.content, &sim.world, old);
        harm += kept.0 - before.0.min(kept.0);
        if struck >= strikes {
            break;
        }
        // Back as soon as it may come, never beaten and never healed much.
        advance(&mut sim, 240);
        pass_away(&mut away, 240);
        for sim in [&mut sim, &mut away] {
            sim.world.body.wounds = Ql::ZERO;
        }
    }
    (harm, struck)
}

/// Leaving a great beast before it strikes gains nothing, by hand or with a
/// bow, and leaving it at any other time no more than staying does.
#[test]
fn a_great_beast_is_not_worn_down_by_fleeing_and_coming_back() {
    let sim = slow_beast(20, 1, false);
    let old = sim.content.creatures.get(creature(&sim, "old_boar"));
    let mine = swing::character_steps(&sim.content, &sim.world).unwrap();
    assert!(mine < old.swing, "{mine} {}", old.swing);
    let before = old.swing - 1;
    for seed in 0..4 {
        for archer in [false, true] {
            let sim = slow_beast(20, seed, archer);
            let volley = fight_volley(&sim);
            let (harm, struck) = worn_down(sim, before + volley, 1);
            assert_eq!((harm, struck), (0, 0), "seed {seed}");
        }
    }
    // The harm of ten of its blows, over some worlds.
    let harm = |steps: u32| {
        let all = (0..12).map(|seed| worn_down(slow_beast(20, seed, false), steps, 10));
        let (harm, struck) = all.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        u64::from(harm) / u64::try_from(struck).unwrap()
    };
    let stays = harm(old.swing * 10);
    assert!(stays > 0);
    for steps in [old.swing, old.swing + mine, 2 * old.swing, 3 * mine + 1] {
        let left = harm(steps);
        assert!(
            left * 100 <= stays * 110,
            "{left} a blow leaving after {steps}, {stays} staying"
        );
    }
}

/// How long the beast of `sim` is under arrows when it comes whole.
fn fight_volley(sim: &Sim) -> u32 {
    let mut sim = sim.clone();
    let command = engage(&sim, Some("old_boar"));
    run(&mut sim, &command);
    fight(&sim).volley.map_or(0, |v| v.reach.length())
}

/// Hurt, it is met with arrows only after a rest.
#[test]
fn a_great_beast_that_is_hurt_is_shot_at_only_after_a_rest() {
    let mut sim = slow_beast(20, 3, true);
    let (go, flee) = (
        engage(&sim, Some("old_boar")),
        Command::Fight(FightCmd::Flee),
    );
    sim.apply(&go).unwrap();
    assert!(fight(&sim).volley.is_some());
    advance(&mut sim, 900);
    sim.apply(&flee).unwrap();
    advance(&mut sim, 600);
    sim.apply(&go).unwrap();
    assert!(fight(&sim).foe.as_ref().unwrap().wounds > Wounds::ZERO);
    assert_eq!(fight(&sim).volley, None);
    sim.apply(&flee).unwrap();
    sim.world.body.wounds = Ql(700_000);
    sim.apply(&go).unwrap();
    assert!(fight(&sim).resting);
    let mut shots = 0;
    while fight(&sim).foe.is_none() {
        let events = advance(&mut sim, 60);
        shots += count(&events, |c| matches!(c, CombatEvent::Shot { .. }));
    }
    assert!(fight(&sim).volley.is_some() || shots > 0);
}

/// Lets `steps` pass while the player is away.
fn pass_away(sim: &mut Sim, steps: u32) {
    // Away time is told in whole seconds: the rest is played.
    let seconds = (steps / 60).into();
    assert!(sim.apply(&Command::Away { seconds }).is_ok());
    while sim.world.away.is_some() {
        assert!(sim.apply(&Command::CatchUp { steps: 7 }).is_ok());
    }
    advance(sim, steps % 60);
}

#[test]
fn something_beside_the_character_can_fell_the_foe() {
    let mut sim = fighting(20, 7, Some("hare"));
    let mut all = All::default();
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(fight(&sim).foe.as_ref().unwrap().wounds, Wounds(50_000));
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(
        count(&all.0, |c| matches!(c, CombatEvent::Killed { .. })),
        1
    );
    assert!(fight(&sim).foe.is_none());
    // With none standing it strikes nothing.
    combat::struck(&mut sim, Ql(50_000), &mut all);
    assert_eq!(sim.world.stats.kills, 1);
}

#[test]
fn a_thing_saved_before_it_stacked_joins_its_stack() {
    // The hide was single once: a save with one loads it on the stack.
    let mut sim = at(20, 7);
    let hide = item(&sim, "hide");
    let id = sim.world.new_instance();
    let mut single = rules::state::Instance::new(hide, Ql(300_000));
    single.locked = true;
    sim.world.bank.instances.insert(id, single);
    let back = saved(&sim);
    assert_eq!(held(&back, "hide"), 1);
    assert!(back.world.bank.stacks_of(hide).all(|(_, s)| s.locked));
    assert!(!back.world.bank.instances.contains_key(&id));
}

/// The time to the next level that a fight's page shows is what the fight takes,
/// near enough, whatever the luck.
#[test]
fn the_time_to_the_next_level_of_a_fight_is_about_right() {
    for (level, foe) in [(5, "hare"), (20, "hare"), (20, "boar"), (40, "boar")] {
        let mut told = 0;
        let mut took = 0;
        for seed in 0..12 {
            let mut sim = fighting(level, seed, Some(foe));
            let fighting = sim.content.tuning.combat.fighting.unwrap();
            let Some((next, steps)) = combat::pace::to_next(&sim, fighting) else {
                panic!("nothing told");
            };
            assert_eq!(u32::from(next), level + 1);
            told += steps;
            let from = sim.world.now;
            while sim.world.skill(fighting).whole() < next {
                advance(&mut sim, 600);
            }
            took += sim.world.now.0 - from.0;
        }
        let share = told * 100 / took;
        assert!((70..=140).contains(&share), "{level} {foe}: {share}%");
    }
}

#[test]
fn a_fight_tells_no_time_for_what_it_does_not_teach() {
    let mut sim = at(20, 1);
    let fighting = sim.content.tuning.combat.fighting.unwrap();
    assert_eq!(combat::pace::to_next(&sim, fighting), None, "no fight");
    sim = self::fighting(20, 1, Some("hare"));
    let other = sim.content.skills.names.get("woodcutting").unwrap();
    assert_eq!(combat::pace::to_next(&sim, other), None);
}

#[test]
fn starting_a_rest_again_and_again_cuts_nothing_faster() {
    // Badly hurt, with corpses waiting: a rest begins with a cut.
    let mut sim = at(90, 7);
    let content = sim.content.clone();
    sim.world.body.wounds = Ql(800_000);
    let hare = item(&sim, "corpse_hare");
    sim.world.grant(&content, hare, 40, Ql(300_000));
    let command = engage(&sim, None);
    for _ in 0..30 {
        sim.apply(&command).unwrap();
        sim.apply(&Command::Fight(FightCmd::Flee)).unwrap();
    }
    assert!(held(&sim, "corpse_hare") >= 39, "no time has passed");
    // Rested out, they are cut one after another as before.
    sim.apply(&command).unwrap();
    advance(&mut sim, HOUR / 10);
    assert!(held(&sim, "corpse_hare") < 10);
}

#[test]
fn two_away_reports_joined_keep_the_fights_numbers() {
    let one = |n| rules::away::AwayReport {
        rests: n,
        deaths: n + 1,
        ..rules::away::AwayReport::default()
    };
    let mut report = one(1);
    report.join(one(10));
    assert_eq!((report.rests, report.deaths), (11, 13));
}

/// The time a great beast takes that its page shows is about what it takes, and
/// one said to be too strong is given up.
#[test]
fn the_time_to_beat_a_great_beast_is_about_right() {
    for level in [6, 14, 20, 30, 50] {
        let told = combat::pace::to_beat(
            &beast_here(level, 0),
            creature(&beast_here(level, 0), "old_boar"),
        );
        let fresh = beast_here(level, 0);
        let odds = combat::odds::odds(&fresh, creature(&fresh, "old_boar")).unwrap();
        let (mut took, mut won) = (0, 0);
        for seed in 0..10 {
            let mut sim = beast_here(level, seed);
            let old = creature(&sim, "old_boar");
            let command = engage(&sim, Some("old_boar"));
            sim.apply(&command).unwrap();
            while fight(&sim).pick == Some(old) {
                advance(&mut sim, 600);
            }
            took += sim.world.now.0;
            won += u64::from(sim.world.hunt.beasts[&old].beaten);
        }
        let off = u64::from(odds).abs_diff(won * 10);
        assert!(off <= 30, "level {level}: {won} of 10, {odds}% told");
        match told {
            Some(_) if odds < 50 => {}
            Some(told) => {
                let share = told * 100 * 10 / took;
                assert!((60..=170).contains(&share), "level {level}: {share}%");
            }
            None => assert!(won <= 3, "level {level}: {won} of 10"),
        }
    }
}

/// The line of `sim` put at `wounds`.
fn step_back_at(sim: &mut Sim, wounds: u8) {
    run(sim, &Command::Fight(FightCmd::StepBack(wounds)));
}

/// The character leaves a foe at the wounds the player chose, never before, and rests to
/// 20 as always; played live, away or in pieces the night is the same (ticket 0757).
#[test]
fn the_character_steps_back_at_the_wounds_chosen() {
    for line in [30, 50, 63, 70, 90] {
        let least = Ql(u32::from(line) * Ql::SCALE);
        let mut live = fighting(6, 5, Some("boar"));
        step_back_at(&mut live, line);
        let mut away = live.clone();
        let (mut left, mut most) = (0, Ql::ZERO);
        for _ in 0..4 * HOUR {
            let fought = fight_or_none(&live).is_some_and(|f| f.foe.is_some());
            let events = advance(&mut live, 1);
            let now = live.world.body.wounds;
            if count(&events, |c| matches!(c, CombatEvent::Fled)) > 0 {
                assert!(now >= least, "{line}: left at {now:?}");
                left += 1;
            } else if fought && fight_or_none(&live).is_some_and(|f| f.foe.is_some()) {
                most = most.max(now);
            }
            if count(&events, |c| matches!(c, CombatEvent::Rested)) > 0 {
                assert!(now <= live.content.tuning.combat.return_at, "{line}");
            }
        }
        assert!(left > 2, "{line}: left {left} times");
        // It stays up to there: it fought on with nearly as many wounds.
        assert!(
            most < least && most.0 + 100_000 > least.0,
            "{line}: {most:?}"
        );
        away.apply(&Command::Away { seconds: 4 * 3_600 }).unwrap();
        for steps in [1, 100_001, 4 * HOUR] {
            away = saved(&away);
            away.apply(&Command::CatchUp { steps }).unwrap();
        }
        assert_eq!(away.hash(), live.hash(), "{line}");
    }
    let mut sim = at(12, 5);
    for odd in [0, 29, 100, 255] {
        let odd = sim.apply(&Command::Fight(FightCmd::StepBack(odd)));
        assert_eq!(odd.unwrap_err(), Refusal::Unknown);
    }
}

fn fight_or_none(sim: &Sim) -> Option<&combat::Fight> {
    match &sim.world.activity {
        Activity::Fighting(fight) => Some(fight),
        _ => None,
    }
}

/// What a kill costs is told against the line chosen; 70 is as if nothing was chosen. A
/// great beast's chance and time stay as they are.
#[test]
fn every_forecast_goes_by_the_line_chosen() {
    let told = |line: Option<u8>| {
        let mut sim = beast_here(20, 0);
        if let Some(line) = line {
            step_back_at(&mut sim, line);
        }
        let [boar, old] = ["boar", "old_boar"].map(|c| creature(&sim, c));
        let cost = combat::cost(&sim, boar, None).unwrap();
        (
            cost,
            combat::pace::to_beat(&sim, old),
            combat::odds::odds(&sim, old).unwrap(),
        )
    };
    let [early, usual, late] = combat::LINES.map(|line| told(Some(line)));
    assert_eq!(told(None), usual);
    assert!(
        early.0 > usual.0 && usual.0 > late.0,
        "{early:?} {usual:?} {late:?}"
    );
    assert!(
        early.0.abs_diff(usual.0 * 70 / 50) <= 2,
        "{early:?} {usual:?}"
    );
    assert!(
        early.1 == usual.1 && usual.1 == late.1,
        "{early:?} {usual:?} {late:?}"
    );
    assert!(
        early.2 == usual.2 && usual.2 == late.2,
        "{early:?} {usual:?} {late:?}"
    );
}

/// A round with a great beast ends at 70 wounds whatever was chosen, and none begins
/// with more: one gone after in the middle of a hunt waits for a rest.
#[test]
fn a_round_with_a_great_beast_ends_at_70_whatever_was_chosen() {
    let line = Ql(700_000);
    for chosen in combat::LINES {
        let mut sim = beast_here(12, 3);
        step_back_at(&mut sim, chosen);
        let command = engage(&sim, Some("old_boar"));
        sim.apply(&command).unwrap();
        let mut rounds = 0;
        while rounds < 2 {
            let events = advance(&mut sim, 1);
            let wounds = sim.world.body.wounds;
            if count(&events, |c| matches!(c, CombatEvent::Fled)) > 0 {
                assert!(wounds >= line, "{chosen}: {wounds:?}");
                rounds += 1;
            } else if fight(&sim).foe.is_some() {
                assert!(wounds < line, "{chosen}: {wounds:?}");
            }
        }
    }
    // Hurt past 70 in a hunt that goes on to 90, between two foes.
    let mut sim = beast_here(20, 3);
    step_back_at(&mut sim, 90);
    let hunt = engage(&sim, Some("hare"));
    sim.apply(&hunt).unwrap();
    while fight(&sim).foe.is_some() {
        advance(&mut sim, 1);
    }
    sim.world.body.wounds = Ql(850_000);
    let command = engage(&sim, Some("old_boar"));
    sim.apply(&command).unwrap();
    while fight(&sim).foe.is_none() {
        advance(&mut sim, 1);
    }
    assert!(sim.world.body.wounds <= Ql(200_000));
    assert_eq!(hunt::rounds(&sim.world, creature(&sim, "old_boar")), 0);
}

#[test]
fn a_save_from_before_the_line_was_a_choice_steps_back_at_70() {
    let mut sim = at(20, 1);
    let new = save_text(&sim);
    assert!(!new.contains("step_back"), "{new}");
    step_back_at(&mut sim, 90);
    let with = save_text(&sim);
    assert_eq!(loaded(&with).world, sim.world);
    let line = |text: &str| {
        let back = loaded(text);
        combat::flee_at(&back.content, &back.world)
    };
    assert_eq!(line(&with), Ql(900_000));
    let old = with.replacen("step_back:Some(90),", "", 1);
    assert_ne!(old, with);
    assert_eq!(line(&old), Ql(700_000));
    // Any number the player may type is kept, and one that nobody could choose is none.
    let own = with.replacen("step_back:Some(90),", "step_back:Some(99),", 1);
    assert_eq!(line(&own), Ql(990_000));
    let odd = with.replacen("step_back:Some(90),", "step_back:Some(100),", 1);
    assert_eq!(line(&odd), Ql(700_000));
}

/// A fight won counts as won hurt from 85 wounds on, and not with one less.
#[test]
fn a_fight_won_with_85_wounds_or_more_is_counted() {
    use rules::records::{HURT, WON_HURT, times};
    for (wounds, won) in [(Ql(HURT.0 - 1), 0), (HURT, 1), (Ql(990_000), 1)] {
        let mut sim = fighting(20, 7, Some("hare"));
        sim.world.body.wounds = wounds;
        combat::struck(&mut sim, Ql(1), &mut All::default());
        assert_eq!(times(&sim.world, WON_HURT), 0, "it stands");
        combat::struck(&mut sim, Ql(1_000_000), &mut All::default());
        assert_eq!(sim.world.stats.kills, 1);
        assert_eq!(times(&sim.world, WON_HURT), won, "{wounds:?}");
    }
}

#[test]
fn fights_won_hurt_are_counted_the_same_away() {
    use rules::records::{WON_HURT, times};
    let mut live = at(20, 7);
    live.apply(&Command::Fight(FightCmd::StepBack(99))).unwrap();
    live.world.body.wounds = Ql(900_000);
    let command = engage(&live, Some("hare"));
    live.apply(&command).unwrap();
    let mut away = live.clone();
    advance(&mut live, HOUR);
    away.apply(&Command::Away { seconds: 3_600 }).unwrap();
    while away.world.away.is_some() {
        away = saved(&away);
        away.apply(&Command::CatchUp { steps: 50_001 }).unwrap();
    }
    let won = u64::from(times(&live.world, WON_HURT));
    assert!((1..=live.world.stats.kills).contains(&won), "{won}");
    assert_eq!(away.world.records, live.world.records);
}
