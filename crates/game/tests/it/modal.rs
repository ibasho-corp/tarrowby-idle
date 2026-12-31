//! Toasts and modals through the Harness: an hour away shows the catch-up
//! bar, then its report, whose numbers are the rules' `AwayReport`; the
//! world, the sidebar and the header go on under a modal; a click outside
//! it closes it; work shows its gains as toasts and floaters, and the log
//! keeps them. Every check reads the shell's view or its hits, never its
//! cells.

use game::shell::Shell;
use game::shell::intent::{Intent, ModalOpen, PageRef};
use game::shell::modal::hit;
use game::shell::toasts::Part;
use game::skin::widget;
use game::view::sidebar::RowKind;
use game::view::{ModalBody, PageView, ShellView};
use rules::Command;
use rules::state::Until;
use shuyi::prelude::test::Harness;
use shuyi::ui::frame::Hit;

use crate::in_the_world as shell;

/// The game in the Harness.
type H = Harness<game::Data>;

/// The shell's view in `h`.
fn view(h: &H) -> ShellView {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
        .view()
        .clone()
}

/// The hits of the frame shown.
fn hits(h: &H) -> Vec<Hit> {
    h.game().buffer().hits().to_vec()
}

/// The first hit of `widget`'s `item` in the frame shown.
fn hit_of(h: &H, widget: shuyi::ui::frame::WidgetKey, item: u32) -> Hit {
    hits(h)
        .into_iter()
        .find(|hit| hit.widget == widget && hit.item == item)
        .unwrap_or_else(|| panic!("no hit {widget:?} {item}"))
}

/// The centre of `hit`.
fn centre(hit: Hit) -> (i32, i32) {
    (hit.rect.x + hit.rect.w / 2, hit.rect.y + hit.rect.h / 2)
}

/// A Harness whose world was away an hour and has caught up, its report
/// open; also the frames the catch-up bar showed.
fn back_from_an_hour() -> (H, u32) {
    let mut h = shell();
    h.show_debug("cheat_away_1h");
    let mut bar_frames = 0;
    for _ in 0..40 {
        h.steps(1);
        match view(&h).modal.map(|m| m.body) {
            Some(ModalBody::CatchingUp(bar)) => {
                assert!(bar.done < bar.total, "{bar:?}");
                assert_eq!(bar.total, 3_600 * 60);
                bar_frames += 1;
            }
            Some(ModalBody::Away(_)) => return (h, bar_frames),
            other => panic!("{other:?}"),
        }
    }
    panic!("the hour never caught up");
}

/// What the game shows by itself and lets the player close is found again
/// where `shell::again` says (ticket 0618).
#[test]
fn what_was_closed_is_found_again() {
    use game::shell::again::{self, Again};
    use game::shell::intent::ModalOpen;

    let mut h = crate::in_the_world();
    let logged = |h: &mut H, words: &str| {
        h.show_debug("click_sidebar_log__tab_0");
        h.steps(3);
        let shell = h.screen::<Shell>().unwrap();
        let PageView::Log(log) = &shell.view().page else {
            panic!("no log");
        };
        log.rows.iter().any(|row| row.text.contains(words))
    };
    // A notice.
    let notice = "This is the save before it.";
    let shell = h.screen_mut::<Shell>().unwrap();
    shell.ui_mut().later = Some(notice.to_owned());
    h.steps(2);
    let shell = h.screen_mut::<Shell>().unwrap();
    let open = shell.ui().modal.clone().expect("a notice");
    assert_eq!(again::of(&open), Again::Log, "{open:?}");
    shell.ui_mut().modal = None;
    assert!(logged(&mut h, notice));
    // Something found, by its box or its card.
    h.show_debug("cheat_lucky_fabled,click_sidebar_woodcutting__card_0");
    let mut found = None;
    for _ in 0..60 {
        h.steps(30);
        let shell = h.screen_mut::<Shell>().unwrap();
        if let Some(open @ ModalOpen::Find(_)) = shell.ui().modal.clone() {
            found = Some(open);
            shell.ui_mut().modal = None;
            break;
        }
    }
    let found = found.expect("a find");
    assert_eq!(again::of(&found), Again::Log);
    assert!(logged(&mut h, "Fabled"));
    // The last time away, by the log's own button.
    h.show_debug("cheat_away_1h");
    h.steps(120);
    let shell = h.screen_mut::<Shell>().unwrap();
    let open = shell.ui().modal.clone().expect("the report");
    assert_eq!(again::of(&open), Again::LastAway, "{open:?}");
    shell.ui_mut().modal = None;
    logged(&mut h, "");
    let shell = h.screen::<Shell>().unwrap();
    let PageView::Log(log) = &shell.view().page else {
        panic!("no log");
    };
    assert!(log.last_away.is_some());
}

