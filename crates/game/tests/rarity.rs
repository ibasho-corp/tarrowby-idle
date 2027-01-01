//! What rarity comes to with the game's own content (tickets 0232 to 0234):
//! every kind of work can give a rare thing, and selling what comes is a small
//! part of what any work earns.

use std::sync::Arc;

use game::Data;
use game::fmt::Fmt;
use game::pages::bank::{self, BankLayout, SlotMark};
use game::pages::yard::Go;
use game::pages::{food, goods, homestead, rares};
use game::shell::Shell;
use game::shell::guide;
use game::shell::intent::{PageRef, page_view};
use game::shell::layout::Head;
use game::shell::state::UiState;
use game::text::Text;
use game::view::{PageView, header};
use rules::bank_cmd::BankCmd;
use rules::body::{self, BodyCmd};
use rules::content::kinds::action::{ActionDef, ActionKind};
use rules::content::kinds::item::ItemDef;
use rules::ids::Table;
use rules::rarity::{self, gives};
use rules::state::{Instance, Pick, Rarity};
use rules::work::check::CHANCE_MAX;
use rules::{Chance, Command, Content, Holding, ItemId, Mult, Pts, Ql, Sim, fed, home, mods};
use shuyi::core::TurnRules;
use shuyi::prelude::Ctx;

