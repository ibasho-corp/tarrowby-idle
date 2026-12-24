//! The farm's page by the pointer (ticket 0351): a crop is chosen for a plot,
//! its seed bought, a round done while the work before waits, and the harvest
//! brought in; and what the farm's content owes the rest of the game. On the
//! public files alone, which grow nothing, there is nothing to test.

use game::pages;
use game::pages::plots::{PlotsView, Stand, item};
use game::shell::{Shell, off};
use game::skin::widget;
use game::view::PageView;
use rules::content::Content;
use rules::content::kinds::action::Input;
use rules::content::kinds::shop::Give;
use rules::farm;
use rules::shop::total_price;
use rules::state::Until;
use rules::units::{Pts, Ql};
use rules::{Command, Sim, VecSink};
use shuyi::prelude::Rect;
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::Hit;

use crate::{click_hit, hit_px, in_the_world};

type H = Harness<game::Data>;

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>().unwrap_or_else(|| panic!("shell"));
    &mut shell.session_mut().sim
}

fn set(h: &mut H, skill: &str, level: u32) {
    let sim = sim(h);
    let found = sim.content.skills.find(skill);
    let (skill, _) = found.unwrap_or_else(|| panic!("no {skill}"));
    sim.world.skills[usize::from(skill.0)] = Pts::points(level);
}

/// A world whose farm just opened; none on content that grows nothing.
fn world() -> Option<H> {
    let mut h = in_the_world();
    if sim(&mut h).content.crops.is_empty() {
        return None;
    }
    set(&mut h, "foraging", 6);
    h.steps(2);
    Some(h)
}

fn open(h: &mut H, page: &str, tab: u32) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows.iter().position(|r| r.id == page);
    let row = row.unwrap_or_else(|| panic!("no row {page}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
    if tab > 0 {
        click_hit(h, widget::TAB, tab);
    }
}

fn farm_of(h: &H) -> PlotsView {
    match &shell(h).view().page {
        PageView::Plots(view) => (**view).clone(),
        other => panic!("no plots: {other:?}"),
    }
}

fn has(view: &PlotsView, button: u32) -> bool {
    pages::plots::buttons(view).any(|(item, b)| item == button && b.enabled)
}

fn pass(h: &mut H, secs: u32) {
    let steps = secs * 60;
    let on = Command::Advance { steps };
    let done = sim(h).apply_to(&on, &mut VecSink::default());
    assert_eq!(done, Ok(()));
    h.steps(2);
}

#[test]
fn a_field_is_sown_and_harvested_by_clicks_and_the_work_before_goes_on() {
    let Some(mut h) = world() else { return };
    open(&mut h, "woodcutting", 0);
    click_hit(&mut h, widget::CARD, 0);
    open(&mut h, "farming", 0);
    let fresh = farm_of(&h);
    assert_eq!(fresh.tiles.len(), 5, "four fields, and one more to make");
    assert!(!fresh.foot.round.enabled, "nothing is planned");
    let (x, y) = hit_px(&h, widget::BUTTON, item::ROUND).unwrap();
    h.point(x, y);
    h.steps(2);
    let hint = "Choose a crop for each plot, then do the rounds.";
    assert_eq!(shell(&h).view().hint, hint);
    // The list opens in place of the tiles; a crop still locked does nothing.
    click_hit(&mut h, widget::SLOT, 1);
    click_hit(&mut h, widget::BUTTON, item::CHANGE);
    let list = farm_of(&h).choose.unwrap();
    let onion = list.rows.iter().position(|r| r.crop == "onion").unwrap();
    let locked = list.rows.iter().position(|r| r.locked.is_some()).unwrap();
    let locked = u32::try_from(locked).unwrap();
    let hit = hit_px(&h, widget::RECIPE, locked).unwrap();
    h.point(hit.0, hit.1);
    h.steps(2);
    assert_eq!(shell(&h).view().hint, "Needs Farming 5");
    let on = Hit::new(Rect::new(0, 0, 1, 1), widget::RECIPE, locked);
    assert!(off::is(shell(&h).view(), on));
    click_hit(&mut h, widget::RECIPE, locked);
    assert!(farm_of(&h).choose.is_some());
    click_hit(&mut h, widget::RECIPE, u32::try_from(onion).unwrap());
    let view = farm_of(&h);
    assert!(view.choose.is_none());
    assert_eq!(view.tiles[1].stand, Stand::Blocked, "no seed yet");
    // The page sells what it lacks.
    click_hit(&mut h, widget::BUTTON, item::BUY);
    let view = farm_of(&h);
    assert_eq!(view.tiles[1].stand, Stand::ToSow);
    assert!(!has(&view, item::BUY));
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    assert!(farm_of(&h).foot.progress.is_some());
    pass(&mut h, 120);
    let view = farm_of(&h);
    assert_eq!(view.tiles[1].stand, Stand::Growing);
    let doing = shell(&h).view().header.active.clone();
    let doing = doing.and_then(|a| a.action);
    assert_eq!(doing.as_deref(), Some("fell_birch"), "back at work");
    // Two hours on it is ripe: its page is marked, and a round brings it in.
    pass(&mut h, 2 * 3_600);
    let marked = |h: &H| {
        let rows = &shell(h).view().sidebar.rows;
        rows.iter().any(|r| r.id == "farming" && r.ready)
    };
    assert!(marked(&h));
    let view = farm_of(&h);
    assert_eq!(view.tiles[1].care.1, 2, "both cares wait");
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 240);
    assert!(!marked(&h));
    let view = farm_of(&h);
    assert_eq!(view.tiles[1].stand, Stand::Growing, "sown again");
    let sim = sim(&mut h);
    let (onion, _) = sim.content.items.find("onion").unwrap();
    let held: u64 = sim.world.bank.stacks_of(onion).map(|(_, s)| s.count).sum();
    assert!(held >= 30, "{held}");
}

