//! The Almanac over the whole game (ticket 0729): each thing has a page, no
//! row leads nowhere, whatever leads to a page is led back to, a dish to
//! discover is told by nothing, and prices are the bank's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::almanac::index::Tie;
use game::pages::almanac::{Almanac, Entry, Index, Page, Role, Row, links, prices};
use game::pages::gear_facts;
use game::skin::measure::Measure;
use game::skin::{Face, Look};
use game::text::Text;
use rules::allow::Taker;
use rules::bank_cmd::BankCmd;
use rules::content::kinds::action::Input;
use rules::content::kinds::creature::DmgKind;
use rules::content::kinds::item::ItemDef;
use rules::gear::Work;
use rules::ids::{AnimalId, TagId};
use rules::ranch::work::has;
use rules::ranch::{Animal, DEN};
use rules::rarity::sure;
use rules::roads::Laid;
use rules::state::{Rarity, StackKey, Until};
use rules::{
    ActionId, Command, Content, Holding, ItemId, Mult, Pts, Ql, Sim, bank_cmd, bundle, fires, mods,
};
use serde_json::Value;
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

#[path = "almanac/numbers.rs"]
mod numbers;
#[path = "almanac/worlds.rs"]
mod worlds;

use worlds::{fresh, game, learned};

/// Every row of `page`.
fn rows(page: &Page) -> Vec<&Row> {
    let recipes = page.recipes.iter().flat_map(|r| {
        let lists = r.gives.iter().chain([&r.materials]);
        r.needs.iter().chain(lists.flat_map(|s| &s.rows))
    });
    let lists = page.left.iter().chain(&page.sections);
    let lists = lists.flat_map(|s| &s.rows);
    recipes.chain(lists).collect()
}

/// Every text of `value`.
fn texts<'v>(value: &'v Value, out: &mut Vec<&'v str>) {
    match value {
        Value::String(text) => out.push(text),
        Value::Array(all) => all.iter().for_each(|v| texts(v, out)),
        Value::Object(all) => all.values().for_each(|v| texts(v, out)),
        _ => {}
    }
}

/// Every open page of `sim`'s Almanac.
fn pages(ctx: &Ctx<Data>, almanac: &Almanac, sim: &Sim) -> BTreeMap<Entry, Page> {
    let (text, fmt) = (Text::over(ctx, &sim.content.text), Fmt::of(ctx));
    let all = almanac.entries();
    let all = all.filter_map(|e| Some((e, almanac.page(sim, e, &text, &fmt)?)));
    all.collect()
}

/// What `item` is taken as: itself, its kinds and its kind of tool.
fn names_of(content: &Content, item: ItemId) -> BTreeSet<Entry> {
    let def = content.items.get(item);
    let mut out: BTreeSet<Entry> = def.tags.iter().map(|t| Entry::Kind(*t)).collect();
    out.insert(Entry::Item(item));
    out.extend(def.tool.as_ref().map(|t| Entry::Tool(t.kind)));
    out
}

#[test]
fn everything_has_a_page_and_no_row_leads_nowhere() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let mut wrong = Vec::new();
    for (world, sim) in [("fresh", fresh(content)), ("learned", learned(content))] {
        let pages = pages(&ctx, &almanac, &sim);
        for (item, def) in content.items.iter() {
            let entry = Entry::Item(item);
            if almanac.secret(&sim, entry) == pages.contains_key(&entry) {
                wrong.push(format!("{world}: {} has the wrong page", def.id));
            }
        }
        for entry in almanac.entries() {
            if almanac.secret(&sim, entry) == pages.contains_key(&entry) {
                wrong.push(format!("{world}: {entry:?} has the wrong page"));
            }
        }
        for page in pages.values() {
            for fact in &page.facts {
                let none = fact.value.is_empty() == fact.copper.is_none();
                if none || fact.label.is_empty() || fact.value.contains("almanac.") {
                    wrong.push(format!("{world}: {}: {fact:?}", page.name));
                }
            }
            for row in rows(page) {
                if !pages.contains_key(&row.leads) {
                    wrong.push(format!("{world}: {} to {}: nowhere", page.name, row.name));
                }
                if row.icon.id.is_empty() {
                    wrong.push(format!("{world}: {} has no icon", row.name));
                }
            }
            // A key in place of its text has dots and no space.
            let value = serde_json::to_value(page).unwrap_or_default();
            for name in [&value["name"], &value["about"], &value["sort"]] {
                let name = name.as_str().unwrap_or_default();
                if name.contains('.') && !name.contains(' ') {
                    wrong.push(format!("{world}: {name} has no text"));
                }
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "{}: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
}

/// A button isn't built from a cough: its page says who brings it (ticket 0770).
#[test]
fn what_patients_pay_in_has_sources_and_what_is_made_is_built() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    for (id, title, ways) in [
        ("carved_button", "almanac.sources", 7),
        ("wooden_comb", "almanac.sources", 4),
        ("pewter_mug", "almanac.sources", 5),
        ("silver_thimble", "almanac.sources", 2),
        ("bandage", "almanac.builds_from", 1),
    ] {
        let Some((item, _)) = content.items.find(id) else {
            assert!(!game::has_private_files(), "no {id}");
            continue;
        };
        let page = almanac.page(&sim, Entry::Item(item), &text, &fmt).unwrap();
        assert_eq!(page.recipes_title, text.get(title), "{id}");
        assert_eq!(page.recipes.len(), ways, "{id}");
    }
}

#[test]
fn a_page_never_repeats_its_items_name() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    for (entry, page) in pages(&ctx, &almanac, &sim) {
        if !matches!(entry, Entry::Item(_)) {
            continue;
        }
        let sells = page.sells.iter().flat_map(|s| &s.rows);
        for text in sells.flat_map(|r| [&r.method, &r.quality, &r.pays.words]) {
            assert!(!text.contains(&page.name), "{}: {text}", page.name);
        }
        for recipe in &page.recipes {
            assert_ne!(recipe.name, page.name);
        }
        // Not even as a thing of itself, but where it is measured by the others: a lump
        // isn't, whose list says what it gives other things.
        let lump = is_lump(content, entry);
        let measured = |key| key == METAL && !lump;
        for section in page.sections.iter().filter(|s| !measured(s.key)) {
            assert!(
                section.rows.iter().all(|r| r.leads != entry),
                "{}",
                page.name
            );
        }
    }
}

