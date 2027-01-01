//! The pits, the jars and the medicine bag (tickets 0341 and 0342), and
//! what a thing worn or a cure says of itself: clicked, on the game's own
//! content (the private files' alone).

use game::shell::Shell;
use game::shell::intent::PageRef;
use game::skin::widget;
use game::view::{PageView, ShellView};
use rules::cheat::CheatCmd;
use rules::event::Discard;
use rules::{Command, ItemId, Pts, Ql};

use super::{H, click_hit, hit_px, in_the_world};

fn there<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("it isn't there"))
}

/// A world with skill for all of it, or none on the public files.
fn world() -> Option<H> {
    let mut h = in_the_world();
    item(&h, "rawhide")?;
    let skills = ["leatherworking", "alchemy", "foraging", "healing"];
    // The oak and the honey that some of the work takes are had from these.
    for skill in skills.into_iter().chain(["woodcutting", "cooking"]) {
        let sim = &there(h.screen::<Shell>()).session().sim;
        let (skill, _) = there(sim.content.skills.find(skill));
        let to = Pts::points(31);
        run(&mut h, &Command::Cheat(CheatCmd::SetSkill { skill, to }));
    }
    // The menu shows the pages that opened.
    h.wait(0.1);
    Some(h)
}

fn item(h: &H, id: &str) -> Option<ItemId> {
    let sim = &there(h.screen::<Shell>()).session().sim;
    sim.content.items.find(id).map(|(item, _)| item)
}

