//! What the shell does when a pet comes (ticket 0416): a card over the page
//! for each, one after another, once nothing else is open; the away
//! report's rows; and the way to a pet's place on the Collection page, and
//! to a kind of animal's coats in the ranch's herd book.

use rules::away::AwayReport;
use rules::event::Event;
use rules::ids::{PetId, SkillId, SpeciesId};
use rules::pets::PetEvent;
use rules::{Sim, Steps};

use crate::pages::coats;
use crate::pages::collection;
use crate::pages::ranch::{Mode, Pick, RanchUi};
use crate::skin::pets::face_of;
use crate::text::Text;
use crate::view::IconRef;
use crate::view::overlay::{AwayRow, PetCardView};

use super::intent::{ModalOpen, PageRef};
use super::state::UiState;
use super::toasts::Part;

/// The pets that came in `events`, each with the time worked until then.
pub fn joined(events: &[Event]) -> Vec<(SkillId, Steps)> {
    let pets = events.iter().filter_map(|event| match event {
        Event::Pet(PetEvent::Joined { skill, after }) => Some((*skill, *after)),
        _ => None,
    });
    pets.collect()
}

/// Tells of `pets` that came: a line of the log each, and a card in turn.
pub fn tell(ui: &mut UiState, sim: &Sim, pets: &[(SkillId, Steps)], text: &Text<'_>) {
    for &(skill, after) in pets {
        let [name, ..] = collection::words(sim, skill, text);
        let part = Part::Pet {
            name,
            hours: collection::hours(after, text),
            skill: collection::skill_name(sim, skill, text),
        };
        let icon = face_of(&sim.content.skills.get(skill).id);
        ui.toasts.note(&part, &icon);
        ui.pets.push_back(skill);
    }
}

/// Opens the next pet's card once nothing else is open; says whether it
/// did.
pub fn next_card(ui: &mut UiState, sim: &Sim) -> bool {
    if ui.modal.is_some() || sim.world.away.is_some() {
        return false;
    }
    let next = ui.pets.pop_front();
    if let Some(skill) = next {
        ui.open(ModalOpen::Pet(skill));
    }
    next.is_some()
}

/// Shows `skill`'s pet on the Collection page, its row in sight.
pub fn go(ui: &mut UiState, sim: &Sim, skill: SkillId) {
    go_to(ui, collection::place(sim, skill).unwrap_or(0));
}

/// Shows the old pet `id` there.
pub fn go_to_old(ui: &mut UiState, sim: &Sim, id: PetId) {
    let at = collection::stayed(sim).iter().position(|&one| one == id);
    let place = collection::skills(sim).len() + at.unwrap_or(0);
    go_to(ui, u16::try_from(place).unwrap_or(0));
}

/// Shows the pet in `place` there.
fn go_to(ui: &mut UiState, place: u16) {
    ui.page = PageRef::Collection;
    ui.tabs.insert(PageRef::Collection, 0);
    ui.selection.insert(PageRef::Collection, place);
    let row = usize::from(place) / collection::ACROSS;
    let row = u16::try_from(row).unwrap_or(0);
    ui.scrolls.insert(PageRef::Collection, row);
}

/// Opens the herd book at the coats of `species`, its row in sight.
pub fn go_to_coats(ui: &mut UiState, sim: &Sim, species: SpeciesId) {
    let Some(place) = coats::pens(sim) else {
        return;
    };
    let page = PageRef::Page(place.page);
    ui.tabs.insert(page.clone(), place.tab);
    ui.ranch = RanchUi {
        pick: Some(Pick::Book),
        mode: Mode::Look,
    };
    let row = coats::place(sim, species).unwrap_or(0);
    ui.scrolls.insert(page.clone(), row);
    ui.page = page;
}

/// The card of `skill`'s pet.
pub fn card(sim: &Sim, skill: SkillId, text: &Text<'_>) -> PetCardView {
    let ctx = text.ctx();
    let [name, kind, about] = collection::words(sim, skill, text);
    let skill_name = collection::skill_name(sim, skill, text);
    let faster = collection::faster(sim);
    PetCardView {
        id: sim.content.skills.get(skill).id.clone(),
        name,
        kind,
        about,
        gives: ctx.text_with(
            "pets.card_gives",
            &[("skill", &skill_name), ("faster", &faster)],
        ),
    }
}

/// The away report's rows of the pets that came.
pub fn away_rows(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Vec<AwayRow> {
    let rows = report.pets.iter().map(|&(skill, after)| {
        let id = sim.content.skills.get(skill).id.clone();
        let [name, ..] = collection::words(sim, skill, text);
        let hours = collection::hours(after, text);
        let skill_name = collection::skill_name(sim, skill, text);
        AwayRow {
            icon: IconRef::new(face_of(&id)),
            id,
            name,
            value: text
                .ctx()
                .text_with("away.pet", &[("hours", &hours), ("skill", &skill_name)]),
            raw: (i64::try_from(after.0).unwrap_or(i64::MAX), 0),
            ..AwayRow::default()
        }
    });
    rows.collect()
}
