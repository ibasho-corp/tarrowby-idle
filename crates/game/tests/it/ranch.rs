//! The ranch by the mouse (ticket 0355): a pen built and stocked, a pair, the
//! rounds and back to the work before them, a sale in two presses, and a beast
//! taken along to a fight.

use game::pages::combat::BlowKind;
use game::pages::ranch::{PensView, item};
use game::shell::{Shell, cheats, off};
use game::skin::widget;
use game::view::PageView;
use game::view::sidebar::RowKind;
use rules::ids::AnimalId;
use rules::ranch::{DEN, RanchCmd};
use rules::state::Until;
use rules::units::Pts;
use rules::{Command, Sim};
use shuyi::assets::format::{AssetPath, DecodeCx, Formats};
use shuyi::assets::image::Image;
use shuyi::core::TurnRules;
use shuyi::prelude::Rect;
use shuyi::ui::frame::Hit;

use crate::{H, click_hit, hit_px, in_the_world};

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"))
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn sim(h: &mut H) -> &mut Sim {
    &mut there(h.screen_mut::<Shell>()).session_mut().sim
}

fn row(h: &H, page: &str) -> Option<u32> {
    let mut rows = shell(h).view().sidebar.rows.iter();
    let at = rows.position(|r| r.kind != RowKind::Group && r.id == page);
    at.and_then(|n| u32::try_from(n).ok())
}

fn open(h: &mut H, page: &str) {
    let row = there(row(h, page));
    click_hit(h, widget::SIDEBAR, row);
}

fn view(h: &H) -> PensView {
    match &shell(h).view().page {
        PageView::Pens(view) => (**view).clone(),
        other => panic!("no pens: {other:?}"),
    }
}

fn press(h: &mut H, item: u32) {
    click_hit(h, widget::RANCH, item);
}

/// Presses the button of the sheet, or of its list, that begins with `label`.
fn press_on(h: &mut H, label: &str) {
    let sheet = view(h).sheet;
    let rows = sheet.rows.iter().flat_map(|r| &r.buttons);
    let mut all = rows.chain(&sheet.buttons);
    let button = there(all.find(|b| b.button.label.starts_with(label)));
    assert!(button.button.enabled, "{label}");
    let hit = button.hit;
    press(h, hit);
}

fn pass(h: &mut H, seconds: u32) {
    let steps = seconds * 60;
    let pass = Command::Advance { steps };
    let done = sim(h).apply_to(&pass, &mut rules::event::Discard);
    assert_eq!(done, Ok(()));
    h.steps(2);
}

fn doing(h: &mut H) -> Option<String> {
    let sim = sim(h);
    let action = sim.world.activity.action()?;
    Some(sim.content.actions.get(action).id.clone())
}

fn ranch(cheat: &str) -> H {
    let mut h = in_the_world();
    let session = there(h.screen_mut::<Shell>()).session_mut();
    cheats::run(session, cheat);
    h.steps(2);
    open(&mut h, "ranch");
    h
}

#[test]
fn the_ranch_opens_with_carpentry_and_its_first_pen_is_built_and_stocked() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = in_the_world();
    assert_eq!(row(&h, "ranch"), None, "its group is folded");
    let world = sim(&mut h);
    let carpentry = there(world.content.skills.find("carpentry")).0;
    world.world.skills[usize::from(carpentry.0)] = Pts::points(8);
    h.steps(2);
    open(&mut h, "ranch");
    let new = view(&h);
    // The first pen to build, and the den with its padlock.
    assert_eq!((new.homes.len(), new.rounds.enabled), (2, false));
    assert!(new.homes[1].locked);
    let build = there(new.homes[0].build.clone()).1;
    assert!(!build.enabled, "it takes planks, nails and shafts");
    let mut h = ranch(cheats::RANCH_NEW);
    press(&mut h, item::BUILD);
    assert_eq!(view(&h).homes[0].animals.len(), 0);
    press_on(&mut h, "Hen");
    press_on(&mut h, "Rooster");
    let pen = view(&h).homes[0].clone();
    assert_eq!((pen.title.as_str(), pen.animals.len()), ("Hens", 2));
    // The first of them, and the only mate there is.
    press(&mut h, pen.first);
    press_on(&mut h, "Pair");
    press_on(&mut h, "Pair");
    assert!(view(&h).homes[0].animals[0].carrying);
    // Half a day on there are chicks, and one round of all there is.
    pass(&mut h, 12 * 3_600);
    assert!(view(&h).homes[0].animals.len() > 2);
}

