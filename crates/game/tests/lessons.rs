//! What is far below a skill teaches it little (ticket 0620), over the whole of
//! the game's content: every foe and every piece of work, new ones included; and
//! there is always something that still teaches well.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows how near the skill told an hour is"
)]

use std::sync::Arc;

use fighter::{FIGHTERS, armed};
use rules::combat::{FightCmd, pace, swing};
use rules::content::kinds::action::{ActionKind, Req};
use rules::event::Discard;
use rules::state::{Activity, Until};
use rules::work::gain::{self, Basis, Lesson};
use rules::{Chance, Command, Content, CreatureId, Mult, Pts, Ql, Sim, SkillId};
use shuyi::core::TurnRules;

mod fighter;

const HOUR: u32 = 60 * 3_600;

/// The game's content, the public files' where the private ones aren't there.
fn content() -> Arc<Content> {
    let content = game::content_files::build(&game::game().bundle());
    Arc::new(content.unwrap_or_else(|errors| panic!("{errors:?}")))
}

fn skill(content: &Content, id: &str) -> SkillId {
    let found = content.skills.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// Fights `creature` where it lives, for `steps`; false where that is closed.
fn fight(sim: &mut Sim, creature: CreatureId, steps: u32) -> bool {
    let content = sim.content.clone();
    let mut areas = content.areas.iter();
    let home = areas.find(|(_, def)| def.foes.iter().any(|f| f.0 == creature));
    let (area, _) = home.unwrap_or_else(|| panic!("no home"));
    let creature = Some(creature);
    let engage = Command::Fight(FightCmd::Engage { area, creature });
    if sim.apply(&engage).is_err() {
        return false;
    }
    assert_eq!(
        sim.apply_to(&Command::Advance { steps }, &mut Discard),
        Ok(())
    );
    true
}

/// A foe is worth a whole lesson to ten levels past the one it is a match for,
/// then less with every level, and never nothing. Every skill a fight trains goes
/// by its own level, a parent too.
#[test]
fn every_foe_teaches_less_the_further_it_is_outgrown() {
    let content = content();
    let core = &content.tuning.core;
    for (creature, def) in content.creatures.iter() {
        let share = |over: u32| {
            let at = Pts(def.match_for.0 + Pts::points(over).0);
            def.lesson().share(core, at)
        };
        assert_eq!(share(10), Mult::ONE, "{}", def.id);
        let shares: Vec<Mult> = (0..=100).map(share).collect();
        assert!(shares.is_sorted_by(|a, b| a >= b), "{}", def.id);
        assert!((2_500..=5_000).contains(&share(20).0), "{}", def.id);
        assert!((200..=1_000).contains(&share(30).0), "{}", def.id);
        assert!((1..=200).contains(&share(60).0), "{}", def.id);
        // What the page says is what the rules do.
        let mut sim = Sim::new(content.clone(), 1);
        let best = swing::teaches(&content, &sim.world, creature).1;
        sim.world.skills.fill(best);
        assert_eq!(swing::teaches(&content, &sim.world, creature).0, Mult::ONE);
        sim.world
            .skills
            .fill(Pts(best.0.saturating_add(Pts::points(10).0)));
        if best < Pts::points(90) {
            assert!(swing::teaches(&content, &sim.world, creature).0 < Mult(5_000));
        }
    }
}

/// Six nights on the first creature of all, which took Fighting to 60: they end in
/// the thirties, for every skill a fight trains, live and away alike.
#[test]
fn nights_on_the_weakest_foe_end_in_the_thirties() {
    let content = content();
    let (rat, _) = content
        .creatures
        .find("large_rat")
        .unwrap_or_else(|| panic!("no rat"));
    let mut sim = Sim::new(content.clone(), 1);
    let mut away = sim.clone();
    for night in 1..=6 {
        assert!(fight(&mut sim, rat, 12 * HOUR));
        assert!(fight(&mut away, rat, 0));
        let gone = Command::Away {
            seconds: 12 * 3_600,
        };
        assert_eq!(away.apply_to(&gone, &mut Discard), Ok(()));
        let steps = u32::MAX;
        let caught_up = away.apply_to(&Command::CatchUp { steps }, &mut Discard);
        assert_eq!(caught_up, Ok(()));
        assert_eq!(sim.world.skills, away.world.skills, "night {night}");
    }
    for id in ["fighting", "swords", "shields"] {
        let level = sim.world.skill(skill(&content, id)).whole();
        assert!((10..=39).contains(&level), "{id}: {level}");
    }
    // Later still it is next to nothing, but something.
    let before = sim.world.skills.clone();
    assert!(fight(&mut sim, rat, 12 * HOUR));
    let fighting = usize::from(skill(&content, "fighting").0);
    let more = sim.world.skills[fighting].0 - before[fighting].0;
    assert!(more > 0 && more < Pts::points(1).0, "{more}");
}

/// A fighter whose weapon is new learns that from a weak foe, and no Fighting
/// by it.
#[test]
fn a_new_weapon_against_a_weak_foe_is_no_way_round() {
    let content = content();
    let (rat, _) = content
        .creatures
        .find("large_rat")
        .unwrap_or_else(|| panic!("no rat"));
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(60));
    let [fighting, swords] = ["fighting", "swords"].map(|id| skill(&content, id));
    sim.world.skills[usize::from(swords.0)] = Pts::points(1);
    assert!(fight(&mut sim, rat, 12 * HOUR));
    assert!(sim.world.skill(swords) > Pts::points(10));
    let more = sim.world.skill(fighting).0 - Pts::points(60).0;
    assert!(more < Pts::points(1).0 / 4, "{more}");
}

