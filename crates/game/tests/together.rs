//! Camps, great beasts, focus, bows and what is drunk in one world, in the
//! game's own content: what each does while another is under way, and that a
//! night of all of it is the same live, away and split anywhere.

use std::sync::Arc;

use fighter::{FIGHTERS, armed, content, item};
use rules::cheat::CheatCmd;
use rules::combat::{CombatEvent, FightCmd};
use rules::hunt::camps::CampEvent;
use rules::settings::SettingCmd;
use rules::state::{Activity, Rarity};
use rules::{Command, Content, CreatureId, Event, Ql, Sim, VecSink};

mod fighter;

const HOUR: u32 = 60 * 60 * 60;
/// The place of the fights, and a great beast of it.
const PLACE: &str = "deep_caves";
const BEAST: &str = "rime_whelp";

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::default();
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
    sink.events
}

fn beast(content: &Content) -> CreatureId {
    let id = content.creatures.names.get(BEAST);
    id.unwrap_or_else(|| panic!("no {BEAST}"))
}

fn engage(content: &Content, creature: Option<CreatureId>) -> Command {
    let area = content.areas.names.get(PLACE).unwrap_or_default();
    Command::Fight(FightCmd::Engage { area, creature })
}

/// A fighter of level 70 with a bow, arrows, dressings and a brew, hunting in the
/// caves, where a camp is found and a great beast turns up at once.
fn both(content: &Arc<Content>, seed: u64) -> Sim {
    let mut sim = armed(content, &FIGHTERS[6], seed);
    sim.world.bank.slots = 900;
    let ql = Ql(70 * Ql::SCALE);
    sim.world.grant(content, item(content, "yew_bow"), 1, ql);
    for (id, count) in [
        ("lantern_arrow", 20_000),
        ("goblin_brew", 5),
        ("mending_stone", 20),
    ] {
        let stack = item(content, id);
        sim.world.bank.put(stack, Rarity::Common, count, ql);
    }
    run(&mut sim, &Command::Setting(SettingCmd::Bow(true)));
    run(&mut sim, &engage(content, None));
    run(&mut sim, &Command::Cheat(CheatCmd::Beast(beast(content))));
    run(&mut sim, &Command::Cheat(CheatCmd::Camp(0)));
    sim
}

/// Sent to the great beast with a camp waiting in the same place, the character
/// stays with the beast through every rest, then clears the camp, then hunts on.
#[test]
fn a_great_beast_comes_before_a_camp_and_the_camp_right_after() {
    let Some(content) = content() else {
        return;
    };
    for seed in 0..6 {
        let mut sim = both(&content, seed);
        run(&mut sim, &engage(&content, Some(beast(&content))));
        let events = run(&mut sim, &Command::Advance { steps: 10 * HOUR });
        let at = |is: &dyn Fn(&Event) -> bool| events.iter().position(is);
        let won = at(&|e| matches!(e, Event::Combat(CombatEvent::BeastBeaten { .. })));
        let cleared = at(&|e| matches!(e, Event::Camp(CampEvent::Cleared { .. })));
        let (Some(won), Some(cleared)) = (won, cleared) else {
            panic!("seed {seed}: beaten {won:?}, cleared {cleared:?}");
        };
        let fell = events[..won].iter().filter(|e| {
            matches!(e, Event::Combat(CombatEvent::Killed { creature, .. })
                if *creature != beast(&content))
        });
        assert_eq!(fell.count(), 0, "seed {seed}: it left the beast");
        assert!(won < cleared, "seed {seed}");
        assert!(at(&|e| matches!(e, Event::Stopped { .. })).is_none());
        let Activity::Fighting(fight) = &sim.world.activity else {
            panic!("seed {seed}: {:?}", sim.world.activity);
        };
        assert_eq!(content.areas.get(fight.area).id, PLACE);
        assert_eq!(fight.pick, None);
    }
}

/// Eleven hours of both, a second camp or more in them: in one piece, in pieces
/// of all lengths, and away.
#[test]
fn a_night_with_both_is_the_same_live_away_and_split() {
    let Some(content) = content() else {
        return;
    };
    for seed in 0..3 {
        let start = || {
            let mut sim = both(&content, seed);
            run(&mut sim, &engage(&content, Some(beast(&content))));
            sim
        };
        let mut whole = start();
        run(&mut whole, &Command::Advance { steps: 11 * HOUR });
        assert!(whole.world.hunt.camps.cleared > 0, "seed {seed}");
        let mut split = start();
        let (mut left, mut piece) = (11 * HOUR, 1u32);
        while left > 0 {
            // Lengths from one step to half an hour, none a multiple of the last.
            piece = piece * 7 % 107_999 + 1;
            let steps = piece.min(left);
            run(&mut split, &Command::Advance { steps });
            left -= steps;
        }
        assert_eq!(split.hash(), whole.hash(), "seed {seed}: split");
        let mut away = start();
        run(
            &mut away,
            &Command::Away {
                seconds: 11 * 3_600,
            },
        );
        run(&mut away, &Command::CatchUp { steps: u32::MAX });
        assert_eq!(away.hash(), whole.hash(), "seed {seed}: away");
    }
}