#[test]
fn the_rounds_empty_the_stores_and_go_back_to_the_work_before() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH);
    let fell = there(sim(&mut h).content.actions.find("fell_birch")).0;
    let start = Command::Start {
        action: fell,
        target: None,
        until: Until::Forever,
    };
    let began = sim(&mut h).apply_to(&start, &mut rules::event::Discard);
    assert_eq!(began, Ok(()));
    h.steps(2);
    assert!(view(&h).ready.len() >= 3, "{:?}", view(&h).ready);
    press(&mut h, item::ROUNDS);
    assert_eq!(doing(&mut h).as_deref(), Some("do_rounds"));
    assert!(view(&h).progress.is_some());
    pass(&mut h, 120);
    assert_eq!(doing(&mut h).as_deref(), Some("fell_birch"));
    assert!(view(&h).ready.is_empty(), "{:?}", view(&h).ready);
    assert!(!view(&h).rounds.enabled);
}

#[test]
fn an_animal_is_sold_in_two_presses_and_a_locked_one_not() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH);
    let last = |h: &H| {
        let pen = view(h).homes[0].clone();
        pen.first + u32::try_from(pen.animals.len()).unwrap() - 1
    };
    let before = view(&h).homes[0].animals.len();
    let hen = last(&h);
    press(&mut h, hen);
    press_on(&mut h, "Lock");
    let sell = |h: &H| {
        let buttons = view(h).sheet.buttons;
        there(
            buttons
                .into_iter()
                .find(|b| b.button.label.starts_with("Sell")),
        )
    };
    assert!(!sell(&h).button.enabled);
    press_on(&mut h, "Unlock");
    press_on(&mut h, "Sell");
    assert_eq!(view(&h).homes[0].animals.len(), before, "asked first");
    assert!(sell(&h).danger);
    press_on(&mut h, "Back");
    press_on(&mut h, "Sell");
    press_on(&mut h, "Sell");
    assert_eq!(view(&h).homes[0].animals.len(), before - 1);
}

#[test]
fn a_beast_taken_along_shows_in_the_fight_and_a_click_goes_to_it() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH);
    let den = view(&h).homes.into_iter().find(|p| p.title == "Den");
    let den = there(den);
    let list = usize::try_from(den.hit - item::PEN).unwrap();
    for _ in 0..list {
        click_hit(&mut h, widget::SCROLL, 4);
    }
    press(&mut h, den.first);
    press_on(&mut h, "Take along");
    let name = view(&h).sheet.title;
    // Whatever tab the ranch was left on.
    click_hit(&mut h, widget::TAB, 3);
    open(&mut h, "combat");
    let beside = match &shell(&h).view().page {
        PageView::Combat(view) => view.you.beside.clone(),
        other => panic!("no fight: {other:?}"),
    };
    assert_eq!(there(beside).name, name);
    click_hit(&mut h, widget::BUTTON, game::pages::combat::BESIDE);
    assert_eq!(view(&h).sheet.title, name);
}

/// A chick has a face of its own, no hen's, until it is grown: in the news and
/// in the away report.
#[test]
fn a_chick_shows_no_hens_face() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH);
    let content = sim(&mut h).content.clone();
    let hatches = content.species.iter().filter(|(_, def)| def.hatches);
    for (species, def) in hatches {
        let world = &mut sim(&mut h).world;
        let now = world.now.0;
        let (&id, animal) = there(world.ranch.animals.iter_mut().next());
        animal.species = species;
        let face = |h: &mut H, grown: u64| {
            there(sim(h).world.ranch.animals.get_mut(&id)).grown = grown;
            let sim = &shell(h).session().sim;
            let text = game::text::Text::over(h.ctx(), &sim.content.text);
            let born = rules::Event::Ranch(rules::ranch::RanchEvent::Born { animal: id });
            there(game::pages::ranch::news(&born, sim, &text)).1
        };
        assert_eq!(face(&mut h, now + 60), format!("animal.{}.young", def.id));
        assert_eq!(face(&mut h, now), format!("animal.{}", def.id));
    }
}

