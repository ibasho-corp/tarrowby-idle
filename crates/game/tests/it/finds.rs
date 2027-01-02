//! Rare finds on screen (tickets 0414 and 0415), by the mouse: the card and
//! the modal of a find, the list of what it goes in, the workbench's trays,
//! and what an away report says of it.

use game::fmt::Fmt;
use game::pages::workbench::{RecipeDetail, item};
use game::shell::Shell;
use game::shell::finds::{Card, Found, STAYS, hit};
use game::shell::modal;
use game::skin::space::S1;
use game::skin::widget;
use game::text::Text;
use game::view::overlay::{FindView, ToastKind, UsesView};
use game::view::sidebar::RowKind;
use game::view::{ModalBody, PageView, ShellView};
use rules::rarity::How;
use rules::state::Rarity;
use rules::units::Ql;
use rules::{Command, Event, Holding};

use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

fn view(h: &H) -> &ShellView {
    shell(h).view()
}

fn card(h: &H) -> &FindView {
    let find = view(h).find.as_ref();
    find.unwrap_or_else(|| panic!("no card: {:?}", view(h).modal))
}

fn detail(h: &H) -> &RecipeDetail {
    match &view(h).page {
        PageView::Workbench(bench) => bench.detail.as_deref(),
        _ => None,
    }
    .unwrap_or_else(|| panic!("no recipe: {:?}", view(h).page))
}

fn uses(h: &H) -> &UsesView {
    match view(h).modal.as_ref().map(|m| &m.body) {
        Some(ModalBody::Uses(uses)) => uses,
        other => panic!("no list: {other:?}"),
    }
}

/// The rare units of every kind in the bank.
fn rares(h: &H) -> u64 {
    let stacks = shell(h).session().sim.world.bank.stacks.iter();
    let rare = stacks.filter(|(key, _)| !key.is_plain());
    rare.map(|(_, s)| s.count).sum()
}

/// Woodcutting whose first job is a lucky one that gives what `cheat` names,
/// played until it is done.
fn lucky(cheat: &str) -> H {
    let mut h = in_the_world();
    click_hit(&mut h, widget::CARD, 0);
    h.show_debug(cheat);
    for _ in 0..2_000 {
        h.steps(1);
        if !shell(&h).session().sim.world.finds.is_empty() {
            h.steps(1);
            return h;
        }
    }
    panic!("nothing came");
}