fn content() -> Content {
    game::content_files::build(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// What a success of `def` brings on average, in thousandths of a unit.
fn brings(content: &Content, def: &ActionDef) -> Vec<(ItemId, u64)> {
    let mean = |(lo, hi): (u32, u32)| u64::from(lo + hi) * 500;
    let mut out: Vec<(ItemId, u64)> = def
        .outputs
        .iter()
        .map(|o| {
            let chance = u64::from(o.chance.0) / 1_000;
            (o.item, mean(o.count) * chance / 1_000_000)
        })
        .collect();
    if let Some(table) = def.extra.map(|t| content.loot.get(t)) {
        let weights = table.entries.iter().map(|r| u64::from(r.weight));
        let all = (weights.sum::<u64>() + u64::from(table.nothing)).max(1);
        out.extend(table.always.iter().map(|r| (r.item, mean(r.count))));
        let rows = table.entries.iter();
        out.extend(rows.map(|r| {
            let share = u64::from(r.weight) * u64::from(table.rolls);
            (r.item, mean(r.count) * share / all)
        }));
    }
    out
}

/// How many times its plain price a lucky unit of `item` sells for on average,
/// in thousandths.
fn lucky_price(content: &Content, item: ItemId) -> u64 {
    // A job that never fails: the plainest tiers, the least Rare of all.
    let draws = (0..4_000u32).map(|n| n * (u32::MAX / 4_000));
    let tiers = draws.map(|x| rarity::tier(content, Chance::ONE, x));
    let all: u64 = tiers
        .map(|tier| u64::from(gives::price(content, item, tier).0))
        .sum();
    all * 1_000 / u64::from(Mult::SCALE) / 4_000
}

/// What the one rare unit of a lucky job of `def` is worth on average, in
/// thousandths of a copper: the dearest of its outputs, or a dearer find.
fn lucky_worth(content: &Content, def: &ActionDef) -> u64 {
    let worth = |item| content.items.get(item).value.0 * lucky_price(content, item);
    let sure = def.outputs.iter().map(|o| worth(o.item)).max().unwrap_or(0);
    let Some(table) = def.extra.map(|t| content.loot.get(t)) else {
        return sure;
    };
    let always = table.always.iter().map(|r| worth(r.item)).max();
    let sure = sure.max(always.unwrap_or(0));
    let weights = table.entries.iter().map(|r| u64::from(r.weight));
    let all = (weights.sum::<u64>() + u64::from(table.nothing)).max(1);
    let more = table.entries.iter().map(|r| {
        let rolls = u64::from(r.weight) * u64::from(table.rolls);
        worth(r.item).saturating_sub(sure) * rolls / all
    });
    sure + more.sum::<u64>()
}

#[test]
fn selling_what_luck_brings_is_a_small_part_of_any_work() {
    let content = content();
    let hour = 3_600 * 60;
    let mut worst = (0, String::new());
    for (_, def) in content.actions.iter() {
        if !matches!(def.kind, ActionKind::Gather | ActionKind::Make) {
            continue;
        }
        let value = |item: ItemId| content.items.get(item).value.0;
        let made = brings(&content, def);
        let each: u64 = made.iter().map(|&(item, n)| value(item) * n).sum();
        if each == 0 {
            continue;
        }
        // Six hours of it, one moment in them, both as likely to work.
        let plain = each * (6 * hour / u64::from(def.time.max(1)));
        let lucky = lucky_worth(&content, def);
        let percent = lucky * 100 / plain;
        if percent > worst.0 {
            worst = (percent, def.id.clone());
        }
        assert!(
            percent <= 10,
            "{}: rare ones add {percent}% to its coins: what it brings needs a lower `rare_sells`",
            def.id
        );
    }
    assert!(worst.0 > 0, "nothing was measured");
}

#[test]
fn every_kind_of_work_can_give_a_rare_thing() {
    let content = content();
    let none = content
        .actions
        .iter()
        .filter(|(_, def)| !rarity::gives_rare(def));
    let none: Vec<&str> = none
        .filter(|(_, def)| def.project.is_none())
        // A search and a round of the grove bring nothing by themselves.
        .filter(|(_, def)| !def.outputs.is_empty() || def.extra.is_some())
        // Nor does most of a trail: it opts out as a search does (ticket 0788, `tests/trails.rs`).
        .filter(|(_, def)| def.trail.is_none())
        .map(|(_, def)| def.id.as_str())
        .collect();
    assert_eq!(none, [""; 0], "work that opts out");
    // A part whose rarity a thing keeps is a part of it: that is what makes
    // the chance of passing on high.
    for (_, item) in content.items.iter() {
        let Some(part) = item.keeps_rarity_of else {
            continue;
        };
        let mut makers = content.actions.iter().filter(|(_, def)| {
            let mut outputs = def.outputs.iter();
            outputs.any(|o| content.items.get(o.item).id == item.id)
        });
        assert!(
            makers.any(|(_, def)| rarity::pass::fitted(&content, def)),
            "{} keeps the rarity of {}, which nothing makes it of",
            item.id,
            content.items.get(part).id
        );
    }
}

/// The Almanac says that a Rare tool head makes a Rare tool for certain: each tool that
/// keeps a part's rarity takes one of it. A mail shirt takes many links.
#[test]
fn a_tool_is_made_of_one_head() {
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let mut seen = 0;
    for (_, def) in content.actions.iter() {
        let Some(out) = def.outputs.first().map(|o| content.items.get(o.item)) else {
            continue;
        };
        if out.tool.is_some() && rarity::pass::fitted(&content, def) {
            let part = rarity::pass::one_part(&content, def);
            assert!(part.is_some() && part == out.keeps_rarity_of, "{}", def.id);
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen}");
    let (_, mail) = content.actions.find("link_mail_shirt_sky_steel").unwrap();
    assert_eq!(rarity::pass::one_part(&content, mail), None);
}

#[test]
fn a_tier_is_worth_more_than_the_one_under_it() {
    let content = content();
    for (id, _) in content.items.iter() {
        let price = |tier| gives::price(&content, id, tier).0;
        assert!(price(Rarity::Common) < price(Rarity::Rare));
        assert!(price(Rarity::Rare) < price(Rarity::Supreme));
        assert!(price(Rarity::Supreme) < price(Rarity::Fantastic));
    }
}

/// A wishbone used on any single thing brings in less than a week of making things
/// at the level it can be had at, all the hours of the week.
#[test]
fn a_wishbone_pays_less_than_a_weeks_work() {
    let content = content();
    // Copper a minute is worth at quality 50, by level (`examples/worth.rs`).
    let fair = [
        (0, 60),
        (10, 80),
        (20, 100),
        (35, 160),
        (50, 290),
        (70, 510),
        (90, 920),
    ];
    let raise_to = content.tuning.rarity.raise_to;
    for (item, def) in content.items.iter().filter(|(_, def)| !def.stack) {
        let makes = content.actions.iter().map(|(_, a)| a);
        let makes = makes.filter(|a| a.outputs.iter().any(|o| o.item == item));
        let level = makes.map(|a| a.difficulty.whole()).min();
        // What only a great beast leaves is had from the level it turns up from.
        let level = level.or_else(|| {
            let beasts = content.areas.iter().flat_map(|(_, area)| &area.beasts);
            let of = beasts.filter(|(beast, _)| {
                let loot = content.loot.get(content.creatures.get(*beast).loot);
                loot.always.iter().any(|row| row.item == item)
            });
            of.map(|(_, from)| from.whole()).min()
        });
        // What only the chests of camps hold is had from the level its place opens at.
        let level = level.or_else(|| {
            let camps = content.areas.iter().filter(|(_, area)| {
                let chests = area.camp.iter().flat_map(|camp| camp.chests);
                let mut only = chests.filter_map(|c| content.caskets.get(c).only);
                only.any(|(_, table)| {
                    let mut rows = content.loot.get(table).entries.iter();
                    rows.any(|row| row.item == item)
                })
            });
            camps.map(|(_, area)| area.level().whole()).min()
        });
        let level = level.unwrap_or(0);
        let minute = fair.iter().rev().find(|(from, _)| level >= *from);
        let week = minute.map_or(60, |(_, fair)| *fair) * 60 * 24 * 7;
        let worth = |tier| rules::rarity::worth(&content, item, tier, Ql(Ql::SCALE * 90), 1).0;
        let steps = [
            (Rarity::Common, Rarity::Rare),
            (Rarity::Rare, Rarity::Supreme),
        ];
        for (from, to) in steps.into_iter().filter(|(_, to)| *to <= raise_to) {
            let more = worth(to) - worth(from);
            assert!(more < week, "{} {to:?}: {more}, a week {week}", def.id);
        }
    }
}

/// Every item of `content` that gives something at home for its quality.
fn home_things(content: &Content) -> Vec<(ItemId, &ItemDef)> {
    let gives = |def: &ItemDef| def.home.as_ref().is_some_and(|h| !h.mods.is_empty());
    content.items.iter().filter(|(_, def)| gives(def)).collect()
}

/// A world of `content` with one `item` of `tier` and quality `ql`, and where it is.
fn with_one(content: &Arc<Content>, item: ItemId, tier: Rarity, ql: u32) -> (Sim, Holding) {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.slots = 200;
    let ql = Ql(ql * Ql::SCALE);
    let what = if content.items.get(item).stack {
        let key = sim.world.bank.put(item, tier, 1, ql);
        assert_eq!((key.item, key.rarity), (item, tier));
        Holding::Stack(key)
    } else {
        let id = sim.world.new_instance();
        let held = Instance {
            rarity: tier,
            ..Instance::new(item, ql)
        };
        sim.world.bank.instances.insert(id, held);
        Holding::Instance(id)
    };
    (sim, what)
}

const TIERS: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Supreme,
    Rarity::Fantastic,
];

/// Each thing that helps at home gives as much as one of ten, twenty or thirty more
/// quality by its rarity, and its sheet in the bank and the yard say so, in the
/// number the rules count.
#[test]
fn every_home_thing_gains_by_rarity_and_says_so() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let label = text.get("home.fact");
    let things = home_things(content);
    for (item, def) in &things {
        let mut said = Vec::new();
        for (tier, more) in TIERS.into_iter().zip([0, 10, 20, 30]) {
            let (sim, what) = with_one(content, *item, tier, 50);
            let spot = def.home.as_ref().map_or("", |h| h.spot.as_str());
            let times = home::best(content, &sim.world.bank)[spot].times;
            assert_eq!(times, i64::from(5 + more / 10), "{}", def.id);
            let gives = |ql: u32, tier| {
                let ql = Ql(ql * Ql::SCALE);
                goods::at_home(content, def, (ql, tier), &text, &fmt).unwrap_or_default()
            };
            let own = gives(50, tier);
            assert_eq!(own, gives(50 + more, Rarity::Common), "{}", def.id);
            assert!(!said.contains(&own), "{}: {own} twice", def.id);
            // The bank's sheet.
            let mut ui = UiState::on(PageRef::Bank);
            ui.room_mut().picked = Some(what);
            let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
            let view = bank::build(&sim, &ui, &text, &fmt, &layout);
            let sheet = view
                .detail
                .unwrap_or_else(|| panic!("{}: no sheet", def.id));
            let fact = sheet.facts.iter().find(|fact| fact.label == label);
            assert_eq!(fact.map(|fact| &fact.value), Some(&own), "{}", def.id);
            // Where it does something else as well, that is told of first.
            let rule = rares::does(&sim, *item, tier, &text, &fmt);
            if tier != Rarity::Common && def.equip.is_none() && def.tool.is_none() {
                let more = more.to_string();
                let words = text.ctx().text_with("rare.home", &[("n", &more)]);
                assert_eq!(rule.as_ref(), Some(&words), "{}", def.id);
                assert_eq!(sheet.about, words, "{}", def.id);
            }
            // The yard.
            let ui = UiState::on(PageRef::Homestead);
            let yard = homestead::build(&sim, &ui, &text, &fmt).yard;
            let shown = yard.things.iter().find(|t| t.of == def.id);
            let shown = shown.unwrap_or_else(|| panic!("{} isn't in the yard", def.id));
            assert_eq!(shown.note, own, "{}", def.id);
            let name = game::shell::finds::name(&sim, *item, tier, &text);
            assert_eq!(shown.name, name);
            said.push(own);
        }
    }
    // The public files alone may have none.
    if content.items.find("chair").is_some() {
        assert!(things.len() > 10, "{}", things.len());
    }
}

/// The sheet of a stack says what its best unit gives at home, which is what counts,
/// though its quality is the average.
#[test]
fn a_stack_at_home_says_what_its_best_unit_gives() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let mut content = Content::clone(&ctx.game.own);
    // Few things at home stack: here all do.
    let stacking = content.items.iter().map(|(_, def)| {
        let mut def = def.clone();
        def.stack |= def.home.as_ref().is_some_and(|h| h.holds == 0);
        (def.id.clone(), def)
    });
    content.items = Table::new(stacking.collect::<Vec<_>>());
    let content = Arc::new(content);
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let label = text.get("home.fact");
    for (item, def) in home_things(&content) {
        let (mut sim, what) = with_one(&content, item, Rarity::Rare, 70);
        let poor = Ql(20 * Ql::SCALE);
        sim.world.bank.put(item, Rarity::Rare, 9, poor);
        let mut ui = UiState::on(PageRef::Bank);
        ui.room_mut().picked = Some(what);
        let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
        let view = bank::build(&sim, &ui, &text, &fmt, &layout);
        assert!(view.picked.is_some_and(|s| s.has(SlotMark::InUse)));
        let sheet = view
            .detail
            .unwrap_or_else(|| panic!("{}: no sheet", def.id));
        let fact = sheet.facts.iter().find(|fact| fact.label == label);
        let best = (Ql(70 * Ql::SCALE), Rarity::Rare);
        let gives = goods::at_home(&content, def, best, &text, &fmt);
        assert_eq!(fact.map(|f| f.value.clone()), gives, "{}", def.id);
        let ui = UiState::on(PageRef::Homestead);
        let yard = homestead::build(&sim, &ui, &text, &fmt).yard;
        let shown = yard.things.into_iter().find(|t| t.of == def.id);
        assert_eq!(shown.map(|t| t.note), gives, "{}", def.id);
    }
}

