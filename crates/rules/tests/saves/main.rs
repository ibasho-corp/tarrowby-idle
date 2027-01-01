//! Saves (`docs/architecture.md` §12): the golden fixtures of each version
//! load to known hashes; newer and damaged saves are refused; renames,
//! orphans, `edited`, a missing skill and a vanished action; and a maxed
//! save's size.
//!
//! The fixtures (`v3_*.ron`, read with `include_str!`: the rules read no
//! files) are unfrozen until the first kept playtest build (ticket 0006):
//! while they are, a change to a saved shape rewrites them. To write them
//! again, run `cargo test -p tarrowby-idle-rules --test saves -- --ignored
//! --nocapture print_fixtures`, paste each below its header comment, and
//! update its hash here and in the header.

mod maxed;

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::content::{Content, ContentFile, fixtures};
use rules::save::dto::{CopiesDto, InstanceDto, PileDto, StackDto, lots, qualities};
use rules::save::{
    LoadNotes, SAVE_VERSION, SaveError, SaveFile, SaveMeta, from_text, migrate, to_text,
};
use rules::state::singles::FIRST_COPY;
use rules::state::{Lot, Stack, StackKey, Until};
use rules::{Coins, Command, InstanceId, Mult, Pts, Ql, Sim, World};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// The stamp the tests save with.
fn made(content: &Content) -> Made {
    Made::new("tests", ContentHash(content.fingerprint))
}

/// Saved at the same wall time every run.
fn meta() -> SaveMeta {
    SaveMeta {
        saved_at_ms: 1_797_000_000_000,
        newest_wall_ms: 1_797_000_000_000,
        orphans: BTreeMap::new(),
        opened: String::new(),
        guide: String::new(),
    }
}

/// Saves `sim` with the tests' stamp and meta.
fn save(sim: &Sim) -> String {
    to_text(sim, &made(&sim.content), &meta())
}

/// Loads `text` onto `content`, which must work.
fn load(content: &Arc<Content>, text: &str) -> (Sim, SaveMeta, LoadNotes) {
    match from_text(content.clone(), text) {
        Ok(loaded) => loaded,
        Err(e) => panic!("the save doesn't load: {e:?}"),
    }
}

/// A new world.
fn fresh() -> Sim {
    Sim::new(fixtures::tiny(), 7)
}

/// Felling birch, a few logs in and an attempt half done.
fn mid_gather() -> Sim {
    let mut sim = fresh();
    let Some((action, _)) = sim.content.actions.find("fell_birch") else {
        panic!("no fell_birch");
    };
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    for command in [start, Command::Advance { steps: 2_000 }] {
        if let Err(r) = sim.apply(&command) {
            panic!("{command:?} refused: {r:?}");
        }
    }
    sim
}

/// Felling birch with an away run open: an hour away, a part caught up.
fn mid_away() -> Sim {
    let mut sim = mid_gather();
    for command in [
        Command::Away { seconds: 3_600 },
        Command::CatchUp { steps: 50_000 },
    ] {
        if let Err(r) = sim.apply(&command) {
            panic!("{command:?} refused: {r:?}");
        }
    }
    sim
}

/// Fighting at the edge of the wood with a few kills, wounds and drops in,
/// a foe standing.
fn in_combat() -> Sim {
    let mut sim = fresh();
    let engage = Command::Fight(rules::combat::FightCmd::Engage {
        area: rules::AreaId(0),
        creature: None,
    });
    for command in [engage, Command::Advance { steps: 9_000 }] {
        if let Err(r) = sim.apply(&command) {
            panic!("{command:?} refused: {r:?}");
        }
    }
    sim
}

/// Each fixture: its name, its text and the hash it loads to.
const FIXTURES: [(&str, &str, u64); 4] = [
    (
        "v3_fresh",
        include_str!("v3_fresh.ron"),
        0xc5be_7309_e902_2081,
    ),
    (
        "v3_mid_gather",
        include_str!("v3_mid_gather.ron"),
        0x3516_d38e_a59e_8024,
    ),
    (
        "v3_mid_away",
        include_str!("v3_mid_away.ron"),
        0x06f4_9f21_2d3e_1263,
    ),
    (
        "v3_in_combat",
        include_str!("v3_in_combat.ron"),
        0xb7db_da7f_13d2_34c4,
    ),
];