fn run(h: &mut H, command: &Command) {
    let sim = &mut there(h.screen_mut::<Shell>()).session_mut().sim;
    let done = sim.apply_to(command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

fn give(h: &mut H, id: &str, count: u32, ql: u32) {
    let item = item(h, id).unwrap_or_else(|| panic!("no item {id}"));
    let ql = Ql(ql * Ql::SCALE);
    run(h, &Command::Cheat(CheatCmd::Grant { item, count, ql }));
}

fn held(h: &H, id: &str) -> u64 {
    let sim = &there(h.screen::<Shell>()).session().sim;
    let item = there(item(h, id));
    sim.world.bank.stacks_of(item).map(|(_, s)| s.count).sum()
}

fn view(h: &H) -> ShellView {
    there(h.screen::<Shell>()).view().clone()
}

/// Opens tab `tab` of the page `id`.
fn open(h: &mut H, id: &str, tab: &str) {
    let rows = view(h).sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.id == id)
        .unwrap_or_else(|| panic!("no row {id}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
    let tabs = match view(h).page {
        PageView::Workbench(v) => v.tabs,
        PageView::Loads(v) => v.tabs,
        PageView::Bag(v) => v.tabs,
        PageView::Upgrade(v) => v.tabs,
        other => panic!("{other:?}"),
    };
    let at = tabs
        .iter()
        .position(|t| t.id == tab)
        .unwrap_or_else(|| panic!("no tab {tab}"));
    click_hit(h, widget::TAB, u32::try_from(at).unwrap_or(u32::MAX));
}

fn bench(h: &H) -> game::pages::workbench::WorkbenchView {
    match view(h).page {
        PageView::Workbench(v) => v,
        other => panic!("{other:?}"),
    }
}

/// Picks the patient `id` of the open tab.
fn patient(h: &mut H, id: &str) -> game::pages::workbench::RecipeDetail {
    let rows = bench(h).recipes;
    let at = there(rows.iter().position(|r| r.action == id));
    click_hit(h, widget::RECIPE, u32::try_from(at).unwrap_or(u32::MAX));
    *there(bench(h).detail)
}

/// With no cure held, a patient's sheet shows no quality and doesn't name the skill as its
/// limit: it goes by the cure, which is missing (ticket 0772).
#[test]
fn the_quality_of_a_patients_pay_waits_for_the_cure() {
    let Some(mut h) = world() else { return };
    open(&mut h, "alchemy", "healing");
    let bounds = |of: &game::pages::workbench::RecipeDetail| -> Vec<(String, String)> {
        let own = of.bounds.iter();
        own.map(|b| (b.label.clone(), b.ql.clone())).collect()
    };
    let best = |h: &H| {
        let rows = bench(h).recipes;
        there(rows.into_iter().find(|r| r.action == "see_cough")).best
    };
    let is = |ql: &str| [("Material quality".to_owned(), ql.to_owned())];
    let cough = patient(&mut h, "see_cough");
    assert_eq!(bounds(&cough), is("Missing"));
    assert_eq!((cough.plan.ql, best(&h)), (None, None));
    assert!(!cough.plan.made.is_empty(), "how many is known");
    give(&mut h, "honey", 5, 40);
    give(&mut h, "sage", 10, 40);
    let cough = patient(&mut h, "see_cough");
    assert_eq!(bounds(&cough), is("40.00"));
    assert!(cough.plan.ql.is_some() && best(&h).is_some());
}

/// The things that patients pay in, by the bundle of quality 50.
const THANKS: [(&str, u64); 4] = [
    ("carved_button", 25),
    ("wooden_comb", 7),
    ("pewter_mug", 3),
    ("silver_thimble", 1),
];

/// What a patient pays is on their card, goes in the bank with the cure's quality and is
/// in the report of a time away; no coins come of it (ticket 0770).
#[test]
fn what_a_patient_pays_in_is_said_and_goes_in_the_bank() {
    let Some(mut h) = world() else { return };
    give(&mut h, "honey", 500, 40);
    give(&mut h, "sage", 900, 40);
    open(&mut h, "alchemy", "healing");
    let cough = patient(&mut h, "see_cough");
    let [gives] = &cough.makes[..] else {
        panic!("{:?}", cough.makes);
    };
    assert!(gives.starts_with("Gives ") && gives.ends_with("Carved button"));
    assert_eq!(bench(&h).bounds, "Quality factors");
    assert!(cough.plan.ql.is_some(), "a button has a quality");
    assert_ne!(bench(&h).labels.made, "Coins / hr");
    let had = there(h.screen::<Shell>()).session().sim.world.coins;
    click_hit(&mut h, widget::BUTTON, 0);
    for _ in 0..900 {
        h.wait(2.0);
        if held(&h, "carved_button") > 0 {
            break;
        }
    }
    assert!(held(&h, "carved_button") > 0);
    // An hour away.
    let mut sim = there(h.screen::<Shell>()).session().sim.clone();
    let button = there(item(&h, "carved_button"));
    let count = |sim: &rules::Sim| -> u64 {
        let stacks = sim.world.bank.stacks_of(button);
        stacks.map(|(_, s)| s.count).sum()
    };
    let before = count(&sim);
    let mut report = rules::away::AwayReport::default();
    let hour = Command::Advance { steps: 216_000 };
    let done = sim.apply_to(&hour, &mut report);
    done.unwrap_or_else(|why| panic!("{why:?}"));
    assert!(count(&sim) > before);
    assert_eq!(sim.world.coins, had);
    let text = game::text::Text::over(h.ctx(), &sim.content.text);
    let fmt = game::fmt::Fmt::of(h.ctx());
    let away = game::shell::modal::away_view(&report, &sim, &text, &fmt);
    let rows = || away.sections.iter().flat_map(|s| &s.rows);
    assert!(rows().any(|r| r.name == "Carved button"));
    assert!(!rows().any(|r| r.name == "Earned from healing"));
}

/// All eighteen patients pay in one of the four things, which are for nothing but selling,
/// come from the page of Healing and sell in bundles (ticket 0770).
#[test]
fn every_patient_pays_in_a_thing_that_is_only_for_selling() {
    use rules::bank_cmd::BankCmd;
    use rules::bundle;
    use rules::command::Holding;

    let Some(mut h) = world() else { return };
    let content = there(h.screen::<Shell>()).session().sim.content.clone();
    let healing = there(content.skills.find("healing")).0;
    let patients = content.actions.iter().filter(|(_, d)| d.skill == healing);
    let mut paid: Vec<&str> = Vec::new();
    for (_, def) in patients {
        assert_eq!(def.pays, None, "{}", def.id);
        let [thanks] = &def.outputs[..] else {
            panic!("{}: {:?}", def.id, def.outputs);
        };
        paid.push(&content.items.get(thanks.item).id);
    }
    assert_eq!(paid.len(), 18);
    for (id, size) in THANKS {
        assert!(paid.contains(&id), "nobody brings {id}");
        let (item, _) = there(content.items.find(id));
        assert!(content.only_sold.contains(&item), "{id}");
        assert!(!content.gone.contains_key(id), "{id}");
        let count = u32::try_from(size * 4).unwrap_or(0);
        give(&mut h, id, count, 50);
        let sim = &mut there(h.screen_mut::<Shell>()).session_mut().sim;
        let key = there(sim.world.bank.stacks_of(item).next()).0;
        let what = Holding::Stack(key);
        let had = sim.world.coins.0;
        if size == 1 {
            let count = u64::MAX;
            run(&mut h, &Command::Bank(BankCmd::Sell { what, count }));
        } else {
            let offer = there(bundle::offer(sim, what));
            assert_eq!((offer.size, offer.most()), (size, 4), "{id}");
            run(&mut h, &Command::Bank(BankCmd::Bundle { what, count: 4 }));
            let count = 4;
            run(&mut h, &Command::Bank(BankCmd::SellBundles { key, count }));
        }
        let sim = &there(h.screen::<Shell>()).session().sim;
        assert!(sim.world.coins.0 >= had + 4, "{id}");
        assert_eq!(held(&h, id), 0, "{id}");
    }
    assert!(paid.iter().all(|id| THANKS.iter().any(|(t, _)| t == id)));
}

/// `content` with a cough that is paid for in coins. The game has no such patient since
/// ticket 0770, but the reports of old saves have, and the rules know them.
fn paid_in_coins(content: &rules::Content) -> rules::Content {
    use rules::units::Worth;
    let mut content = content.clone();
    let rows = content.actions.iter().map(|(_, def)| {
        let mut def = def.clone();
        if def.id == "see_cough" {
            def.outputs.clear();
            def.pays = Some((Worth(4), Worth(16)));
        }
        (def.id.clone(), def)
    });
    let rows: Vec<_> = rows.collect();
    content.actions = rules::ids::Table::new(rows);
    content
}

/// What a patient pays is on their card, in the notice, the log and the report of
/// a time away, for work that is paid in coins (ticket 0697).
#[test]
fn a_patient_who_pays_says_so_everywhere() {
    let Some(mut h) = world() else { return };
    give(&mut h, "honey", 500, 40);
    give(&mut h, "sage", 900, 40);
    let sim = &mut there(h.screen_mut::<Shell>()).session_mut().sim;
    sim.content = std::sync::Arc::new(paid_in_coins(&sim.content));
    open(&mut h, "alchemy", "healing");
    let cough = patient(&mut h, "see_cough");
    let [pays] = &cough.makes[..] else {
        panic!("{:?}", cough.makes);
    };
    let copper = game::fmt::COIN_MARKS[2];
    assert!(pays.starts_with("Pays ") && pays.contains(copper), "{pays}");
    assert_eq!(bench(&h).bounds, "Pay factors");
    assert!(!cough.bounds.is_empty(), "the cure's quality counts");
    assert_eq!(cough.plan.ql, None, "coins have no quality");
    assert_eq!(bench(&h).labels.made, "Coins / hr");
    assert!(cough.plan.made.ends_with(copper), "{}", cough.plan.made);
    let had = there(h.screen::<Shell>()).session().sim.world.coins;
    click_hit(&mut h, widget::BUTTON, 0);
    // One in several pays a copper.
    let now = |h: &H| there(h.screen::<Shell>()).session().sim.world.coins;
    for _ in 0..900 {
        h.wait(2.0);
        if now(&h) > had {
            break;
        }
    }
    let sim = &there(h.screen::<Shell>()).session().sim;
    let paid = sim.world.coins.0 - had.0;
    let text = game::text::Text::over(h.ctx(), &sim.content.text);
    let fmt = game::fmt::Fmt::of(h.ctx());
    let says = format!("Earned from healing: {}", game::fmt::Fmt::purse(paid));
    let ui = there(h.screen::<Shell>()).ui();
    let kinds = [game::view::overlay::ToastKind::Coins];
    let log = ui.toasts.log_rows(&kinds, &text, &fmt);
    assert!(log.iter().any(|r| r.text == says), "{says}: {log:?}");
    let toasts = view(&h).toasts;
    // The notice is of the last ones alone.
    let paid = toasts
        .iter()
        .any(|t| t.text.starts_with("Earned from healing: "));
    assert!(paid, "{toasts:?}");
    // An hour away.
    let mut sim = sim.clone();
    let mut report = rules::away::AwayReport::default();
    let had = sim.world.coins;
    let hour = Command::Advance { steps: 216_000 };
    let done = sim.apply_to(&hour, &mut report);
    done.unwrap_or_else(|why| panic!("{why:?}"));
    let coins = game::fmt::Fmt::purse(sim.world.coins.0 - had.0);
    let away = game::shell::modal::away_view(&report, &sim, &text, &fmt);
    assert!(
        away.summary
            .iter()
            .any(|l| l.ends_with(&format!("Earned from healing: {coins}"))),
        "{:?}",
        away.summary
    );
    assert!(!away.summary.iter().any(|l| l.starts_with("Coins")));
    let rows = away.sections.iter().flat_map(|s| &s.rows);
    let mut rows = rows.filter(|r| r.name == "Earned from healing");
    assert_eq!(rows.next().map(|r| &r.note), Some(&coins));
}

fn loads(h: &H) -> Box<game::pages::loads::LoadsView> {
    match view(h).page {
        PageView::Loads(v) => v,
        other => panic!("{other:?}"),
    }
}

fn bag(h: &H) -> game::pages::bag::BagView {
    match view(h).page {
        PageView::Bag(v) => *v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_pit_is_filled_works_by_itself_and_is_emptied_by_clicks() {
    use game::pages::loads::RoomState;
    use game::pages::loads::item::{AGAIN, FILL, ROOM};
    let Some(mut h) = world() else { return };
    open(&mut h, "tailoring", "pits");
    let empty = loads(&h);
    assert_eq!(empty.rooms.len(), 3);
    assert!(empty.about.starts_with("Hides"), "{}", empty.about);
    assert_eq!(empty.rooms[0].state, RoomState::Empty);
    assert_eq!(
        empty.rooms[2].state,
        RoomState::Shut,
        "it waits for a level"
    );
    assert!(
        empty.detail.as_ref().unwrap().why.is_some(),
        "nothing to put in"
    );
    give(&mut h, "rawhide", 26, 40);
    give(&mut h, "log_oak", 40, 40);
    h.steps(1);
    // All that fits is twenty; then five more go in the second pit.
    click_hit(&mut h, widget::CLOTH, FILL);
    click_hit(&mut h, widget::CLOTH, FILL + 1);
    let busy = loads(&h);
    let units: Vec<&str> = busy.rooms.iter().map(|r| r.count.as_str()).collect();
    assert_eq!(units, ["20", "5", ""]);
    assert_eq!(busy.rooms[0].state, RoomState::Busy);
    assert!(busy.rooms[0].bar.is_some());
    assert_eq!(held(&h, "rawhide"), 1);
    // Taken out again, all that went in is back; by itself it goes on.
    click_hit(&mut h, widget::CLOTH, ROOM + 1);
    assert_eq!(held(&h, "rawhide"), 6);
    assert!(loads(&h).again.lit);
    click_hit(&mut h, widget::CLOTH, AGAIN);
    assert!(!loads(&h).again.lit);
    run(
        &mut h,
        &Command::Advance {
            steps: 4 * 3_600 * 60,
        },
    );
    h.steps(1);
    assert_eq!(held(&h, "leather"), 20);
    assert_eq!(loads(&h).rooms[0].state, RoomState::Empty);
    // What lacks says where it is had: a click goes there.
    give(&mut h, "rawhide", 1, 40);
    click_hit(&mut h, widget::RECIPE, 1);
    assert!(loads(&h).rows[1].selected);
}

#[test]
fn the_bag_says_what_is_used_and_a_click_changes_it() {
    use game::pages::bag::item::{EACH, LINE, PICK};
    let Some(mut h) = world() else { return };
    open(&mut h, "alchemy", "bag");
    let empty = bag(&h);
    assert_eq!(empty.kinds.len(), 3);
    assert!(
        empty
            .kinds
            .iter()
            .all(|k| k.icon.is_none() && !k.button.enabled)
    );
    give(&mut h, "bandage", 40, 30);
    give(&mut h, "honey_dressing", 30, 30);
    give(&mut h, "mint_tonic", 3, 30);
    h.steps(1);
    let full = bag(&h);
    let dressings = &full.kinds[0];
    assert_eq!(dressings.icon.as_ref().unwrap().id, "item.honey_dressing");
    assert!(dressings.does.contains("wounds"), "{}", dressings.does);
    // The best, none, then the harder one first.
    assert_eq!(dressings.choices.len(), 4);
    assert!(dressings.choices[0].lit);
    click_hit(&mut h, widget::CLOTH, PICK + 3);
    let picked = bag(&h);
    assert_eq!(picked.kinds[0].icon.as_ref().unwrap().id, "item.bandage");
    // A tonic waits until it is picked.
    assert!(picked.kinds[2].icon.is_none());
    click_hit(&mut h, widget::CLOTH, PICK + 2 * EACH + 1);
    assert_eq!(
        bag(&h).kinds[2].icon.as_ref().unwrap().id,
        "item.mint_tonic"
    );
    assert!(bag(&h).lines[1].lit);
    click_hit(&mut h, widget::CLOTH, LINE);
    assert!(bag(&h).lines[0].lit);
    // Every button and choice is in the frame.
    for hit in [LINE + 2, PICK + 1, PICK + EACH, PICK + 2 * EACH] {
        assert!(hit_px(&h, widget::CLOTH, hit).is_some(), "{hit}");
    }
}

#[test]
fn what_is_worn_and_what_cures_say_what_they_do() {
    let Some(h) = world() else { return };
    let sim = &h.screen::<Shell>().unwrap().session().sim;
    let ctx = h.ctx();
    let text = game::text::Text::over(ctx, &sim.content.text);
    let fmt = game::fmt::Fmt::of(ctx);
    let mut n = 0;
    for (item, def) in sim.content.items.iter() {
        let says = game::pages::wear_facts::short(sim, item, Ql(50 * Ql::SCALE), &text, &fmt);
        let armour = def.equip.as_ref().is_some_and(|e| e.armour.is_some());
        let worn = rules::wardrobe::is_for_work(&sim.content, item) || armour;
        if worn || def.cure.is_some() || def.trap.is_some() {
            let says = says.unwrap_or_else(|| panic!("{} says nothing", def.id));
            assert!(
                !says.is_empty() && !says.contains('{'),
                "{}: {says}",
                def.id
            );
            n += 1;
        } else if def.equip.is_none() {
            assert_eq!(says, None, "{}", def.id);
        }
    }
    assert!(n > 60, "{n}");
    let of = |id: &str| {
        let item = sim.content.items.find(id).unwrap().0;
        game::pages::wear_facts::short(sim, item, Ql(50 * Ql::SCALE), &text, &fmt).unwrap()
    };
    assert_eq!(of("oiled_smock"), "3.0% faster · Fishing");
    assert_eq!(of("mint_tonic"), "4.0% faster attacks");
    assert_eq!(of("sage_tonic"), "+3.00 accuracy");
    // A trap says what it does to the creature, of each of the three kinds.
    assert_eq!(of("spike_trap_iron"), "Takes 18% of the creature's health");
    assert_eq!(of("jaw_trap_iron"), "The creature attacks 19% slower");
    let misses = "The creature's first 5 attacks miss";
    assert_eq!(of("net_trap_iron"), misses);
}

#[test]
fn a_page_waits_for_its_level_elsewhere() {
    let h = in_the_world();
    if item(&h, "rawhide").is_none() {
        return;
    }
    let rows = view(&h).sidebar.rows;
    let locked = |id: &str| rows.iter().any(|r| r.id == id && r.locked.is_some());
    for page in ["tailoring", "alchemy"] {
        assert!(locked(page), "{page} at the start");
    }
    assert_ne!(PageRef::from_id("tailoring"), PageRef::Bank);
}

/// Whatever there is of a kind can be picked: with every cure in the bank
/// each choice is in the frame, the easiest too, and says its name.
#[test]
fn every_cure_there_is_can_be_picked() {
    use game::pages::bag::item::{EACH, PICK};
    let Some(mut h) = world() else { return };
    let sim = &there(h.screen::<Shell>()).session().sim;
    let cures = sim.content.items.iter().filter(|(_, d)| d.cure.is_some());
    let cures: Vec<String> = cures.map(|(_, d)| d.id.clone()).collect();
    for id in &cures {
        give(&mut h, id, 412, 30);
    }
    open(&mut h, "alchemy", "bag");
    let mut n = 0;
    for (kind, at) in bag(&h).kinds.iter().zip(0u32..) {
        for (choice, c) in kind.choices.iter().zip(0u32..) {
            let hit = PICK + at * EACH + c;
            let Some((x, y)) = hit_px(&h, widget::CLOTH, hit) else {
                panic!("{} isn't in the frame", choice.name);
            };
            h.click(x, y);
            assert!(bag(&h).kinds[at as usize].choices[c as usize].lit);
            if choice.icon.is_some() {
                n += 1;
                assert_eq!(bag(&h).kinds[at as usize].title, choice.name);
                h.point(x, y);
                h.steps(2);
                let words = view(&h).hint;
                assert!(words.contains(&choice.name), "{words}");
            }
        }
    }
    assert_eq!(n, cures.len());
}

/// What puts itself on can't be put on by its button, says where it is worn,
/// and is no spare on the Upgrade tab while there is no better one.
#[test]
fn work_clothes_say_where_they_are_worn_and_that_they_are_used() {
    let Some(mut h) = world() else { return };
    let cloth = there(h.screen::<Shell>()).session().sim.content.clone();
    let (skill, _) = there(cloth.skills.find("cloth_tailoring"));
    let to = Pts::points(31);
    run(&mut h, &Command::Cheat(CheatCmd::SetSkill { skill, to }));
    give(&mut h, "kitchen_apron", 1, 20);
    give(&mut h, "kitchen_apron", 1, 40);
    h.wait(0.1);
    open(&mut h, "tailoring", "improve");
    let PageView::Upgrade(page) = view(&h).page else {
        panic!("the Upgrade tab");
    };
    let notes: Vec<_> = page.things.iter().map(|t| (&*t.ql, &*t.note)).collect();
    assert_eq!(notes, [("40.00", "In use"), ("20.00", "Spare")]);
    let rows = view(&h).sidebar.rows;
    let bank = there(rows.iter().position(|r| r.id == "bank"));
    click_hit(&mut h, widget::SIDEBAR, u32::try_from(bank).unwrap());
    let PageView::Bank(page) = view(&h).page else {
        panic!("the bank");
    };
    // The one in use isn't sold unasked, as the best tool isn't.
    let aprons = page.slots.iter().filter(|s| s.item == "kitchen_apron");
    let mut asks: Vec<_> = aprons.map(|s| (s.ql_raw, s.ask.is_some())).collect();
    asks.sort_unstable();
    assert_eq!(asks, [(200_000, false), (400_000, true)]);
    let slot = there(page.slots.iter().position(|s| s.item == "kitchen_apron"));
    click_hit(&mut h, widget::SLOT, u32::try_from(slot).unwrap());
    let PageView::Bank(page) = view(&h).page else {
        panic!("the bank");
    };
    let detail = there(page.detail);
    let facts: Vec<_> = detail
        .facts
        .iter()
        .map(|f| (&*f.label, &*f.value))
        .collect();
    assert!(facts.contains(&("Worn on", "Body")), "{facts:?}");
    let wear = there(detail.buttons.iter().find(|b| b.label == "Equip"));
    assert!(!wear.enabled, "it puts itself on");
}

/// Those healed are patients in the list's count, its search and where none is
/// found (Nick, 2026-12-25); another tab of the page still counts recipes.
#[test]
fn healings_list_counts_patients() {
    let Some(mut h) = world() else { return };
    let filters = |h: &H| there(bench(h).filters);
    open(&mut h, "alchemy", "healing");
    let view = filters(&h);
    assert_eq!(
        (view.count.as_str(), view.search.as_str()),
        ("18 of 18 patients", "Search patients")
    );
    click_hit(&mut h, widget::BUTTON, game::pages::workbench::item::SEARCH);
    h.type_text("pizza");
    let view = filters(&h);
    assert_eq!(view.count, "0 of 18 patients");
    assert_eq!(view.empty.as_deref(), Some("No patients match"));
    open(&mut h, "alchemy", "substances");
    let view = filters(&h);
    assert!(view.count.ends_with(" recipes"), "{}", view.count);
    assert_eq!(view.search, "Search recipes");
}
