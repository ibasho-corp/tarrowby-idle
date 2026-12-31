//! What a great beast beaten is told by (ticket 0333): a box of its own with the
//! prize, what it left and what the win gives for good, before all other news;
//! and the first rows of the report of a time away.

use game::fmt::Fmt;
use game::pages::combat::{self, CombatView};
use game::pages::hunt::{self, BeastsView};
use game::pages::step_back;
use game::pages::traps;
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
use shuyi::core::timer::Countdown;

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
    assert_eq!(box_of.coins, 200);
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

/// The game on the Great beasts tab with the king there, its first work running
/// behind; none on the public files.
fn before_the_king() -> Option<(H, CreatureId)> {
    let mut h = in_the_world();
    let (beast, _) = sim(&mut h).content.creatures.find("sunder_king")?;
    h.show_debug("cheat_hunter");
    h.steps(2);
    run(sim(&mut h), &Command::Cheat(CheatCmd::Beast(beast)));
    h.show_debug("click_card_0");
    h.steps(2);
    h.show_debug("click_sidebar_combat__tab_1");
    h.steps(3);
    Some((h, beast))
}

fn page(h: &H) -> &PageView {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    &shell.view().page
}

fn beasts(h: &H) -> &BeastsView {
    match page(h) {
        PageView::Beasts(view) => view,
        other => panic!("not the Great beasts tab: {other:?}"),
    }
}

fn bout(h: &H) -> &CombatView {
    let fight = beasts(h).fight.as_ref();
    fight.unwrap_or_else(|| panic!("no fight on the tab"))
}

fn rounds_left(h: &H) -> &str {
    let here = beasts(h).here.as_ref();
    let facts = here.map_or(&[][..], |here| &here.facts);
    let left = facts.iter().find(|f| f.label == "Rounds left");
    left.map_or("", |f| f.value.as_str())
}

/// Plays until `done`, a second at a time.
fn until(h: &mut H, done: impl Fn(&Sim) -> bool) {
    for _ in 0..2_000 {
        if done(sim(h)) {
            h.steps(1);
            return;
        }
        run(sim(h), &Command::Advance { steps: 60 });
    }
    panic!("it never came to that")
}

fn fights(sim: &Sim, what: impl Fn(&rules::combat::Fight) -> bool) -> bool {
    matches!(&sim.world.activity, Activity::Fighting(fight) if what(fight))
}

/// The fight with a great beast is whole on its own tab (ticket 0706): from the
/// click on Fight, through a round lost and the rest after it, to the flight.
#[test]
fn a_great_beast_is_fought_on_its_own_tab() {
    let Some((mut h, beast)) = before_the_king() else {
        return;
    };
    assert!(beasts(&h).fight.is_none() && !beasts(&h).beasts.is_empty());
    // The trap for it is picked before the fight too, on the card of the beast.
    click_hit(&mut h, widget::BUTTON, traps::item::FROM);
    h.steps(2);
    click_hit(&mut h, widget::MODAL, 2);
    h.steps(2);
    let slot = beasts(&h).traps.as_ref();
    assert_eq!(slot.map(|slot| slot.from.as_str()), Some("Hard and up"));
    click_hit(&mut h, widget::CREATURE, 0);
    // The same tab, with all the Places tab has of any other fight.
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    let fight = bout(&h).fight.as_ref();
    let foe = fight.and_then(|f| f.foe.as_ref());
    assert_eq!(foe.map(|f| f.id.as_str()), Some("sunder_king"));
    assert!(bout(&h).flee.enabled && !bout(&h).you.styles.is_empty());
    assert_eq!(rounds_left(&h), "10 of 10");
    assert!(beasts(&h).beasts.is_empty(), "the others wait");
    let after = beasts(&h).after.clone();
    assert!(after.contains("you go back to: "), "{after}");
    // Its panels answer there.
    click_hit(&mut h, widget::BUTTON, combat::STYLE + 1);
    assert!(bout(&h).you.styles[1].lit);
    // When to step back from a great beast is no choice.
    assert_eq!(bout(&h).you.step_back.words, "Steps back at 70");
    assert!(crate::hit_px(&h, widget::BUTTON, step_back::LINE).is_none());
    // So does the slot of traps, and its menu.
    click_hit(&mut h, widget::BUTTON, traps::item::FROM);
    h.steps(2);
    click_hit(&mut h, widget::MODAL, 3);
    h.steps(2);
    let slot = bout(&h).you.traps.as_ref();
    assert_eq!(slot.map(|slot| slot.from.as_str()), Some("Deadly only"));
    // Beaten back it rests, with the beast and its wounds still shown.
    until(&mut h, |sim| fights(sim, |f| f.resting));
    let fight = bout(&h).fight.as_ref().unwrap_or_else(|| panic!("none"));
    let rest = fight.rest.as_ref().unwrap_or_else(|| panic!("no rest"));
    assert_eq!(rest.words, "The next round starts at 20 wounds.");
    assert_eq!(fight.next_text, "Round 2 of 10 starts in");
    let waits = fight.awaited.as_ref().map(|a| a.id.as_str());
    assert_eq!(waits, Some("sunder_king"));
    assert_eq!(rounds_left(&h), "9 of 10");
    // It comes again by itself.
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    assert!(bout(&h).fight.as_ref().is_some_and(|f| f.rest.is_none()));
    // Leaving uses up a round and brings the sheet back.
    click_hit(&mut h, widget::BUTTON, combat::FLEE);
    assert!(beasts(&h).fight.is_none());
    assert_eq!(rounds_left(&h), "8 of 10");
    assert_eq!(rules::hunt::rounds(&sim(&mut h).world, beast), 2);
    assert!(beasts(&h).beasts.len() > 1);
}

