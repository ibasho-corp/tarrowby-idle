//! The Gear page by the mouse (ticket 0322): when it shows, putting things on
//! and taking them off, a weapon for both hands beside a shield, rings on
//! both, the same from the bank, and no word cut short.

use game::pages::gear::{GearView, SLOTS, TAKE_OFF};
use game::shell::Shell;
use game::skin::widget;
use game::view::PageView;
use game::view::sidebar::RowKind;
use rules::{InstanceId, Ql, Sim};

use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    let shell = shell.unwrap_or_else(|| panic!("no shell"));
    &mut shell.session_mut().sim
}

/// The place of the sidebar's row of `page`, if it is there.
fn row(h: &H, page: &str) -> Option<u32> {
    let mut rows = shell(h).view().sidebar.rows.iter();
    let row = rows.position(|r| r.kind != RowKind::Group && r.id == page)?;
    u32::try_from(row).ok()
}

fn open(h: &mut H, page: &str) {
    let row = row(h, page).unwrap_or_else(|| panic!("no page {page}"));
    click_hit(h, widget::SIDEBAR, row);
}

fn view(h: &H) -> GearView {
    match &shell(h).view().page {
        PageView::Gear(view) => view.clone(),
        other => panic!("not the Gear page: {other:?}"),
    }
}

/// Whether the content has the smiths' armour: it is in the private files.
fn smiths(h: &mut H) -> bool {
    sim(h).content.items.find("banded_cap_iron").is_some()
}

/// Puts one `id` of quality `ql` in the bank, on nobody.
fn give(h: &mut H, id: &str, ql: u32) -> InstanceId {
    let sim = sim(h);
    let content = sim.content.clone();
    let (item, _) = content.items.find(id).unwrap_or_else(|| panic!("no {id}"));
    let thing = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
    h.steps(2);
    thing
}

/// Clicks slot `id` beside the character.
fn pick(h: &mut H, id: &str) {
    let place = SLOTS.iter().position(|s| *s == id);
    let place = place.and_then(|n| u32::try_from(n).ok());
    click_hit(h, widget::SLOT, place.unwrap_or_else(|| panic!("no {id}")));
}

/// The name of what is in slot `id`.
fn worn(h: &H, id: &str) -> Option<String> {
    let view = view(h);
    let slot = view.slots.iter().find(|s| s.id == id);
    let worn = slot.and_then(|s| s.worn.clone());
    worn.map(|(name, ..)| name)
}

#[test]
fn a_cap_is_put_on_and_taken_off_by_the_mouse() {
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    // The page is there from the start, with the first sword and shield.
    open(&mut h, "gear");
    assert_eq!(worn(&h, "main_hand").as_deref(), Some("Iron shortsword"));
    give(&mut h, "banded_cap_iron", 30);
    open(&mut h, "gear");
    pick(&mut h, "head");
    assert_eq!(worn(&h, "head"), None);
    assert_eq!(view(&h).sums, vec![]);
    click_hit(&mut h, widget::RECIPE, 0);
    assert_eq!(worn(&h, "head").as_deref(), Some("Iron banded cap"));
    // What it takes off a blow, and how far its set is.
    let sums = view(&h).sums;
    assert_eq!(sums[0].1[0].label, "Cuts");
    assert_eq!(sums[1].1[0].value, "1 of 6");
    // A better one says what would change.
    give(&mut h, "banded_cap_steel", 60);
    let better = view(&h).options[0].clone();
    assert_eq!(better.name, "Steel banded cap");
    assert!(better.change.is_some(), "{better:?}");
    click_hit(&mut h, widget::RECIPE, 0);
    assert_eq!(worn(&h, "head").as_deref(), Some("Steel banded cap"));
    click_hit(&mut h, widget::BUTTON, TAKE_OFF);
    assert_eq!(worn(&h, "head"), None);
    assert!(hit_px(&h, widget::BUTTON, TAKE_OFF).is_none());
}

