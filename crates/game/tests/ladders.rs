//! The skills and their ladders over all of the game's content (tickets 0673
//! to 0678): no skill of the menu is without work, a tab's work opens in an
//! order that can be climbed, a thing opens no later than what is made from
//! it, and an old save keeps the best level of the skills that became one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::content_files;
use game::shell::intent::{PageRef, page_view};
use game::shell::state::UiState;
use game::text::Text;
use rules::combat::{FightCmd, FightMode};
use rules::content::givers::Giver;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::page::{PageDef, PageLayout};
use rules::content::kinds::shop::Give;
use rules::content::kinds::skill::SkillKind;
use rules::content::opens::{self, Opener};
use rules::content::{Content, RenameKind};
use rules::save::{self, SaveFile, SaveMeta};
use rules::shop::total_price;
use rules::state::{Activity, Rarity, Until};
use rules::{Coins, Command, Pts, Ql, Sim, SkillId};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};

fn content() -> Arc<Content> {
    match content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

/// The level of its own skill `def` opens at.
fn opens(def: &ActionDef) -> u32 {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, level) if *skill == def.skill => Some(level.0 / Pts::SCALE),
        _ => None,
    });
    own.max().unwrap_or(0)
}

/// What is worked by hand on a tab.
fn works(content: &Content) -> impl Iterator<Item = &ActionDef> {
    let all = content.actions.iter().map(|(_, def)| def);
    all.filter(|def| def.tab.is_some())
}

#[test]
fn no_skill_of_the_menu_is_without_work() {
    let content = content();
    let has = |skill| content.actions_of_skill.contains_key(&skill);
    let mut idle = BTreeSet::new();
    for (_, page) in content.pages.iter() {
        // A page that has no work at all yet is not in the menu.
        if !page.hosts.iter().any(|&s| has(s)) {
            continue;
        }
        let tabs = page.tabs.iter().flat_map(|t| &t.skills);
        for &skill in page.hosts.iter().chain(tabs) {
            let def = content.skills.get(skill);
            if def.kind == SkillKind::Main && !has(skill) {
                idle.insert(format!("{} on {}", def.id, page.id));
            }
        }
    }
    assert!(idle.is_empty() || !game::has_private_files(), "{idle:?}");
}

/// The skills that are no more, by what they were called.
fn were(content: &Content) -> Vec<&str> {
    let keys = content.text.keys();
    keys.filter_map(|key| key.strip_prefix("was.")).collect()
}

#[test]
fn a_skill_that_is_no_more_has_no_row_and_no_words() {
    let content = content();
    let were = were(&content);
    assert!(were.contains(&"joinery"), "{were:?}");
    for from in were {
        assert!(content.skills.find(from).is_none(), "{from} is there still");
        let words = format!("skill.{from}");
        assert!(!content.text.contains_key(&words), "{words}");
        let to = content.renames.get(RenameKind::Skill, from);
        assert!(to.is_none_or(|to| content.skills.find(to).is_some()));
    }
}

/// How far the difficulty of work may stand from the level it opens at.
const APART: u32 = 15;

