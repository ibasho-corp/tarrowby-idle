//! The smith's tools in every metal, with the game's own content (tickets 0665
//! and 0666): each kind is made in all of them, with a name, a picture and a
//! price of its own, and a better metal is worth having in the work it is for.

#![expect(
    clippy::print_stdout,
    reason = "`--nocapture` shows what each metal brings beside iron"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::Data;
use game::text::Text;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::material::MaterialClass;
use rules::content::kinds::shop::Give;
use rules::gear::metal;
use rules::state::Until;
use rules::{Command, Content, ItemId, Pts, Ql, Sim, bank_cmd, save};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};
use shuyi::prelude::Ctx;

/// The metals after iron, the poorest first.
const METALS: [&str; 5] = [
    "bronze",
    "steel",
    "hard_silver",
    "black_bronze",
    "sky_steel",
];

/// What a smith makes of iron as a tool: the ids a save of any age has.
const IRON: [&str; 15] = [
    "hammer",
    "carving_knife",
    "saw",
    "hatchet",
    "sickle",
    "pickaxe",
    "shovel",
    "scythe",
    "needle",
    "file",
    "stone_chisel",
    "frying_pan",
    "flat_iron",
    "fishing_spear",
    "cooking_pot",
];

/// What of them is fitted to a shaft or a handle.
const HEADS: [&str; 8] = [
    "hammer_head",
    "carving_knife_blade",
    "saw_blade",
    "hatchet_head",
    "sickle_blade",
    "pickaxe_head",
    "shovel_blade",
    "scythe_blade",
];

/// The game, and whether it has the smith's tools: they are in the private
/// files, and without these there is nothing here to test.
fn game() -> (Ctx<Data>, Arc<Content>, bool) {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = ctx.game.own.clone();
    let there = content.items.find("hatchet_steel").is_some();
    (ctx, content, there)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| panic!("no {what}"))
}

fn item(content: &Content, id: &str) -> ItemId {
    there(content.items.find(id), id).0
}

/// The action that makes `item`, the smith's.
fn maker(content: &Content, item: ItemId) -> &ActionDef {
    let smith = there(content.skills.find("blacksmithing"), "smith").0;
    let mut all = content.actions.iter().map(|(_, def)| def);
    let made = all.find(|d| d.skill == smith && d.outputs.iter().any(|o| o.item == item));
    there(made, &content.items.get(item).id)
}

/// The level of its own skill `def` opens at.
fn opens(def: &ActionDef) -> u32 {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, level) if *skill == def.skill => Some(level.0 / Pts::SCALE),
        _ => None,
    });
    own.max().unwrap_or(0)
}

/// Every tool of the smith's metals, and what each is a part of.
fn metal_tools(content: &Content) -> Vec<ItemId> {
    let ids = METALS
        .iter()
        .flat_map(|m| IRON.iter().map(move |t| format!("{t}_{m}")));
    ids.map(|id| item(content, &id)).collect()
}

/// Every tool made of a metal is of iron, or its metal gives it something; and
/// every kind that is made in one of the metals is made in them all.
#[test]
fn a_kind_of_tool_is_made_in_every_metal() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let mut kinds: BTreeMap<_, BTreeSet<&str>> = BTreeMap::new();
    for (item, def) in content.items.iter() {
        let (Some(tool), Some(material)) = (&def.tool, def.material) else {
            continue;
        };
        let of = content.materials.get(material);
        if of.class != MaterialClass::Metal {
            continue;
        }
        let gives = metal::metal(&content, item).is_some();
        assert_eq!(gives, of.id != "iron", "{} of {}", def.id, of.id);
        kinds.entry(tool.kind).or_default().insert(&of.id);
    }
    assert_eq!(kinds.len(), IRON.len());
    let all: BTreeSet<&str> = METALS.into_iter().chain(["iron"]).collect();
    for (kind, metals) in kinds {
        assert_eq!(metals, all, "{}", content.tool_kinds.name(kind));
    }
}