/// With a Fabled thing of quality 100 in every spot, no work is surer than work may
/// be nor brings double more often than half the time, and none counts more than
/// thirteen times.
#[test]
fn a_whole_fabled_home_keeps_to_the_limits() {
    let content = Arc::new(content());
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.skills.fill(Pts::points(100));
    for (item, def) in content.items.iter().filter(|(_, def)| def.home.is_some()) {
        let ql = Ql::MAX;
        if def.stack {
            sim.world.bank.put(item, Rarity::Fantastic, 1, ql);
            continue;
        }
        let id = sim.world.new_instance();
        let held = Instance {
            rarity: Rarity::Fantastic,
            ..Instance::new(item, ql)
        };
        sim.world.bank.instances.insert(id, held);
    }
    for (spot, own) in home::best(&content, &sim.world.bank) {
        assert_eq!(own.times, 13, "{spot}");
    }
    let half = Mult(u32::try_from(mods::MOST_AGAIN).unwrap_or(0));
    let mut planned = 0;
    for (action, def) in content.actions.iter() {
        let Ok(plan) = sim.plan(action, None) else {
            continue;
        };
        planned += 1;
        assert!(plan.chance <= CHANCE_MAX || def.never_fails, "{}", def.id);
        let most = u64::from(half.0) * u64::from(Chance::ONE.0) / u64::from(Mult::SCALE);
        assert!(u64::from(plan.double.0) <= most, "{}", def.id);
        assert!(plan.steps > 0, "{}", def.id);
    }
    assert!(planned > 10, "{planned}");
}

