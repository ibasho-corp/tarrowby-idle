//! The wood's pages by the pointer (tickets 0325 to 0329): the grove is
//! planted and seen to, a shed is built piece by piece, furniture says what it
//! gives at home, a bow is made and shot, and a fight opens with arrows. Every
//! step is a click; every check reads the view or the world. On the public
//! files alone, which have none of it, there is nothing to test.

use game::pages::almanac::Entry;
use game::pages::cards::BOW;
use game::pages::grove::{GroveView, item};
use game::pages::workbench::RecipeDetail;
use game::shell::Shell;
use game::skin::laid::{self, What};
use game::skin::widget;
use game::view::PageView;
use game::view::sidebar::RowKind;
use rules::state::Activity;
use rules::units::{Pts, Ql};
use rules::{Sim, combat::volley, grove};
use shuyi::prelude::test::Harness;

use crate::{click_hit, hit_px, in_the_world};

type H = Harness<game::Data>;

fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

fn sim(h: &mut H) -> &mut Sim {
    let shell = h.screen_mut::<Shell>().unwrap_or_else(|| panic!("shell"));
    &mut shell.session_mut().sim
}

/// A world with every skill at `level` and room in the bank; none without the
/// wood's content.
fn world(level: u32) -> Option<H> {
    let mut h = in_the_world();
    let world = sim(&mut h);
    world.content.actions.find("tend_grove")?;
    world.world.skills.fill(Pts::points(level));
    world.world.bank.slots = 300;
    h.steps(2);
    Some(h)
}

fn give(h: &mut H, id: &str, count: u32) {
    let sim = sim(h);
    let content = sim.content.clone();
    let (item, _) = content.items.find(id).unwrap_or_else(|| panic!("no {id}"));
    sim.world.grant(&content, item, count, Ql(40 * Ql::SCALE));
}

fn held(h: &mut H, id: &str) -> u64 {
    let sim = sim(h);
    let (item, _) = sim.content.items.find(id).unwrap_or_else(|| panic!("{id}"));
    let bank = &sim.world.bank;
    let single = bank.instances.values().filter(|i| i.item == item).count();
    bank.stacks_of(item).map(|(_, s)| s.count).sum::<u64>() + single as u64
}