/// Every animal sold can be emptied from the level it is sold at, and the
/// page and the away report say so.
#[test]
fn what_an_animal_gives_can_be_brought_in_from_the_day_it_is_bought() {
    let h = in_the_world();
    let content = there(h.screen::<Shell>()).session().sim.content.clone();
    let ranching = content.tuning.ranch.skill;
    if content.tuning.ranch.rounds.is_none() {
        return;
    }
    let mut kinds = 0;
    for (species, def) in content.species.iter() {
        if !def.sold || def.gives.is_empty() {
            continue;
        }
        kinds += 1;
        let mut sim = Sim::new(content.clone(), 5);
        for (id, _) in content.skills.iter() {
            sim.world.skills[usize::from(id.0)] = Pts::points(10);
        }
        sim.world.skills[usize::from(ranching.0)] = def.level;
        sim.world.coins = rules::units::Coins(10_000_000);
        sim.world.ranch.pens.push(rules::ranch::Pen::default());
        let buy = rules::ranch::RanchCmd::Buy {
            pen: 0,
            species,
            female: true,
        };
        assert!(sim.apply(&Command::Ranch(buy)).is_ok(), "{}", def.id);
        assert!(sim.apply(&Command::Away { seconds: 43_200 }).is_ok());
        assert!(sim.apply(&Command::CatchUp { steps: u32::MAX }).is_ok());
        let ready = rules::ranch::work::waiting(&content, &sim.world);
        assert_eq!(ready.len(), def.gives.len(), "{}", def.id);
        let rounds = Command::Start {
            action: there(content.tuning.ranch.rounds),
            target: None,
            until: Until::Due,
        };
        assert!(sim.apply(&rounds).is_ok(), "{}", def.id);
        assert!(sim.apply(&Command::Advance { steps: 7_200 }).is_ok());
        let left = rules::ranch::work::waiting(&content, &sim.world);
        assert!(left.is_empty(), "{}: {left:?}", def.id);
        assert!(sim.world.bank.stacks.len() >= def.gives.len(), "{}", def.id);
    }
    assert!(kinds >= 5, "{kinds}");
}

/// The hint of the sheet's button that begins with `label`, and whether it is
/// off.
fn hint_of(h: &mut H, label: &str) -> (String, bool) {
    let sheet = view(h).sheet;
    let rows = sheet.rows.iter().flat_map(|r| &r.buttons);
    let mut all = rows.chain(&sheet.buttons);
    let button = there(all.find(|b| b.button.label.starts_with(label)));
    let (x, y) = there(hit_px(h, widget::RANCH, button.hit));
    h.point(x, y);
    h.steps(2);
    (shell(h).view().hint.clone(), !button.button.enabled)
}

/// The next pen and a pen's wider yard say what they take first and then what
/// there is, in their narrow columns too.
#[test]
fn a_pen_says_what_it_needs_and_what_there_is() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH_NEW);
    press(&mut h, item::BUILD);
    for full in [false, true] {
        if full {
            crate::fill_the_bank(sim(&mut h));
            h.steps(2);
        }
        let view = view(&h);
        let next = view.homes.iter().find_map(|home| home.build.as_ref());
        let next = &there(next).0;
        assert_eq!(next[1].takes, "Needs 40");
        assert_eq!(next[1].short, !full);
        crate::both_halves(&h, next);
        assert_eq!(view.sheet.needs.len(), 3);
        crate::both_halves(&h, &view.sheet.needs);
    }
}