#[test]
fn a_greatsword_leaves_the_shield_where_it_is_unused() {
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    give(&mut h, "banded_cap_iron", 30);
    give(&mut h, "greatsword_iron", 90);
    open(&mut h, "gear");
    pick(&mut h, "main_hand");
    click_hit(&mut h, widget::RECIPE, 0);
    assert_eq!(worn(&h, "main_hand").as_deref(), Some("Iron greatsword"));
    pick(&mut h, "off_hand");
    assert!(worn(&h, "off_hand").is_some());
    assert!(view(&h).note.is_some(), "it says the shield isn't used");
    pick(&mut h, "main_hand");
    let row = view(&h)
        .options
        .iter()
        .position(|o| o.name == "Iron shortsword");
    let row = row.and_then(|n| u32::try_from(n).ok());
    click_hit(&mut h, widget::RECIPE, row.expect("the first sword"));
    pick(&mut h, "off_hand");
    assert_eq!(view(&h).note, None);
}

#[test]
fn a_ring_goes_on_each_hand_and_one_from_the_bank() {
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    give(&mut h, "garnet_ring_copper", 30);
    give(&mut h, "topaz_ring_copper", 30);
    open(&mut h, "gear");
    pick(&mut h, "ring");
    for _ in 0..2 {
        let free = view(&h).options.iter().position(|o| o.worn.is_none());
        let free = free.and_then(|n| u32::try_from(n).ok()).expect("one left");
        click_hit(&mut h, widget::RECIPE, free);
    }
    assert!(worn(&h, "ring").is_some() && worn(&h, "ring_2").is_some());
    assert_ne!(worn(&h, "ring"), worn(&h, "ring_2"));
    // What they give is told, each by its own work.
    let sums = view(&h).sums;
    let rest = &sums.last().expect("what they give").1;
    assert!(rest.iter().any(|f| f.label == "Gathering"), "{rest:?}");
    assert!(rest.iter().any(|f| f.label == "Crafting"), "{rest:?}");
    // A third takes the place of the one picked, though the other is cheaper.
    give(&mut h, "topaz_ring_gold", 60);
    pick(&mut h, "ring_2");
    let other = worn(&h, "ring");
    click_hit(&mut h, widget::RECIPE, 0);
    assert_eq!(worn(&h, "ring_2").as_deref(), Some("Gold topaz ring"));
    assert_eq!(worn(&h, "ring"), other);
    give(&mut h, "garnet_ring_silver", 30);
    let free = view(&h).options.iter().position(|o| o.worn.is_none());
    let free = free.and_then(|n| u32::try_from(n).ok()).expect("one left");
    click_hit(&mut h, widget::RECIPE, free);
    assert_ne!(worn(&h, "ring_2").as_deref(), Some("Gold topaz ring"));
    assert_eq!(worn(&h, "ring"), other);
}

#[test]
fn every_word_of_the_gear_page_is_whole() {
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    h.show_debug("cheat_gear");
    h.steps(2);
    open(&mut h, "gear");
    for id in SLOTS {
        if view(&h).slots.iter().all(|s| s.id != id) {
            continue;
        }
        pick(&mut h, id);
        let lines = h.game().buffer().texts();
        let cut = lines.iter().find(|run| run.text.ends_with('…'));
        assert_eq!(cut.map(|run| &run.text), None, "{id}");
        if !view(&h).options.is_empty() && hit_px(&h, widget::RECIPE, 0).is_some() {
            click_hit(&mut h, widget::RECIPE, 0);
        }
    }
}

#[test]
fn a_hand_shows_what_it_uses_and_is_never_emptied() {
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    give(&mut h, "banded_cap_iron", 30);
    sim(&mut h).world.equipped.clear();
    h.steps(2);
    open(&mut h, "gear");
    pick(&mut h, "main_hand");
    assert!(worn(&h, "main_hand").is_some(), "the best it owns");
    assert!(view(&h).options.iter().any(|o| o.worn.is_some()));
    assert!(hit_px(&h, widget::BUTTON, TAKE_OFF).is_none());
}

#[test]
fn the_picture_on_the_combat_page_leads_to_the_gear_page() {
    use game::pages::combat::GEAR;
    let mut h = in_the_world();
    if !smiths(&mut h) {
        return;
    }
    give(&mut h, "banded_cap_iron", 30);
    open(&mut h, "combat");
    let (x, y) = hit_px(&h, widget::BUTTON, GEAR).expect("the picture");
    h.point(x, y);
    h.steps(2);
    assert_eq!(shell(&h).view().hint, "Click to see what you wear");
    click_hit(&mut h, widget::BUTTON, GEAR);
    assert!(matches!(shell(&h).view().page, PageView::Gear(_)));
}
