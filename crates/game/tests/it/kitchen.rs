//! The Discover tab by the mouse (ticket 0413), on the rules' small kitchen:
//! what each line and button says, the hints followed to a dish, and the dish
//! learned. Its dishes' names stay out of the view until they are.

use game::pages::kitchen::{KitchenView, Outcome, item};
use game::pages::workbench::{self, WorkbenchView};
use game::session::Session;
use game::shell::Shell;
use game::shell::intent::PageRef;
use game::shell::news::News;
use game::skin::widget;
use game::view::PageView;
use rules::content::fixtures::with_kitchen;
use rules::state::{StackKey, Until};
use rules::{Command, Ql};

use crate::{H, click_hit, hit_px, in_the_world};

const GOODS: [&str; 6] = ["trout", "salmon", "onion", "carrot", "sage", "dill"];

fn shell(h: &mut H) -> &mut Shell {
    h.screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
}

/// Puts `count` of `name` in the bank.
fn give(h: &mut H, name: &str, count: u32) {
    let sim = &mut shell(h).session_mut().sim;
    let content = sim.content.clone();
    let found = content.items.find(name);
    let (item, _) = found.unwrap_or_else(|| panic!("no {name}"));
    sim.world.grant(&content, item, count, Ql(30 * Ql::SCALE));
}

/// The small kitchen's page on its Discover tab, with a pan and a pot and
/// `count` of each of `goods`.
fn on_discover(goods: &[&str], count: u32) -> H {
    let mut h = in_the_world();
    *shell(&mut h).session_mut() = Session::new_game(with_kitchen(), 4);
    for tool in ["pan", "pot"] {
        give(&mut h, tool, 1);
    }
    for good in goods {
        give(&mut h, good, count);
    }
    let news = News::read("", &shell(&mut h).session().sim);
    let ui = shell(&mut h).ui_mut();
    // This world's pages are no news.
    ui.news = news;
    ui.page = PageRef::Page("hearth".to_owned());
    h.steps(1);
    let tabs = bench(&mut h).tabs;
    assert_eq!((tabs.len(), tabs[1].id.as_str()), (2, "discover"));
    click_hit(&mut h, widget::TAB, 1);
    h
}

fn bench(h: &mut H) -> WorkbenchView {
    match &shell(h).view().page {
        PageView::Workbench(view) => view.clone(),
        other => panic!("no workbench: {other:?}"),
    }
}

fn kitchen(h: &mut H) -> KitchenView {
    match &shell(h).view().page {
        PageView::Kitchen(view) => (**view).clone(),
        other => panic!("not Discover: {other:?}"),
    }
}

/// Clicks the tray of `name`.
fn tray(h: &mut H, name: &str) {
    let trays = kitchen(h).trays;
    let at = (0..).zip(&trays).find(|(_, t)| t.name == name);
    let (at, _) = at.unwrap_or_else(|| panic!("no {name}"));
    click_hit(h, widget::SLOT, at);
}

/// Picks what is named `name` to cook in.
fn vessel(h: &mut H, name: &str) {
    let vessels = kitchen(h).vessels;
    let at = (0..).zip(&vessels).find(|(_, v)| v.button.label == name);
    let (at, _) = at.unwrap_or_else(|| panic!("no {name}"));
    click_hit(h, widget::BUTTON, item::VESSEL + at);
}

fn button(h: &mut H, item: u32) {
    click_hit(h, widget::BUTTON, item);
}

/// What is in the slots.
fn slots(h: &mut H) -> Vec<String> {
    kitchen(h).slots.into_iter().map(|s| s.name).collect()
}

/// Whether the player knows the dish `name`.
fn knows(h: &mut H, name: &str) -> bool {
    let sim = &shell(h).session().sim;
    let found = sim.content.actions.find(name);
    let (id, _) = found.unwrap_or_else(|| panic!("no {name}"));
    rules::kitchen::knows(&sim.content, &sim.world, id)
}