#[test]
fn a_button_that_is_off_says_why_and_sounds_so() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH_NEW);
    press(&mut h, item::BUILD);
    // 16 nails are left of 40.
    let because = |why: &str| (why.to_owned(), true);
    assert_eq!(
        hint_of(&mut h, "Widen"),
        because("Iron nails: 24 needed, 16 in bank")
    );
    // A rooster lays nothing.
    assert_eq!(hint_of(&mut h, "Hen"), ("Gives eggs".to_owned(), false));
    let (rooster, _) = hint_of(&mut h, "Rooster");
    assert_eq!(rooster, "Gives nothing itself. You need one to breed");
    let coins = std::mem::take(&mut sim(&mut h).world.coins);
    h.steps(2);
    assert_eq!(hint_of(&mut h, "Hen"), because("Not enough coins"));
    sim(&mut h).world.coins = coins;
    h.steps(2);
    for _ in 0..3 {
        press_on(&mut h, "Hen");
    }
    press_on(&mut h, "Rooster");
    assert_eq!(
        hint_of(&mut h, "Hen"),
        because("There is no place for it there")
    );
    // The hen at the front carries, once she is paired.
    let hen = view(&h).homes[0].first;
    press(&mut h, hen);
    assert_eq!(
        hint_of(&mut h, "Move"),
        because("No other pen has room for it")
    );
    press_on(&mut h, "Pair");
    press_on(&mut h, "Pair");
    assert_eq!(hint_of(&mut h, "Pair"), because("Carrying already"));
    let stays = because("It is locked, carrying young or at work");
    assert_eq!(hint_of(&mut h, "Sell"), stays);
    // A click on it is heard as one on any button that is off.
    let sell = view(&h).sheet.buttons.into_iter();
    let sell = there(sell.last()).hit;
    let on = |item| Hit::new(Rect::new(0, 0, 1, 1), widget::RANCH, item);
    assert!(off::is(shell(&h).view(), on(sell)));
    assert!(off::is(shell(&h).view(), on(item::ROUNDS)));
    assert!(!off::is(shell(&h).view(), on(item::BOOK)));
}

#[test]
fn the_log_keeps_the_name_of_the_beast_that_struck() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH);
    let animals = sim(&mut h).world.ranch.animals.iter();
    let den = animals.filter(|(_, a)| a.home == DEN).map(|(id, _)| *id);
    let den: Vec<_> = den.collect();
    let along = |h: &mut H, animal| {
        let along = Command::Ranch(RanchCmd::Beside { animal });
        let done = sim(h).apply_to(&along, &mut rules::event::Discard);
        assert_eq!(done, Ok(()));
        h.steps(2);
    };
    along(&mut h, Some(den[0]));
    open(&mut h, "combat");
    let struck = |h: &H| match &shell(h).view().page {
        PageView::Combat(view) => {
            let mut blows = view.blows.iter().filter(|b| b.kind == BlowKind::Beast);
            blows.next().map(|b| b.words.clone())
        }
        other => panic!("no fight: {other:?}"),
    };
    // The first creature of the first place.
    click_hit(&mut h, widget::CREATURE, 1);
    let mut words = None;
    for _ in 0..60 {
        h.steps(10);
        words = struck(&h);
        if words.is_some() {
            break;
        }
    }
    let words = there(words);
    // Another goes along now, then none.
    along(&mut h, Some(den[1]));
    assert_eq!(struck(&h), Some(words.clone()));
    along(&mut h, None);
    assert_eq!(struck(&h), Some(words));
}

