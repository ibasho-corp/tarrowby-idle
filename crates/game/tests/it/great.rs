//! What a great beast beaten is told by (ticket 0333): a box of its own with the
//! prize, what it left and what the win gives for good, before all other news;
//! and the first rows of the report of a time away.

use game::fmt::Fmt;
use game::pages::hunt;
use game::shell::Shell;
use game::shell::modal;
use game::skin::widget;
use game::text::Text;
use game::view::overlay::WonView;
use game::view::{ModalBody, PageView};
use rules::cheat::CheatCmd;
use rules::combat::FightCmd;
use rules::event::{Discard, Event};
use rules::hunt::uniques;
use rules::state::Activity;
use rules::units::{Pts, Wounds};
use rules::{Command, CreatureId, Sim, VecSink};

use crate::{H, click_hit, in_the_world};

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    &mut shell
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .sim
}

fn run(sim: &mut Sim, command: &Command) {
    let done = sim.apply_to(command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

/// Has a fighter of level 99 fight the dragon that turned up, which is about to
/// fall; nothing on the public files, which have none.
fn at_its_last(sim: &mut Sim) -> Option<CreatureId> {
    let (beast, def) = sim.content.creatures.find("cinder_dragon")?;
    let health = def.wounds_max;
    sim.world.skills.fill(Pts::points(99));
    let area = uniques::home(&sim.content, beast)?;
    run(sim, &Command::Cheat(CheatCmd::Beast(beast)));
    let creature = Some(beast);
    run(sim, &Command::Fight(FightCmd::Engage { area, creature }));
    for _ in 0..600 {
        run(sim, &Command::Advance { steps: 1 });
        if let Activity::Fighting(fight) = &mut sim.world.activity
            && let Some(foe) = &mut fight.foe
        {
            foe.wounds = health.less(Wounds(1));
            return Some(beast);
        }
    }
    panic!("it never came")
}

fn won(h: &H) -> Option<&WonView> {
    let shell = h.screen::<Shell>()?;
    match shell.view().modal.as_ref().map(|m| &m.body) {
        Some(ModalBody::Won(won)) => Some(won),
        _ => None,
    }
}

#[test]
fn a_dragon_beaten_has_a_box_of_its_own() {
    let mut h = in_the_world();
    let Some(beast) = at_its_last(sim(&mut h)) else {
        return;
    };
    for _ in 0..3_600 {
        h.steps(1);
        if sim(&mut h).world.hunt.beasts[&beast].beaten > 0 {
            break;
        }
    }
    h.steps(1);
    let box_of = won(&h).unwrap_or_else(|| panic!("no box"));
    assert_eq!(box_of.name, "Cinder Dragon");
    assert_eq!(box_of.coins, 20_000);
    assert_eq!(box_of.line, "First win: +2.00 defense, for good");
    let goods: Vec<&str> = box_of
        .goods
        .iter()
        .map(|(.., name)| name.as_str())
        .collect();
    assert_eq!(goods.len(), 3, "{goods:?}");
    assert!(goods.contains(&"Dragon scale"), "{goods:?}");
    // The box says it all: no toast does, and the log has it.
    let icons: Vec<_> = box_of
        .goods
        .iter()
        .map(|(icon, ..)| icon.id.clone())
        .collect();
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    let toasts = &shell.ui().toasts;
    let all = toasts.shown.iter().chain(&toasts.waiting);
    assert!(all.clone().all(|t| !icons.contains(&t.icon)));
    assert!(all.clone().all(|t| t.icon != "coins"));
    for icon in &icons {
        assert!(toasts.log.iter().any(|line| line.icon == *icon), "{icon}");
    }
    // Its first button leads to the great beasts.
    click_hit(&mut h, widget::MODAL, 0);
    assert_eq!(won(&h), None);
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    assert!(matches!(shell.view().page, PageView::Beasts(_)));
}

#[test]
fn a_dragon_beaten_leads_what_a_time_away_found() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let data: game::Data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(data.own, 5);
    let Some(beast) = at_its_last(&mut sim) else {
        return;
    };
    run(&mut sim, &Command::Away { seconds: 7_200 });
    let mut sink = VecSink::default();
    let steps = u32::MAX;
    let over = sim.apply_to(&Command::CatchUp { steps }, &mut sink);
    assert_eq!(over, Ok(()));
    let Some(Event::AwayOver(report)) = sink.events.last() else {
        panic!("no report")
    };
    assert_eq!(report.kills.get(&beast), Some(&1));
    let content = sim.content.clone();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let view = modal::away_view(report, &sim, &text, &fmt);
    let section = |id: &str| view.sections.iter().find(|s| s.id == id);
    let found = section("found").unwrap_or_else(|| panic!("{view:?}"));
    assert_eq!(found.rows[0].name, "Cinder Dragon");
    assert_eq!(found.rows[0].value, "+2.00 defense, for good");
    let scale = found.rows.iter().find(|r| r.name == "Dragon scale");
    let scale = scale.unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(scale.value, "From Cinder Dragon");
    // Told once.
    let got = section("got").map_or(&[][..], |s| &s.rows);
    assert!(got.iter().all(|row| row.name != "Dragon scale"), "{got:?}");
    // Each line of the summary has room, the kills among them.
    let long = |line: &&String| line.chars().count() > 66;
    assert_eq!(view.summary.iter().find(long), None);
    // One that moved on is told of.
    let mut report = (**report).clone();
    report.hunt.beasts.left.push(beast);
    let lines = hunt::told(&report, &sim, &text);
    assert_eq!(lines, ["Cinder Dragon moved on."]);
}

/// A minute away is told by toasts, but not one in which a great beast fell.
#[test]
fn a_dragon_beaten_in_a_minute_away_has_the_report() {
    let mut h = in_the_world();
    let Some(beast) = at_its_last(sim(&mut h)) else {
        return;
    };
    run(sim(&mut h), &Command::Away { seconds: 60 });
    h.steps(10);
    assert_eq!(sim(&mut h).world.hunt.beasts[&beast].beaten, 1);
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    let modal = shell.view().modal.as_ref().map(|m| &m.body);
    let Some(ModalBody::Away(away)) = modal else {
        panic!("no report: {modal:?}")
    };
    let found = away.sections.iter().find(|s| s.id == "found");
    let found = found.unwrap_or_else(|| panic!("{away:?}"));
    assert_eq!(found.rows[0].name, "Cinder Dragon");
}

/// Before a fight with a great beast the page tells the chance to win, the rounds
/// and what would help (ticket 0621); a loss is told once, live and away.
#[test]
fn the_page_tells_the_chance_to_win_and_what_would_help() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let data: game::Data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(data.own, 5);
    let Some((beast, _)) = sim.content.creatures.find("cinder_dragon") else {
        return;
    };
    run(&mut sim, &Command::Cheat(CheatCmd::Beast(beast)));
    let content = sim.content.clone();
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let ui = game::shell::state::UiState::default();
    let here = |sim: &Sim| {
        let view = hunt::build(sim, &ui, &text, &fmt);
        view.here.unwrap_or_else(|| panic!("none is here"))
    };
    let value = |sim: &Sim, label: &str| {
        let facts = here(sim).facts;
        let fact = facts.into_iter().find(|f| f.label == label);
        fact.unwrap_or_else(|| panic!("no {label}")).value
    };
    // In what a new character has: hopeless, with three things that would help.
    sim.world.skills.fill(Pts::points(58));
    assert_eq!(value(&sim, "Chance to win"), "almost none");
    assert_eq!(value(&sim, "Rounds left"), "10 of 10");
    // How long it would take is no fact then.
    let told = here(&sim).facts;
    assert!(told.iter().all(|f| f.label != "Time to beat"), "{told:?}");
    let told = here(&sim);
    assert_eq!(told.helps.len(), 3, "{:?}", told.helps);
    assert_eq!(told.helps_label, "Would help:");
    // Rounds lost to it count.
    let known = sim.world.hunt.beasts.entry(beast).or_default();
    (known.rounds, known.left_at) = (4, sim.world.now);
    assert_eq!(value(&sim, "Rounds left"), "6 of 10");
    // With nothing more to gain it says so by saying nothing.
    sim.world.skills.fill(Pts::points(100));
    for thing in sim.world.bank.instances.values_mut() {
        thing.ql = rules::Ql::MAX;
    }
    assert_ne!(value(&sim, "Chance to win"), "almost none");
    // The words of every chance.
    for (odds, words) in [
        (0, "almost none"),
        (5, "about 5%"),
        (52, "about 50%"),
        (100, "over 95%"),
    ] {
        assert_eq!(hunt::odds_text(odds, &text), words);
    }
    let mut report = rules::away::AwayReport::default();
    report.hunt.beasts.lost = vec![beast, beast];
    let lines = hunt::told(&report, &sim, &text);
    assert_eq!(lines, ["Cinder Dragon beat you."]);
}

