//! The rock face, its veins and the caskets in the game's own content (tickets
//! 0385 to 0389): what a player sees and clicks, and how much ore an hour brings.

use game::Data;
use game::fmt::Fmt;
use game::pages::veins::item as rock_item;
use game::pages::{cards, treasure};
use game::shell::Shell;
use game::skin::widget;
use game::view::PageView;
use rules::cheat::CheatCmd;
use rules::event::Discard;
use rules::state::{Activity, Until};
use rules::units::{Pts, Ql, Steps};
use rules::{ActionId, Command, Sim};

use crate::{H, click_hit, in_the_world};

fn data() -> Data {
    game::game().data().unwrap_or_else(|e| panic!("{e:?}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let id = sim.content.actions.names.get(name);
    id.unwrap_or_else(|| panic!("no {name}"))
}

/// What is there in the game's own content.
fn some<T>(it: Option<T>) -> T {
    it.unwrap_or_else(|| panic!("not in the game"))
}

fn run(sim: &mut Sim, command: &Command) {
    let done = sim.apply_to(command, &mut Discard);
    done.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
}

/// A world with Mining, Prospecting and a pickaxe of `level`, looking for iron
/// alone.
fn miner(level: u32, seed: u64) -> Sim {
    let mut sim = Sim::new(data().own, seed);
    for name in ["mining", "prospecting"] {
        let (skill, _) = some(sim.content.skills.find(name));
        sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    }
    let (pickaxe, _) = some(sim.content.items.find("pickaxe"));
    let ql = Ql(level.max(10) * Ql::SCALE);
    let content = sim.content.clone();
    sim.world.grant(&content, pickaxe, 1, ql);
    let (face, iron) = (action(&sim, "mine_rock"), action(&sim, "mine_iron"));
    for ore in rules::veins::ores(&content, face) {
        if ore != iron {
            sim.world.veins.skip.insert(ore);
        }
    }
    sim
}

/// The ore that mining iron without a stop would bring in an hour, as it did
/// before there were veins to find.
fn before(sim: &Sim) -> u64 {
    let mut sim = sim.clone();
    let iron = action(&sim, "mine_iron");
    let vein = rules::veins::Vein {
        cap: Ql(40 * Ql::SCALE),
        left: 9,
        size: 9,
        pure: false,
    };
    sim.world.veins.open.insert(iron, vein);
    let plan = some(sim.plan(iron, None).ok());
    // Without the second ore of a vein.
    let second = u64::from(rules::veins::second(&sim.content, &sim.world).0);
    plan.made_per_hour_milli * 1_000_000_000 / (1_000_000_000 + second) / 1_000
}

#[test]
fn an_hour_of_mining_brings_about_as_much_ore_as_before() {
    let ore = data().own.items.names.get("ore_iron").unwrap();
    for (level, hours) in [(1, 1), (10, 4), (30, 4), (60, 4)] {
        let (mut mined, mut was) = (0, 0);
        for seed in 0..12 {
            let mut sim = miner(level, seed);
            was += before(&sim) * hours;
            let (action, target) = (action(&sim, "mine_rock"), None);
            let until = Until::Forever;
            run(
                &mut sim,
                &Command::Start {
                    action,
                    target,
                    until,
                },
            );
            let skills = sim.world.skills.clone();
            for _ in 0..hours * 60 {
                run(&mut sim, &Command::Advance { steps: 3_600 });
                // The level stays, to weigh like with like.
                sim.world.skills.clone_from(&skills);
            }
            mined += sim
                .world
                .bank
                .stacks_of(ore)
                .map(|(_, s)| s.count)
                .sum::<u64>();
        }
        let share = mined * 100 / was;
        assert!(
            (78..=125).contains(&share),
            "at {level}: {share}% of before"
        );
    }
}

/// No vein of the game leads to another (ticket 0670): an hour of mining any of
/// them finds nothing, however many ores were never found.
#[test]
fn no_vein_of_the_game_leads_to_another() {
    let content = data().own;
    let veins = content.actions.iter().filter(|(_, def)| def.vein.is_some());
    let mut mined = 0;
    for (ore, def) in veins {
        let mut sim = miner(90, u64::from(ore.0));
        sim.world.veins.skip.clear();
        sim.world.bank.slots = 5_000;
        let vein = rules::veins::Vein {
            cap: Ql(40 * Ql::SCALE),
            left: 9_999,
            size: 9_999,
            pure: false,
        };
        sim.world.veins.open.insert(ore, vein);
        sim.world.veins.found.insert(ore, 1);
        let start = Command::Start {
            action: ore,
            target: None,
            until: Until::Forever,
        };
        run(&mut sim, &start);
        run(&mut sim, &Command::Advance { steps: 216_000 });
        let veins = &sim.world.veins;
        let left = veins.open.get(&ore).map(|v| v.left);
        assert!(left.is_some_and(|l| l < 9_999), "{}: {left:?}", def.id);
        assert_eq!((veins.found.len(), veins.turns), (1, 0), "{}", def.id);
        mined += 1;
    }
    assert!(mined > 3 || !game::has_private_files(), "{mined} veins");
}

fn page(h: &H) -> PageView {
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    shell.view().page.clone()
}

fn sim(h: &H) -> &Sim {
    &h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell"))
        .session()
        .sim
}

fn open(h: &mut H, id: &str, cheat: CheatCmd) {
    let shell = h
        .screen_mut::<Shell>()
        .unwrap_or_else(|| panic!("no shell"));
    run(&mut shell.session_mut().sim, &Command::Cheat(cheat));
    h.steps(1);
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    let mut rows = shell.view().sidebar.rows.iter();
    let row = rows
        .position(|r| r.id == id)
        .unwrap_or_else(|| panic!("no {id}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
}

fn rock(h: &H) -> cards::CardsView {
    match page(h) {
        PageView::Cards(view) if view.rock.is_some() => view,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_rock_page_mines_a_vein_and_keeps_its_switches() {
    let mut h = in_the_world();
    open(&mut h, "mining", CheatCmd::Veins);
    let view = rock(&h);
    let face = view.rock.as_ref().unwrap();
    assert!(face.mine.2 && face.ores[0].look.0);
    assert_eq!(view.cards[face.shown].action, "mine_rock");
    let iron = u32::try_from(face.ores[0].card).unwrap();
    // Its Mine button shares the card's click.
    click_hit(&mut h, widget::CARD, iron);
    let view = rock(&h);
    let face = view.rock.as_ref().unwrap();
    assert_eq!(view.cards[face.shown].action, "mine_iron");
    assert!(face.ores[0].active && face.left.is_some());
    click_hit(&mut h, widget::BUTTON, rock_item::MINE);
    click_hit(&mut h, widget::BUTTON, rock_item::LOOK);
    let face = rock(&h).rock.unwrap();
    assert!(!face.mine.2 && !face.ores[0].look.0);
    assert!(sim(&h).world.veins.leave);
    assert!(matches!(sim(&h).world.activity, Activity::Working(_)));
}

/// The page's chance is what a turn at the rock brings, its misses counted.
#[test]
fn the_chance_shown_is_the_chance_a_turn_has() {
    let mut h = in_the_world();
    open(&mut h, "mining", CheatCmd::Rested(Steps(0)));
    let sim = sim(&h);
    let plan = some(sim.plan(action(sim, "mine_rock"), None).ok());
    assert!(plan.chance.0 < 900_000_000, "a newcomer misses: {plan:?}");
    // The first vein: one in ten of the turns that succeed.
    let ctx = some(game::game().ctx().ok());
    let real = Fmt::of(&ctx).chance(plan.chance.0 / 10);
    let face = rock(&h).rock.unwrap();
    assert_eq!((&face.chance, &face.ores[0].text), (&real, &real));
}

#[test]
fn a_casket_opens_on_its_page_and_the_trail_leads_on() {
    // This needs the private files' things.
    if !game::has_private_files() {
        return;
    }
    let mut h = in_the_world();
    if data().own.caskets.is_empty() {
        // Content without caskets has no tab for them.
        open(&mut h, "digging", CheatCmd::Treasure);
        assert!(!matches!(page(&h), PageView::Cards(view) if view.tabs.len() > 1));
        return;
    }
    open(&mut h, "digging", CheatCmd::Treasure);
    click_hit(&mut h, widget::TAB, 1);
    let PageView::Treasure(view) = page(&h) else {
        panic!("{:?}", page(&h))
    };
    assert!(view.caskets.len() > 1 && view.opened.is_none());
    let held = view.caskets[0].count.clone();
    click_hit(&mut h, widget::BUTTON, treasure::item::OPEN);
    let PageView::Treasure(view) = page(&h) else {
        panic!("{:?}", page(&h))
    };
    assert_ne!(view.caskets[0].count, held);
    let (_, things) = view.opened.unwrap_or_else(|| panic!("nothing in it"));
    assert!(things.len() >= 2, "{things:?}");
    let trail = view.trail.unwrap_or_else(|| panic!("no trail"));
    assert_eq!(trail.steps.iter().filter(|s| s.now).count(), 1);
    click_hit(&mut h, widget::BUTTON, treasure::item::GO);
    let shell = h.screen::<Shell>().unwrap_or_else(|| panic!("no shell"));
    assert_eq!(shell.view().header.page, trail.place.page);
}