#[test]
fn every_male_can_be_chosen_as_a_mate_however_many_there_are() {
    use game::shell::scroll::{Bar, Part, item as arrow};
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    // Nine of them, the last the plainest in its numbers.
    let nine = || {
        let mut h = ranch(cheats::RANCH_FULL);
        let ranch = &mut sim(&mut h).world.ranch;
        let all = ranch.animals.iter();
        let mut hens = all.filter(|(_, a)| a.home == 0);
        let father = there(hens.clone().find(|(_, a)| !a.female)).1.clone();
        let mother = *there(hens.find(|(_, a)| a.female && a.carrying.is_none())).0;
        // In two pens, as one holds six.
        ranch
            .animals
            .retain(|id, a| ![0, 7].contains(&a.home) || *id == mother);
        let first = there(ranch.animals.keys().max()).0 + 1;
        for n in 0..9u8 {
            let mut one = father.clone();
            (one.genes, one.coat) = ([90 - 10 * n; 3], n % 4);
            one.home = if n < 5 { 0 } else { 7 };
            ranch.animals.insert(AnimalId(first + u32::from(n)), one);
        }
        h.steps(1);
        let first = view(&h).homes[0].first;
        press(&mut h, first);
        press_on(&mut h, "Pair");
        (h, mother)
    };
    let (mut h, mother) = nine();
    let rows = view(&h).sheet.rows;
    assert_eq!(rows.len(), 9);
    let last = rows[8].buttons[0].hit;
    assert_eq!(hit_px(&h, widget::RANCH, last), None, "further down");
    for _ in 0..9 {
        if hit_px(&h, widget::RANCH, last).is_none() {
            click_hit(&mut h, widget::SCROLL, arrow(Bar::Side, Part::Down));
        }
    }
    press(&mut h, last);
    let pair = there(sim(&mut h).world.ranch.animals[&mother].carrying.clone());
    assert_eq!(pair.genes, [10; 3], "the ninth");
    // The wheel turns the sheet's list where the pointer is over it.
    let (mut h, _) = nine();
    let first = view(&h).sheet.rows[0].buttons[0].hit;
    let (x, y) = there(hit_px(&h, widget::RANCH, first));
    h.point(x, y);
    h.wheel(-1);
    assert_eq!(hit_px(&h, widget::RANCH, first), None);
    crate::fits::check(&mut h, "nine males");
}

/// The button of the sheet, or of its list, that begins with `label`.
fn button(h: &H, label: &str) -> Option<game::pages::ranch::SheetButton> {
    let sheet = view(h).sheet;
    let rows = sheet.rows.into_iter().flat_map(|r| r.buttons);
    let mut all = rows.chain(sheet.buttons);
    all.find(|b| b.button.label.starts_with(label))
}

/// Whether a line of the sheet, or a sentence in it, begins with `words`.
fn says(h: &H, words: &str) -> bool {
    let sheet = view(h).sheet;
    let mut all = sheet.lines.iter().chain([&sheet.sub]);
    all.any(|line| {
        let mut said = line.split_inclusive(". ");
        line.starts_with(words) || said.any(|one| one.starts_with(words))
    })
}

/// A pair is made from the pen, from the female and from the male; the page says
/// what lacks for one, how many young come and when, and whether they have room,
/// before it is made.
#[test]
fn a_pair_is_made_from_the_pen_and_from_either_of_the_two() {
    use game::pages::ranch::Sex;
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    for from in ["pen", "female", "male"] {
        let mut h = ranch(cheats::RANCH_NEW);
        assert!(says(&h, "Then press Pair"), "{:?}", view(&h).sheet);
        press(&mut h, item::BUILD);
        press_on(&mut h, "Hen");
        assert!(says(&h, "You need a rooster to breed"));
        assert!(button(&h, "Pair").is_none());
        press_on(&mut h, "Rooster");
        assert!(says(
            &h,
            "A hen and a rooster can be paired. 2-3 young come in"
        ));
        // Two of four places are free, and three may hatch.
        assert!(says(&h, "There is room for 2 more"));
        assert!(says(&h, "Young are born once there is room"));
        let pen = view(&h).homes[0].clone();
        let sexes: Vec<_> = pen.animals.iter().map(|a| a.sex).collect();
        assert_eq!(sexes, [Some(Sex::Female), Some(Sex::Male)]);
        if from != "pen" {
            press(&mut h, pen.first + u32::from(from == "male"));
            assert_eq!(view(&h).sheet.sex, sexes[usize::from(from == "male")]);
        }
        press_on(&mut h, "Pair");
        assert!(says(&h, "There is room for 2 more"), "said before");
        let other = if from == "male" {
            Sex::Female
        } else {
            Sex::Male
        };
        assert_eq!(view(&h).sheet.rows[0].sex, Some(other));
        let sign = there(hit_px(&h, widget::RANCH, other.item()));
        h.point(sign.0, sign.1);
        h.steps(2);
        let word = if from == "male" { "Female" } else { "Male" };
        assert!(shell(&h).view().hint.starts_with(word));
        press_on(&mut h, "Pair");
        assert!(view(&h).homes[0].animals[0].carrying, "from the {from}");
        // The male's sheet, too, says what came of it.
        press(&mut h, pen.hit);
        assert!(says(&h, "2 young are on the way") || says(&h, "3 young are on the way"));
        let off = there(button(&h, "Pair"));
        assert_eq!(
            (off.button.enabled, off.hint.as_str()),
            (false, "Carrying already")
        );
    }
}