/// The menu of traps goes with its beast, and what the page leads to answers again.
#[test]
fn an_open_trap_menu_closes_when_the_beast_leaves() {
    for menu in [traps::item::KIND, traps::item::FROM] {
        let Some((mut h, _)) = before_the_king() else {
            return;
        };
        h.show_debug("cheat_traps");
        h.steps(3);
        click_hit(&mut h, widget::BUTTON, menu);
        h.steps(2);
        let open = |h: &H| {
            h.screen::<Shell>()
                .is_some_and(|s| s.ui().bench.menu.is_some())
        };
        assert!(open(&h));
        sim(&mut h).world.hunt.uniques.here = None;
        h.steps(3);
        assert!(beasts(&h).traps.is_none() && beasts(&h).here.is_none());
        assert!(!open(&h), "it holds the page's links");
        let hits = h.game().buffer().hits();
        let link = hits.iter().find(|hit| hit.widget == widget::ALMANAC);
        let link = link.unwrap_or_else(|| panic!("no portrait")).rect;
        h.click(link.x + 4, link.y + 4);
        h.steps(3);
        assert!(matches!(page(&h), PageView::Almanac(_)));
    }
}

/// While it is fought the Places tab has no half of the fight, only the way to it,
/// and so has the header's strip.
#[test]
fn the_places_tab_leads_to_the_fight_with_a_great_beast() {
    let Some((mut h, _)) = before_the_king() else {
        return;
    };
    let to_places = |h: &mut H| {
        click_hit(h, widget::TAB, 0);
        match page(h) {
            PageView::Combat(view) => view.as_ref().clone(),
            other => panic!("not Places: {other:?}"),
        }
    };
    // Its strap leads to its tab before the fight too, and starts none.
    let _ = to_places(&mut h);
    click_hit(&mut h, widget::PLACE, 5);
    let PageView::Combat(view) = page(&h) else {
        panic!("not Places")
    };
    let slot = view.place.foes.iter().position(|foe| foe.beast);
    let slot = slot.unwrap_or_else(|| panic!("no strap")) + 1;
    let strap = combat::target(view.row, slot);
    click_hit(&mut h, widget::CREATURE, strap);
    assert!(beasts(&h).fight.is_none());
    click_hit(&mut h, widget::CREATURE, 0);
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    let places = to_places(&mut h);
    let sign = places.elsewhere.as_ref();
    let sign = sign.unwrap_or_else(|| panic!("no way to the fight"));
    assert_eq!(sign.name, "Sunder King");
    assert!(places.fight.is_none() && !places.flee.enabled);
    assert!(places.blows.is_empty() && places.you.styles.is_empty());
    assert_eq!(
        places.idle,
        "Fighting here ends the fight with Sunder King."
    );
    click_hit(&mut h, widget::BUTTON, combat::SHOW);
    assert!(bout(&h).fight.is_some());
    let running = game::pages::running_at(sim(&mut h));
    assert_eq!(running.map(|place| place.tab), Some(1));
}

