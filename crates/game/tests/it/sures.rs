//! The materials that make a thing Rare for certain, where the player meets them (ticket
//! 0787): the strap of a recipe, the bank, the card of a find and the away report. The
//! public files have none of them.

use game::pages::bank::{Do, SlotMark};
use game::pages::bank_select::{ALL, SELECT};
use game::pages::{rares, source};
use game::shell::Shell;
use game::shell::finds::hit;
use game::shell::guide;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::overlay::{AwayView, FindView};
use game::view::{ModalBody, PageView};
use rules::content::kinds::action::Input;
use rules::rarity::{pass, sure};
use rules::refusal::Refusal;
use rules::state::{StackKey, Until};
use rules::{ActionId, Command, Holding, Ql, Sim};
use shuyi::ui::frame::WidgetKey;

use crate::bank::{self as rooms, bank, go, shell};
use crate::{H, click_hit, in_the_world};

const IDS: [&str; 3] = ["prime_hide", "pure_lump", "clear_heartwood"];

fn sim(h: &H) -> &Sim {
    &shell(h).session().sim
}

fn sim_mut(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>();
    &mut shell
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .sim
}

/// Clicks `widget`'s hit `item`, and lets the page show what came of it.
fn press(h: &mut H, widget: WidgetKey, item: usize) {
    // What was just shown can be pressed only once it could be read.
    h.steps(game::pointing::WAIT);
    rooms::press(h, widget, item);
    h.steps(2);
}

/// A game with one of each, all skills at 50 and none of the finds told of.
fn with_them() -> Option<(H, [StackKey; 3])> {
    if !game::has_private_files() {
        return None;
    }
    let mut h = in_the_world();
    h.show_debug("cheat_skill_50");
    h.show_debug("cheat_sures");
    h.steps(1);
    let keys = IDS.map(|id| {
        let found = sim(&h).content.items.find(id);
        let (item, _) = found.unwrap_or_else(|| panic!("no {id}"));
        let mut held = sim(&h).world.bank.stacks_of(item);
        held.next().unwrap_or_else(|| panic!("no {id}")).0
    });
    Some((h, keys))
}

/// Gives all that `action` takes, and opens its sheet.
fn at(h: &mut H, action: ActionId) {
    let content = sim(h).content.clone();
    let of = |input: &Input| match input {
        Input::Item { item, count, .. } => (*item, *count),
        Input::Tag { tag, count, .. } => {
            let mut all = content.items.iter();
            let one = all.find(|(_, def)| def.tags.contains(tag));
            (one.unwrap_or_else(|| panic!("nothing of a kind")).0, *count)
        }
    };
    let world = &mut sim_mut(h).world;
    world.bank.slots = 5_000;
    for (item, count) in content.actions.get(action).inputs.iter().map(of) {
        world.grant(&content, item, count, Ql(40 * Ql::SCALE));
    }
    let now = sim(h).clone();
    let place = source::place_of_work(&now, action).unwrap_or_else(|| panic!("no place"));
    let shell = h.screen_mut::<Shell>();
    guide::go_to(
        shell.unwrap_or_else(|| panic!("no shell")).ui_mut(),
        &now,
        &place,
    );
    h.steps(1);
}

fn strap(h: &H) -> Option<&rares::StrapView> {
    match &shell(h).view().page {
        PageView::Workbench(bench) => bench.detail.as_deref()?.rare.as_ref(),
        _ => None,
    }
}

/// The first recipe open now that takes `key` and wants nothing but material.
fn recipe(h: &H, key: StackKey) -> ActionId {
    let all = rares::recipes(sim(h), Holding::Stack(key)).into_iter();
    let material = |why: &Refusal| matches!(why, Refusal::NoInputs(_) | Refusal::NoneOf(_));
    let mut open = all.filter(|&id| {
        let plan = sim(h).plan(id, None);
        plan.is_ok_and(|plan| plan.missing.iter().all(material))
    });
    open.next().unwrap_or_else(|| panic!("no recipe takes it"))
}

#[test]
fn a_recipe_for_one_thing_offers_it_and_says_the_real_odds() {
    let Some((mut h, keys)) = with_them() else {
        return;
    };
    for channel in ["cheat_all_tools", "cheat_homestead_all"] {
        h.show_debug(channel);
    }
    h.steps(1);
    for (key, name) in keys
        .into_iter()
        .zip(["prime hide", "pure lump", "clear heartwood"])
    {
        let action = recipe(&h, key);
        at(&mut h, action);
        h.steps(game::pointing::WAIT);
        let id = sim(&h).content.actions.get(action).id.clone();
        let shown = strap(&h)
            .unwrap_or_else(|| panic!("no strap at {id}"))
            .clone();
        let tray = (hit::PICK..).zip(&shown.trays);
        let mut tray = tray.filter(|(_, tray)| tray.name.to_lowercase() == format!("rare {name}"));
        let (place, tray) = tray.next().unwrap_or_else(|| panic!("{id}: {shown:?}"));
        assert_eq!(tray.says, format!("Click to use 1 × rare {name}"));
        assert_eq!(tray.count, "0 / 1", "one a job");
        click_hit(&mut h, widget::FIND, place);
        let chosen = strap(&h).unwrap_or_else(|| panic!("no strap"));
        assert_eq!(chosen.odds, "Rare 96.6%, Masterwork 3.1%, Fabled 0.3%");
        assert_eq!(chosen.trays[0].count, "1 / 1");
        assert_eq!(
            chosen.trays[0].says,
            format!("Click to take out the rare {name}")
        );
        click_hit(&mut h, widget::FIND, hit::PICK);
        let left = strap(&h).map(|strap| strap.picked.len());
        assert_eq!(left, Some(0));
        // Without the material there is no tray.
        let held = sim_mut(&mut h).world.bank.stacks.remove(&key);
        h.steps(1);
        assert_eq!(strap(&h), None, "{id}");
        sim_mut(&mut h)
            .world
            .bank
            .stacks
            .extend(held.map(|held| (key, held)));
    }
}