/// The fixture's save text: its lines but the header comment.
fn body(text: &str) -> String {
    text.lines()
        .filter(|l| !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

#[test]
#[ignore = "writes the fixtures' text, to paste when a saved shape changes"]
fn print_fixtures() {
    for (name, sim) in [
        ("v3_fresh", fresh()),
        ("v3_mid_gather", mid_gather()),
        ("v3_mid_away", mid_away()),
        ("v3_in_combat", in_combat()),
    ] {
        eprintln!("{name} {:#x}\n{}\n", sim.hash().0, save(&sim));
    }
}

/// The saves of the demos: of version 1, which every one up to the 14th wrote, and of
/// version 2, by the version, what they were doing and the text.
const DEMOS: [(u32, &str, &str); 8] = [
    (1, "fresh", include_str!("v1_fresh.ron")),
    (1, "mid_gather", include_str!("v1_mid_gather.ron")),
    (1, "mid_away", include_str!("v1_mid_away.ron")),
    (1, "in_combat", include_str!("v1_in_combat.ron")),
    (2, "fresh", include_str!("v2_fresh.ron")),
    (2, "mid_gather", include_str!("v2_mid_gather.ron")),
    (2, "mid_away", include_str!("v2_mid_away.ron")),
    (2, "in_combat", include_str!("v2_in_combat.ron")),
];

/// Saves of the older versions come back whole:
/// what was going on goes on, and nothing waits for content or is dropped.
#[test]
fn a_demos_save_comes_back_whole() {
    let content = fixtures::tiny();
    for (version, name, text) in DEMOS {
        let begins = format!("(version:{version},");
        assert!(body(text).starts_with(&begins), "{name}");
        let (mut sim, meta, notes) = load(&content, text);
        // Another build wrote it: its hash says nothing here.
        let notes = LoadNotes {
            edited: false,
            ..notes
        };
        assert_eq!(notes, LoadNotes::default(), "{name}");
        assert_eq!(meta, self::meta(), "{name}");
        assert_eq!(sim.world.activity.is_idle(), name == "fresh", "{name}");
        // It goes on, and is saved as one of this build's.
        let on = if name == "mid_away" {
            Command::CatchUp { steps: 3_600 }
        } else {
            Command::Advance { steps: 3_600 }
        };
        assert!(sim.apply(&on).is_ok(), "{name}");
        assert!(save(&sim).starts_with("(version:3,"), "{name}");
    }
}

/// Ticket 0719: money is at a hundredth from version 3 on. An older save's moves when it
/// is read, a part of a copper made whole, and never again.
#[test]
fn an_old_saves_money_moves_once_and_rounds_up() {
    let content = fixtures::tiny();
    for (version, name, text) in DEMOS {
        assert_eq!(text.matches("coins:5000").count(), 1, "{version} {name}");
        for (had, has) in [
            (0, 0),
            (1, 1),
            (99, 1),
            (100, 1),
            (101, 2),
            (5_000, 50),
            (u64::MAX, u64::MAX / 100 + 1),
        ] {
            let old = text.replace("coins:5000", &format!("coins:{had}"));
            let (sim, ..) = load(&content, &old);
            assert_eq!(sim.world.coins, Coins(has), "{version} {name}: {had}");
            let again = save(&sim);
            assert!(again.starts_with("(version:3,"), "{version} {name}");
            let (back, ..) = load(&content, &again);
            assert_eq!(back.world, sim.world, "{version} {name}: {had}");
        }
    }
}

/// The report of a time away moves with it: what patients paid and the rest, neither
/// taking from the other.
#[test]
fn an_old_reports_money_moves_once_and_rounds_up() {
    let content = fixtures::tiny();
    let text = include_str!("v2_mid_away.ron");
    assert_eq!(text.matches("coins:0,").count(), 1);
    // Any work's name does for the test.
    let (by, other) = ("fell_birch", "fell_oak");
    for (coins, paid, earned) in [
        ((50 + 50), (50, 50), (2, 0)),
        ((250 + 100 + 49), (250, 100), (4, 1)),
        ((250 + 100 - 149), (250, 100), (4, -1)),
        ((1 + 1 - 7_000), (1, 1), (2, -70)),
        (-7_099, (0, 0), (0, -70)),
    ] {
        let new = format!(
            "coins:{coins},paid:{{\"{by}\":{},\"{other}\":{}}},",
            paid.0, paid.1
        );
        let (sim, ..) = load(&content, &text.replace("coins:0,", &new));
        let report = &sim.world.away.as_ref().unwrap().report;
        assert_eq!(report.earned(), earned, "{new}");
        assert_eq!(report.coins, earned.0.cast_signed() + earned.1, "{new}");
        let (back, ..) = load(&content, &save(&sim));
        assert_eq!(back.world, sim.world, "{new}");
    }
}

/// The first demos opened with half the bank: a save of theirs gets the rest.
#[test]
fn an_old_saves_small_bank_grows_to_a_new_worlds() {
    let content = fixtures::tiny();
    let slots = content.tuning.start.bank_slots;
    let text = include_str!("v1_fresh.ron");
    for (had, has) in [(slots / 2, slots), (slots + 8, slots + 8)] {
        let old = text.replace(&format!("slots:{slots}"), &format!("slots:{had}"));
        assert_ne!(old, text);
        let (sim, ..) = load(&content, &old);
        assert_eq!(sim.world.bank.slots, has);
    }
    // One of this version keeps what it has.
    let text = include_str!("v3_fresh.ron");
    let old = text.replace(&format!("slots:{slots}"), "slots:9");
    assert_eq!(load(&content, &old).0.world.bank.slots, 9);
}

#[test]
fn a_save_from_before_the_records_is_the_world_it_was() {
    let text = include_str!("before_0309_no_records.ron");
    let (sim, _, notes) = load(&fixtures::tiny(), text);
    assert_eq!(sim.hash().0, 0x3134_8f69_c47f_ae1d);
    assert_eq!(notes, LoadNotes::default());
    assert_eq!(sim.world.records, rules::records::Records::default());
    assert_eq!(sim.world.roads, rules::roads::Roads::default());
}

#[test]
fn a_save_from_before_lucky_moments_is_the_world_it_was() {
    let text = include_str!("before_0232_no_clock.ron");
    let (mut sim, _, notes) = load(&fixtures::tiny(), text);
    assert_eq!(sim.hash().0, 0xeca4_151d_d2c2_b9f5);
    assert_eq!(notes, LoadNotes::default());
    assert_eq!(sim.world.rarity, rules::rarity::RarityClock::default());
    // Its first wait starts as it goes on.
    sim.apply(&Command::Advance { steps: 1 }).unwrap();
    assert!(sim.world.rarity.next.remaining() > 0);
}

#[test]
fn a_lucky_world_comes_back_as_it_was() {
    let mut sim = mid_gather();
    sim.world.rarity.lucky = true;
    let Some((log, _)) = sim.content.items.find("log_birch") else {
        panic!("no log_birch");
    };
    sim.world.finds.insert(log, [2, 1, 0]);
    let text = save(&sim);
    let (back, meta, notes) = load(&sim.content, &text);
    assert_eq!(back.world, sim.world);
    assert_eq!(notes, LoadNotes::default());
    // A find of a thing this content lacks waits for it.
    let odd = text.replace("finds:{\"log_birch\"", "finds:{\"log_yew\"");
    assert_ne!(odd, text);
    let (back, meta_odd, _) = load(&sim.content, &odd);
    assert!(back.world.finds.is_empty());
    assert!(meta_odd.orphans.contains_key("find:log_yew"));
    let again = to_text(&back, &made(&sim.content), &meta_odd);
    let (_, kept, _) = load(&sim.content, &again);
    assert_eq!(kept.orphans, meta_odd.orphans);
    assert!(meta.orphans.is_empty());
}

/// A job with a rare log picked for it, and a rare meal: both come back; the
/// log gone from the content, the work stops.
#[test]
fn work_with_a_rare_log_and_a_rare_meal_come_back() {
    use rules::state::Rarity;
    let content = fixtures::with_food();
    let mut sim = Sim::new(content.clone(), 7);
    let item = |name: &str| content.items.find(name).map(|(id, _)| id).unwrap();
    let (log, stew) = (item("log_birch"), item("stew"));
    let put = |sim: &mut Sim, id| sim.world.bank.put(id, Rarity::Rare, 1, Ql(300_000));
    let food = put(&mut sim, stew);
    let key = put(&mut sim, log);
    sim.apply(&Command::Body(rules::body::BodyCmd::Eat { food }))
        .unwrap();
    let action = content.actions.find("saw_plank_birch").unwrap().0;
    let with = vec![(rules::Holding::Stack(key), 1)];
    let using = rules::rarity::RareCmd::Use { action, with };
    sim.apply(&Command::Rare(using)).unwrap();
    sim.apply(&Command::Advance { steps: 30 }).unwrap();
    let text = save(&sim);
    let (back, _, notes) = load(&content, &text);
    assert_eq!(back.world, sim.world);
    assert_eq!(notes, LoadNotes::default());
    let odd = text.replace("log_birch", "log_yew");
    let (back, _, notes) = load(&content, &odd);
    assert!(notes.stopped);
    assert!(back.world.activity.is_idle());
}

#[test]
fn the_fixtures_load_to_known_hashes() {
    let content = fixtures::tiny();
    for (name, text, hash) in FIXTURES {
        let (sim, meta, notes) = load(&content, text);
        assert_eq!(sim.hash().0, hash, "{name} loads to {:#x}", sim.hash().0);
        assert_eq!(notes, LoadNotes::default(), "{name}");
        assert_eq!(meta, self::meta(), "{name}");
        // Saved again with its own stamp, it is the same text.
        let made = match SaveFile::read(text) {
            Ok((file, _)) => file.made,
            Err(e) => panic!("{name}: {e:?}"),
        };
        assert_eq!(
            to_text(&sim, &made, &meta),
            body(text),
            "{name} saves as it was"
        );
    }
}

#[test]
fn a_save_that_rested_goes_on_working() {
    // From before ticket 0212, when stamina ran out and stopped the work.
    let content = fixtures::tiny();
    let (sim, _, notes) = load(&content, include_str!("before_0212_resting.ron"));
    assert!(!notes.stopped, "{notes:?}");
    assert_eq!(sim.world.activity, mid_gather().world.activity);
    let (felling, _) = content.skills.find("woodcutting").unwrap();
    assert_eq!(sim.world.skill(felling), Pts(1_131_926), "as it was saved");
}

/// Ticket 0231: damage is dropped, a broken thing is a usable one at its
/// quality, and that quality is its best; the Repairing skill waits with the
/// orphans.
#[test]
fn a_save_with_damaged_and_broken_things_has_them_whole() {
    let content = fixtures::tiny();
    let text = include_str!("before_0231_damage.ron");
    let (sim, meta, notes) = load(&content, text);
    assert!(!notes.stopped, "{notes:?}");
    assert_eq!(sim.world.bank.instances.len(), 2);
    for held in sim.world.bank.instances.values() {
        assert_eq!((held.ql, held.best), (Ql(200_000), Ql(200_000)));
        assert_eq!(held.used, 0);
    }
    let saw = content.tool_kinds.get("saw").unwrap();
    assert!(rules::gear::best_tool(&content, &sim.world, &sim.world.bank, (saw, None)).is_some());
    assert!(!sim.world.settings.no_upkeep, "on, as in a new world");
    let run = sim.world.away.as_ref().unwrap();
    assert_eq!(run.report.stopped, None, "a reason there is no more");
    assert!(meta.orphans.contains_key("skill:repairing"), "{meta:?}");
    assert!(!text.contains("best:") && save(&sim).contains("ql:200000,)"));
}

/// Ticket 0235: a save from before the pets starts to count its hours now.
#[test]
fn a_save_from_before_the_pets_counts_from_now() {
    let content = fixtures::tiny();
    let (mut sim, _, notes) = load(&content, include_str!("before_0235_no_pets.ron"));
    assert!(!notes.stopped && sim.world.pets.worked.is_empty());
    sim.apply(&Command::Advance { steps: 500 }).unwrap();
    let (felling, _) = content.skills.find("woodcutting").unwrap();
    assert_eq!(sim.world.pets.worked(felling), rules::Steps(500));
}

#[test]
fn the_fixtures_are_the_worlds_they_name() {
    let content = fixtures::tiny();
    for ((name, text, _), sim) in
        FIXTURES
            .into_iter()
            .zip([fresh(), mid_gather(), mid_away(), in_combat()])
    {
        let world = stepped(sim.clone());
        assert_eq!(stepped(load(&content, text).0), world, "{name}");
        // The last version's too.
        let what = name.trim_start_matches("v3_");
        let old = DEMOS.iter().find(|old| (old.0, old.1) == (2, what));
        let (.., old) = old.unwrap();
        // It has each stack by six bands: so has the other, for this.
        let both = [load(&content, old).0, sim].map(by_six_bands).map(stepped);
        assert_eq!(both[0], both[1], "v2_{what}");
    }
}

/// `sim` with its stacks as they come out of a save from before the fine bands.
fn by_six_bands(mut sim: Sim) -> Sim {
    for stack in sim.world.bank.stacks.values_mut() {
        let rows = stack
            .bands()
            .map(|(band, of)| (band.0, of.count, of.ql_sum));
        let rows: Vec<_> = rows.collect();
        let locked = stack.locked;
        *stack = Stack::of_bands(stack.all(), &rows, &[]);
        stack.locked = locked;
    }
    sim
}

/// `sim` a step on, with its plain things counted (ticket 0722): these saves have each
/// by itself, and loading one changes nothing of that. The others are numbered anew:
/// one taken into use has a new number where the plain ones were counted.
fn stepped(mut sim: Sim) -> World {
    let steps = 1;
    let step = match sim.world.away {
        Some(_) => Command::CatchUp { steps },
        None => Command::Advance { steps },
    };
    assert!(sim.apply(&step).is_ok(), "{step:?}");
    let mut world = sim.world;
    assert!(world.equipped.is_empty() && world.waiting().count() == 0);
    let own: Vec<_> = world.bank.instances.own().keys().copied().collect();
    world.next_instance = 0;
    for id in own {
        let new = world.new_instance();
        if let Some(thing) = world.bank.instances.remove(&id) {
            world.bank.instances.insert(new, thing);
        }
    }
    world
}

/// Ticket 0219: a save from before anything was worn, with nothing in its
/// `equipped`, loads as it was and fights with what it fought with; it is
/// given nothing, and a shield it gets later is used at once.
#[test]
fn a_save_from_before_gear_fights_as_it_did() {
    let content = fixtures::tiny();
    let (sim, _, notes) = load(&content, include_str!("v1_in_combat.ron"));
    assert!(!notes.stopped);
    assert!(sim.world.equipped.is_empty());
    assert_eq!(sim.world.bank.instances.len(), 2, "the hatchet and the saw");
    let (weapon, _) = rules::combat::weapon(&content, &sim.world).unwrap();
    assert_eq!(weapon.0, 0);
    assert_eq!(rules::combat::shield(&content, &sim.world), None);
}

/// Ticket 0382: a thing worn that goes in no slot any more, as a carving knife
/// did, is put away and can be sold; nothing else changes.
#[test]
fn a_worn_thing_that_is_no_gear_any_more_is_put_away() {
    let content = fixtures::tiny();
    let (mut sim, ..) = load(&content, include_str!("v2_fresh.ron"));
    let slot = content.slots.get("main_hand").unwrap();
    let saw = content.items.find("saw").unwrap().0;
    let held = sim.world.bank.instances.iter().find(|(_, i)| i.item == saw);
    let id = *held.unwrap().0;
    sim.world.equipped.insert(slot, id);
    let text = to_text(&sim, &made(&content), &SaveMeta::default());
    let (back, ..) = load(&content, &text);
    assert!(back.world.equipped.is_empty());
    assert!(back.world.bank.instances.contains_key(&id));
    assert!(!rules::bank_cmd::in_use(&back.world, id));
}

#[test]
fn a_save_reads_through_a_value_as_migrations_will() {
    for (name, text, _) in FIXTURES {
        let direct: SaveFile = match ron::from_str(text) {
            Ok(file) => file,
            Err(e) => panic!("{name}: {e}"),
        };
        let value: ron::Value = match ron::from_str(text) {
            Ok(value) => value,
            Err(e) => panic!("{name}: {e}"),
        };
        let through = migrate(SAVE_VERSION, value).and_then(|v| {
            v.into_rust::<SaveFile>()
                .map_err(|e| SaveError::Unreadable(e.to_string()))
        });
        assert_eq!(through, Ok(direct), "{name}");
    }
}

#[test]
fn a_newer_save_is_refused_untouched() {
    let text = save(&fresh()).replacen("(version:3,", "(version:4,", 1);
    let before = text.clone();
    let refused = from_text(fixtures::tiny(), &text).map(|_| ());
    assert_eq!(refused, Err(SaveError::Newer { version: 4 }));
    assert_eq!(text, before);
    // Even one whose other fields no longer parse.
    let odd = "(world:\"a shape from the future\",version:9)";
    let refused = from_text(fixtures::tiny(), odd).map(|_| ());
    assert_eq!(refused, Err(SaveError::Newer { version: 9 }));
}

#[test]
fn old_and_damaged_saves_are_refused() {
    let text = save(&fresh()).replacen("(version:3,", "(version:0,", 1);
    let refused = from_text(fixtures::tiny(), &text).map(|_| ());
    assert_eq!(refused, Err(SaveError::TooOld { version: 0 }));
    for bad in ["", "not a save", "(version:1)", "(version:1,made:3)"] {
        let refused = from_text(fixtures::tiny(), bad).map(|_| ());
        assert!(matches!(refused, Err(SaveError::Unreadable(_))), "{bad:?}");
    }
}

/// The tiny content with the hatchet (the item and its skill) called an
/// axe and carpentry called joinery, and renames from the old ids.
fn renamed() -> Arc<Content> {
    let text = fixtures::TINY
        .replace("hatchet", "axe")
        .replace("carpentry", "joinery")
        .replacen(
            "    tuning: [",
            "    renames: [(kind: Item, from: \"hatchet\", to: \"axe\"),\n\
             (kind: Skill, from: \"carpentry\", to: \"joinery\"),\n\
             (kind: Skill, from: \"hatchet\", to: \"axe\")],\n    tuning: [",
            1,
        );
    let file = ContentFile {
        path: "renamed.ron",
        text: &text,
    };
    match Content::build(&[file]) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("the renamed content doesn't build: {errors:?}"),
    }
}

#[test]
fn a_rename_in_content_maps_an_old_id() {
    let mut old = fresh();
    let Some((carpentry, _)) = old.content.skills.find("carpentry") else {
        panic!("no carpentry");
    };
    old.world.skills[usize::from(carpentry.0)] = Pts(12_345_678);
    let content = renamed();
    let (sim, _, notes) = load(&content, &save(&old));
    let Some((axe, _)) = content.items.find("axe") else {
        panic!("no axe");
    };
    let Some((joinery, _)) = content.skills.find("joinery") else {
        panic!("no joinery");
    };
    assert!(sim.world.bank.instances.values().any(|i| i.item == axe));
    assert_eq!(sim.world.skill(joinery), Pts(12_345_678));
    assert_eq!(
        notes.renamed,
        [
            ("carpentry".to_owned(), "joinery".to_owned()),
            ("hatchet".to_owned(), "axe".to_owned()),
        ]
    );
    assert_eq!(notes.orphaned, Vec::<String>::new());
    assert!(!notes.edited, "a rename is not an edit");
}

/// What a thing is used for is kept by names: it is still known when the skill or the
/// ware has another one now (ticket 0742).
#[test]
fn a_role_saved_by_an_old_name_is_the_same_role() {
    use rules::in_use::Role;
    let new = renamed();
    for (old, now) in [
        ("tool_for.saw.carpentry", "tool_for.saw.joinery"),
        ("clothes.1.carpentry", "clothes.1.joinery"),
        ("ware.hatchet", "ware.axe"),
    ] {
        let role = Role::from_id(&new, old).unwrap_or_else(|| panic!("no {old}"));
        assert_eq!(role.id(&new), now);
        assert_eq!(Role::from_id(&new, now), Some(role));
    }
    assert_eq!(Role::from_id(&new, "tool_for.saw.nothing"), None);
}

#[test]
fn an_unknown_id_survives_a_load_and_a_save_as_an_orphan() {
    // Saved by a build whose content has the axe; loaded by one without.
    let new = renamed();
    let mut first = Sim::new(new.clone(), 7);
    let Some((joinery, _)) = new.skills.find("joinery") else {
        panic!("no joinery");
    };
    first.world.skills[usize::from(joinery.0)] = Pts(3_000_000);
    let text = save(&first);
    let old = fixtures::tiny();
    let (back, meta, notes) = load(&old, &text);
    assert_eq!(notes.orphaned, ["instance:0", "skill:axe", "skill:joinery"]);
    assert!(!back.world.bank.instances.contains_key(&InstanceId(0)));
    assert_eq!(back.world.next_instance, first.world.next_instance);
    // Saved again with the orphans, then loaded where the axe is back.
    let again = to_text(&back, &made(&old), &meta);
    let (third, _, notes) = load(&old, &again);
    assert_eq!(notes.orphaned, ["instance:0", "skill:axe", "skill:joinery"]);
    let (restored, meta, notes) = load(&new, &to_text(&third, &made(&old), &meta));
    assert!(notes.orphaned.is_empty(), "{:?}", notes.orphaned);
    assert!(meta.orphans.is_empty());
    assert_eq!(restored.world, first.world);
    assert_eq!(restored.hash(), first.hash());
}

#[test]
fn an_edited_save_still_loads_and_says_so() {
    let sim = fresh();
    let mut file = SaveFile::of(&sim, &made(&sim.content), &meta());
    file.world.coins += 1_000_000;
    let (back, _, notes) = load(&sim.content, &file.to_text());
    assert!(notes.edited);
    assert_eq!(back.world.coins.0, sim.world.coins.0 + 1_000_000);
    let (_, _, notes) = load(&sim.content, &save(&back));
    assert!(!notes.edited, "saved again, it is the game's own");
}

#[test]
fn a_skill_the_save_lacks_starts_at_its_start() {
    let mut sim = fresh();
    let Some((carpentry, _)) = sim.content.skills.find("carpentry") else {
        panic!("no carpentry");
    };
    let start = sim.world.skill(carpentry);
    sim.world.skills[usize::from(carpentry.0)] = Pts(50_000_000);
    let mut file = SaveFile::of(&sim, &made(&sim.content), &meta());
    file.world.skills.remove("carpentry");
    let (back, _, _) = load(&sim.content, &file.to_text());
    assert_eq!(back.world.skill(carpentry), start);
}

#[test]
fn a_vanished_action_leaves_the_character_idle() {
    let sim = mid_gather();
    let mut file = SaveFile::of(&sim, &made(&sim.content), &meta());
    let Some(work) = file.world.activity.work.as_mut() else {
        panic!("not working");
    };
    work.action = "fell_unobtainium".to_owned();
    file.world
        .familiarity
        .insert("fell_unobtainium".to_owned(), 9);
    let (back, meta, notes) = load(&sim.content, &file.to_text());
    assert_eq!(back.world.activity, rules::state::Activity::Idle);
    assert!(notes.stopped);
    assert_eq!(notes.orphaned, ["familiarity:fell_unobtainium"]);
    assert_eq!(
        meta.orphans
            .get("familiarity:fell_unobtainium")
            .map(String::as_str),
        Some("9")
    );
}

#[test]
fn a_rename_that_joins_two_skills_keeps_the_most_of_them() {
    // Both ids in one save, the old one sorting before the new (carpentry)
    // or after it (hatchet), and the higher in either place.
    let content = renamed();
    for (carpentry, joinery) in [(60, 5), (5, 60)] {
        for (hatchet, axe) in [(60, 5), (5, 60)] {
            let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
            let skills = &mut file.world.skills;
            for (name, points) in [
                ("carpentry", carpentry),
                ("joinery", joinery),
                ("hatchet", hatchet),
                ("axe", axe),
            ] {
                skills.insert(name.to_owned(), Pts::points(points).0);
            }
            let (sim, ..) = load(&content, &file.to_text());
            for name in ["joinery", "axe"] {
                let id = content.skills.names.get(name).expect("a skill");
                assert_eq!(sim.world.skill(id), Pts::points(60), "{name}");
            }
        }
    }
    // One alone is what it is, below its start too.
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    file.world.skills.insert("hatchet".to_owned(), 7);
    let (sim, ..) = load(&content, &file.to_text());
    let axe = content.skills.names.get("axe").expect("the axe's");
    assert_eq!(sim.world.skill(axe), Pts(7));
}

#[test]
fn a_pin_of_the_save_wins_over_an_orphaned_one() {
    let sim = Sim::new(fixtures::with_kitchen(), 7);
    let mut file = SaveFile::of(&sim, &made(&sim.content), &meta());
    let pin = |item: &str| rules::save::dto::PinDto {
        action: "fry_fish".to_owned(),
        tag: "fish".to_owned(),
        item: item.to_owned(),
        rarity: "common".to_owned(),
        tier: 0,
    };
    file.world.settings.pins.push(pin("trout"));
    let orphan = ron::to_string(&pin("salmon")).expect("plain data");
    file.orphans.insert("pin:fry_fish:fish".to_owned(), orphan);
    let (loaded, ..) = load(&sim.content, &file.to_text());
    let (fry, _) = sim.content.actions.find("fry_fish").expect("the fish");
    let tag = sim.content.tags.get("fish").expect("the tag");
    let pinned = loaded.world.settings.pin(fry, tag).expect("a pin");
    let (trout, _) = sim.content.items.find("trout").expect("trout");
    assert_eq!(pinned.item, trout);
}

#[test]
fn a_save_of_another_build_is_never_marked_edited() {
    let sim = fresh();
    let mut file = SaveFile::of(&sim, &made(&sim.content), &meta());
    // As when a later build saves another shape.
    file.hash ^= 1;
    let text = file.to_text();
    let edited = |made: Option<&Made>| {
        rules::save::from_text_made(sim.content.clone(), &text, made)
            .map(|(_, _, notes)| notes.edited)
    };
    assert_eq!(edited(Some(&file.made)), Ok(true));
    assert_eq!(edited(None), Ok(true));
    let later = Made::new("later", ContentHash(1));
    assert_eq!(edited(Some(&later)), Ok(false));
}

/// A save from before caskets were counted by kind (ticket 0779) keeps its count of them
/// all, and starts at none of each.
#[test]
fn a_save_from_before_the_new_counts_starts_them_at_none() {
    let mut sim = mid_gather();
    sim.world.veins.caskets.opened = 5;
    rules::records::did(&mut sim.world, "harvest");
    let text = save(&sim);
    for word in ["trails", "upgraded", "won_hurt", "grove_felled"] {
        assert!(
            !text.contains(word),
            "{word}: a world without it saves none"
        );
    }
    let (back, _, notes) = load(&fixtures::tiny(), &text);
    assert_eq!(notes, LoadNotes::default());
    assert_eq!(back.world.veins.caskets.opened, 5);
    assert!(back.world.records.opened.is_empty());
    assert_eq!(rules::records::times(&back.world, "harvest"), 1);
    assert_eq!(back.hash(), sim.hash());
}

/// ADR-0021: under a fifth of what a stored save may unpack to (`session/pack.rs`). What is
/// stored of it is judged by the game's own test of the same save.
#[test]
fn a_maxed_save_is_far_from_too_much_to_unpack() {
    let file = maxed::save(made(&fixtures::tiny()));
    let text = file.to_text();
    assert!(text.len() < 3 * 512 * 1024, "{} bytes", text.len());
    assert_eq!(SaveFile::read(&text), Ok((file, false)));
}

#[test]
fn purchases_save_and_an_unknown_shop_is_an_orphan() {
    let mut sim = fresh();
    sim.world.coins = rules::Coins(1_000_000);
    let buy = Command::Shop(rules::shop::ShopCmd::Buy {
        shop: rules::ShopId(0),
        offer: 1,
        count: 3,
    });
    sim.apply(&buy).unwrap_or_else(|r| panic!("{r:?}"));
    let content = fixtures::tiny();
    let (back, _, notes) = load(&content, &save(&sim));
    assert_eq!(notes, LoadNotes::default());
    assert_eq!(back.world.shops.count(rules::ShopId(0), 1), 3);
    assert_eq!(back.hash(), sim.hash());
    // A shop this content lacks is kept as an orphan, and comes back.
    let text = save(&sim).replace("\"trader\":{1:3,}", "\"tinker\":{1:3,}");
    let (lost, meta, notes) = load(&content, &text);
    assert_eq!(notes.orphaned, ["shop:tinker:1"]);
    assert!(lost.world.shops.is_empty());
    let mut dto = rules::save::dto::SavePart::to_dto(&lost.world, &content);
    let kept = dto.adopt(meta.orphans);
    assert!(kept.is_empty());
    assert_eq!(dto.shops["tinker"][&1], 3);
}

/// A save from before the pantry (ticket 0217), its bank over full of food:
/// it loads as it was, saves as it was, and only gets its slots back.
#[test]
fn an_old_save_over_full_of_food_gets_its_slots_back() {
    let content = fixtures::with_pantry();
    let mut sim = Sim::new(content.clone(), 7);
    let tools = sim.world.bank.used(&content);
    for (id, def) in content.items.iter() {
        if def.stack && content.in_pantry(id) {
            sim.world.grant(&content, id, 40, rules::Ql(300_000));
        }
    }
    sim.world.bank.slots = tools + 2;
    assert!(sim.world.bank.stacks.len() > 2);
    let text = save(&sim);
    let (mut loaded, _, notes) = load(&content, &text);
    assert_eq!(notes, LoadNotes::default());
    assert_eq!(loaded.world, sim.world);
    assert_eq!(save(&loaded), text);
    assert_eq!(loaded.world.bank.free(&content), 2);
    let (action, _) = content.actions.find("fell_birch").unwrap();
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    assert!(loaded.apply(&start).is_ok());
}

/// The tiny content with two skills part of woodcutting now, and a broom
/// cut from the game.
fn joined() -> Arc<Content> {
    let add = "    renames: [(kind: Skill, from: \"carving\", to: \"woodcutting\"),\n\
               (kind: Skill, from: \"whittling\", to: \"woodcutting\")],\n\
               gone: [(item: \"broom\", value: \"0.20c\"),\n\
               (item: \"box\", value: \"3.00c\", single: true, rare_sells: 40)],\n    tuning: [";
    let text = fixtures::TINY.replacen("    tuning: [", add, 1).replacen(
        "text: {",
        "text: { \"gone.broom\": \"Broom\", \"gone.box\": \"Box\",",
        1,
    );
    let file = ContentFile {
        path: "joined.ron",
        text: &text,
    };
    Content::build(&[file]).map_or_else(|e| panic!("{e:?}"), Arc::new)
}

#[test]
fn a_skill_that_is_part_of_another_leaves_it_the_higher_level() {
    let content = joined();
    let Some((wood, _)) = content.skills.find("woodcutting") else {
        panic!("no woodcutting");
    };
    // The one it joins comes before or after it, and is lower or higher.
    for (own, carving, whittling, want) in [(5, 9, 2, 9), (12, 9, 2, 12), (5, 1, 14, 14)] {
        let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
        let points = |n: u32| Pts::points(n).0;
        for (id, level) in [
            ("woodcutting", own),
            ("carving", carving),
            ("whittling", whittling),
        ] {
            file.world.skills.insert(id.to_owned(), points(level));
        }
        let (sim, _, notes) = load(&content, &file.to_text());
        assert_eq!(sim.world.skill(wood), Pts::points(want));
        assert!(notes.orphaned.is_empty(), "{:?}", notes.orphaned);
        // Only what was learned is told of.
        assert_eq!(
            notes.joined.len(),
            1 + usize::from(carving > 1),
            "{notes:?}"
        );
        // Saved again, it is as any other.
        let (again, _, notes) = load(&content, &save(&sim));
        assert_eq!(again.world, sim.world);
        assert_eq!(notes.joined.len(), 0);
    }
}

#[test]
fn an_item_that_is_no_more_is_paid_for_once() {
    let content = joined();
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    let had = file.world.coins;
    let slots = file.world.bank.stacks.len();
    let broom = |rarity: &str, tier, count: u64, ql: u64| StackDto {
        item: "broom".to_owned(),
        rarity: rarity.to_owned(),
        tier,
        count,
        ql_sum: count * ql * 10_000,
        ..StackDto::default()
    };
    file.world.bank.stacks.push(broom("common", 0, 10, 50));
    file.world.bank.stacks.push(broom("common", 1, 2, 20));
    file.world.bank.splits.insert("broom".to_owned(), 300_000);
    let (sim, meta, notes) = load(&content, &file.to_text());
    assert_eq!(sim.world.bank.stacks.len(), slots);
    assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
    let [(item, count, paid)] = &notes.gone[..] else {
        panic!("{:?}", notes.gone);
    };
    assert_eq!((item.as_str(), *count), ("broom", 12));
    // What the shop would have paid for them.
    let sold = |count, ql: u32| {
        let broom = content.gone["broom"];
        let common = rules::state::Rarity::Common;
        rules::rarity::gone_worth(&content, broom, common, Ql(ql * Ql::SCALE), count).0
    };
    // Whole copper, the part of one made whole.
    assert_eq!(paid.0, (sold(10, 50) + sold(2, 20)).div_ceil(100));
    assert!(paid.0 > 0);
    assert_eq!(sim.world.coins.0, had + paid.0);
    // Never again.
    let (again, _, notes) = load(&content, &save(&sim));
    assert_eq!(again.world.coins, sim.world.coins);
    assert_eq!(notes.gone.len(), 0);
}

/// `content`'s fresh save of version 2 with `rows` as its bank's stacks, as 0.6.2 wrote
/// them.
fn of_0_6_2(rows: &str) -> String {
    let text = include_str!("v2_fresh.ron");
    let bank = text.split_once("bank:(stacks:[");
    let rest = bank.and_then(|(before, rest)| Some((before, rest.split_once("],instances:")?)));
    let Some((before, (_, after))) = rest else {
        panic!("no stacks in {text}");
    };
    format!("{before}bank:(stacks:[{rows}],instances:{after}")
}

/// The best unit known of an old band stays known where the rest is as good to the whole
/// point: 45.9 beside 45.1, one lot since the fine bands (ticket 0742).
#[test]
fn the_best_unit_of_an_old_band_stays_known_beside_the_rest() {
    let (whole, best) = (Lot::of(9, Ql(451_000)), Ql(459_000));
    let whole = Lot {
        count: 10,
        ql_sum: whole.ql_sum + u64::from(best.0),
    };
    let rows = [(2, whole.count, whole.ql_sum)];
    let stack = Stack::of_bands(whole, &rows, &[(2, best.0)]);
    assert_eq!((stack.lots().len(), stack.all()), (1, whole));
    assert_eq!(stack.best(), best);
    // Below other bands, where a stack knows no best, nothing is made up.
    let more = Lot::of(3, Ql(970_000));
    let rows = [rows[0], (5, more.count, more.ql_sum)];
    let mut both = whole;
    both.put(more);
    let stack = Stack::of_bands(both, &rows, &[(2, best.0)]);
    assert_eq!((stack.all(), stack.best()), (both, Ql(970_000)));
}

/// Ticket 0725: the six bands of a save of 0.6.2 become a lot each, at its average, and
/// a best unit known one of its own. Nothing is lost, gained or worth more or less.
#[test]
fn a_stack_of_six_bands_is_all_there_and_worth_the_same() {
    let content = fixtures::tiny();
    // 7 of 10, 40 of 45.5 on average whose best was 58, 3 of 97.
    let text = of_0_6_2(
        "(item:\"log_birch\",rarity:\"common\",tier:0,count:50,ql_sum:21810003,locked:true,\
         bands:[(0,7,700000),(2,40,18200003),(5,3,2910000)],tops:[(2,580000)]),\
         (item:\"log_oak\",rarity:\"rare\",tier:0,count:9,ql_sum:4000004,locked:false)",
    );
    let (sim, _, notes) = load(&content, &text);
    assert!(notes.orphaned.is_empty() && notes.gone.is_empty());
    let (birch, _) = content.items.find("log_birch").expect("birch");
    let (oak, _) = content.items.find("log_oak").expect("oak");
    let key = StackKey::common(birch);
    let logs = sim.world.bank.stack(key).expect("the birch");
    assert_eq!(
        (logs.count, logs.ql_sum, logs.locked),
        (50, 21_810_003, true)
    );
    let rows = [(0, 7, 700_000), (2, 40, 18_200_003), (5, 3, 2_910_000)];
    let bands = logs.bands().map(|(band, of)| (band.0, of.count, of.ql_sum));
    assert_eq!(bands.collect::<Vec<_>>(), rows);
    assert_eq!(logs.lots().len(), 4, "the best of 58 is by itself");
    assert_eq!(logs.best_of(Ql(500_000).band()), Ql(580_000));
    let rare = StackKey {
        rarity: rules::state::Rarity::Rare,
        ..StackKey::common(oak)
    };
    let oaks = sim.world.bank.stack(rare).expect("the oak");
    assert_eq!((oaks.count, oaks.ql_sum), (9, 4_000_004));
    // The shop pays by quality, along a line between two marks: within a coin.
    let pays = |lots: Vec<Lot>| {
        let better = rules::mods::prices(&content, &sim.world);
        let kind = (birch, rules::state::Rarity::Common);
        rules::trade::Goods::new(&content, kind, better, lots)
            .pays()
            .0
    };
    let before = rows.map(|(_, count, ql_sum)| Lot { count, ql_sum });
    let (before, now) = (pays(before.to_vec()), pays(logs.lots().to_vec()));
    assert!(before.abs_diff(now) <= 1, "{before} then, {now} now");
    // Loaded a second time it is the same.
    let (again, _, notes) = load(&content, &save(&sim));
    assert_eq!(again.world, sim.world);
    assert_eq!(again.hash(), sim.hash());
    assert_eq!(notes, LoadNotes::default());
}

/// Every unit of every older version's save is there, at its quality, and loading what
/// is saved then changes nothing.
#[test]
fn every_older_bank_is_all_there() {
    let content = fixtures::tiny();
    for (version, name, text) in DEMOS {
        let (file, _) = SaveFile::read(text).expect("it reads");
        let (sim, ..) = load(&content, text);
        let old: BTreeMap<_, _> = file
            .world
            .bank
            .stacks
            .iter()
            .map(|s| {
                assert_eq!(s.rarity, "common", "{version} {name}");
                ((s.item.clone(), s.tier), (s.count, s.ql_sum, s.locked))
            })
            .collect();
        let now = sim.world.bank.stacks.iter().map(|(key, s)| {
            let item = content.items.names.name(key.item).to_owned();
            ((item, key.tier), (s.count, s.ql_sum, s.locked))
        });
        assert_eq!(now.collect::<BTreeMap<_, _>>(), old, "{version} {name}");
        let (again, ..) = load(&content, &save(&sim));
        assert_eq!(again.world, sim.world, "{version} {name}");
    }
}

/// Of a stack of many fine bands that this build has no item for, what is no more is paid
/// for, and what it doesn't know waits with all its units, as do the plain copies.
#[test]
fn units_of_many_qualities_wait_for_what_isnt_known() {
    let mut units = Stack::default();
    for ql in [100_000, 104_000, 105_000, 420_000, 1_000_000] {
        units.put(10, Ql(ql));
    }
    let of = |item: &str| StackDto {
        item: item.to_owned(),
        rarity: "common".to_owned(),
        lots: rules::save::dto::lots(&units),
        ..StackDto::default()
    };
    let content = joined();
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    let had = file.world.coins;
    file.world.bank.held.push(&of("broom"));
    file.world.bank.held.push(&of("axe"));
    file.world.bank.copies.push(rules::save::dto::CopiesDto {
        item: "comet".to_owned(),
        rarity: String::new(),
        of: "50*3".to_owned(),
    });
    let mut odd = of("log_oak");
    odd.rarity = "rare".to_owned();
    odd.lots.push('W');
    file.world.bank.held.push(&odd);
    let (sim, meta, notes) = load(&content, &file.to_text());
    let [(item, count, paid)] = &notes.gone[..] else {
        panic!("{:?}", notes.gone);
    };
    assert_eq!((item.as_str(), *count), ("broom", 50));
    assert_eq!(sim.world.coins.0, had + paid.0);
    let waits = [
        "copies:comet:",
        "stack:axe:common:0",
        "stack:log_oak:rare:0",
    ];
    assert_eq!(notes.orphaned, waits);
    // It waits through a save, and is back where the item is.
    let again = to_text(&sim, &made(&content), &meta);
    let (_, meta, notes) = load(&content, &again);
    assert_eq!(notes.orphaned, waits);
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta);
    let axe = file.orphans.remove("stack:axe:common:0").expect("it waits");
    let birch = axe.replace("\"axe\"", "\"log_birch\"");
    file.orphans = BTreeMap::from([("stack:log_birch:common:0".to_owned(), birch)]);
    let (back, ..) = load(&content, &file.to_text());
    let (birch, _) = content.items.find("log_birch").expect("birch");
    let all = back.world.bank.stacks_of(birch).map(|(_, s)| s.lots());
    assert!(all.into_iter().any(|lots| lots == units.lots()));
}

