//! At how many wounds to rest is a choice (ticket 0773): what 50, 70, 90 and 99 bring
//! against foes of every strength, played by the game's own rules in its own content.
//! `--nocapture` prints the table.
//!
//! The camps stay out of it: a character that rests late goes into more of them by
//! itself, and what they teach would hide what the foe alone does.

#![expect(clippy::print_stdout, reason = "`--nocapture` shows the table")]
#![expect(clippy::cast_precision_loss, reason = "counts far under 2^52")]

use std::sync::Arc;

use fighter::{FIGHTERS, Fighter, armed};
use rules::body;
use rules::combat::{self, FightCmd, pace, threat::Threat};
use rules::event::Discard;
use rules::hunt::camps::CampCmd;
use rules::state::Activity;
use rules::units::{Mult, Ql};
use rules::{Command, Content, CreatureId, Sim};
use shuyi::core::TurnRules;

mod fighter;

/// The wounds compared: the three suggested and the most there may be.
const AT: [u8; 4] = [50, 70, 90, 99];
/// The nights of each, and the hours of one.
const NIGHTS: u64 = 12;
const HOURS: u32 = 12;
const MINUTE: u32 = 60 * 60;

/// The characters' levels, and whose gear each has.
const WHO: [(u32, usize); 3] = [(10, 0), (30, 2), (60, 5)];

/// The character `who` of [`WHO`].
fn who(who: usize) -> Fighter {
    let (level, gear) = WHO[who];
    let mut fighter = FIGHTERS[gear];
    fighter.0 = level;
    fighter
}

/// What an hour brings on average.
#[derive(Clone, Copy, Debug)]
struct Hour {
    kills: f64,
    /// Those of the last third of a night: every fall has worn the gear by then.
    late: f64,
    /// Levels of Fighting, and what the page tells of them.
    skill: f64,
    told: f64,
    falls: f64,
    /// The share spent resting or fallen, in percent.
    rest: f64,
    /// How often the foe is given up for an easier one.
    sent_off: f64,
}

/// `who`, who rests `at`.
fn ready(content: &Arc<Content>, who: &Fighter, seed: u64, at: u8) -> Sim {
    let mut sim = armed(content, who, seed);
    let chosen = sim.apply(&Command::Fight(FightCmd::StepBack(at)));
    assert!(chosen.is_ok(), "{chosen:?}");
    let stay_out = Command::Camp(CampCmd::ByItself(false));
    assert!(sim.apply(&stay_out).is_ok());
    sim
}

/// The nights of `who` against `creature`, its skill held where it is. It goes back to
/// the foe when it has given it up.
fn played(content: &Arc<Content>, who: &Fighter, creature: CreatureId, at: u8) -> Hour {
    let fighting = content.tuning.combat.fighting;
    let fighting = usize::from(fighting.unwrap_or_else(|| panic!("no Fighting")).0);
    let mut areas = content.areas.iter();
    let home = areas.find(|(_, def)| def.foes.iter().any(|f| f.0 == creature));
    let (area, _) = home.unwrap_or_else(|| panic!("no home"));
    let engage = Command::Fight(FightCmd::Engage {
        area,
        creature: Some(creature),
    });
    let [
        mut kills,
        mut early,
        mut skill,
        mut told,
        mut falls,
        mut rest,
        mut sent_off,
    ] = [0u64; 7];
    for seed in 0..NIGHTS {
        let mut sim = ready(content, who, seed, at);
        told += u64::from(pace::an_hour(&sim, &[(creature, None, 1)]).map_or(0, |p| p.0));
        let (skills, chars) = (sim.world.skills.clone(), sim.world.chars.clone());
        assert!(sim.apply(&engage).is_ok());
        for minute in 0..HOURS * 60 {
            if minute == HOURS * 40 {
                early += sim.world.stats.kills;
            }
            let steps = Command::Advance { steps: MINUTE };
            assert_eq!(sim.apply_to(&steps, &mut Discard), Ok(()));
            skill += u64::from(sim.world.skills[fighting].0 - skills[fighting].0);
            sim.world.skills.clone_from(&skills);
            sim.world.chars.clone_from(&chars);
            let (out, on) = match &sim.world.activity {
                Activity::Fighting(fight) => (fight.resting, fight.pick == Some(creature)),
                Activity::Dead { fight, .. } => (
                    true,
                    fight.as_ref().is_some_and(|f| f.pick == Some(creature)),
                ),
                _ => (false, false),
            };
            rest += u64::from(out);
            if !on && !matches!(sim.world.activity, Activity::Dead { .. }) {
                sent_off += 1;
                assert!(sim.apply(&engage).is_ok());
            }
        }
        kills += sim.world.stats.kills;
        falls += sim.world.stats.deaths;
    }
    let hours = (NIGHTS * u64::from(HOURS)) as f64;
    let point = f64::from(rules::Pts::SCALE);
    Hour {
        kills: kills as f64 / hours,
        late: (kills - early) as f64 * 3.0 / hours,
        skill: skill as f64 / point / hours,
        told: told as f64 / point / NIGHTS as f64,
        falls: falls as f64 / hours,
        rest: rest as f64 * 100.0 / hours / 60.0,
        sent_off: sent_off as f64 / hours,
    }
}