/// Opens `page`.
fn go(h: &mut H, page: &str) {
    // A page opened by a level given just now has its row on the next frame.
    h.steps(1);
    let rows = &shell(h).view().sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.id == page && r.kind != RowKind::Group);
    let row = row.unwrap_or_else(|| panic!("no page {page}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
    assert_eq!(shell(h).view().header.page, page);
}

/// Opens `page` and its tab `tab`.
fn open(h: &mut H, page: &str, tab: &str) {
    go(h, page);
    let view = shell(h).view();
    let tabs = view.page.tabs();
    let at = tabs.iter().position(|t| t.id == tab);
    let at = at.unwrap_or_else(|| panic!("no tab {tab}: {tabs:?}"));
    click_hit(h, widget::TAB, u32::try_from(at).unwrap_or(u32::MAX));
}

fn trees(h: &H) -> GroveView {
    match &shell(h).view().page {
        PageView::Grove(view) => (**view).clone(),
        other => panic!("no grove: {other:?}"),
    }
}

/// Picks recipe `action` of the workbench shown, scrolling its list to it.
fn pick(h: &mut H, action: &str) -> RecipeDetail {
    use game::shell::scroll::{Bar, Part, item as arrow};
    // A long list's view has the rows on screen, from its `first`.
    let find = |h: &H| match &shell(h).view().page {
        PageView::Workbench(view) => {
            let at = view.recipes.iter().position(|r| r.action == action)?;
            u32::try_from(at).ok().map(|at| u32::from(view.first) + at)
        }
        other => panic!("no workbench: {other:?}"),
    };
    let seen = |h: &H| find(h).filter(|&row| hit_px(h, widget::RECIPE, row).is_some());
    for part in [Part::Up, Part::Down] {
        for _ in 0..60 {
            let at = arrow(Bar::Page, part);
            if seen(h).is_some() || hit_px(h, widget::SCROLL, at).is_none() {
                break;
            }
            click_hit(h, widget::SCROLL, at);
        }
    }
    let row = seen(h).unwrap_or_else(|| panic!("no recipe {action}"));
    click_hit(h, widget::RECIPE, row);
    let picked = detail(h);
    assert_eq!(picked.action, action);
    picked
}

fn detail(h: &H) -> RecipeDetail {
    match &shell(h).view().page {
        PageView::Workbench(view) => {
            (**view.detail.as_ref().unwrap_or_else(|| panic!("none"))).clone()
        }
        other => panic!("no workbench: {other:?}"),
    }
}

#[test]
fn a_grove_is_planted_and_seen_to_by_clicks() {
    let Some(mut h) = world(20) else { return };
    open(&mut h, "woodcutting", "grove");
    let fresh = trees(&h);
    assert_eq!(fresh.places.iter().filter(|p| !p.locked).count(), 6);
    assert!(!fresh.button.enabled, "nothing to do");
    // The banner tells the skill the tab trains.
    let skill = shell(&h).view().header.skill.clone();
    assert_eq!(skill.map(|s| s.id).as_deref(), Some("forestry"));
    give(&mut h, "cutting_birch", 3);
    // Some work, which the round goes back to.
    open(&mut h, "woodcutting", "fell");
    click_hit(&mut h, widget::CARD, 0);
    open(&mut h, "woodcutting", "grove");
    click_hit(&mut h, widget::GROVE, 0);
    let woods = trees(&h).woods.unwrap_or_else(|| panic!("the list"));
    assert_eq!(woods.rows.len(), 13, "twelve woods, and nothing");
    assert!(woods.rows[0].enabled && !woods.rows[11].enabled);
    // One not open yet does nothing; the first is planted here.
    click_hit(&mut h, widget::GROVE, item::WOOD + 11);
    assert!(trees(&h).woods.is_some());
    click_hit(&mut h, widget::GROVE, item::WOOD);
    let view = trees(&h);
    assert!(view.woods.is_none() && view.places[0].due);
    assert!(view.button.enabled && view.button.lit);
    // Its trees are felled old, or grown again.
    click_hit(&mut h, widget::GROVE, item::OLD);
    assert!(trees(&h).places[0].old);
    click_hit(&mut h, widget::GROVE, item::OLD);
    assert!(!trees(&h).places[0].old, "ancient is passed by at 20");
    // That has a padlock, and its words stand whole.
    let waits = trees(&h).places[0].ancient.clone();
    let waits = waits.unwrap_or_else(|| panic!("no padlock"));
    laid::watch();
    h.steps(1);
    let whole = What::Words(waits.text);
    assert!(laid::taken().iter().any(|one| one.what == whole));
    click_hit(&mut h, widget::GROVE, item::ROUND);
    assert!(trees(&h).running);
    for _ in 0..300 {
        if !trees(&h).running {
            break;
        }
        h.wait(1.0);
    }
    let view = trees(&h);
    assert_eq!(view.places[0].care, Some(1), "planted, and tended once");
    assert!(view.places[0].picture.is_some());
    assert_eq!(held(&mut h, "cutting_birch"), 2);
    let active = shell(&h).view().header.active.clone();
    let doing = active.and_then(|a| a.action);
    assert_eq!(doing.as_deref(), Some("fell_birch"), "back at work");
    // A click beside the list closes it.
    click_hit(&mut h, widget::GROVE, 1);
    click_hit(&mut h, widget::GROVE, item::CLOSE);
    assert!(trees(&h).woods.is_none());
}

#[test]
fn the_heartwood_of_an_ancient_tree_leads_to_its_page() {
    let Some(mut h) = world(99) else { return };
    let world = sim(&mut h);
    let (wood, _) = world.content.actions.find("grow_stillwood").unwrap();
    world.world.grove.places = vec![grove::Place {
        wood: Some(wood),
        fell: grove::Fell::Ancient,
        tree: Some(grove::Tree {
            wood,
            planted: rules::Steps(0),
            tended: 4,
        }),
    }];
    open(&mut h, "woodcutting", "grove");
    let hearts = trees(&h).places[0].hearts.clone();
    assert_eq!(hearts.len(), 2, "{hearts:?}");
    // The widest it gets stands whole, in one line.
    laid::watch();
    h.steps(1);
    let whole = What::Words("Clear heartwood 50%".to_owned());
    assert!(laid::taken().iter().any(|one| one.what == whole));
    let hits = h.game().buffer().hits();
    let of = |heart: &game::pages::grove::HeartLine| {
        let links = hits.iter().filter(|hit| hit.widget == widget::ALMANAC);
        let mut pages = links.map(|hit| (Entry::from_hit(hit.item), hit.item));
        pages.find(|(page, _)| page.is_some() && *page == heart.book)
    };
    let (_, link) = of(&hearts[1]).unwrap_or_else(|| panic!("no link: {hearts:?}"));
    assert!(of(&hearts[0]).is_some());
    click_hit(&mut h, widget::ALMANAC, link);
    assert!(
        matches!(shell(&h).view().page, PageView::Almanac(_)),
        "its page opens"
    );
}

#[test]
fn a_click_leaves_a_tree_to_become_ancient() {
    let Some(mut h) = world(92) else { return };
    give(&mut h, "cutting_birch", 3);
    open(&mut h, "woodcutting", "grove");
    click_hit(&mut h, widget::GROVE, 0);
    click_hit(&mut h, widget::GROVE, item::WOOD);
    let said = |h: &H| {
        let here = trees(h).places[0].clone();
        assert_eq!(here.ancient, None, "no padlock");
        here.fell.unwrap_or_default()
    };
    let mut all = vec![said(&h)];
    for _ in 0..3 {
        click_hit(&mut h, widget::GROVE, item::OLD);
        all.push(said(&h));
    }
    let turns = [
        "Chop if grown",
        "Chop if old",
        "Chop if ancient",
        "Chop if grown",
    ];
    assert_eq!(all, turns);
}

#[test]
fn a_tree_ready_to_fell_marks_its_page() {
    let Some(mut h) = world(20) else { return };
    let marked = |h: &H| {
        let rows = &shell(h).view().sidebar.rows;
        rows.iter()
            .find(|r| r.id == "woodcutting")
            .is_some_and(|r| r.ready)
    };
    assert!(!marked(&h));
    let world = sim(&mut h);
    let (wood, _) = world.content.actions.find("grow_birch").unwrap();
    world.world.grove.places = vec![grove::Place {
        wood: Some(wood),
        fell: grove::Fell::Grown,
        tree: Some(grove::Tree {
            wood,
            planted: rules::Steps(0),
            tended: 3,
        }),
    }];
    world.world.now = rules::Steps::secs(4 * 3_600);
    h.steps(2);
    assert!(marked(&h));
}

#[test]
fn a_shed_is_built_piece_by_piece_and_gives_its_room() {
    let Some(mut h) = world(50) else { return };
    for (id, n) in [
        ("log_birch", 60),
        ("plank_birch", 300),
        ("nails", 300),
        ("peg", 300),
    ] {
        give(&mut h, id, n);
    }
    open(&mut h, "carpentry", "carpentry");
    let sheet = pick(&mut h, "build_shed");
    let project = sheet.project.unwrap_or_else(|| panic!("a project"));
    assert_eq!(project.parts.len(), 3);
    assert!(!project.built && project.parts[0].now);
    assert!(sheet.button.enabled, "{:?}", sheet.locked);
    let rooms = |h: &mut H| {
        let sim = sim(h);
        sim.world.bank.room(&sim.content)
    };
    let before = rooms(&mut h);
    click_hit(&mut h, widget::BUTTON, 0);
    h.wait(30.0);
    let set = detail(&h).project.map(|p| p.parts[0].done.0);
    assert!(set > Some(0), "{set:?}");
    // The rest of the forty pieces, a quarter of an hour of them.
    let built = |h: &mut H| {
        let sim = sim(h);
        let (shed, _) = sim.content.projects.find("shed").unwrap();
        sim.world.projects.built.contains_key(&shed)
    };
    for _ in 0..60 {
        if !built(&mut h) {
            let steps = 30 * 60;
            let on = rules::Command::Advance { steps };
            let done = sim(&mut h).apply_to(&on, &mut rules::event::Discard);
            assert_eq!(done, Ok(()));
        }
    }
    assert!(built(&mut h), "forty pieces");
    h.steps(2);
    // It is built once: its recipe is gone.
    assert_ne!(detail(&h).action, "build_shed");
    assert_eq!(rooms(&mut h), before + 16);
}

#[test]
fn furniture_says_what_it_gives_at_home_beside_what_there_is() {
    let Some(mut h) = world(50) else { return };
    open(&mut h, "carpentry", "joinery");
    let line = pick(&mut h, "make_chair").food.unwrap_or_default();
    assert!(line.starts_with("At home: "), "{line}");
    assert!(!line.contains("best"), "{line}");
    give(&mut h, "stool", 1);
    h.steps(2);
    let line = detail(&h).food.unwrap_or_default();
    assert!(line.contains("Your best gives: "), "{line}");
    // The Upgrade tab says which of two counts.
    let stools = |h: &H| match &shell(h).view().page {
        PageView::Upgrade(view) => view
            .things
            .iter()
            .filter(|t| t.name == "Stool")
            .map(|t| t.note.clone())
            .collect::<Vec<_>>(),
        other => panic!("no Upgrade tab: {other:?}"),
    };
    give(&mut h, "stool", 1);
    open(&mut h, "carpentry", "improve");
    // Two just alike are one row, and one of them is in use.
    assert_eq!(stools(&h), ["In use"]);
    // One of its own is a row of its own.
    let (item, _) = sim(&mut h).content.items.find("stool").unwrap();
    let (id, _) = sim(&mut h).world.bank.instances.of(item).next().unwrap();
    let own = sim(&mut h).world.own(id);
    sim(&mut h)
        .world
        .bank
        .instances
        .get_mut(&own)
        .unwrap()
        .locked = true;
    h.steps(2);
    let mut all = stools(&h);
    all.sort();
    assert_eq!(all, ["In use", "Spare"]);
}

#[test]
fn the_bow_a_fight_opens_with_is_in_use_and_not_sold_unasked() {
    let Some(mut h) = world(50) else { return };
    // The simple one is the better made, so it hunts; the ash one hits harder.
    let grant = |h: &mut H, id: &str, ql: u32| {
        let sim = sim(h);
        let content = sim.content.clone();
        let (item, _) = content.items.find(id).unwrap_or_else(|| panic!("no {id}"));
        sim.world.grant(&content, item, 1, Ql(ql * Ql::SCALE));
    };
    grant(&mut h, "birch_bow", 45);
    grant(&mut h, "ash_bow", 40);
    grant(&mut h, "hedge_bow", 20);
    let notes = |h: &H| match &shell(h).view().page {
        PageView::Upgrade(view) => {
            let all = view.things.iter();
            all.map(|t| (t.name.clone(), t.note.clone()))
                .collect::<Vec<_>>()
        }
        other => panic!("no Upgrade tab: {other:?}"),
    };
    let row = |name: &str, note: &str| (name.to_owned(), note.to_owned());
    open(&mut h, "bowcraft", "improve");
    // With no arrow no fight opens with one.
    let (birch, ash) = (row("Birch bow", "In use"), row("Ash bow", "Spare"));
    assert_eq!(notes(&h), [birch.clone(), ash, row("Hedge bow", "Spare")]);
    give(&mut h, "plain_arrow", 20);
    h.steps(2);
    let ash = row("Ash bow", "In use");
    assert_eq!(notes(&h), [ash, birch, row("Hedge bow", "Spare")]);
    go(&mut h, "bank");
    let PageView::Bank(bank) = &shell(&h).view().page else {
        panic!("no bank")
    };
    let asks = |id: &str| {
        let slot = bank.slots.iter().find(|s| s.item == id);
        slot.is_some_and(|s| s.ask.is_some())
    };
    assert!(asks("birch_bow") && asks("ash_bow") && !asks("hedge_bow"));
    // Fights without a bow: the ash one is a spare.
    sim(&mut h).world.settings.no_bow = true;
    open(&mut h, "bowcraft", "improve");
    let spare = notes(&h).into_iter().find(|(name, _)| name == "Ash bow");
    assert_eq!(spare, Some(row("Ash bow", "Spare")));
}

#[test]
fn a_bow_is_made_shot_at_a_butt_and_opens_a_fight() {
    let Some(mut h) = world(30) else { return };
    for (id, n) in [("log_birch", 40), ("nettles", 60), ("hazel_rod", 80)] {
        give(&mut h, id, n);
    }
    for (tab, action, item, count) in [
        ("bows", "twist_string_nettles", "bowstring", 4),
        ("bows", "make_birch_bow", "birch_bow", 1),
        ("arrows", "split_arrow_shafts", "arrow_shaft", 60),
        ("arrows", "make_plain_arrow", "plain_arrow", 60),
    ] {
        open(&mut h, "bowcraft", tab);
        let sheet = pick(&mut h, action);
        assert!(sheet.button.enabled, "{action}: {:?}", sheet.locked);
        click_hit(&mut h, widget::BUTTON, 0);
        for _ in 0..120 {
            h.wait(5.0);
            if held(&mut h, item) >= count {
                break;
            }
        }
        assert!(held(&mut h, item) >= count, "{item}");
    }
    open(&mut h, "archery", "targets");
    click_hit(&mut h, widget::CARD, 0);
    h.wait(30.0);
    let active = shell(&h).view().header.active.clone();
    let doing = active.and_then(|a| a.action);
    assert_eq!(doing.as_deref(), Some("shoot_butt"));
    open(&mut h, "archery", "hunt");
    click_hit(&mut h, widget::CARD, 0);
    h.wait(30.0);
    h.wait(30.0);
    assert!(held(&mut h, "feather") > 0);
    // The switch: off, then on again.
    click_hit(&mut h, widget::BUTTON, BOW);
    assert!(sim(&mut h).world.settings.no_bow);
    click_hit(&mut h, widget::BUTTON, BOW);
    assert!(!sim(&mut h).world.settings.no_bow);
    go(&mut h, "combat");
    click_hit(&mut h, widget::PLACE, 0);
    click_hit(&mut h, widget::CREATURE, game::pages::combat::target(0, 1));
    let world = &sim(&mut h).world;
    let on_the_way = matches!(&world.activity, Activity::Fighting(f) if f.volley.is_some());
    assert!(on_the_way, "the foe is met with arrows");
    let before = {
        let sim = sim(&mut h);
        volley::arrows(&sim.content, &sim.world)
    };
    h.wait(5.5);
    let PageView::Combat(fight) = &shell(&h).view().page else {
        panic!("not the fight")
    };
    let told = fight
        .blows
        .iter()
        .filter(|b| b.words.contains("arrow") || b.words.contains("shot"));
    assert_eq!(told.count(), 2, "{:?}", fight.blows);
    let sim = sim(&mut h);
    assert!(volley::arrows(&sim.content, &sim.world) <= before);
}