/// The four wares of the potter for home, and the kind of food each serves.
// check-text: not a data name, ids of the private content
const WARES: [&str; 4] = ["plate", "teapot", "vase", "porcelain_vase"];

/// Whatever is eaten lasts as long as its sheet and its recipe said, with every ware
/// at home and with none.
#[test]
fn a_sheet_says_how_long_eating_it_lasts() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let label = text.get("food.lasts");
    let foods = content.items.iter().filter(|(_, def)| def.food.is_some());
    let mut longer = 0;
    for (item, def) in foods {
        for tier in [Rarity::Common, Rarity::Rare] {
            let mut said = Vec::new();
            for ware in [false, true] {
                let (mut sim, what) = with_one(content, item, tier, 50);
                for (home, _) in home_things(content).iter().filter(|_| ware) {
                    if content.items.get(*home).stack {
                        let good = Ql(70 * Ql::SCALE);
                        sim.world.bank.put(*home, Rarity::Supreme, 1, good);
                    }
                }
                let words = food::lasts(&sim, item, tier, &text, &fmt);
                let mut ui = UiState::on(PageRef::Pantry);
                ui.room_mut().picked = Some(what);
                let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
                let sheet = bank::build(&sim, &ui, &text, &fmt, &layout).detail;
                let sheet = sheet.unwrap_or_else(|| panic!("{}: no sheet", def.id));
                let fact = sheet.facts.iter().find(|fact| fact.label == label);
                assert!(
                    fact.is_some_and(|f| f.value.contains(&words)),
                    "{}: {fact:?} isn't {words}",
                    def.id
                );
                if tier == Rarity::Common {
                    let line = food::short(&sim, item, &text, &fmt).unwrap_or_default();
                    assert!(line.contains(&words), "{}: {line} isn't {words}", def.id);
                } else {
                    let rule = rares::does(&sim, item, tier, &text, &fmt).unwrap_or_default();
                    assert!(rule.contains(&words), "{}: {rule} isn't {words}", def.id);
                }
                let Holding::Stack(key) = what else {
                    panic!("{} is no stack", def.id)
                };
                let eat = Command::Body(BodyCmd::Eat { food: key });
                assert!(sim.apply(&eat).is_ok(), "{}", def.id);
                let left = sim.world.body.meal.as_ref().map(|m| m.left.remaining());
                let rule = body::lasts(content, &sim.world, (item, tier));
                assert_eq!(left.map(u64::from), Some(rule.0), "{}", def.id);
                said.push(words);
            }
            let served = ["dish", "drink"].iter().any(|tag| {
                let tag = content.tags.get(tag);
                tag.is_some_and(|tag| def.tags.contains(&tag))
            });
            let there = served && content.items.find(WARES[0]).is_some();
            assert_eq!(said[0] != said[1], there, "{}: {said:?}", def.id);
            longer += usize::from(there);
        }
    }
    assert!(longer > 100 || content.items.find(WARES[0]).is_none());
}

