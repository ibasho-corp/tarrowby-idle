//! The bank's hold (ticket 0756), by the mouse: its button, what it shows, what is
//! taken and thrown away, and what leads to it.

use game::fmt::Fmt;
use game::pages::bank_hold::{HOLD, HoldView, SLOTS, TAKE, TAKE_ALL, THROW, THROW_ALL};
use game::shell::intent::PageRef;
use game::shell::modal::hit;
use game::skin::widget;
use game::text::Text;
use game::view::overlay::{LogRow, ModalBody, ToastKind};
use rules::state::StackKey;
use rules::{Command, Ql, Sim, hold, save};
use shuyi::core::made::{ContentHash, Made};

use crate::bank::{bank, go, on, shell};
use crate::{H, click_hit};

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<game::shell::Shell>();
    let shell = shell.unwrap_or_else(|| panic!("no shell"));
    &mut shell.session_mut().sim
}

/// How many kinds the bank's hold has here: some of the ten are in the private files.
fn in_it() -> usize {
    if game::has_private_files() { 10 } else { 4 }
}

/// The bank with [`in_it`] kinds in its hold, and no slot free if it is `full`; the hold is
/// open.
fn at_the_hold(full: bool) -> H {
    let mut h = on(&PageRef::Bank);
    h.show_debug("cheat_hold");
    if full {
        h.show_debug("cheat_no_room");
    }
    h.steps(1);
    press(&mut h, HOLD);
    h
}

fn press(h: &mut H, item: u32) {
    click_hit(h, widget::BUTTON, item);
}

/// The first answer of the question asked, `yes`, or the second.
fn answer(h: &mut H, yes: bool) {
    click_hit(h, widget::MODAL, u32::from(!yes));
}

fn view(h: &H) -> HoldView {
    let view = bank(h).hold;
    view.unwrap_or_else(|| panic!("the hold isn't shown"))
}

fn kinds(h: &mut H) -> Vec<(StackKey, u64)> {
    let kinds = sim(h).world.bank.hold.iter();
    kinds.map(|(key, units)| (*key, units.count)).collect()
}

/// Whether the bank's row of the sidebar has its mark.
fn marked(h: &H) -> bool {
    let rows = &shell(h).view().sidebar.rows;
    rows.iter().any(|row| row.id == "bank" && row.ready)
}

fn does(h: &H) -> [bool; 4] {
    view(h).does.map(|button| button.enabled)
}

#[test]
fn the_hold_has_a_button_only_while_something_is_in_it() {
    let mut h = on(&PageRef::Bank);
    assert_eq!(bank(&h).hold_button, None);
    assert!(!marked(&h));
    h.show_debug("cheat_hold");
    h.steps(1);
    let button = bank(&h).hold_button.unwrap();
    let some = in_it();
    assert_eq!(button.label, format!("Hold {some}"));
    assert!(marked(&h));
    press(&mut h, HOLD);
    let all = kinds(&mut h);
    let page = bank(&h);
    let used = page
        .used
        .map(|(used, of)| (usize::from(used), usize::from(of)));
    assert_eq!((used, page.slots.len()), (Some((some, 10)), some));
    assert_eq!(page.used_text, format!("{some} of 10 kinds"));
    // The slots are the hold's, and nothing of the bank's own is offered.
    for (slot, (key, _)) in page.slots.iter().zip(&all) {
        assert_eq!(slot.holding, rules::Holding::Stack(*key));
        assert!(!slot.name.is_empty() && !slot.count.is_empty());
    }
    assert!(page.tabs.is_empty() && page.detail.is_none());
    // Its button closes it, and so does another page.
    press(&mut h, HOLD);
    assert_eq!(bank(&h).hold, None);
    press(&mut h, HOLD);
    go(&mut h, &PageRef::Shop);
    go(&mut h, &PageRef::Bank);
    assert_eq!(bank(&h).hold, None);
}

