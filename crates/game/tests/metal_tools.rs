//! The smith's tools in every metal, with the game's own content (tickets 0665
//! and 0666): each kind is made in all that do something for it, with a name, a
//! picture and a price of its own, and a better metal is worth having in the work
//! it is for.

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
use rules::gear::{ToolPick, metal};
use rules::in_use::{self, InUse, Role, works_with};
use rules::settings::SettingCmd;
use rules::state::{ImproveStep, Until};
use rules::work::Plan;
use rules::{Chance, Command, Content, Holding, InstanceId, ItemId, Pts, Ql, Sim, bank_cmd, save};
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

/// Whether `tool` is made of `metal`: all but the flat iron of black bronze, which
/// would do nothing (ticket 0695).
fn made_of(tool: &str, metal: &str) -> bool {
    (tool, metal) != ("flat_iron", "black_bronze")
}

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
    let all = METALS.iter().flat_map(|m| IRON.iter().map(move |t| (t, m)));
    let made = all.filter(|(t, m)| made_of(t, m));
    made.map(|(t, m)| item(content, &format!("{t}_{m}")))
        .collect()
}

/// Every tool made of a metal is of iron, or its metal gives it something; and
/// every kind that is made in one of the metals is made in all that do something.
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
    for (kind, metals) in kinds {
        let kind = content.tool_kinds.name(kind);
        let all = METALS.into_iter().chain(["iron"]);
        let all: BTreeSet<&str> = all.filter(|m| made_of(kind, m)).collect();
        assert_eq!(metals, all, "{kind}");
    }
}

/// No tool is made in a metal that does nothing for any of its work.
#[test]
fn each_metal_helps_some_work_of_its_tool() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let mut idle = Vec::new();
    for (item, def) in content.items.iter() {
        let Some(tool) = &def.tool else { continue };
        if metal::metal(&content, item).is_none() {
            continue;
        }
        let skills = in_use::works(&content, &Role::Tool(tool.kind));
        let mut works = content.actions.iter().filter(|(action, d)| {
            let upgrades = d.kind == ActionKind::Improve && skills.contains(&d.skill);
            upgrades || works_with(&content, *action, tool.kind)
        });
        if !works.any(|(action, _)| metal::helps(&content, item, action)) {
            idle.push(&def.id);
        }
    }
    assert!(idle.is_empty(), "{idle:?} do nothing");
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
    assert_eq!(seen, 23 * 5 - 1);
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
        for metal in METALS.into_iter().filter(|m| made_of(tool, m)) {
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

/// The highest level any skill needs to have made each item, by the easiest way to
/// it: what makes it, all that uses, and the station it is made at, down to the ores.
/// What only luck brings counts as no way.
fn levels(content: &Arc<Content>) -> BTreeMap<ItemId, u32> {
    let new = Sim::new(content.clone(), 1);
    let own = |def: &ActionDef| {
        let asks = def.requires.iter().filter_map(|r| match r {
            Req::Skill(_, level) => Some(level.0 / Pts::SCALE),
            _ => None,
        });
        asks.max().unwrap_or(0)
    };
    let built = |at| {
        let builds = content.actions.iter().map(|(_, def)| def).filter(|def| {
            let station = def
                .project
                .and_then(|p| content.projects.get(p).station.as_ref());
            station.is_some_and(|s| s.of == at)
        });
        builds.map(own).min()
    };
    let mut of: BTreeMap<ItemId, u32> = BTreeMap::new();
    loop {
        let before = of.clone();
        for (_, def) in content.actions.iter() {
            let uses = def.inputs.iter().map(|input| match input {
                Input::Item { item, .. } => before.get(item).copied(),
                Input::Tag { tag, .. } => {
                    let fits = content.items_with_tag.get(tag).into_iter().flatten();
                    fits.filter_map(|i| before.get(i)).min().copied()
                }
            });
            let Some(uses) = uses.collect::<Option<Vec<u32>>>() else {
                continue;
            };
            let at = match def.station.filter(|&at| !new.has_station(at)) {
                Some(at) => built(at),
                None => Some(0),
            };
            let Some(at) = at else { continue };
            let needs = uses.into_iter().fold(own(def).max(at), u32::max);
            for out in def.outputs.iter().filter(|o| o.count.0 > 0) {
                let least = of.entry(out.item).or_insert(needs);
                *least = needs.min(*least);
            }
        }
        if of == before {
            return of;
        }
    }
}

/// No tool of a metal opens before the metal can be made, from the ores up, and all
/// else that goes into it: whoever has every skill at the tool's level can make it.
/// And the metals come one after the other.
#[test]
fn a_tool_opens_once_its_metal_can_be_made() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let levels = levels(&content);
    let mut early = Vec::new();
    let mut last = 0;
    for metal in METALS {
        let lump = levels[&item(&content, &format!("lump_{metal}"))];
        let of = IRON.iter().chain(&HEADS);
        let of = of.filter(|tool| made_of(tool, metal));
        let made = of.map(|tool| maker(&content, item(&content, &format!("{tool}_{metal}"))));
        let mut first = u32::MAX;
        for def in made {
            first = first.min(opens(def));
            let needs = levels[&def.outputs[0].item];
            if needs > opens(def) {
                early.push(format!("{} at {}, needs {needs}", def.id, opens(def)));
            }
        }
        println!("{metal}: a lump at {lump}, the first tool at {first}");
        if first <= last {
            early.push(format!("{metal} at {first}, the metal before it at {last}"));
        }
        last = first;
    }
    assert!(early.is_empty(), "{early:#?}");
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
    felled_at(content, id, level, Ql(40 * Ql::SCALE))
}

