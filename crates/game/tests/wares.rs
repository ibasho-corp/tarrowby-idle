//! The bowl, the jar, the jug and the crucible at work, over the game's whole
//! content (tickets 0690 and 0691): what each helps, that no work waits for
//! one, that there is no money in them alone, and what the screens say.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows what a ware brings an hour of work"
)]

use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::Arc;
use std::time::{Duration, Instant};

use game::Data;
use game::fmt::Fmt;
use game::pages::kitchen::{self, Outcome};
use game::pages::need::{self, Want};
use game::pages::ware::WareView;
use game::pages::workbench::RecipeDetail;
use game::pages::{in_use, item_in_line, rares};
use game::shell::intent::{Intent, PageRef, page_view};
use game::shell::state::UiState;
use game::shell::{asks, modal, toasts};
use game::text::Text;
use game::view::PageView;
use rules::away::AwayReport;
use rules::bank_cmd::BankCmd;
use rules::cheat::CheatCmd;
use rules::content::kinds::action::{ActionKind, Input};
use rules::content::kinds::shop::Give;
use rules::event::Sink;
use rules::ids::Table;
use rules::in_use::InUse;
use rules::kitchen::{Larder, Vessel};
use rules::state::{Rarity, StackKey, Until};
use rules::{ActionId, Command, Content, Event, Holding, ItemId, Pts, Ql, Sim};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

const WARES: [&str; 4] = ["clay_bowl", "clay_jar", "clay_jug", "crucible"];

/// How the names of dishes eaten with a spoon end.
const SPOONED: [&str; 17] = [
    "soup", "stew", "broth", "stock", "gruel", "porridge", "pottage", "hotpot", "frumenty",
    "caudle", "pudding", "custard", "junket", "fool", "trifle", "syllabub", "flummery",
];

/// How the names of what is kept in a jar end.
const KEPT: [&str; 3] = ["jam", "jelly", "relish"];

/// What takes a ware by its whole name.
const NAMED: [(&str, &str); 5] = [
    ("white_sauce", "clay_bowl"),
    ("honey", "clay_jar"),
    ("dried_fruit", "clay_jar"),
    ("dry_raisins", "clay_jar"),
    ("mustard", "clay_jar"),
];

/// The game, and whether it has the wares: they are in the private files.
fn game() -> (Ctx<Data>, Arc<Content>, bool) {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = ctx.game.own.clone();
    let there = content.items.find("crucible").is_some();
    (ctx, content, there)
}

fn item(content: &Content, id: &str) -> ItemId {
    let found = content.items.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// All the work that is better with a ware.
fn helped(content: &Content) -> Vec<(ActionId, ItemId)> {
    let all = content.actions.iter();
    all.filter_map(|(id, def)| Some((id, def.ware?))).collect()
}

/// A world with every skill at 60, room, every dish found, and much of all that can be used up,
/// but no ware.
fn world(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(60));
    sim.world.bank.slots = 5_000;
    let hidden = content.kitchen.hidden.iter().copied();
    sim.world.kitchen.learned = hidden.collect();
    for (item, def) in content.items.iter() {
        let ware = content.wares.contains(&item);
        if !ware && (def.stack || def.tool.is_some()) {
            let count = if def.stack { 1_000_000 } else { 1 };
            sim.world.grant(content, item, count, Ql(50 * Ql::SCALE));
        }
    }
    sim
}

fn give(sim: &mut Sim, item: ItemId, count: u32, ql: u32) {
    let ql = Ql(ql * Ql::SCALE);
    let grant = Command::Cheat(CheatCmd::Grant { item, count, ql });
    assert!(sim.apply(&grant).is_ok());
}

