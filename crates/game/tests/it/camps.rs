//! Goblin camps as a player meets them (ticket 0332): the tab with its
//! padlock, the line over a place's creatures, the defenders while the
//! character is among them, the chests, and the news of all of it.

use game::Data;
use game::pages::camps::{self as page, item};
use game::shell::Shell;
use game::skin::widget;
use game::text::Text;
use game::view::PageView;
use rules::cheat::CheatCmd;
use rules::combat::FightCmd;
use rules::event::{Discard, Event};
use rules::hunt::camps::CampEvent;
use rules::units::{Pts, Ql};
use rules::{Command, Sim, VecSink};

use crate::{H, click_hit, in_the_world};

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &mut H) -> &mut Sim {
    &mut shell(h).session_mut().sim
}

fn run(sim: &mut Sim, command: &Command) {
    let done = sim.apply_to(command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

fn view(h: &mut H) -> PageView {
    h.steps(1);
    shell(h).view().page.clone()
}

/// The Combat page of a fighter of Fighting 60 that hunts at the treeline.
fn fighter() -> H {
    let mut h = in_the_world();
    let world = &mut sim(&mut h).world;
    world.skills.fill(Pts::points(60));
    h.steps(1);
    let rows = &shell(&mut h).view().sidebar.rows;
    // Its group has the same id.
    let row = rows.iter().rposition(|r| r.id == "combat");
    let row = u32::try_from(row.unwrap_or_else(|| panic!("no Combat"))).unwrap_or(0);
    click_hit(&mut h, widget::SIDEBAR, row);
    click_hit(&mut h, widget::PLACE, 0);
    click_hit(&mut h, widget::CREATURE, 1);
    h
}

fn marked(h: &mut H) -> bool {
    let sim = sim(h);
    let (_, combat) = sim
        .content
        .pages
        .find("combat")
        .unwrap_or_else(|| panic!("no Combat"));
    game::pages::ready(sim, combat)
}

#[test]
fn the_tab_has_a_padlock_until_fighting_is_high_enough() {
    let mut h = in_the_world();
    h.show_debug("click_sidebar_combat");
    let PageView::Combat(new) = view(&mut h) else {
        panic!("not Combat")
    };
    let opens = new.tabs[2].closed.as_deref();
    assert_eq!(opens, Some("Opens at Fighting 5"));
    sim(&mut h).world.skills.fill(Pts::points(5));
    let PageView::Combat(able) = view(&mut h) else {
        panic!("not Combat")
    };
    assert_eq!(able.tabs[2].closed, None);
}

#[test]
fn a_camp_is_seen_waited_for_cleared_and_its_chest_opened() {
    let mut h = fighter();
    let PageView::Combat(before) = view(&mut h) else {
        panic!("not Combat")
    };
    assert_eq!((before.tabs.len(), before.camp.is_none()), (3, true));
    assert_eq!(before.tabs[2].closed, None);
    assert!(!marked(&mut h));
    // One is found: a mark on its place, and it waits while the switch is off.
    run(sim(&mut h), &Command::Cheat(CheatCmd::Camp(0)));
    let PageView::Combat(found) = view(&mut h) else {
        panic!("not Combat")
    };
    assert!(
        found.path[0].camp && !marked(&mut h),
        "it goes in by itself"
    );
    click_hit(&mut h, widget::TAB, 2);
    click_hit(&mut h, widget::BUTTON, item::BY_ITSELF);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not the tab")
    };
    let camp = tab.camp.unwrap_or_else(|| panic!("no camp"));
    assert!(!tab.by_itself.lit && camp.clear.enabled);
    assert_eq!(camp.defenders.len(), 4);
    assert!(marked(&mut h) && tab.chests.is_empty() && tab.open_all.is_none());
    // The line over the creatures sends the character in.
    click_hit(&mut h, widget::TAB, 0);
    click_hit(&mut h, widget::BUTTON, item::CLEAR);
    // The first comes no sooner than the next creature would have.
    run(sim(&mut h), &Command::Advance { steps: 300 });
    let PageView::Combat(inside) = view(&mut h) else {
        panic!("not Combat")
    };
    let camp = inside.camp.unwrap_or_else(|| panic!("no camp"));
    assert!(camp.strip.is_none() && camp.defenders[0].now);
    let foe = inside.fight.and_then(|f| f.foe).map(|foe| foe.id);
    assert_eq!(foe.as_ref(), Some(&camp.defenders[0].id));
    let mut minutes = 0;
    while sim(&mut h).world.hunt.camps.cleared == 0 {
        run(sim(&mut h), &Command::Advance { steps: 3_600 });
        minutes += 1;
        assert!(minutes < 300, "never cleared");
    }
    let PageView::Combat(after) = view(&mut h) else {
        panic!("not Combat")
    };
    let strip = after.camp.and_then(|c| c.strip);
    assert_eq!(strip.map(|s| s.item), Some(item::SEE));
    assert!(marked(&mut h));
    click_hit(&mut h, widget::BUTTON, item::SEE);
    let coins = sim(&mut h).world.coins;
    click_hit(&mut h, widget::BUTTON, item::OPEN);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not the tab")
    };
    let (_, things) = tab.opened.unwrap_or_else(|| panic!("nothing in it"));
    assert!(tab.chests.is_empty() && things.len() >= 2, "{things:?}");
    let now = sim(&mut h).world.coins;
    // A small chest may have no whole copper in it: it says so either way.
    let said = things.iter().any(|(icon, _)| icon.id == "coins");
    assert_eq!(now > coins, said, "{things:?}");
    assert!(!marked(&mut h));
}