/// The same with a hatchet of quality `ql`.
fn felled_at(content: &Arc<Content>, id: &str, level: u32, ql: Ql) -> (u64, u64, Ql) {
    let mut sim = with(content, id, level);
    for held in sim.world.bank.instances.values_mut() {
        (held.ql, held.best) = (ql, ql);
    }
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

/// The kinds of work a tool does, as the table of what an hour brings has them.
const WORK: [&str; 6] = [
    "gather, easy",
    "gather, hard",
    "a stack, easy",
    "a stack, hard",
    "one thing, easy",
    "one thing, hard",
];

/// What a sum of money in it is, for a share.
fn copper(coins: u64) -> f64 {
    f64::from(u32::try_from(coins).unwrap_or(u32::MAX))
}

/// What a moment of `plan` brings: what comes of an attempt sells for, by the time
/// it takes with that of what it uses up. All it uses is made by the same hands, in
/// as long as the work itself takes with the `iron` tool.
fn brings(content: &Content, plan: &Plan, iron: &Plan) -> f64 {
    let def = content.actions.get(plan.action);
    let share = |chance: Chance| f64::from(chance.0) / f64::from(Chance::ONE.0);
    let ql = Ql(u32::midpoint(plan.ql.0.0, plan.ql.1.0));
    let sells = def.outputs.iter().map(|out| {
        let many = copper(bank_cmd::sale_value(content, out.item, ql, 1_000).0) / 1_000.0;
        many * f64::from(out.count.0 + out.count.1) / 2.0 * share(out.chance)
    });
    let sells = sells.sum::<f64>() * share(plan.chance) * (1.0 + share(plan.double));
    // The share of its materials an attempt uses up.
    let uses = |plan: &Plan| {
        let (mut all, mut lost) = (0, 0);
        for input in &def.inputs {
            let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
            all += u64::from(*count);
            lost += def.fail_consumes.apply(u64::from(*count));
        }
        let hit = share(plan.chance);
        hit * (1.0 - share(plan.refund)) + (1.0 - hit) * copper(lost) / copper(all.max(1))
    };
    let own = f64::from(plan.steps);
    let materials = if def.inputs.is_empty() {
        0.0
    } else {
        f64::from(iron.steps) * uses(plan) / uses(iron)
    };
    sells / (own + materials)
}

/// By kind of work, how much more an hour brings with a tool of each metal than with
/// the iron one of its quality, in percent: over all the work of the last 25 levels
/// that such tools do and something comes of.
fn table(content: &Arc<Content>, level: u32, ql: u32) -> BTreeMap<usize, [f64; 5]> {
    let mut all: BTreeMap<usize, (u32, [f64; 5])> = BTreeMap::new();
    for plain in IRON {
        let world = |id: &str| {
            let mut sim = with(content, id, level);
            sim.world.bank.slots = 20_000;
            for held in sim.world.bank.instances.values_mut() {
                held.ql = Ql(ql * Ql::SCALE);
                held.best = held.ql;
            }
            for (item, def) in content.items.iter().filter(|(_, d)| d.stack) {
                sim.world.grant(content, item, 500, Ql(ql * Ql::SCALE));
                assert!(def.tool.is_none(), "{}", def.id);
            }
            sim
        };
        let iron = world(plain);
        // One that isn't made has no work here in any metal.
        let better = METALS.map(|m| {
            if made_of(plain, m) {
                world(&format!("{plain}_{m}"))
            } else {
                world(plain)
            }
        });
        let kind = there(content.items.get(item(content, plain)).tool.as_ref(), plain).kind;
        for (action, def) in content.actions.iter() {
            let ours = def.tool.as_ref().is_some_and(|t| t.kind == kind);
            let fits = matches!(def.kind, ActionKind::Gather | ActionKind::Make);
            let near = opens(def) + 25 >= level && iron.unlocked(action);
            if !(ours && fits && near) || def.outputs.is_empty() {
                continue;
            }
            let Ok(plan) = iron.plan(action, None) else {
                continue;
            };
            let base = brings(content, &plan, &plan);
            if base <= 0.0 {
                continue;
            }
            let of = match (def.kind, content.items.get(def.outputs[0].item).stack) {
                (ActionKind::Gather, _) => 0,
                (_, true) => 2,
                (_, false) => 4,
            };
            let hard = usize::from(plan.chance.0 < Chance::ONE.0 / 5 * 4);
            let (count, sums) = all.entry(of + hard).or_default();
            *count += 1;
            for (sum, sim) in sums.iter_mut().zip(&better) {
                let with = sim.plan(action, None).unwrap_or_else(|e| panic!("{e:?}"));
                *sum += (brings(content, &with, &plan) / base - 1.0) * 100.0;
            }
        }
    }
    let mean = |(count, sums): (u32, [f64; 5])| sums.map(|sum| sum / f64::from(count));
    all.into_iter().map(|(of, row)| (of, mean(row))).collect()
}

/// What an hour brings with each metal, beside an iron tool of the same quality:
/// every metal is ahead somewhere, whatever the level, and at 50 none is the best at
/// every kind of work. `docs/design/smithing.md` §2 has the table this prints.
#[test]
fn every_metal_is_worth_its_tool_and_none_is_best_at_everything() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    for (level, ql) in [(25, 25), (50, 45), (85, 80)] {
        let table = table(&content, level, ql);
        println!("| {level}, quality {ql} | {} |", METALS.join(" | "));
        let mut best = BTreeSet::new();
        for (&of, row) in &table {
            let shown: Vec<String> = row.iter().map(|p| format!("{p:.1}")).collect();
            println!("| {} | {} |", WORK[of], shown.join(" | "));
            let first = (0..5).max_by(|&a, &b| row[a].total_cmp(&row[b]));
            best.extend(first);
        }
        for (at, metal) in METALS.iter().enumerate() {
            let most = table.values().map(|row| row[at]).fold(0.0, f64::max);
            assert!(most >= 1.0, "{metal} at {level}: {most:.2}% at most");
        }
        assert!(level != 50 || best.len() > 1, "{best:?} is best at all");
    }
}