/// Whatever a page names of these leads back to it, by one name of its or
/// another: the page of an item, by its kinds too.
#[test]
fn every_kind_of_page_is_led_back_to() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let mut wrong = Vec::new();
    let mut told: BTreeSet<&str> = BTreeSet::new();
    for (entry, page) in &pages {
        if matches!(entry, Entry::Item(_) | Entry::Kind(_) | Entry::Tool(_)) {
            continue;
        }
        let mut own = BTreeSet::from([*entry]);
        // A crop goes by what it gives, a building by the work that builds it.
        if let Entry::Crop(crop) = entry {
            own.extend(names_of(content, content.crops.get(*crop).item));
        }
        if let Entry::Project(project) = entry {
            let builder = almanac.index.builders.get(project);
            own.extend(builder.map(|a| Entry::Recipe(*a)));
            // A grade goes by its station, and one that takes work over by the
            // station that work names.
            if let Some(station) = &content.projects.get(*project).station {
                own.insert(Entry::Project(station.of));
                let served = content.actions.iter().filter(|(_, a)| station.serves(a));
                own.extend(served.filter_map(|(_, a)| a.station.map(Entry::Project)));
            }
        }
        // Work goes by what it makes.
        if let Entry::Recipe(action) = entry {
            let def = content.actions.get(*action);
            own.extend(def.project.map(Entry::Project));
            own.extend(def.outputs.iter().map(|o| Entry::Item(o.item)));
        }
        for section in page.left.iter().chain(&page.sections) {
            told.insert(section.key);
            // What a place's creatures leave is theirs.
            if matches!(entry, Entry::Area(_)) && section.key == "almanac.drops" {
                continue;
            }
            for row in &section.rows {
                // Work that asks for some of another skill says so alone: that
                // skill's page has only its own.
                if let (Entry::Recipe(action), Entry::Skill(skill)) = (entry, row.leads)
                    && section.key == "almanac.requirements"
                    && content.actions.get(*action).skill != skill
                {
                    continue;
                }
                let to = &pages[&row.leads];
                let mut back: BTreeSet<Entry> = rows(to).iter().map(|r| r.leads).collect();
                back.extend(to.recipes.iter().map(|r| r.leads));
                if back.is_disjoint(&own) {
                    wrong.push(format!(
                        "{entry:?} {} {} to {}",
                        page.name, section.key, row.name
                    ));
                }
            }
        }
    }
    for key in [
        "next",
        "raises",
        "tools",
        "work",
        "crops",
        "drops",
        "butchering",
    ] {
        let there = told.contains(&*format!("almanac.{key}"));
        assert!(there || !game::has_private_files(), "{key}");
    }
    let n = wrong.len();
    assert!(n == 0, "{n}: {:#?}", &wrong[..n.min(40)]);
}

/// A skill's work goes by level, and what is next is what the player lacks.
#[test]
fn a_skills_work_goes_by_level() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let pages = pages(&ctx, &almanac, &fresh(content));
    for (skill, _) in content.skills.iter() {
        let page = &pages[&Entry::Skill(skill)];
        let level = |row: &Row| {
            let own = almanac.index.opens[&skill].iter();
            own.filter(|(_, e)| *e == row.leads).map(|(l, _)| *l).min()
        };
        let all = page.left.iter().chain(&page.sections);
        for section in all.filter(|s| ["almanac.work", "almanac.next"].contains(&s.key)) {
            let levels: Vec<_> = section.rows.iter().map(level).collect();
            assert!(levels.is_sorted(), "{}: {levels:?}", page.name);
        }
    }
}