#[test]
fn a_recipe_for_many_things_offers_none() {
    let Some((mut h, keys)) = with_them() else {
        return;
    };
    let content = sim(&h).content.clone();
    for key in keys {
        // Its kind goes in, and a stack or several come out.
        let many = content.actions.iter().find(|(id, def)| {
            let takes = def.inputs.iter();
            let mut takes = takes.filter(|i| sure::stands_for(&content, key.item, i));
            takes.next().is_some()
                && !sure::makes_one(&content, def)
                && sim(&h).unlocked(*id)
                && source::place_of_work(sim(&h), *id).is_some()
        });
        let (action, def) = many.unwrap_or_else(|| panic!("no such recipe"));
        let what = Holding::Stack(key);
        assert_eq!(pass::most(&content, &sim(&h).world.bank, def, what), 0);
        at(&mut h, action);
        h.steps(game::pointing::WAIT);
        let trays = strap(&h).map_or(0, |strap| strap.trays.len());
        assert_eq!(trays, 0, "{}", def.id);
    }
}

#[test]
fn the_sheet_says_what_it_does_and_leads_to_its_recipes_and_its_source() {
    let Some((mut h, keys)) = with_them() else {
        return;
    };
    for (key, page) in keys.into_iter().zip(["tracking", "mining", "woodcutting"]) {
        go(&mut h, &PageRef::Bank);
        let what = Holding::Stack(key);
        let pick = |h: &mut H| {
            let slot = bank(h).slots.iter().position(|slot| slot.holding == what);
            press(h, widget::SLOT, slot.unwrap_or_else(|| panic!("no slot")));
        };
        pick(&mut h);
        let view = bank(&h);
        let sheet = view.detail.unwrap_or_else(|| panic!("no sheet"));
        let id = sim(&h).content.items.get(key.item).id.clone();
        assert!(
            sheet.about.starts_with("Used in place of one "),
            "{}",
            sheet.about
        );
        assert!(sheet.about.ends_with(" Rare or better."), "{}", sheet.about);
        assert_eq!(sheet.rarity, 1);
        let slot = view.slots.iter().find(|slot| slot.holding == what);
        let does = slot.unwrap_or_else(|| panic!("no slot")).does.clone();
        // The search box is button 0.
        let place = |what| {
            let at = does.iter().position(|does| *does == what);
            1 + at.unwrap_or_else(|| panic!("{id}: no {what:?} in {does:?}"))
        };
        // It is never bundled, and no work brings it that could be sold as it is made.
        assert!(!does.contains(&Do::Bundle));
        let content = sim(&h).content.clone();
        let mut work = content.actions.iter();
        assert!(work.all(|(_, def)| def.outputs.iter().all(|out| out.item != key.item)));
        // Selling asks first.
        press(&mut h, widget::BUTTON, place(Do::SellOne));
        let asks = shell(&h).view().modal.as_ref().map(|modal| &modal.body);
        assert!(
            matches!(asks, Some(ModalBody::Confirm(_))),
            "{id}: {asks:?}"
        );
        press(&mut h, widget::MODAL, 1);
        assert_eq!(sim(&h).world.bank.count(key), 1);
        // The list of its recipes says what comes out.
        press(&mut h, widget::BUTTON, place(Do::Use));
        let list = shell(&h).view().modal.as_ref().map(|modal| &modal.body);
        let Some(ModalBody::Uses(list)) = list else {
            panic!("no list: {list:?}");
        };
        assert!(!list.rows.is_empty(), "{id}");
        assert!(list.rows.iter().all(|row| row.note == "Rare or better"));
        let there = h.screen_mut::<Shell>();
        there.unwrap_or_else(|| panic!("no shell")).ui_mut().modal = None;
        h.steps(1);
        let label = &sheet.buttons[place(Do::Source) - 1].label;
        let name = &content.text[&format!("page.{page}")];
        assert_eq!(*label, format!("Go to {name}"));
        press(&mut h, widget::BUTTON, place(Do::Source));
        assert_eq!(shell(&h).ui().page.id(), page, "{id}");
    }
}

