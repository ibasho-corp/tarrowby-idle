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
use rules::bank_cmd::BankCmd;
use rules::content::givers::Giver;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::shop::Give;
use rules::content::kinds::skill::SkillKind;
use rules::content::{Content, RenameKind};
use rules::save::{self, SaveFile, SaveMeta};
use rules::shop::total_price;
use rules::state::Rarity;
use rules::{Coins, Command, Holding, Pts, Ql, Sim};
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
    // A family's head may rise by its branches alone.
    let worked = |skill| content.actions_of_skill.contains_key(&skill);
    let branch = |skill| {
        let mut all = content.skills.iter();
        all.any(|(id, def)| def.parent == Some(skill) && worked(id))
    };
    let has = |skill| worked(skill) || branch(skill);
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
    assert!(idle.is_empty(), "{idle:?}");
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
    opens_something_new(&[("cooking", 12, 3), ("baking", 12, 6)]);
}

/// Two ladders became one in Masonry (ticket 0696), beside its stations.
#[test]
fn masonry_opens_something_new_all_the_way_up() {
    if content().actions.find("cut_stone_block").is_some() {
        opens_something_new(&[("masonry", 3, 6)]);
    }
}

/// Each skill, by its name, opens work from the start to 90 or higher: at most `most` at
/// one level, and never more than `gap` levels apart.
fn opens_something_new(skills: &[(&str, u32, u32)]) {
    let content = content();
    for &(name, most, gap) in skills {
        let Some((skill, _)) = content.skills.find(name) else {
            panic!("no {name}");
        };
        let mut at: BTreeMap<u32, u32> = BTreeMap::new();
        for def in works(&content).filter(|def| def.skill == skill) {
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
    assert!(looked > 5, "{looked}");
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

/// Lessons in both Stone cutting and Masonry (tickets 0696, 0698): the higher count stays,
/// what the other's cost comes back in coins, once, and the load says so.
#[test]
fn lessons_in_stone_cutting_too_are_paid_back() {
    let content = content();
    let find = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let (Some(masonry), Some(def)) = (find("masonry"), &content.lessons) else {
        return;
    };
    assert_eq!(find("stone_cutting"), None);
    let price = |n: u32| {
        let shops = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
        let mut own = shops.filter(|o| o.give == Give::Lesson(masonry));
        own.next().map(|offer| total_price(offer, 0, n))
    };
    assert_eq!(price(1), Some(def.price));
    for (cut, laid, kept, back) in [(3, 7, 7, 3), (7, 3, 7, 3), (10, 10, 10, 10), (4, 0, 4, 0)] {
        let sim = Sim::new(content.clone(), 3);
        let made = Made::new("tests", ContentHash(content.fingerprint));
        let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
        let own = [("stone_cutting", cut), ("masonry", laid)];
        let own = own.into_iter().filter(|(_, n)| *n > 0);
        let own = own.map(|(id, n)| (id.to_owned(), n));
        file.world.lessons.extend(own);
        let read =
            |text: &str| save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"));
        let (now, meta, notes) = read(&file.to_text());
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        assert_eq!(now.world.lessons.count(masonry), kept);
        assert_eq!(now.world.lessons.learned.len(), 1);
        assert_eq!(Some(notes.lessons), price(back));
        assert_eq!(now.world.coins.0, sim.world.coins.0 + notes.lessons.0);
        let (again, _, notes) = read(&save::to_text(&now, &made, &meta));
        assert_eq!(notes.lessons, Coins(0), "once");
        assert_eq!(again.world, now.world);
    }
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
    let Some((blade, _)) = content.items.find("dagger_iron") else {
        panic!("no dagger");
    };
    while sim.world.bank.free(&content) > 0 {
        sim.world.grant(&content, blade, 1, Ql(20 * Ql::SCALE));
    }
    // One of the daggers was a vault, which made the bank 18 slots bigger.
    let mut file = SaveFile::of(&sim, &made, &SaveMeta::default());
    file.world.bank.slots = 22;
    let dagger = |i: &&mut save::dto::InstanceDto| i.item == "dagger_iron";
    let Some(one) = file.world.bank.instances.iter_mut().rfind(dagger) else {
        panic!("no dagger");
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
    let paid = rules::rarity::gone_worth(&content, vault, Rarity::Common, ql, 1);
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
    // Nothing new fits until 18 of the 39 things are sold.
    let mut sold = 0;
    while !sim.world.bank.has_room_for_instances(&content, 1) {
        let held = &sim.world.bank.instances;
        let Some((&last, _)) = held.iter().rfind(|(_, i)| i.item == blade) else {
            panic!("no dagger is left after {sold}");
        };
        let what = Holding::Instance(last);
        let sell = Command::Bank(BankCmd::Sell { what, count: 1 });
        assert!(sim.apply(&sell).is_ok());
        sold += 1;
    }
    assert_eq!(sold, 18);
}