/// The foes: whose, which, and the word the page has for it at 70. The last one of the
/// middle level is almost too strong.
const FOES: [(usize, &str, Threat); 10] = [
    (0, "large_rat", Threat::Easy),
    (0, "wild_boar", Threat::Fair),
    (0, "black_wolf", Threat::Hard),
    (1, "black_wolf", Threat::Easy),
    (1, "marsh_goose", Threat::Fair),
    (1, "bog_ox", Threat::Hard),
    (1, "mudjaw", Threat::Hard),
    (2, "snow_cat", Threat::Easy),
    (2, "eyeless_hound", Threat::Fair),
    (2, "pillarback", Threat::Hard),
];

/// The game itself: 50 is best for skill, and against easy and fair foes; 70 beats 50
/// against hard ones; 90 stays with one almost too strong; and 99, which falls again and
/// again, is never the best for long.
#[test]
fn every_suggested_rest_is_best_against_some_foe() {
    let Some(content) = fighter::content() else {
        return;
    };
    let find = |id: &str| {
        let found = content.creatures.find(id);
        found.unwrap_or_else(|| panic!("no {id}")).0
    };
    for (n, id, word) in FOES {
        let said = combat::threat::threat(&ready(&content, &who(n), 0, 70), find(id), None);
        assert_eq!(said, Some(word), "{} {id}", WHO[n].0);
    }
    let nights = |at| FOES.map(|(n, id, _)| played(&content, &who(n), find(id), at));
    let nights = &nights;
    let all = std::thread::scope(|threads| {
        let all = AT.map(|at| threads.spawn(move || nights(at)));
        all.map(|one| one.join().unwrap_or_else(|_| panic!("a night failed")))
    });
    let hours: Vec<[Hour; 4]> = (0..FOES.len()).map(|foe| all.map(|at| at[foe])).collect();
    println!("level foe             word    at  kills   late  skill   told  falls  rest  sent off");
    for ((n, id, word), four) in FOES.iter().zip(&hours) {
        for (at, h) in AT.iter().zip(four) {
            println!(
                "{:5} {id:15} {:6} {at:3} {:6.1} {:6.1} {:6.3} {:6.3} {:6.2} {:4.0}% {:6.2}",
                WHO[*n].0,
                word.name(),
                h.kills,
                h.late,
                h.skill,
                h.told,
                h.falls,
                h.rest,
                h.sent_off
            );
        }
    }
    for ((n, id, word), four) in FOES.iter().zip(&hours) {
        let said = format!("{} {id}: {four:#?}", WHO[*n].0);
        // At least as good as `other`, but for the luck of the dice.
        let holds = |one: f64, other: f64| one >= other * 0.98;
        let [early, usual, late, last] = four;
        for other in [usual, late, last] {
            assert!(holds(early.skill, other.skill), "skill, {said}");
            if *word < Threat::Hard {
                assert!(holds(early.kills, other.kills), "kills, {said}");
            }
        }
        if *word == Threat::Hard {
            assert!(usual.kills > early.kills * 1.05, "70 over 50, {said}");
            assert!(usual.sent_off < early.sent_off / 2.0, "70 stays, {said}");
        }
        let best = early.late.max(usual.late).max(late.late);
        assert!(holds(best, last.late), "99 is best, {said}");
        assert!(early.falls + usual.falls < 0.01, "{said}");
    }
    let of = |n: usize, id: &str| {
        let at = FOES.iter().position(|foe| (foe.0, foe.1) == (n, id));
        at.map_or_else(|| panic!("no {id}"), |at| hours[at])
    };
    // Hard, but not almost too strong.
    for (n, id) in [(1, "bog_ox"), (2, "pillarback")] {
        let [_, usual, late, _] = of(n, id);
        assert!(usual.kills > late.kills, "{id}: {usual:?} {late:?}");
    }
    let [_, usual, late, last] = of(1, "mudjaw");
    assert!(late.sent_off < usual.sent_off / 4.0, "{usual:?} {late:?}");
    assert!(late.kills > usual.kills * 0.99, "{usual:?} {late:?}");
    assert!(last.falls > 0.5, "{last:?}");
}