/// A new tool of the next metal doesn't put away one of the last that was upgraded
/// as far as the level goes: neither by the game's own pick nor by what it brings.
#[test]
fn a_new_tool_of_the_next_metal_is_no_match_for_an_upgraded_one() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let mut last = String::new();
    for metal in ["iron"].iter().chain(&METALS) {
        let of = |tool: &str| match *metal {
            "iron" => tool.to_owned(),
            metal => format!("{tool}_{metal}"),
        };
        let (new, old) = (of("hatchet"), std::mem::replace(&mut last, of("hatchet")));
        if old.is_empty() {
            continue;
        }
        let head = maker(&content, item(&content, &of("hatchet_head")));
        let level = opens(head);
        // Made by a smith of the level with a hammer as good as the hatchet to come.
        let mut smith = with(&content, "hammer", level);
        let lumps = item(&content, &format!("lump_{metal}"));
        smith
            .world
            .grant(&content, lumps, 20, Ql(level * Ql::SCALE));
        let head = there(content.actions.names.get(&head.id), &head.id);
        let plan = smith.plan(head, None).unwrap_or_else(|e| panic!("{e:?}"));
        let fresh = Ql(u32::midpoint(plan.ql.0.0, plan.ql.1.0));
        let best = there(
            rules::improve::action_for(&content, item(&content, &old)),
            &old,
        );
        let limit = rules::improve::limit(&content, &smith.world, best);

        let rank = |id: &str, ql: Ql| {
            let mut sim = with(&content, id, level);
            let one = there(sim.world.bank.instances.values_mut().next(), id);
            (one.ql, one.best) = (ql, ql);
            metal::tool_rank(&content, one, metal::Work::All)
        };
        let (ours, theirs) = (rank(&new, fresh), rank(&old, limit));
        println!("{new} at {level}: fresh {fresh:?}, {old} upgraded to {limit:?}");
        assert!(ours < theirs, "{new} {ours:?}, {old} {theirs:?}");
        let hour = |id: &str, ql| felled_at(&content, id, level, ql).0;
        let (ours, theirs) = (hour(&new, fresh), hour(&old, limit));
        assert!(ours < theirs, "{new} brings {ours}, {old} {theirs}");
    }
}