#[test]
fn an_hour_away_shows_the_bar_then_a_report_of_the_rules_numbers() {
    let (h, bar_frames) = back_from_an_hour();
    assert!(bar_frames > 0, "the bar showed");
    let modal = view(&h).modal.unwrap();
    assert_eq!(modal.title, h.ctx().text("away.title"));
    assert!(modal.closable());
    let ModalBody::Away(away) = modal.body else {
        panic!("{modal:?}")
    };
    let report = h
        .screen::<Shell>()
        .unwrap()
        .session()
        .last_report
        .clone()
        .expect("the report is kept");
    assert_eq!(
        away.away_steps,
        report.credited.0 + report.beyond_cap.0,
        "{away:?}"
    );
    assert_eq!(away.simulated_steps, report.credited.0);
    assert_eq!(away.rested_steps, report.rested_gained.0);
    let content = &h.ctx().game.own;
    let shows = |(from, to): &(rules::units::Pts, rules::units::Pts)| to.0 - from.0 >= 10_000;
    for section in &away.sections {
        match section.id.as_str() {
            "skills" => {
                let rose = report.skills.values().filter(|m| shows(m));
                assert_eq!(section.rows.len(), rose.count());
                for row in &section.rows {
                    let (id, _) = content.skills.find(&row.id).unwrap();
                    let (before, after) = report.skills[&id];
                    assert_eq!(row.raw, (i64::from(before.0), i64::from(after.0)));
                }
            }
            "got" => {
                let came = report.got.len();
                assert_eq!(section.rows.len(), came);
            }
            _ => {}
        }
    }
}

#[test]
fn the_world_sidebar_and_header_go_on_under_a_modal() {
    let (mut h, _) = back_from_an_hour();
    let now = |h: &H| h.screen::<Shell>().unwrap().session().sim.world.now;
    let before = now(&h);
    h.steps(30);
    assert!(now(&h).0 > before.0, "time runs under the report");
    assert!(view(&h).modal.is_some());
    h.steps(game::shell::modal::SETTLE_TICKS);
    // A click on another page's sidebar row opens it, and closes the
    // modal (a click outside it).
    let rows = view(&h).sidebar.rows;
    let (i, row) = rows
        .iter()
        .enumerate()
        .find(|(_, r)| r.kind == RowKind::Fixed)
        .unwrap();
    let (x, y) = centre(hit_of(&h, widget::SIDEBAR, u32::try_from(i).unwrap()));
    h.click(x, y);
    let after = view(&h);
    assert_eq!(after.header.page, row.id);
    assert!(after.modal.is_none());
}

#[test]
fn a_click_outside_a_modal_closes_it_and_inside_does_not() {
    let (mut h, _) = back_from_an_hour();
    let boxed = hit_of(&h, widget::MODAL, hit::BOX);
    let outside = hit_of(&h, widget::MODAL, hit::OUTSIDE);
    // Inside its box, off its buttons: it stays.
    h.click(boxed.rect.x + 2, boxed.rect.y + boxed.rect.h / 2);
    assert!(view(&h).modal.is_some());
    // On the dimmed page, outside the box: it closes, once it has been up
    // long enough to be seen.
    h.steps(game::shell::modal::SETTLE_TICKS);
    let (x, y) = (outside.rect.x + 2, outside.rect.y + 2);
    assert!(!boxed.rect.contains(x, y));
    h.click(x, y);
    assert!(view(&h).modal.is_none());
    assert!(
        !hits(&h).iter().any(|hit| hit.widget == widget::MODAL),
        "no modal, no modal hits"
    );
}

#[test]
fn continue_and_the_close_mark_close_the_report() {
    for item in [0, hit::CLOSE] {
        let (mut h, _) = back_from_an_hour();
        let (x, y) = centre(hit_of(&h, widget::MODAL, item));
        h.click(x, y);
        assert!(view(&h).modal.is_none());
    }
}