#[test]
fn clicks_alone_follow_the_hints_to_a_dish_and_its_recipe() {
    let mut h = on_discover(&GOODS, 10);
    let empty = kitchen(&mut h);
    assert_eq!(
        (empty.outcome, empty.main.enabled),
        (Outcome::Nothing, false)
    );
    assert_eq!(empty.trays.len(), GOODS.len());
    assert!(empty.other.is_none() && empty.trays.iter().all(|t| !t.dead));
    vessel(&mut h, "Pot");
    tray(&mut h, "Onion");
    let mut clicks = 0;
    while kitchen(&mut h).outcome == Outcome::Part {
        let view = kitchen(&mut h);
        assert!(view.says.starts_with("Try adding "), "{}", view.says);
        assert!(view.trays.iter().any(|t| t.hinted));
        // What goes with it stands before what doesn't.
        assert!(view.trays[0].used && view.trays.is_sorted_by_key(|t| t.dead));
        // A click on what the next slot shows puts it in.
        button(
            &mut h,
            item::SLOT + u32::try_from(view.slots.len()).unwrap(),
        );
        assert_eq!(kitchen(&mut h).slots.len(), view.slots.len() + 1);
        clicks += 1;
        assert!(clicks < 6);
    }
    let new = kitchen(&mut h);
    assert_eq!(new.outcome, Outcome::New);
    assert!(
        new.main.enabled && new.cost.starts_with("Uses 1 × "),
        "{}",
        new.cost
    );
    // No dish not found yet is named, and none has its icon shown.
    let told = |view: &KitchenView| {
        let text = format!("{view:?}");
        ["Onion soup", "Onion tea", "Root soup"].map(|n| text.contains(n))
    };
    assert_eq!((told(&new), &new.dish), ([false; 3], &None));
    button(&mut h, item::MAIN);
    let cooking = kitchen(&mut h);
    assert_eq!(
        (cooking.outcome, told(&cooking)),
        (Outcome::Cooking, [false; 3])
    );
    assert!(cooking.progress.is_some());
    let strip = shell(&mut h).view().header.active.clone().unwrap();
    assert_eq!(strip.name, "A new dish");
    for _ in 0..60 {
        if kitchen(&mut h).outcome == Outcome::Cooking {
            h.steps(10);
        }
    }
    let learned = kitchen(&mut h);
    assert_eq!(learned.outcome, Outcome::Learned, "{learned:?}");
    assert!(learned.says.starts_with("New recipe: ") && learned.dish.is_some());
    let toasts = &shell(&mut h).view().toasts;
    assert!(toasts.iter().any(|t| t.text == learned.says), "{toasts:?}");
    assert!(shell(&mut h).view().header.stopped.is_none());
    // And there it is, on its tab.
    let show = if learned.main.label == "Show recipe" {
        item::MAIN
    } else {
        item::OTHER
    };
    button(&mut h, show);
    let picked = bench(&mut h).detail.unwrap().name;
    assert_eq!(learned.says, format!("New recipe: {picked}"));
    assert_eq!(bench(&mut h).to_find.as_deref(), Some("6 to find"));
    button(&mut h, workbench::item::TO_FIND);
    assert_eq!(kitchen(&mut h).found, "2 of 8 recipes found");
}

#[test]
fn slots_fill_empty_and_let_go_of_what_ran_out() {
    let mut h = on_discover(&GOODS, 3);
    for name in ["Trout", "Sage", "Dill"] {
        tray(&mut h, name);
    }
    assert_eq!(slots(&mut h), ["Trout", "Sage", "Dill"]);
    let view = kitchen(&mut h);
    assert_eq!(view.says, "These ingredients don't make a new dish");
    assert!(view.ghost.is_none() && !view.main.enabled);
    // Clicked again, or in its slot, it comes out.
    tray(&mut h, "Sage");
    button(&mut h, item::SLOT);
    assert_eq!(slots(&mut h), ["Dill"]);
    for name in ["Trout", "Sage", "Onion", "Carrot", "Salmon"] {
        tray(&mut h, name);
    }
    assert_eq!(slots(&mut h).len(), 6);
    // Another pan keeps them; what there is no more of goes.
    vessel(&mut h, "Pot");
    assert_eq!(slots(&mut h).len(), 6);
    let sim = &mut shell(&mut h).session_mut().sim;
    let (dill, _) = sim.content.items.find("dill").unwrap();
    sim.world.bank.take(StackKey::common(dill), 3);
    h.steps(1);
    assert_eq!(slots(&mut h).len(), 5);
    button(&mut h, item::OTHER);
    assert_eq!(slots(&mut h).len(), 0);
}