/// Twelve hours at the screen and twelve away are the same twelve hours, with a tool
/// of every metal in use and two skills with a pick of their own.
#[test]
fn twelve_hours_away_are_twelve_at_the_screen_with_every_metal_in_use() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    // A tool, its metal, and a piece of work it does.
    let work = [
        ("hatchet", "bronze", "fell_oak"),
        ("pickaxe", "steel", "mine_rock"),
        ("hammer", "hard_silver", "smith_nails"),
        ("saw", "black_bronze", "saw_plank_oak"),
        ("shovel", "sky_steel", "dig_dirt"),
    ];
    let mut sim = with(&content, "hatchet", 60);
    sim.world.bank.slots = 5_000;
    for (tool, metal, _) in work {
        for (id, ql) in [(tool.to_owned(), 60), (format!("{tool}_{metal}"), 40)] {
            let id = item(&content, &id);
            sim.world.grant(&content, id, 1, Ql(ql * Ql::SCALE));
        }
    }
    for id in ["lump_iron", "log_oak"] {
        let id = item(&content, id);
        sim.world.grant(&content, id, 20_000, Ql(40 * Ql::SCALE));
    }
    // The iron ones are better, so each is there because it was picked: two for the
    // skill of their work, the others for all.
    for (at, (tool, metal, action)) in work.into_iter().enumerate() {
        let id = item(&content, &format!("{tool}_{metal}"));
        let skill = there(content.actions.find(action), action).1.skill;
        let pick = SettingCmd::Tool {
            kind: there(content.items.get(id).tool.as_ref(), tool).kind,
            skill: (at < 2).then_some(skill),
            pick: Some(ToolPick::Item(id)),
        };
        let picked = sim.apply(&Command::Setting(pick));
        assert!(picked.is_ok(), "{tool}: {picked:?}");
    }
    let hours = 12 * 3_600;
    assert!(rules::away::cap_seconds(&sim) >= hours);
    for (tool, metal, action) in work {
        let mut live = sim.clone();
        let id = there(content.actions.find(action), action).0;
        let start = Command::Start {
            action: id,
            target: None,
            until: Until::Forever,
        };
        let run = |sim: &mut Sim, command: &Command| {
            let done = sim.apply(command);
            done.unwrap_or_else(|e| panic!("{action}: {e:?}"));
        };
        run(&mut live, &start);
        let used = there(
            live.plan(id, None).ok().and_then(|plan| plan.tool),
            "tool of the plan",
        );
        let of = live.world.bank.instances[&used].item;
        assert_eq!(content.items.get(of).id, format!("{tool}_{metal}"));
        let mut away = live.clone();
        for _ in 0..hours / 600 {
            run(&mut live, &Command::Advance { steps: 36_000 });
        }
        run(&mut away, &Command::Away { seconds: hours });
        for _ in 0..hours / 3_600 {
            run(&mut away, &Command::CatchUp { steps: 216_000 });
        }
        assert!(away.world.away.is_none(), "{action}");
        assert!(live.world.now > sim.world.now, "{action}");
        assert_eq!(away.world.now, live.world.now, "{action}");
        assert_eq!(away.world.bank, live.world.bank, "{action}");
        assert_eq!(away.world.skills, live.world.skills, "{action}");
        assert_ne!(live.world.bank, sim.world.bank, "{action} did nothing");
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
        assert_eq!(
            metal::tool_rank(&content, held, metal::Work::All),
            Ql(40 * Ql::SCALE)
        );
    }
}

