//! A game closed while it catches up opens again with all that the report of the
//! time away held (ticket 0656). [`full`] names every field: a new one doesn't
//! build until it is given a value here, and fails until the save keeps it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::sync::Arc;

use rules::away::{AwayReport, AwayRun, Butchered, Find, WentBack};
use rules::command::Holding;
use rules::content::fixtures::{PARTS, RANCH, ROADS, TINY};
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::farm::Season;
use rules::hunt::{self, camps, uniques};
use rules::in_use::{Role, Thing};
use rules::state::{Rarity, StackKey};
use rules::units::{Pts, Ql, Steps};
use rules::{AnimalId, InstanceId, Sim, save};
use shuyi_core::made::{ContentHash, Made};

/// Beside the tiny content: a casket and a project.
const MORE: &str = r#"(
    caskets: [(id: "chest", icon: "chest", every: "1h", coins: ("0.01c", "0.02c"), loot: "rat")],
    projects: [(id: "kiln")],
    text: { "casket.chest": "Chest", "project.kiln": "Kiln", "project.kiln.about": "A kiln." },
)"#;

fn content() -> Arc<Content> {
    let files = [
        ("tiny.ron", TINY),
        ("parts.ron", PARTS),
        ("roads.ron", ROADS),
        ("ranch.ron", RANCH),
        ("more.ron", MORE),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:?}")))
}

fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("the content lacks it"))
}

/// What came of hunts, told in full.
fn hunts(c: &Content) -> hunt::Told {
    let rat = there(c.creatures.names.get("large_rat"));
    let camp = Some((
        there(c.areas.names.get("edge")),
        there(c.prefixes.names.get("hardy")),
    ));
    hunt::Told {
        camps: camps::Told {
            found: 3,
            cleared: 2,
            too_strong: camp,
            gone: camp,
        },
        beasts: uniques::Told {
            came: vec![rat],
            left: vec![rat, rat],
            lost: vec![rat],
        },
    }
}

