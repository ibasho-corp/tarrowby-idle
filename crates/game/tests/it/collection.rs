//! The Collection page and the pets (tickets 0235, 0416): the content's
//! pets, the page through the Harness by clicks alone, the pet beside the
//! work, and the card when one comes.

use std::collections::BTreeSet;

use game::pages::collection::{self, CollectionBody, PetsView, item};
use game::pages::yard::WALKER;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::pets::{Pose, face_of};
use game::skin::widget;
use game::view::{ModalBody, PageView, ShellView};
use rules::content::kinds::action::ActionKind;
use rules::content::kinds::skill::SkillKind;
use rules::pets::HOUR;
use rules::{Content, Sim, Steps};
use shuyi::ui::frame::Hit;

use crate::{H, click_hit, hit_px, in_the_world};

/// The game's own content, the private files over the public ones.
fn own() -> Content {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => content,
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn every_skill_with_work_has_a_pet_of_its_own_name() {
    let content = own();
    let fighting = content.tuning.combat.fighting;
    let mut without = Vec::new();
    for (id, skill) in content.skills.iter() {
        // A tool's and a weapon's skill rises by other work.
        let works = skill.kind == SkillKind::Main && content.actions_of_skill.contains_key(&id);
        if (works || fighting == Some(id)) && !content.pets.contains_key(&id) {
            without.push(skill.id.as_str());
        }
    }
    assert!(
        without.is_empty() || !game::has_private_files(),
        "{without:?}: each needs a row in content/pets.ron, three texts and a drawing"
    );
    // A load burns by itself and gives no hours: a skill of loads alone
    // would never bring its pet.
    for (&skill, pet) in &content.pets {
        let Some(actions) = content.actions_of_skill.get(&skill) else {
            continue;
        };
        let by_hand = |&a: &rules::ActionId| content.actions.get(a).kind != ActionKind::Burn;
        assert!(actions.iter().any(by_hand), "{} has only loads", pet.id);
    }
    let mut names = BTreeSet::new();
    let old = content.old_pets.iter().map(|pet| &pet.def);
    for pet in content.pets.values().chain(old) {
        let text = |suffix: &str| &content.text[&format!("pet.{}{suffix}", pet.id)];
        assert!(names.insert(text("")), "two pets are called {}", text(""));
        assert!(text(".about").ends_with('.'), "{}", text(".about"));
        assert!(!text(".kind").ends_with('.'), "{}", text(".kind"));
    }
}

#[test]
fn every_pet_is_drawn_where_the_art_is_there() {
    let h = in_the_world();
    let skin = game::skin::of(&h.ctx().game);
    let Some(art) = skin.art() else {
        return;
    };
    let own = own();
    let old = own.old_pets.iter().map(|pet| pet.def.id.as_str());
    for id in own.pets.values().map(|pet| pet.id.as_str()).chain(old) {
        for pose in Pose::ALL {
            assert!(art.pets().figure(id, pose).is_some(), "{id}: no {pose:?}");
        }
        assert_ne!(
            art.pets().icon(&face_of(id)),
            art.pets().icon("pet"),
            "{id}"
        );
    }
}

/// The shell's view in `h`.
fn view(h: &H) -> ShellView {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    shell.view().clone()
}

/// The world in `h`.
fn sim(h: &H) -> &Sim {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    &shell.session().sim
}

/// The pets' tab in `h`.
fn pets(h: &H) -> PetsView {
    match view(h).page {
        PageView::Collection(page) => {
            let CollectionBody::Pets(pets) = page.body else {
                panic!("not the pets")
            };
            pets
        }
        other => panic!("{other:?}"),
    }
}

/// The sidebar's row of the Collection page in `h`.
fn row(h: &H) -> Option<u32> {
    let rows = view(h).sidebar.rows;
    let at = rows.iter().position(|r| r.id == PageRef::Collection.id())?;
    u32::try_from(at).ok()
}

/// A world with hours in every skill and a pet from some, on the page.
fn some() -> H {
    let mut h = in_the_world();
    h.show_debug("cheat_pets_some");
    h.steps(1);
    let row = row(&h).unwrap_or_else(|| panic!("no row"));
    click_hit(&mut h, widget::SIDEBAR, row);
    h
}

/// Clicks the tile at `n`, scrolled into sight by the bar's arrows.
fn click_tile(h: &mut H, n: usize) {
    use game::shell::scroll::{Bar, Part, item as arrow};
    for part in [Part::Down, Part::Up] {
        for _ in 0..12 {
            if hit_px(h, widget::PET, tile(n)).is_some() {
                click_hit(h, widget::PET, tile(n));
                return;
            }
            let Some((x, y)) = hit_px(h, widget::SCROLL, arrow(Bar::Page, part)) else {
                break;
            };
            h.click(x, y);
        }
    }
    panic!("tile {n} is nowhere");
}

/// The hit item of the tile at `n`.
fn tile(n: usize) -> u32 {
    item::TILE + u32::try_from(n).unwrap_or(u32::MAX)
}

#[test]
fn the_page_opens_after_an_hour_of_work() {
    let mut h = in_the_world();
    h.steps(1);
    let locked = |h: &H| {
        let mut rows = view(h).sidebar.rows.into_iter();
        let row = rows.find(|r| r.id == PageRef::Collection.id());
        row.is_some_and(|r| r.locked.as_deref() == Some("Opens after one hour of work"))
    };
    assert!(locked(&h));
    assert_eq!(view(&h).header.pet, None);
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    let world = &mut shell.session_mut().sim.world;
    let half = Steps(HOUR / 2);
    let [a, b] = [rules::SkillId(0), rules::SkillId(1)];
    world.pets.worked.insert(a, half);
    h.steps(1);
    assert!(locked(&h));
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    shell.session_mut().sim.world.pets.worked.insert(b, half);
    h.steps(1);
    assert!(!locked(&h));
    let row = row(&h).unwrap_or_else(|| panic!("no row"));
    click_hit(&mut h, widget::SIDEBAR, row);
    let pets = pets(&h);
    assert!(pets.tiles.len() >= 6, "{pets:?}");
    assert!(pets.tiles.iter().all(|t| !t.found && !t.shown));
    // The first is told of until another is picked.
    let first = pets.detail.unwrap_or_else(|| panic!("no detail"));
    assert_eq!(first.id, pets.tiles[0].id);
    assert!(!first.found);
    let tile = &pets.tiles[0];
    assert_eq!((tile.picked, first.facts.len()), (true, 3));
}

#[test]
fn the_page_is_told_of_once_and_marked_until_it_is_looked_at() {
    let mut h = in_the_world();
    h.show_debug("cheat_pets_some");
    h.steps(40);
    let marked = |h: &H| {
        let rows = view(h).sidebar.rows;
        let page = rows.into_iter().find(|r| r.id == PageRef::Collection.id());
        page.is_some_and(|r| !r.mark.is_empty())
    };
    assert!(marked(&h));
    let row = row(&h).unwrap_or_else(|| panic!("no row"));
    click_hit(&mut h, widget::SIDEBAR, row);
    h.steps(2);
    assert!(!marked(&h));
    // The log has its notice, and no second one however long it stays open.
    h.steps(100);
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    let lines = shell.ui().toasts.log.iter();
    let lines = lines.filter(|e| e.icon == "page.collection");
    assert_eq!(lines.count(), 1);
}

#[test]
fn the_finds_have_a_tab_once_there_is_one() {
    let mut h = some();
    let tabs = |h: &H| match view(h).page {
        PageView::Collection(page) => page.tabs.len(),
        other => panic!("{other:?}"),
    };
    let before = tabs(&h);
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    let sim = &mut shell.session_mut().sim;
    let [log, ore] = ["log_birch", "ore_iron"].map(|id| {
        let item = sim.content.items.find(id);
        item.unwrap_or_else(|| panic!("no {id}")).0
    });
    sim.world.finds.insert(log, [3, 0, 0]);
    sim.world.finds.insert(ore, [2, 1, 0]);
    h.steps(1);
    assert_eq!(tabs(&h), before + 1);
    click_hit(&mut h, widget::TAB, 1);
    let finds = |h: &H| match view(h).page {
        PageView::Collection(page) => match page.body {
            CollectionBody::Finds(finds) => finds,
            other @ CollectionBody::Pets(_) => panic!("not the finds: {other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let all = finds(&h);
    let tiles: Vec<_> = all
        .tiles
        .iter()
        .map(|t| (t.id.as_str(), t.rarity))
        .collect();
    assert_eq!(tiles, [("ore_iron", 2), ("log_birch", 1)], "the best first");
    assert!(
        all.count.contains('5') && all.count.contains('1'),
        "{}",
        all.count
    );
    assert_eq!(all.detail.map(|d| d.facts.len()), Some(2));
    click_tile(&mut h, 1);
    let told = finds(&h).detail.unwrap_or_else(|| panic!("no detail"));
    assert_eq!((told.tile.id.as_str(), told.facts.len()), ("log_birch", 1));
}

#[test]
fn a_pet_is_picked_shown_and_put_away_by_clicks() {
    let mut h = some();
    let all = pets(&h);
    let found: Vec<usize> = (0..all.tiles.len())
        .filter(|&n| all.tiles[n].found)
        .collect();
    assert!(found.len() >= 2 && found.len() < all.tiles.len());
    assert!(all.tiles[found[0]].shown, "the first shows itself");
    click_tile(&mut h, found[1]);
    let now = pets(&h);
    assert!(now.tiles[found[1]].picked && !now.tiles[found[1]].shown);
    let told = now.detail.unwrap_or_else(|| panic!("no detail"));
    assert_eq!(told.title, now.tiles[found[1]].name);
    // Show it: it is beside the work.
    click_hit(&mut h, widget::BUTTON, 0);
    assert!(pets(&h).tiles[found[1]].shown);
    let pet = view(&h).header.pet.unwrap_or_else(|| panic!("no pet"));
    assert_eq!((pet.id.as_str(), pet.awake), (told.id.as_str(), false));
    // Put away: none is, and what it gives stays.
    let gives = |h: &H| rules::pets::mods(&sim(h).content, &sim(h).world).count();
    let before = gives(&h);
    click_hit(&mut h, widget::BUTTON, 0);
    assert_eq!(view(&h).header.pet, None);
    assert_eq!(hit_px(&h, widget::PET, item::IN_HEAD), None);
    assert_eq!(gives(&h), before);
}

/// A pet whose skill is no more is after the others, and is shown, named beside
/// the work and put away as they are.
#[test]
fn a_pet_of_a_skill_that_is_no_more_is_on_the_page() {
    let mut h = some();
    let all = pets(&h).tiles.len();
    let old = sim(&h).content.old_pets.len();
    if old == 0 {
        return;
    }
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    let world = &mut shell.session_mut().sim.world;
    for n in (0..old).filter_map(|n| u16::try_from(n).ok()) {
        let id = rules::ids::PetId(n);
        world.pets.old.insert(id, rules::pets::Found::default());
    }
    h.steps(1);
    assert_eq!(pets(&h).tiles.len(), all + old);
    for n in all..all + old {
        click_tile(&mut h, n);
        let told = pets(&h).detail.unwrap_or_else(|| panic!("no detail"));
        assert_eq!(told.title, pets(&h).tiles[n].name);
        assert!(told.found && told.button.enabled);
        assert_eq!(told.facts.len(), 3);
        click_hit(&mut h, widget::BUTTON, 0);
        assert!(pets(&h).tiles[n].shown);
        assert_eq!(pets(&h).tiles.iter().filter(|t| t.shown).count(), 1);
        let pet = view(&h).header.pet.unwrap_or_else(|| panic!("no pet"));
        assert_eq!((&pet.id, &pet.name), (&told.id, &told.title));
        // The one beside the work leads back to it.
        let (x, y) = hit_px(&h, widget::PET, item::IN_HEAD).unwrap_or_else(|| panic!("no hit"));
        h.point(x, y);
        assert!(view(&h).hint.contains(&pet.name), "{}", view(&h).hint);
        h.click(x, y);
        assert!(pets(&h).tiles[n].picked);
        click_hit(&mut h, widget::BUTTON, 0);
        assert_eq!(view(&h).header.pet, None);
    }
}

#[test]
fn a_missing_pets_button_goes_to_its_work() {
    let mut h = some();
    let all = pets(&h);
    let mut went = 0;
    for n in (0..all.tiles.len()).filter(|&n| !all.tiles[n].found) {
        let row = row(&h).unwrap_or_else(|| panic!("no row"));
        click_hit(&mut h, widget::SIDEBAR, row);
        click_tile(&mut h, n);
        let told = pets(&h).detail.unwrap_or_else(|| panic!("no detail"));
        assert_eq!(told.id, all.tiles[n].id);
        if !told.button.enabled {
            continue;
        }
        click_hit(&mut h, widget::BUTTON, 0);
        let page = view(&h).header.page;
        let content = &sim(&h).content;
        let skill = content.skills.find(&told.id).map(|(id, _)| id);
        let skill = skill.unwrap_or_else(|| panic!("no {}", told.id));
        let hosts = content
            .pages
            .find(&page)
            .map(|(_, p)| p.hosts.contains(&skill));
        assert_eq!(hosts, Some(true), "{} is not worked on {page}", told.id);
        went += 1;
    }
    assert!(went >= 3, "{went}");
}

#[test]
fn the_pet_beside_the_work_leads_to_its_place() {
    let mut h = in_the_world();
    h.show_debug("cheat_pet");
    h.steps(1);
    let pet = view(&h).header.pet.unwrap_or_else(|| panic!("no pet"));
    assert!(!pet.awake, "nothing runs");
    click_hit(&mut h, widget::CARD, 0);
    let pet = view(&h).header.pet.unwrap_or_else(|| panic!("no pet"));
    assert!(pet.awake);
    let (x, y) = hit_px(&h, widget::PET, item::IN_HEAD).unwrap_or_else(|| panic!("no pet hit"));
    h.point(x, y);
    assert!(view(&h).hint.contains(&pet.name), "{}", view(&h).hint);
    h.click(x, y);
    assert_eq!(view(&h).header.page, PageRef::Collection.id());
    let told = pets(&h).detail.unwrap_or_else(|| panic!("no detail"));
    assert_eq!((told.id, told.found), (pet.id, true));
}

#[test]
fn the_pet_covers_nothing_to_click_on_any_page() {
    let mut h = in_the_world();
    h.show_debug("cheat_skill_50");
    h.show_debug("cheat_pets_some");
    h.steps(1);
    let rows = view(&h).sidebar.rows;
    for (n, row) in (0..).zip(&rows) {
        if row.open.is_some() {
            continue;
        }
        click_hit(&mut h, widget::SIDEBAR, n);
        assert_eq!(view(&h).header.page, row.id);
        let hits = h.game().buffer().hits();
        if let PageView::Homestead(page) = &view(&h).page {
            // It walks about in the yard: whatever it walks by takes the click.
            let own = |hit: &&Hit| (hit.widget, hit.item) == (widget::YARD, WALKER);
            let Some(at) = hits.iter().position(|hit| own(&hit)) else {
                assert!(!page.yard.walkers.is_empty(), "no pet in the yard");
                continue;
            };
            for hit in &hits[..at] {
                let over = hit.rect.intersect(&hits[at].rect).is_some();
                assert!(!over, "{hit:?} is under the pet");
            }
            continue;
        }
        let pet = hits
            .iter()
            .find(|hit| hit.widget == widget::PET && hit.item == item::IN_HEAD);
        let pet = pet.unwrap_or_else(|| panic!("no pet on {}", row.id));
        for hit in hits {
            let over = hit.rect.intersect(&pet.rect).is_some();
            // What is told lies over all of a page until it goes.
            let over = over && hit.widget != widget::TOAST;
            assert!(!over || hit == pet, "{}: {hit:?} is under the pet", row.id);
        }
    }
}

/// Felling for the last seconds before its pet comes.
fn nearly() -> H {
    let mut h = in_the_world();
    h.show_debug("cheat_pet_soon");
    h.steps(1);
    click_hit(&mut h, widget::CARD, 0);
    h
}

#[test]
fn a_pet_that_comes_has_a_card_and_a_line_of_the_log() {
    let mut h = nearly();
    assert!(view(&h).modal.is_none());
    h.steps(150);
    let modal = view(&h).modal.unwrap_or_else(|| panic!("no card"));
    let ModalBody::Pet(card) = modal.body else {
        panic!("{modal:?}")
    };
    assert_eq!(card.id, "woodcutting");
    assert!(view(&h).header.active.is_some(), "work goes on");
    // Its button shows it on its page, and the card doesn't come back.
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(5);
    assert!(view(&h).modal.is_none());
    assert_eq!(pets(&h).detail.map(|d| d.id), Some(card.id));
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    let lines = shell.ui().toasts.log.iter();
    let lines = lines.filter(|e| e.icon == face_of("woodcutting"));
    assert_eq!(lines.count(), 1);
}

#[test]
fn one_that_came_while_away_is_in_the_report_and_then_has_its_card() {
    let mut h = nearly();
    h.show_debug("cheat_away_1h");
    h.steps(40);
    let modal = view(&h).modal.unwrap_or_else(|| panic!("no report"));
    let ModalBody::Away(away) = modal.body else {
        panic!("{modal:?}")
    };
    let first = &away.sections[0];
    assert_eq!((first.id.as_str(), first.rows.len()), ("pets", 1));
    click_hit(&mut h, widget::MODAL, 0);
    h.steps(2);
    let modal = view(&h).modal.unwrap_or_else(|| panic!("no card"));
    assert!(matches!(modal.body, ModalBody::Pet(_)), "{modal:?}");
    click_hit(&mut h, widget::MODAL, 1);
    h.steps(2);
    assert!(view(&h).modal.is_none());
}

#[test]
fn a_long_list_scrolls_to_the_pet_asked_for() {
    let h = some();
    let all = collection::skills(sim(&h));
    let last = *all.last().unwrap_or_else(|| panic!("no pets"));
    let mut ui = game::shell::state::UiState::default();
    game::shell::pets::go(&mut ui, sim(&h), last);
    let row = (all.len() - 1) / collection::ACROSS;
    assert_eq!(usize::from(ui.scroll()), row);
    assert_eq!(ui.page, PageRef::Collection);
}