/// The sheet of `action`, as its page shows it.
fn sheet(ctx: &Ctx<Data>, sim: &Sim, action: ActionId) -> RecipeDetail {
    let text = Text::over(ctx, &sim.content.text);
    let id = sim.content.actions.get(action).id.clone();
    let place = game::pages::source::place_of_work(sim, action);
    let place = place.unwrap_or_else(|| panic!("{id} is on no page"));
    let mut ui = UiState::default();
    game::shell::guide::go_to(&mut ui, sim, &place);
    let PageView::Workbench(bench) = page_view(&ui.page, &text, sim, &ui) else {
        panic!("{id} is on no workbench");
    };
    let detail = bench.detail.unwrap_or_else(|| panic!("{id}: no sheet"));
    assert_eq!(detail.action, id);
    *detail
}

fn ware_of(ctx: &Ctx<Data>, sim: &Sim, action: ActionId) -> WareView {
    let ware = sheet(ctx, sim, action).ware;
    ware.unwrap_or_else(|| panic!("no ware on the sheet"))
}

/// The bowl is for what is cooked, the jar for preserves and remedies, the jug
/// for drinks and the crucible for smelting: each is at work somewhere, and
/// nowhere else.
#[test]
fn each_ware_is_used_as_its_name_says() {
    let (_, content, there) = game();
    if !there {
        return;
    }
    let mut tabs: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    for (action, ware) in helped(&content) {
        let def = content.actions.get(action);
        let skill = &content.skills.get(def.skill).id;
        let tab = format!("{skill} {}", def.tab.as_deref().unwrap_or_default());
        let ware = content.items.get(ware).id.as_str();
        *tabs.entry(ware).or_default().entry(tab).or_default() += 1;
    }
    assert_eq!(tabs.keys().copied().collect::<Vec<_>>(), WARES);
    let only = |ware: &str, allowed: &[&str]| {
        for tab in tabs[ware].keys() {
            assert!(allowed.contains(&tab.as_str()), "{ware}: {tab}");
        }
    };
    println!("{tabs:?}");
    only("clay_bowl", &["cooking hot_food", "cooking dairy"]);
    only("clay_jug", &["cooking beverages"]);
    only("crucible", &["smithing smelt", "smithing alloy"]);
    let jar = &tabs["clay_jar"];
    assert!(jar.keys().any(|t| t.starts_with("alchemy")), "{jar:?}");
    assert!(jar.keys().any(|t| t.starts_with("cooking")), "{jar:?}");
    // A dish of a kind takes what the others of the kind do.
    let mut wrong = Vec::new();
    for (_, def) in content.actions.iter() {
        let tab = def.tab.as_deref().unwrap_or_default();
        let dish = def.id.strip_prefix("make_").unwrap_or(&def.id);
        let ends = |kinds: &[&str]| kinds.iter().any(|kind| dish.ends_with(kind));
        let bowl =
            ["hot_food", "dairy"].contains(&tab) && (ends(&SPOONED) || dish.contains("stewed"));
        let jar = ends(&KEPT) || dish.starts_with("pickled_") || dish.starts_with("potted_");
        let named = NAMED.iter().find(|(id, _)| *id == dish);
        let by_kind = || match (bowl, jar) {
            (true, _) => Some("clay_bowl"),
            (_, true) => Some("clay_jar"),
            _ => None,
        };
        let wants = named.map(|(_, ware)| *ware).or_else(by_kind);
        let Some(wants) = wants.filter(|_| def.kind == ActionKind::Make) else {
            continue;
        };
        let has = def.ware.map(|w| content.items.get(w).id.as_str());
        if has != Some(wants) {
            wrong.push((def.id.clone(), has));
        }
    }
    assert_eq!(wrong, []);
    // The first metals need none.
    for id in ["smelt_iron", "smelt_copper", "alloy_bronze"] {
        if let Some((_, def)) = content.actions.find(id) {
            assert_eq!(def.ware, None, "{id}");
        }
    }
}