/// Every creature tells the skill an hour of it brings, great beasts and the
/// goblins of camps too, which falls as it is outgrown and is called low once, for
/// good, and never while there is much to learn (ticket 0671).
#[test]
fn every_creature_tells_the_skill_an_hour_of_it_brings() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let data: game::Data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(data.own, 5);
    let content = sim.content.clone();
    let text = Text::over(&ctx, &content.text);
    let fmt = game::fmt::Fmt::of(&ctx);
    for (creature, def) in content.creatures.iter() {
        let mut low = false;
        for level in (1..=99).step_by(7) {
            sim.world.skills.fill(Pts::points(level));
            let hour = game::pages::combat::hour_view(&sim, &[(creature, None, 1)], &text, &fmt);
            let hour = hour.unwrap_or_else(|| panic!("{}: no weapon", def.id));
            assert_eq!(hour.label, "Skill / hr");
            assert!(hour.raw > 0, "{} at {level}", def.id);
            assert_eq!(hour.gain, fmt.gain_short(i64::from(hour.raw)));
            let over = level.saturating_sub(def.match_for.0 / Pts::points(1).0);
            assert!(hour.low.is_none() || over > 10, "{} at {level}", def.id);
            assert!(!low || hour.low.is_some(), "{} at {level}", def.id);
            assert!(over < 25 || hour.low.is_some(), "{} at {level}", def.id);
            low = hour.low.is_some();
        }
    }
}