#[test]
fn each_outcome_says_what_to_do_about_it() {
    let mut h = on_discover(&["trout", "sage"], 1);
    // Known, with the way to another.
    vessel(&mut h, "Pan");
    tray(&mut h, "Trout");
    let known = kitchen(&mut h);
    assert_eq!(
        (known.outcome, known.main.label.as_str()),
        (Outcome::Known, "Show recipe")
    );
    assert_eq!(known.says, "You already know this dish: Fried fish");
    assert_eq!(known.more, "Try adding any herb for another dish.");
    // Nothing in this one, something in another.
    vessel(&mut h, "No fire");
    button(&mut h, item::SLOT);
    tray(&mut h, "Trout");
    assert_eq!(kitchen(&mut h).says, "No new dish this way");
    button(&mut h, item::SLOT);
    tray(&mut h, "Sage");
    // The salad wants a vegetable, and there is none.
    let lacks = kitchen(&mut h);
    assert_eq!(lacks.says, "Try adding any vegetable");
    assert_eq!(lacks.more, "You have none. Get it from Shop");
    assert!(lacks.ghost.is_some_and(|g| g.item.is_none()));
    assert!(hit_px(&h, widget::BUTTON, item::SLOT + 1).is_none());
    vessel(&mut h, "Pot");
    let onion = kitchen(&mut h);
    assert_eq!(onion.says, "Try adding onion");
    assert_eq!(onion.more, "You have none. Get it from Shop");
    button(&mut h, item::GO);
    assert_eq!(shell(&mut h).ui().page, PageRef::Shop);
}

#[test]
fn a_dish_too_hard_is_saved_and_too_few_says_how_many() {
    let mut h = on_discover(&GOODS, 1);
    vessel(&mut h, "Pan");
    for name in ["Trout", "Onion", "Salmon", "Carrot"] {
        tray(&mut h, name);
    }
    let hard = kitchen(&mut h);
    assert_eq!((hard.outcome, hard.lacking), (Outcome::New, true));
    assert_eq!(
        (hard.main.label.as_str(), hard.cost.as_str()),
        ("Save recipe", "Needs Cooking 40")
    );
    button(&mut h, item::MAIN);
    assert!(knows(&mut h, "feast"));
    assert_eq!(kitchen(&mut h).says, "New recipe: Great feast");
    // Salmon and a herb want two of each.
    button(&mut h, item::OTHER);
    tray(&mut h, "Salmon");
    tray(&mut h, "Sage");
    let few = kitchen(&mut h);
    assert_eq!(
        (few.outcome, few.cost.as_str()),
        (Outcome::New, "You need 2 × salmon")
    );
    assert!(!few.main.enabled && few.does.is_none());
    // The shop has no salmon; it has trout.
    assert_eq!((few.more.starts_with("Cook one"), few.go), (true, None));
    button(&mut h, item::OTHER);
    tray(&mut h, "Trout");
    tray(&mut h, "Sage");
    let sim = &mut shell(&mut h).session_mut().sim;
    let (trout, _) = sim.content.actions.find("fry_trout").unwrap();
    sim.world.kitchen.learned.insert(trout);
    h.steps(1);
    let few = kitchen(&mut h);
    assert_eq!(few.cost, "You need 2 × trout");
    assert_eq!(few.more, "Get more from Shop");
    assert!(few.go.is_some_and(|place| place.page == "shop"));
    // In the pot they lead nowhere.
    vessel(&mut h, "Pot");
    assert_eq!(kitchen(&mut h).outcome, Outcome::Nothing);
}

/// A dish whose fish is locked says so, and sends nobody for more of it.
#[test]
fn a_new_dish_of_what_is_locked_says_that_it_is() {
    let mut h = on_discover(&["trout", "sage"], 9);
    vessel(&mut h, "Pan");
    tray(&mut h, "Trout");
    tray(&mut h, "Sage");
    let ready = kitchen(&mut h);
    assert_eq!((ready.outcome, ready.lacking), (Outcome::New, false));
    let sim = &mut shell(&mut h).session_mut().sim;
    let (trout, _) = sim.content.items.find("trout").unwrap();
    for (key, stack) in &mut sim.world.bank.stacks {
        stack.locked = key.item == trout;
    }
    h.steps(1);
    let kept = kitchen(&mut h);
    assert!(kept.lacking && !kept.main.enabled && kept.does.is_none());
    assert_eq!((kept.cost.as_str(), kept.go), ("Trout is locked", None));
    assert!(kept.more.starts_with("Cook one"), "{}", kept.more);
}

#[test]
fn with_every_recipe_found_or_nothing_held_it_says_so() {
    let mut h = on_discover(&[], 0);
    let bare = kitchen(&mut h);
    assert_eq!(bare.empty.as_deref(), Some("No ingredients yet"));
    h.show_debug("cheat_find_all");
    h.steps(1);
    let all = kitchen(&mut h);
    assert_eq!(
        (all.says.as_str(), all.found.as_str()),
        ("You have found every recipe", "8 of 8 recipes found")
    );
    assert!(all.empty.is_none() && all.trays.is_empty());
    click_hit(&mut h, widget::TAB, 0);
    assert_eq!(bench(&mut h).to_find, None);
    // Without a pan or a pot, what needs neither.
    let mut h = on_discover(&GOODS, 5);
    h.show_debug("cheat_sell_tools");
    h.steps(1);
    let on: Vec<bool> = kitchen(&mut h)
        .vessels
        .iter()
        .map(|v| v.button.enabled)
        .collect();
    assert_eq!(on, [false, false, true]);
}

