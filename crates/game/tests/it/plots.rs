//! The farm's page by the pointer (ticket 0351): a crop is chosen for a plot,
//! its seed bought, a round done while the work before waits, and the harvest
//! brought in; and what the farm's content owes the rest of the game. On the
//! public files alone, which grow nothing, there is nothing to test.

use std::collections::BTreeSet;
use std::sync::Arc;

use game::pages;
use game::pages::plots::{PlotsView, Stand, item};
use game::shell::{Shell, cheats, off};
use game::skin::widget;
use game::view::{HoverRef, PageView};
use rules::content::Content;
use rules::content::kinds::action::{Input, Req};
use rules::content::kinds::shop::Give;
use rules::farm::{self, Season, rotation};
use rules::shop::total_price;
use rules::state::Until;
use rules::units::{Pts, Ql};
use rules::{Command, CropId, ItemId, Sim, VecSink};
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
    assert!(!fresh.foot.round.enabled, "there is no seed");
    let (x, y) = hit_px(&h, widget::BUTTON, item::ROUND).unwrap();
    h.point(x, y);
    h.steps(2);
    assert_eq!(shell(&h).view().hint, "A plot has no seed.");
    // New fields come planned; this one is to grow onions alone.
    click_hit(&mut h, widget::SLOT, 1);
    for _ in 0..3 {
        click_hit(&mut h, widget::BUTTON, item::STEP);
        click_hit(&mut h, widget::BUTTON, item::LEAVE);
    }
    // The list opens in place of the tiles; a crop still locked does nothing.
    click_hit(&mut h, widget::BUTTON, item::STEP);
    let list = farm_of(&h).choose.unwrap();
    let onion = list.rows.iter().position(|r| r.crop == "onion").unwrap();
    let locked = list.rows.iter().position(|r| r.locked.is_some()).unwrap();
    let locked = u32::try_from(locked).unwrap();
    let (x, y) = hit_px(&h, widget::RECIPE, locked).unwrap();
    h.point(x, y);
    h.steps(2);
    assert_eq!(shell(&h).view().hint, "Needs Farming 4");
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

/// A new field and a new bed say what they take first and then what there is.
#[test]
fn a_new_plot_says_what_it_needs_and_what_there_is() {
    let Some(mut h) = world() else {
        return;
    };
    h.show_debug(cheats::FARM);
    h.steps(2);
    for full in [false, true] {
        if full {
            crate::fill_the_bank(sim(&mut h));
        }
        for tab in 0..2 {
            open(&mut h, "farming", tab);
            let last = farm_of(&h).tiles.len() - 1;
            click_hit(
                &mut h,
                widget::SLOT,
                u32::try_from(last).unwrap_or(u32::MAX),
            );
            let detail = farm_of(&h).detail;
            assert!(tab == 1 || !detail.needs.is_empty(), "{detail:?}");
            crate::both_halves(&h, &detail.needs);
        }
    }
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
    click_hit(&mut h, widget::BUTTON, item::BUY);
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 120);
    click_hit(&mut h, widget::BUTTON, item::DIG);
    let asked = format!("{:?}", shell(&h).view().modal);
    assert!(asked.contains("The field keeps its plan"), "{asked}");
    click_hit(&mut h, widget::MODAL, 0);
    let field = sim(&mut h).world.farm.plots[0];
    assert!(field.grows.is_none() && field.auto && field.rotates());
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
        let feeds = &content.tuning.ranch.feeds;
        let used = used || feeds.iter().any(|(item, _)| *item == crop.item);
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

/// The world of `sim` at Farming `level` in the `n`th season.
fn at(sim: &Sim, level: u32, n: u32) -> Sim {
    let mut sim = sim.clone();
    let farming = farm::skill_of(&sim.content, false).unwrap_or_default();
    sim.world.skills[usize::from(farming.0)] = Pts::points(level);
    // The farm is open.
    let foraging = sim.content.skills.find("foraging");
    let foraging = foraging.map_or_default(|(id, _)| id);
    sim.world.skills[usize::from(foraging.0)] = Pts::points(6);
    for _ in 0..n {
        let steps = farm::seasons::season_left(&sim.content, &sim.world);
        let steps = u32::try_from(steps.0).unwrap_or(0);
        let on = Command::Advance { steps };
        assert_eq!(sim.apply_to(&on, &mut VecSink::default()), Ok(()));
    }
    sim
}

