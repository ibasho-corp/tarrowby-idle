//! Traps (ticket 0737): what each kind does as a fight starts, one a fight, for which
//! foes, what is left when they run out, and the same world live, away and saved.

use std::sync::Arc;

use rules::combat::threat::{Threat, standing, threat, trapped};
use rules::combat::{self, CombatEvent, FightCmd, health, pace, trap};
use rules::command::Holding;
use rules::content::fixtures::{FOOD, HUNT, TINY};
use rules::content::kinds::item::TrapDef;
use rules::content::{ContentFile, taken};
use rules::hunt::uniques::Here;
use rules::in_use::{InUse, Role};
use rules::state::Activity;
use rules::units::Wounds;
use rules::{AreaId, Command, Content, Event, ItemId, Mult, Pts, Ql, Refusal, Sim, Sink};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const TRAPS: &str = r#"(
    items: [
        (id: "spikes", stack: true, weight: "1kg", value: "0.10c", icon: "spikes", trap: Takes("10%")),
        (id: "jaws", stack: true, weight: "1kg", value: "0.10c", icon: "jaws", trap: Slows("20%")),
        (id: "net", stack: true, weight: "1kg", value: "0.10c", icon: "net", trap: Misses(3)),
    ],
    text: {
        "item.spikes": "Spikes", "item.spikes.about": "A trap.",
        "item.jaws": "Jaws", "item.jaws.about": "A trap.",
        "item.net": "Net", "item.net.about": "A trap.",
    },
)"#;
const HOUR: u32 = 60 * 60 * 60;

#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn content() -> Arc<Content> {
    let files = [("tiny.ron", TINY), ("hunt.ron", HUNT), ("food.ron", FOOD)];
    let files = files.into_iter().chain([("traps.ron", TRAPS)]);
    let files: Vec<_> = files
        .map(|(path, text)| ContentFile { path, text })
        .collect();
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let id = sim.content.items.names.get(id);
    id.unwrap_or_else(|| panic!("no such item"))
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut all = All::default();
    assert_eq!(sim.apply_to(command, &mut all), Ok(()), "{command:?}");
    all.0
}

/// A world of `level` with `count` of `kind` of quality `ql`, the trap set for every foe.
fn setter(level: u32, (kind, count, ql): (&str, u32, u32)) -> Sim {
    let content = content();
    let mut sim = Sim::new(content.clone(), 7);
    sim.world.skills.fill(Pts::points(level));
    let trap = item(&sim, kind);
    sim.world.grant(&content, trap, count, Ql(ql * Ql::SCALE));
    run(&mut sim, &Command::Fight(FightCmd::Trap(Some(trap))));
    sim
}

fn wood(sim: &Sim) -> AreaId {
    let wood = sim.content.areas.names.get("wood");
    wood.unwrap_or_else(|| panic!("no wood"))
}

fn engage(sim: &mut Sim, foe: &str) -> Vec<Event> {
    let fight = FightCmd::Engage {
        area: wood(sim),
        creature: sim.content.creatures.names.get(foe),
    };
    run(sim, &Command::Fight(fight))
}

fn fight(sim: &Sim) -> &combat::Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("not fighting: {other:?}"),
    }
}

fn count(events: &[Event], of: impl Fn(&CombatEvent) -> bool) -> u64 {
    let of = |e: &&Event| matches!(e, Event::Combat(e) if of(e));
    events.iter().filter(of).count() as u64
}

fn used(events: &[Event]) -> u64 {
    count(events, |e| matches!(e, CombatEvent::Trapped { .. }))
}

fn came(events: &[Event]) -> u64 {
    count(events, |e| matches!(e, CombatEvent::Spawned { .. }))
}

#[test]
fn quality_makes_a_trap_do_more() {
    let does = |def, ql: u32| trap::does(def, Ql(ql * Ql::SCALE));
    let takes = TrapDef::Takes(Mult(1_000));
    assert_eq!(does(takes, 50), takes);
    assert_eq!(does(takes, 100), TrapDef::Takes(Mult(1_500)));
    // 30% is the most.
    let takes = TrapDef::Takes(Mult(2_000));
    assert_eq!(does(takes, 90), TrapDef::Takes(Mult(2_800)));
    assert_eq!(does(takes, 100), TrapDef::Takes(Mult(3_000)));
    let takes = TrapDef::Takes(Mult(2_400));
    assert_eq!(does(takes, 90), TrapDef::Takes(Mult(3_000)));
    let slows = TrapDef::Slows(Mult(2_000));
    assert_eq!(does(slows, 0), TrapDef::Slows(Mult(1_000)));
    assert_eq!(does(slows, 90), TrapDef::Slows(Mult(2_800)));
    let misses = [1, 50, 84, 100].map(|ql| does(TrapDef::Misses(3), ql));
    assert_eq!(misses, [1, 3, 4, 4].map(TrapDef::Misses));
    assert_eq!(does(TrapDef::Misses(1), 1), TrapDef::Misses(1));
}