/// Steps until nothing new is cooking.
fn finish(h: &mut H) {
    for _ in 0..60 {
        if kitchen(h).outcome == Outcome::Cooking {
            h.steps(10);
        }
    }
}

/// Starts felling birches.
fn fell(h: &mut H) {
    let session = shell(h).session_mut();
    let birch = session.sim.content.actions.names.get("fell_birch");
    let action = birch.unwrap_or_else(|| panic!("no birch"));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    assert!(session.apply(&start).is_ok());
    h.steps(1);
}

/// The id of the action being worked.
fn working(h: &mut H) -> Option<String> {
    let sim = &shell(h).session().sim;
    let action = sim.world.activity.action()?;
    Some(sim.content.actions.get(action).id.clone())
}

/// The name of what is picked to cook in.
fn lit(h: &mut H) -> String {
    let mut vessels = kitchen(h).vessels.into_iter();
    let lit = vessels.find(|v| v.button.lit);
    lit.unwrap_or_else(|| panic!("none lit")).button.label
}

#[test]
fn the_nearest_vessel_lights_by_itself_until_one_is_picked() {
    let mut h = on_discover(&GOODS, 10);
    let first = lit(&mut h);
    // In the pan an onion leads only to the feast, at 40.
    tray(&mut h, "Onion");
    assert_eq!((first.as_str(), lit(&mut h).as_str()), ("Pan", "Pot"));
    assert_eq!(kitchen(&mut h).outcome, Outcome::Part);
    // What leads somewhere in another isn't dim.
    let salmon = |v: KitchenView| v.trays.into_iter().find(|t| t.name == "Salmon");
    assert!(!salmon(kitchen(&mut h)).unwrap().dead);
    button(&mut h, item::OTHER);
    tray(&mut h, "Trout");
    assert_eq!(lit(&mut h), "Pan");
    // The player's own pick stays.
    vessel(&mut h, "Pot");
    assert_eq!(
        (lit(&mut h).as_str(), kitchen(&mut h).says.as_str()),
        ("Pot", "No new dish this way")
    );
    button(&mut h, item::SLOT);
    tray(&mut h, "Onion");
    vessel(&mut h, "Pan");
    assert_eq!(lit(&mut h), "Pan");
    assert!(salmon(kitchen(&mut h)).is_some_and(|t| !t.dead));
    assert!(kitchen(&mut h).trays.iter().any(|t| t.dead), "herbs");
}

#[test]
fn a_dish_done_gives_way_to_the_work_before_it() {
    let mut h = on_discover(&GOODS, 10);
    fell(&mut h);
    tray(&mut h, "Trout");
    tray(&mut h, "Sage");
    button(&mut h, item::MAIN);
    let cooking = kitchen(&mut h);
    assert_eq!(cooking.outcome, Outcome::Cooking);
    assert!(cooking.more.ends_with("then go back to your work."));
    finish(&mut h);
    assert_eq!(kitchen(&mut h).outcome, Outcome::Learned);
    assert_eq!(working(&mut h).as_deref(), Some("fell_birch"));
    // Stopped by hand, it is not gone back to.
    button(&mut h, item::MAIN);
    button(&mut h, item::MAIN);
    assert_eq!(working(&mut h), None);
    // With no gathering ever before it, it only stops.
    shell(&mut h).session_mut().sim.world.gathering = None;
    button(&mut h, item::MAIN);
    assert!(
        kitchen(&mut h)
            .more
            .starts_with("You learn the recipe when the dish is done.")
    );
    finish(&mut h);
    assert_eq!(working(&mut h), None);
    // Work that can't go on says why.
    fell(&mut h);
    button(&mut h, item::OTHER);
    vessel(&mut h, "Pot");
    tray(&mut h, "Onion");
    tray(&mut h, "Sage");
    button(&mut h, item::MAIN);
    let bank = &mut shell(&mut h).session_mut().sim.world.bank;
    bank.instances.clear();
    let content = shell(&mut h).session().sim.content.clone();
    assert!(content.items.find("pot").is_some());
    give(&mut h, "pot", 1);
    finish(&mut h);
    assert_eq!(working(&mut h), None);
    assert!(shell(&mut h).view().header.stopped.is_some());
}