#[test]
fn every_season_has_crops_for_every_farmer() {
    let Some(sim) = content() else { return };
    let content = Arc::clone(&sim.content);
    let level = |crop: CropId| u32::from(content.crops.get(crop).level.whole());
    // Every crop has seasons to look forward to, and some without.
    for (_, crop) in content.crops.iter() {
        let n = crop.seasons.len();
        assert!((1..=3).contains(&n), "{}: {n} seasons", crop.id);
    }
    for n in 0..4 {
        for farmer in 1..=100 {
            let sim = at(&sim, farmer, 0);
            let season = Season::ALL[n];
            let open = content.crops.iter().filter(|(id, c)| {
                c.seasons.contains(&season) && farm::grown(&content, &sim.world, *id).is_ok()
            });
            let (beds, fields): (Vec<CropId>, Vec<CropId>) = open
                .map(|(id, _)| id)
                .partition(|&id| content.crops.get(id).garden);
            let best = |of: &[CropId]| of.iter().map(|&c| level(c)).max().unwrap_or(0);
            let says = format!("{season:?} at {farmer}");
            assert!(fields.len() >= 2 && !beds.is_empty(), "{says}: too few");
            assert!(best(&fields) + 30 > farmer, "{says}: only old field crops");
            assert!(best(&beds) + 40 > farmer, "{says}: only old garden crops");
            // From 17 on the whole wheel is there to follow.
            let mut families: Vec<_> = fields
                .iter()
                .filter_map(|&c| rotation::place(&content, c))
                .collect();
            families.sort_unstable();
            families.dedup();
            assert!(
                families.len() >= if farmer < 17 { 2 } else { 4 },
                "{says}: {families:?}"
            );
        }
    }
}

/// A round, and `hours` until the next look.
fn look_in(sim: &mut Sim, hours: u32) {
    if let Some(action) = farm::round(sim) {
        let start = Command::Start {
            action,
            target: None,
            until: Until::Due,
        };
        let done = sim.apply_to(&start, &mut VecSink::default());
        assert_eq!(done, Ok(()));
    }
    let on = Command::Advance {
        steps: hours * 3_600 * 60,
    };
    assert_eq!(sim.apply_to(&on, &mut VecSink::default()), Ok(()));
}

#[test]
fn a_new_farm_grows_whatever_seed_there_is_in_every_season() {
    let Some(sim) = content() else { return };
    let content = Arc::clone(&sim.content);
    for n in 0..4 {
        let new = at(&sim, 1, n);
        let open = content.crops.iter();
        let open =
            open.filter(|(id, c)| !c.garden && farm::grown(&content, &new.world, *id).is_ok());
        for (_, crop) in open {
            let mut sim = new.clone();
            sim.world.bank = bare_bank(&sim);
            sim.world
                .grant(&content, crop.plant, 200, Ql(20 * Ql::SCALE));
            look_in(&mut sim, 1);
            let fields = sim.world.farm.plots.iter().filter(|p| !p.garden);
            let empty = fields.filter(|p| p.grows.is_none()).count();
            let season = Season::ALL[n as usize];
            assert_eq!(empty, 0, "only {} in {season:?}", crop.id);
        }
    }
}

/// The bank of `sim` without a crop in it.
fn bare_bank(sim: &Sim) -> rules::state::Bank {
    let mut bank = sim.world.bank.clone();
    for (_, crop) in sim.content.crops.iter() {
        let keys: Vec<_> = bank.stacks_of(crop.plant).map(|(key, _)| key).collect();
        for key in keys {
            bank.take(key, u64::MAX);
        }
    }
    bank
}