#[test]
fn each_from_has_its_into_on_the_other_side() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let leads = |entry: Entry| -> BTreeSet<Entry> {
        rows(&pages[&entry]).iter().map(|r| r.leads).collect()
    };
    let mut wrong = Vec::new();
    for (item, def) in content.items.iter() {
        let page = &pages[&Entry::Item(item)];
        let own = names_of(content, item);
        for section in &page.sections {
            let both = ["almanac.builds_into", "almanac.uses", "almanac.sources"];
            if both.contains(&section.key) {
                for row in &section.rows {
                    if leads(row.leads).is_disjoint(&own) {
                        wrong.push(format!("{} to {}", def.id, row.name));
                    }
                }
            }
        }
        for recipe in &page.recipes {
            for row in &recipe.materials.rows {
                let back = leads(row.leads);
                // Of a thing made of itself the work is named.
                if !back.contains(&Entry::Item(item)) && !back.contains(&recipe.leads) {
                    wrong.push(format!("{} from {}", def.id, row.name));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{}: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
}

/// What the index says is what the rules do: each piece of work, and each
/// other taker of a kind.
#[test]
fn the_index_says_what_the_rules_take_and_give() {
    let ctx = game();
    let content = &*ctx.game.own;
    let index = Index::of(content);
    let takes = |by: Entry, what: Entry| {
        let own = index.into.get(&what).into_iter().flatten();
        own.into_iter().any(|need| need.at == by)
    };
    for (id, def) in content.actions.iter().filter(|(_, d)| Index::is_work(d)) {
        let by = Entry::Recipe(id);
        for input in &def.inputs {
            let what = match input {
                Input::Item { item, .. } => Entry::Item(*item),
                Input::Tag { tag, .. } => Entry::Kind(*tag),
            };
            assert!(takes(by, what), "{}", def.id);
        }
        for item in def.gives(content) {
            let from = index.from.get(&item).into_iter().flatten();
            assert!(from.into_iter().any(|g| g.at == by), "{}", def.id);
        }
        for tag in content.tags.ids() {
            let rule = Taker::Action(id).takes(content, tag);
            assert_eq!(rule, takes(by, Entry::Kind(tag)), "{}", def.id);
        }
    }
    let role = |tag: TagId, role: Role| {
        let own = index.into.get(&Entry::Kind(tag)).into_iter().flatten();
        own.into_iter().any(|need| need.role == role)
    };
    for tag in content.tags.ids() {
        let ground = [Taker::Plot, Taker::Pen].map(|t| t.takes(content, tag));
        assert_eq!(ground.contains(&true), role(tag, Role::Ground));
        assert_eq!(Taker::Compost.takes(content, tag), role(tag, Role::Compost));
        assert_eq!(Taker::Trough.takes(content, tag), role(tag, Role::Feed));
        assert_eq!(Taker::Bow.takes(content, tag), role(tag, Role::Arrow));
    }
    for (item, all) in &content.givers {
        let there = index.from.get(item).map_or(0, Vec::len);
        assert!(there > 0 || all.is_empty());
    }
}

#[test]
fn nothing_tells_of_a_dish_to_discover() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let mut sim = fresh(content);
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let secret: Vec<Entry> = almanac
        .entries()
        .filter(|e| almanac.secret(&sim, *e))
        .collect();
    assert!(!secret.is_empty() || !game::has_private_files());
    let name = |entry: &Entry| match entry {
        Entry::Item(id) => text.get(&format!("item.{}", content.items.get(*id).id)),
        Entry::Recipe(id) => text.get(&format!("action.{}", content.actions.get(*id).id)),
        other => panic!("{other:?} is no dish"),
    };
    let icon = |entry: &Entry| match entry {
        Entry::Item(id) => content.items.get(*id).icon.clone(),
        Entry::Recipe(id) => {
            let def = content.actions.get(*id);
            game::pages::action_icon_id(content, def).to_owned()
        }
        _ => String::new(),
    };
    // What another thing is called or looks like tells of that one.
    let known: Vec<Entry> = almanac
        .entries()
        .filter(|e| !almanac.secret(&sim, *e))
        .collect();
    let pages = pages(&ctx, &almanac, &sim);
    let open: BTreeSet<&str> = pages.values().map(|p| p.name.as_str()).collect();
    let icons: BTreeSet<&str> = pages.values().map(|p| p.icon.id.as_str()).collect();
    let names: Vec<String> = secret.iter().map(name).collect();
    let mut hidden: BTreeSet<String> = names.iter().cloned().collect();
    hidden.extend(secret.iter().map(icon).filter(|i| !icons.contains(&**i)));
    hidden.retain(|word| !open.contains(&**word));
    hidden.extend(secret.iter().map(|e| {
        let (kind, id) = e.parts();
        format!("{kind}:{id}")
    }));
    let clean = |value: &Value, at: &str| {
        let mut all = Vec::new();
        texts(value, &mut all);
        for text in all {
            assert!(!hidden.contains(text), "{at} tells of {text}");
        }
    };
    for page in pages.values() {
        clean(&serde_json::to_value(page).unwrap_or_default(), &page.name);
    }
    for entry in &secret {
        assert!(almanac.page(&sim, *entry, &text, &fmt).is_none());
    }
    // What takes an ingredient says how many there are, until all are learned.
    let counts = |pages: &BTreeMap<Entry, Page>| {
        let lists = pages.values().flat_map(|p| &p.sections);
        lists.filter(|s| !s.undiscovered.is_empty()).count()
    };
    assert!(counts(&pages) > 0 || !game::has_private_files());
    let all = learned(content);
    assert_eq!(counts(&self::pages(&ctx, &almanac, &all)), 0);
    // By its whole name, each word of it and the first letters of each.
    let mut queries: BTreeSet<String> = names.iter().cloned().collect();
    for word in names.iter().flat_map(|n| n.split_whitespace()) {
        queries.insert(word.to_owned());
        queries.insert(word.chars().take(3).collect());
    }
    for query in &queries {
        let found = almanac.search(&sim, query, usize::MAX, &text);
        assert!(found.iter().all(|r| known.contains(&r.leads)), "{query}");
        clean(&serde_json::to_value(&found).unwrap_or_default(), query);
    }
    // The dishes to discover are in the private files.
    if secret.is_empty() && !game::has_private_files() {
        return;
    }
    // Learned, it opens and is found.
    let Some(dish) = content.kitchen.hidden.iter().copied().find(|a| {
        let first = content.actions.get(*a).outputs.first();
        first.is_some_and(|o| secret.contains(&Entry::Item(o.item)))
    }) else {
        panic!("no dish");
    };
    sim.world.kitchen.learned.insert(dish);
    let item = Entry::Item(content.actions.get(dish).outputs[0].item);
    for entry in [item, Entry::Recipe(dish)] {
        assert!(almanac.page(&sim, entry, &text, &fmt).is_some());
        let found = almanac.search(&sim, &name(&entry), usize::MAX, &text);
        assert!(found.iter().any(|r| r.leads == entry));
    }
}

/// Work that can't be done without a fire names the logs the forge burns, and the
/// logs name the forge; no other work names a fuel it doesn't take.
#[test]
fn work_at_the_forge_names_its_fuel() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let Some(log) = fires::basic(content).map(Entry::Kind) else {
        panic!("no log");
    };
    let fuel = Text::over(&ctx, &content.text).get("almanac.role.fuel");
    let burns = |rows: &[Row]| rows.iter().any(|r| r.leads == log && r.note == fuel);
    let mut with = 0;
    for page in pages.values() {
        for recipe in &page.recipes {
            let Entry::Recipe(action) = recipe.leads else {
                panic!("{}", page.name);
            };
            let def = content.actions.get(action);
            assert_eq!(
                burns(&recipe.needs),
                fires::asks(content, def),
                "{}",
                def.id
            );
            with += usize::from(burns(&recipe.needs));
        }
    }
    assert!(with > 0);
    for (p, def) in content
        .projects
        .iter()
        .filter(|(p, _)| fires::needs(content, *p))
    {
        let uses = pages[&log].sections.iter();
        let mut uses = uses
            .filter(|s| s.key == "almanac.uses")
            .flat_map(|s| &s.rows);
        assert!(uses.any(|r| r.leads == Entry::Project(p)), "{}", def.id);
    }
}

/// Alike tools, which the bank counts, are each one more on the page.
#[test]
fn every_one_of_alike_tools_is_counted() {
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let almanac = Almanac::of(content);
    let tool = content.items.iter().find(|(_, def)| def.tool.is_some());
    let Some((item, _)) = tool else {
        panic!("no tool");
    };
    let (mut sim, _) = holding(content, item, (0, Ql(0)));
    sim.world.grant(content, item, 5, Ql(40 * Ql::SCALE));
    sim.world.bank.instances.gather(|_| false);
    assert_eq!(sim.world.bank.instances.of(item).count(), 1);
    let page = almanac.page(&sim, Entry::Item(item), &text, &fmt);
    let have = page.and_then(|page| page.have).map(|h| h.value);
    assert_eq!(have, Some("5".to_owned()));
}

/// A world that has `count` of `item` of quality `ql` and nothing else.
fn holding(content: &Arc<Content>, item: ItemId, (count, ql): (u64, Ql)) -> (Sim, StackKey) {
    let mut sim = fresh(content);
    sim.world.bank.slots = u16::MAX;
    sim.world.bank.stacks.clear();
    sim.world.bank.instances.clear();
    let rarity = sure::lies_as(content, item, Rarity::Common);
    let key = sim.world.bank.put(item, rarity, count, ql);
    (sim, key)
}

/// Lays every road there is, some of which better the prices.
fn pave(sim: &mut Sim) {
    for (road, def) in sim.content.roads.iter() {
        let stretches = def.stretches();
        let laid = Laid { stretches, part: 0 };
        sim.world.roads.laid.insert(road, laid);
    }
}

#[test]
fn the_prices_are_what_the_bank_pays() {
    let ctx = game();
    let content = &ctx.game.own;
    let fmt = Fmt::of(&ctx);
    let almanac = Almanac::of(content);
    let (mut sold, mut bundled) = (0, 0);
    let mut worlds = [learned(content), learned(content)];
    pave(&mut worlds[1]);
    assert!(mods::prices(content, &worlds[1].world) > Mult::ONE || !game::has_private_files());
    let both = worlds.iter().flat_map(|sim| {
        let pages = pages(&ctx, &almanac, sim);
        pages.into_iter().map(move |(e, page)| (sim, e, page))
    });
    for (world, entry, page) in both {
        let (Entry::Item(item), Some(sells)) = (entry, &page.sells) else {
            continue;
        };
        assert_eq!(sells.rows.is_empty(), !sells.none.is_empty());
        if !bank_cmd::sold(content, item) {
            assert!(sells.rows.is_empty(), "{}", page.name);
        }
        // With one held it is the size of theirs.
        let own = |r: &&prices::PriceRow| r.yours || prices::best(world, item).is_none();
        let sized = sells.rows.iter().filter(own).any(|r| r.bundle);
        assert_eq!(sells.bundle.is_some(), sized);
        if !content.items.get(item).stack {
            continue;
        }
        for row in &sells.rows {
            // One more than go: of what is in use the best stays.
            let units = (row.count + 1, Ql(row.ql));
            let (mut sim, key) = holding(content, item, units);
            sim.world.roads = world.world.roads.clone();
            let before = sim.world.coins.0;
            if row.bundle {
                let offer = bundle::offer(&sim, Holding::Stack(key));
                let Some(offer) = offer else {
                    panic!("{}: no bundle", page.name);
                };
                assert_eq!((offer.size, offer.most()), (row.count, 1), "{}", page.name);
                assert_eq!(offer.pays(&sim, 1).0, row.pays.copper, "{}", page.name);
                bundled += 1;
            } else {
                let sell = BankCmd::Sell {
                    what: Holding::Stack(key),
                    count: row.count,
                };
                let done = sim.apply(&Command::Bank(sell));
                assert!(done.is_ok(), "{}: {done:?}", page.name);
                assert_eq!(sim.world.coins.0 - before, row.pays.copper, "{}", page.name);
                sold += 1;
            }
            assert_eq!(row.pays.words, fmt.coins(row.pays.copper));
        }
    }
    assert!(
        (sold > 0 && bundled > 0) || !game::has_private_files(),
        "{sold} {bundled}"
    );
}

/// A sure material is always a Rare unit: its page has the price of one of those, sold by
/// itself, and no bundles.
#[test]
fn a_sure_material_is_priced_as_the_rare_unit_it_is() {
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let sures = content.items.iter().map(|(item, _)| item);
    let sures: Vec<_> = sures.filter(|item| sure::is_sure(content, *item)).collect();
    assert!(sures.len() == 3 || !game::has_private_files());
    for item in sures {
        let name = &content.items.get(item).id;
        let table = prices::sells(&fresh(content), item, &text, &fmt);
        let steps: Vec<_> = table.rows.iter().map(|r| r.ql / Ql::SCALE).collect();
        assert_eq!(steps, [20, 40, 60, 80, 100], "{name}");
        assert_eq!(table.bundle, None, "{name}");
        for row in &table.rows {
            assert_eq!((row.count, row.bundle), (1, false), "{name}");
            let (mut sim, key) = holding(content, item, (1, Ql(row.ql)));
            assert_eq!(key.rarity, Rarity::Rare, "{name}");
            let before = sim.world.coins.0;
            let what = Holding::Stack(key);
            let done = sim.apply(&Command::Bank(BankCmd::Sell { what, count: 1 }));
            assert!(done.is_ok(), "{name}: {done:?}");
            assert_eq!(sim.world.coins.0 - before, row.pays.copper, "{name}");
        }
    }
}

#[test]
fn the_row_of_the_players_own_quality_is_marked() {
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let almanac = Almanac::of(content);
    let Some((item, _)) = content.items.find("log_birch") else {
        panic!("no log");
    };
    let see = |sim: &Sim| {
        let page = almanac.page(sim, Entry::Item(item), &text, &fmt);
        page.unwrap_or_else(|| panic!("no page"))
    };
    let (sim, _) = holding(content, item, (7, Ql(57 * Ql::SCALE)));
    let page = see(&sim);
    assert_eq!(page.have.map(|h| h.value), Some("7".to_owned()));
    let rows = page.sells.map_or_default(|s| s.rows);
    let marked: BTreeSet<u32> = rows.iter().filter(|r| r.yours).map(|r| r.ql).collect();
    assert_eq!(marked, BTreeSet::from([57 * Ql::SCALE]));
    let (sim, _) = holding(content, item, (0, Ql(0)));
    let rows = see(&sim).sells.map_or_default(|s| s.rows);
    assert_ne!(rows, []);
}

/// A piece of armor names all the rest of it before anything else, and the first of any
/// item's go with it at least as closely as the next.
#[test]
fn related_items_go_together() {
    let ctx = game();
    let content = &ctx.game.own;
    let index = Index::of(content);
    let mut pieces = 0;
    for (item, def) in content.items.iter() {
        let related = index.related(content, item);
        let ties: Vec<Tie> = related
            .iter()
            .map(|other| index.tie(content, item, *other).unwrap())
            .collect();
        assert!(ties.is_sorted(), "{}: {ties:?}", def.id);
        assert!(!related.contains(&item), "{}", def.id);
        let armour = def.equip.as_ref().and_then(|e| e.armour.as_ref());
        let Some(set) = armour.and_then(|a| a.set.as_ref()) else {
            continue;
        };
        let rest = content.items.iter().filter(|(other, own)| {
            let own_set = own.equip.as_ref().and_then(|e| e.armour.as_ref());
            let own_set = own_set.and_then(|a| a.set.as_ref());
            *other != item && own_set == Some(set) && own.material == def.material
        });
        let rest: BTreeSet<ItemId> = rest.map(|(other, _)| other).collect();
        assert_eq!(rest.len(), 5, "{}", def.id);
        let first: BTreeSet<ItemId> = related.iter().take(rest.len()).copied().collect();
        assert_eq!(first, rest, "{}", def.id);
        pieces += 1;
    }
    // The rest is of the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(pieces > 0);
    let id = |name: &str| content.items.names.get(name).unwrap();
    let tie = |a, b| index.tie(content, id(a), id(b));
    assert_eq!(tie("leather_cap", "leather_boots"), Some(Tie::Set));
    assert_eq!(tie("dragonscale_jacket", "mail_shirt_sky_steel"), None);
    assert_eq!(tie("hatchet_steel", "hatchet_bronze"), Some(Tie::Family));
    assert_eq!(tie("bandage", "nettle_mitts"), None);
}

/// The list of what each metal gives a thing, and on a lump's page what its metal gives.
const METAL: &str = "almanac.metal_bonus";

/// Whether `entry` is a lump of a metal.
fn is_lump(content: &Content, entry: Entry) -> bool {
    let Entry::Item(item) = entry else {
        return false;
    };
    let mut tags = content.items.get(item).tags.iter();
    tags.any(|tag| content.tags.name(*tag) == "lump")
}

/// What the rows of the list `key` of `page` lead to, and what each says.
fn told(page: &Page, key: &str) -> Vec<(Entry, String)> {
    let all = page.sections.iter().filter(|s| s.key == key);
    let rows = all.flat_map(|s| &s.rows);
    rows.map(|r| (r.leads, r.note.clone())).collect()
}

/// By how many percent `item` is stronger than `iron`, by what each number of a weapon or
/// a piece of armor says; none for other things.
fn stronger(content: &Content, item: ItemId, iron: ItemId) -> Option<(&'static str, Vec<f64>)> {
    let all = |of: ItemId| {
        let equip = content.items.get(of).equip.as_ref()?;
        let (what, all) = match (&equip.weapon, &equip.armour) {
            (Some(weapon), _) => ("damage", vec![weapon.damage.0.0, weapon.damage.1.0]),
            (_, Some(armour)) => ("protection", armour.reduce.values().map(|m| m.0).collect()),
            _ => return None,
        };
        Some((what, all.into_iter().map(f64::from)))
    };
    let ((what, own), (_, iron)) = (all(item)?, all(iron)?);
    let shares = own.zip(iron).map(|(own, iron)| 100.0 * own / iron - 100.0);
    Some((what, shares.collect()))
}

/// The page of a tool, a part of one, a weapon or a piece of armor says what each metal gives
/// it (ticket 0740), its own first; a lump's says it of each kind of thing.
#[test]
fn what_each_metal_gives_is_told() {
    // The metals but iron are in the private files.
    if !game::has_private_files() {
        return;
    }
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let pages = pages(&ctx, &Almanac::of(content), &fresh(content));
    let id = |name: &str| content.items.names.get(name).unwrap();
    let list = |name: &str| told(&pages[&Entry::Item(id(name))], METAL);
    let metals = ["iron", "bronze", "steel", "folded_steel", "sky_steel"];

    // A weapon and a piece of armor: against the iron one, by every number it has.
    // Mail isn't made of bronze.
    for (kind, metals) in [
        ("bludgeon", &metals[..]),
        ("longsword", &metals[..]),
        ("dagger", &metals[..]),
        ("banded_cap", &metals[..3]),
        (
            "mail_shirt",
            &["iron", "steel", "folded_steel", "sky_steel"],
        ),
    ] {
        let of = |metal: &str| id(&format!("{kind}_{metal}"));
        let iron = of("iron");
        let lines = list(&format!("{kind}_iron"));
        let there = lines.iter().map(|(leads, _)| *leads);
        assert!(
            there.eq(metals.iter().map(|m| Entry::Item(of(m)))),
            "{kind}: {lines:?}"
        );
        for (leads, line) in lines {
            let Entry::Item(item) = leads else {
                panic!("{kind}: {leads:?}");
            };
            let (what, shares) = stronger(content, item, iron).unwrap();
            if item == iron {
                assert_eq!(line, "No bonus", "{kind}");
                continue;
            }
            let (by, rest) = line.split_once("% ").unwrap();
            let by: f64 = by.parse().unwrap();
            let by = match rest.split_once(' ').unwrap() {
                ("more", of) if of == what => by,
                ("less", of) if of == what => -by,
                _ => panic!("{kind}: {line}"),
            };
            // The content's numbers are rounded themselves.
            let near = shares.iter().all(|share| (share - by).abs() < 1.0);
            assert!(near, "{kind}: {line}, {shares:?}");
        }
    }

    // A trap: by what it does, of whatever quality.
    for (kind, steel, sky) in [
        ("spike_trap", "17% stronger", "33% stronger"),
        ("jaw_trap", "37% stronger", "100% stronger"),
        ("net_trap", "20% stronger", "40% stronger"),
    ] {
        let of = |metal: &str| Entry::Item(id(&format!("{kind}_{metal}")));
        let all = [("iron", "No bonus"), ("steel", steel), ("sky_steel", sky)];
        let all = all.map(|(metal, line)| (of(metal), line.to_owned()));
        assert_eq!(list(&format!("{kind}_iron")), all);
    }

    // A tool, and a part of one: the line of the bank.
    for kind in ["hatchet", "hatchet_head", "pickaxe"] {
        let lines = list(&format!("{kind}_steel"));
        assert_eq!(lines[0].0, Entry::Item(id(&format!("{kind}_steel"))));
        assert_eq!(lines.len(), 6, "{kind}: {lines:?}");
        for (leads, line) in lines {
            let Entry::Item(item) = leads else {
                panic!("{kind}: {leads:?}");
            };
            let tool = gear_facts::tool_of(content, item).unwrap_or(item);
            let bank = gear_facts::metal_line(content, tool, Work::All, &text, &fmt);
            let iron = content.items.get(item).id == kind;
            assert_eq!(bank.is_none(), iron, "{line}");
            assert_eq!(line, bank.unwrap_or_else(|| "No bonus".to_owned()));
        }
    }
}

/// Over all pages: the thing's own row is the first, no list says the same of all, and
/// nothing on it is among the related items. A lump's page says of each kind of thing what
/// the page of every such thing says.
#[test]
fn a_metal_gives_the_same_wherever_it_is_told() {
    let ctx = game();
    let content = &ctx.game.own;
    let pages = pages(&ctx, &Almanac::of(content), &fresh(content));
    let (mut lists, mut lumps, mut said) = (0, 0, BTreeMap::new());
    for (entry, page) in &pages {
        // One list of it on a page, under one heading.
        let headed = page.sections.iter().filter(|s| s.key == METAL).count();
        assert!(headed <= 1, "{}: {headed}", page.name);
        if is_lump(content, *entry) {
            continue;
        }
        let lines = told(page, METAL);
        let Some((first, line)) = lines.first() else {
            continue;
        };
        lists += 1;
        assert_eq!(first, entry, "{}", page.name);
        let differ = lines.iter().any(|(_, other)| other != line);
        assert!(differ, "{}: {lines:?}", page.name);
        let related = told(page, "almanac.related");
        let twice = related
            .iter()
            .find(|(e, _)| lines.iter().any(|l| l.0 == *e));
        assert_eq!(twice, None, "{}", page.name);
        said.insert(*entry, line.clone());
    }
    for (entry, page) in pages.iter().filter(|(e, _)| is_lump(content, **e)) {
        let rows = page.sections.iter().filter(|s| s.key == METAL);
        for row in rows.flat_map(|s| &s.rows) {
            lumps += 1;
            let (Entry::Item(lump), Entry::Item(first)) = (*entry, row.leads) else {
                panic!("{}: {:?}", page.name, row.leads);
            };
            let [lump, first] = [lump, first].map(|i| content.items.get(i));
            let kind = |def: &ItemDef| {
                let weapon = def.equip.as_ref().and_then(|e| e.weapon.as_ref());
                let crushes = weapon.map(|w| w.kind == DmgKind::Crush);
                let trap = def.trap.map(|trap| std::mem::discriminant(&trap));
                (
                    def.tool.is_some(),
                    crushes.filter(|_| def.tool.is_none()),
                    trap,
                )
            };
            let own = said.iter().filter(|(of, _)| match of {
                Entry::Item(of) => {
                    let def = content.items.get(*of);
                    let part = def.tool.is_none() && def.equip.is_none() && def.trap.is_none();
                    !part && def.material == lump.material && kind(def) == kind(first)
                }
                _ => false,
            });
            let own: BTreeSet<&String> = own.map(|(_, line)| line).collect();
            // With one metal alone no page of a thing tells of it.
            if own.is_empty() && !game::has_private_files() {
                continue;
            }
            assert_eq!(
                own,
                BTreeSet::from([&row.note]),
                "{} {}",
                page.name,
                row.name
            );
        }
    }
    // The rest is of the private files' things.
    if !game::has_private_files() {
        return;
    }
    assert!(lists > 100 && lumps > 15, "{lists} {lumps}");
    let id = |name: &str| Entry::Item(content.items.names.get(name).unwrap());
    let kinds = |name| -> Vec<&str> {
        let lists = pages[&id(name)].sections.iter();
        let mut lists = lists.filter(|s| s.key == METAL);
        lists
            .next()
            .map_or_default(|s| s.rows.iter().map(|r| &*r.name).collect())
    };
    let traps = ["Spike Traps", "Jaw Traps", "Net Traps"];
    let all = [&["Tools", "Blades", "Hammers", "Armor"][..], &traps].concat();
    assert_eq!(kinds("lump_sky_steel"), all);
    assert_eq!(kinds("lump_hard_silver"), ["Tools"]);
    assert_eq!(kinds("lump_gold"), [""; 0]);
    // Of one material, or no stronger in any: a shield blocks the same in all metals.
    for one in ["nails", "hedge_bow", "leather_cap", "heater_steel"] {
        assert_eq!(told(&pages[&id(one)], METAL), [], "{one}");
    }
}

/// A skill's own page has only its own work, and says of what waits the level
/// alone.
#[test]
fn a_skills_page_is_of_its_own_work() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let pages = pages(&ctx, &almanac, &fresh(content));
    for (skill, def) in content.skills.iter() {
        let page = &pages[&Entry::Skill(skill)];
        for row in rows(page) {
            assert!(
                !row.locked.contains(&page.name),
                "{}: {} {}",
                page.name,
                row.name,
                row.locked
            );
            if let Entry::Recipe(action) = row.leads {
                let of = content.actions.get(action).skill;
                assert_eq!(of, skill, "{}: {}", def.id, row.name);
            }
        }
    }
}