#[test]
fn work_is_as_hard_as_the_level_it_opens_at() {
    let content = content();
    let mut bad = Vec::new();
    for def in works(&content) {
        if !matches!(def.kind, ActionKind::Make) {
            continue;
        }
        let (level, hard) = (opens(def), def.difficulty.0 / Pts::SCALE);
        if level.abs_diff(hard) > APART {
            bad.push(format!("{}: opens at {level}, difficulty {hard}", def.id));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Four ladders became one in Cooking (ticket 0676): it opens a few recipes at a time,
/// and never goes long without one.
#[test]
fn cooking_opens_something_new_all_the_way_up() {
    // Most of Cooking is in the private files.
    if !game::has_private_files() {
        return;
    }
    let not_bakes: fn(&ActionDef) -> bool = |def| def.tab.as_deref() != Some("baking");
    let bakes: fn(&ActionDef) -> bool = |def| def.tab.as_deref() == Some("baking");
    opens_something_new("cooking", 12, 3, not_bakes);
    // The Baking tab is a ladder by itself still, beside the other four (ticket 0705).
    opens_something_new("cooking", 12, 6, bakes);
    opens_something_new("cooking", 14, 3, |_| true);
}

/// Two ladders became one in Masonry (ticket 0696), beside its stations.
#[test]
fn masonry_opens_something_new_all_the_way_up() {
    if content().actions.find("cut_stone_block").is_some() {
        // A station's upgrade is no work of its own: it opens with the station (below).
        opens_something_new("masonry", 3, 6, |def| def.upgrades.is_none());
    }
}

/// The upgrade of each grade of a station asks for just what building that grade does
/// (ticket 0746).
#[test]
fn a_station_is_upgraded_from_the_level_it_is_built_at() {
    let content = content();
    let mut looked = 0;
    for (_, def) in content.actions.iter() {
        let Some((project, _)) = def.upgrades else {
            continue;
        };
        let mut builds = content.actions.iter().map(|(_, build)| build);
        let build = builds.find(|build| build.project == Some(project));
        let asks = build.map(|build| &build.requires);
        assert_eq!(Some(&def.requires), asks, "{}", def.id);
        assert!(!def.requires.is_empty(), "{}", def.id);
        looked += 1;
    }
    assert!(looked > 0);
}

/// The skill called `name` opens work that is `among` those looked at from the start to 90
/// or higher: at most `most` at one level, and never more than `gap` levels apart.
fn opens_something_new(name: &str, most: u32, gap: u32, among: fn(&ActionDef) -> bool) {
    let content = content();
    let Some((skill, _)) = content.skills.find(name) else {
        panic!("no {name}");
    };
    let mut at: BTreeMap<u32, u32> = BTreeMap::new();
    for def in works(&content).filter(|def| def.skill == skill && among(def)) {
        *at.entry(opens(def)).or_default() += 1;
    }
    let levels: Vec<u32> = at.keys().copied().collect();
    assert_eq!(levels.first(), Some(&0), "{name}");
    assert!(levels.last() >= Some(&90), "{name}: {levels:?}");
    let long = levels.windows(2).find(|w| w[1] - w[0] > gap);
    assert_eq!(long, None, "{name}: {levels:?}");
    // What a new cook starts with is the exception.
    let many = at.iter().find(|&(&l, &n)| l > 1 && n > most);
    assert_eq!(many, None, "{name}: {at:?}");
}

/// What opens after something made of it, and why it may.
const AFTER: [(&str, &str); 3] = [
    // The recipe is one over all metals: a stone in copper waits for its stone.
    ("cut_", "set_"),
    // A mixed metal opens by its own rank, and is shown before its ores are.
    ("lump_", "alloy_"),
    // Fitting a tool's parts together asks for no level: making them does.
    ("", "assemble_"),
];

/// What is made of something only the same skill makes doesn't open before it does.
#[test]
fn nothing_opens_before_what_it_is_made_of() {
    let content = content();
    let mut bad = Vec::new();
    let mut looked = 0;
    for def in works(&content) {
        // A station takes what each of its courses does.
        let project = def.project.map(|p| content.projects.get(p));
        let parts = project.into_iter().flat_map(|p| &p.parts);
        for input in def.inputs.iter().chain(parts.flat_map(|p| &p.inputs)) {
            let Input::Item { item, .. } = input else {
                continue;
            };
            let of = &content.items.get(*item).id;
            let may =
                |(part, whole): &(&str, &str)| of.starts_with(part) && def.id.starts_with(whole);
            if AFTER.iter().any(may) {
                continue;
            }
            // The level of each piece of work that gives it; none if it is had
            // another way too.
            let givers = content.givers.get(item).into_iter().flatten();
            let levels = givers.map(|g| match g.by {
                Giver::Work { action, .. } => {
                    let by = content.actions.get(action);
                    (by.skill == def.skill).then(|| opens(by))
                }
                _ => None,
            });
            let levels: Option<Vec<u32>> = levels.collect();
            let Some(first) = levels.and_then(|all| all.into_iter().min()) else {
                continue;
            };
            looked += 1;
            if first > opens(def) {
                bad.push(format!("{} at {}: {of} at {first}", def.id, opens(def)));
            }
        }
    }
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
    assert!(looked > 5 || !game::has_private_files(), "{looked}");
}

/// A save of every level of the skills there were, each on its own height, comes
/// back with the best of those that became one, once.
#[test]
fn an_old_save_keeps_the_best_of_the_skills_that_became_one() {
    let content = content();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let was = were(&content).into_iter().filter_map(|from| {
        let to = content.renames.get(RenameKind::Skill, from)?;
        Some((from.to_owned(), to.to_owned()))
    });
    let was: Vec<(String, String)> = was.collect();
    assert!(was.iter().any(|(from, _)| from == "joinery"), "{was:?}");
    for turn in 0..3usize {
        let mut file = SaveFile::of(&Sim::new(content.clone(), 3), &made, &SaveMeta::default());
        let mut best: BTreeMap<String, u32> = BTreeMap::new();
        let mut hours: BTreeMap<String, u64> = BTreeMap::new();
        let into: BTreeSet<&String> = was.iter().map(|(_, to)| to).collect();
        let all = was.iter().map(|(from, to)| (from, to));
        let all = all.chain(into.iter().map(|to| (*to, *to)));
        for (n, (from, to)) in all.enumerate() {
            let level = 5 + u32::try_from((n * 17 + turn * 31) % 80).unwrap_or(0);
            let points = Pts::points(level).0;
            file.world.skills.insert(from.clone(), points);
            let had = best.entry(to.clone()).or_default();
            *had = points.max(*had);
            file.world
                .pets
                .worked
                .insert(from.clone(), 1_000 + u64::from(level));
            *hours.entry(to.clone()).or_default() += 1_000 + u64::from(level);
        }
        let (sim, meta, notes) = match save::from_text(content.clone(), &file.to_text()) {
            Ok(loaded) => loaded,
            Err(e) => panic!("{e:?}"),
        };
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        assert_ne!(notes.joined, []);
        for (id, points) in best {
            let Some((skill, _)) = content.skills.find(&id) else {
                panic!("no {id}");
            };
            assert_eq!(sim.world.skill(skill).0, points, "{id}");
            assert_eq!(sim.world.pets.worked(skill).0, hours[&id], "{id}");
        }
        let again = save::to_text(&sim, &made, &meta);
        let Ok((back, _, notes)) = save::from_text(content.clone(), &again) else {
            panic!("not read again");
        };
        assert_eq!(back.world, sim.world);
        assert_eq!(notes.joined, []);
    }
}

/// Stone cutting is Masonry's (ticket 0696): the block being cut goes on; what was done
/// stays; the chisel picked for the one skill is picked for the other; and its pet stays,
/// shown, and helps.
#[test]
fn a_stone_cutters_save_goes_on_as_a_masons() {
    let content = content();
    let find = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let (Some((cut, def)), Some(masonry)) =
        (content.actions.find("cut_stone_block"), find("masonry"))
    else {
        return;
    };
    assert_eq!(def.skill, masonry);
    let Some((chisel, _)) = content.items.find("crude_stone_chisel") else {
        panic!("no chisel");
    };
    let Some((shard, _)) = content.items.find("rock_shard") else {
        panic!("no shards");
    };
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.grant(&content, chisel, 1, Ql(20 * Ql::SCALE));
    sim.world.grant(&content, shard, 500, Ql(20 * Ql::SCALE));
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    let world = &mut file.world;
    let level = |level: u32| Pts::points(level).0;
    world.skills.insert("stone_cutting".to_owned(), level(40));
    world.skills.insert("masonry".to_owned(), level(12));
    world.skills.insert("mining".to_owned(), level(30));
    world.familiarity.insert("cut_stone_block".to_owned(), 321);
    let found = rules::pets::FoundDto { at: 5, after: 7 };
    world.pets.found.insert("stone_cutting".to_owned(), found);
    world.pets.shown = Some("stone_cutting".to_owned());
    world.settings.tools.push(rules::gear::pick::ToolPickDto {
        kind: "stone_chisel".to_owned(),
        skill: "stone_cutting".to_owned(),
        item: "crude_stone_chisel".to_owned(),
    });
    let work = save::dto::ActivityDto {
        kind: "working".to_owned(),
        work: Some(save::dto::WorkDto {
            action: "cut_stone_block".to_owned(),
            timer: save::dto::TimerDto {
                left: 5,
                length: 100,
            },
            ..save::dto::WorkDto::default()
        }),
        ..world.activity.clone()
    };
    world.activity = work;
    let (mut sim, meta, notes) = match save::from_text(content.clone(), &file.to_text()) {
        Ok(loaded) => loaded,
        Err(e) => panic!("{e:?}"),
    };
    assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
    let joined = [("stone_cutting".to_owned(), "masonry".to_owned())];
    assert_eq!(notes.joined, joined);
    assert!(!notes.stopped);
    assert_eq!(sim.world.skill(masonry), Pts::points(40));
    assert_eq!(sim.world.familiarity.get(&cut), Some(&321));
    let Some(kind) = content.tool_kinds.get("stone_chisel") else {
        panic!("no chisels");
    };
    let pick = rules::gear::pick::ToolPick::Item(chisel);
    assert_eq!(sim.world.settings.tools.own(kind, masonry), Some(pick));
    let Some(pet) = sim.world.pets.shown_old else {
        panic!("its pet is not shown");
    };
    assert!(rules::pets::old_helps(&content, &sim.world, pet));
    // The work goes on, and teaches Masonry.
    assert!(sim.apply(&Command::Advance { steps: 3_600 }).is_ok());
    assert!(sim.world.familiarity[&cut] > 321);
    assert!(sim.world.skill(masonry) > Pts::points(40));
}

/// Lessons in both Stone cutting and Masonry, or Baking and Cooking (tickets 0696, 0698,
/// 0705): the higher count stays, what the other's cost comes back in coins, once, and
/// the load says so.
#[test]
fn lessons_in_a_skill_that_became_another_too_are_paid_back() {
    lessons_paid_back("stone_cutting", "masonry");
    lessons_paid_back("baking", "cooking");
}

fn lessons_paid_back(was: &str, is: &str) {
    let content = content();
    let find = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let (Some(now_is), Some(def)) = (find(is), &content.lessons) else {
        return;
    };
    assert_eq!(find(was), None);
    let price = |n: u32| {
        let shops = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
        let mut own = shops.filter(|o| o.give == Give::Lesson(now_is));
        own.next().map(|offer| total_price(offer, 0, n))
    };
    // Some lessons are in the private files.
    if !game::has_private_files() && price(1).is_none() {
        return;
    }
    assert_eq!(price(1), Some(def.price.copper_up()));
    for (cut, laid, kept, back) in [(3, 7, 7, 3), (7, 3, 7, 3), (10, 10, 10, 10), (4, 0, 4, 0)] {
        let sim = Sim::new(content.clone(), 3);
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
        let own = [(was, cut), (is, laid)];
        let own = own.into_iter().filter(|(_, n)| *n > 0);
        let own = own.map(|(id, n)| (id.to_owned(), n));
        file.world.lessons.extend(own);
        let read =
            |text: &str| save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"));
        let (now, meta, notes) = read(&file.to_text());
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        assert_eq!(now.world.lessons.count(now_is), kept);
        assert_eq!(now.world.lessons.learned.len(), 1);
        assert_eq!(Some(notes.lessons), price(back));
        assert_eq!(now.world.coins.0, sim.world.coins.0 + notes.lessons.0);
        let (again, _, notes) = read(&save::to_text(&now, &made, &meta));
        assert_eq!(notes.lessons, Coins(0), "once");
        assert_eq!(again.world, now.world);
    }
}

/// A save from when Baking was a skill, at these levels of the two, with a full larder and
/// every tool.
fn bakers_save(content: &Arc<Content>, baking: u32, cooking: u32) -> SaveFile {
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.bank.slots = 5_000;
    for (item, def) in content.items.iter() {
        let count = if def.stack { 100_000 } else { 1 };
        if def.stack || def.tool.is_some() {
            sim.world.grant(content, item, count, Ql(50 * Ql::SCALE));
        }
    }
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    for (skill, level) in [("baking", baking), ("cooking", cooking)] {
        let points = Pts::points(level).0;
        file.world.skills.insert(skill.to_owned(), points);
    }
    file
}

/// Work on `action`, saved a few steps before it is done.
fn at_work(file: &SaveFile, action: &str) -> save::dto::ActivityDto {
    save::dto::ActivityDto {
        kind: "working".to_owned(),
        work: Some(save::dto::WorkDto {
            action: action.to_owned(),
            timer: save::dto::TimerDto {
                left: 5,
                length: 100,
            },
            ..save::dto::WorkDto::default()
        }),
        ..file.world.activity.clone()
    }
}

/// Baking is Cooking's (ticket 0705): what was done and found stays, and the pet that came
/// by it stays, shown, and helps. Of a pan picked for each, Cooking's own holds; one picked
/// for Baking alone is Cooking's now.
#[test]
fn a_bakers_save_goes_on_as_a_cooks() {
    let content = content();
    let Some((oatcakes, def)) = content.actions.find("make_oatcakes") else {
        return;
    };
    let Some((cooking, _)) = content.skills.find("cooking") else {
        panic!("no cooking");
    };
    assert_eq!(def.skill, cooking);
    let Some(kind) = content.tool_kinds.get("frying_pan") else {
        panic!("no pans");
    };
    let pans = ["frying_pan", "frying_pan_bronze"];
    for (cooks, holds) in [(None, 0), (Some(1), 1)] {
        let mut file = bakers_save(&content, 40, 12);
        let world = &mut file.world;
        world.familiarity.insert("make_oatcakes".to_owned(), 321);
        world.kitchen.learned.insert("make_feast_pie".to_owned());
        world.pets.worked.insert("baking".to_owned(), 700);
        world.pets.worked.insert("cooking".to_owned(), 90);
        let found = rules::pets::FoundDto { at: 5, after: 7 };
        world.pets.found.insert("baking".to_owned(), found);
        world.pets.shown = Some("baking".to_owned());
        let row = |skill: &str, n: usize| rules::gear::pick::ToolPickDto {
            kind: "frying_pan".to_owned(),
            skill: skill.to_owned(),
            item: pans[n].to_owned(),
        };
        // As a save has them: by the skills' order, Cooking's first.
        let picks = cooks.map(|n| row("cooking", n));
        let picks = picks.into_iter().chain([row("baking", 0)]);
        world.settings.tools.extend(picks);
        let (sim, meta, notes) = match save::from_text(content.clone(), &file.to_text()) {
            Ok(loaded) => loaded,
            Err(e) => panic!("{e:?}"),
        };
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        let joined = [("baking".to_owned(), "cooking".to_owned())];
        assert_eq!(notes.joined, joined);
        assert_eq!(sim.world.skill(cooking), Pts::points(40));
        assert_eq!(sim.world.pets.worked(cooking).0, 790);
        assert_eq!(sim.world.familiarity.get(&oatcakes), Some(&321));
        let pie = content.actions.find("make_feast_pie").map(|(id, _)| id);
        assert!(pie.is_some_and(|pie| rules::kitchen::knows(&content, &sim.world, pie)));
        let Some((held, _)) = content.items.find(pans[holds]) else {
            panic!("no {}", pans[holds]);
        };
        let pick = rules::gear::pick::ToolPick::Item(held);
        assert_eq!(sim.world.settings.tools.own(kind, cooking), Some(pick));
        let Some(pet) = sim.world.pets.shown_old else {
            panic!("its pet is not shown");
        };
        assert!(rules::pets::old_helps(&content, &sim.world, pet));
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let again = save::to_text(&sim, &made, &meta);
        let Ok((back, _, notes)) = save::from_text(content.clone(), &again) else {
            panic!("not read again");
        };
        assert_eq!(back.world, sim.world);
        assert_eq!(notes.joined, []);
    }
}

/// Far on in one of Baking and Cooking and new to the other (ticket 0705): all that either
/// opened is open, no tab is closed, and a dish of either goes on under way, waiting behind
/// an errand, or away.
#[test]
fn a_save_far_on_in_baking_or_cooking_alone_locks_and_stops_nothing() {
    let content = content();
    let (Some((cooking, _)), Some(_)) = (
        content.skills.find("cooking"),
        content.actions.find("make_fish_pie"),
    ) else {
        return;
    };
    for (baking, cook, doing) in [(70, 5, "make_fish_pie"), (5, 70, "make_stuffed_cabbage")] {
        for how in ["under way", "waiting", "away"] {
            let mut file = bakers_save(&content, baking, cook);
            let work = at_work(&file, doing);
            if how == "waiting" {
                file.world.back = Some(work);
            } else {
                file.world.activity = work;
            }
            let load = |file: &SaveFile| match save::from_text(content.clone(), &file.to_text()) {
                Ok(loaded) => loaded,
                Err(e) => panic!("{e:?}"),
            };
            let (mut sim, _, notes) = load(&file);
            assert!(!notes.stopped, "{doing} {how}");
            for (id, def) in content.actions.iter() {
                let own = |r: &Req| matches!(r, Req::Skill(skill, _) if *skill == cooking);
                if def.skill == cooking && def.requires.iter().all(own) && opens(def) <= 70 {
                    assert!(sim.unlocked(id), "{} is locked", def.id);
                }
            }
            let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
            let text = Text::over(&ctx, &content.text);
            let ui = UiState {
                page: PageRef::from_id("cooking"),
                ..UiState::default()
            };
            let view = page_view(&ui.page, &text, &sim, &ui);
            let mut tabs = view.tabs().iter();
            assert!(tabs.any(|t| t.id == "baking"), "{doing}");
            assert!(view.tabs().iter().all(|t| t.closed.is_none()), "{doing}");
            let Some((action, _)) = content.actions.find(doing) else {
                panic!("no {doing}");
            };
            let done = |sim: &Sim| sim.world.familiarity.get(&action).copied().unwrap_or(0);
            if how == "away" {
                assert!(sim.apply(&Command::Away { seconds: 3_600 }).is_ok());
                assert!(sim.apply(&Command::CatchUp { steps: 400 }).is_ok());
                // Closed and opened again before the time away was played.
                let made = Made::new("tests", ContentHash(content.fingerprint));
                let before = SaveFile::of(&sim, &made, &SaveMeta::default());
                sim = load(&before).0;
                assert!(sim.apply(&Command::CatchUp { steps: 40_000 }).is_ok());
            } else {
                assert!(sim.apply(&Command::Advance { steps: 3_600 }).is_ok());
            }
            assert!(done(&sim) > 1, "{doing} {how}: {}", done(&sim));
            assert!(!sim.world.activity.is_idle(), "{doing} {how}");
            assert!(sim.world.skill(cooking) > Pts::points(70), "{doing} {how}");
        }
    }
}

/// The oven takes the bakes from the campfire, as when they were a skill of their own, and
/// no other work of Cooking (ticket 0705).
#[test]
fn an_oven_bakes_and_cooks_nothing_else() {
    let content = content();
    let Some((oven, _)) = content.projects.find("oven") else {
        return;
    };
    let Some((grade, _)) = content.projects.find("oven_4") else {
        panic!("no oven to build");
    };
    let mut sim = Sim::new(content.clone(), 3);
    let ql = Ql(80 * Ql::SCALE);
    sim.world.projects.built.insert(grade, ql);
    let (mut bakes, mut others) = (0, 0);
    let page = content.pages.iter().find(|(_, p)| p.id == "cooking");
    let hosts = page.map_or(&[][..], |(_, p)| &p.hosts);
    for (_, def) in content.actions.iter() {
        if !hosts.contains(&def.skill) || def.station.is_none() {
            continue;
        }
        let bake = def.tab.as_deref() == Some("baking");
        let at = rules::fires::at(&content, &sim.world, def);
        assert_eq!(at == Some(oven), bake, "{}: {at:?}", def.id);
        *(if bake { &mut bakes } else { &mut others }) += 1;
    }
    assert!(bakes > 150 && others > 300, "{bakes} {others}");
}

/// Far on in Stone cutting and new to Masonry (ticket 0696): all that either opened stays
/// open, a stone of level 48 and a kiln go on, and the pages show no tab as closed.
#[test]
fn a_save_far_on_in_stone_cutting_alone_locks_and_stops_nothing() {
    let content = content();
    let Some((masonry, _)) = content.skills.find("masonry") else {
        panic!("no masonry");
    };
    if content.actions.find("cut_stone_block").is_none() {
        return;
    }
    for doing in ["cut_marble_block", "raise_kiln_1"] {
        let Some((action, def)) = content.actions.find(doing) else {
            panic!("no {doing}");
        };
        let mut sim = Sim::new(content.clone(), 3);
        sim.world.bank.slots = 5_000;
        for (item, def) in content.items.iter() {
            let count = if def.stack { 100_000 } else { 1 };
            if def.stack || def.tool.is_some() {
                sim.world.grant(&content, item, count, Ql(50 * Ql::SCALE));
            }
        }
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
        let level = |level: u32| Pts::points(level).0;
        for (skill, at) in [
            ("stone_cutting", 70),
            ("masonry", 5),
            ("mining", 30),
            ("digging", 30),
        ] {
            file.world.skills.insert(skill.to_owned(), level(at));
        }
        file.world.activity = save::dto::ActivityDto {
            kind: "working".to_owned(),
            work: Some(save::dto::WorkDto {
                action: doing.to_owned(),
                timer: save::dto::TimerDto {
                    left: 5,
                    length: 100,
                },
                ..save::dto::WorkDto::default()
            }),
            ..file.world.activity.clone()
        };
        let (mut sim, _, notes) = match save::from_text(content.clone(), &file.to_text()) {
            Ok(loaded) => loaded,
            Err(e) => panic!("{e:?}"),
        };
        assert!(!notes.stopped, "{doing}");
        for (id, def) in content.actions.iter() {
            // What opens at a level of Masonry alone.
            let own = |r: &Req| matches!(r, Req::Skill(skill, _) if *skill == masonry);
            if def.skill == masonry && def.requires.iter().all(own) && opens(def) <= 70 {
                assert!(sim.unlocked(id), "{} is locked", def.id);
            }
        }
        let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &content.text);
        for page in ["bank", "homestead", "masonry"] {
            let ui = UiState {
                page: PageRef::from_id(page),
                ..UiState::default()
            };
            let view = page_view(&ui.page, &text, &sim, &ui);
            let shut: Vec<_> = view.tabs().iter().filter(|t| t.closed.is_some()).collect();
            assert!(shut.is_empty(), "{page}: {shut:?}");
        }
        let done = |sim: &Sim| sim.world.familiarity.get(&action).copied().unwrap_or(0);
        let hour = sim.apply(&Command::Advance { steps: 3_600 });
        assert!(hour.is_ok(), "{doing}");
        assert!(done(&sim) > 1, "{doing}: {} done", done(&sim));
        // A kiln stops when it is built.
        assert!(
            def.project.is_some() || !sim.world.activity.is_idle(),
            "{doing}"
        );
    }
}

/// The three fighting styles are no skills (ticket 0716). A save from before, in a fight or
/// away in one: Fighting keeps the highest of the four levels, the style chosen stays, what
/// lessons in the others cost comes back once, and the fight goes on to the step.
#[test]
fn a_fighters_save_keeps_its_best_level_and_its_style_and_fights_on() {
    let content = content();
    let find = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let (Some(fighting), Some((area, _)), Some((foe, _))) = (
        find("fighting"),
        content.areas.find("woodland_edge"),
        content.creatures.find("large_rat"),
    ) else {
        panic!("no Fighting, place or foe");
    };
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let read =
        |text: &str| save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"));
    let styles = ["footwork", "onslaught", "guard"];
    assert!(styles.iter().all(|id| find(id).is_none()));
    // Fighting's level and its lessons, then the styles'.
    for (levels, lessons) in [
        ([31, 30, 2, 1], [0, 0, 0, 0]),
        ([52, 50, 61, 7], [3, 2, 5, 0]),
    ] {
        for (mode, away) in FightMode::ALL.into_iter().zip([false, true, false]) {
            let best = levels.into_iter().max().map_or(Pts::ZERO, Pts::points);
            let mut sim = Sim::new(content.clone(), 3);
            sim.world.skills[usize::from(fighting.0)] = best;
            let mut steps = vec![
                Command::Fight(FightCmd::Style(mode)),
                Command::Fight(FightCmd::Engage {
                    area,
                    creature: Some(foe),
                }),
                Command::Advance { steps: 1_000 },
            ];
            if away {
                steps.push(Command::Away { seconds: 7_200 });
                steps.push(Command::CatchUp { steps: 100_000 });
            }
            for command in &steps {
                assert_eq!(sim.apply(command).err(), None, "{command:?}");
            }
            // `sim` is as if there had been but one level; its save tells of four.
            let best = sim.world.skill(fighting).0;
            let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
            let most = levels.into_iter().max();
            for (n, id) in ["fighting"].into_iter().chain(styles).enumerate() {
                let points = if Some(levels[n]) == most {
                    best
                } else {
                    Pts::points(levels[n]).0
                };
                file.world.skills.insert(id.to_owned(), points);
                if lessons[n] > 0 {
                    file.world.lessons.insert(id.to_owned(), lessons[n]);
                }
            }
            let (mut now, meta, notes) = read(&file.to_text());
            assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
            assert!(!notes.stopped);
            assert_eq!(now.world.skill(fighting).0, best);
            assert_eq!(now.world.hunt.style, mode);
            assert_eq!(
                now.world.lessons.count(fighting),
                lessons[0].max(lessons[2])
            );
            let offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
            let mut own = offers.filter(|o| o.give == Give::Lesson(fighting));
            let back = own.next().map_or(0, |offer| {
                total_price(offer, 0, lessons[0]).0 + total_price(offer, 0, lessons[1]).0
            });
            assert_eq!(notes.lessons, Coins(back));
            assert_eq!(now.world.coins.0, sim.world.coins.0 + back);
            let (again, _, notes) = read(&save::to_text(&now, &made, &meta));
            assert_eq!((notes.lessons, notes.joined.len()), (Coins(0), 0), "once");
            assert_eq!(again.world, now.world);
            // Nothing but the lessons sets it apart from one that never had the skills.
            now.world.coins = sim.world.coins;
            now.world.lessons = sim.world.lessons.clone();
            assert_eq!(now.world, sim.world);
            let on = if away {
                Command::CatchUp { steps: 400_000 }
            } else {
                Command::Advance { steps: 20_000 }
            };
            let kills = now.world.stats.kills;
            assert!(now.apply(&on).is_ok() && sim.apply(&on).is_ok());
            assert_eq!(now.world, sim.world);
            assert!(now.world.stats.kills > kills, "the fight stopped");
        }
    }
}

/// What the first `n` lessons in the skill `id` cost.
fn lessons_cost(content: &Content, id: &str, n: u32) -> u64 {
    let skill = content.skills.find(id).map(|(skill, _)| skill);
    let mut offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
    let own = offers.find(|o| skill.is_some_and(|skill| o.give == Give::Lesson(skill)));
    // Some lessons are in the private files, and nothing is paid back for them.
    if own.is_none() && !game::has_private_files() {
        return 0;
    }
    own.map_or_else(|| panic!("no lessons in {id}"), |o| total_price(o, 0, n).0)
}

/// Puts a level in each skill that was cut into `file`, and the lessons `taught`.
fn with_what_was_cut(content: &Content, file: &mut SaveFile, taught: &BTreeMap<&str, u32>) {
    for id in CUT {
        assert!(content.skills.find(id).is_none(), "{id}");
        file.world.skills.insert(id.to_owned(), Pts::points(77).0);
    }
    for (id, lessons) in taught {
        assert!(CUT.contains(id), "{id}");
        file.world.lessons.insert((*id).to_owned(), *lessons);
    }
}

/// Tailoring, Thievery and Devotion are pages alone (ticket 0748): their skills stand by
/// themselves, and a save keeps the level and the lessons of each.
#[test]
fn a_save_from_before_the_pages_were_no_skills_keeps_what_their_skills_had() {
    let content = content();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let sim = Sim::new(content.clone(), 3);
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    let pages = [
        ("tailoring", ["cloth_tailoring", "leatherworking"]),
        ("thievery", ["lockpicking", "stealing"]),
        ("shrine", ["prayer", "channeling"]),
    ];
    for (n, id) in (20..).zip(pages.iter().flat_map(|(_, own)| own)) {
        file.world.skills.insert((*id).to_owned(), Pts::points(n).0);
        file.world.lessons.insert((*id).to_owned(), 2);
    }
    for id in ["tailoring", "thievery", "devotion"] {
        file.world.skills.insert(id.to_owned(), Pts::points(60).0);
    }
    let read = save::from_text(content.clone(), &file.to_text());
    let (now, _, notes) = read.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(notes.cut.len(), 3, "{:?}", notes.cut);
    assert_eq!(notes.joined, []);
    for (n, (page, id)) in (20..).zip(pages.iter().flat_map(|(p, own)| own.map(|id| (p, id)))) {
        let (skill, def) = content.skills.find(id).unwrap_or_else(|| panic!("no {id}"));
        assert_eq!(now.world.skill(skill), Pts::points(n), "{id}");
        assert_eq!(now.world.lessons.count(skill), 2, "{id}");
        assert_eq!(def.parent, None, "{id}");
        let (_, page) = content
            .pages
            .find(page)
            .unwrap_or_else(|| panic!("no {page}"));
        assert!(page.hosts.len() == 2 && page.hosts.contains(&skill), "{id}");
    }
}

/// The fighting styles, Baking, Herb picking, the tools' skills and Shield blows in one save
/// (tickets 0705, 0714 to 0716): each that was joined goes to its own skill and none into
/// another's, those that were cut leave nothing, the lessons of all are paid back in one sum,
/// the fight and its style go on, and all of it happens once.
#[test]
fn a_save_with_all_that_was_joined_or_cut_loses_none_of_it() {
    let content = content();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let read =
        |text: &str| save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"));
    let (Some((area, _)), Some((foe, _))) = (
        content.areas.find("woodland_edge"),
        content.creatures.find("large_rat"),
    ) else {
        panic!("no place or foe");
    };
    let mut sim = Sim::new(content.clone(), 3);
    if let Some((fighting, _)) = content.skills.find("fighting") {
        sim.world.skills[usize::from(fighting.0)] = Pts::points(61);
    }
    for command in [
        Command::Fight(FightCmd::Style(FightMode::Guard)),
        Command::Fight(FightCmd::Engage {
            area,
            creature: Some(foe),
        }),
        Command::Advance { steps: 1_000 },
    ] {
        assert_eq!(sim.apply(&command).err(), None, "{command:?}");
    }
    // Each skill there is, with those that became it: level, lessons and hours.
    let families = [
        (
            [
                ("fighting", 52, 3, 10),
                ("footwork", 50, 2, 20),
                ("onslaught", 61, 5, 30),
                ("guard", 7, 0, 40),
            ]
            .as_slice(),
            (61, 5, 100),
        ),
        (
            [("cooking", 12, 1, 5), ("baking", 44, 4, 6)].as_slice(),
            (44, 4, 11),
        ),
        (
            [("foraging", 35, 2, 7), ("herb_picking", 20, 1, 8)].as_slice(),
            (35, 2, 15),
        ),
    ];
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    for (id, level, lessons, hours) in families.iter().flat_map(|(all, _)| all.iter()) {
        let world = &mut file.world;
        let points = Pts::points(*level).0;
        world.skills.insert((*id).to_owned(), points);
        world.pets.worked.insert((*id).to_owned(), *hours);
        if *lessons > 0 {
            world.lessons.insert((*id).to_owned(), *lessons);
        }
    }
    // What was cut: high levels, and lessons in a few.
    let taught = BTreeMap::from([("pickaxe", 1), ("shovel", 3), ("shield_blows", 5)]);
    with_what_was_cut(&content, &mut file, &taught);
    let (mut now, meta, notes) = read(&file.to_text());
    // The save keeps those levels aside, and nothing else.
    let aside: BTreeSet<_> = meta.orphans.keys().cloned().collect();
    assert_eq!(aside, CUT.map(|id| format!("skill:{id}")).into());
    assert!(!notes.stopped);
    assert_eq!(notes.joined.len(), 5, "{:?}", notes.joined);
    assert_eq!(notes.cut.len(), CUT.len(), "{:?}", notes.cut);
    // The lessons in what was cut come back whole: each skill's cost the same.
    let price = |n: &u32| lessons_cost(&content, "mining", *n);
    let mut paid: u64 = taught.values().map(price).sum();
    assert!(paid > 0);
    for (all, (level, lessons, hours)) in families.iter().copied() {
        let id = all[0].0;
        let Some((skill, _)) = content.skills.find(id) else {
            panic!("no {id}");
        };
        assert_eq!(now.world.skill(skill), Pts::points(level), "{id}");
        assert_eq!(now.world.lessons.count(skill), lessons, "{id}");
        assert_eq!(now.world.pets.worked(skill).0, hours, "{id}");
        for (was, ..) in &all[1..] {
            assert!(content.skills.find(was).is_none(), "{was}");
            let joined = (was.to_string(), id.to_owned());
            assert!(notes.joined.contains(&joined), "{joined:?}");
        }
        // All but the highest count of the family comes back.
        let price = |n: u32| lessons_cost(&content, id, n);
        let every: u64 = all.iter().map(|(_, _, n, _)| price(*n)).sum();
        paid += every - price(lessons);
    }
    // No other skill has a level or a lesson from what is gone.
    for (skill, def) in content.skills.iter() {
        if families.iter().all(|(all, _)| all[0].0 != def.id) {
            assert_eq!(now.world.skill(skill), sim.world.skill(skill), "{}", def.id);
            assert_eq!(now.world.lessons.count(skill), 0, "{}", def.id);
        }
    }
    // What some lessons cost is in the private files.
    if game::has_private_files() {
        assert_eq!(notes.lessons, Coins(paid));
    }
    assert_eq!(now.world.coins.0, sim.world.coins.0 + notes.lessons.0);
    let (again, _, notes) = read(&save::to_text(&now, &made, &meta));
    assert_eq!((notes.lessons, notes.joined.len()), (Coins(0), 0), "once");
    assert_eq!(notes.cut, [""; 0], "once");
    assert_eq!(again.world, now.world);
    // The fight goes on in the style it was in.
    assert_eq!(now.world.hunt.style, FightMode::Guard);
    let kills = now.world.stats.kills;
    assert!(now.apply(&Command::Advance { steps: 20_000 }).is_ok());
    assert!(now.world.stats.kills > kills, "the fight stopped");
}

/// What was cut in ticket 0715: the tools' skills and one nothing used.
const CUT: [&str; 16] = [
    "climbing",
    "mapmaking",
    "tailoring",
    "thievery",
    "devotion",
    "hammer",
    "pickaxe",
    "saw",
    "carving_knife",
    "skinning_knife",
    "shovel",
    "rake",
    "scythe",
    "sickle",
    "stone_chisel",
    "shield_blows",
];

/// A save with the tools' skills (ticket 0715) goes on without them: the other levels stay,
/// lessons in them are paid back once, and the work under way, waiting or away goes on.
#[test]
fn a_save_with_the_tools_skills_goes_on_without_them() {
    let content = content();
    let find = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let (Some(mining), Some(pickaxe)) = (find("mining"), content.items.find("pickaxe")) else {
        panic!("no mining");
    };
    for id in CUT {
        assert!(find(id).is_none(), "{id} is there still");
        assert!(content.text.contains_key(&format!("was.{id}")), "{id}");
    }
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.grant(&content, pickaxe.0, 1, Ql(20 * Ql::SCALE));
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    let world = &mut file.world;
    for id in CUT {
        world.skills.insert(id.to_owned(), 18_700_000);
    }
    world.skills.insert("mining".to_owned(), 33_000_000);
    world.lessons.insert("shovel".to_owned(), 3);
    world.lessons.insert("shield_blows".to_owned(), 2);
    let work = |action: &str, due: bool| save::dto::ActivityDto {
        kind: "working".to_owned(),
        work: Some(save::dto::WorkDto {
            action: action.to_owned(),
            due,
            timer: save::dto::TimerDto {
                left: 5,
                length: 100,
            },
            ..save::dto::WorkDto::default()
        }),
        ..world.activity.clone()
    };
    // An errand with the carving knife, and what waits for it to be over.
    let (errand, waits) = (work("carve_shaft", true), work("mine_rock", false));
    (world.activity, world.back) = (errand, Some(waits));
    let load = |text: &str| match save::from_text(content.clone(), text) {
        Ok(loaded) => loaded,
        Err(e) => panic!("{e:?}"),
    };
    let (mut sim, meta, notes) = load(&file.to_text());
    assert_eq!((notes.stopped, &notes.joined), (false, &Vec::new()));
    assert_eq!(sim.world.skill(mining), Pts(33_000_000));
    // Three lessons and two: each skill's cost the same.
    let shops = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
    let mut own = shops.filter(|o| o.give == Give::Lesson(mining));
    let Some(offer) = own.next() else {
        panic!("no lessons in Mining");
    };
    let paid = total_price(offer, 0, 3).0 + total_price(offer, 0, 2).0;
    assert_eq!(notes.lessons, Coins(paid));
    assert_eq!(sim.world.coins.0, file.world.coins + paid);
    let (again, _, notes) = load(&save::to_text(&sim, &made, &meta));
    assert_eq!(again.world, sim.world, "the same again");
    assert_eq!(notes.lessons, Coins(0), "once");
    // The errand is done, then it mines, here and away.
    let done = |sim: &Sim, id: &str| {
        let (action, _) = content
            .actions
            .find(id)
            .unwrap_or_else(|| panic!("no {id}"));
        sim.world.familiarity.get(&action).copied().unwrap_or(0)
    };
    assert!(!sim.world.back.is_idle());
    assert!(sim.apply(&Command::Advance { steps: 36_000 }).is_ok());
    let here = done(&sim, "mine_rock");
    assert!(here > 1);
    assert!(sim.apply(&Command::Away { seconds: 600 }).is_ok());
    while sim.world.away.is_some() {
        assert!(sim.apply(&Command::CatchUp { steps: 3_600 }).is_ok());
    }
    assert!(done(&sim, "mine_rock") > here);
}

/// Only a weapon used as a tool has a skill to raise (ticket 0715): a hatchet, Axes. The nine
/// kinds that had one of their own add practice, the same for every metal, and no other does.
#[test]
fn a_tool_adds_practice_or_a_weapons_skill_and_no_skill_of_its_own() {
    let content = content();
    let practice = &content.tuning.core.tool_practice;
    for kind in practice.iter().map(|own| &own.kind) {
        let known = content.tool_kinds.get(kind).is_some();
        // The rake and the scythe are private files'.
        assert!(
            known || ["rake", "scythe"].contains(&kind.as_str()),
            "{kind}"
        );
    }
    let mut felling = 0;
    for (_, item) in content.items.iter() {
        let Some(tool) = &item.tool else { continue };
        let Some(skill) = tool.skill else { continue };
        assert_eq!(item.fights_with(), Some(skill), "{}", item.id);
        assert_eq!(content.tool_kinds.name(tool.kind), "felling", "{}", item.id);
        assert_eq!(content.skills.get(skill).id, "axes", "{}", item.id);
        felling += 1;
    }
    assert!(felling >= 2);
    assert!(!practice.iter().any(|own| own.kind == "felling"));
    assert_eq!(practice.len(), 9);
}

/// What the smiths' locks were, in a save from before they were cut: they are paid for
/// once, the pet and what is in the bank stay, and a bank that is over its room without the
/// box takes no new thing until there is room.
#[test]
fn the_locks_of_an_old_save_are_paid_for_and_an_over_full_bank_loses_nothing() {
    let content = content();
    let Some(vault) = content.gone.get("vault").copied() else {
        return;
    };
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.bank.slots = 40;
    let Some((dear, _)) = content.items.find("silk_trousers") else {
        panic!("no trousers");
    };
    sim.world.grant(&content, dear, 2, Ql(20 * Ql::SCALE));
    for (item, def) in content.items.iter() {
        if def.stack && sim.world.bank.free(&content) > 0 {
            sim.world.grant(&content, item, 5, Ql(20 * Ql::SCALE));
        }
    }
    assert_eq!(sim.world.bank.free(&content), 0);
    // One of the trousers was a vault, which made the bank 18 slots bigger.
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    file.world.bank.slots = 22;
    let trousers = |i: &&mut save::dto::InstanceDto| i.item == "silk_trousers";
    let Some(one) = file.world.bank.instances.iter_mut().rfind(trousers) else {
        panic!("no trousers");
    };
    one.item = "vault".to_owned();
    let ql = Ql(one.ql);
    file.world.skills.insert("locksmithing".to_owned(), 12_345);
    let coins = file.world.coins;
    let load = |text: &str| match save::from_text(content.clone(), text) {
        Ok(loaded) => loaded,
        Err(e) => panic!("{e:?}"),
    };
    let (mut sim, meta, notes) = load(&file.to_text());
    let paid = rules::rarity::gone_worth(&content, vault, Rarity::Common, ql, 1).copper_up();
    assert_eq!(notes.gone, [("vault".to_owned(), 1, paid)]);
    assert!(paid.0 > 0);
    assert_eq!(sim.world.coins.0, coins + paid.0);
    assert!(meta.orphans.keys().any(|k| k.contains("locksmithing")));
    let held = file.world.bank.instances.len() - 1;
    assert_eq!(sim.world.bank.instances.len(), held, "nothing else is lost");
    // Saved and read again it is the same, and is not paid for again.
    let (back, _, notes) = load(&save::to_text(&sim, &made, &meta));
    assert_eq!(back.world, sim.world);
    assert_eq!(notes.gone, []);
    // Nothing new fits until 19 of the 40 stacks are gone.
    let mut sold = 0;
    while !sim.world.bank.has_slots(&content, 1) {
        let mut held = sim.world.bank.stacks.keys().copied();
        let Some(key) = held.find(|key| !content.in_pantry(key.item)) else {
            panic!("no stack is left after {sold}");
        };
        sim.world.bank.stacks.remove(&key);
        sold += 1;
    }
    assert_eq!(sold, 19);
}

/// The most levels between the last part of a thing and the thing (ticket 0763): 99 of 100
/// things keep within it.
const LATE: u32 = 50;

/// The same for a secret dish. None that goes past [`LATE`] is named here: the names are in
/// the private files.
const SECRET_LATE: u32 = 75;

/// What opens later than that, and why it may.
const LATE_ONES: [(&str, &str); 9] = [
    ("cut_cobblestone", "a step of the ladder of paving stones"),
    ("carve_figurehead", "a grand piece out of plain wood"),
    ("make_candle_wheel", "a grand light out of plain candles"),
    ("make_great_lantern", "a grand light, the last of its trade"),
    ("smith_great_anvil", "a grand piece out of plain steel"),
    ("make_mushroom_powder", "a step of the ladder of the mill"),
    ("tan_thick_leather", "a step of the ladder of leathers"),
    ("pepper", "a trader sells its seed from the start"),
    ("ginger", "a trader sells its root from the start"),
];

/// Nothing opens far too late: by the rules' own reckoning over whole chains, the same that
/// says nothing opens too early (ticket 0763).
#[test]
fn nothing_opens_long_after_its_parts() {
    let content = content();
    let points = |level: Pts| level.0 / Pts::SCALE;
    let (mut bad, mut late) = (Vec::new(), BTreeSet::new());
    let waits = opens::waits(&content);
    for wait in &waits {
        let (id, secret) = match wait.by {
            Opener::Work(action) => {
                let def = content.actions.get(action);
                (&def.id, def.hidden)
            }
            Opener::Crop(crop) => (&content.crops.get(crop).id, false),
        };
        let most = if secret { SECRET_LATE } else { LATE };
        let (at, part_at) = (points(wait.at), points(wait.part_at));
        if at.saturating_sub(part_at) <= most {
            continue;
        }
        late.insert(id.as_str());
        if !LATE_ONES.iter().any(|(known, _)| known == id) {
            bad.push(format!("{id} at {at}, {} from {part_at}", wait.part));
        }
    }
    assert!(bad.is_empty(), "opens far too late: {bad:#?}");
    if game::has_private_files() {
        assert!(waits.len() > 1_000, "{}", waits.len());
        let gone = LATE_ONES.iter().find(|(id, _)| !late.contains(id));
        assert_eq!(gone, None, "is late no more: take it out");
    }
}

/// The most levels in which a skill has nothing new, up to 99 (ticket 0763).
const LONG: u32 = 12;

/// The longer stretches there are: the skill, the level of its last new thing before, and
/// why it may.
const LONG_ONES: [(&str, u32, &str); 4] = [
    (
        "boatbuilding",
        60,
        "the parts of a larger ship come after 1.0",
    ),
    ("boatbuilding", 74, "a larger ship comes after 1.0"),
    ("butchering", 1, "it cuts up whatever a fight leaves"),
    ("prospecting", 80, "waits for the pure seams, at 92"),
];

/// No skill goes long with nothing new.
#[test]
fn no_skill_goes_long_without_something_new() {
    // Most of every ladder is in the private files.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let (mut long, mut bad) = (Vec::new(), Vec::new());
    for (skill, levels) in opens::ladders(&content) {
        let id = content.skills.get(skill).id.as_str();
        let levels: Vec<u32> = levels.iter().map(|l| l.0 / Pts::SCALE).collect();
        let next = levels.iter().skip(1).copied().chain([99]);
        for (&from, to) in levels.iter().zip(next) {
            if to.saturating_sub(from) <= LONG {
                continue;
            }
            long.push((id.to_owned(), from));
            let known = LONG_ONES.iter().any(|&(s, at, _)| (s, at) == (id, from));
            if !known {
                bad.push(format!("{id}: nothing new from {from} to {to}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    let has = |&&(id, at, _): &&(&str, u32, &str)| long.contains(&(id.to_owned(), at));
    let gone = LONG_ONES.iter().find(|one| !has(one));
    assert_eq!(gone, None, "is long no more: take it out");
}

/// The skills whose work is spread out (ticket 0792): leather and wood.
const SPREAD: [&str; 7] = [
    "boatbuilding",
    "bowcraft",
    "carpentry",
    "forestry",
    "leatherworking",
    "tracking",
    "woodcutting",
];

/// Above this level they are: the first levels are full on purpose.
const SPREAD_ABOVE: u32 = 35;

/// How many levels are looked at together, and the most things that may open in them.
const NEAR: u32 = 3;
const CROWD: usize = 2;

/// From which level more than that open, and why they may.
const CROWDS: [(&str, u32, &str); 2] = [
    ("leatherworking", 59, "one is a place in the tanning pit"),
    ("leatherworking", 60, "one is a place in the tanning pit"),
];

/// What each skill opens: its work, and the places of its stations and of the grove.
/// Upgrading is one thing over all levels, and left out.
fn openings(content: &Content) -> BTreeMap<SkillId, Vec<(u32, String)>> {
    let mut out: BTreeMap<SkillId, Vec<(u32, String)>> = BTreeMap::new();
    for def in works(content).filter(|def| !matches!(def.kind, ActionKind::Improve)) {
        let all = out.entry(def.skill).or_default();
        all.push((opens(def), def.id.clone()));
    }
    for (_, project) in content.projects.iter() {
        for req in project.station.iter().flat_map(|s| &s.opens) {
            if let Req::Skill(skill, level) = req {
                let place = format!("a place of {}", project.id);
                let all = out.entry(*skill).or_default();
                all.push((level.0 / Pts::SCALE, place));
            }
        }
    }
    if let Some((forestry, _)) = content.skills.find("forestry") {
        let places = (0..rules::grove::PLACES_MOST).filter_map(rules::grove::opens);
        let places = places.map(|level| (u32::from(level), "a place of the grove".to_owned()));
        out.entry(forestry).or_default().extend(places);
    }
    for all in out.values_mut() {
        all.sort();
    }
    out
}

/// Leather and wood open a few things at a time (ticket 0792).
#[test]
fn leather_and_wood_open_no_crowd_of_things() {
    // Most of every ladder is in the private files.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let all = openings(&content);
    let (mut crowds, mut bad) = (BTreeSet::new(), Vec::new());
    for id in SPREAD {
        let found = content.skills.find(id);
        let (skill, _) = found.unwrap_or_else(|| panic!("no {id}"));
        let things = &all[&skill];
        assert!(things.iter().any(|(at, _)| *at > SPREAD_ABOVE), "{id}");
        for from in SPREAD_ABOVE + 1..=99 {
            let near = things
                .iter()
                .filter(|(at, _)| (from..=from + NEAR).contains(at));
            let near: Vec<_> = near.collect();
            // Counted from a level where something opens.
            if near.len() <= CROWD || near[0].0 != from {
                continue;
            }
            crowds.insert((id, from));
            if !CROWDS.iter().any(|&(s, at, _)| (s, at) == (id, from)) {
                bad.push(format!("{id}: {near:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "too much opens at once: {bad:#?}");
    let gone = CROWDS
        .iter()
        .find(|&&(s, at, _)| !crowds.contains(&(s, at)));
    assert_eq!(gone, None, "is a crowd no more: take it out");
}

/// Work, the levels it asks for, and what it may give.
type Filled = (
    &'static str,
    &'static [(&'static str, u32)],
    &'static [&'static str],
);

/// What filled the empty levels (ticket 0774).
const FILLED: [Filled; 11] = [
    ("mine_skyiron", &[("mining", 68)], &["ore_skyiron"]),
    (
        "prospect_skyiron",
        &[("mining", 68), ("prospecting", 46)],
        &[],
    ),
    (
        "alloy_sky_steel",
        &[("mining", 68), ("smithing", 69)],
        &["lump_sky_steel"],
    ),
    (
        "prospect_hollowgold",
        &[("mining", 90), ("prospecting", 68)],
        &[],
    ),
    (
        "search_star_sapphire",
        &[("prospecting", 80)],
        &["sapphire", "star_sapphire"],
    ),
    (
        "cut_star_sapphire",
        &[("jewelry_making", 80)],
        &["cut_star_sapphire"],
    ),
    ("make_cedar_arrow", &[("bowcraft", 58)], &["cedar_arrow"]),
    ("smith_dredge", &[("blacksmithing", 70)], &["dredge"]),
    (
        "dredge_lake_bed",
        &[("digging", 92)],
        &["sand", "white_clay"],
    ),
    (
        "hunt_bison",
        &[("archery", 94)],
        &["animal_fat", "horn", "raw_meat", "thick_hide"],
    ),
    ("lay_trader_stone", &[("roadbuilding", 88)], &[]),
];

#[test]
fn what_fills_the_empty_levels_opens_and_gives_what_was_decided() {
    if !game::has_private_files() {
        return;
    }
    let content = content();
    for (id, levels, gives) in FILLED {
        let Some((_, def)) = content.actions.find(id) else {
            panic!("no {id}");
        };
        let asks = def.requires.iter().filter_map(|r| match r {
            Req::Skill(skill, level) => {
                Some((content.skills.get(*skill).id.as_str(), level.0 / Pts::SCALE))
            }
            _ => None,
        });
        let asks: BTreeSet<_> = asks.collect();
        assert_eq!(asks, levels.iter().copied().collect(), "{id}");
        let given = def.gives(&content);
        let given: BTreeSet<&str> = given
            .into_iter()
            .map(|item| content.items.get(item).id.as_str())
            .collect();
        for item in gives {
            assert!(given.contains(item), "{id}: no {item} in {given:?}");
        }
    }
}

/// Recipes that a gathering skill locks still (ticket 0771), and why each may: nothing opens
/// before its parts, and the trade has no level of its own to put in the place of that one.
const GATHERED: [(&str, &str); 33] = [
    ("boil_nettle_salve", FIRST_WORK),
    ("burn_charcoal_pit", FIRST_WORK),
    ("cut_stone_block", FIRST_WORK),
    ("kiln_brick", FIRST_WORK),
    ("make_barley_flatbread", FIRST_WORK),
    ("make_barley_flour", FIRST_WORK),
    ("mix_daub", FIRST_WORK),
    ("raise_kiln_1", FIRST_WORK),
    ("see_grazed_knee", FIRST_WORK),
    ("shape_brick", FIRST_WORK),
    ("spin_nettle", FIRST_WORK),
    ("smelt_tin", IN_THE_GUIDE),
    ("split_kindling", FIRST_WORK),
    ("twist_string", FIRST_WORK),
    ("twist_string_flax", FIRST_WORK),
    ("alloy_rose_gold", LATE_STEP),
    ("alloy_sky_steel", LATE_STEP),
    ("smelt_gold", LATE_STEP),
    ("smelt_skyiron", LATE_STEP),
    ("cut_bandages", EARLY_STEP),
    ("kiln_clay_bowl", EARLY_STEP),
    ("make_oatcakes", EARLY_STEP),
    ("make_oatmeal", EARLY_STEP),
    ("make_sage_dressing", EARLY_STEP),
    ("see_cut_hand", EARLY_STEP),
    ("see_sore_hands", EARLY_STEP),
    ("sew_nettle_cap", EARLY_STEP),
    ("sew_nettle_mitts", EARLY_STEP),
    ("stitch_leather_boots", EARLY_STEP),
    ("stitch_leather_bracers", EARLY_STEP),
    ("stitch_leather_cap", EARLY_STEP),
    ("tan_leather", EARLY_STEP),
    ("weave_nettle", EARLY_STEP),
];
const FIRST_WORK: &str = "at the first level of its trade or tab, which needs work there";
const EARLY_STEP: &str = "an early step of its ladder, which would have a gap without it";
const IN_THE_GUIDE: &str = "a step of the guide, which its own level would hold up";
const LATE_STEP: &str = "its trade would go too long without something new, were it later";

/// The same for the stand-in of a recipe in the private files.
const GATHERED_STAND_IN: &str = "raise_forge_2";

/// The skills of the pages of gathering, and of those of the fields and the animals.
fn gathered(content: &Content) -> BTreeSet<SkillId> {
    let pages = content.pages.iter().map(|(_, page)| page);
    let of = |p: &PageDef| content.groups.get(p.group).id.as_str();
    let pages = pages.filter(|p| matches!(of(p), "gathering" | "husbandry"));
    pages
        .flat_map(|p| p.hosts.iter().chain(p.tabs.iter().flat_map(|t| &t.skills)))
        .copied()
        .collect()
}

/// A craft is locked by crafts (ticket 0771): a gathering skill says where a material can be
/// had, not whether one that was bought or found may be worked.
#[test]
fn no_recipe_is_locked_by_a_gathering_skill() {
    let content = content();
    let gathering = gathered(&content);
    let id = |skill: SkillId| content.skills.get(skill).id.as_str();
    let names: BTreeSet<&str> = gathering.iter().map(|&s| id(s)).collect();
    assert!(names.contains("woodcutting") && names.contains("farming"));
    assert!(!names.contains("carpentry") && !names.contains("smithing"));
    let benches = content.pages.iter().map(|(_, page)| page);
    let benches =
        benches.filter(|p| matches!(p.layout, PageLayout::Workbench | PageLayout::Kitchen));
    let crafts: BTreeSet<SkillId> = benches
        .flat_map(|p| p.hosts.iter().chain(p.tabs.iter().flat_map(|t| &t.skills)))
        .copied()
        .filter(|skill| !gathering.contains(skill))
        .collect();
    let (mut bad, mut known) = (Vec::new(), BTreeSet::new());
    for (_, def) in content.actions.iter() {
        // An upgrade asks for just what building its station does (above).
        if !crafts.contains(&def.skill) || def.upgrades.is_some() {
            continue;
        }
        for req in &def.requires {
            let Req::Skill(skill, level) = req else {
                continue;
            };
            if !gathering.contains(skill) {
                continue;
            }
            let stand_in = def.id == GATHERED_STAND_IN && !game::has_private_files();
            if stand_in || GATHERED.iter().any(|(id, _)| *id == def.id) {
                known.insert(def.id.as_str());
            } else {
                let level = level.0 / Pts::SCALE;
                bad.push(format!("{}: {} {level}", def.id, id(*skill)));
            }
        }
    }
    assert!(bad.is_empty(), "locked by a gathering skill: {bad:#?}");
    if game::has_private_files() {
        let gone = GATHERED.iter().find(|(id, _)| !known.contains(id));
        assert_eq!(gone, None, "is locked so no more: take it out");
    }
}

/// A save from when Woodcutting opened oak planks, with too little Carpentry for them now:
/// the board in work is finished, then the character goes back to the trees, and nothing
/// is lost.
#[test]
fn a_save_that_saws_oak_with_too_little_carpentry_goes_back_to_the_trees() {
    let oak = ("saw_plank_oak", "carpentry");
    goes_back_to_the_trees(20, oak, (8, 15), &[("log_oak", 50, 1)]);
}

/// The same for work that opens later since leather and wood were spread out (ticket
/// 0792): a craft, and a wood that was felled itself.
#[test]
fn a_save_at_work_that_opens_later_now_goes_back_to_the_trees() {
    if !game::has_private_files() {
        return;
    }
    let table = ("make_long_table", "carpentry");
    let parts = [
        ("plank_oak", 180, 18),
        ("turned_leg", 60, 6),
        ("peg", 240, 24),
    ];
    goes_back_to_the_trees(90, table, (38, 41), &parts);
    let bay = ("fell_drift_bay", "woodcutting");
    goes_back_to_the_trees(90, bay, (80, 83), &[]);
}

/// A save at `work` with every skill at `skills`, but the one that opens it at the first of
/// `levels`, too low since it opens at the second. `parts` are what it has and what one
/// attempt uses.
fn goes_back_to_the_trees(
    skills: u32,
    (work, skill): (&str, &str),
    (low, opens): (u32, u32),
    parts: &[(&str, u32, u64)],
) {
    let content = content();
    let skill = content.skills.find(skill).map(|(id, _)| id);
    let skill = usize::from(skill.unwrap_or_else(|| panic!("no skill of {work}")).0);
    let action = |id: &str| {
        let found = content.actions.find(id);
        found.unwrap_or_else(|| panic!("no {id}")).0
    };
    let (job, fell) = (action(work), action("fell_oak"));
    let parts = parts.iter().map(|&(id, held, uses)| {
        let found = content.items.find(id);
        (found.unwrap_or_else(|| panic!("no {id}")).0, held, uses)
    });
    let parts: Vec<_> = parts.collect();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let begin = |action| Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    for away in [false, true] {
        let mut sim = Sim::new(content.clone(), 5);
        sim.world.skills.fill(Pts::points(skills));
        if let Some((coaster, _)) = content.projects.find("coaster") {
            let built = &mut sim.world.projects.built;
            built.insert(coaster, Ql(30 * Ql::SCALE));
        }
        for &(item, held, _) in &parts {
            sim.world.grant(&content, item, held, Ql(30 * Ql::SCALE));
        }
        for command in [begin(fell), begin(job)] {
            assert_eq!(sim.apply(&command).err(), None, "{command:?}");
        }
        sim.world.skills[skill] = Pts::points(low);
        let text = save::to_text(&sim, &made, &SaveMeta::default());
        let opened = save::from_text(content.clone(), &text);
        let (mut now, ..) = opened.unwrap_or_else(|e| panic!("{e:?}"));
        let count = |sim: &Sim, item| {
            let held = sim.world.bank.stacks.keys().filter(|key| key.item == item);
            held.map(|key| sim.world.bank.count(*key)).sum::<u64>()
        };
        let working = |sim: &Sim| match &sim.world.activity {
            Activity::Working(work) => Some(work.action),
            _ => None,
        };
        assert_eq!(working(&now), Some(job), "the save opens as it was left");
        let before: Vec<u64> = parts.iter().map(|p| count(&now, p.0)).collect();
        let steps = 60 * 600;
        let on = if away {
            let left = now.apply(&Command::Away { seconds: 600 });
            assert_eq!(left.err(), None);
            Command::CatchUp { steps }
        } else {
            Command::Advance { steps }
        };
        assert_eq!(now.apply(&on).err(), None);
        assert_eq!(working(&now), Some(fell), "{work}, away: {away}");
        for (&(item, _, uses), before) in parts.iter().zip(before) {
            let left = count(&now, item);
            assert!(left + uses >= before, "at most the one attempt in work");
        }
        assert!(now.apply(&begin(job)).is_err());
        // It opens again at its level.
        now.world.skills[skill] = Pts::points(opens);
        assert_eq!(now.apply(&begin(job)).err(), None);
    }
}