/// The panel of a fight with a great beast tells of its wounds as they are, wherever the
/// pointer rests, and on Places no creature takes the place of the way to it (ticket 0759).
#[test]
fn the_panel_is_the_great_beasts_wherever_the_pointer_rests() {
    let Some((mut h, _)) = before_the_king() else {
        return;
    };
    click_hit(&mut h, widget::CREATURE, 0);
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    let hits = h.game().buffer().hits();
    let mut spots: Vec<(i32, i32)> = hits
        .iter()
        .filter(|hit| [widget::CREATURE, widget::PLACE].contains(&hit.widget))
        .map(|hit| (hit.rect.x + 4, hit.rect.y + 4))
        .collect();
    spots.push((2, 2));
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..240 {
        let (x, y) = spots[n / 20 % spots.len()];
        h.point(x, y);
        h.steps(4);
        let sim = sim(&mut h);
        sim.world.body.wounds = rules::Ql::ZERO;
        let Activity::Fighting(fight) = &sim.world.activity else {
            break;
        };
        let Some(foe) = fight.foe.clone() else {
            continue;
        };
        let of = rules::combat::health(&sim.content, &foe);
        let fmt = game::fmt::Fmt::from_text(|key| h.ctx().text(key).to_owned());
        let parts = [foe.wounds, of].map(|w| fmt.ql(w.0));
        let words = [("wounds", &parts[0] as _), ("of", &parts[1] as _)];
        let words = h.ctx().text_with("combat.wounds", &words);
        let runs = h.game().buffer().texts();
        let all: String = runs.iter().flat_map(|run| [&*run.text, " "]).collect();
        assert!(all.contains(&words), "the pointer at {x}, {y}: {words}");
        assert!(bout(&h).preview.is_none());
        seen.insert(foe.wounds);
    }
    assert!(seen.len() > 2, "{} blows were seen", seen.len());
    // The other tab, the pointer on a creature that isn't fought.
    click_hit(&mut h, widget::TAB, 0);
    let PageView::Combat(view) = page(&h) else {
        panic!("not Places")
    };
    let row = combat::target(view.row, 1);
    let (x, y) = crate::hit_px(&h, widget::CREATURE, row).expect("a row");
    h.point(x, y);
    h.steps(2);
    let PageView::Combat(view) = page(&h) else {
        panic!("not Places")
    };
    assert!(view.elsewhere.is_some() && view.preview.is_none());
}

/// A win and the last round lost both bring the sheet back and the character to the
/// work it left; dead, it stays the fight's.
#[test]
fn the_fight_with_a_great_beast_ends_on_its_tab() {
    let Some((mut h, beast)) = before_the_king() else {
        return;
    };
    click_hit(&mut h, widget::CREATURE, 0);
    // Dead before it, the tab still has the fight.
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    let living = sim(&mut h).world.activity.clone();
    let Activity::Fighting(fight) = living.clone() else {
        panic!("no fight")
    };
    sim(&mut h).world.activity = Activity::Dead {
        timer: Countdown::new(3_600),
        fight: Some(fight),
    };
    h.steps(1);
    assert!(bout(&h).dead.is_some() && bout(&h).flee.enabled);
    sim(&mut h).world.activity = living.clone();
    // The tenth round lost.
    let now = sim(&mut h).world.now;
    let known = sim(&mut h).world.hunt.beasts.entry(beast).or_default();
    (known.rounds, known.left_at) = (9, now);
    h.steps(1);
    assert_eq!(rounds_left(&h), "1 of 10");
    let works = |sim: &Sim| matches!(sim.world.activity, Activity::Working(_));
    until(&mut h, works);
    assert!(beasts(&h).fight.is_none());
    // A win.
    run(sim(&mut h), &Command::Cheat(CheatCmd::Beast(beast)));
    h.steps(1);
    click_hit(&mut h, widget::CREATURE, 0);
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    let health = sim(&mut h).content.creatures.get(beast).wounds_max;
    let world = &mut sim(&mut h).world;
    world.skills.fill(Pts::points(99));
    if let Activity::Fighting(fight) = &mut world.activity
        && let Some(foe) = &mut fight.foe
    {
        foe.wounds = health.less(Wounds(1));
    }
    until(&mut h, |sim| sim.world.hunt.beasts[&beast].beaten > 0);
    until(&mut h, works);
    assert!(beasts(&h).fight.is_none() && beasts(&h).here.is_none());
}

/// Back after a time away in the middle of the fight, the tab has what became of it.
#[test]
fn the_tab_has_the_fight_after_a_time_away() {
    let Some((mut h, beast)) = before_the_king() else {
        return;
    };
    click_hit(&mut h, widget::CREATURE, 0);
    until(&mut h, |sim| fights(sim, |f| f.foe.is_some()));
    run(sim(&mut h), &Command::Away { seconds: 600 });
    h.steps(30);
    let world = &sim(&mut h).world;
    let lost = rules::hunt::rounds(world, beast);
    assert!(lost > 0 && fights(sim(&mut h), |f| f.pick == Some(beast)));
    assert!(bout(&h).fight.is_some());
    assert_eq!(rounds_left(&h), format!("{} of 10", 10 - lost));
}
