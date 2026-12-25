//! Focus (ticket 0396): it starts empty with each foe, fills while the foe is
//! near and at no other time, makes aim and damage better by its share, and
//! what a kill is said to take counts it.

use std::sync::Arc;

use rules::combat::volley::Volley;
use rules::combat::{self, CombatEvent, Fight, FightCmd, FightDto, Foe, focus, swing};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::state::Activity;
use rules::units::{Wounds, apply_mults};
use rules::{AreaId, Chance, Command, CreatureId, Event, Mult, Pts, Sim, Sink, Steps};
use shuyi_core::TurnRules;
use shuyi_core::timer::Countdown;

const SECOND: u32 = 60;

/// A foe that lives long and hardly strikes.
const POST: &str = r#"(
    creatures: [(id: "post", wounds_max: "400", attack: "1", defense: "1", swing: "9s", damage: ("0.1", "0.2"),
                 kind: Crush, loot: "rat", respawn: "10s", icon: "post")],
    areas: [(id: "yard", foes: [("post", 1)], icon: "yard")],
    text: {"creature.post": "Post", "area.yard": "The yard"},
)"#;

/// The tiny content with the post, and with `focus` in its tuning.
fn content(focus: &str) -> Arc<Content> {
    let tiny = TINY.replace("flee_at: \"70\"", &format!("flee_at: \"70\"{focus}"));
    let files = [("tiny.ron", tiny.as_str()), ("post.ron", POST)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

const FOCUS: &str = r#", focus: ("60s", "15%")"#;

struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All(Vec::new());
    let passed = sim.apply_to(&Command::Advance { steps }, &mut all);
    assert_eq!(passed, Ok(()));
    all.0
}

fn post(sim: &Sim) -> (AreaId, CreatureId) {
    let content = &sim.content;
    let there = content.areas.names.get("yard");
    let there = there.zip(content.creatures.names.get("post"));
    there.unwrap_or_else(|| panic!("no post"))
}

/// A world at the post on `content`.
fn at_the_post(content: Arc<Content>) -> Sim {
    let mut sim = Sim::new(content, 7);
    let (area, creature) = post(&sim);
    let creature = Some(creature);
    let engage = Command::Fight(FightCmd::Engage { area, creature });
    let begun = sim.apply(&engage);
    assert!(begun.is_ok(), "{begun:?}");
    sim
}

fn fight(sim: &Sim) -> &Fight {
    match &sim.world.activity {
        Activity::Fighting(fight) => fight,
        other => panic!("{other:?}"),
    }
}

fn gives(sim: &Sim) -> Mult {
    focus::gives(&sim.content, fight(sim))
}

#[test]
fn it_fills_in_a_minute_and_starts_again_with_each_foe() {
    let mut sim = at_the_post(content(FOCUS));
    assert_eq!(gives(&sim), Mult::ZERO);
    advance(&mut sim, 20 * SECOND);
    assert_eq!(gives(&sim), Mult(500));
    advance(&mut sim, 10 * SECOND);
    assert_eq!(gives(&sim), Mult(750));
    advance(&mut sim, 30 * SECOND);
    assert_eq!(gives(&sim), Mult(1_500));
    // Full, it stays so for as long as the foe stands.
    let mut full = 0;
    loop {
        let events = advance(&mut sim, SECOND);
        let killed = |e: &Event| matches!(e, Event::Combat(CombatEvent::Killed { .. }));
        if events.iter().any(killed) {
            break;
        }
        full += 1;
        assert_eq!(gives(&sim), Mult(1_500));
    }
    assert!(full > 60, "a post stood only {full} s more");
    while fight(&sim).foe.is_none() {
        advance(&mut sim, 1);
    }
    assert_eq!(gives(&sim), Mult::ZERO);
}

#[test]
fn a_foe_on_its_way_and_a_rest_fill_nothing() {
    let mut sim = at_the_post(content(FOCUS));
    let on_its_way = |sim: &mut Sim, volley| {
        let Activity::Fighting(fight) = &mut sim.world.activity else {
            panic!("no fight");
        };
        fight.volley = volley;
    };
    let far = Countdown::new(1_000);
    let volley = Volley {
        reach: far,
        draw: far,
    };
    on_its_way(&mut sim, Some(volley));
    advance(&mut sim, 900);
    assert_eq!(gives(&sim), Mult::ZERO);
    on_its_way(&mut sim, None);
    advance(&mut sim, 20 * SECOND);
    assert_eq!(gives(&sim), Mult(500));
    // No foe stands: it stays where it was.
    let Activity::Fighting(fight) = &mut sim.world.activity else {
        panic!("no fight");
    };
    fight.foe = None;
    fight.resting = true;
    fight.between = Countdown::new(1_000);
    advance(&mut sim, 900);
    assert_eq!(gives(&sim), Mult(500));
}

/// The character's swing at the post's fight, as it would fall now.
fn swing_now(sim: &Sim) -> swing::Swing {
    let Some(foe) = &fight(sim).foe else {
        panic!("no foe");
    };
    let Some((swing, ..)) = swing::character(&sim.content, &sim.world, foe) else {
        panic!("no weapon");
    };
    focus::sharpen(&sim.content, fight(sim), swing)
}

#[test]
fn a_swing_with_focus_golden() {
    let mut sim = at_the_post(content(FOCUS));
    let fresh = swing_now(&sim);
    assert_eq!(fresh.eff, Pts(3_100_000));
    assert_eq!(fresh.hit, Chance(525_200_000));
    assert_eq!(fresh.mults.len(), 3);
    let Activity::Fighting(f) = &mut sim.world.activity else {
        panic!("no fight");
    };
    f.focus.as_mut().unwrap().advance(60 * SECOND);
    let full = swing_now(&sim);
    // 3.1 x 1.15, against 1: 50% + 48% x 2.565 / 40
    assert_eq!(full.eff, Pts(3_565_000));
    assert_eq!(full.hit, Chance(530_780_000));
    assert_eq!(full.mults.last(), Some(&Mult(11_500)));
    assert_eq!((full.damage, full.steps), (fresh.damage, fresh.steps));
}

#[test]
fn no_focus_in_the_tuning_changes_nothing() {
    let mut sim = at_the_post(content(""));
    assert_eq!(fight(&sim).focus, None);
    advance(&mut sim, 90 * SECOND);
    assert_eq!(gives(&sim), Mult::ZERO);
    assert_eq!(swing_now(&sim).mults.len(), 3);
}

#[test]
fn a_focus_that_takes_no_time_is_a_mistake() {
    let tiny = TINY.replace("flee_at: \"70\"", r#"flee_at: "70", focus: ("0s", "15%")"#);
    let file = ContentFile {
        path: "tiny.ron",
        text: &tiny,
    };
    assert!(Content::build(&[file]).is_err());
}

#[test]
fn a_fight_saved_before_focus_goes_on_and_has_it_at_the_next_foe() {
    let content = content(FOCUS);
    let mut sim = at_the_post(content.clone());
    advance(&mut sim, 5 * SECOND);
    let Activity::Fighting(f) = &mut sim.world.activity else {
        panic!("no fight");
    };
    f.focus = None;
    let dto = f.to_dto(&content);
    let text = ron::to_string(&dto).unwrap();
    assert!(!text.contains("focus"), "{text}");
    let back: FightDto = ron::from_str(&text).unwrap();
    assert_eq!(back, dto);
    let mut foes = 1;
    while foes < 2 {
        for e in advance(&mut sim, SECOND) {
            foes += u32::from(matches!(e, Event::Combat(CombatEvent::Spawned { .. })));
        }
        assert!(foes > 1 || gives(&sim) == Mult::ZERO);
    }
    assert!(fight(&sim).focus.is_some());
}

/// The wounds a post is dealt in a second while one stands, over a day.
fn dealt(content: &Arc<Content>) -> u64 {
    let mut sim = at_the_post(content.clone());
    // No skill rises, so every kill is like the first.
    let (mut wounds, mut near) = (0, 0);
    let skills = sim.world.skills.clone();
    for _ in 0..24 * 3_600 {
        near += u64::from(fight(&sim).foe.is_some());
        for e in advance(&mut sim, SECOND) {
            if let Event::Combat(CombatEvent::Swung { damage, .. }) = e {
                wounds += u64::from(damage.0);
            }
        }
        sim.world.skills.clone_from(&skills);
    }
    wounds / near
}

#[test]
fn what_a_kill_is_said_to_take_counts_focus() {
    let (with, without) = (content(FOCUS), content(""));
    // In thousandths.
    let played = dealt(&with) * 1_000 / dealt(&without);
    let said = |content: &Arc<Content>| {
        let sim = at_the_post(content.clone());
        let foe = Foe {
            swing: Countdown::new(1),
            prefix: None,
            wounds: Wounds::ZERO,
            creature: post(&sim).1,
        };
        let (swing, ..) = swing::character(content, &sim.world, &foe).unwrap();
        let health = combat::health(content, &foe);
        let swing = focus::average(content, swing, health);
        apply_mults(swing.hit.0.into(), &swing.mults)
    };
    let said = said(&with) * 1_000 / said(&without);
    assert!(said.abs_diff(played) < 35, "{said} but {played}");
    assert!(said > 1_100, "{said}");
}

#[test]
fn a_day_is_the_same_however_it_is_split() {
    let mut whole = at_the_post(content(FOCUS));
    let mut split = whole.clone();
    let hours = Steps::secs(6 * 3_600).clamp_u32();
    advance(&mut whole, hours);
    for _ in 0..hours / 997 {
        advance(&mut split, 997);
    }
    advance(&mut split, hours % 997);
    assert_eq!(whole.hash(), split.hash());
}