#[test]
fn work_shows_its_gains_as_toasts_and_floaters_and_the_log_keeps_them() {
    let mut h = shell();
    h.show_debug("cheat_kit_slice");
    h.steps(1);
    let shell = h.screen_mut::<Shell>().unwrap();
    let session = shell.session_mut();
    let actions: Vec<_> = session.sim.content.actions.iter().map(|(a, _)| a).collect();
    let started = actions.into_iter().any(|action| {
        session
            .apply(&Command::Start {
                action,
                target: None,
                until: Until::Forever,
            })
            .is_ok()
    });
    assert!(started, "some action of the content starts with the kit");
    let mut seen = false;
    for _ in 0..120 {
        h.steps(60);
        let v = view(&h);
        if !v.toasts.is_empty() && !v.floaters.is_empty() {
            seen = true;
            assert!(v.toasts.len() <= 5);
            break;
        }
    }
    assert!(seen, "two minutes of work show a toast and a floater");
    // A click on a toast takes it away.
    let shown = view(&h).toasts.len();
    let (x, y) = centre(hit_of(&h, widget::TOAST, 0));
    h.click(x, y);
    assert_eq!(view(&h).toasts.len(), shown - 1);
    // The log page lists what happened, newest first.
    let (i, _) = view(&h)
        .sidebar
        .rows
        .iter()
        .enumerate()
        .find(|(_, r)| r.id == "log")
        .unwrap();
    crate::click_hit(&mut h, widget::SIDEBAR, u32::try_from(i).unwrap());
    let PageView::Log(log) = view(&h).page else {
        panic!("{:?}", view(&h).page)
    };
    assert!(!log.rows.is_empty(), "{log:?}");
}

/// Work that runs out says so in a notice whose second line is the page the
/// thing is had on; a click goes there, the work for it lit.
#[test]
fn a_click_on_the_notice_of_what_ran_out_goes_to_where_it_is_had() {
    let mut h = shell();
    let session = h.screen_mut::<Shell>().unwrap().session_mut();
    let content = session.sim.content.clone();
    let (saw, _) = content.actions.find("saw_plank_birch").unwrap();
    let (log, _) = content.items.find("log_birch").unwrap();
    let stacks = session.sim.world.bank.stacks.keys().copied();
    let logs: Vec<_> = stacks.filter(|key| key.item == log).collect();
    for key in logs {
        session.sim.world.bank.stacks.remove(&key);
    }
    session
        .sim
        .world
        .grant(&content, log, 1, rules::Ql(200_000));
    let start = Command::Start {
        action: saw,
        target: None,
        until: Until::Forever,
    };
    session.apply(&start).unwrap();
    let mut at = None;
    for _ in 0..600 {
        h.steps(10);
        let toasts = view(&h).toasts;
        at = toasts.iter().position(|t| t.text.starts_with("Stopped"));
        if at.is_some() {
            break;
        }
    }
    let at = at.expect("the work stops and says so");
    let toast = view(&h).toasts[at].clone();
    assert_eq!(toast.lines, ["Woodcutting"], "{toast:?}");
    crate::click_hit(&mut h, widget::TOAST, u32::try_from(at).unwrap());
    h.steps(1);
    let v = view(&h);
    assert_eq!(v.header.page, "woodcutting");
    assert!(v.aim.is_some(), "the birch is lit");
}

/// A window's title and close mark are never under a notice: what comes while
/// one is open shows after it, and still leads where it did.
#[test]
fn notices_wait_until_the_window_is_closed() {
    let mut h = shell();
    let place = Intent::Open(PageRef::Shop);
    let told = |words: &str| Part::Told(words.to_owned(), true);
    let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
    ui.toasts.add(told("before"));
    h.steps(1);
    assert_eq!(view(&h).toasts.len(), 1);
    let ui = h.screen_mut::<Shell>().unwrap().ui_mut();
    ui.open(ModalOpen::Notice("a window".to_owned()));
    let icon = "coins".to_owned();
    ui.toasts.add_for(told("meanwhile"), icon, Some(place));
    h.steps(1);
    for _ in 0..5 {
        let v = view(&h);
        assert!(v.modal.is_some() && v.toasts.is_empty(), "{:?}", v.toasts);
        let mut hits = h.game().buffer().hits().iter();
        assert!(hits.all(|hit| hit.widget != widget::TOAST));
        h.steps(600);
    }
    crate::click_hit(&mut h, widget::MODAL, hit::CLOSE);
    h.steps(1);
    let texts: Vec<String> = view(&h).toasts.into_iter().map(|t| t.text).collect();
    assert_eq!(texts, ["before", "meanwhile"]);
    crate::click_hit(&mut h, widget::TOAST, 1);
    h.steps(1);
    assert_eq!(view(&h).header.page, "shop");
}