/// Bundles come apart when what is in them is no more: it is paid for as loose ones are,
/// and what the content doesn't know waits for it.
#[test]
fn bundles_of_what_is_no_more_are_paid_for() {
    let content = joined();
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    let had = file.world.coins;
    let of = |item: &str| PileDto {
        size: 20,
        units: Some(StackDto {
            item: item.to_owned(),
            rarity: "common".to_owned(),
            count: 40,
            ql_sum: 40 * 500_000,
            ..StackDto::default()
        }),
        singles: Vec::new(),
        copies: Vec::new(),
    };
    file.world.bank.bundles = vec![of("broom"), of("comet")];
    let (sim, meta, notes) = load(&content, &file.to_text());
    // 40 of 0.20c at 40% are 3.2c, the part of a copper made whole.
    assert_eq!(notes.gone, [("broom".to_owned(), 40, Coins(4))]);
    assert_eq!(sim.world.coins.0, had + 4);
    assert!(sim.world.bank.bundles.is_empty());
    assert_eq!(meta.orphans.len(), 1, "{:?}", meta.orphans);
}

/// What this build doesn't know waits whole, however often it is loaded and saved: the
/// loose ones and each bundle of a tool and of a thing that stacks (ticket 0742).
#[test]
fn loose_ones_and_bundles_of_what_is_not_known_all_wait() {
    let (old, new) = (fixtures::tiny(), renamed());
    let mut file = SaveFile::of(&Sim::new(new.clone(), 7), &made(&new), &meta());
    let axes = |ql: u32, n: u64| CopiesDto {
        item: "axe".to_owned(),
        rarity: String::new(),
        of: qualities([(Ql(ql * Ql::SCALE), n)].into_iter()),
    };
    let own = |id: u32| InstanceDto {
        id,
        item: "axe".to_owned(),
        ql: 300_000,
        locked: true,
        ..InstanceDto::default()
    };
    let pile = |size, copies: Vec<CopiesDto>, singles: Vec<InstanceDto>| PileDto {
        size,
        copies,
        singles,
        ..PileDto::default()
    };
    file.world.bank.instances = vec![own(1)];
    file.world.bank.copies = vec![axes(20, 3)];
    file.world.bank.bundles = vec![
        pile(5, vec![axes(20, 9)], vec![own(2)]),
        pile(4, vec![axes(20, 9), axes(40, 7)], Vec::new()),
    ];
    let logs = |n: u64| {
        let mut all = Stack::default();
        all.put(n, Ql(500_000));
        StackDto {
            item: "log_comet".to_owned(),
            rarity: "common".to_owned(),
            count: n,
            ql_sum: n * 500_000,
            lots: lots(&all),
            ..StackDto::default()
        }
    };
    for (n, size) in [(7, 0), (40, 20), (40, 10)] {
        if size == 0 {
            file.world.bank.held.push(&logs(n));
        } else {
            file.world.bank.bundled.push(&logs(n));
            file.world.bank.bundled.sizes.push(size);
        }
    }
    let mut text = file.to_text();
    for _ in 0..3 {
        let (sim, kept, _) = load(&old, &text);
        assert_eq!(kept.orphans.len(), 9 + 2, "{:?}", kept.orphans);
        text = to_text(&sim, &made(&old), &kept);
    }
    // In a build that knows them they are all there.
    let (sim, kept, _) = load(&new, &text);
    let (axe, _) = new.items.find("axe").expect("the axe");
    let held = &sim.world.bank.instances;
    let count = |ql: u32| {
        let all = held.entries().filter(|(_, i, _)| i.item == axe);
        let all = all.filter(|(_, i, _)| i.ql == Ql(ql * Ql::SCALE));
        all.map(|(.., n)| n).sum::<u64>()
    };
    assert_eq!([count(20), count(30), count(40)], [3 + 9 + 9, 2, 7]);
    let waits = kept.orphans.values();
    let waits = waits.filter_map(|text| ron::from_str::<StackDto>(text).ok());
    assert_eq!(waits.map(|s| s.count).sum::<u64>(), 7 + 40 + 40);
    assert_eq!(kept.orphans.len(), 3, "{:?}", kept.orphans);
}