#[test]
fn nothing_takes_it_by_itself() {
    let Some((mut h, keys)) = with_them() else {
        return;
    };
    let there = |h: &H| keys.map(|key| sim(h).world.bank.count(key));
    // All that is shown, and it isn't among it; a click on its tray chooses it.
    go(&mut h, &PageRef::Bank);
    press(&mut h, widget::BUTTON, SELECT as usize);
    press(&mut h, widget::BUTTON, ALL as usize);
    let chosen = bank(&h)
        .select
        .unwrap_or_else(|| panic!("not selecting"))
        .chosen;
    assert_ne!(chosen.len(), 0);
    for key in keys {
        let what = Holding::Stack(key);
        assert!(chosen.iter().all(|one| one.what != what));
        let slot = |h: &H| {
            let mut all = bank(h).slots.into_iter().enumerate();
            let slot = all.find(|(_, slot)| slot.holding == what);
            slot.unwrap_or_else(|| panic!("no slot"))
        };
        assert!(slot(&h).1.has(SlotMark::Open));
        let at = slot(&h).0;
        press(&mut h, widget::SLOT, at);
        assert!(slot(&h).1.has(SlotMark::Ticked));
    }
    assert_eq!(there(&h), [1; 3]);
}

/// The card of the find, and how often a toast tells of it too.
fn card(h: &H) -> Option<(&FindView, usize)> {
    let view = shell(h).view();
    let rare = |toast: &&game::view::ToastView| toast.text.starts_with("Rare item");
    Some((view.find.as_ref()?, view.toasts.iter().filter(rare).count()))
}

/// Follows the first trail, which [`with_them`] left a sign from its end.
fn follow(h: &mut H) {
    let trails = sim(h).content.actions.iter();
    let trails = trails.filter_map(|(id, def)| def.trail.map(|_| (def.difficulty, id)));
    let (_, action) = trails.min().unwrap_or_else(|| panic!("no trail"));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    let shell = h.screen_mut::<Shell>();
    let done = shell
        .unwrap_or_else(|| panic!("no shell"))
        .session_mut()
        .apply(&start);
    done.unwrap_or_else(|why| panic!("{why:?}"));
}

#[test]
fn one_found_has_a_card_that_says_what_it_does() {
    let Some((mut h, [hide, ..])) = with_them() else {
        return;
    };
    follow(&mut h);
    for _ in 0..3_000 {
        h.steps(1);
        if card(&h).is_some() {
            break;
        }
    }
    assert_eq!(sim(&h).world.bank.count(hide), 2);
    let (find, toasts) = card(&h).unwrap_or_else(|| panic!("no card"));
    assert_eq!((find.name.as_str(), find.rarity), ("Rare prime hide", 1));
    assert_eq!(
        find.line,
        "Use 1 in a recipe to make a Rare item or better."
    );
    assert_eq!(find.buttons.len(), 2, "see it, use it");
    assert_eq!(toasts, 0, "told once");
    // No luck was in it.
    let words = h.ctx().text("log.lucky").to_owned();
    assert!(
        shell(&h)
            .view()
            .toasts
            .iter()
            .all(|toast| toast.text != words)
    );
}

/// `seconds` away; plays until the run is closed.
fn away(h: &mut H, seconds: u64) {
    let shell = h.screen_mut::<Shell>();
    let session = shell.unwrap_or_else(|| panic!("no shell")).session_mut();
    let gone = session.apply(&Command::Away { seconds });
    gone.unwrap_or_else(|why| panic!("{why:?}"));
    for _ in 0..4_000 {
        h.steps(1);
        if sim(h).world.away.is_none() {
            break;
        }
    }
    h.steps(2);
}

fn report(h: &H) -> Option<&AwayView> {
    match shell(h).view().modal.as_ref().map(|modal| &modal.body) {
        Some(ModalBody::Away(view)) => Some(view),
        _ => None,
    }
}

#[test]
fn the_report_of_a_time_away_counts_them_and_a_short_one_has_the_card() {
    for (seconds, whole) in [(48 * 3_600, true), (120, false)] {
        let Some((mut h, [hide, ..])) = with_them() else {
            return;
        };
        follow(&mut h);
        away(&mut h, seconds);
        let came = sim(&h).world.bank.count(hide) - 1;
        assert!(came > 0, "{seconds}");
        if !whole {
            assert!(report(&h).is_none() && card(&h).is_some());
            continue;
        }
        assert!(came > 1);
        let report = report(&h).unwrap_or_else(|| panic!("no report"));
        let all = report.sections.iter();
        let all: Vec<_> = all
            .flat_map(|section| {
                section
                    .rows
                    .iter()
                    .map(move |row| (section.id.as_str(), row))
            })
            .filter(|(_, row)| row.id == "prime_hide")
            .collect();
        let [("found", row)] = all.as_slice() else {
            panic!("not told once: {all:?}");
        };
        assert_eq!(row.note.trim_start_matches('+'), came.to_string());
        assert_eq!((row.name.as_str(), row.rarity), ("Rare prime hide", 1));
        assert!(row.value.starts_with("Quality "), "{}", row.value);
    }
}
