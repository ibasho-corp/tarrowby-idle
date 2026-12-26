//! The skills and their ladders over all of the game's content (tickets 0673
//! to 0678): no skill of the menu is without work, a tab's work opens in an
//! order that can be climbed, a thing opens no later than what is made from
//! it, and an old save keeps the best level of the skills that became one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use game::content_files;
use rules::bank_cmd::BankCmd;
use rules::content::givers::Giver;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::skill::SkillKind;
use rules::content::{Content, RenameKind};
use rules::save::{self, SaveFile, SaveMeta};
use rules::state::Rarity;
use rules::{Command, Holding, Pts, Ql, Sim};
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
    let content = content();
    for (name, most, gap) in [("cooking", 12, 3), ("baking", 12, 6)] {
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
        for input in &def.inputs {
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
