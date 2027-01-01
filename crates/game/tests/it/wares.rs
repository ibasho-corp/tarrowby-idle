//! The ware of a recipe by the mouse (ticket 0691): its row on a sheet and on a
//! load, held and not, and the click that goes where it is made. On the game's
//! own content (the private files' alone).

use game::pages::{kitchen, source};
use game::shell::intent::PageRef;
use game::shell::state::UiState;
use game::shell::{Shell, cheats, guide};
use game::skin::laid::{self, What};
use game::skin::widget;
use game::text::Text;
use game::view::PageView;
use rules::Sim;
use rules::content::kinds::action::Input;
use rules::kitchen::Vessel;

use crate::{H, click_hit, fits, hit_px, in_the_world};

fn shell(h: &mut H) -> &mut Shell {
    let shell = h.screen_mut::<Shell>();
    shell.unwrap_or_else(|| panic!("no shell"))
}

fn sim(h: &mut H) -> &mut Sim {
    &mut shell(h).session_mut().sim
}

/// A world with wares and the levels for them, or none on the public files.
fn world() -> Option<H> {
    let mut h = in_the_world();
    sim(&mut h).content.items.find("crucible")?;
    h.show_debug(&[cheats::SKILL_50, cheats::WARES, cheats::FIND_ALL].join(","));
    h.steps(2);
    Some(h)
}

/// Goes to `action`'s sheet; the hit of its ware, and whether it is used.
fn to(h: &mut H, action: &str) -> (u32, bool) {
    let now = sim(h).clone();
    let found = now.content.actions.find(action);
    let (id, _) = found.unwrap_or_else(|| panic!("no {action}"));
    let place = source::place_of_work(&now, id);
    let place = place.unwrap_or_else(|| panic!("{action} has no page"));
    guide::go_to(shell(h).ui_mut(), &now, &place);
    h.steps(2);
    let ware = match &shell(h).view().page {
        PageView::Workbench(view) => view.detail.as_ref().and_then(|d| d.ware.clone()),
        PageView::Loads(view) => {
            let row = view.rows.iter().position(|r| r.selected);
            assert!(row.is_some(), "{action}");
            view.detail.as_ref().and_then(|d| d.ware.clone())
        }
        other => panic!("{action} is on {other:?}"),
    };
    let ware = ware.unwrap_or_else(|| panic!("{action} shows no ware"));
    (ware.need.hit, ware.used)
}

/// Without a single `ware`.
fn without(h: &mut H, ware: &str) {
    let world = sim(h);
    let found = world.content.items.find(ware);
    let (item, _) = found.unwrap_or_else(|| panic!("no {ware}"));
    world.world.bank.stacks.retain(|key, _| key.item != item);
}

/// A sheet with much room, a crowded one, and a load.
const SHEETS: [(&str, &str); 3] = [
    ("alloy_steel", "crucible"),
    ("make_fish_stew", "clay_bowl"),
    ("steep_mint_tonic", "clay_jar"),
];

/// With none held the row stays, and a click on it goes to the pottery.
#[test]
fn a_click_on_a_ware_goes_where_it_is_made() {
    let Some(mut h) = world() else { return };
    for (action, ware) in SHEETS {
        let (hit, used) = to(&mut h, action);
        assert!(used, "{action}");
        assert!(hit_px(&h, widget::NEED, hit).is_some(), "{action}");
        without(&mut h, ware);
        let (hit, used) = to(&mut h, action);
        assert!(!used, "{action}");
        click_hit(&mut h, widget::NEED, hit);
        assert_eq!(shell(&mut h).view().header.page, "pottery", "{action}");
    }
}

/// Its row leaves nothing out of its box, held or not, with the longest names.
#[test]
fn a_ware_has_room_on_every_kind_of_sheet() {
    for (action, ware) in SHEETS {
        for held in [true, false] {
            let Some(mut h) = world() else { return };
            if !held {
                without(&mut h, ware);
            }
            to(&mut h, action);
            fits::check(&mut h, &format!("{action}, held: {held}"));
        }
    }
}