/// At every level from 1 to 99 some foe of a place that is open still teaches all
/// it can.
#[test]
fn some_foe_teaches_well_at_every_level() {
    let content = content();
    // The public files end with the first place.
    let whole = content.areas.len() > 1;
    for level in 1..=if whole { 99 } else { 30 } {
        let mut sim = Sim::new(content.clone(), 1);
        sim.world.skills.fill(Pts::points(level));
        let open = content.areas.iter();
        let open = open.filter(|(_, def)| sim.first_unmet(&def.requires).is_none());
        let mut foes = open.flat_map(|(_, def)| def.foes.iter().map(|&(c, _)| c));
        let well = |c: CreatureId| swing::teaches(&content, &sim.world, c).0 == Mult::ONE;
        assert!(foes.any(well), "nothing teaches well at {level}");
    }
}

/// Every fighter of a place's level learns more an hour from what the place has
/// than from the first creature of all, which taught as well once.
#[test]
fn moving_on_teaches_more_than_staying() {
    let Some(content) = fighter::content() else {
        return;
    };
    let (rat, _) = content
        .creatures
        .find("large_rat")
        .unwrap_or_else(|| panic!("no rat"));
    for who in &FIGHTERS[1..] {
        let learned = |creature: CreatureId| {
            let hours = (0..4).map(|seed| {
                let mut sim = armed(&content, who, seed);
                assert!(fight(&mut sim, creature, 4 * HOUR));
                let fighting = sim.world.skill(skill(&content, "fighting"));
                fighting.0 - Pts::points(who.0).0
            });
            hours.sum::<u32>()
        };
        let place = content.areas.find(who.1);
        let (_, place) = place.unwrap_or_else(|| panic!("no {}", who.1));
        let here = place.foes.iter().map(|&(c, _)| learned(c)).max();
        let share = learned(rat) * 100 / here.unwrap_or(0).max(1);
        let most = match who.0 {
            ..20 => 125,
            20..30 => 25,
            _ => 5,
        };
        assert!(share <= most, "at {}: {share}%", who.0);
    }
}