/// Opens the page `id` by its row.
fn open(h: &mut H, id: &str) {
    let rows = &view(h).sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == id);
    let row = row.unwrap_or_else(|| panic!("no page {id}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
}

#[test]
fn a_rare_find_is_a_card_that_leads_to_the_bank() {
    let mut h = lucky("cheat_lucky");
    let find = card(&h).clone();
    assert_eq!(find.rarity, 1);
    assert!(find.name.starts_with("Rare "), "{}", find.name);
    assert_ne!(find.line, "");
    assert_eq!(find.buttons.len(), 2, "see it, use it");
    // It is told once: no toast of the same thing, one line in the log.
    let told = |t: &game::view::ToastView| t.text.to_lowercase().contains("rare");
    assert!(!view(&h).toasts.iter().any(told), "{:?}", view(&h).toasts);
    click_hit(&mut h, widget::FIND, hit::SEE);
    assert!(view(&h).find.is_none());
    let PageView::Bank(bank) = &view(&h).page else {
        panic!("not the bank");
    };
    let shown = bank.detail.as_ref().unwrap();
    assert_eq!(shown.rarity, 1);
    assert_eq!(shown.about, find.line);
}

/// The card of `h` holds its buttons, with room to its edge.
fn holds_its_buttons(h: &H, place: &str) {
    let buttons = card(h).buttons.len();
    let hits = h.game().buffer().hits().iter();
    let hits: Vec<_> = hits.filter(|hit| hit.widget == widget::FIND).collect();
    let card = hits.iter().find(|hit| hit.item == hit::CARD);
    let card = card.unwrap_or_else(|| panic!("{place}: no card")).rect;
    let pressed = hits.iter().filter(|hit| hit.item != hit::CARD);
    let pressed: Vec<_> = pressed.map(|hit| hit.rect).collect();
    assert_eq!(pressed.len(), buttons, "{place}");
    for r in pressed {
        let inside = r.x >= card.x + S1
            && r.y >= card.y + S1
            && r.x + r.w <= card.x + card.w - S1
            && r.y + r.h <= card.y + card.h - S1;
        assert!(inside, "{place}: {r:?} sticks out of {card:?}");
    }
}

#[test]
fn a_card_holds_its_buttons() {
    for name in ["find-card", "find-card-bank", "sure-card"] {
        if name == "sure-card" && !game::has_private_files() {
            continue;
        }
        let all = crate::fits::gallery();
        let shot = all.iter().find(|shot| shot[0] == name);
        let [_, channels, _] = shot.unwrap_or_else(|| panic!("no {name}"));
        let mut h = crate::gpu::on_page(channels);
        // As long as the work's luck asks for: it may miss a sign or two.
        for _ in 0..600 {
            if view(&h).find.is_none() {
                h.wait(1.0);
            }
        }
        assert_eq!(card(&h).buttons.len(), 2, "{name}");
        let sim = &shell(&h).session().sim;
        let Some(Card::Find(found)) = shell(&h).ui().finds.waiting.front() else {
            panic!("{name}: no find");
        };
        let sure = rules::rarity::sure::is_sure(&sim.content, found.item);
        assert_eq!(sure, name == "sure-card", "{name}: {found:?}");
        holds_its_buttons(&h, name);
    }
}

#[test]
fn a_card_goes_by_a_click_or_a_while_after_the_mouse_moves() {
    let mut h = lucky("cheat_lucky");
    h.steps(STAYS + 60);
    card(&h);
    h.point(5, 5);
    h.steps(STAYS - 60);
    card(&h);
    h.steps(120);
    assert!(view(&h).find.is_none());

    let mut h = lucky("cheat_lucky");
    click_hit(&mut h, widget::FIND, hit::CARD);
    assert!(view(&h).find.is_none());
    assert_eq!(rares(&h), 1, "it is kept all the same");
}

#[test]
fn a_better_find_waits_in_a_modal_and_the_next_after_it() {
    let mut h = lucky("cheat_lucky_masterwork");
    let modal = view(&h).modal.clone().unwrap();
    assert_eq!(modal.title, "Masterwork");
    assert!(matches!(&modal.body, ModalBody::Find(find) if find.rarity == 2));
    assert_eq!(modal.buttons.len(), 3);
    // Another found meanwhile waits behind it.
    let sim = shell(&h).session().sim.clone();
    let (key, _) = sim
        .world
        .bank
        .stacks
        .iter()
        .find(|(k, _)| !k.is_plain())
        .unwrap();
    let again = Event::Rarity {
        tier: Rarity::Supreme,
        item: key.item,
        instance: None,
        how: How::Luck,
    };
    if let Some(shell) = h.screen_mut::<Shell>() {
        shell.ui_mut().finds.events(&[again], &sim, false);
    }
    h.steps(2);
    let waits = &shell(&h).ui().finds.waiting;
    let (item, holding) = (key.item, Holding::Stack(*key));
    let tier = Rarity::Supreme;
    let found = Found {
        tier,
        item,
        holding,
    };
    assert_eq!(waits.front(), Some(&Card::Find(found)));
    // The last button closes it.
    click_hit(&mut h, widget::MODAL, 2);
    h.steps(1);
    assert!(view(&h).modal.is_some(), "the next one's");
    // The same click in haste leaves it open: it wasn't read yet (ticket 0641).
    click_hit(&mut h, widget::MODAL, 2);
    assert!(view(&h).modal.is_some(), "closed unread");
    h.steps(game::pointing::WAIT);
    click_hit(&mut h, widget::MODAL, 2);
    h.steps(1);
    assert!(view(&h).modal.is_none());
}

#[test]
fn a_rare_log_goes_from_its_card_to_the_saw_and_is_used_up_there() {
    let mut h = lucky("cheat_lucky");
    h.show_debug("cheat_kit_slice");
    h.steps(1);
    click_hit(&mut h, widget::FIND, hit::USE);
    let list = uses(&h).clone();
    assert!(list.rows.len() > 1, "{list:?}");
    let row = list.rows.iter().position(|r| r.lacks.is_none());
    let row = u32::try_from(row.unwrap()).unwrap();
    click_hit(&mut h, widget::MODAL, modal::hit::ROW + row);
    assert!(view(&h).modal.is_none());
    let shown = detail(&h).clone();
    let strap = shown.rare.clone().unwrap();
    assert!(strap.trays[0].chosen, "one of it is chosen");
    assert!(strap.odds.starts_with("Rare "), "{}", strap.odds);
    let one = shown.one.clone().unwrap();
    assert_eq!(one.label, h.ctx().text("pages.make_one"));
    assert!(one.enabled && !shown.button.enabled, "one at a time");
    // Its chance is the plan's, and the list said the same.
    let chance = strap.odds.trim_start_matches("Rare ").to_owned();
    assert!(
        list.rows[usize::try_from(row).unwrap()]
            .note
            .contains(&chance)
    );
    click_hit(&mut h, widget::BUTTON, item::MAKE_ONE);
    let work = |h: &H| shell(h).session().sim.world.activity.clone();
    assert!(detail(&h).active);
    let mut tries = 0;
    while rares(&h) > 0 && detail(&h).active && tries < 200 {
        h.steps(60);
        tries += 1;
    }
    h.steps(2);
    // It worked once, and the felling it took the place of goes on.
    let sim = &shell(&h).session().sim;
    let on = work(&h).action().map(|a| &sim.content.actions.get(a).id);
    assert!(on.is_some_and(|id| id.starts_with("fell_")), "{on:?}");
}

#[test]
fn the_trays_choose_how_many_and_another_recipe_clears_them() {
    let mut h = in_the_world();
    h.show_debug("cheat_skill_50");
    h.steps(1);
    h.show_debug("cheat_rares");
    h.steps(1);
    open(&mut h, "carpentry");
    let PageView::Workbench(bench) = &view(&h).page else {
        panic!("no workbench");
    };
    // The one that takes any plank: rare and masterwork planks fit.
    let sim = &shell(&h).session().sim;
    let takes = |id: &str| {
        let (_, def) = sim.content.actions.find(id).unwrap();
        def.inputs.iter().any(|i| {
            matches!(i, rules::content::kinds::action::Input::Tag { tag, count, .. }
                if sim.content.tags.name(*tag) == "plank" && *count >= 2)
        })
    };
    let row = bench.recipes.iter().position(|r| takes(&r.action)).unwrap();
    let at = u32::from(bench.first) + u32::try_from(row).unwrap();
    click_hit(&mut h, widget::RECIPE, at);
    let strap = |h: &H| detail(h).rare.clone().unwrap();
    let first = strap(&h);
    assert!(first.trays.len() >= 2, "{first:?}");
    assert!(first.picked.is_empty() && first.gains.is_empty());
    assert_eq!(first.odds, "Click to use a rare material");
    assert_eq!(detail(&h).button.label, h.ctx().text("pages.start"));
    let best = first.trays[0].clone();
    assert_eq!(best.rarity, 2, "the best first");
    click_hit(&mut h, widget::FIND, hit::PICK);
    let one = strap(&h);
    assert_eq!(one.trays[0].count, "1 / 1");
    assert_ne!(one.gains, "");
    click_hit(&mut h, widget::FIND, hit::PICK + 1);
    assert_eq!(strap(&h).picked.len(), 2, "both kinds");
    assert!(strap(&h).odds.contains(", "), "{}", strap(&h).odds);
    click_hit(&mut h, widget::FIND, hit::PICK);
    assert_eq!(strap(&h).picked.len(), 1, "past the most it is none again");
    let other = if row == 0 { at + 1 } else { at - 1 };
    click_hit(&mut h, widget::RECIPE, other);
    click_hit(&mut h, widget::RECIPE, at);
    assert!(strap(&h).picked.is_empty(), "another recipe clears it");
}

/// The strap names the one thing there is, and so does the hint over its tray, which
/// says too when a click takes it out.
#[test]
fn the_strap_says_what_a_click_uses() {
    let mut h = in_the_world();
    let sim = &mut h.screen_mut::<Shell>().unwrap().session_mut().sim;
    let (log, _) = sim.content.items.find("log_birch").unwrap();
    sim.world.bank.put(log, Rarity::Rare, 1, Ql(400_000));
    open(&mut h, "carpentry");
    let strap = |h: &H| detail(h).rare.clone().unwrap();
    let says = "Click to use 1 × rare birch log";
    assert_eq!(strap(&h).odds, says);
    let hint = |h: &mut H| {
        let (x, y) = hit_px(h, widget::FIND, hit::PICK).unwrap();
        h.point(x, y);
        h.steps(2);
        view(h).hint.clone()
    };
    assert_eq!(hint(&mut h), says);
    click_hit(&mut h, widget::FIND, hit::PICK);
    assert!(strap(&h).odds.starts_with("Rare "), "{}", strap(&h).odds);
    assert_eq!(hint(&mut h), "Click to take out the rare birch log");
}

#[test]
fn a_recipe_that_runs_plainly_can_still_take_a_rare_unit() {
    let mut h = in_the_world();
    h.show_debug("cheat_skill_50");
    h.steps(1);
    h.show_debug("cheat_rares");
    h.steps(1);
    open(&mut h, "carpentry");
    // One that can be done now and has a place for a rare thing.
    let PageView::Workbench(bench) = &view(&h).page else {
        panic!("no workbench");
    };
    let rows = (u32::from(bench.first)..).take(bench.recipes.len());
    let fits = |h: &H| detail(h).rare.is_some() && detail(h).button.enabled;
    for row in rows {
        if !fits(&h) {
            click_hit(&mut h, widget::RECIPE, row);
        }
    }
    assert!(fits(&h));
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(detail(&h).active);
    click_hit(&mut h, widget::FIND, hit::PICK);
    let chosen = detail(&h);
    assert!(!chosen.active, "with it, it is another job");
    assert!(chosen.one.as_ref().unwrap().enabled && !chosen.button.enabled);
    click_hit(&mut h, widget::BUTTON, item::MAKE_ONE);
    assert!(detail(&h).active);
    assert!(detail(&h).rare.as_ref().unwrap().runs);
    for _ in 0..200 {
        h.steps(60);
        if !detail(&h).rare.as_ref().is_some_and(|s| s.runs) {
            break;
        }
    }
    assert!(detail(&h).active, "the plain work goes on");
}

#[test]
fn without_rare_material_the_sheet_is_as_it_was() {
    let mut h = in_the_world();
    h.show_debug("cheat_kit_slice");
    h.steps(1);
    open(&mut h, "carpentry");
    assert_eq!(detail(&h).rare, None);
}

#[test]
fn what_was_found_away_leads_the_report_and_no_card_follows() {
    let mut h = in_the_world();
    click_hit(&mut h, widget::CARD, 0);
    // Two days of felling away always bring something.
    if let Some(shell) = h.screen_mut::<Shell>() {
        let _ = shell.session_mut().apply(&Command::Away {
            seconds: 48 * 3_600,
        });
    }
    for _ in 0..4_000 {
        h.steps(1);
        if matches!(
            view(&h).modal.as_ref().map(|m| &m.body),
            Some(ModalBody::Away(_))
        ) {
            break;
        }
    }
    let Some(ModalBody::Away(away)) = view(&h).modal.as_ref().map(|m| m.body.clone()) else {
        panic!("no report");
    };
    let first = &away.sections[0];
    assert_eq!(first.id, "found", "{:?}", away.sections);
    assert!(first.rows[0].rarity >= 1);
    assert!(first.rows[0].value.starts_with("after "));
    let got = away.sections.iter().find(|s| s.id == "got").unwrap();
    assert!(got.rows.iter().all(|r| r.rarity == 0), "told once");
    assert_eq!(shell(&h).ui().finds.waiting.len(), 0);
    // The log has a line of each, and what luck is, once.
    let words = h.ctx().text("log.lucky").to_owned();
    click_hit(&mut h, widget::MODAL, 0);
    open(&mut h, "log");
    let PageView::Log(log) = &view(&h).page else {
        panic!("no log");
    };
    let lines = log.rows.iter().filter(|r| r.text == words).count();
    assert_eq!(lines, 1, "{log:?}");
}

/// What some recipe takes is not said to be good for a sale only.
#[test]
fn a_rare_thing_says_when_it_goes_in_a_recipe() {
    let h = in_the_world();
    let mut sim = shell(&h).session().sim.clone();
    sim.world.skills.fill(rules::Pts::points(90));
    let content = sim.content.clone();
    let text = Text::over(h.ctx(), &content.text);
    let sale = text.get("rare.keepsake");
    let mut asked = 0;
    for (item, _) in content.items.iter().filter(|(_, def)| def.stack) {
        let ql = rules::Ql(300_000);
        let key = sim.world.bank.put(item, Rarity::Rare, 1, ql);
        if game::pages::rares::recipes(&sim, Holding::Stack(key)).is_empty() {
            continue;
        }
        asked += 1;
        let line = game::pages::rares::does(&sim, item, Rarity::Rare, &text, &Fmt::of(h.ctx()));
        assert_ne!(line, Some(sale.clone()), "{}", content.items.get(item).id);
    }
    assert!(asked > 10, "{asked}");
}

/// `seconds` pass away with the job under way a lucky one that gives `tier`; plays
/// until the run is closed.
fn lucky_away(h: &mut H, tier: Rarity, seconds: u64) {
    let Some(there) = h.screen_mut::<Shell>() else {
        panic!("no shell");
    };
    let session = there.session_mut();
    let luck = Command::Cheat(rules::cheat::CheatCmd::Lucky(tier));
    for command in [luck, Command::Away { seconds }] {
        if let Err(why) = session.apply(&command) {
            panic!("{command:?}: {why:?}");
        }
    }
    for _ in 0..4_000 {
        h.steps(1);
        if shell(h).session().sim.world.away.is_none() {
            break;
        }
    }
    h.steps(2);
}

/// The find the modal open is about.
fn boxed(h: &H) -> Option<&FindView> {
    match view(h).modal.as_ref().map(|m| &m.body) {
        Some(ModalBody::Find(find)) => Some(find),
        _ => None,
    }
}

/// A time away too short for a report is told of by toasts: what it found has
/// its card or its box all the same.
#[test]
fn a_find_of_a_short_time_away_is_shown_too() {
    for tier in [Rarity::Rare, Rarity::Fantastic] {
        let mut h = in_the_world();
        click_hit(&mut h, widget::CARD, 0);
        lucky_away(&mut h, tier, 60);
        let shown = match tier {
            Rarity::Rare => card(&h).rarity,
            _ => boxed(&h).map_or(0, |find| find.rarity),
        };
        assert_eq!(shown, game::shell::toasts::tier_of(tier));
    }
}

/// The report of a time away opens over the box of a find nobody has closed:
/// the box comes back after it.
#[test]
fn a_box_not_closed_comes_back_after_the_report() {
    let mut h = lucky("cheat_lucky_masterwork");
    assert_eq!(boxed(&h).map(|find| find.rarity), Some(2));
    lucky_away(&mut h, Rarity::Fantastic, 3_600);
    let Some(ModalBody::Away(away)) = view(&h).modal.as_ref().map(|m| m.body.clone()) else {
        panic!("no report: {:?}", view(&h).modal);
    };
    // The best find leads it, and what ran is still said.
    assert!(away.headline.starts_with("Fabled "), "{}", away.headline);
    let ran = shell(&h).ui().last_away.clone().unwrap();
    let text = Text::over(h.ctx(), &shell(&h).session().sim.content.text);
    let ran = modal::headline(&ran, &shell(&h).session().sim, &text);
    assert_eq!(away.summary[0], ran);
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(2);
    assert_eq!(boxed(&h).map(|find| find.rarity), Some(2));
}

/// What has no room goes to the hold and the walk goes on: it is said once for each
/// thing, and again only after some of it came in.
#[test]
fn what_goes_to_the_hold_is_said_once() {
    let mut h = in_the_world();
    let shell = h.screen_mut::<Shell>().unwrap();
    let sim = &mut shell.session_mut().sim;
    sim.world.skills.fill(rules::Pts::points(50));
    let content = sim.content.clone();
    sim.world.bank.slots = sim.world.bank.used(&content);
    let keeps = |action: &rules::content::kinds::action::ActionDef| {
        let table = action.extra.map(|t| content.loot.get(t));
        let mut rows = table.into_iter().flat_map(|t| &t.entries);
        rows.any(|row| !content.in_pantry(row.item) && sim.world.bank.plain(row.item) == 0)
    };
    let mut walks = content.actions.iter().filter(|(id, def)| {
        let plan = sim.plan(*id, None);
        def.only_finds() && keeps(def) && plan.is_ok_and(|p| p.missing.is_empty())
    });
    // Only the private content has a walk that brings food too.
    let Some((action, _)) = walks.next() else {
        return;
    };
    let start = rules::Command::Start {
        action,
        target: None,
        until: rules::state::Until::Forever,
    };
    shell.session_mut().apply(&start).unwrap();
    for _ in 0..4 {
        h.steps(1_500);
    }
    let shell = h.screen::<Shell>().unwrap();
    assert_eq!(shell.session().sim.world.activity.action(), Some(action));
    let text = Text::over(h.ctx(), &content.text);
    let rows = shell
        .ui()
        .toasts
        .log_rows(&[ToastKind::Stopped], &text, &Fmt::of(h.ctx()));
    let mut told: Vec<_> = rows.iter().map(|row| row.text.clone()).collect();
    told.retain(|words| words.starts_with("In the hold: "));
    let all = told.len();
    told.sort();
    told.dedup();
    assert!(all > 0 && all == told.len(), "{rows:?}");
}
