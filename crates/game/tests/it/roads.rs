//! The Roads tab by the mouse (ticket 0227), on the rules' two small roads:
//! picking a road, laying it, what the page says of it, going on to the next,
//! and the tag on the page of the place.

use game::pages::roads::{RoadsView, item, lays};
use game::session::Session;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::PageView;
use rules::content::fixtures::with_roads;
use rules::content::kinds::action::Input;
use rules::roads::Laid;
use rules::{Pts, Ql, Sim};

use crate::{H, click_hit, in_the_world};

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &mut H) -> &mut Sim {
    &mut shell(h).session_mut().sim
}

fn give(h: &mut H, name: &str, count: u32) {
    let sim = sim(h);
    let content = sim.content.clone();
    let (item, _) = content
        .items
        .find(name)
        .unwrap_or_else(|| panic!("no {name}"));
    sim.world.grant(&content, item, count, Ql(60 * Ql::SCALE));
}

fn lay(h: &mut H, road: &str, stretches: u8) {
    let sim = sim(h);
    let (road, _) = sim
        .content
        .roads
        .find(road)
        .unwrap_or_else(|| panic!("no {road}"));
    let laid = Laid { stretches, part: 0 };
    sim.world.roads.laid.insert(road, laid);
}

/// The roads' page, with skill enough for all of them.
fn on_roads() -> H {
    let mut h = in_the_world();
    *shell(&mut h).session_mut() = Session::new_game(with_roads(), 4);
    let found = sim(&mut h).content.skills.names.get("carpentry");
    let carpentry = found.unwrap_or_else(|| panic!("no carpentry"));
    sim(&mut h).world.skills[usize::from(carpentry.0)] = Pts::points(90);
    shell(&mut h).ui_mut().page = PageRef::Page("ways".to_owned());
    h.steps(1);
    h
}

fn view(h: &mut H) -> RoadsView {
    match &shell(h).view().page {
        PageView::Roads(view) => (**view).clone(),
        other => panic!("not the roads: {other:?}"),
    }
}

fn click(h: &mut H, item: u32) {
    click_hit(h, widget::ROAD, item);
}

#[test]
fn a_click_on_a_place_picks_it_and_starts_nothing() {
    let mut h = on_roads();
    give(&mut h, "grit", 40);
    h.steps(1);
    let first = view(&mut h);
    let names: Vec<&str> = first.spots.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["The wood", "The market"]);
    assert_eq!(first.detail.id, "wood", "the first that can be laid");
    assert!(!first.detail.begun && first.detail.gives.contains("Woodcutting 2% faster"));
    click(&mut h, 1);
    let second = view(&mut h);
    assert!(second.spots[1].picked && !second.spots[0].picked);
    assert_eq!(second.detail.id, "market");
    assert!(second.detail.gives.contains("Goods sell for 2% more"));
    assert_eq!(second.detail.progress, None);
    assert!(sim(&mut h).world.activity.is_idle());
}

#[test]
fn laying_runs_goes_on_and_stops_at_a_click() {
    let mut h = on_roads();
    give(&mut h, "grit", 400);
    h.steps(1);
    click(&mut h, 1);
    click(&mut h, item::MAIN);
    let detail = view(&mut h).detail;
    assert!(detail.progress.is_some());
    assert_eq!(detail.action, "lay_market_grit");
    assert_eq!(detail.button.map(|b| b.label), Some("Stop".to_owned()));
    // Its two stretches done, the page follows the work to the wood's.
    for _ in 0..200 {
        h.steps(30);
        if view(&mut h).detail.id == "wood" {
            break;
        }
    }
    let now = view(&mut h);
    assert_eq!(now.detail.action, "lay_wood_grit");
    assert_eq!(now.spots[1].note, "4%");
    assert!(now.spots[0].running && !now.spots[1].running);
    click(&mut h, item::MAIN);
    assert!(sim(&mut h).world.activity.is_idle());
}

#[test]
fn what_lacks_is_said_and_a_click_goes_where_it_is_had() {
    let mut h = on_roads();
    let detail = view(&mut h).detail;
    let button = detail.button.unwrap_or_else(|| panic!("no button"));
    assert!(!button.enabled);
    assert_eq!(detail.why.as_deref(), Some("No grit left"));
    let need = detail.stretch.unwrap_or_default().needs[0].clone();
    assert!(need.short && need.source.is_some());
    let hit = need.hit;
    click(&mut h, item::MAIN);
    assert!(sim(&mut h).world.activity.is_idle());
    click_hit(&mut h, widget::NEED, hit);
    assert_eq!(
        shell(&mut h).ui().page,
        PageRef::Shop,
        "the quarry sells it"
    );
}

/// A stretch is laid a load at a time: what is there for the next one is not
/// lacking, though it is less than the whole takes.
#[test]
fn a_material_is_lacking_only_when_the_next_load_is() {
    let mut h = on_roads();
    let load = {
        let sim = sim(&mut h);
        let content = sim.content.clone();
        let (action, _) = content.actions.find("lay_market_grit").unwrap();
        let input = &content.actions.get(action).inputs[0];
        let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
        *count
    };
    let need = |h: &mut H| view(h).detail.stretch.unwrap_or_default().needs[0].clone();
    for (held, short) in [(load - 1, true), (1, false)] {
        give(&mut h, "grit", held);
        h.steps(2);
        let need = need(&mut h);
        assert_eq!(need.short, short, "{need:?}");
        assert!(need.count.contains(" of "), "{need:?}");
    }
}

#[test]
fn a_finished_road_says_so_and_has_no_button() {
    let mut h = on_roads();
    lay(&mut h, "wood", 5);
    h.steps(1);
    click(&mut h, 0);
    let detail = view(&mut h).detail;
    assert!(detail.begun && detail.gives.contains("10%"));
    assert_eq!((detail.button, detail.stretch), (None, None));
    assert!(detail.why.is_some());
    assert_eq!(lays(sim(&mut h), "wood"), None);
}

#[test]
fn the_places_page_shows_its_road_and_leads_to_it() {
    let mut h = on_roads();
    let tag = |h: &mut H| match &shell(h).view().page {
        PageView::Cards(view) => view.road.clone(),
        other => panic!("no cards: {other:?}"),
    };
    shell(&mut h).ui_mut().page = PageRef::Page("woodland".to_owned());
    h.steps(1);
    assert_eq!(tag(&mut h), None, "nothing is laid yet");
    lay(&mut h, "wood", 3);
    h.steps(1);
    let road = tag(&mut h).unwrap_or_else(|| panic!("no tag"));
    assert_eq!(road.label, "Road: 6% faster");
    click(&mut h, item::TAG);
    assert_eq!(view(&mut h).detail.id, "wood");
}

/// On the game's own roads, not begun and laid to the end: what a road gives
/// is the reason to lay it, and is never cut short.
#[test]
fn what_each_road_gives_is_read_whole() {
    for cheat in ["cheat_roads", "cheat_roads_all"] {
        let mut h = in_the_world();
        h.show_debug(cheat);
        shell(&mut h).ui_mut().page = PageRef::Page("roadbuilding".to_owned());
        h.steps(1);
        for n in 0..view(&mut h).spots.len() {
            click(&mut h, u32::try_from(n).unwrap_or(u32::MAX));
            let runs = h.game().buffer().texts();
            let cut = runs.iter().find(|run| run.text.ends_with('…'));
            assert_eq!(cut.map(|run| &run.text), None, "road {n} after {cheat}");
        }
    }
}