#[test]
fn a_kind_is_taken_or_thrown_away() {
    let mut h = at_the_hold(false);
    let all = kinds(&mut h);
    assert_eq!(does(&h), [false, false, true, true], "nothing is picked");
    // It sells for what the rules say.
    let worth = |sim: &Sim, n: usize| {
        let kind = &sim.world.bank.hold[n];
        hold::worth(&sim.content, &sim.world, kind).copper().0
    };
    click_hit(&mut h, widget::SLOT, 3);
    let copper = worth(sim(&mut h), 3);
    assert_eq!(view(&h).facts[1].coins, Some(copper));
    assert_eq!(does(&h), [true; 4]);
    press(&mut h, TAKE);
    let (key, count) = all[3];
    assert_eq!(sim(&mut h).world.bank.count(key), count);
    assert_eq!(kinds(&mut h).len(), in_it() - 1);
    assert_eq!(does(&h), [false, false, true, true], "it is gone");
    // Thrown away after one question, which says what and how many.
    click_hit(&mut h, widget::SLOT, 0);
    let name = bank(&h).picked.unwrap().name;
    press(&mut h, THROW);
    let modal = shell(&h).view().modal.clone().unwrap();
    let ModalBody::Confirm(ask) = modal.body else {
        panic!("{:?}", modal.body);
    };
    assert_eq!(ask.facts[0].label, name);
    assert_eq!(ask.facts[0].value.replace(',', ""), all[0].1.to_string());
    answer(&mut h, false);
    assert_eq!(kinds(&mut h).len(), in_it() - 1);
    press(&mut h, THROW);
    answer(&mut h, true);
    assert_eq!(kinds(&mut h).len(), in_it() - 2);
    assert_eq!(sim(&mut h).world.bank.count(all[0].0), 0);
}

#[test]
fn all_of_the_hold_is_taken_or_thrown_away_and_it_closes() {
    for take in [true, false] {
        let mut h = at_the_hold(false);
        let all = kinds(&mut h);
        press(&mut h, if take { TAKE_ALL } else { THROW_ALL });
        if !take {
            let modal = shell(&h).view().modal.clone().unwrap();
            let ModalBody::Confirm(ask) = modal.body else {
                panic!("{:?}", modal.body);
            };
            let each = in_it() + 1;
            assert_eq!(ask.facts.len(), each, "each kind, and what they sell for");
            answer(&mut h, true);
        }
        h.steps(2);
        for (key, count) in all {
            let there = if take { count } else { 0 };
            assert_eq!(sim(&mut h).world.bank.count(key), there);
        }
        let page = bank(&h);
        assert!(page.hold.is_none() && page.hold_button.is_none());
        assert!(!marked(&h));
    }
}

/// What comes while the question is open was not in it: it stays in the hold.
#[test]
fn what_comes_under_the_question_is_not_thrown_away() {
    for one in [true, false] {
        let mut h = at_the_hold(false);
        let all = kinds(&mut h);
        click_hit(&mut h, widget::SLOT, 0);
        press(&mut h, if one { THROW } else { THROW_ALL });
        let hold = &mut sim(&mut h).world.bank.hold;
        // Three better ones of the first kind come, and one more kind.
        let best = Ql(100 * Ql::SCALE);
        hold[0].1.put(3, best);
        let mut new = hold[1].clone();
        new.0.tier = 9;
        hold.push(new.clone());
        answer(&mut h, true);
        let hold = sim(&mut h).world.bank.hold.clone();
        assert_eq!(hold.len(), if one { all.len() + 1 } else { 2 });
        let kept = hold.iter().find(|(key, _)| *key == all[0].0);
        let kept = &kept.unwrap_or_else(|| panic!("the three are gone")).1;
        assert_eq!((kept.count, kept.ql()), (3, best));
        assert!(hold.contains(&new));
    }
}

#[test]
fn with_no_free_slot_nothing_is_taken_and_a_link_leads_to_the_shop() {
    let mut h = at_the_hold(true);
    click_hit(&mut h, widget::SLOT, 0);
    assert_eq!(does(&h), [false, true, false, true]);
    assert_eq!(view(&h).why.as_deref(), Some("No free slot"));
    press(&mut h, TAKE);
    assert_eq!(kinds(&mut h).len(), in_it());
    // With one slot there is room for any one of them.
    sim(&mut h).world.bank.slots += 1;
    h.steps(1);
    assert_eq!((does(&h), view(&h).why), ([true; 4], None));
    press(&mut h, SLOTS);
    assert_eq!(shell(&h).view().header.page, "shop");
}

#[test]
fn a_saved_hold_is_shown_as_it_was() {
    let mut h = at_the_hold(true);
    let before = bank(&h).slots;
    let made = Made::new("test", ContentHash(1));
    let sim = sim(&mut h);
    let text = save::to_text(sim, &made, &save::SaveMeta::default());
    sim.world.bank.hold.clear();
    let (back, _, notes) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    *sim = back;
    h.steps(1);
    if bank(&h).hold.is_none() {
        press(&mut h, HOLD);
    }
    assert_eq!(bank(&h).slots, before);
}