/// A time past an hour is told in hours and minutes, never as `66m` or `3168m`, also
/// where the ware at home makes it whole minutes; without any the words are the old ones.
#[test]
fn a_long_meal_is_told_in_hours() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let (bare, mut served) = (Sim::new(content.clone(), 1), Sim::new(content.clone(), 1));
    for (home, def) in home_things(content) {
        if def.stack {
            let good = Ql(50 * Ql::SCALE);
            served.world.bank.put(home, Rarity::Common, 1, good);
        }
    }
    let hour = 3_600 * game::fmt::STEPS_PER_SECOND;
    for (item, def) in content.items.iter().filter(|(_, def)| def.food.is_some()) {
        for tier in TIERS {
            for sim in [&bare, &served] {
                let steps = body::lasts(content, &sim.world, (item, tier)).0;
                let words = food::lasts(sim, item, tier, &text, &fmt);
                let own = |unit: u64, key| text.ctx().text_with(key, &[("n", &(steps / unit))]);
                let want = if tier != Rarity::Common && steps.is_multiple_of(hour) {
                    own(hour, "food.hours")
                } else if steps <= hour && steps.is_multiple_of(hour / 60) {
                    own(hour / 60, "food.minutes")
                } else {
                    fmt.duration_steps(steps)
                };
                assert_eq!(words, want, "{} {tier:?}", def.id);
            }
        }
    }
}