/// An animal's page lists the work the rules let the player do with some of
/// them, and no other; the work's page leads back.
#[test]
fn an_animals_work_is_what_the_rules_do_with_it() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let pages = pages(&ctx, &almanac, &fresh(content));
    for (species, def) in content.species.iter() {
        let mut sim = fresh(content);
        let home = if def.beast.is_some() { DEN } else { 0 };
        for id in 0..2 {
            let animal = Animal {
                home,
                female: id == 0,
                ..Animal::beast(species, 50)
            };
            sim.world.ranch.animals.insert(AnimalId(id), animal);
        }
        let done = content.actions.iter().filter(|(_, d)| {
            let herd = d.herd.as_ref().filter(|h| !h.rounds && h.tames.is_none());
            herd.is_some_and(|h| has(content, &sim.world, h).0 > 0)
        });
        let done: BTreeSet<Entry> = done.map(|(id, _)| Entry::Recipe(id)).collect();
        let page = &pages[&Entry::Animal(species)];
        let work = page.sections.iter().filter(|s| s.key == "almanac.work");
        let told: BTreeSet<Entry> = work.flat_map(|s| &s.rows).map(|r| r.leads).collect();
        assert_eq!(told, done, "{}", def.id);
        for work in told {
            let mut back = rows(&pages[&work]).into_iter();
            assert!(back.any(|r| r.leads == Entry::Animal(species)), "{work:?}");
        }
    }
}

