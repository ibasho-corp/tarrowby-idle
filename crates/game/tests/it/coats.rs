//! Coats by the mouse (tickets 0630 to 0632): why a rare one sells for more,
//! the mark of one never owned where a pair is chosen, the ranch's herd book,
//! the notices and the away report.

use game::pages::coats::BookView;
use game::pages::ranch::{Mode, PenSheet, Pick, item};
use game::shell::{Shell, cheats};
use game::skin::widget;
use game::view::{ModalBody, PageView};
use rules::ranch::{RanchCmd, coats};
use rules::{AnimalId, Command, Sim, SpeciesId};

use crate::{H, click_hit, in_the_world};

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn shell(h: &mut H) -> &mut Shell {
    there(h.screen_mut::<Shell>())
}

fn sim(h: &mut H) -> &mut Sim {
    &mut shell(h).session_mut().sim
}

fn page(h: &H) -> PageView {
    there(h.screen::<Shell>()).view().page.clone()
}

fn sheet(h: &H) -> PenSheet {
    match page(h) {
        PageView::Pens(view) => view.sheet,
        other => panic!("no pens: {other:?}"),
    }
}

/// The herd book, open; where its list begins.
fn book(h: &H) -> (BookView, u16) {
    let from = there(h.screen::<Shell>()).view().scroll.first;
    match page(h) {
        PageView::Pens(view) => (there(view.open), from),
        other => panic!("no pens: {other:?}"),
    }
}

/// A ranch of a few weeks with its page open; none in a build without the
/// private files.
fn ranch() -> Option<H> {
    let mut h = in_the_world();
    cheats::run(shell(&mut h).session_mut(), cheats::RANCH);
    if sim(&mut h).world.ranch.animals.is_empty() {
        return None;
    }
    shell(&mut h).ui_mut().page = game::shell::intent::PageRef::Page("ranch".to_owned());
    h.steps(2);
    Some(h)
}

/// The first female or male of the first pen.
fn first(h: &mut H, female: bool) -> (AnimalId, SpeciesId) {
    let animals = &sim(h).world.ranch.animals;
    let one = animals
        .iter()
        .find(|(_, a)| a.home == 0 && a.female == female);
    let (id, a) = there(one);
    (*id, a.species)
}

fn look(h: &mut H, id: AnimalId, mode: Mode) {
    let ui = &mut shell(h).ui_mut().ranch;
    (ui.pick, ui.mode) = (Some(Pick::Animal(id)), mode);
    h.steps(2);
}

#[test]
fn the_sale_says_what_a_rare_coat_adds() {
    let Some(mut h) = ranch() else {
        return;
    };
    let (id, _) = first(&mut h, false);
    let mut lines = |coat| {
        there(sim(&mut h).world.ranch.animals.get_mut(&id)).coat = coat;
        look(&mut h, id, Mode::Part);
        sheet(&h).lines
    };
    assert_eq!(lines(0).len(), 1, "a plain one says nothing of it");
    let rare = lines(3);
    assert_eq!(rare.len(), 2, "{rare:?}");
    assert!(rare[1].contains("100%"), "{rare:?}");
}

#[test]
fn the_sale_says_what_ranching_adds_to_a_well_bred_one() {
    let Some(mut h) = ranch() else {
        return;
    };
    let (id, _) = first(&mut h, false);
    let mut lines = |level, gene| {
        let sim = sim(&mut h);
        let skill = usize::from(sim.content.tuning.ranch.skill.0);
        sim.world.skills[skill] = rules::Pts::points(level);
        let animal = there(sim.world.ranch.animals.get_mut(&id));
        (animal.coat, animal.genes) = (0, [gene; 3]);
        look(&mut h, id, Mode::Part);
        sheet(&h).lines
    };
    assert_eq!(lines(50, 75).len(), 1, "nothing at 50");
    assert_eq!(
        lines(90, 35).len(),
        1,
        "nothing for the numbers of a bought one"
    );
    let bred = lines(90, 75);
    assert_eq!(bred.len(), 2, "{bred:?}");
    assert!(bred[1].contains("590%"), "{bred:?}");
}