/// The longest line of a new dish on the Discover tab, its ware said too, stays in its
/// box.
#[test]
fn a_new_dish_has_room_for_what_its_ware_adds() {
    let Some(mut h) = world() else { return };
    sim(&mut h).world.bank.slots = 5_000;
    h.show_debug(cheats::HOARD);
    h.steps(2);
    let world = sim(&mut h);
    world.world.kitchen.learned.clear();
    let now = world.clone();
    let content = now.content.clone();
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let text = Text::over(&ctx, &content.text);
    let longest = content.kitchen.hidden.iter().filter_map(|&action| {
        let def = content.actions.get(action);
        let vessel = Vessel::of(def);
        let mut ui = UiState {
            page: PageRef::Page("cooking".to_owned()),
            ..UiState::default()
        };
        ui.kitchen.vessel = content.kitchen.vessels.iter().position(|v| *v == vessel);
        let one = |input: &Input| match input {
            Input::Item { item, .. } => Some(*item),
            Input::Tag { tag, .. } => content.items_with_tag.get(tag)?.first().copied(),
        };
        ui.kitchen.slots = def.inputs.iter().filter_map(one).collect();
        let view = kitchen::build(&now, &ui, &text);
        let says = !view.lacking && view.cost.contains(" adds ");
        says.then_some((view.cost.len(), ui.kitchen))
    });
    let longest = longest.max_by_key(|(len, _)| *len);
    let (_, picked) = longest.unwrap_or_else(|| panic!("no new dish with a ware"));
    let tab = content.pages.iter().find(|(_, p)| p.id == "cooking");
    let tab = tab.and_then(|(_, page)| kitchen::tab(&now, page));
    let ui = shell(&mut h).ui_mut();
    ui.page = PageRef::Page("cooking".to_owned());
    h.steps(1);
    click_hit(&mut h, widget::TAB, tab.map_or(0, u32::from));
    shell(&mut h).ui_mut().kitchen = picked;
    h.steps(2);
    let PageView::Kitchen(view) = shell(&mut h).view().page.clone() else {
        panic!("not on Discover");
    };
    assert!(view.cost.contains(" adds "), "{}", view.cost);
    fits::check_as_it_is(&mut h, &view.cost);
}

/// Every ingredient of a dish to find has room for its name under its slot, whichever
/// dish the scene above comes to.
#[test]
fn every_ingredient_has_room_for_its_name_under_its_slot() {
    let Some(mut h) = world() else { return };
    sim(&mut h).world.kitchen.learned.clear();
    h.show_debug(cheats::INGREDIENTS);
    h.steps(2);
    let now = sim(&mut h).clone();
    let content = &now.content;
    let items: Vec<_> = rules::kitchen::wanted_items(&now).into_iter().collect();
    assert!(items.len() > 50, "{}", items.len());
    let tab = content.pages.iter().find(|(_, p)| p.id == "cooking");
    let tab = tab.and_then(|(_, page)| kitchen::tab(&now, page));
    shell(&mut h).ui_mut().page = PageRef::Page("cooking".to_owned());
    h.steps(1);
    click_hit(&mut h, widget::TAB, tab.map_or(0, u32::from));
    let mut cut = Vec::new();
    for some in items.chunks(rules::kitchen::SLOTS) {
        shell(&mut h).ui_mut().kitchen.slots = some.to_vec();
        h.steps(2);
        let PageView::Kitchen(view) = shell(&mut h).view().page.clone() else {
            panic!("not on Discover");
        };
        assert_eq!(view.slots.len(), some.len());
        laid::watch();
        h.steps(1);
        let drawn = laid::taken().into_iter().filter_map(|one| match one.what {
            What::Words(words) => Some(words),
            _ => None,
        });
        let drawn: Vec<_> = drawn.collect();
        for slot in &view.slots {
            // On one line, or on two broken at a space.
            let own = |words: &String| slot.name.starts_with(words.as_str());
            let whole = drawn.iter().filter(|words| own(words)).any(|first| {
                let rest = slot.name[first.len()..].trim_start();
                rest.is_empty() || drawn.iter().any(|words| words == rest)
            });
            if !whole {
                cut.push(slot.name.clone());
            }
        }
    }
    assert!(cut.is_empty(), "{cut:?}");
}

/// The notice of the first use is read whole.
#[test]
fn the_notice_of_the_first_use_is_not_cut_short() {
    let Some(mut h) = world() else { return };
    h.show_debug("show_ware_used");
    h.wait(0.6);
    laid::watch();
    h.steps(1);
    let all = laid::taken();
    let words = all.iter().filter_map(|one| match &one.what {
        What::Words(text) if text.contains("clay jar") => Some(text.as_str()),
        _ => None,
    });
    let words: Vec<_> = words.collect();
    let says = "It is never used up.";
    assert!(words.iter().any(|w| w.ends_with(says)), "{words:?}");
}

/// A load's ware stands clear of the line over the buttons, under two ingredients.
#[test]
fn the_ware_of_a_load_stands_clear_of_the_line_under_it() {
    let Some(mut h) = world() else { return };
    to(&mut h, "steep_mint_tonic");
    laid::watch();
    h.steps(1);
    let all = laid::taken();
    let row = all.iter().find(|one| {
        matches!(&one.what, What::Words(text) if text == "Clay jar") && one.rect.x < 800
    });
    let row = row.unwrap_or_else(|| panic!("no row")).rect;
    let buttons = all.iter().filter(|one| one.what == What::Button);
    let below = buttons.map(|b| b.rect.y).filter(|y| *y > row.y).min();
    // The line is 8 over them.
    let line = below.unwrap_or_else(|| panic!("no button")) - 8;
    assert!(row.y + row.h <= line, "{row:?}, the line at {line}");
}