/// Without one the same work can be done, and it starts.
#[test]
fn no_work_stops_for_a_ware() {
    let (_, content, _) = game();
    let bare = world(&content);
    let mut with = bare.clone();
    for &ware in &content.wares {
        give(&mut with, ware, 100, 50);
    }
    let mut ready = 0;
    for (action, _) in helped(&content) {
        let id = &content.actions.get(action).id;
        let plan = |sim: &Sim| {
            let plan = sim.plan(action, None);
            plan.unwrap_or_else(|why| panic!("{id}: {why:?}"))
        };
        let (none, one) = (plan(&bare), plan(&with));
        assert_eq!(none.missing, one.missing, "{id}");
        assert!(none.ware.is_none() && one.ware.is_some(), "{id}");
        assert!(one.ql.0 > none.ql.0, "{id}: {:?} {:?}", none.ql, one.ql);
        assert_eq!((none.chance, none.steps), (one.chance, one.steps), "{id}");
        ready += usize::from(none.missing.is_empty());
    }
    assert!(ready > 100 || content.wares.is_empty(), "{ready}");
}

/// A ware is made, and no shop has it; no work makes one of another, so what
/// they bring is only ever better goods.
#[test]
fn no_ware_earns_by_itself() {
    let (_, content, _) = game();
    for (_, shop) in content.shops.iter() {
        for offer in &shop.offers {
            if let Give::Item { item, .. } = &offer.give {
                assert!(
                    !content.wares.contains(item),
                    "{} is sold",
                    content.items.get(*item).id
                );
            }
        }
    }
    for (action, _) in helped(&content) {
        let def = content.actions.get(action);
        assert!(matches!(def.kind, ActionKind::Make | ActionKind::Burn));
        for made in def.gives(&content) {
            assert!(!content.wares.contains(&made), "{}", def.id);
        }
        for input in &def.inputs {
            let own = match input {
                Input::Item { item, .. } => content.wares.contains(item),
                Input::Tag { tag, .. } => {
                    let mut wares = content.wares.iter();
                    wares.any(|w| content.items.get(*w).tags.contains(tag))
                }
            };
            assert!(!own, "{} uses one up", def.id);
        }
    }
}

/// The sheet says what the one held adds, locked or not; with none it says
/// where they are had, and that isn't a lack.
#[test]
fn a_sheet_shows_its_ware_held_or_not() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    for ware in WARES {
        let id = item(&content, ware);
        let mut sim = world(&content);
        let work = helped(&content).into_iter().filter(|(_, w)| *w == id);
        let bench = work.filter(|(a, _)| content.actions.get(*a).kind == ActionKind::Make);
        let ready =
            |(a, _): &(ActionId, ItemId)| sim.plan(*a, None).is_ok_and(|p| p.missing.is_empty());
        let (action, _) = bench
            .into_iter()
            .find(ready)
            .unwrap_or_else(|| panic!("{ware}"));
        let none = ware_of(&ctx, &sim, action);
        assert!(!none.used && none.ql.is_empty(), "{none:?}");
        assert!(
            none.words.starts_with("Better with one · from "),
            "{none:?}"
        );
        assert!(sheet(&ctx, &sim, action).inputs.iter().all(|i| !i.missing));
        // A click goes where it is made.
        let Some(Intent::Go(place)) = need::go(&sim, none.need.hit) else {
            panic!("{ware} leads nowhere");
        };
        assert_eq!(PageRef::from_id(&place.page), PageRef::from_id("pottery"));
        give(&mut sim, id, 14, 50);
        let held = sheet(&ctx, &sim, action);
        let row = held.ware.unwrap_or_else(|| panic!("{ware}"));
        assert_eq!(row.words, "+2.50 quality · never used up");
        assert_eq!(row.short, "+2.50 quality");
        assert_eq!((row.used, row.ql.as_str()), (true, "50.00"));
        let name = &row.name;
        let bound = held.bounds.iter().find(|b| b.label == *name);
        assert_eq!(bound.map(|b| b.ql.as_str()), Some("+2.50"), "{ware}");
        let stack = sim.world.bank.stacks.get_mut(&StackKey::common(id));
        stack.unwrap_or_else(|| panic!("{ware}")).locked = true;
        assert_eq!(ware_of(&ctx, &sim, action), row, "a locked one is used too");
        // A rare one counts by its rarity, as its sheet in the bank says.
        let ql = Ql(50 * Ql::SCALE);
        let bank = &mut sim.world.bank;
        bank.put(id, Rarity::Rare, 1, ql);
        let rare = ware_of(&ctx, &sim, action);
        assert_eq!(rare.words, "+5.50 quality · never used up");
        let text = Text::over(&ctx, &content.text);
        let does = rares::does(&sim, id, Rarity::Rare, &text, &Fmt::of(&ctx));
        assert_eq!(does.as_deref(), Some("+3 quality."));
    }
}