#[test]
fn spikes_wound_the_creature_and_never_kill_it() {
    let mut sim = setter(20, ("spikes", 5, 50));
    let events = engage(&mut sim, "boar");
    assert_eq!((used(&events), held(&sim, "spikes")), (1, 4));
    let foe = fight(&sim).foe.as_ref().unwrap();
    // A tenth of the boar's 30.
    assert_eq!(foe.wounds.0, 30_000);
    // What says what it does to a creature says the same.
    let does = trap::does(TrapDef::Takes(Mult(1_000)), Ql(50 * Ql::SCALE));
    let to = trap::to(&sim.content, does, (foe.creature, foe.prefix));
    assert_eq!(to, TrapDef::Wounds(Ql(30_000)));
    // Of a great beast spikes take ten times less: 1.5% of its 650.
    let mut sim = setter(20, ("spikes", 5, 100));
    beast(&mut sim);
    engage(&mut sim, "old_boar");
    let foe = fight(&sim).foe.as_ref().unwrap();
    assert_eq!(foe.wounds.0, 97_500);
}

#[test]
fn jaws_make_every_swing_of_the_creature_longer() {
    let mut sim = setter(5, ("jaws", 1, 50));
    engage(&mut sim, "boar");
    let slow = 156 + 31;
    assert_eq!(fight(&sim).foe.as_ref().unwrap().swing.length(), slow);
    let mut swings = 0;
    while fight(&sim).foe.is_some() && swings < 3 {
        let events = run(&mut sim, &Command::Advance { steps: 1 });
        if count(&events, |e| matches!(e, CombatEvent::Struck { .. })) > 0
            && let Some(foe) = &fight(&sim).foe
        {
            assert_eq!(foe.swing.length(), slow);
            swings += 1;
        }
    }
    assert!(swings > 1, "it swung {swings} times");
    // The next foe is in none: that was the only one.
    while fight(&sim).foe.is_some() {
        run(&mut sim, &Command::Advance { steps: 1 });
    }
    while fight(&sim).foe.is_none() {
        run(&mut sim, &Command::Advance { steps: 1 });
    }
    assert_eq!(fight(&sim).trap, None);
}

#[test]
fn a_net_makes_the_first_attacks_miss() {
    for seed in 0..20 {
        let mut sim = setter(2, ("net", 1, 50));
        sim.world.rng = rules::state::World::new(seed).rng;
        beast(&mut sim);
        engage(&mut sim, "old_boar");
        let mut struck = Vec::new();
        while struck.len() < 12 {
            for event in run(&mut sim, &Command::Advance { steps: 10 }) {
                if let Event::Combat(CombatEvent::Struck { hit, .. }) = event {
                    struck.push(hit);
                }
            }
        }
        assert_eq!(struck[..3], [false; 3], "seed {seed}");
    }
}

#[test]
fn each_foe_takes_one_until_they_are_gone_and_the_fights_go_on() {
    let mut sim = setter(30, ("spikes", 12, 50));
    let mut events = engage(&mut sim, "hare");
    events.extend(run(&mut sim, &Command::Advance { steps: 600 }));
    assert_eq!(used(&events), came(&events));
    assert_eq!(held(&sim, "spikes"), 12 - came(&events));
    events.extend(run(&mut sim, &Command::Advance { steps: HOUR }));
    assert_eq!((used(&events), held(&sim, "spikes")), (12, 0));
    let out = |e: &CombatEvent| matches!(e, CombatEvent::NoTraps { .. });
    assert_eq!(count(&events, out), 1);
    assert!(came(&events) > 20, "it goes on");
    // The kind stays set: more of them are used as they come.
    let more = item(&sim, "spikes");
    let content = sim.content.clone();
    sim.world.grant(&content, more, 3, Ql(500_000));
    let events = run(&mut sim, &Command::Advance { steps: HOUR / 4 });
    assert_eq!(used(&events), 3);
}

