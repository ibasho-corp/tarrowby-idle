//! The ground for camps, great beasts that turn up, blood draughts and focus
//! (tickets 0332, 0333, 0395 and 0396): what content may say of them is read,
//! and all of it comes back from a save.

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::combat::Fight;
use rules::content::fixtures::{HUNT, TINY};
use rules::content::kinds::creature::Role;
use rules::content::{Content, ContentFile};
use rules::draughts::Draught;
use rules::hunt::camps::{Camp, Camps, CampsTuning};
use rules::hunt::uniques::{Here, Uniques};
use rules::hunt::{Beast, BeastDto};
use rules::save::{self, SaveMeta};
use rules::state::Activity;
use rules::units::{Chance, Mult, Pts, Steps, Wounds};
use rules::{Sim, mods};
use shuyi_core::made::{ContentHash, Made};
use shuyi_core::timer::Countdown;

const GROUND: &str = r#"(
    caskets: [(id: "crate", icon: "crate", every: "1h", coins: ("1c", "2c"), loot: "hare")],
    items: [(id: "red_draught", stack: true, weight: "9g", value: "1c", icon: "red",
             draught: (skill: "woodcutting", lasts: "12h",
                       mods: [(target: Effective(Skill("woodcutting")), op: Add("8"))]))],
    creatures: [
        (id: "imp", wounds_max: "10", attack: "1", defense: "1", swing: "2s", damage: ("0.5", "1"),
         kind: Bite, loot: "hare", respawn: "3s", icon: "imp",
         role: Healer, teaches: "1.5", block: "25%", mends: "1%", stuns: "1.5s"),
    ],
    prefixes: [(id: "camp_small", weight: 0)],
    areas: [(id: "glade", foes: [("hare", 1)], beasts: [("old_boar", "26")], icon: "glade",
             camp: (count: (4, 6), foes: [("imp", 3)], chief: "boar", chests: ("crate", "crate", "crate")))],
    tuning: [Hunt((camps: (grades: [("camp_small", 55, 1)]), uniques: (stays: "71h")))],
    text: {"item.red_draught": "Red draught", "item.red_draught.about": "A draught.",
           "creature.imp": "Imp", "area.glade": "The glade", "casket.crate": "Crate"},
)"#;

fn content(ground: bool) -> Arc<Content> {
    let files = [
        ("tiny.ron", TINY),
        ("hunt.ron", HUNT),
        ("ground.ron", GROUND),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let files = &files[..if ground { 3 } else { 2 }];
    Arc::new(Content::build(files).unwrap_or_else(|e| panic!("{e:#?}")))
}

/// `sim` saved with the orphans of an earlier load, and loaded on `on`.
fn saved(
    sim: &Sim,
    on: &Arc<Content>,
    orphans: BTreeMap<String, String>,
) -> (Sim, BTreeMap<String, String>) {
    let made = Made::new("tests", ContentHash(1));
    let meta = SaveMeta {
        saved_at_ms: 0,
        newest_wall_ms: 0,
        orphans,
        opened: String::new(),
        guide: String::new(),
    };
    let text = save::to_text(sim, &made, &meta);
    let (sim, meta, _) = save::from_text(on.clone(), &text).unwrap_or_else(|e| panic!("{e:?}"));
    (sim, meta.orphans)
}

/// A world with all of it under way.
fn full(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 7);
    let creature = |id: &str| content.creatures.names.get(id).unwrap_or_default();
    let area = content.areas.names.get("glade").unwrap_or_default();
    let grade = content.prefixes.names.get("camp_small").unwrap_or_default();
    let world = &mut sim.world;
    world.hunt.beasts.insert(
        creature("old_boar"),
        Beast {
            wounds: Wounds(9),
            last: 2,
            ..Beast::default()
        },
    );
    world.hunt.camps = Camps {
        found: 3,
        next: Countdown::new(500),
        camp: Some(Camp {
            area,
            grade,
            foes: vec![creature("imp"), creature("imp"), creature("boar")],
            fallen: 1,
            chests: 1,
            beaten: 2,
            given_up: true,
            too_strong: 70,
        }),
        cleared: 1,
        stay_out: true,
    };
    world.hunt.uniques = Uniques {
        shown: 2,
        next_at: Steps(77),
        here: Some(Here {
            creature: creature("old_boar"),
            area,
            leaves_at: Steps(99),
        }),
    };
    world.buffs.draught = Some(Draught {
        item: content.items.names.get("red_draught").unwrap_or_default(),
        left: Countdown::new(900),
    });
    let mut fight = Fight::new(area, None);
    (fight.camp, fight.focus) = (true, Some(Countdown::new(60)));
    world.activity = Activity::Fighting(Box::new(fight));
    sim
}

#[test]
fn content_says_what_a_camp_a_role_and_a_draught_are() {
    let content = content(true);
    let (_, imp) = content.creatures.find("imp").unwrap();
    assert_eq!(imp.role, Some(Role::Healer));
    assert_eq!((imp.teaches, imp.mends), (Mult(15_000), Mult(100)));
    assert_eq!((imp.block, imp.stuns), (Chance(250_000_000), 90));
    let (_, hare) = content.creatures.find("hare").unwrap();
    assert_eq!((hare.role, hare.teaches), (None, Mult::ONE));
    let (_, glade) = content.areas.find("glade").unwrap();
    assert_eq!(glade.beasts[0].1, Pts::points(26));
    assert_eq!(glade.camp.as_ref().unwrap().count, (4, 6));
    let CampsTuning { wait, grades, .. } = &content.tuning.hunt.camps;
    assert_eq!(*wait, (Steps::secs(3 * 3_600), Steps::secs(7 * 3_600)));
    assert_eq!((grades[0].1, grades[0].2), (55, 1));
    let stays = content.tuning.hunt.uniques.stays.0;
    assert_eq!(stays, Steps::secs(71 * 3_600));
    // One at work counts among the lasting bonuses.
    let mut sim = Sim::new(content.clone(), 1);
    let lasting = |sim: &Sim| mods::lasting(&content, &sim.world).count();
    let before = lasting(&sim);
    sim.world.buffs.draught = full(&content).world.buffs.draught;
    assert_eq!(lasting(&sim), before + 1);
}

#[test]
fn all_of_it_comes_back_from_a_save() {
    let content = content(true);
    let sim = full(&content);
    let (back, orphans) = saved(&sim, &content, BTreeMap::new());
    assert_eq!(back.world, sim.world);
    assert!(orphans.is_empty(), "{orphans:?}");
}

#[test]
fn a_camp_and_a_draught_the_content_lost_wait_for_it() {
    let (with, without) = (content(true), content(false));
    let sim = full(&with);
    let (less, orphans) = saved(&sim, &without, BTreeMap::new());
    assert_eq!(less.world.hunt.camps.camp, None);
    assert_eq!(less.world.hunt.uniques.here, None);
    assert_eq!(less.world.buffs.draught, None);
    let (back, _) = saved(&less, &with, orphans);
    assert_eq!(back.world.hunt.camps, sim.world.hunt.camps);
    assert_eq!(back.world.buffs.draught, sim.world.buffs.draught);
    // A save from before says nothing of any of it.
    let old: BeastDto = ron::from_str("(beaten: 1, wounds: 5, left_at: 3, back_at: 4)").unwrap();
    assert_eq!((old.beaten, old.last), (1, 0));
}