#[test]
fn digging_up_asks_first_and_a_bed_keeps_its_plant() {
    let Some(mut h) = world() else { return };
    open(&mut h, "farming", 1);
    let view = farm_of(&h);
    assert!(view.garden && view.tiles.len() == 3);
    click_hit(&mut h, widget::BUTTON, item::CHANGE);
    click_hit(&mut h, widget::RECIPE, 0);
    click_hit(&mut h, widget::BUTTON, item::BUY);
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 120);
    assert!(!has(&farm_of(&h), item::CHANGE), "its plant stays");
    click_hit(&mut h, widget::BUTTON, item::DIG);
    assert!(sim(&mut h).world.farm.nursery.is_empty(), "it asks first");
    click_hit(&mut h, widget::MODAL, 0);
    assert_eq!(sim(&mut h).world.farm.nursery.len(), 1);
    open(&mut h, "farming", 0);
    click_hit(&mut h, widget::TAB, 0);
    click_hit(&mut h, widget::BUTTON, item::CHANGE);
    click_hit(&mut h, widget::RECIPE, 0);
    click_hit(&mut h, widget::BUTTON, item::BUY);
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 120);
    click_hit(&mut h, widget::BUTTON, item::DIG);
    assert!(shell(&h).view().modal.is_some(), "what grew would be lost");
}

fn content() -> Option<Sim> {
    let mut h = in_the_world();
    let sim = sim(&mut h).clone();
    (!sim.content.crops.is_empty()).then_some(sim)
}

#[test]
fn whatever_is_grown_is_used_and_the_kitchens_plants_are_grown() {
    let Some(sim) = content() else { return };
    let content: &Content = &sim.content;
    for (_, crop) in content.crops.iter() {
        let mut inputs = content.actions.iter().flat_map(|(_, d)| &d.inputs);
        let used = inputs.any(|i| match i {
            Input::Item { item, .. } => *item == crop.item,
            Input::Tag { tag, .. } => content.items.get(crop.item).tags.contains(tag),
        });
        assert!(used, "nothing takes {}", crop.id);
    }
    // Those the most dishes take, and those only a trader had.
    let wanted = [
        "onion",
        "potato",
        "garlic",
        "saffron",
        "barley",
        "carrot",
        "wheat",
        "cabbage",
        "lemon",
        "ginger",
        "pepper",
        "cinnamon",
        "sugar_beet",
        "grape",
    ];
    for id in wanted {
        let (item, _) = content.items.find(id).unwrap();
        let grown = content.crops.iter().any(|(_, c)| c.item == item);
        assert!(grown, "{id} grows nowhere");
    }
}

#[test]
fn every_crop_can_be_started_from_the_stall_and_the_first_with_a_new_games_money() {
    let Some(sim) = content() else { return };
    let content = &sim.content;
    let shops = |h: &H| match &shell(h).view().page {
        PageView::Shop(view) => view.tabs.len(),
        other => panic!("no shop: {other:?}"),
    };
    // The stall comes with the farm.
    let mut h = in_the_world();
    open(&mut h, "shop", 0);
    let before = shops(&h);
    set(&mut h, "foraging", 6);
    h.steps(2);
    assert_eq!(shops(&h), before + 1);
    let mut first = 0;
    for (_, crop) in content.crops.iter() {
        let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
        let sells = |give: &Give| matches!(give, Give::Item { item, .. } if *item == crop.plant);
        let offer = offers.find(|o| sells(&o.give));
        let offer = offer.unwrap_or_else(|| panic!("no seed of {}", crop.id));
        if crop.level <= Pts::points(1) {
            first += total_price(offer, 0, crop.seed).0;
        }
    }
    assert!(first > 0 && first * 3 <= sim.world.coins.0, "{first}");
}

#[test]
fn a_crop_is_where_its_plant_is_got_once_it_can_be_sown() {
    let Some(mut h) = world() else { return };
    set(&mut h, "farming", 90);
    let sim = sim(&mut h);
    let (saffron, _) = sim.content.items.find("saffron").unwrap();
    let place = pages::source(sim, &[saffron]).unwrap();
    assert_eq!((place.page.as_str(), place.tab), ("farming", 0));
    let (lemon, _) = sim.content.items.find("lemon").unwrap();
    let place = pages::source(sim, &[lemon]).unwrap();
    assert_eq!((place.page.as_str(), place.tab), ("farming", 1));
}

#[test]
fn a_whole_night_on_the_fields_never_stops() {
    let Some(mut h) = world() else { return };
    let sim = sim(&mut h);
    let action = farm::work_of(&sim.content, false).unwrap();
    // A bank with no room at all, and no plan for any field.
    sim.world.bank.slots = 0;
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply_to(&start, &mut VecSink::default()).unwrap();
    pass(&mut h, 12 * 3_600);
    let sim = self::sim(&mut h);
    assert_eq!(sim.world.activity.action(), Some(action));
    let soil = sim.world.farm.plots.iter().filter(|p| !p.garden);
    assert!(soil.map(|p| p.soil).min() > Some(Ql(10 * Ql::SCALE)));
}
