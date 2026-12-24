//! A foe's condition, its prefix, and how quick it is (tickets 0310): its
//! `SwingSpeed` counts from the first swing on, live and away.

use std::sync::Arc;

use rules::combat::{CombatEvent, FightCmd, swing};
use rules::content::fixtures::TINY;
use rules::content::{Content, ContentFile};
use rules::state::Activity;
use rules::{AreaId, Command, Event, Sim, Sink};
use shuyi_core::TurnRules;

struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

/// The tiny content, every rat in a condition that changes `by`.
fn content(by: &str) -> Arc<Content> {
    let hardy = r#"weight: 20, mods: [(target: Defense, op: Pct("20%"))]"#;
    assert!(TINY.contains(hardy));
    let quick = format!(r#"weight: 20, mods: [(target: SwingSpeed, op: Pct("{by}"))]"#);
    let text = TINY
        .replace(hardy, &quick)
        .replace("plain_weight: 60", "plain_weight: 0");
    let file = ContentFile {
        path: "quick.ron",
        text: &text,
    };
    Arc::new(Content::build(&[file]).unwrap_or_else(|e| panic!("{e:#?}")))
}

/// A world fighting on `content`.
fn fighting(content: Arc<Content>) -> Sim {
    let rat = content.creatures.names.get("large_rat");
    let mut sim = Sim::new(content, 7);
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: rat,
    });
    let begun = sim.apply(&engage);
    assert!(begun.is_ok(), "{begun:?}");
    sim
}

/// The length of the swing of the foe standing in `sim`.
fn foes_swing(sim: &Sim) -> u32 {
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("no fight");
    };
    let Some(foe) = &fight.foe else {
        panic!("no foe");
    };
    assert!(foe.prefix.is_some(), "a plain rat");
    let planned = swing::foe(&sim.content, &sim.world, foe).steps;
    assert_eq!(foe.swing.length(), planned);
    planned
}

#[test]
fn a_condition_makes_a_foes_swing_quicker_or_slower() {
    // A rat's is 144 steps: a fifth more of them in the time, or a tenth longer.
    assert_eq!(foes_swing(&fighting(content("0%"))), 144);
    assert_eq!(foes_swing(&fighting(content("-20%"))), 120);
    assert_eq!(foes_swing(&fighting(content("10%"))), 158);
}

#[test]
fn a_quicker_foe_strikes_at_its_own_beat_from_the_first_blow_on() {
    let mut sim = fighting(content("-20%"));
    let mut blows = Vec::new();
    for step in 1..=500 {
        let mut all = All(Vec::new());
        let passed = sim.apply_to(&Command::Advance { steps: 1 }, &mut all);
        assert_eq!(passed, Ok(()));
        for e in all.0 {
            match e {
                Event::Combat(CombatEvent::Struck { .. }) => blows.push(step),
                Event::Combat(CombatEvent::Killed { .. }) => panic!("it fell: {blows:?}"),
                _ => {}
            }
        }
    }
    assert_eq!(blows, [120, 240, 360, 480]);
}

#[test]
fn a_night_among_quicker_foes_is_the_same_live_and_away() {
    let mut live = fighting(content("-20%"));
    let mut away = live.clone();
    let seconds = 6 * 3_600;
    for _ in 0..seconds / 10 {
        assert!(live.apply(&Command::Advance { steps: 600 }).is_ok());
    }
    assert!(away.apply(&Command::Away { seconds }).is_ok());
    while away.world.away.is_some() {
        assert!(away.apply(&Command::CatchUp { steps: 100_000 }).is_ok());
    }
    assert_eq!(live.hash(), away.hash());
}