/// Each of the potter's wares for home is shown on its page with a padlock and its
/// level before it opens, says there what it gives at home, and is where a click on
/// the thing in the yard leads. All else at home that work makes leads there too.
#[test]
fn each_home_thing_is_shown_locked_and_leads_to_its_recipe() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let mut wares = 0;
    for (item, def) in home_things(content) {
        let makes = |a: &ActionDef| a.outputs.iter().any(|o| o.item == item);
        if !content.actions.iter().any(|(_, a)| makes(a)) {
            continue;
        }
        let (sim, _) = with_one(content, item, Rarity::Common, 50);
        let ui = UiState::on(PageRef::Homestead);
        let yard = homestead::build(&sim, &ui, &text, &fmt).yard;
        let shown = yard.things.into_iter().find(|t| t.of == def.id);
        let Some(Go::To(place)) = shown.and_then(|t| t.go) else {
            panic!("{} leads nowhere", def.id)
        };
        let made = content.actions.find(&place.action);
        assert!(made.is_some_and(|(_, a)| makes(a)), "{}: {place:?}", def.id);
        if !WARES.contains(&def.id.as_str()) {
            continue;
        }
        wares += 1;
        // The page is open, its last work isn't.
        let mut sim = sim;
        sim.world.skills.fill(Pts::points(50));
        let mut ui = UiState::on(PageRef::Homestead);
        guide::go_to(&mut ui, &sim, &place);
        // As the next frame scrolls to it: its rows are under the window's end.
        ui.scrolls.insert(ui.page.clone(), u16::MAX);
        let PageView::Workbench(page) = page_view(&ui.page.clone(), &text, &sim, &ui) else {
            panic!("{}: no workbench", def.id)
        };
        let row = page.recipes.iter().find(|row| row.action == place.action);
        let row = row.unwrap_or_else(|| panic!("{}: not in the list", def.id));
        assert!(row.selected && row.locked, "{}: {row:?}", def.id);
        // The way to a level is what the padlock is drawn for.
        let level = row.toward.map(|(_, needs)| Pts(needs).whole().to_string());
        let told = level.is_some_and(|level| row.note.ends_with(&level));
        assert!(told, "{}: {row:?} doesn't say its level", def.id);
        let does = page.detail.and_then(|d| d.food).unwrap_or_default();
        let now = goods::at_home(
            content,
            def,
            (Ql(50 * Ql::SCALE), Rarity::Common),
            &text,
            &fmt,
        );
        assert!(
            now.is_some_and(|now| does.contains(&now)),
            "{}: {does:?}",
            def.id
        );
    }
    let there = WARES.iter().filter(|id| content.items.find(id).is_some());
    assert_eq!(wares, there.count());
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