#[test]
fn what_was_cooked_is_not_shown_over_other_ingredients_nor_for_ever() {
    let mut h = on_discover(&GOODS, 10);
    tray(&mut h, "Trout");
    tray(&mut h, "Sage");
    button(&mut h, item::MAIN);
    // Planning the next one as it cooks.
    button(&mut h, item::SLOT + 1);
    finish(&mut h);
    let next = kitchen(&mut h);
    assert_eq!((next.outcome, next.slots.len()), (Outcome::Known, 1));
    let toasts = &shell(&mut h).view().toasts;
    assert!(toasts.iter().any(|t| t.text.starts_with("New recipe: ")));
    // Another, seen once and gone after a look at another tab.
    tray(&mut h, "Sage");
    button(&mut h, item::MAIN);
    finish(&mut h);
    assert_eq!(kitchen(&mut h).outcome, Outcome::Learned);
    click_hit(&mut h, widget::TAB, 0);
    click_hit(&mut h, widget::TAB, 1);
    assert_ne!(kitchen(&mut h).outcome, Outcome::Learned);
}

#[test]
fn a_dish_learned_while_away_is_told() {
    let mut h = on_discover(&GOODS, 10);
    fell(&mut h);
    tray(&mut h, "Trout");
    tray(&mut h, "Sage");
    button(&mut h, item::MAIN);
    let away = Command::Away { seconds: 120 };
    assert!(shell(&mut h).session_mut().apply(&away).is_ok());
    for _ in 0..60 {
        if shell(&mut h).session().sim.world.away.is_some() {
            h.steps(1);
        }
    }
    h.steps(2);
    assert_eq!(kitchen(&mut h).outcome, Outcome::Learned);
    // After the time away's own, and what opened in it.
    h.wait(3.0);
    let view = shell(&mut h).view();
    assert!(
        view.toasts
            .iter()
            .any(|t| t.text.starts_with("New recipe: ")),
        "{:?}",
        view.toasts
    );
    assert!(view.header.stopped.is_none());
    assert_eq!(working(&mut h).as_deref(), Some("fell_birch"));
}

#[test]
fn a_hint_for_what_is_not_there_says_where_to_get_it() {
    // A known dish in the slot, and none of what another takes.
    let mut h = on_discover(&["trout"], 5);
    tray(&mut h, "Trout");
    let known = kitchen(&mut h);
    assert_eq!(known.outcome, Outcome::Known);
    assert_eq!(
        known.more,
        "Try adding any herb for another dish. Get it from Shop"
    );
    button(&mut h, item::GO);
    assert_eq!(shell(&mut h).ui().page, PageRef::Shop);
    // The one of its kind there is, is in: it takes another.
    let mut h = on_discover(&["onion"], 5);
    let sim = &mut shell(&mut h).session_mut().sim;
    for name in ["onion_tea", "onion_soup"] {
        let (id, _) = sim.content.actions.find(name).unwrap();
        sim.world.kitchen.learned.insert(id);
    }
    vessel(&mut h, "Pot");
    tray(&mut h, "Onion");
    let other = kitchen(&mut h);
    assert_eq!(other.says, "Try adding any vegetable");
    assert_eq!(
        other.more,
        "You need another kind of ingredient. Get it from Shop"
    );
    // A pan gone says so in short, and in full under the pointer.
    h.show_debug("cheat_sell_tools");
    h.steps(1);
    let pan = kitchen(&mut h).vessels[0].clone();
    assert_eq!(pan.note, "You have none");
    assert_eq!(pan.why.as_deref(), Some("Needs pan"));
}

/// A pot on Discover goes by its kind's name and by no metal's or clay's: a new
/// player's pot is of iron, and which one is used is said at the head.
#[test]
fn a_vessel_is_not_named_after_a_material() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = crate::gpu::on_page("click_sidebar_cooking__tab_5");
    h.steps(8);
    let view = kitchen(&mut h);
    let content = shell(&mut h).session().sim.content.clone();
    let text = game::text::Text::over(h.ctx(), &content.text);
    let kinds = content.kitchen.vessels.iter().filter_map(|v| v.tool);
    let mut kinds = kinds.peekable();
    assert!(kinds.peek().is_some());
    for kind in kinds {
        let name = game::pages::tool_name(&content, kind, &text);
        let own = |v: &&game::pages::kitchen::VesselView| v.button.label == name;
        assert!(view.vessels.iter().any(|v| own(&v)), "{name}: {view:?}");
        for (_, def) in content.items.iter() {
            let of = def.tool.as_ref().is_some_and(|t| t.kind == kind);
            if let Some(material) = def.material.filter(|_| of) {
                let id = &content.materials.get(material).id;
                let material = text.get(&format!("material.{id}"));
                assert!(!name.starts_with(&material), "{name}");
            }
        }
    }
}