#[test]
fn a_trap_is_only_used_for_a_foe_as_strong_as_the_setting_says() {
    let mut seen = Vec::new();
    for (level, foe) in [2, 5, 12, 40, 90]
        .into_iter()
        .flat_map(|level| ["boar", "old_boar"].map(|foe| (level, foe)))
    {
        for from in Threat::ALL {
            let mut sim = setter(level, ("net", 9, 50));
            beast(&mut sim);
            run(&mut sim, &Command::Fight(FightCmd::TrapFrom(from)));
            let events = engage(&mut sim, foe);
            let there = fight(&sim).foe.as_ref().unwrap();
            let is = threat(&sim, there.creature, there.prefix).unwrap();
            let used = used(&events) == 1;
            assert_eq!(used, is >= from, "{level}, {foe}: {is:?}, {from:?}");
            seen.push(is);
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert!(seen.len() > 2, "{seen:?}");
}

/// The rating counts the trap that would be used, and the setting never does: a foe it
/// makes less of a threat is met with one all the same, and is told so while it stands.
#[test]
fn the_rating_counts_the_trap_and_the_setting_does_not() {
    let mut less = 0;
    for kind in ["spikes", "jaws", "net"] {
        for level in 1..40 {
            let mut sim = setter(level, (kind, 9, 90));
            let boar = sim.content.creatures.names.get("boar").unwrap();
            let bare = threat(&sim, boar, None).unwrap();
            let rated = trapped(&sim, boar, None).unwrap();
            assert!(rated <= bare, "{kind} at {level}");
            run(&mut sim, &Command::Fight(FightCmd::TrapFrom(bare)));
            assert_eq!(trapped(&sim, boar, None), Some(rated), "{kind} at {level}");
            if bare < Threat::Deadly {
                let more = Threat::ALL[bare as usize + 1];
                run(&mut sim, &Command::Fight(FightCmd::TrapFrom(more)));
                assert_eq!(trapped(&sim, boar, None), Some(bare), "none is used");
                run(&mut sim, &Command::Fight(FightCmd::TrapFrom(bare)));
            }
            if rated == bare {
                continue;
            }
            less += 1;
            assert_eq!(used(&engage(&mut sim, "boar")), 1, "{kind} at {level}");
            if fight(&sim).foe.as_ref().unwrap().prefix.is_none() {
                assert_eq!(
                    standing(&sim, fight(&sim)),
                    Some(rated),
                    "{kind} at {level}"
                );
                // A net it has torn through made it that all the same.
                run(&mut sim, &Command::Fight(FightCmd::Trap(None)));
                assert_eq!(
                    standing(&sim, fight(&sim)),
                    Some(rated),
                    "{kind} at {level}"
                );
            }
        }
    }
    assert!(less > 2, "{less}");
}

/// A few traps count for as long as they last, and no longer.
#[test]
fn the_skill_an_hour_counts_the_traps_there_are() {
    let hour = |count: u32| {
        let sim = setter(5, ("jaws", count, 90));
        let boar = sim.content.creatures.names.get("boar").unwrap();
        pace::an_hour(&sim, &[(boar, None, 1)]).unwrap()
    };
    let [one, few, many, more] = [1, 5, 9_000, 9_999].map(hour);
    let mut sim = setter(5, ("jaws", 1, 90));
    run(&mut sim, &Command::Fight(FightCmd::Trap(None)));
    let boar = sim.content.creatures.names.get("boar").unwrap();
    let none = pace::an_hour(&sim, &[(boar, None, 1)]).unwrap();
    assert!(
        none < one && one < few && few < many,
        "{none:?} {one:?} {few:?} {many:?}"
    );
    assert_eq!(many, more);
}

#[test]
fn a_locked_stack_is_kept_and_only_a_trap_can_be_set() {
    let mut sim = setter(20, ("spikes", 5, 50));
    for stack in sim.world.bank.stacks.values_mut() {
        stack.locked = true;
    }
    assert_eq!(used(&engage(&mut sim, "boar")), 0);
    assert_eq!(trap::left(&sim.world), 0);
    let wrong = Command::Fight(FightCmd::Trap(Some(item(&sim, "hide"))));
    assert_eq!(sim.apply(&wrong), Err(Refusal::Unknown));
    run(&mut sim, &Command::Fight(FightCmd::Trap(None)));
    assert_eq!(sim.world.hunt.traps.item, None);
}

#[test]
fn the_trap_set_counts_as_in_use() {
    let sim = setter(20, ("spikes", 5, 50));
    let (key, _) = trap::next(&sim.world).unwrap();
    let used = InUse::of(&sim);
    assert_eq!(used.about(Holding::Stack(key)).used, [Role::Trap]);
    assert_eq!(Role::from_id(&sim.content, "trap"), Some(Role::Trap));
    assert!(taken::used_by_itself(&sim.content, key.item));
    let mut sim = sim;
    run(&mut sim, &Command::Fight(FightCmd::Trap(None)));
    assert!(!InUse::of(&sim).uses(Holding::Stack(key)));
}

/// The wood's great beast is there.
fn beast(sim: &mut Sim) {
    let old_boar = sim.content.creatures.names.get("old_boar");
    let here = Here {
        creature: old_boar.unwrap_or_else(|| panic!("no old boar")),
        area: wood(sim),
        leaves_at: sim.world.now.plus(72 * 216_000),
    };
    sim.world.hunt.beasts.entry(here.creature).or_default().last = 1;
    let uniques = &mut sim.world.hunt.uniques;
    (uniques.shown, uniques.here) = (1, Some(here));
}

#[test]
fn a_hurt_great_beast_is_met_with_a_trap_only_after_a_rest() {
    let mut sim = setter(20, ("spikes", 50, 50));
    beast(&mut sim);
    assert_eq!(used(&engage(&mut sim, "old_boar")), 1);
    // Its wounds are kept from its first swing on.
    run(&mut sim, &Command::Advance { steps: 600 });
    run(&mut sim, &Command::Fight(FightCmd::Flee));
    run(&mut sim, &Command::Advance { steps: 1_200 });
    assert_eq!(used(&engage(&mut sim, "old_boar")), 0);
}

/// Spikes leave a beast that a rest let come back nearly beaten its last point.
#[test]
fn spikes_leave_a_worn_down_great_beast_its_last_point() {
    // What it has left as it comes, and what the spikes leave it.
    let point = Wounds::SCALE;
    for (left, stays) in [(5 * point, point), (point, point), (point / 2, point / 2)] {
        let mut sim = setter(20, ("spikes", 50, 100));
        beast(&mut sim);
        engage(&mut sim, "old_boar");
        let health = fight(&sim)
            .foe
            .as_ref()
            .map(|foe| health(&sim.content, foe));
        let health = health.unwrap_or_else(|| panic!("no foe"));
        let old_boar = sim.content.creatures.names.get("old_boar").unwrap();
        let now = sim.world.now;
        let kept = sim.world.hunt.beasts.entry(old_boar).or_default();
        (kept.wounds, kept.left_at) = (health.less(Wounds(left)), now);
        let Activity::Fighting(bout) = &mut sim.world.activity else {
            panic!("no fight");
        };
        (bout.foe, bout.volley, bout.resting) = (None, None, true);
        bout.between = Countdown::new(1);
        let mut away = sim.clone();
        assert_eq!(used(&run(&mut sim, &Command::Advance { steps: 1 })), 1);
        let foe = fight(&sim).foe.as_ref().unwrap();
        // A step of the rest healed it by a hair.
        let has = health.less(foe.wounds).0;
        assert!((stays..stays + 100).contains(&has), "{left}: {has}");
        run(&mut sim, &Command::Advance { steps: 59 });
        catch_up(&mut away, 1, 60);
        assert_eq!(away.world.activity, sim.world.activity, "{left} left");
    }
}

fn catch_up(sim: &mut Sim, seconds: u32, steps: u32) {
    run(
        sim,
        &Command::Away {
            seconds: seconds.into(),
        },
    );
    while sim.world.away.is_some() {
        run(sim, &Command::CatchUp { steps });
    }
}

#[test]
fn hours_with_traps_are_the_same_live_and_away_and_saved() {
    for (kind, from) in [
        ("spikes", Threat::Easy),
        ("jaws", Threat::Fair),
        ("net", Threat::Fair),
    ] {
        let mut live = setter(8, (kind, 60, 40));
        run(&mut live, &Command::Fight(FightCmd::TrapFrom(from)));
        engage(&mut live, "boar");
        let (mut away, mut split) = (live.clone(), live.clone());
        let mut spent = 0;
        for _ in 0..240 {
            spent += used(&run(&mut live, &Command::Advance { steps: HOUR / 120 }));
            split = loaded(&save_text(&split));
            run(&mut split, &Command::Advance { steps: HOUR / 120 });
        }
        catch_up(&mut away, 2 * 3_600, 7_777);
        assert!(spent > 0, "{kind}: none used");
        assert_eq!(held(&live, kind), held(&away, kind), "{kind}");
        assert_eq!(live.world.activity, away.world.activity, "{kind}");
        assert_eq!(live.world.skills, away.world.skills, "{kind}");
        assert_eq!(live.hash(), split.hash(), "{kind}");
    }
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
    let back = rules::save::from_text(content(), text);
    let (back, _, notes) = back.unwrap_or_else(|e| panic!("{e:?}"));
    assert!(!notes.stopped);
    back
}

#[test]
fn a_save_from_before_traps_loads_with_none_set() {
    let mut sim = setter(20, ("net", 5, 50));
    run(&mut sim, &Command::Fight(FightCmd::TrapFrom(Threat::Hard)));
    let with = save_text(&sim);
    assert!(with.contains(r#"trap:"net",trap_from:"hard""#), "{with}");
    assert_eq!(loaded(&with).world, sim.world);
    let old = with.replacen(r#"trap:"net",trap_from:"hard","#, "", 1);
    assert_ne!(old, with);
    let back = loaded(&old);
    assert_eq!(back.world.hunt.traps, trap::Traps::default());
    assert_eq!(held(&back, "net"), 5);
    // A world that never set one is saved as it was.
    let new = save_text(&Sim::new(content(), 1));
    assert!(!new.contains("trap"), "{new}");
}