/// A report that says something in every field. No `..`: that is the check.
fn full(c: &Content) -> AwayReport {
    let log = there(c.items.names.get("log_birch"));
    let saw = there(c.items.names.get("saw"));
    let fell = there(c.actions.names.get("fell_birch"));
    let rat = there(c.creatures.names.get("large_rat"));
    let skill = there(c.skills.names.get("woodcutting"));
    let kiln = there(c.projects.names.get("kiln"));
    let kind = there(c.items.get(saw).tool.as_ref()).kind;
    let moved = (Pts(5), Pts(9));
    let stack = StackKey {
        item: log,
        rarity: Rarity::Rare,
        tier: 2,
    };
    let thing = |what, item, rarity| Thing {
        what,
        item,
        rarity,
        ql: Ql(70),
    };
    let one = |id| thing(Holding::Instance(InstanceId(id)), saw, Rarity::Supreme);
    let some = thing(Holding::Stack(stack), log, Rarity::Rare);
    AwayReport {
        credited: Steps(1),
        beyond_cap: Steps(2),
        rested_gained: Steps(3),
        activity_at_start: Some(fell),
        fighting_at_start: true,
        foe_at_start: Some(rat),
        learned: Some(fell),
        stopped: Some((StopReason::OutOfInputs(log), Steps(4))),
        went_back: vec![WentBack {
            why: StopReason::BankFull,
            to: fell,
            at: Steps(4),
        }],
        completions: 5,
        skills: BTreeMap::from([(skill, moved)]),
        chars: BTreeMap::from([(there(c.chars.names.ids().next()), moved)]),
        got: BTreeMap::from([(stack, (6, 7))]),
        used: BTreeMap::from([(stack, 8)]),
        made: 9,
        upgraded: BTreeMap::from([(InstanceId(4), (Ql(10), Ql(11)))]),
        raised: (c.projects.names.ids().take(1))
            .map(|p| (p, (Ql(10), Ql(11))))
            .collect(),
        restored: BTreeMap::from([(InstanceId(5), Ql(12))]),
        things: BTreeMap::from([(InstanceId(4), saw), (InstanceId(5), log)]),
        cant_restore: BTreeMap::from([(saw, there(c.tags.get("log")))]),
        eaten: BTreeMap::from([(log, 13)]),
        meal_over: Some(Steps(14)),
        ran_out: BTreeMap::from([(log, Steps(15))]),
        kills: BTreeMap::from([(rat, 16)]),
        butchered: BTreeMap::from([(
            fell,
            Butchered {
                cut: 17,
                missed: 18,
                got: BTreeMap::from([(log, 19)]),
            },
        )]),
        deaths: 20,
        animals: vec![AnimalId(21)],
        coats: BTreeMap::from([(there(c.species.names.get("sheep")), 0b1010)]),
        rests: 22,
        held: BTreeMap::from([(log, 29)]),
        thrown_away: BTreeMap::from([(log, 23)]),
        sold: BTreeMap::from([(saw, (39, 40))]),
        wares_used: BTreeSet::from([log]),
        rarities: [24, 25, 26],
        pets: vec![(skill, Steps(27))],
        finds: vec![Find {
            tier: Rarity::Fantastic,
            item: saw,
            instance: Some(InstanceId(6)),
            passed: true,
            at: Steps(28),
        }],
        took_over: BTreeMap::from([
            (Role::Tool(kind), (one(1), one(2))),
            (Role::Arrow, (some, some)),
        ]),
        coins: -29,
        paid: BTreeMap::from([(fell, 38)]),
        veins: BTreeMap::from([(fell, (30, 31))]),
        no_room: BTreeSet::from([fell]),
        caskets: BTreeMap::from([(there(c.caskets.names.get("chest")), 32)]),
        trail_steps: 33,
        built: BTreeSet::from([kiln]),
        loads: BTreeMap::from([(kiln, 34)]),
        went_out: BTreeSet::from([kiln]),
        waits: BTreeSet::from([kiln]),
        ran_dry: BTreeSet::from([kiln]),
        settled: Some((rat, rat)),
        from: Steps(35),
        at: Steps(36),
        roads: BTreeMap::from([(there(c.roads.names.get("wood")), 37)]),
        hunt: hunts(c),
        season: Some(Season::Winter),
    }
}

/// The fields of `it`, each as it is written.
fn fields(it: &impl Debug) -> BTreeMap<String, String> {
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    let mut field = String::new();
    for line in format!("{it:#?}").lines() {
        // A field of its own, not of one of them.
        let own = line.strip_prefix("    ").and_then(|l| l.split_once(": "));
        if let Some((name, _)) = own.filter(|(name, _)| !name.starts_with([' ', '}', ']'])) {
            name.clone_into(&mut field);
        }
        all.entry(field.clone()).or_default().push_str(line);
    }
    all
}

#[test]
fn a_save_in_the_middle_of_a_time_away_keeps_every_field_of_its_report() {
    let content = content();
    let report = full(&content);
    let nothing = fields(&AwayReport::default());
    let says = fields(&report);
    assert!(says.len() > 40, "{:?}", says.keys());
    for (name, value) in &says {
        let empty = nothing.get(name) == Some(value) && value.starts_with("    ");
        assert!(!empty, "{name} says nothing here: give it a value");
    }
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.away = Some(AwayRun {
        total: Steps(900),
        left: Steps(600),
        beyond_cap: Steps(2),
        report,
    });
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let back = save::from_text(content, &text);
    let (back, _, _) = back.unwrap_or_else(|e| panic!("{e:?}"));
    let kept = there(back.world.away.as_ref());
    let kept_says = fields(&kept.report);
    for (name, value) in &says {
        assert_eq!(kept_says.get(name), Some(value), "{name} is not saved");
    }
    assert_eq!(kept, there(sim.world.away.as_ref()));
}