/// "Sell" asks before the unit in use goes, and only then, for one, for all and for
/// a band of quality, and the question names that unit's quality.
#[test]
fn a_sale_asks_when_it_takes_what_a_stack_gives_at_home() {
    let mut ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.game.own = dear(&ctx.game.own);
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let stacks = home_things(content).into_iter().filter(|(_, d)| d.stack);
    for (item, def) in stacks {
        let build = |many: u64| {
            let (mut sim, what) = with_one(content, item, Rarity::Common, 72);
            if many > 0 {
                let poor = Ql(31 * Ql::SCALE);
                sim.world.bank.put(item, Rarity::Common, many, poor);
            }
            (sim, what)
        };
        let ask = |sim: &Sim, what, band| {
            let mut ui = UiState::on(PageRef::Bank);
            ui.room_mut().picked = Some(what);
            ui.room_mut().band = band;
            let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
            let slot = bank::build(sim, &ui, &text, &fmt, &layout).picked;
            slot.and_then(|slot| slot.ask)
        };
        // The poorest goes first: one of five asks nothing, all of them do.
        let (sim, what) = build(4);
        let all = ask(&sim, what, None).unwrap_or_else(|| panic!("{}", def.id));
        assert_eq!(all.asks, [false, true], "{}", def.id);
        assert!(all.question.contains(&fmt.ql(72 * Ql::SCALE)), "{all:?}");
        let band = |ql: u32| Some(Ql(ql * Ql::SCALE).band());
        assert_eq!(ask(&sim, what, band(31)), None, "{}", def.id);
        let best = ask(&sim, what, band(72)).map(|ask| ask.asks);
        assert_eq!(best, Some([true, true]), "{}", def.id);
        // The last one.
        let (sim, what) = build(0);
        let last = ask(&sim, what, None).map(|ask| ask.asks);
        assert_eq!(last, Some([true, true]), "{}", def.id);
        // One of two alike: as much is given after.
        let (mut sim, what) = build(0);
        sim.world
            .bank
            .put(item, Rarity::Common, 1, Ql(74 * Ql::SCALE));
        let two = ask(&sim, what, None).map(|ask| ask.asks);
        assert_eq!(two, Some([false, true]), "{}", def.id);
        // One of another rarity beside it gives as much: nothing is lost.
        let (mut sim, what) = build(0);
        sim.world
            .bank
            .put(item, Rarity::Rare, 1, Ql(62 * Ql::SCALE));
        assert_eq!(ask(&sim, what, None), None, "{}", def.id);
        // With a better one beside it, it is a spare.
        sim.world
            .bank
            .put(item, Rarity::Fantastic, 1, Ql(90 * Ql::SCALE));
        assert_eq!(ask(&sim, what, None), None, "{}", def.id);
    }
}

/// One poorer unit more leaves what a stack gives at home as it was, on its sheet too,
/// which says the best one's quality then. "Sell one" sells the poorer, and asks nothing.
#[test]
fn a_sheet_says_the_best_of_a_stack_at_home() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let stacks = home_things(content).into_iter().filter(|(_, d)| d.stack);
    for (item, def) in stacks {
        let (mut sim, what) = with_one(content, item, Rarity::Common, 79);
        let best = fmt.ql(79 * Ql::SCALE);
        let sheet = |sim: &Sim, band| {
            let mut ui = UiState::on(PageRef::Bank);
            ui.room_mut().picked = Some(what);
            ui.room_mut().band = band;
            let layout = BankLayout::of(&Shell::layout(&ctx, Head::Plain).page);
            let bank = bank::build(sim, &ui, &text, &fmt, &layout);
            let facts = bank.detail.map_or_default(|detail| detail.facts);
            let fact = |key| {
                let label = text.get(key);
                let own = facts.iter().find(|fact| fact.label == label);
                own.map(|fact| fact.value.clone())
            };
            let asks = bank.picked.and_then(|slot| slot.ask);
            let asks = asks.map(|ask| (ask.asks, ask.question.contains(&best)));
            (fact("bank.fact.best"), fact("home.fact"), asks)
        };
        let (said, alone, _) = sheet(&sim, None);
        assert_eq!(said, None, "{}: all are as good", def.id);
        assert!(alone.is_some(), "{}", def.id);
        let poorer = Ql(60 * Ql::SCALE);
        let key = sim.world.bank.put(item, Rarity::Common, 1, poorer);
        let want = (Some(best.clone()), alone, Some(([false, true], true)));
        assert_eq!(sheet(&sim, None), want, "{}", def.id);
        // With the two picked by their band, beside a third in another.
        let third = Ql(31 * Ql::SCALE);
        sim.world.bank.put(item, Rarity::Common, 1, third);
        let band = Some(poorer.band());
        assert_eq!(sheet(&sim, band), want, "{}", def.id);
        sim.world.bank.take_as(key, 1, Pick::Worst);
        let one = BankCmd::Sell {
            what: Holding::Stack(key),
            count: 1,
        };
        assert!(sim.apply(&Command::Bank(one)).is_ok(), "{}", def.id);
        let left = sim.world.bank.stack(key).map(|s| (s.count, s.ql()));
        assert_eq!(left, Some((1, Ql(79 * Ql::SCALE))), "{}", def.id);
    }
}