/// The numbers from `FIRST_COPY` on stand for plain copies: a thing of its own that an
/// edited save gives one waits, and the others of its bundle are loose (ticket 0742).
#[test]
fn a_thing_with_a_number_of_the_plain_copies_waits() {
    const ODD: u32 = FIRST_COPY + 7;
    let content = fixtures::tiny();
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    let saw = |id: u32| InstanceDto {
        id,
        item: "saw".to_owned(),
        // Not to the hundredth, as no plain copy is.
        ql: 300_001,
        locked: true,
        ..InstanceDto::default()
    };
    file.world.bank.instances = vec![saw(ODD), saw(50)];
    file.world.bank.bundles = vec![PileDto {
        size: 2,
        singles: vec![saw(51), saw(ODD + 1)],
        ..PileDto::default()
    }];
    file.world.next_instance = u32::MAX;
    let (mut sim, kept, _) = load(&content, &file.to_text());
    let own = sim.world.bank.instances.own().keys().map(|id| id.0);
    assert_eq!(own.collect::<Vec<_>>(), [50, 51]);
    assert_eq!(sim.world.bank.instances.copies().count(), 0);
    assert!(sim.world.bank.bundles.is_empty());
    let waits: Vec<_> = kept.orphans.keys().cloned().collect();
    let want = [ODD, ODD + 1].map(|id| format!("instance:{id}"));
    assert_eq!(waits, want);
    // The next thing gets a number of a thing of its own.
    assert!(sim.world.new_instance().0 < FIRST_COPY);
}