/// The Farming a week of eight looks a day brings with `crop` in every field.
fn week_of(sim: &Sim, level: u32, crop: CropId) -> u32 {
    let mut sim = at(sim, level, 0);
    let content = Arc::clone(&sim.content);
    let farming = farm::skill_of(&content, false).unwrap_or_default();
    let plant = content.crops.get(crop).plant;
    sim.world.grant(&content, plant, 200, Ql(20 * Ql::SCALE));
    let all = Command::Farm(farm::FarmCmd::PlanAll { crop });
    assert_eq!(sim.apply_to(&all, &mut VecSink::default()), Ok(()));
    for _ in 0..7 {
        for hours in [2, 2, 2, 2, 2, 2, 2, 10] {
            look_in(&mut sim, hours);
        }
    }
    sim.world.skills[usize::from(farming.0)].0 - Pts::points(level).0
}

#[test]
fn looking_in_often_pays_no_more_with_an_old_crop() {
    let Some(sim) = content() else { return };
    let content = Arc::clone(&sim.content);
    for level in [20, 40, 60, 80] {
        let gains = content.crops.iter().filter(|(_, c)| !c.garden);
        let gains = gains.filter(|(_, c)| c.level <= Pts::points(level));
        let gains: Vec<(bool, u32, &str)> = gains
            .map(|(id, c)| {
                let old = c.level.0 + Pts::points(15).0 < Pts::points(level).0;
                (old, week_of(&sim, level, id), c.id.as_str())
            })
            .collect();
        let best = |old| {
            gains
                .iter()
                .filter(|g| g.0 == old)
                .map(|g| (g.1, g.2))
                .max()
        };
        let (old, new) = (best(true).unwrap(), best(false).unwrap());
        assert!(
            old.0 <= new.0 + new.0 / 20,
            "at {level}: {old:?} against {new:?}"
        );
    }
}

/// What a player of `level` in every skill can get in the season `sim` is in:
/// bought, found, harvested, or made of such things.
fn to_be_had(sim: &Sim, level: u32) -> BTreeSet<ItemId> {
    let content = &sim.content;
    let offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
    let sold = offers.filter_map(|o| match o.give {
        Give::Item { item, .. } if sim.first_unmet(&o.requires).is_none() => Some(item),
        _ => None,
    });
    let finds = content.loot.iter().flat_map(|(_, t)| &t.entries);
    let crops = content.crops.iter().filter(|&(id, _)| {
        farm::grown(content, &sim.world, id).is_ok() && farm::in_season(content, &sim.world, id)
    });
    let mut had: BTreeSet<ItemId> = sold.chain(finds.map(|f| f.item)).collect();
    had.extend(crops.map(|(_, c)| c.item));
    let low = |r: &Req| !matches!(r, Req::Skill(_, at) if *at > Pts::points(level));
    loop {
        let before = had.len();
        for (_, work) in content.actions.iter() {
            let ready = work.inputs.iter().all(|input| match input {
                Input::Item { item, .. } => had.contains(item),
                Input::Tag { tag, .. } => {
                    let mut all = had.iter();
                    all.any(|&item| content.items.get(item).tags.contains(tag))
                }
            });
            if ready && work.requires.iter().all(low) {
                had.extend(work.outputs.iter().map(|out| out.item));
            }
        }
        if had.len() == before {
            return had;
        }
    }
}