/// Worse wounds heal slower, and what is told of the time holds to the step: at rest from
/// 70 to 20 as long as at one pace for all, from 50 shorter, from 90 longer.
#[test]
fn bad_wounds_heal_slower_and_a_rest_from_70_takes_what_it_did() {
    let content = game::content_files::build(&game::game().bundle());
    let content = Arc::new(content.unwrap_or_else(|errors| panic!("{errors:?}")));
    let mut flat = Content::clone(&content);
    flat.tuning.body.heal_bands.clear();
    let wounds = |n: u32| Ql(n * Ql::SCALE);
    let world = Sim::new(content.clone(), 1).world;
    let share = |from: u32| {
        let of = |content| body::heals_in(content, &world, true, (wounds(from), wounds(20)));
        of(&content) * 1_000 / of(&flat)
    };
    assert!((990..=1_010).contains(&share(70)), "{}", share(70));
    assert!(
        share(50) < 900 && share(90) > 1_150,
        "{} {}",
        share(50),
        share(90)
    );
    let pace = |n: u32| content.tuning.body.pace_at(wounds(n));
    assert!(pace(50) > Mult::ONE && Mult::ONE > pace(51) && pace(70) > pace(71));
    // By itself, with no fight, the same.
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.body.wounds = wounds(90);
    let first = body::heal_every(&content, &sim.world);
    sim.world.body.heal = shuyi::core::timer::Countdown::new(first);
    let told = body::heals_in(&content, &sim.world, false, (wounds(90), wounds(20)));
    let steps = u32::try_from(told).unwrap_or(u32::MAX);
    let before = Command::Advance { steps: steps - 1 };
    assert_eq!(sim.apply_to(&before, &mut Discard), Ok(()));
    assert_eq!(sim.world.body.wounds, wounds(21));
    let last = Command::Advance { steps: 1 };
    assert_eq!(sim.apply_to(&last, &mut Discard), Ok(()));
    assert_eq!(sim.world.body.wounds, wounds(20));
}

/// A fall is no quick way to heal: the character is back with 90 wounds, whatever it rests
/// at, and rests to 20 before it fights on.
#[test]
fn a_fallen_character_comes_back_with_90_wounds_and_rests() {
    let Some(content) = fighter::content() else {
        return;
    };
    let foe = content.creatures.find("mudjaw");
    let foe = foe.unwrap_or_else(|| panic!("no foe")).0;
    let mut areas = content.areas.iter();
    let home = areas.find(|(_, def)| def.foes.iter().any(|f| f.0 == foe));
    let (area, creature) = (home.unwrap_or_else(|| panic!("no home")).0, Some(foe));
    let mut sim = ready(&content, &who(1), 1, 99);
    let engage = Command::Fight(FightCmd::Engage { area, creature });
    assert!(sim.apply(&engage).is_ok());
    let step = Command::Advance { steps: 1 };
    let mut until = |done: &dyn Fn(&Sim) -> bool| {
        let mut steps = 0u64;
        while !done(&sim) {
            assert_eq!(sim.apply_to(&step, &mut Discard), Ok(()));
            steps += 1;
            assert!(steps < 12 * 3_600 * 60, "never");
        }
        (steps, sim.world.body.wounds)
    };
    let (_, wounds) = until(&|sim| matches!(sim.world.activity, Activity::Dead { .. }));
    assert_eq!(wounds, Ql(90 * Ql::SCALE));
    let resting = |sim: &Sim| matches!(&sim.world.activity, Activity::Fighting(f) if f.resting);
    until(&resting);
    let (steps, wounds) = until(&|sim| !resting(sim));
    assert!(wounds <= Ql(20 * Ql::SCALE), "{wounds:?}");
    assert!(steps > 9 * 3_600, "a rest of {steps} steps");
}
