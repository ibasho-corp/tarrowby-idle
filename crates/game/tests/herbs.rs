//! Herb picking is Foraging work, on its own tab (ticket 0714): a save from when it was a
//! skill keeps the better of the two, and all that was done, found and picked in either.

use std::collections::BTreeMap;
use std::sync::Arc;

use game::content_files;
use game::shell::intent::{PageRef, page_view};
use game::shell::state::UiState;
use game::text::Text;
use rules::content::Content;
use rules::content::kinds::action::{ActionDef, Req};
use rules::content::kinds::shop::Give;
use rules::gear::pick::{ToolPick, ToolPickDto};
use rules::save::dto::{ActivityDto, TimerDto, WorkDto};
use rules::save::{self, LoadNotes, SaveFile, SaveMeta};
use rules::shop::total_price;
use rules::{Coins, Command, Pts, Ql, Sim, SkillId};
use shuyi::core::TurnRules;
use shuyi::core::made::{ContentHash, Made};

/// The game's content; `None` on the public files, which have no herbs to pick.
fn content() -> Option<Arc<Content>> {
    let content = match content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    };
    let herbs = content.actions.find("pick_nettles").is_some();
    herbs.then_some(content)
}

fn foraging(content: &Content) -> SkillId {
    let found = content.skills.find("foraging");
    found.unwrap_or_else(|| panic!("no foraging")).0
}

fn made(content: &Content) -> Made {
    Made::new("tests", ContentHash(content.fingerprint))
}

fn load(content: &Arc<Content>, text: &str) -> (Sim, SaveMeta, LoadNotes) {
    save::from_text(content.clone(), text).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The level of Foraging `def` opens at.
fn opens(content: &Content, def: &ActionDef) -> u32 {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, level) if *skill == foraging(content) => Some(level.0 / Pts::SCALE),
        _ => None,
    });
    own.max().unwrap_or(0)
}

/// A save from when Herb picking was a skill, at these levels of the two, with every tool.
fn old_save(content: &Arc<Content>, herbs: u32, forage: u32) -> SaveFile {
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.bank.slots = 5_000;
    for (item, def) in content.items.iter() {
        if def.tool.is_some() {
            sim.world.grant(content, item, 1, Ql(50 * Ql::SCALE));
        }
    }
    let mut file = SaveFile::of(&sim, &made(content), &SaveMeta::default());
    for (skill, level) in [("herb_picking", herbs), ("foraging", forage)] {
        let points = Pts::points(level).0;
        file.world.skills.insert(skill.to_owned(), points);
    }
    file
}

/// Which of the two was ahead makes no difference: the higher level holds, all it opens is
/// open, and the hours, familiarity, sickle, lessons and pet of both are there, once.
#[test]
fn an_old_save_keeps_the_best_of_herb_picking_and_foraging() {
    let Some(content) = content() else {
        return;
    };
    let skill = foraging(&content);
    let price = |n: u32| {
        let offers = content.shops.iter().flat_map(|(_, shop)| &shop.offers);
        let mut own = offers.filter(|o| o.give == Give::Lesson(skill));
        own.next().map(|offer| total_price(offer, 0, n))
    };
    // The third is as Nick's own save has them.
    for (herbs, forage, lessons, back) in [
        (70, 5, (3, 7), 3),
        (5, 70, (7, 3), 3),
        (1, 42, (0, 2), 0),
        (42, 1, (4, 0), 0),
    ] {
        let mut file = old_save(&content, herbs, forage);
        let world = &mut file.world;
        for (work, done) in [("pick_nettles", 321), ("forage_hedgerow", 45)] {
            world.familiarity.insert(work.to_owned(), done);
        }
        for (was, hours, learned) in [
            ("herb_picking", 700, lessons.0),
            ("foraging", 90, lessons.1),
        ] {
            world.pets.worked.insert(was.to_owned(), hours);
            if learned > 0 {
                world.lessons.insert(was.to_owned(), learned);
            }
        }
        let found = rules::pets::FoundDto { at: 5, after: 7 };
        world.pets.found.insert("herb_picking".to_owned(), found);
        world.pets.shown = Some("herb_picking".to_owned());
        world.settings.tools.push(ToolPickDto {
            kind: "sickle".to_owned(),
            skill: "herb_picking".to_owned(),
            item: "sickle_bronze".to_owned(),
        });
        let coins = world.coins;
        let (sim, meta, notes) = load(&content, &file.to_text());

        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        // A skill that never rose joins without a word.
        let joined = [("herb_picking".to_owned(), "foraging".to_owned())];
        let said = usize::from(herbs > 1);
        assert_eq!(notes.joined, joined[..said]);
        let best = herbs.max(forage);
        assert_eq!(sim.world.skill(skill), Pts::points(best));
        assert_eq!(sim.world.pets.worked(skill).0, 790);
        let done = |id: &str| {
            let action = content.actions.find(id).map(|(action, _)| action);
            action.and_then(|a| sim.world.familiarity.get(&a).copied())
        };
        assert_eq!(done("pick_nettles"), Some(321));
        assert_eq!(done("forage_hedgerow"), Some(45));
        let kept = lessons.0.max(lessons.1);
        assert_eq!(sim.world.lessons.count(skill), kept);
        assert_eq!(Some(notes.lessons), price(back));
        assert_eq!(sim.world.coins.0, coins + notes.lessons.0);
        let (Some(kind), Some((sickle, _))) = (
            content.tool_kinds.get("sickle"),
            content.items.find("sickle_bronze"),
        ) else {
            panic!("no sickle");
        };
        let pick = Some(ToolPick::Item(sickle));
        assert_eq!(sim.world.settings.tools.own(kind, skill), pick);
        let Some(pet) = sim.world.pets.shown_old else {
            panic!("its pet is not shown");
        };
        assert!(rules::pets::old_helps(&content, &sim.world, pet));

        for (id, def) in content.actions.iter() {
            let own = |r: &Req| matches!(r, Req::Skill(of, _) if *of == skill);
            if def.requires.iter().all(own) && opens(&content, def) <= best {
                assert!(sim.unlocked(id), "{} is locked", def.id);
            }
        }
        let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &content.text);
        let ui = UiState {
            page: PageRef::from_id("foraging"),
            ..UiState::default()
        };
        let view = page_view(&ui.page, &text, &sim, &ui);
        let tabs: Vec<_> = view.tabs().iter().map(|t| (&*t.id, &t.closed)).collect();
        assert_eq!(tabs, [("forage", &None), ("herbs", &None)]);

        // Saved and read again it is the same, and nothing is paid twice.
        let again = save::to_text(&sim, &made(&content), &meta);
        let (back, _, notes) = load(&content, &again);
        assert_eq!(back.world, sim.world);
        assert_eq!(notes.joined, []);
        assert_eq!(notes.lessons, Coins(0));
    }
}

