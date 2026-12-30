//! What a click does ends where it changes what is on screen (ticket 0641):
//! after every change of screen, window, page, tab, menu and list, the still
//! pointer points at nothing that came up under it, and the second press of a
//! double click does nothing there. The walk goes over every page and tab of the
//! menu, so a new page is looked at once it is in the menu.

use std::collections::BTreeSet;

use game::credits::CreditsScreen;
use game::pages::almanac::book;
use game::session::Session;
use game::shell::Shell;
use game::shell::intent::{ModalOpen, PageRef};
use game::shell::modal::hit::{CLOSE, OUTSIDE};
use game::shell::off;
use game::shell::pause::{PauseChoice, PauseMenu};
use game::shell::scroll::{Bar, Part, item, window};
use game::shell::state::{Shown, UiState};
use game::skin::widget;
use game::title::Title;
use game::view::HoverRef;
use game::view::header::MENU;
use game::view::overlay::ToastKind;
use game::view::sidebar::RowKind;
use rules::Command;
use shuyi::ui::RawInputEvent;
use shuyi::ui::frame::{Hit, WidgetKey};

use crate::{H, choose_in_menu, click_hit, click_key, hit_px, in_the_world};

/// What is on screen: the screens, what the world's shows, and what was asked of
/// the world so far.
#[derive(Debug, PartialEq)]
struct Seen {
    screens: Vec<&'static str>,
    shown: Option<Shown>,
    asks: bool,
    commands: usize,
}

fn seen(h: &H) -> Seen {
    let shell = h.screen::<Shell>();
    let asked = |c: &&Command| !matches!(c, Command::Advance { .. });
    Seen {
        screens: h.screens(),
        shown: shell.map(|s| {
            let away = s.session().sim.world.away.is_some();
            s.ui().shown(s.view().modal.is_some(), away)
        }),
        asks: h
            .screen::<Title>()
            .is_some_and(|t| t.view(h.ctx()).asking.is_some()),
        commands: shell.map_or(0, |s| {
            s.session().ring.commands().iter().filter(asked).count()
        }),
    }
}

/// What the screen on top says the pointer is over.
fn over(h: &H) -> Option<HoverRef> {
    match h.screens().last().copied() {
        Some("shell") => h.screen::<Shell>()?.view().hover,
        Some("pause") => h.screen::<PauseMenu>()?.view(h.ctx()).hover,
        Some("credits") => h.screen::<CreditsScreen>()?.view(h.ctx()).hover,
        _ => h.screen::<Title>()?.pointed(),
    }
}

/// Whether `on` is a notice that came in by itself in the last three steps: the
/// work under way found something just then, whatever was clicked.
fn came_in(h: &H, on: HoverRef) -> bool {
    let shell = h.screen::<Shell>().filter(|_| on.widget == widget::TOAST.0);
    let toasts = shell.map(|s| &s.view().toasts);
    let nth = usize::try_from(on.item).unwrap_or(usize::MAX);
    let toast = toasts.and_then(|all| all.get(nth));
    toast.is_some_and(|t| t.age < 3 && t.kind == ToastKind::Got)
}

/// What the world's screen keeps that a click may change, but for where the
/// pointer is.
fn kept(h: &H) -> Option<UiState> {
    let shell = h.screen::<Shell>()?;
    let mut ui = shell.ui().clone();
    (ui.hover, ui.held, ui.modal_age, ui.aim) = (None, false, 0, None);
    (ui.toasts, ui.finds, ui.guide, ui.news) = <_>::default();
    ui.led = None;
    // What a fight that goes on writes by itself, whenever a blow lands.
    ui.loot = <_>::default();
    // When work ends is worked out anew every 20 seconds, click or no click.
    ui.ends = <_>::default();
    // The last number given to a thing, which work that goes on makes higher.
    (ui.bank.follow, ui.pantry.follow, ui.upgrade.follow) = <_>::default();
    // The open page of the Almanac is written again every second.
    let typing = ui.almanac.search.typing.clone();
    ui.almanac.stale();
    ui.almanac.search.typing = typing;
    Some(ui)
}

/// Whether nothing changes on a click on some of `widget`: a tab, a row or a
/// thing that shows already, a notice, which [`kept`] leaves out.
fn may_rest(widget: WidgetKey) -> bool {
    [
        widget::SIDEBAR,
        widget::HEADER,
        widget::TAB,
        widget::RECIPE,
        widget::SLOT,
        widget::RANCH,
        widget::NEED,
        widget::YARD,
        widget::PET,
        widget::TOAST,
        widget::FIND,
        widget::GUIDE,
    ]
    .contains(&widget)
}