/// With a full bank a ware that would need a slot of its own for what it betters
/// is left, and the sheet says why; the work goes on.
#[test]
fn a_sheet_says_that_a_full_bank_leaves_the_ware() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    let (action, def) = content
        .actions
        .find("alloy_steel")
        .unwrap_or_else(|| panic!("no steel"));
    let base = world(&content);
    let mut left = 0;
    for more in [1, 100, 30_000] {
        // Nothing free, and the player keeps apart what is a little better than
        // it gets without one.
        let mut sim = base.clone();
        let none = sim.plan(action, None);
        let none = none.unwrap_or_else(|why| panic!("{why:?}"));
        let steel = def.outputs[0].item;
        sim.world.bank.stacks.retain(|key, _| key.item != steel);
        let apart = Ql(none.ql.1.0 + more);
        sim.world.bank.splits.insert(steel, apart);
        sim.world.grant(&content, steel, 1, none.ql.0);
        give(&mut sim, item(&content, "crucible"), 9, 50);
        sim.world.bank.slots = 1;
        let plan = sim
            .plan(action, None)
            .unwrap_or_else(|why| panic!("{why:?}"));
        assert_eq!(plan.missing, [], "the work goes on");
        let ware = ware_of(&ctx, &sim, action);
        assert_eq!(ware.used, plan.ware.is_some());
        if !ware.used {
            assert_eq!(ware.words, "Not used: no slot for better goods");
            left += 1;
        }
    }
    assert_eq!(left, 2, "3 better is the other stack again");
}

/// A new dish takes the bowl or the jug it is better with, and the Discover tab says
/// so before it is cooked; without one it says nothing of it.
#[test]
fn a_new_dish_says_that_it_uses_a_ware() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    let text = Text::over(&ctx, &content.text);
    let mut bare = world(&content);
    bare.world.kitchen.learned.clear();
    let mut with = bare.clone();
    for ware in WARES {
        give(&mut with, item(&content, ware), 9, 50);
    }
    let mut seen = 0;
    for &action in &content.kitchen.hidden {
        let def = content.actions.get(action);
        let Some(ware) = def.ware else { continue };
        let vessel = Vessel::of(def);
        let mut ui = UiState {
            page: PageRef::from_id("cooking"),
            ..UiState::default()
        };
        ui.kitchen.vessel = content.kitchen.vessels.iter().position(|v| *v == vessel);
        let one = |input: &Input| match input {
            Input::Item { item, .. } => Some(*item),
            Input::Tag { tag, .. } => content.items_with_tag.get(tag)?.first().copied(),
        };
        ui.kitchen.slots = def.inputs.iter().filter_map(one).collect();
        let (none, some) = (
            kitchen::build(&bare, &ui, &text),
            kitchen::build(&with, &ui, &text),
        );
        let larder = Larder::of(&with);
        let tasted = rules::kitchen::taste(&with, &larder, vessel, &ui.kitchen.slots);
        // The same ingredients may make another dish first.
        if some.outcome != Outcome::New || some.lacking || tasted.new != Some(action) {
            continue;
        }
        let name = item_in_line(&content, ware, &text);
        let says = format!("The {name} adds 2.50 quality");
        assert!(some.cost.ends_with(&says), "{}: {}", def.id, some.cost);
        assert!(!none.cost.contains(&name), "{}: {}", def.id, none.cost);
        seen += 1;
    }
    assert!(seen > 20, "{seen}");
}