/// A thing that didn't stack, and one that sold for more when it was Rare, is paid for
/// as the shop did.
#[test]
fn a_rare_thing_that_is_no_more_is_paid_for_as_such() {
    let content = joined();
    let mut file = SaveFile::of(&fresh(), &made(&content), &meta());
    let had = file.world.coins;
    file.world.bank.instances.push(InstanceDto {
        id: 900,
        item: "box".to_owned(),
        rarity: "rare".to_owned(),
        ql: 500_000,
        ..InstanceDto::default()
    });
    let (sim, _, notes) = load(&content, &file.to_text());
    let core = &content.tuning.core;
    let by_ql = core.price_by_ql.at(500_000);
    let want = rules::units::apply_mults(300, &[by_ql, core.sell_ratio, Mult(40 * Mult::SCALE)]);
    let want = want.div_ceil(100);
    assert_eq!(notes.gone, [("box".to_owned(), 1, Coins(want))]);
    assert_eq!(sim.world.coins.0, had + want);
}

/// A fight saved while its style was the fight's own (before ticket 0331) goes on.
#[test]
fn a_fight_saved_with_its_style_in_it_goes_on() {
    let content = fixtures::tiny();
    let new = include_str!("v1_in_combat.ron").replace("mode:\"normal\",", "");
    let old = new.replace("pick:None,", "pick:None,mode:\"normal\",");
    assert_ne!(old, new);
    let (sim, _, notes) = load(&content, &old);
    assert!(!notes.stopped);
    assert_eq!(sim.world, load(&content, &new).0.world);
}

/// A fight saved with its focus, which is gone since ticket 0624, goes on.
#[test]
fn a_fight_saved_with_focus_in_it_goes_on() {
    let content = fixtures::tiny();
    let new = include_str!("v1_in_combat.ron");
    let focus = "pick:None,focus:Some((length:3600,left:1200)),";
    let old = new.replace("pick:None,", focus);
    assert_ne!(old, new);
    let (sim, _, notes) = load(&content, &old);
    assert!(!notes.stopped);
    assert!(matches!(
        sim.world.activity,
        rules::state::Activity::Fighting(_)
    ));
    assert_eq!(sim.world, load(&content, new).0.world);
}