/// The line of each source of skill under the skill of a page's head: the same words
/// on every page, and all together what the rules multiply by.
#[test]
fn the_slip_under_a_skill_names_all_that_adds_to_it() {
    let ctx: Ctx<Data> = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let slip = |sim: &Sim, page: &str| {
        let head = header::build(sim, (&PageRef::from_id(page), 0, None), &text, &fmt);
        head.skill.map(|skill| skill.more)
    };
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.instances.clear();
    sim.world.equipped.clear();
    sim.world.bank.stacks.clear();
    let pages: Vec<&str> = content.pages.iter().map(|(_, p)| p.id.as_str()).collect();
    let none = text.get("gain.none");
    let gains = home_things(content).into_iter().filter(|(_, def)| {
        let mut mods = def.home.iter().flat_map(|h| &h.mods);
        mods.any(|m| matches!(m.target, mods::Target::Gain(_)))
    });
    let gains: Vec<ItemId> = gains.map(|(item, _)| item).collect();
    let mut seen = 0;
    for page in &pages {
        let Some(lines) = slip(&sim, page) else {
            continue;
        };
        seen += 1;
        assert_eq!(lines.len(), 1, "{page}");
        assert_eq!(lines[0].label, none, "{page}");
    }
    assert!(seen > 5, "{seen}");
    for item in gains {
        let (mut sim, _) = with_one(content, item, Rarity::Rare, 100);
        sim.world.buffs.rested = 1_000_000_000;
        let name = game::shell::finds::name(&sim, item, Rarity::Rare, &text);
        let told: Vec<_> = pages.iter().filter_map(|page| slip(&sim, page)).collect();
        assert!(told.iter().all(|lines| *lines == told[0]));
        let lines: Vec<&str> = told[0].iter().map(|f| f.label.as_str()).collect();
        let (rested, all) = (text.get("shell.meter.rested"), text.get("gain.all"));
        assert_eq!(lines, [&rested, &name, &all]);
        let whole = fed::whole(content, &sim.world, rules::SkillId(0)).0 - Mult::SCALE;
        // As many decimals each, and the last what the others come to as shown.
        let read = |n: usize| {
            let said = told[0][n].value.trim_matches(['+', '%']);
            let (all, after) = said.split_once('.').unwrap_or((said, ""));
            let hundredths = format!("{all}{after:0<2}").parse::<u32>().unwrap();
            (hundredths, after.len())
        };
        let ((a, one), (b, two), (all, three)) = (read(0), read(1), read(2));
        assert_eq!((one, two), (three, three));
        assert_eq!(all, whole);
        let both = (Mult::SCALE + a) * (Mult::SCALE + b) / Mult::SCALE;
        assert_eq!(all, both - Mult::SCALE);
    }
}

/// The bank says of each rare thing whether it goes in a recipe the short way: that is
/// whether there is one on any page, with every dish known and with none.
#[test]
fn a_rare_thing_goes_in_a_recipe_when_a_page_lists_one() {
    let content = Arc::new(content());
    let mut goes = 0;
    for (item, def) in content.items.iter() {
        for ql in [1, 60] {
            let (mut sim, what) = with_one(&content, item, Rarity::Rare, ql);
            for known in [false, true] {
                if known {
                    let all = content.actions.iter().map(|(id, _)| id);
                    sim.world.kitchen.learned = all.collect();
                }
                let said = rares::goes_in(&sim, what);
                assert_eq!(said, !rares::recipes(&sim, what).is_empty(), "{}", def.id);
                goes += u16::from(said);
            }
        }
    }
    let all = content.items.len() * 4;
    assert!(
        (goes > 100 && goes + 100 < all) || !game::has_private_files(),
        "{goes} of {all}"
    );
}