/// Work of either tab goes on, whichever skill was ahead: under way, waiting behind an
/// errand, or away.
#[test]
fn the_work_of_an_old_save_goes_on() {
    let Some(content) = content() else {
        return;
    };
    let skill = foraging(&content);
    for (herbs, forage, doing) in [(70, 5, "pick_rosemary"), (5, 70, "forage_cranberry_bog")] {
        let Some((action, _)) = content.actions.find(doing) else {
            panic!("no {doing}");
        };
        for how in ["under way", "waiting", "away"] {
            let mut file = old_save(&content, herbs, forage);
            let work = ActivityDto {
                kind: "working".to_owned(),
                work: Some(WorkDto {
                    action: doing.to_owned(),
                    timer: TimerDto {
                        left: 5,
                        length: 100,
                    },
                    ..WorkDto::default()
                }),
                ..file.world.activity.clone()
            };
            if how == "waiting" {
                file.world.back = Some(work);
            } else {
                file.world.activity = work;
            }
            let (mut sim, _, notes) = load(&content, &file.to_text());
            assert!(!notes.stopped, "{doing} {how}");
            if how == "away" {
                assert!(sim.apply(&Command::Away { seconds: 3_600 }).is_ok());
                assert!(sim.apply(&Command::CatchUp { steps: 40_000 }).is_ok());
            } else {
                assert!(sim.apply(&Command::Advance { steps: 3_600 }).is_ok());
            }
            let done = sim.world.familiarity.get(&action).copied();
            assert!(done > Some(1), "{doing} {how}: {done:?}");
            assert!(!sim.world.activity.is_idle(), "{doing} {how}");
            assert!(sim.world.skill(skill) > Pts::points(70), "{doing} {how}");
        }
    }
}

/// The two ladders lie between each other's steps: from the start to 90, at most two new
/// places or herbs at one level, and never more than eight levels without one.
#[test]
fn foraging_opens_something_new_all_the_way_up() {
    let Some(content) = content() else {
        return;
    };
    let mut at: BTreeMap<u32, u32> = BTreeMap::new();
    let skill = foraging(&content);
    for (_, def) in content.actions.iter().filter(|(_, d)| d.skill == skill) {
        *at.entry(opens(&content, def)).or_default() += 1;
    }
    let levels: Vec<u32> = at.keys().copied().collect();
    assert_eq!(levels.first(), Some(&0));
    assert!(levels.last() >= Some(&90), "{levels:?}");
    let long = levels.windows(2).find(|w| w[1] - w[0] > 8);
    assert_eq!(long, None, "{levels:?}");
    assert!(at.values().all(|&n| n <= 2), "{at:?}");
}