/// The tool the game picks for a piece of work by itself counts what its metal
/// is worth where the metal helps that work, and nothing where it doesn't: an iron
/// tool of quality 45 against one of each metal of quality 44, at every piece of
/// work and every step of an upgrade done with a tool of their kind. And the bank
/// marks as used just what some work uses.
#[test]
fn a_metal_counts_only_at_work_it_helps() {
    let (_, content, there_is) = game();
    if !there_is {
        return;
    }
    let (mut wrong, mut with, mut without) = (Vec::new(), 0, 0);
    let mut look = |sim: &Sim, action, target, (iron, better): (InstanceId, InstanceId)| {
        let Ok(plan) = sim.plan(action, target) else {
            return None;
        };
        let item = sim.world.bank.instances[&better].item;
        let helps = rules::gear::helps(&content, item, action);
        *(if helps { &mut with } else { &mut without }) += 1;
        let best = if helps { better } else { iron };
        if plan.tool != Some(best) {
            let ids = (&content.items.get(item).id, &content.actions.get(action).id);
            wrong.push(format!("{ids:?}: helps {helps}, uses {:?}", plan.tool));
        }
        Some(best)
    };
    for plain in IRON {
        let kind = there(
            content.items.get(item(&content, plain)).tool.as_ref(),
            plain,
        )
        .kind;
        for metal in METALS.into_iter().filter(|m| made_of(plain, m)) {
            let mut sim = Sim::new(content.clone(), 1);
            sim.world.skills.fill(Pts::points(100));
            sim.world.bank.instances.clear();
            sim.world.bank.slots = 5_000;
            let mut add = |id: ItemId, ql: u32| {
                sim.world.grant(&content, id, 1, Ql(ql * Ql::SCALE));
                *there(sim.world.bank.instances.own().keys().next_back(), "thing")
            };
            let iron = add(item(&content, plain), 45);
            let better = add(item(&content, &format!("{plain}_{metal}")), 44);
            let mut used = BTreeSet::new();
            for (action, def) in content.actions.iter() {
                if def.tool.as_ref().is_some_and(|t| t.kind == kind) {
                    used.extend(look(&sim, action, None, (iron, better)));
                } else if works_with(&content, action, kind) {
                    // A harvest: its plan is the plot's.
                    let of = sim.world.bank.instances[&better].item;
                    let helps = rules::gear::helps(&content, of, action);
                    used.insert(if helps { better } else { iron });
                }
            }
            // The steps of an upgrade, of one thing by each profile and trade.
            let mut seen = BTreeSet::new();
            for (thing, def) in content.items.iter() {
                let Some((profile, _)) = def.improve.filter(|by| seen.insert(*by)) else {
                    continue;
                };
                let action = there(rules::improve::action_for(&content, thing), &def.id);
                sim.world.grant(&content, thing, 1, Ql(10 * Ql::SCALE));
                let on = *there(sim.world.bank.instances.own().keys().next_back(), "thing");
                for (at, step) in (0u8..).zip(&content.improve.get(profile).steps) {
                    if step.uses == ImproveStep::Tool(kind) {
                        let held = sim.world.bank.instances.get_mut(&on);
                        there(held, &def.id).pass.at = at;
                        used.extend(look(&sim, action, Some(on), (iron, better)));
                    }
                }
                sim.world.bank.instances.remove(&on);
            }
            let marks = InUse::of(&sim);
            for id in [iron, better] {
                let marked = marks.tools(kind);
                let marked = marked.iter().any(|role| {
                    let there = marks.filling(role);
                    there.contains(&Holding::Instance(id))
                });
                assert_eq!(marked, used.contains(&id), "{plain} of {metal}: {id:?}");
            }
        }
    }
    let first: Vec<_> = wrong.iter().take(20).collect();
    assert!(wrong.is_empty(), "{} wrong: {first:#?}", wrong.len());
    println!("{with} pieces of work are helped, {without} are not");
    assert!(with > 0 && without > 0);
}