/// Whether the page shown is the Almanac's.
fn in_the_book(h: &H) -> bool {
    let shell = h.screen::<Shell>();
    shell.is_some_and(|s| s.ui().page == PageRef::Almanac)
}

/// Clicks `(x, y)`, and if that changed what is on screen, clicks it once more
/// without moving: what the second click did, or the still pointer pointed at,
/// in words. Says whether the screen changed.
fn twice(h: &mut H, (x, y): (i32, i32), place: &str, faults: &mut Vec<String>) -> bool {
    let before = seen(h);
    let under = over(h);
    let was_book = in_the_book(h);
    let there = |h: &H| h.game().buffer().hit_at(x, y).map(HoverRef::of);
    let was = there(h);
    // A way to fight that is chosen, and what the engine's settings keep.
    let chosen = ["combat ", "settings "];
    // The hand shows over what a click does something on, and only there.
    let on = h.game().buffer().hit_at(x, y);
    let does = on.zip(h.screen::<Shell>());
    let does = does.map(|(on, shell)| (on, off::does(shell.view(), on)));
    if does.is_some_and(|(_, does)| !does) && before.screens.last() == Some(&"shell") {
        // What does nothing isn't said to do something on a click.
        h.point(x, y);
        let hint = h.screen::<Shell>().map(|s| s.view().hint.clone());
        let hint = hint.unwrap_or_default();
        if hint.starts_with("Click to ") {
            faults.push(format!("{place}: it is off, and its hint says {hint:?}"));
        }
    }
    let state = kept(h);
    h.click(x, y);
    let after = seen(h);
    let mut now = kept(h);
    if let (Some((_, false)), Some(was), Some(now)) = (does, &state, &mut now) {
        // Any click at all ends the search's typing.
        now.bench.search.typing.clone_from(&was.bench.search.typing);
        let typing = was.room().search.typing.clone();
        now.room_mut().search.typing = typing;
    }
    let did = before != after || state != now;
    if let Some((on, does)) = does.filter(|(..)| before.screens.last() == Some(&"shell"))
        && does != did
        && !(does && (may_rest(on.widget) || chosen.iter().any(|page| place.starts_with(page))))
    {
        let words = |ui: &Option<UiState>| format!("{ui:#?}");
        let (was, is) = (words(&state), words(&now));
        let line = was.lines().zip(is.lines()).find(|(a, b)| a != b);
        faults.push(format!(
            "{place}: a hand says {does}, a click does something: {did} ({line:?})"
        ));
    }
    if (&after.screens, &after.shown, after.asks) == (&before.screens, &before.shown, before.asks) {
        // The same page: what lies there now may be another thing all the same.
        let now = there(h);
        if now != was {
            h.steps(3);
            if let Some(still) = over(h).filter(|still| !came_in(h, *still)) {
                faults.push(format!("{place}: {was:?} gave way to {still:?}"));
            }
            let first = seen(h);
            h.click(x, y);
            let second = seen(h);
            if first != second {
                faults.push(format!(
                    "{place}: {was:?} gave way to {now:?}, and a second click makes {first:?} {second:?}"
                ));
            }
        }
        return false;
    }
    h.steps(3);
    let still = over(h);
    // The menu, the header and the tabs beside the page stay as they were, and so
    // do Back, Forward and Contents over every page of the Almanac.
    let over_book = was_book && in_the_book(h);
    let stays = after.screens == before.screens
        && still.is_some_and(|on| {
            [widget::SIDEBAR.0, widget::HEADER.0, widget::TAB.0].contains(&on.widget)
                || (over_book && on.widget == widget::BUTTON.0 && book::stays(on.item))
        });
    if still.is_some() && !stays {
        faults.push(format!(
            "{place}: the still pointer ({under:?} before) is over {still:?}"
        ));
    }
    let hint = h.screen::<Shell>().map(|s| s.view().hint.clone());
    if still.is_none() && hint.as_ref().is_some_and(|hint| !hint.is_empty()) {
        faults.push(format!("{place}: the hint says {hint:?}"));
    }
    if !stays {
        let first = seen(h);
        h.click(x, y);
        let second = seen(h);
        if first != second {
            faults.push(format!(
                "{place}: a second click makes {first:?} {second:?}"
            ));
        }
    }
    true
}