/// An empty pen says how an animal comes to it from another, and the page how
/// room is made in one that is wide already.
#[test]
fn a_pen_says_how_animals_come_to_it_and_how_room_is_made() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = ranch(cheats::RANCH_NEW);
    press(&mut h, item::BUILD);
    let move_here = "To move an animal here";
    assert!(!says(&h, move_here), "there is none to move");
    let mut h = ranch(cheats::RANCH);
    let empty = view(&h).homes.into_iter().find(|p| p.title == "Empty pen");
    let empty = there(empty).hit;
    while hit_px(&h, widget::RANCH, empty).is_none() {
        click_hit(&mut h, widget::SCROLL, 4);
    }
    press(&mut h, empty);
    assert!(says(&h, move_here));
    let mut h = ranch(cheats::RANCH_FULL);
    let pen = view(&h).homes[0].hit;
    let mut hits = h.game().buffer().hits().iter();
    let own = hits.find(|hit| (hit.widget, hit.item) == (widget::RANCH, pen));
    let words = there(own).rect;
    // On its words: its animals cover the rest.
    h.click(words.x + 20, words.y + 20);
    assert!(says(&h, "There is no room for more"));
    assert!(says(&h, "Young are born once there is room"));
    assert!(says(&h, "Sell or move one"));
    // A rooster gives nothing that could be of any quality.
    let quality = |h: &H| {
        view(h)
            .sheet
            .facts
            .iter()
            .any(|f| f.label == "Best quality")
    };
    let first = view(&h).homes[0].first;
    press(&mut h, first);
    assert!(quality(&h));
    press(&mut h, first + 1);
    assert_eq!(view(&h).sheet.sex, Some(game::pages::ranch::Sex::Male));
    assert!(!quality(&h));
}

/// The guide leads to a pen, to a hen and a rooster, and to a pair of them, and
/// goes on to something else once one has bred.
#[test]
fn the_guide_leads_to_a_first_pair() {
    use game::shell::guide;
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let pens = guide::CHAINS.iter().position(|c| c[0].id == "pen");
    let pens = pens.unwrap_or_else(|| panic!("no such chain"));
    let mut h = ranch(cheats::RANCH_NEW);
    let ui = there(h.screen_mut::<Shell>()).ui_mut();
    ui.guide.kept.chain = pens;
    // Else it told of that after this chain.
    ui.guide.kept.book = guide::Told::Opened;
    let asks = |h: &mut H, id: &str| {
        h.steps(guide::DONE_TICKS + 5);
        let goal = shell(h).view().guide.as_ref().map(|g| g.id.clone());
        assert_eq!(goal.as_deref(), Some(id));
        click_hit(h, widget::GUIDE, guide::item::GO);
        assert_eq!(shell(h).view().header.page, "ranch");
    };
    asks(&mut h, "pen");
    press(&mut h, item::BUILD);
    asks(&mut h, "couple");
    press_on(&mut h, "Hen");
    press_on(&mut h, "Rooster");
    asks(&mut h, "pair");
    let pen = view(&h).homes[0].hit;
    press(&mut h, pen);
    press_on(&mut h, "Pair");
    press_on(&mut h, "Pair");
    h.steps(guide::DONE_TICKS + 5);
    let next = shell(&h).view().guide.as_ref().map(|g| g.id.clone());
    assert_eq!(next.as_deref(), Some("crates"), "nothing more of the ranch");
}