/// No time has an empty second unit, and no line is a number alone, however
/// wide a row is.
#[test]
fn no_number_stands_alone_on_a_line() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let look = Look::of(&ctx);
    let measure = Measure::new(look.letters(), (8, 16));
    let pages = pages(&ctx, &almanac, &fresh(content));
    let mut seen = BTreeSet::new();
    for page in pages.values() {
        let value = serde_json::to_value(page).unwrap_or_else(|e| panic!("{e}"));
        let mut all = Vec::new();
        texts(&value, &mut all);
        seen.extend(all.into_iter().map(ToOwned::to_owned));
    }
    for words in seen.iter().filter(|w| w.contains(' ')) {
        assert!(!words.contains(" 00"), "{words}");
        for wide in (150..240).step_by(6) {
            let lines = measure.lines_kept(Face::Note, words, wide);
            assert_eq!(lines.join(" "), *words);
            for line in lines.iter().skip(1) {
                let alone = !line.contains(char::is_alphabetic);
                assert!(!alone, "{wide}: {lines:?}");
            }
        }
    }
}

/// The books on the pictures (ticket 0734): over all items and all work, a
/// book leads to a page there is, and there is none on a dish to discover.
#[test]
fn a_book_leads_to_a_page_and_never_to_a_dish_to_discover() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let open: BTreeSet<Entry> = almanac.entries().collect();
    // The first of the hidden recipes known, and one more on each step.
    let mut some = fresh(content);
    let half = content.kitchen.hidden.iter().copied().step_by(2);
    some.world.kitchen.learned.extend(half);
    for sim in [fresh(content), some, learned(content)] {
        for (id, _) in content.items.iter() {
            let own = Entry::Item(id);
            let book = (!almanac.secret(&sim, own)).then_some(own);
            assert_eq!(links::item(&sim, id), book);
        }
        for (id, def) in content.actions.iter() {
            let Some(book) = links::work(&sim, id) else {
                let secret = almanac.secret(&sim, Entry::Recipe(id));
                assert!(secret || !Index::is_work(def), "{}", def.id);
                continue;
            };
            assert!(open.contains(&book), "{}", def.id);
            assert!(!almanac.secret(&sim, book), "{}", def.id);
        }
    }
}