/// Fails with `faults`.
fn none(faults: &[String]) {
    assert!(
        faults.is_empty(),
        "{}:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

#[test]
fn new_game_says_nothing_of_the_card_under_the_pointer() {
    let mut h = game::game().harness();
    let view = crate::title_view(&h);
    let word = h.ctx().text("title.new_game").to_owned();
    let row = view.labels.iter().position(|l| *l == word).unwrap();
    let at = hit_px(&h, view.menu.widget, u32::try_from(row).unwrap()).unwrap();
    let mut faults = Vec::new();
    assert!(twice(&mut h, at, "New game", &mut faults));
    none(&faults);
    assert_eq!(h.screens(), ["title", "shell"]);
    // Once it moves, it points again.
    let (x, y) = hit_px(&h, widget::SIDEBAR, 0).unwrap();
    h.point(x, y);
    assert_eq!(over(&h).map(|on| on.widget), Some(widget::SIDEBAR.0));
}

/// Every screen, by what opens and closes it.
#[test]
fn a_click_that_changes_the_screen_never_reaches_the_next() {
    let mut faults = Vec::new();
    // From the menu over the world, by each of its rows and its close mark.
    let rows = PauseMenu::choices(&in_the_world().ctx().platform);
    for (row, choice) in rows.iter().enumerate() {
        if *choice == PauseChoice::Quit {
            continue;
        }
        let mut h = in_the_world();
        let menu = hit_px(&h, widget::HEADER, MENU).unwrap();
        assert!(twice(&mut h, menu, "Menu", &mut faults));
        let at = hit_px(&h, widget::MODAL, u32::try_from(row).unwrap()).unwrap();
        twice(&mut h, at, &format!("the menu's {choice:?}"), &mut faults);
        if *choice == PauseChoice::Title {
            // Each row of a title with a save, and its question's answers.
            for key in [
                "title.new_game",
                "title.replace_no",
                "title.new_game",
                "title.replace_yes",
            ] {
                let view = crate::title_view(&h);
                let word = h.ctx().text(key).to_owned();
                let (on, words) = match view.asking {
                    Some(ask) => (
                        ask.widget,
                        ask.answers.into_iter().map(|a| a.label).collect(),
                    ),
                    None => (view.menu.widget, view.labels),
                };
                let row = words.iter().position(|w| *w == word).unwrap();
                let at = hit_px(&h, on, u32::try_from(row).unwrap()).unwrap();
                assert!(twice(&mut h, at, key, &mut faults), "{key}");
            }
            choose_in_menu(&mut h, PauseChoice::Title);
            click_key(&mut h, "title.continue");
            assert_eq!(h.screens(), ["title", "shell"]);
        }
    }
    // The credits, and back.
    let mut h = in_the_world();
    choose_in_menu(&mut h, PauseChoice::Settings);
    let at = hit_px(&h, widget::BUTTON, game::pages::settings::CREDITS).unwrap();
    assert!(twice(&mut h, at, "Credits", &mut faults));
    let at = hit_px(&h, widget::MODAL, CLOSE).unwrap();
    assert!(twice(&mut h, at, "the credits' close mark", &mut faults));
    none(&faults);
}

/// The most things clicked on one tab.
const PICKS: usize = 40;

/// A world that has everything.
#[test]
fn a_click_that_changes_the_page_never_reaches_what_comes_up() {
    every_click(crate::fits::everything(), 100);
}

/// The same with everything used up, where many buttons are off.
#[test]
fn nor_does_it_with_an_empty_bank() {
    every_click(crate::fits::used_up(), 100);
}

/// The same with everything there and little skill: nothing can be made better.
#[test]
fn nor_does_it_with_little_skill() {
    let mut h = crate::fits::everything();
    let shell = h.screen_mut::<Shell>().unwrap();
    let world = &mut shell.session_mut().sim.world;
    world.skills.fill(rules::Pts::points(10));
    h.steps(2);
    every_click(h, 100);
}

/// A new game, its pages mostly locked, and a save of one's own, whose path
/// `TARROWBY_SAVE` has.
#[test]
fn nor_does_it_in_a_new_game() {
    every_click(in_the_world(), 10);
    if let Ok(path) = std::env::var("TARROWBY_SAVE") {
        let save = std::fs::read_to_string(&path).unwrap();
        let mut h = in_the_world();
        let shell = h.screen_mut::<Shell>().unwrap();
        let content = shell.session().sim.content.clone();
        let (session, _) = Session::load(content, &save, None).unwrap();
        shell.replace(session, <_>::default());
        h.steps(2);
        every_click(h, 100);
    }
}

/// Every page and tab of `h`'s world: each thing on it clicked, and again where
/// that changed the page, opened a window or a list, or closed one. With the
/// private files more than `least` clicks do.
fn every_click(mut h: H, least: usize) {
    let private = h
        .screen::<Shell>()
        .is_some_and(|s| !s.session().sim.content.crops.is_empty());
    let rows: Vec<_> = {
        let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
        let rows = shell.view().sidebar.rows.iter();
        rows.map(|r| (r.id.clone(), r.kind)).collect()
    };
    let (mut faults, mut changes) = (Vec::new(), 0);
    for (row, (id, kind)) in rows.into_iter().enumerate() {
        if kind == RowKind::Group {
            continue;
        }
        let row = u32::try_from(row).unwrap_or(u32::MAX);
        for tab in 0..12 {
            let open = |h: &mut H| {
                h.point(2, 2);
                click_hit(h, widget::SIDEBAR, row);
                let there = hit_px(h, widget::TAB, tab);
                if let Some((x, y)) = there {
                    h.click(x, y);
                }
                there.is_some()
            };
            if !open(&mut h) && tab > 0 {
                break;
            }
            let mut clicked = BTreeSet::new();
            // The books on pictures are clicked over and above the rest.
            let on_picture = |on: &(u16, u32)| on.0 == widget::ALMANAC.0 && id != "almanac";
            let rest = |clicked: &BTreeSet<_>| clicked.iter().filter(|on| !on_picture(on)).count();
            while rest(&clicked) < PICKS {
                let here = seen(&h).shown;
                let hits = h.game().buffer().hits();
                let new = |hit: &&Hit| {
                    ![widget::SCROLL, widget::SIDEBAR, widget::HEADER].contains(&hit.widget)
                        && !clicked.contains(&(hit.widget.0, hit.item))
                };
                let Some(hit) = hits.iter().find(new).copied() else {
                    break;
                };
                clicked.insert((hit.widget.0, hit.item));
                let at = (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2);
                let place = format!("{id} {tab}, a click on {}:{}", hit.widget.0, hit.item);
                if !twice(&mut h, at, &place, &mut faults) {
                    continue;
                }
                changes += 1;
                // What it opened is closed, and that is a change too.
                if let Some(at) = hit_px(&h, widget::MODAL, CLOSE) {
                    twice(&mut h, at, &format!("{place}, closed"), &mut faults);
                } else if hit_px(&h, widget::MODAL, OUTSIDE).is_some() {
                    twice(&mut h, (2, 2), &format!("{place}, left"), &mut faults);
                }
                if h.screens() != ["title", "shell"] {
                    // The credits: a click beside them.
                    h.click(2, 2);
                }
                if seen(&h).shown != here {
                    open(&mut h);
                }
            }
        }
    }
    assert!(changes > least || !private, "{changes}");
    none(&faults);
}

/// A window that comes up by itself, under a pointer that is clicking.
#[test]
fn a_window_that_opens_by_itself_takes_no_click_begun_before_it() {
    let mut h = in_the_world();
    h.steps(2);
    let (x, y) = hit_px(&h, widget::SIDEBAR, 0).unwrap();
    h.click(x, y);
    h.frame(&[RawInputEvent::PointerDown], 1.0 / 60.0);
    let shell = h.screen_mut::<Shell>().unwrap();
    let words = "Something to read.".to_owned();
    shell.ui_mut().open(ModalOpen::Notice(words));
    h.steps(2);
    let before = seen(&h);
    assert!(h.screen::<Shell>().unwrap().view().modal.is_some());
    h.frame(&[RawInputEvent::PointerUp], 1.0 / 60.0);
    h.click(x, y);
    assert_eq!(seen(&h), before, "it closed unread");
    // Half a second later the same click is meant.
    h.steps(game::pointing::WAIT);
    h.click(x, y);
    assert!(h.screen::<Shell>().unwrap().view().modal.is_none());
}

/// Two windows are shown over any other: the game played elsewhere, and a time
/// away worked through. A click meant for the one below is none on them.
#[test]
fn a_window_over_a_window_takes_no_click_meant_for_the_one_below() {
    let mut h = in_the_world();
    h.steps(2);
    let shell = h.screen_mut::<Shell>().unwrap();
    let words = "Something to read.".to_owned();
    shell.ui_mut().open(ModalOpen::Notice(words));
    h.steps(game::pointing::WAIT);
    // The button, where both have it, under a pointer that clicks.
    let (x, y) = hit_px(&h, widget::MODAL, 0).unwrap();
    h.click(x, y - 60);
    h.point(x, y);
    h.steps(2);
    let below = seen(&h).shown;
    h.screen_mut::<Shell>().unwrap().ui_mut().elsewhere = true;
    h.steps(2);
    let (x2, y2) = hit_px(&h, widget::MODAL, 0).unwrap();
    assert_ne!(seen(&h).shown, below, "it is another window");
    assert_eq!(over(&h), None, "the still pointer points at it");
    if (x2, y2) == (x, y) {
        h.click(x, y);
        assert!(h.screen::<Shell>().unwrap().ui().elsewhere, "played here");
    }
    h.steps(game::pointing::WAIT);
    h.click(x2, y2);
    assert!(!h.screen::<Shell>().unwrap().ui().elsewhere);
}

/// A hand that rests after a window went finds all beneath it half a second
/// later: what it presses shows so, a scroll bar's track takes the thumb there,
/// and the right button opens a slot's menu.
#[test]
fn a_press_of_a_resting_hand_is_on_what_lies_under_it() {
    // A window comes over the pointer at `at` and goes again.
    let rest = |h: &mut H, (x, y): (i32, i32)| {
        h.point(x, y);
        for open in [true, false] {
            let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
            ui.modal = None;
            if open {
                ui.open(ModalOpen::Notice("Something to read.".to_owned()));
            }
            h.steps(2);
            assert_eq!(over(h), None);
        }
        h.steps(game::pointing::WAIT);
        assert_eq!(over(h), None, "at rest it points at nothing");
    };
    let mut h = in_the_world();
    let menu = hit_px(&h, widget::HEADER, MENU).unwrap();
    rest(&mut h, menu);
    h.frame(&[RawInputEvent::PointerDown], 1.0 / 60.0);
    let view = h.screen::<Shell>().unwrap().view();
    let on = view.hover.map(|on| (on.widget, on.item));
    assert_eq!(on, Some((widget::HEADER.0, MENU)));
    assert!(view.held, "the button is down");
    // The right button on a slot of the bank.
    let mut h = in_the_world();
    choose_in_menu(&mut h, PauseChoice::Resume);
    h.screen_mut::<Shell>().unwrap().ui_mut().page = PageRef::Bank;
    h.steps(2);
    let slot = hit_px(&h, widget::SLOT, 0).unwrap();
    rest(&mut h, slot);
    let menu = |h: &H| h.screen::<Shell>().unwrap().ui().room().menu;
    h.right_click(slot.0, slot.1);
    assert!(menu(&h).is_some(), "no menu of the slot");
    // The foot of a track, where a list is longer than its page.
    let mut h = crate::fits::everything();
    let track = |bar| hit_px(&h, widget::SCROLL, item(bar, Part::Track)).map(|at| (bar, at));
    let Some((bar, at)) = [Bar::Page, Bar::Sidebar].into_iter().find_map(track) else {
        return;
    };
    let hit = h.game().buffer().hit_at(at.0, at.1).unwrap();
    let at = (at.0, hit.rect.y + hit.rect.h - 3);
    rest(&mut h, at);
    h.frame(&[RawInputEvent::PointerDown], 1.0 / 60.0);
    let list = window(h.screen::<Shell>().unwrap().view(), bar);
    assert_eq!(list.first, list.last_first(), "{bar:?} stays where it was");
}

/// Every screen reads the pointer through its gate: one that read the engine's
/// own would take clicks meant for the screen before.
#[test]
fn no_screen_reads_the_pointer_past_its_gate() {
    let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let (mut past, mut gates) = (Vec::new(), 0);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // Whether it moved, or that anything was done, says nothing of what
            // it is on.
            let fine = [
                ".pass(input.pointer(), input.ticks())",
                "input.pointer().is_some_and(|p| p.moved)",
            ];
            for (n, line) in text.lines().enumerate() {
                if fine.iter().any(|f| line.contains(f)) {
                    gates += usize::from(line.contains(fine[0]));
                } else if line.contains("input.pointer()")
                    && !line.contains("let pointer = input.pointer().is_some_and(|p| {")
                {
                    past.push(format!("{}:{}", path.display(), n + 1));
                }
            }
            let screens = text.matches("impl Screen<Data> for").count();
            let own = text.matches(fine[0]).count();
            if screens > own {
                past.push(format!(
                    "{}: {screens} screens, {own} gates",
                    path.display()
                ));
            }
        }
    }
    assert!(past.is_empty(), "{past:?}");
    assert!(gates >= 4, "{gates}");
}