#[test]
fn all_chests_are_opened_at_once_and_none_is_a_treasure_casket() {
    let mut h = fighter();
    run(sim(&mut h), &Command::Cheat(CheatCmd::Camp(3)));
    h.steps(1);
    click_hit(&mut h, widget::TAB, 2);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not the tab")
    };
    assert_eq!(tab.chests.len(), 3);
    let sim_now = sim(&mut h);
    let digging = sim_now.content.pages.find("digging");
    assert!(digging.is_none_or(|(_, page)| !game::pages::ready(sim_now, page)));
    click_hit(&mut h, widget::BUTTON, item::OPEN_ALL);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not the tab")
    };
    assert!(tab.chests.is_empty() && tab.opened.is_some());
}

/// The news of each thing that happens names the camp and its place, and the
/// away report sums it up.
#[test]
fn what_happens_with_camps_is_told_live_and_after_a_time_away() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let data: Data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(data.own, 3);
    sim.world.skills.fill(Pts::points(60));
    let content = sim.content.clone();
    let text = Text::over(&ctx, &content.text);
    let area = rules::combat::first_area(&content).unwrap_or_default();
    let grade = content.tuning.hunt.camps.grades[0].0;
    let told = |sim: &Sim, event| {
        let news = page::news(&Event::Camp(event), sim, &text);
        let (what, under, _) = news.unwrap_or_else(|| panic!("no news"));
        // A toast is as wide as its longest line: one of its words is cut.
        let lines = std::iter::once(&what).chain(&under);
        assert!(lines.clone().all(|l| l.len() <= 32), "{what} {under:?}");
        format!("{what}: {}", under.join(", "))
    };
    let found = |replaced| CampEvent::Found {
        area,
        grade,
        replaced,
        strong: None,
    };
    let all = [
        told(&sim, found(false)),
        told(&sim, found(true)),
        told(&sim, CampEvent::GivenUp { area, grade }),
        told(
            &sim,
            CampEvent::Cleared {
                area,
                grade,
                chests: 1,
            },
        ),
        told(
            &sim,
            CampEvent::Cleared {
                area,
                grade,
                chests: 3,
            },
        ),
    ];
    let place = text.get(&format!("area.{}", content.areas.get(area).id));
    assert!(all.iter().all(|words| words.contains(&place)), "{all:?}");
    assert!(
        all[1].ends_with("The old camp is gone") && all[2].ends_with("The camp is still there")
    );
    assert!(all[3].ends_with("1 chest to open") && all[4].ends_with("3 chests to open"));
    // A night with one.
    let creature = content.areas.get(area).foes.first().map(|&(c, _)| c);
    let hunt = Command::Fight(FightCmd::Engage { area, creature });
    run(&mut sim, &hunt);
    run(&mut sim, &Command::Cheat(CheatCmd::Camp(0)));
    run(&mut sim, &Command::Away { seconds: 7_200 });
    let mut sink = VecSink::default();
    let steps = u32::MAX;
    let over = sim.apply_to(&Command::CatchUp { steps }, &mut sink);
    assert_eq!(over, Ok(()));
    let Some(Event::AwayOver(report)) = sink.events.last() else {
        panic!("no report")
    };
    let lines = page::told(report, &sim, &text);
    assert_eq!(lines[0], "Cleared 1 goblin camp. 1 chest to open.");
    // One that was too strong, and is gone since.
    let mut report = (**report).clone();
    report.hunt.camps.gone = Some((area, grade));
    let lines = page::told(&report, &sim, &text);
    let grade = text.get(&format!("prefix.{}", content.prefixes.get(grade).id));
    let gone = format!("Too strong for you: {grade}, {place}. It is gone now.");
    assert!(lines.contains(&gone), "{lines:?}");
}

/// Who was beaten back reads that, who left reads that it left; and before its
/// level the tab says when the first camp turns up.
#[test]
fn the_tab_says_why_the_character_is_out_of_a_camp() {
    let mut h = fighter();
    run(sim(&mut h), &Command::Cheat(CheatCmd::Camp(0)));
    click_hit(&mut h, widget::TAB, 2);
    let mut note = |given_up, too_strong| {
        let camp = &mut sim(&mut h).world.hunt.camps.camp;
        if let Some(camp) = camp {
            (camp.given_up, camp.too_strong) = (given_up, too_strong);
        }
        let PageView::Camps(tab) = view(&mut h) else {
            panic!("not the tab")
        };
        let camp = tab.camp.unwrap_or_else(|| panic!("no camp"));
        camp.note
    };
    assert!(note(true, 0).starts_with("You left this camp"));
    assert!(note(true, 70).starts_with("Too strong for you"));
    // With none, when the next one is found, and with a low level from which.
    let mut about = |found: u32, level: u32| {
        let world = &mut sim(&mut h).world;
        world.skills.fill(Pts::points(level));
        world.hunt.camps.camp = None;
        world.hunt.camps.found = found;
        let PageView::Camps(tab) = view(&mut h) else {
            panic!("not the tab")
        };
        tab.about
    };
    assert!(about(0, 50).contains("after 1 to 2 hours of fighting"));
    assert!(about(2, 50).contains("after 3 to 7 hours of fighting"));
    assert!(about(0, 1).contains("from Fighting 5"));
}