#[test]
fn no_dish_a_cook_knows_lacks_what_it_takes_in_any_season() {
    let Some(sim) = content() else { return };
    let content = Arc::clone(&sim.content);
    let kitchen = ["cooking"];
    for (level, least) in [(5, 1), (12, 3), (20, 6), (35, 8)] {
        let known = content.actions.iter().map(|(_, d)| d).filter(|d| {
            let skill = content.skills.get(d.skill).id.as_str();
            let mut asks = d.requires.iter();
            kitchen.contains(&skill)
                && asks.all(|r| !matches!(r, Req::Skill(_, at) if *at > Pts::points(level)))
        });
        let known: Vec<_> = known.collect();
        for (n, season) in (0u32..).zip(Season::ALL) {
            let sim = at(&sim, level, n);
            assert_eq!(farm::season(&content, &sim.world), season);
            let had = to_be_had(&sim, level);
            let mut fresh = Vec::new();
            for dish in &known {
                for input in &dish.inputs {
                    let takes = |item| match input {
                        Input::Item { item: i, .. } => *i == item,
                        Input::Tag { tag, .. } => content.items.get(item).tags.contains(tag),
                    };
                    let all = content.crops.iter().filter(|(_, c)| takes(c.item));
                    let all: Vec<CropId> = all.map(|(id, _)| id).collect();
                    if all.is_empty() {
                        continue;
                    }
                    let grown = all.iter().copied().filter(|&c| {
                        farm::grown(&content, &sim.world, c).is_ok()
                            && farm::in_season(&content, &sim.world, c)
                    });
                    let grown: Vec<CropId> = grown.collect();
                    // Out of season, or above the farmer, a stall sells it, it
                    // grows wild, which knows no seasons, or other work gives it.
                    let sold = had.iter().any(|&item| takes(item));
                    assert!(
                        sold || !grown.is_empty(),
                        "{} at {level} in {season:?}: no source",
                        dish.id
                    );
                    fresh.extend(grown);
                }
            }
            fresh.sort_unstable();
            fresh.dedup();
            assert!(
                fresh.len() >= least,
                "{season:?} at {level}: only {} in season",
                fresh.len()
            );
        }
    }
}

#[test]
fn the_page_shows_the_season_and_a_click_plans_a_field_for_it() {
    let Some(mut h) = world() else { return };
    set(&mut h, "farming", 20);
    open(&mut h, "farming", 0);
    let view = farm_of(&h);
    assert_eq!(
        (view.season.id.as_str(), view.season.left.contains('7')),
        ("spring", true)
    );
    let steps = |v: &PlotsView| {
        v.detail
            .steps
            .iter()
            .filter(|s| !s.icon.id.is_empty())
            .count()
    };
    assert_eq!(steps(&view), 4, "a new field comes planned");
    assert!(!has(&view, item::AUTO), "and stays so by itself");
    // One click buys the seed of all four.
    click_hit(&mut h, widget::BUTTON, item::BUY);
    assert!(!has(&farm_of(&h), item::BUY));
    let planned = |h: &mut H| {
        let plots = &sim(h).world.farm.plots;
        plots
            .iter()
            .filter(|p| !p.garden)
            .map(|p| p.auto)
            .collect::<Vec<_>>()
    };
    // One crop changed by hand, the field is the player's own.
    click_hit(&mut h, widget::BUTTON, item::STEP);
    let list = farm_of(&h).choose.unwrap();
    let flax = list.rows.iter().position(|r| r.crop == "flax").unwrap();
    click_hit(&mut h, widget::RECIPE, u32::try_from(flax).unwrap());
    assert_eq!(planned(&mut h), [false, true, true, true]);
    // Two seasons on its crops are out of season, which is marked; the others
    // went with the year.
    let later = at(sim(&mut h), 20, 2);
    *sim(&mut h) = later;
    h.steps(2);
    let view = farm_of(&h);
    assert_eq!(view.season.id, "fall");
    assert!(view.detail.steps[0].off && has(&view, item::BUY));
    click_hit(&mut h, widget::SLOT, 1);
    let view = farm_of(&h);
    assert!(view.detail.steps.iter().all(|s| !s.off));
    click_hit(&mut h, widget::SLOT, 0);
    click_hit(&mut h, widget::BUTTON, item::AUTO);
    let view = farm_of(&h);
    assert!(view.detail.steps.iter().all(|s| !s.off));
    // The list tells what is out of season, and what it does to the soil.
    click_hit(&mut h, widget::BUTTON, item::STEP + 1);
    let list = farm_of(&h).choose.unwrap();
    assert_eq!(
        (list.step, list.wheel.iter().filter(|w| w.1).count()),
        (1, 1)
    );
    // And what good order gives.
    let best = list.wheel.iter().find(|w| w.1).unwrap();
    assert_eq!(list.tip, format!("{} next: 25% more", best.0));
    let oat = list.rows.iter().find(|r| r.crop == "oat").unwrap();
    let cabbage = list.rows.iter().find(|r| r.crop == "cabbage").unwrap();
    assert!(!oat.in_season && cabbage.in_season);
    let at = list.rows.iter().position(|r| r.crop == "oat").unwrap();
    click_hit(&mut h, widget::RECIPE, u32::try_from(at).unwrap());
    let view = farm_of(&h);
    assert!(view.choose.is_none() && view.detail.steps[1].off);
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut over = shell(&h).view().clone();
    over.hover = Some(HoverRef {
        widget: widget::BUTTON.0,
        item: item::STEP + 1,
    });
    let hint = game::shell::hint::of(&over, &game::text::Text::of(&ctx));
    assert!(hint.starts_with("Oats, out of season"), "{hint}");
    // What follows its family is said to give more, in the ground or planned.
    let (bean, _) = sim(&mut h).content.crops.find("clover").unwrap();
    let (leaf, _) = sim(&mut h).content.crops.find("cabbage").unwrap();
    let world = &mut sim(&mut h).world;
    let held = world.farm.plots[1];
    let grows = farm::Growing {
        crop: leaf,
        sown: world.now,
        ripe: world.now,
        off: false,
        cared: 0,
        ql: Ql(200_000),
        picked: 0,
        told: true,
        step: None,
    };
    (world.farm.plots[1].grows, world.farm.plots[1].last) = (Some(grows), Some(bean));
    h.steps(2);
    click_hit(&mut h, widget::SLOT, 1);
    let facts = farm_of(&h).detail.facts;
    assert!(
        facts.iter().any(|f| f.label == "Harvest, 25% more"),
        "{facts:?}"
    );
    sim(&mut h).world.farm.plots[1] = held;
    click_hit(&mut h, widget::SLOT, 0);
    // It is given to every field.
    click_hit(&mut h, widget::BUTTON, item::ALL);
    let plots = &sim(&mut h).world.farm.plots;
    let first = plots[0].steps();
    assert!(plots.iter().all(|p| p.garden || p.steps() == first));
}