/// Each has its metal in its name and a picture and a sign of its own; so has
/// each head and blade. Every kind of tool has a name with no metal in it.
#[test]
fn each_tool_has_a_name_and_a_picture_of_its_own() {
    let (ctx, content, there_is) = game();
    let text = Text::over(&ctx, &content.text);
    for kind in content.tool_kinds.ids() {
        let key = format!("tool.{}", content.tool_kinds.name(kind));
        let name = there(text.find(&key), &key);
        assert!(!name.starts_with("Iron"), "{key}: {name}");
    }
    if !there_is {
        return;
    }
    let skin = game::skin::of(&ctx.game);
    let mut names = BTreeSet::new();
    let mut seen = 0;
    for (_, def) in content.items.iter() {
        let made = def.material.map(|m| content.materials.get(m));
        let Some(made) = made.filter(|m| METALS.contains(&m.id.as_str()) || m.id == "iron") else {
            continue;
        };
        let part = content.tags.get("tool_head");
        if def.tool.is_none() && !part.is_some_and(|t| def.tags.contains(&t)) {
            continue;
        }
        seen += u32::from(made.id != "iron");
        let name = text.get(&format!("item.{}", def.id));
        let metal = text.get(&format!("material.{}", made.id));
        // A flat iron is of iron as it is.
        let told = name.to_lowercase().contains(&metal.to_lowercase());
        assert!(told, "{}: {name}, of {metal}", def.id);
        assert!(names.insert(name.clone()), "two are called {name}");
        assert_eq!(def.icon, format!("item.{}", def.id));
        let drawn = skin.art().is_none() || skin.picture_of(&def.icon).is_some();
        assert!(drawn, "no picture: {}", def.icon);
    }
    assert_eq!(seen, 23 * 5);
}

/// It opens after the iron one, each metal after the one before it, and what a
/// miss loses is never the only one that went in.
#[test]
fn a_better_metal_opens_later() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    for tool in IRON.into_iter().chain(HEADS) {
        let mut last = opens(maker(&content, item(&content, tool)));
        for metal in METALS {
            let def = maker(&content, item(&content, &format!("{tool}_{metal}")));
            assert!(opens(def) > last, "{} at {}", def.id, opens(def));
            last = opens(def);
            for input in &def.inputs {
                let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
                let miss = def.fail_consumes.apply(u64::from(*count));
                assert!(def.never_fails || miss < u64::from(*count), "{}", def.id);
            }
        }
        assert!(last <= 90, "{tool}: {last}");
    }
}

/// What `item` is made of is worth, down to the lumps and the shaft.
fn cost(content: &Content, item: ItemId) -> u64 {
    let value = |item: ItemId| content.items.get(item).value.0;
    let head = there(content.tags.get("tool_head"), "tool_head");
    let of = maker(content, item).inputs.iter().map(|input| match input {
        Input::Item { item, count, .. } => {
            let made = content.items.get(*item).tags.contains(&head);
            let each = if made {
                cost(content, *item)
            } else {
                value(*item)
            };
            each * u64::from(*count)
        }
        Input::Tag { tag, count, .. } => {
            let fits = content.items_with_tag[tag].iter();
            fits.map(|&i| value(i)).min().unwrap_or(0) * u64::from(*count)
        }
    });
    of.sum()
}

/// A tool is worth more than its lumps, by its work and no more, and no shop has
/// one: making one is no waste, and there is no loop in it.
#[test]
fn a_tool_is_worth_what_went_in_and_its_work() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let sold = |tool: ItemId| {
        let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
        offers.any(|o| matches!(o.give, Give::Item { item, .. } if item == tool))
    };
    for tool in metal_tools(&content) {
        let def = content.items.get(tool);
        let (id, is, of) = (&def.id, def.value.0, cost(&content, tool));
        assert!(is > of, "{id}: {is} of {of}");
        assert!(is <= of * 5, "{id}: {is} of {of}");
        assert!(!sold(tool), "{id} is sold by a shop");
    }
}