/// What only camps give is told by a card of its own before all else that was in
/// the chest, and by no toast.
#[test]
fn a_chests_prize_is_a_card() {
    let mut h = fighter();
    run(sim(&mut h), &Command::Cheat(CheatCmd::Camp(3)));
    h.steps(1);
    click_hit(&mut h, widget::TAB, 2);
    click_hit(&mut h, widget::BUTTON, item::OPEN_ALL);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not the tab")
    };
    let (_, things) = tab.opened.unwrap_or_else(|| panic!("nothing in it"));
    // The strongest camp's chest always has one.
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(tab.prizes > 0);
    let find = shell(&mut h).view().find.clone();
    let find = find.unwrap_or_else(|| panic!("no card"));
    assert!(
        things[..tab.prizes]
            .iter()
            .any(|(icon, _)| *icon == find.icon)
    );
    assert_eq!(find.line, "Found only in goblin camps.");
    let toasts = &shell(&mut h).ui().toasts;
    let shown = toasts.shown.iter().chain(&toasts.waiting);
    let shown: Vec<_> = shown.map(|t| t.icon.clone()).collect();
    assert!(!shown.contains(&find.icon.id), "{shown:?}");
    assert!(toasts.log.iter().any(|line| line.icon == find.icon.id));
}

/// Each defender of every place's camp has a name, loot and a role, is not one
/// of the place's own creatures, and the chief is the strongest.
#[test]
fn every_camp_of_the_games_own_is_whole() {
    let data: Data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &data.own;
    let mut roles = std::collections::BTreeSet::new();
    let mut places: Vec<_> = content.areas.iter().map(|(_, area)| area).collect();
    places.sort_by_key(|area| area.level());
    for area in places {
        let camp = area.camp.as_ref().unwrap_or_else(|| panic!("{}", area.id));
        let chief = content.creatures.get(camp.chief);
        assert!(chief.role.is_some() && chief.teaches.0 > 10_000);
        for &(foe, _) in &camp.foes {
            let def = content.creatures.get(foe);
            assert!(area.foes.iter().all(|&(c, _)| c != foe), "{}", def.id);
            assert!(def.role.is_some() && def.teaches == chief.teaches);
            assert!(def.wounds_max < chief.wounds_max, "{}", def.id);
            assert!(def.damage.1 <= Ql(10 * Ql::SCALE), "{}", def.id);
        }
        // Each place has the roles of the one before it.
        let here = camp.foes.iter();
        let here = here.filter_map(|&(c, _)| content.creatures.get(c).role);
        let here: std::collections::BTreeSet<_> = here.collect();
        assert!(roles.is_subset(&here), "{}: {here:?}", area.id);
        roles = here;
        assert!(content.text.contains_key(&format!("creature.{}", chief.id)));
    }
}

/// A camp's fight is whole on the Places tab, wherever it begins (ticket 0706):
/// Clear on the Camps tab goes there, and that tab then has only the way to it.
#[test]
fn a_camps_fight_is_on_the_places_tab_alone() {
    let mut h = in_the_world();
    sim(&mut h).world.skills.fill(Pts::points(60));
    h.show_debug("click_card_0");
    h.steps(2);
    h.show_debug("click_sidebar_combat");
    h.steps(2);
    run(sim(&mut h), &Command::Cheat(CheatCmd::Camp(0)));
    click_hit(&mut h, widget::TAB, 2);
    click_hit(&mut h, widget::BUTTON, item::BY_ITSELF);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not Camps")
    };
    let all = tab.camp.map_or(0, |card| card.defenders.len());
    assert!(all >= 4);
    click_hit(&mut h, widget::BUTTON, item::CLEAR);
    let PageView::Combat(places) = view(&mut h) else {
        panic!("not Places")
    };
    let camp = places
        .camp
        .unwrap_or_else(|| panic!("not the camp's place"));
    assert_eq!(camp.defenders.len(), all);
    // It came from work, and goes back to it.
    assert!(camp.after.starts_with("Then back to: "), "{camp:?}");
    click_hit(&mut h, widget::TAB, 2);
    let PageView::Camps(tab) = view(&mut h) else {
        panic!("not Camps")
    };
    let card = tab.camp.unwrap_or_else(|| panic!("no card"));
    assert!(card.defenders.is_empty() && card.clear.enabled);
    assert_eq!(card.item, item::SHOW);
    click_hit(&mut h, widget::BUTTON, item::SHOW);
    assert!(matches!(view(&mut h), PageView::Combat(_)));
}