/// The hint says what it does, and with none that work goes on without.
#[test]
fn the_hint_of_a_ware_says_what_it_does() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    let text = Text::over(&ctx, &content.text);
    let jar = item(&content, "clay_jar");
    let mut sim = world(&content);
    let hint = |sim: &Sim| {
        let hit = need::plain(sim, Want::Item(jar), false, &text).hit;
        need::hint(sim, hit, &text).unwrap_or_else(|| panic!("no hint"))
    };
    let none = hint(&sim);
    assert!(none.contains("Works without one"), "{none}");
    give(&mut sim, jar, 1, 50);
    let one = hint(&sim);
    assert!(one.contains("Adds 2.50 quality. Never used up."), "{one}");
}

/// The first use of a kind is told of in the notice, the report and the log, each of which
/// leads to it, and the bank's sheet of it says the same: that it is never used up.
#[test]
fn the_first_use_says_that_it_is_never_used_up() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    let text = Text::over(&ctx, &content.text);
    let jar = item(&content, "clay_jar");
    let mut sim = world(&content);
    give(&mut sim, jar, 4, 50);
    let what = Holding::Stack(StackKey::common(jar));
    let event = Event::WareUsed { item: jar };
    let says = "Work now uses your best clay jar. It is never used up.";
    let parts = toasts::parts(std::slice::from_ref(&event), &sim, &text);
    let parts: Vec<_> = parts.into_iter().map(|(part, _)| part).collect();
    assert_eq!(parts, [toasts::Part::Told(says.to_owned(), true)]);
    assert_eq!(Want::of_event(&sim, &event), Some(Want::Thing(what)));

    let mut report = AwayReport::default();
    report.push(event);
    let body = modal::away_view(&report, &sim, &text, &Fmt::of(&ctx));
    let row = body.sections.iter().find(|s| s.id == "in_use");
    let row = row.and_then(|s| s.rows.first());
    let row = row.unwrap_or_else(|| panic!("no row"));
    assert_eq!(
        (row.id.as_str(), row.value.as_str()),
        ("clay_jar", "never used up")
    );
    let leads = row.lack.as_ref().map(|need| need.hit);
    assert_eq!(leads, Some(Want::Thing(what).hit()));
    assert_eq!(row.note, "", "the words have the whole row");
    let way = need::way(&sim, Want::Thing(what));
    assert_eq!(
        way.map(|way| need::way_name(&way, &text)).as_deref(),
        Some("Bank")
    );

    let in_use = InUse::of(&sim);
    let used = in_use::said(&sim, &in_use, what, &text, &Fmt::of(&ctx));
    let used = used.unwrap_or_else(|| panic!("not in use"));
    assert!(used.words.starts_with("Used for "), "{used:?}");
    assert!(used.words.ends_with(". Never used up."), "{used:?}");
}

/// `content` with every thing dear enough to sell one by one, not only in bundles.
fn dear(content: &Content) -> Arc<Content> {
    let mut content = content.clone();
    let items = content.items.iter().map(|(id, item)| {
        let mut item = item.clone();
        item.value.0 *= 1_000;
        (content.items.names.name(id).to_owned(), item)
    });
    content.items = Table::new(items.collect::<Vec<_>>());
    Arc::new(content)
}