/// A fire that went out while away leads from its line in the report to its
/// station, once the report has settled.
#[test]
fn a_fire_that_went_out_leads_to_its_station_from_the_report() {
    let mut h = shell();
    let shell = h.screen_mut::<Shell>().unwrap();
    let content = shell.session().sim.content.clone();
    let Some((hearth, _)) = content.projects.iter().find(|(_, p)| p.station.is_some()) else {
        return;
    };
    let mut report = rules::away::AwayReport {
        credited: rules::Steps(rules::Steps::PER_SECOND * 3_600),
        ..rules::away::AwayReport::default()
    };
    report.went_out.insert(hearth);
    shell
        .ui_mut()
        .open(game::shell::intent::ModalOpen::Away(Box::new(report)));
    h.steps(120);
    // The last: the head of the page under it has a link of its own.
    let hit = hits(&h).into_iter().rfind(|hit| hit.widget == widget::NEED);
    let (x, y) = centre(hit.expect("the line is a link"));
    h.click(x, y);
    h.steps(1);
    let v = view(&h);
    assert!(v.modal.is_none());
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert_eq!(v.header.page, "homestead");
}

/// The last bait used up says so in a notice that leads to where bait is had, and the
/// water is fished on: on its card the bait is dim and leads there too, with no mark.
#[test]
fn the_last_bait_is_told_of_and_the_water_is_fished_on() {
    use game::view::PageView;
    let mut h = shell();
    for debug in ["cheat_skill_50", "cheat_kit_slice", "click_sidebar_fishing"] {
        h.show_debug(debug);
        h.steps(3);
    }
    let session = h.screen_mut::<Shell>().unwrap().session_mut();
    let content = session.sim.content.clone();
    let baited = content.actions.iter().find(|(id, def)| {
        let open = session.sim.plan(*id, None);
        def.without.is_some() && open.is_ok_and(|plan| plan.missing.is_empty())
    });
    // The public files alone have no such water.
    let Some((water, def)) = baited else {
        return;
    };
    let stacks = &mut session.sim.world.bank.stacks;
    let bait = stacks.keys().find(|key| def.uses_up(&content, key.item));
    let bait = bait.expect("the kit has bait").item;
    stacks.retain(|key, _| !def.uses_up(&content, key.item));
    session
        .sim
        .world
        .grant(&content, bait, 1, rules::Ql(200_000));
    let start = Command::Start {
        action: water,
        target: None,
        until: Until::Forever,
    };
    session.apply(&start).unwrap();
    let mut at = None;
    for _ in 0..200 {
        h.steps(10);
        let toasts = view(&h).toasts;
        at = toasts.iter().position(|t| t.text == "No bait left");
        if at.is_some() {
            break;
        }
    }
    let at = at.expect("it says so");
    let v = view(&h);
    assert!(!v.toasts[at].lines.is_empty(), "{:?}", v.toasts[at]);
    let PageView::Cards(cards) = &v.page else {
        panic!("not the waters");
    };
    let card = cards.cards.iter().find(|card| card.id == water.0).unwrap();
    assert!(card.active, "it goes on");
    let need = &card.plan.uses[0];
    assert!(need.short && need.leads(), "{need:?}");
    let hit = need.hit;
    // The mark of what is missing, over the top right corner of a need's tray.
    let marked = |h: &H, need: u32| {
        let flat = h.game().buffer().overlays();
        let mut trays = hits(h);
        trays.retain(|hit| (hit.widget, hit.item) == (widget::NEED, need));
        assert!(!trays.is_empty(), "no tray");
        trays.iter().any(|tray| {
            let at = (tray.rect.x + tray.rect.w - 12, tray.rect.y - 2);
            flat.iter().any(|flat| (flat.rect.x, flat.rect.y) == at)
        })
    };
    assert!(!marked(&h, hit), "nothing is wrong without bait");
    // A tool it can't do without is marked.
    let mut bare = shell();
    bare.show_debug("cheat_skill_50");
    let sim = &mut bare.screen_mut::<Shell>().unwrap().session_mut().sim;
    sim.world.bank.instances.clear();
    bare.show_debug("click_sidebar_fishing");
    bare.steps(3);
    let PageView::Cards(cards) = view(&bare).page else {
        panic!("not the waters");
    };
    let tool = cards.cards[0].plan.asks_tool.clone().expect("a rod");
    assert!(marked(&bare, tool.hit), "{tool:?}");
    crate::click_hit(&mut h, widget::TOAST, u32::try_from(at).unwrap());
    h.steps(1);
    assert!(view(&h).aim.is_some(), "what gives bait is lit");
}