/// The skill an hour a page tells of a foe is what an hour of it brings, near
/// enough: for a fighter of each place's level, on every foe there and on the
/// weakest of all, corpses cut and rests included (ticket 0671).
#[test]
fn the_skill_an_hour_told_is_what_a_fight_brings() {
    let Some(content) = fighter::content() else {
        return;
    };
    let fighting = skill(&content, "fighting");
    let rat = content.creatures.find("large_rat");
    let (rat, _) = rat.unwrap_or_else(|| panic!("no rat"));
    let mut off = Vec::new();
    for who in &FIGHTERS {
        let place = content.areas.find(who.1);
        let (_, place) = place.unwrap_or_else(|| panic!("no {}", who.1));
        let here = place.foes.iter().map(|&(c, _)| c).filter(|&c| c != rat);
        for creature in here.chain([rat]) {
            let (mut told, mut came) = (0, 0);
            for seed in 0..4 {
                let mut sim = armed(&content, who, seed);
                // Deadly ones beat the character back: it gives them up.
                if rules::combat::cost(&sim, creature, None).is_none_or(|c| c >= 100) {
                    continue;
                }
                let hour = pace::an_hour(&sim, &[(creature, None, 1)]);
                let hour = hour.unwrap_or_else(|| panic!("no weapon")).0;
                let (skills, chars) = (sim.world.skills.clone(), sim.world.chars.clone());
                assert!(fight(&mut sim, creature, 0));
                for _ in 0..180 {
                    // Beaten back too often, it went for another.
                    let at = match &sim.world.activity {
                        Activity::Fighting(fight) => fight.pick,
                        _ => None,
                    };
                    if at != Some(creature) {
                        break;
                    }
                    let minute = Command::Advance { steps: HOUR / 60 };
                    assert_eq!(sim.apply_to(&minute, &mut Discard), Ok(()));
                    told += hour / 60;
                    came += sim.world.skill(fighting).0 - skills[usize::from(fighting.0)].0;
                    // The level stays, to weigh like with like.
                    sim.world.skills.clone_from(&skills);
                    sim.world.chars.clone_from(&chars);
                }
            }
            if came == 0 {
                continue;
            }
            let share = u64::from(told) * 100 / u64::from(came);
            println!("{} {}: {share}%", who.0, content.creatures.get(creature).id);
            if !(75..=133).contains(&share) {
                off.push(format!(
                    "at {}, {}: {share}% told",
                    who.0,
                    content.creatures.get(creature).id
                ));
            }
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// The skill an hour told holds for who steps back at 50 or at 90 wounds, within the same
/// margin (ticket 0757). One beaten back too often is sent back, so that its rests count.
#[test]
fn the_skill_an_hour_told_holds_at_every_line() {
    let Some(content) = fighter::content() else {
        return;
    };
    let fighting = skill(&content, "fighting");
    let mut off = Vec::new();
    for (who, line) in FIGHTERS.iter().flat_map(|who| [(who, 50), (who, 90)]) {
        let place = content.areas.find(who.1);
        let (_, place) = place.unwrap_or_else(|| panic!("no {}", who.1));
        for &(creature, _) in &place.foes {
            let (mut told, mut came) = (0, 0);
            for seed in 0..4 {
                let mut sim = armed(&content, who, seed);
                let chosen = sim.apply(&Command::Fight(FightCmd::StepBack(line)));
                assert!(chosen.is_ok(), "{chosen:?}");
                if rules::combat::cost(&sim, creature, None).is_none_or(|c| c >= 100) {
                    continue;
                }
                let hour = pace::an_hour(&sim, &[(creature, None, 1)]);
                let hour = hour.unwrap_or_else(|| panic!("no weapon")).0;
                let (skills, chars) = (sim.world.skills.clone(), sim.world.chars.clone());
                for _ in 0..180 {
                    let on = match &sim.world.activity {
                        Activity::Fighting(fight) => fight.pick == Some(creature),
                        Activity::Dead { .. } => true,
                        _ => false,
                    };
                    assert!(on || fight(&mut sim, creature, 0));
                    let minute = Command::Advance { steps: HOUR / 60 };
                    assert_eq!(sim.apply_to(&minute, &mut Discard), Ok(()));
                    told += hour / 60;
                    came += sim.world.skill(fighting).0 - skills[usize::from(fighting.0)].0;
                    sim.world.skills.clone_from(&skills);
                    sim.world.chars.clone_from(&chars);
                }
            }
            let share = u64::from(told) * 100 / u64::from(came.max(1));
            if told > 0 && !(75..=133).contains(&share) {
                let id = &content.creatures.get(creature).id;
                off.push(format!("at {}, {id}, from {line}: {share}% told", who.0));
            }
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// Every piece of work far below a good hand teaches it far less an hour than the best
/// it may do: whatever the skill and the kind of work, and however it was tuned. Left
/// out is what doesn't go by a level of its own: upgrades, which go by the thing's
/// quality, rounds, which last as long as something is due, and loads.
#[test]
fn old_work_teaches_a_good_hand_little() {
    let content = content();
    let mut all = Vec::new();
    for (&skill, actions) in &content.actions_of_skill {
        for level in [60, 80] {
            let mut sim = Sim::new(content.clone(), 1);
            sim.world.skills.fill(Pts::points(level));
            for thing in sim.world.bank.instances.values_mut() {
                thing.ql = Ql(level * Ql::SCALE);
            }
            let teaches = actions.iter().filter_map(|&action| {
                let def = content.actions.get(action);
                let by_hand = !matches!(
                    def.kind,
                    ActionKind::Improve | ActionKind::Tend | ActionKind::Burn | ActionKind::Grow
                );
                let open = def
                    .requires
                    .iter()
                    .all(|req| !matches!(req, Req::Skill(_, at) if *at > Pts::points(level)));
                let plan = sim.plan(action, None).ok().filter(|_| by_hand && open)?;
                Some((def.difficulty, plan.gain_per_hour.0, def.id.clone()))
            });
            let teaches: Vec<_> = teaches.filter(|&(_, hour, _)| hour > 0).collect();
            let best = teaches.iter().map(|&(_, hour, _)| hour).max();
            let easiest = teaches.iter().map(|&(difficulty, ..)| difficulty).min();
            // A skill with nothing old to do has nothing to say.
            let old = teaches.into_iter();
            let old = old.filter(|&(difficulty, ..)| difficulty <= Pts::points(level - 40));
            all.extend(old.map(|(difficulty, hour, id)| {
                let share = u64::from(hour) * 100 / u64::from(best.unwrap_or(1));
                // One just 40 levels below may stand beside little that is better.
                let most = if Some(difficulty) == easiest { 50 } else { 60 };
                (content.skills.get(skill).id.clone(), id, share, most)
            }));
        }
    }
    let over: Vec<_> = all
        .iter()
        .filter(|(.., share, most)| share > most)
        .collect();
    // What teaches a good hand more is in the private files.
    assert!(over.is_empty() || !game::has_private_files(), "{over:?}");
    if content.areas.len() > 1 {
        let skills: std::collections::BTreeSet<_> = all.iter().map(|(s, ..)| s).collect();
        assert!(skills.len() > 25, "{skills:?}");
    }
}

/// Ten lessons (ticket 0698) bring a fifth more of every skill work raises,
/// whatever its kind: fields, animals, building and upgrades as well.
#[test]
fn lessons_count_in_every_kind_of_work() {
    let content = content();
    let mut start = Sim::new(content.clone(), 3);
    for cheat in [
        "cheat_farm",
        "cheat_ranch",
        "cheat_goods",
        "cheat_homestead",
    ] {
        for command in game::shell::cheats::commands(&start, cheat) {
            let _ = start.apply(&command);
        }
    }
    start.world.skills.fill(Pts::points(55));
    let mut worked = std::collections::BTreeSet::new();
    for (&skill, actions) in &content.actions_of_skill {
        let raised = |action, n: u32| {
            let mut sim = start.clone();
            let taught = content.skills.iter().map(|(id, _)| (id, n));
            sim.world.lessons.learned.extend(taught.filter(|_| n > 0));
            // An upgrade needs a thing it can be done to.
            let things = start.world.bank.instances.keys().copied().map(Some);
            let until = rules::state::Until::Forever;
            let work = |target| Command::Start {
                action,
                target,
                until,
            };
            let mut works = [None].into_iter().chain(things).map(work);
            works.find(|work| sim.apply(work).is_ok())?;
            let was = sim.world.skill(skill);
            let mut sum = 0;
            for _ in 0..120 {
                sim.apply_to(&Command::Advance { steps: 600 }, &mut Discard)
                    .ok()?;
                sum += sim.world.skill(skill).0 - was.0;
                sim.world.skills.clone_from(&start.world.skills);
            }
            Some(sum).filter(|&sum| sum > 1_000)
        };
        for &action in actions {
            let def = content.actions.get(action);
            let new = !worked.contains(&(skill, format!("{:?}", def.kind)));
            let Some(bare) = new.then(|| raised(action, 0)).flatten() else {
                continue;
            };
            let taught = raised(action, 10).unwrap_or(0);
            let off = taught.abs_diff(bare * 6 / 5);
            assert!(off <= 121, "{}: {bare}, {taught}", def.id);
            worked.insert((skill, format!("{:?}", def.kind)));
        }
    }
    println!("{} kinds of work", worked.len());
    if content.areas.len() > 1 {
        let kinds: std::collections::BTreeSet<_> = worked.iter().map(|(_, k)| &k[..]).collect();
        for kind in ["Gather", "Make", "Improve", "Build", "Tend"] {
            assert!(kinds.contains(kind), "{kind}: {kinds:?}");
        }
        let skills: Vec<_> = worked.iter().map(|w| &content.skills.get(w.0).id).collect();
        for skill in ["farming", "ranching", "roadbuilding"] {
            assert!(skills.iter().any(|s| *s == skill), "{skill}: {skills:?}");
        }
    }
}

/// Every piece of work that teaches still does just below 100, however sure or quick
/// it is, and nothing does at 100 (ticket 0736: from 99.95 on, all of it taught nothing).
#[test]
fn work_teaches_all_the_way_to_100() {
    let content = content();
    let core = &content.tuning.core;
    let mut seen = 0;
    for (_, def) in content.actions.iter() {
        if def.base_gain == Pts::ZERO {
            continue;
        }
        seen += 1;
        for chance in [1, 500_000_000, 1_000_000_000].map(Chance) {
            let gain = |skill: Pts| {
                let basis = Basis {
                    base_gain: def.base_gain,
                    // The quickest hands and tools there could be.
                    steps: (def.time / 10).max(1),
                    skill,
                    fail_gain: Mult(5_000),
                    lesson: Lesson::Work(def.difficulty),
                };
                [true, false].map(|well| gain::per_attempt(core, &basis, chance, well, &[]))
            };
            for skill in [99_000_000, 99_949_999, 99_950_001, 99_999_999] {
                assert!(
                    gain(Pts(skill)).iter().all(|&g| g > Pts::ZERO),
                    "{}",
                    def.id
                );
            }
            assert_eq!(gain(Pts::MAX), [Pts::ZERO; 2], "{}", def.id);
        }
    }
    assert!(seen > 20, "{seen}");
}

/// Birch trees alone take Woodcutting over the last step to 100, and no further.
#[test]
fn a_skill_reaches_100_by_its_own_work() {
    let content = content();
    let woodcutting = skill(&content, "woodcutting");
    let birch = content.actions.find("fell_birch");
    let (birch, def) = birch.unwrap_or_else(|| panic!("no birch"));
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills[usize::from(woodcutting.0)] = Pts(99_999_000);
    let start = Command::Start {
        action: birch,
        target: None,
        until: Until::Forever,
    };
    assert_eq!(sim.apply_to(&start, &mut Discard), Ok(()), "{}", def.id);
    let mut hours = 0;
    while sim.world.skill(woodcutting) < Pts::MAX {
        hours += 1;
        assert!(hours < 24, "at {:?}", sim.world.skill(woodcutting));
        let hour = Command::Advance { steps: HOUR };
        assert_eq!(sim.apply_to(&hour, &mut Discard), Ok(()));
    }
    println!("the last thousandth: {hours} hours of {}", def.id);
}