/// Work goes on using the best of a stack, so its sheet says that one's quality, and only a
/// sale that takes it is asked about.
#[test]
fn selling_the_one_in_use_is_asked_first() {
    let (ctx, content, there) = game();
    if !there {
        return;
    }
    let text = Text::over(&ctx, &content.text);
    let jar = item(&content, "clay_jar");
    let content = dear(&content);
    let mut sim = Sim::new(content.clone(), 1);
    give(&mut sim, jar, 5, 41);
    give(&mut sim, jar, 1, 57);
    let mut ui = UiState {
        page: PageRef::from_id("bank"),
        ..UiState::default()
    };
    ui.bank.picked = Some(Holding::Stack(StackKey::common(jar)));
    let PageView::Bank(view) = page_view(&ui.page, &text, &sim, &ui) else {
        panic!("no bank");
    };
    let sheet = view.detail.unwrap_or_else(|| panic!("no sheet"));
    let best = sheet.facts.iter().find(|f| f.label == "Best quality");
    assert_eq!(best.map(|f| f.value.as_str()), Some("57.00"));
    let what = Holding::Stack(StackKey::common(jar));
    let asked = |count| {
        let sell = Command::Bank(BankCmd::Sell { what, count });
        asks::loss(&sim, &sell).is_some()
    };
    assert_eq!([1, 5, 6].map(asked), [false, false, true]);
}

/// What an hour's work makes is worth a little more with one ware than without, more with
/// a better one, and the ware is still there: `--nocapture` shows it.
#[test]
fn an_hour_with_wares_is_worth_a_little_more() {
    let (_, content, there) = game();
    if !there {
        return;
    }
    for id in ["make_vegetable_soup", "boil_nettle_salve", "alloy_steel"] {
        let Some((action, def)) = content.actions.find(id) else {
            panic!("no {id}");
        };
        let ware = def.ware.unwrap_or_else(|| panic!("{id}"));
        let hours = |ql: Option<u32>| {
            let mut sim = world(&content);
            if let Some(ql) = ql {
                give(&mut sim, ware, 1, ql);
            }
            let worth = |sim: &Sim| {
                let stacks = sim.world.bank.stacks.iter();
                let own = def.outputs.iter().map(|o| o.item).collect::<Vec<_>>();
                let made = stacks.filter(|(key, _)| own.contains(&key.item));
                let of = made.map(|(key, s)| {
                    let ql = Ql(u32::try_from(s.ql_sum / s.count.max(1)).unwrap_or(0));
                    rules::bank_cmd::sale_value(&sim.content, key.item, ql, s.count).0
                });
                of.sum::<u64>()
            };
            let before = worth(&sim);
            let start = Command::Start {
                action,
                target: None,
                until: Until::Forever,
            };
            assert!(sim.apply(&start).is_ok(), "{id}");
            for _ in 0..10 {
                let hour = Command::Advance { steps: 3_600 * 60 };
                assert!(sim.apply(&hour).is_ok());
            }
            assert_eq!(sim.world.bank.owns(ware), ql.is_some(), "{id}");
            (worth(&sim) - before) / 10
        };
        let none = hours(None);
        let with = [25, 50, 100].map(|ql| hours(Some(ql)));
        println!("{id}: {none} an hour, with one of 25, 50 and 100: {with:?}");
        assert!(none < with[0] && with.is_sorted(), "{id}: {none} {with:?}");
        assert!(with[2] < none * 13 / 10, "{id}: {none} {with:?}");
    }
}

/// Picking one looks at its own stacks, not at everything the bank holds.
#[test]
fn a_full_bank_makes_the_pick_no_slower() {
    let content = game().1;
    let Some((ware, _)) = content.items.iter().next() else {
        panic!("no items");
    };
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.stacks.clear();
    sim.world
        .bank
        .put(ware, Rarity::Common, 3, Ql(50 * Ql::SCALE));
    let time = |sim: &Sim| {
        let round = |_| {
            let began = Instant::now();
            for _ in 0..200 {
                assert!(
                    rules::work::ware::pick(&content, &sim.world.bank, black_box(ware)).is_some()
                );
            }
            began.elapsed()
        };
        let best = (0..20).map(round).min();
        best.unwrap_or_default().max(Duration::from_nanos(100))
    };
    let few = time(&sim);
    for n in 10_000..60_000 {
        sim.world.bank.put(ItemId(n), Rarity::Common, 1, Ql(10_000));
    }
    let many = time(&sim);
    // Looking at all of them takes thousands of times as long.
    assert!(many < few * 100, "{few:?}, then {many:?}");
}
