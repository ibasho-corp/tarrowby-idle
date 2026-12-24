//! The ranch by the mouse (ticket 0355): a pen built and stocked, a pair, the
//! rounds and back to the work before them, a sale in two presses, and a beast
//! taken along to a fight.

use game::pages::combat::BlowKind;
use game::pages::ranch::{PensView, item};
use game::shell::{Shell, cheats, off};
use game::skin::widget;
use game::view::PageView;
use game::view::sidebar::RowKind;
use rules::ranch::{DEN, RanchCmd};
use rules::state::Until;
use rules::units::Pts;
use rules::{Command, Sim};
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
fn an_animal_is_sold_in_two_presses_and_a_kept_one_not() {
    let mut h = ranch(cheats::RANCH);
    let last = |h: &H| {
        let pen = view(h).homes[0].clone();
        pen.first + u32::try_from(pen.animals.len()).unwrap() - 1
    };
    let before = view(&h).homes[0].animals.len();
    let hen = last(&h);
    press(&mut h, hen);
    press_on(&mut h, "Keep");
    let sell = |h: &H| {
        let buttons = view(h).sheet.buttons;
        there(
            buttons
                .into_iter()
                .find(|b| b.button.label.starts_with("Sell")),
        )
    };
    assert!(!sell(&h).button.enabled);
    press_on(&mut h, "Stop keeping");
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

#[test]
fn a_button_that_is_off_says_why_and_sounds_so() {
    let mut h = ranch(cheats::RANCH_NEW);
    press(&mut h, item::BUILD);
    // 16 nails are left of 40.
    let because = |why: &str| (why.to_owned(), true);
    assert_eq!(hint_of(&mut h, "Widen"), because("Nails 16 of 24"));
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
    let stays = because("It is kept, carrying young or at work");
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