#[test]
fn a_pair_marks_each_coat_never_owned_and_leads_to_the_book() {
    let Some(mut h) = ranch() else {
        return;
    };
    let (id, kind) = first(&mut h, true);
    let content = sim(&mut h).content.clone();
    let def = content.species.get(kind);
    let name = |n: u8| {
        let key = format!("species.{}.coat.{n}", def.id);
        content.text[&key].to_lowercase()
    };
    let mut marked = |bits: u8| {
        let world = &mut sim(&mut h).world;
        there(world.ranch.book.get_mut(&kind)).coats = bits;
        for animal in world.ranch.animals.values_mut() {
            animal.carrying = None;
            animal.condition.0 = 100 * rules::ranch::herd::POINT;
        }
        look(&mut h, id, Mode::Pair);
        let notes = there(sheet(&h).rows.first().cloned()).notes;
        let new = notes.into_iter().filter(|n| n.starts_with("New color"));
        new.collect::<Vec<_>>().join("; ")
    };
    let new = marked(0b0011);
    assert!(new.contains(&name(2)) && new.contains(&name(3)), "{new}");
    assert!(!new.contains(&name(1)), "{new}");
    assert_eq!(marked(0b1111), "");
    let button = sheet(&h).buttons;
    let button = there(button.into_iter().find(|b| b.button.label == "Colors"));
    click_hit(&mut h, widget::RANCH, button.hit);
    let (view, _) = book(&h);
    assert!(view.kinds.iter().any(|k| k.id == def.id && k.whole));
}

#[test]
fn the_book_shows_every_kind_and_locks_the_ones_never_owned() {
    let Some(mut h) = ranch() else {
        return;
    };
    sim(&mut h).world.ranch.book.clear();
    cheats::run(shell(&mut h).session_mut(), cheats::COATS);
    h.steps(1);
    click_hit(&mut h, widget::RANCH, item::BOOK);
    let (view, _) = book(&h);
    // What the book stands before is not on the page: no link that can't be clicked.
    let PageView::Pens(pens) = page(&h) else {
        panic!("no pens");
    };
    assert!(pens.homes.is_empty() && pens.hay.is_none() && pens.fill_text.is_empty());
    let world = sim(&mut h);
    assert_eq!(view.kinds.len(), usize::from(world.content.species.len()));
    for kind in &view.kinds {
        let id = there(world.content.species.names.get(&kind.id));
        let owned = usize::from(coats::count(&world.world, id));
        let shown = kind.coats.iter().filter(|c| c.owned).count();
        assert_eq!((kind.coats.len(), shown), (4, owned), "{}", kind.id);
        assert_eq!((kind.whole, kind.locked), (owned == 4, owned == 0));
        assert!(!kind.count.is_empty() && !kind.gives.is_empty());
        assert!(!kind.leads.is_empty(), "{} leads nowhere", kind.id);
        assert_eq!(kind.best.is_empty(), kind.locked, "{}", kind.id);
    }
    assert!(view.kinds[0].whole && there(view.kinds.last()).locked);
    // A click on a kind shows its pen, and the button closes the book.
    click_hit(&mut h, widget::RANCH, view.kinds[0].hit);
    let open = |h: &H| matches!(page(h), PageView::Pens(view) if view.open.is_some());
    assert!(matches!(page(&h), PageView::Pens(_)) && !open(&h));
    click_hit(&mut h, widget::RANCH, item::BOOK);
    assert!(open(&h));
    click_hit(&mut h, widget::RANCH, item::BOOK);
    assert!(!open(&h));
}

/// Every kind there is has its row in the herd book, which can be scrolled to and
/// leads somewhere: a tamed beast to where it is tamed.
#[test]
fn the_colors_of_every_kind_are_reached_in_the_book() {
    let Some(mut h) = ranch() else {
        return;
    };
    let content = sim(&mut h).content.clone();
    for (kind, def) in content.species.iter() {
        sim(&mut h).world.ranch.animals.clear();
        let shell = shell(&mut h);
        let session = shell.session().sim.clone();
        game::shell::pets::go_to_coats(shell.ui_mut(), &session, kind);
        h.steps(2);
        let (view, from) = book(&h);
        let row = there(view.kinds.iter().position(|k| k.id == def.id));
        assert!(usize::from(from) <= row, "{}", def.id);
        // A click on the same spot too soon after another page is no new one.
        h.steps(60);
        click_hit(&mut h, widget::RANCH, view.kinds[row].hit);
        let tamed = matches!(page(&h), PageView::Cards(_));
        assert_eq!(tamed, !def.sold, "{}: {:?}", def.id, page(&h));
    }
}