#[test]
fn a_rotation_given_to_every_field_goes_on_in_all_of_them_with_seed_from_one_click() {
    let Some(mut h) = world() else { return };
    set(&mut h, "farming", 20);
    let content = Arc::clone(&sim(&mut h).content);
    let id = |crop: &str| content.crops.find(crop).unwrap().0;
    let rotation = ["barley", "clover", "lettuce", "potato"].map(id);
    // Barley alone grows in every field, and is ripe.
    let world = &mut sim(&mut h).world;
    world.coins = rules::units::Coins(1_000_000);
    let plots = farm::plots(&content, world).into_owned();
    world.farm.plots = plots;
    let command = Command::Farm(farm::FarmCmd::PlanAll { crop: rotation[0] });
    let all = content.crops.get(rotation[0]).seed * 4;
    let barley = content.crops.get(rotation[0]).plant;
    world.grant(&content, barley, all, Ql(200_000));
    sim(&mut h)
        .apply_to(&command, &mut VecSink::default())
        .unwrap();
    open(&mut h, "farming", 0);
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 2 * 86_400);
    // The other crops are put after it in the first field, and given to all.
    for (step, crop) in (0u32..).zip(rotation).skip(1) {
        click_hit(&mut h, widget::BUTTON, item::STEP + step);
        let list = farm_of(&h).choose.unwrap();
        let row = list.rows.iter().position(|r| r.id == crop.0).unwrap();
        click_hit(&mut h, widget::RECIPE, u32::try_from(row).unwrap());
    }
    click_hit(&mut h, widget::BUTTON, item::ALL);
    assert!(!has(&farm_of(&h), item::ALL), "all have it");
    // Fields a save has at different steps are set right by the same click.
    let last = &mut sim(&mut h).world.farm.plots[3];
    (last.turn, last.plan) = (3, Some(rotation[3]));
    if let Some(grows) = &mut last.grows {
        // It is still growing: not only the first to be sown again.
        grows.ripe = rules::Steps(u64::MAX);
    }
    h.steps(1);
    click_hit(&mut h, widget::BUTTON, item::ALL);
    let plots = &mut sim(&mut h).world.farm.plots;
    assert_eq!(plots[3].turn, plots[0].turn);
    if let Some(grows) = &mut plots[3].grows {
        grows.ripe = grows.sown;
    }
    h.steps(1);
    // It says how much seed lacks for all four, and one click buys it.
    let missing = farm_of(&h).detail.trouble.unwrap();
    assert!(missing.starts_with("Seed missing: "), "{missing}");
    for crop in &rotation[1..] {
        let def = content.crops.get(*crop);
        let words = format!("{} ", 4 * def.seed);
        assert!(missing.contains(&words), "{missing}");
    }
    click_hit(&mut h, widget::BUTTON, item::BUY);
    assert!(!has(&farm_of(&h), item::BUY));
    for lap in 1..9 {
        click_hit(&mut h, widget::BUTTON, item::ROUND);
        pass(&mut h, 2 * 86_400);
        let fields = &sim(&mut h).world.farm.plots;
        let grows = fields.iter().filter(|p| !p.garden);
        let grows: Vec<_> = grows.map(|p| p.grows.map(|g| g.crop)).collect();
        assert_eq!(grows, [Some(rotation[lap % 4]); 4], "round {lap}");
        // The seasons are another test's.
        sim(&mut h).world.farm.year = farm::Year::default();
        h.steps(1);
    }
}