/// An hour's away report with a kind held and one thrown away: each has its line, and
/// a click on it goes to the hold.
#[test]
fn the_away_report_leads_to_the_hold() {
    let mut h = on(&PageRef::Shop);
    h.show_debug("cheat_hold");
    h.show_debug("cheat_away_1h");
    let done = |h: &H| {
        let modal = shell(h).view().modal.as_ref();
        modal.is_some_and(|modal| matches!(modal.body, ModalBody::Away(_)))
    };
    for _ in 0..600 {
        if done(&h) {
            break;
        }
        h.steps(1);
    }
    let all = kinds(&mut h);
    let shell_mut = h.screen_mut::<game::shell::Shell>().unwrap();
    let Some(game::shell::intent::ModalOpen::Away(report)) = &mut shell_mut.ui_mut().modal else {
        panic!("no report");
    };
    report.held.insert(all[0].0.item, 12);
    report.thrown_away.insert(all[1].0.item, 7);
    h.steps(120);
    let modal = shell(&h).view().modal.clone().unwrap();
    let ModalBody::Away(away) = modal.body else {
        panic!("{:?}", modal.body);
    };
    let section = away.sections.iter().find(|section| section.id == "hold");
    let rows = &section.unwrap().rows;
    let said: Vec<_> = rows.iter().map(|row| (&*row.value, row.raw.0)).collect();
    assert_eq!(said, [("to take", 12), ("thrown away", 7)]);
    click_hit(&mut h, widget::MODAL, hit::HOLD);
    assert!(shell(&h).view().modal.is_none());
    assert_eq!(view(&h).title, "Hold");
}

/// A time away too short for a report says in the log, and by a notice, what went to the
/// hold and what was thrown away.
#[test]
fn a_short_time_away_tells_of_the_hold_too() {
    let mut h = on(&PageRef::Shop);
    h.show_debug("cheat_no_room,click_sidebar_mining__card_0");
    h.steps(1);
    sim(&mut h).world.bank.hold.clear();
    let there = h.screen_mut::<game::shell::Shell>().unwrap();
    let away = Command::Away { seconds: 240 };
    there.session_mut().apply(&away).unwrap();
    for _ in 0..4_000 {
        h.steps(1);
        if sim(&mut h).world.away.is_none() {
            break;
        }
    }
    h.steps(2);
    let (key, count) = kinds(&mut h)[0];
    let shell = shell(&h);
    let content = &shell.session().sim.content;
    let text = Text::over(h.ctx(), &content.text);
    let toasts = &shell.ui().toasts;
    let rows = toasts.log_rows(&[ToastKind::Stopped], &text, &Fmt::of(h.ctx()));
    let name = game::pages::item_name(content, key.item, &text);
    let said = format!("Hold: {name}, {count} to take");
    assert!(rows.iter().any(|row| row.text == said), "{said}: {rows:?}");
    let shown = toasts.shown.iter().chain(&toasts.waiting);
    let shown: Vec<_> = shown.map(|toast| format!("{:?}", toast.part)).collect();
    assert!(shown.iter().any(|part| part.contains(&said)), "{shown:?}");
}

/// What is mined with a full bank goes to the hold: one notice says so, however much
/// comes, and a click on it goes there.
#[test]
fn a_notice_says_once_that_something_is_in_the_hold() {
    let mut h = on(&PageRef::Shop);
    h.show_debug("cheat_no_room,click_sidebar_mining__card_0");
    let told = |h: &H| {
        let toasts = &shell(h).view().toasts;
        let at = toasts
            .iter()
            .position(|t| t.text.starts_with("In the hold: "));
        at.and_then(|at| u32::try_from(at).ok())
    };
    for _ in 0..3_000 {
        if told(&h).is_some() {
            break;
        }
        h.steps(1);
    }
    let toast = told(&h).unwrap_or_else(|| panic!("no notice"));
    click_hit(&mut h, widget::TOAST, toast);
    assert_eq!(view(&h).title, "Hold");
    for _ in 0..3_000 {
        if kinds(&mut h)[0].1 > 3 {
            break;
        }
        h.steps(1);
    }
    assert!(kinds(&mut h)[0].1 > 3);
    let shell = shell(&h);
    let text = Text::over(h.ctx(), &shell.session().sim.content.text);
    let toasts = &shell.ui().toasts;
    let rows = toasts.log_rows(&[ToastKind::Stopped], &text, &Fmt::of(h.ctx()));
    let first = kinds_named(&rows, "In the hold: ");
    assert_ne!(first, Vec::<String>::new());
    let mut once = first.clone();
    once.dedup();
    assert_eq!(once, first);
}

/// The lines of the log that begin with `with`, in order.
fn kinds_named(rows: &[LogRow], with: &str) -> Vec<String> {
    let mut said: Vec<String> = rows.iter().map(|row| row.text.clone()).collect();
    said.retain(|words| words.starts_with(with));
    said.sort();
    said
}