/// The Collection opens with work, a pet or a rare find, not with an animal, and has
/// no tab for them.
#[test]
fn an_animal_does_not_open_the_collection() {
    let Some(mut h) = ranch() else {
        return;
    };
    let sim = sim(&mut h);
    sim.world.pets = rules::pets::Pets::default();
    sim.world.finds.clear();
    assert!(!sim.world.ranch.book.is_empty());
    assert!(!game::pages::collection::begun(sim));
}

#[test]
fn a_new_coat_is_told_of_and_its_notice_leads_to_the_book() {
    let Some(mut h) = ranch() else {
        return;
    };
    let (id, kind) = first(&mut h, true);
    // All but the one that the next hen bought has.
    let mut trial = sim(&mut h).clone();
    let sell = Command::Ranch(RanchCmd::Sell { animal: id });
    let buy = Command::Ranch(RanchCmd::Buy {
        pen: 0,
        species: kind,
        female: true,
    });
    trial.world.coins = rules::units::Coins(1_000_000);
    there(trial.world.ranch.animals.get_mut(&id)).carrying = None;
    let ready = trial.clone();
    for command in [&sell, &buy] {
        let done = shuyi::core::TurnRules::apply(&mut trial, command);
        assert!(done.is_ok(), "{done:?}");
    }
    let coat = there(trial.world.ranch.animals.values().next_back()).coat;
    *sim(&mut h) = ready;
    let line = there(sim(&mut h).world.ranch.book.get_mut(&kind));
    line.coats = 0b1111 & !(1 << coat);
    shell(&mut h).ui_mut().toasts.clear();
    look(&mut h, id, Mode::Part);
    let part = there(sheet(&h).buttons.first().cloned());
    click_hit(&mut h, widget::RANCH, part.hit);
    shell(&mut h).ui_mut().toasts.clear();
    shell(&mut h).ui_mut().ranch.pick = Some(Pick::Pen(0));
    h.steps(2);
    let hen = there(sheet(&h).rows.first().cloned()).buttons[0].hit;
    click_hit(&mut h, widget::RANCH, hen);
    h.steps(30);
    let toasts = there(h.screen::<Shell>()).view().toasts.clone();
    let at = toasts
        .iter()
        .position(|t| t.text.contains("all colors owned"));
    let at = there(at);
    assert!(toasts[at].lines[0].contains('%'), "{toasts:?}");
    let at = u32::try_from(at).unwrap_or(u32::MAX);
    click_hit(&mut h, widget::TOAST, at);
    assert!(book(&h).0.kinds[0].whole);
}

#[test]
fn the_away_report_has_the_new_coats_and_a_whole_set() {
    let Some(mut h) = ranch() else {
        return;
    };
    let (_, kind) = first(&mut h, true);
    let coat = {
        let world = &mut sim(&mut h).world;
        // Both parents of the eggs under way have the rarest.
        for a in world.ranch.animals.values_mut() {
            a.coat = 3;
            if let Some(litter) = &mut a.carrying {
                litter.coat = 3;
            }
        }
        let line = there(world.ranch.book.get_mut(&kind));
        line.coats = 0b0111;
        3
    };
    let away = Command::Away { seconds: 43_200 };
    let done = shuyi::core::TurnRules::apply(sim(&mut h), &away);
    assert!(done.is_ok(), "{done:?}");
    for _ in 0..600 {
        h.steps(1);
        if sim(&mut h).world.away.is_none() {
            break;
        }
    }
    h.steps(2);
    assert!(coats::owned(&sim(&mut h).world, kind, coat));
    let shell = there(h.screen::<Shell>());
    let modal = there(shell.view().modal.clone());
    let ModalBody::Away(card) = modal.body else {
        panic!("no report: {modal:?}")
    };
    let new = there(card.sections.iter().find(|s| s.id == "coats"));
    // The kind whose set it made whole says what that gives.
    let whole = new.rows.iter().find(|row| row.raw.0 == 4);
    let whole = there(whole);
    assert!(whole.value.contains('%'), "{whole:?}");
}