#[test]
fn one_plant_given_to_every_bed_is_bought_and_planted_for_all() {
    let Some(mut h) = world() else { return };
    set(&mut h, "farming", 20);
    sim(&mut h).world.coins = rules::units::Coins(1_000_000);
    open(&mut h, "farming", 1);
    click_hit(&mut h, widget::BUTTON, item::CHANGE);
    click_hit(&mut h, widget::RECIPE, 0);
    click_hit(&mut h, widget::BUTTON, item::ALL);
    click_hit(&mut h, widget::BUTTON, item::BUY);
    assert!(!has(&farm_of(&h), item::BUY));
    click_hit(&mut h, widget::BUTTON, item::ROUND);
    pass(&mut h, 3_600);
    let beds = &sim(&mut h).world.farm.plots;
    let beds = beds.iter().filter(|p| p.garden);
    let grows: Vec<_> = beds.map(|p| p.grows.map(|g| g.crop)).collect();
    assert!(grows.len() > 1 && grows.iter().all(|g| g.is_some() && *g == grows[0]));
}

#[test]
fn a_season_that_turns_is_told_of_once_the_farm_is_there() {
    let Some(mut h) = world() else { return };
    let turns = rules::Event::Farm(farm::FarmEvent::Season {
        season: Season::Winter,
    });
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let told = |sim: &Sim| pages::plots::news(&turns, sim, &game::text::Text::of(&ctx));
    let now = sim(&mut h).clone();
    assert!(told(&now).is_some_and(|(_, icon)| icon == "season.winter"));
    set(&mut h, "foraging", 1);
    let now = sim(&mut h).clone();
    assert_eq!(told(&now), None);
}

#[test]
fn a_season_that_turned_while_away_is_in_the_report() {
    let Some(mut h) = world() else { return };
    // Three days away from the sixth on: twelve hours count, the date does all.
    pass(&mut h, 5 * 86_400);
    h.show_debug(cheats::AWAY_3D);
    h.steps(120);
    let view = shell(&h).view();
    let Some(modal) = &view.modal else {
        panic!("no report");
    };
    let body = format!("{modal:?}");
    assert!(body.contains("Summer has begun"), "{body}");
}

#[test]
fn every_crop_can_be_started_from_the_stall_and_the_first_with_a_new_games_money() {
    let Some(sim) = content() else { return };
    let content = &sim.content;
    let shops = |h: &H| match &shell(h).view().page {
        PageView::Shop(view) => view.tabs.iter().filter(|t| t.closed.is_none()).count(),
        other => panic!("no shop: {other:?}"),
    };
    // The stall opens with the farm.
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
            // The seed comes so many at a time.
            first += total_price(offer, 0, crop.seed.div_ceil(offer.pack)).0;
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