/// A world with one `id` of quality 40 in its bank and every skill at `level`.
fn with(content: &Arc<Content>, id: &str, level: u32) -> Sim {
    let mut sim = Sim::new(content.clone(), 7);
    for points in &mut sim.world.skills {
        *points = Pts::points(level);
    }
    sim.world.bank.instances.clear();
    sim.world.bank.stacks.clear();
    sim.world.equipped.clear();
    sim.world.bank.slots = 900;
    let content = sim.content.clone();
    let tool = item(&content, id);
    sim.world.grant(&content, tool, 1, Ql(40 * Ql::SCALE));
    sim
}

/// What 20 hours of felling with `id` bring at `level`: what the logs sell for,
/// how many there are, and the quality the hatchet has left.
fn felled(content: &Arc<Content>, id: &str, level: u32) -> (u64, u64, Ql) {
    let mut sim = with(content, id, level);
    let felling = there(content.tool_kinds.get("felling"), "felling");
    let open = content.actions.iter().filter(|(action, d)| {
        let own = d.tool.as_ref().is_some_and(|t| t.kind == felling);
        own && d.kind == ActionKind::Gather && sim.unlocked(*action)
    });
    let best = open.max_by_key(|(_, d)| opens(d));
    let action = there(best, "tree").0;
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..20 {
        let hour = Command::Advance { steps: 216_000 };
        sim.apply(&hour).unwrap_or_else(|e| panic!("{e:?}"));
    }
    let stacks = sim.world.bank.stacks.iter();
    let sold = stacks.clone();
    let sold = sold.map(|(key, s)| bank_cmd::sale_value(content, key.item, s.ql(), s.count).0);
    let left = sim.world.bank.instances.values().map(|i| i.ql).min();
    (
        sold.sum(),
        stacks.map(|(_, s)| s.count).sum(),
        left.unwrap_or(Ql::ZERO),
    )
}

/// At the level a hatchet of a metal opens, a day's felling with it is better
/// than with the iron one, in what its metal is for.
#[test]
fn a_better_metal_is_worth_having_when_it_opens() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    for metal in METALS {
        let id = format!("hatchet_{metal}");
        let level = opens(maker(
            &content,
            item(&content, &format!("hatchet_head_{metal}")),
        ));
        let iron = felled(&content, "hatchet", level);
        let ours = felled(&content, &id, level);
        let more = ours.0 * 1_000 / iron.0.max(1);
        println!(
            "{id} at {level}: sells {} for iron's {}, {more}/1000",
            ours.0, iron.0
        );
        assert!(more > 1_000, "{id}: {ours:?}, iron {iron:?}");
        if metal == "bronze" || metal == "sky_steel" {
            assert!(ours.2 > iron.2, "{id} wears: {ours:?}, iron {iron:?}");
        }
    }
}

/// A save from before the metals has its iron tools as they were: the same
/// ids, with nothing from their metal.
#[test]
fn an_iron_tool_in_a_save_stays_what_it_was() {
    let (_, content, there_is) = game();
    for tool in IRON {
        let Some((id, def)) = content.items.find(tool) else {
            assert!(!there_is, "{tool} is gone");
            continue;
        };
        assert!(metal::metal(&content, id).is_none(), "{}", def.id);
        assert!(def.tool.is_some(), "{}", def.id);
        let sim = with(&content, tool, 30);
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let saved = save::to_text(&sim, &made, &save::SaveMeta::default());
        assert!(saved.contains(&format!("\"{tool}\"")), "{tool}");
        let back = save::from_text(content.clone(), &saved);
        let (back, _, notes) = back.unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(notes, save::LoadNotes::default());
        let held = there(back.world.bank.instances.values().next(), tool);
        assert_eq!(held.item, id);
        assert_eq!(metal::tool_rank(&content, held), Ql(40 * Ql::SCALE));
    }
}