/// Every name an animal of either sex can have is written, each once, and there
/// are enough for a ranch full of one sex.
#[test]
fn there_are_names_for_every_female_and_every_male() {
    let h = in_the_world();
    let content = there(h.screen::<Shell>()).session().sim.content.clone();
    let t = &content.tuning.ranch;
    if t.pens.is_empty() {
        return;
    }
    let most = t.pens.len() * usize::from(t.places.1) + usize::from(t.den.0) + t.den.1.len();
    let mut all = std::collections::BTreeSet::new();
    for place in 0..t.names {
        let name = content.text.get(&format!("animal_name.{place}"));
        assert!(all.insert(there(name)), "{place} twice");
    }
    assert_eq!(content.text.get(&format!("animal_name.{}", t.names)), None);
    for female in [true, false] {
        assert!(t.names_for(female).count() >= most, "{female}");
    }
}

/// The file of the animals' pictures: their sheet, and each one's place on it.
#[derive(serde::Deserialize)]
struct Sheet {
    sheet: String,
    pictures: std::collections::BTreeMap<String, (u32, u32, u32, u32)>,
}

/// The male of every kind is told from the female at a glance, in every coat: a
/// good part of the two pictures differs, and of their outlines.
#[test]
fn a_male_looks_unlike_a_female_in_every_coat() {
    let content = {
        let h = in_the_world();
        there(h.screen::<Shell>()).session().sim.content.clone()
    };
    let bundle = game::game().bundle();
    let Some(places) = bundle.bytes(game::skin::art::RANCH_FILE) else {
        return;
    };
    let sheet: Sheet = ron::de::from_bytes(&places).unwrap_or_else(|e| panic!("{e}"));
    let png = there(bundle.bytes(&sheet.sheet));
    let png: Image = Formats::standard()
        .decode(&AssetPath::new(&sheet.sheet), &png, &DecodeCx::new())
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut close = Vec::new();
    for (_, def) in content.species.iter().filter(|(_, d)| d.beast.is_none()) {
        for coat in 0..4 {
            let of = |form: &str| {
                let name = format!("{}.{coat}{form}", def.id);
                let &(x, y, w, h) = there(sheet.pictures.get(&name));
                let at = move |n: u32| (x + n % w, y + n / w);
                (0..w * h)
                    .map(at)
                    .map(|(x, y)| there(png.pixel(x, y)))
                    .collect::<Vec<_>>()
            };
            let (a, b) = (of(""), of(".male"));
            let both = a.iter().zip(&b);
            let drawn = both.clone().filter(|(a, b)| a[3] > 0 || b[3] > 0).count();
            let other = both.clone().filter(|(a, b)| a != b).count();
            let outline = both.filter(|(a, b)| (a[3] > 0) != (b[3] > 0)).count();
            let share = |n: usize| n * 100 / drawn.max(1);
            if share(other) < 26 || share(outline) < 8 {
                close.push((def.id.clone(), coat, share(other), share(outline)));
            }
        }
    }
    assert!(close.is_empty(), "{close:?}");
}

/// The line that says what goes on after the rounds takes no product's place, before
/// the rounds and in them.
#[test]
fn what_goes_on_after_the_rounds_leaves_every_product_its_place() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = in_the_world();
    let session = there(h.screen_mut::<Shell>()).session_mut();
    cheats::run(session, cheats::RANCH_FULL);
    h.steps(2);
    let birch = there(sim(&mut h).content.actions.find("fell_birch")).0;
    let start = Command::Start {
        action: birch,
        target: None,
        until: Until::Forever,
    };
    assert_eq!(
        sim(&mut h).apply_to(&start, &mut rules::event::Discard),
        Ok(())
    );
    open(&mut h, "ranch");
    h.steps(2);
    for running in [false, true] {
        if running {
            press(&mut h, item::ROUNDS);
            h.steps(2);
        }
        let view = view(&h);
        assert_eq!(view.progress.is_some(), running);
        assert!(view.ready.len() >= 4, "{:?}", view.ready);
        let then = there(view.then.clone());
        let texts = h.game().buffer().texts();
        assert!(texts.iter().any(|run| *run.text == *then), "{then}");
        let line = there(texts.iter().find(|run| *run.text == *view.ready_text));
        for thing in &view.ready {
            let mut beside = texts.iter().filter(|run| run.rect.y == line.rect.y);
            let drawn = beside.any(|run| *run.text == *thing.count);
            assert!(drawn, "{thing:?}, rounds {running}");
        }
    }
}
