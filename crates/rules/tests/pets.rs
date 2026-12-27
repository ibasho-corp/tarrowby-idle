//! Pets (ticket 0235, `docs/design/pets.md`): when one comes, whose hours
//! count, what it gives, and that the same pet comes at the same step live,
//! away and however time is split.

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use rules::content::{Content, ContentFile, fixtures};
use rules::pets::{self, Found, HOUR, PetCmd, PetEvent, PetsTuning};
use rules::state::{Activity, Until, Work};
use rules::{ActionId, AreaId, Command, Event, Mult, Refusal, Sim, SkillId, Steps, World};
use shuyi_core::{SimRng, TurnRules};

/// Beside the tiny content: a pet for felling and one for fighting, none
/// for sawing.
const PETS: &str = r#"(
    pets: [(id: "woodcutting"), (id: "fighting")],
    text: {
        "pet.woodcutting": "Owl", "pet.woodcutting.kind": "Owl", "pet.woodcutting.about": "An owl.",
        "pet.fighting": "Wolf", "pet.fighting.kind": "Wolf", "pet.fighting.about": "A wolf.",
    },
)"#;

fn built(files: &[&str]) -> Result<Arc<Content>, String> {
    let files: Vec<ContentFile<'_>> = files
        .iter()
        .map(|text| ContentFile {
            path: "test.ron",
            text,
        })
        .collect();
    let content = Content::build(&files).map_err(|e| format!("{e:?}"))?;
    Ok(Arc::new(content))
}

fn content(files: &[&str]) -> Arc<Content> {
    built(files).unwrap_or_else(|e| panic!("{e}"))
}

fn with_pets() -> Arc<Content> {
    content(&[fixtures::TINY, PETS])
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    match sim.apply(command) {
        Ok(events) => events,
        Err(why) => panic!("{command:?}: {why:?}"),
    }
}

fn skill(sim: &Sim, id: &str) -> SkillId {
    match sim.content.skills.find(id) {
        Some((id, _)) => id,
        None => panic!("no skill {id}"),
    }
}

fn action(sim: &Sim, id: &str) -> ActionId {
    match sim.content.actions.find(id) {
        Some((id, _)) => id,
        None => panic!("no action {id}"),
    }
}

/// A new world felling birch.
fn felling(content: Arc<Content>, seed: u64) -> Sim {
    let mut sim = Sim::new(content, seed);
    let start = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    run(&mut sim, &start);
    sim
}

fn engage() -> Command {
    Command::Fight(rules::combat::FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    })
}

/// The time worked at which felling's pet comes to `sim`.
fn felling_due(sim: &Sim) -> Steps {
    let pet = &sim.content.pets[&skill(sim, "woodcutting")];
    pets::due(&sim.content.tuning.pets, sim.world.seed, pet)
}

/// Counts felling as worked until `short` steps before its pet comes.
fn nearly(sim: &mut Sim, short: u64) {
    let felling = skill(sim, "woodcutting");
    let worked = Steps(felling_due(sim).0.saturating_sub(short));
    sim.world.pets.worked.insert(felling, worked);
}

fn joined(events: &[Event]) -> Vec<(SkillId, Steps)> {
    let pets = events.iter().filter_map(|e| match e {
        Event::Pet(PetEvent::Joined { skill, after }) => Some((*skill, *after)),
        _ => None,
    });
    pets.collect()
}

/// How many worlds the pace is measured over.
const N: u64 = 20_000;

#[test]
fn a_pet_comes_after_360_hours_on_average_and_1080_at_most() {
    let t = PetsTuning::default();
    let (mut sum, mut day, mut most) = (0u64, 0u64, 0u64);
    let (mut first, mut late, mut still) = (0u64, 0u64, 0u64);
    for seed in 0..N {
        let due = t.due(SimRng::stream(seed, "pet.mining").next_u32()).0;
        sum += due;
        most = most.max(due);
        day += u64::from(due <= 16 * HOUR);
        first += u64::from(due <= 200 * HOUR);
        still += u64::from(due > 600 * HOUR);
        late += u64::from(due > 600 * HOUR && due <= 800 * HOUR);
    }
    let mean = sum / N;
    assert!(mean.abs_diff(360 * HOUR) <= 360 * HOUR / 50, "mean {mean}");
    assert!(most <= 1_080 * HOUR);
    // "Some people get one on the first day": 4.1% in 16 hours.
    assert!((350..=470).contains(&(day * 10_000 / N)), "{day}");
    // No slow start and no rise: 200 hours are as good early as late.
    let (early, late) = (first * 1_000 / N, late * 1_000 / still);
    assert!(early.abs_diff(late) <= 30, "{early} against {late}");
}

#[test]
fn it_comes_on_its_step_shows_itself_and_is_told_of_once() {
    let mut sim = felling(with_pets(), 5);
    nearly(&mut sim, 100);
    assert_eq!(joined(&run(&mut sim, &Command::Advance { steps: 99 })), []);
    let felling = skill(&sim, "woodcutting");
    let due = felling_due(&sim);
    let came = joined(&run(&mut sim, &Command::Advance { steps: 1 }));
    assert_eq!(came, [(felling, due)]);
    let found = Found {
        at: Steps(100),
        after: due,
    };
    assert_eq!(sim.world.pets.found[&felling], found);
    assert_eq!(sim.world.pets.shown, Some(felling));
    // Never twice, and its hours go on being counted.
    let more = run(&mut sim, &Command::Advance { steps: 500_000 });
    assert_eq!(joined(&more), []);
    assert_eq!(sim.world.pets.worked(felling), due.plus(500_000));
}

#[test]
fn a_pet_past_due_comes_with_the_next_step_of_its_work() {
    let mut sim = Sim::new(with_pets(), 5);
    let felling = skill(&sim, "woodcutting");
    let past = felling_due(&sim).plus(77);
    sim.world.pets.worked.insert(felling, past);
    assert_eq!(joined(&run(&mut sim, &Command::Advance { steps: 600 })), []);
    let start = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    run(&mut sim, &start);
    let came = joined(&run(&mut sim, &Command::Advance { steps: 1 }));
    assert_eq!(came, [(felling, past.plus(1))]);
}

#[test]
fn hours_go_to_the_skill_of_the_job() {
    let mut sim = Sim::new(with_pets(), 5);
    run(&mut sim, &Command::Advance { steps: 1_000 });
    assert!(sim.world.pets.worked.is_empty(), "idle hours don't count");
    let start = |sim: &Sim, id| Command::Start {
        action: action(sim, id),
        target: None,
        until: Until::Forever,
    };
    let fell = start(&sim, "fell_birch");
    run(&mut sim, &fell);
    run(&mut sim, &Command::Advance { steps: 5_000 });
    let saw = start(&sim, "saw_plank_birch");
    run(&mut sim, &saw);
    run(&mut sim, &Command::Advance { steps: 60 });
    run(&mut sim, &engage());
    run(&mut sim, &Command::Advance { steps: 30 });
    let worked: Vec<(&str, u64)> = sim
        .world
        .pets
        .worked
        .iter()
        .map(|(s, n)| (sim.content.skills.names.name(*s), n.0))
        .collect();
    // Not the parent of sawing, nor the hatchet's or the sword's skill. A
    // skill with no pet counts too: it may get one later.
    assert_eq!(
        worked,
        [("carpentry", 60), ("fighting", 30), ("woodcutting", 5_000)]
    );
}

#[test]
fn a_pet_makes_its_own_work_three_percent_faster() {
    let mut sim = Sim::new(with_pets(), 5);
    let (fell, saw) = (action(&sim, "fell_birch"), action(&sim, "saw_plank_birch"));
    let steps = |sim: &Sim, a: ActionId| sim.plan(a, None).map(|p| p.steps);
    let (felling, sawing) = (steps(&sim, fell), steps(&sim, saw));
    let (Ok(before), Ok(_)) = (&felling, &sawing) else {
        panic!("{felling:?} {sawing:?}");
    };
    let swings = |sim: &Sim| rules::combat::swing::character_steps(&sim.content, &sim.world);
    let bare = swings(&sim);
    let (wood, fight) = (skill(&sim, "woodcutting"), skill(&sim, "fighting"));
    sim.world.pets.found.insert(wood, Found::default());
    let after = u64::from(*before) * 10_000 / 10_300;
    assert_eq!(steps(&sim, fell).map(u64::from), Ok(after));
    assert_eq!(steps(&sim, saw), sawing);
    assert_eq!(swings(&sim), bare);
    sim.world.pets.found.insert(fight, Found::default());
    let expected = bare.map(|s| u64::from(s) * 10_000 / 10_300);
    assert_eq!(swings(&sim).map(u64::from), expected);
    // Shown or not, it is the same.
    run(&mut sim, &Command::Pet(PetCmd::Show(Some(wood))));
    assert_eq!(steps(&sim, fell).map(u64::from), Ok(after));
}

#[test]
fn only_a_pet_that_came_can_be_shown() {
    let mut sim = felling(with_pets(), 5);
    let felling = skill(&sim, "woodcutting");
    let before = sim.hash();
    let show = |s| Command::Pet(PetCmd::Show(s));
    assert_eq!(sim.apply(&show(Some(felling))), Err(Refusal::Unknown));
    assert_eq!(sim.apply(&show(Some(SkillId(999)))), Err(Refusal::Unknown));
    assert_eq!(sim.hash(), before);
    nearly(&mut sim, 1);
    run(&mut sim, &Command::Advance { steps: 1 });
    run(&mut sim, &show(None));
    assert_eq!(sim.world.pets.shown, None);
    // The second doesn't push itself forward.
    let fighting = skill(&sim, "fighting");
    let pet = &sim.content.pets[&fighting];
    let due = pets::due(&sim.content.tuning.pets, sim.world.seed, pet);
    sim.world.pets.worked.insert(fighting, due);
    run(&mut sim, &engage());
    run(&mut sim, &Command::Advance { steps: 1 });
    assert_eq!(sim.world.pets.found.len(), 2);
    assert_eq!(sim.world.pets.shown, None);
    run(&mut sim, &show(Some(fighting)));
    assert_eq!(sim.world.pets.shown, Some(fighting));
}

#[test]
fn pets_move_no_other_luck() {
    let seed = 11;
    let mut without = felling(fixtures::tiny(), seed);
    let mut with = felling(with_pets(), seed);
    let day = Command::Advance { steps: 5_184_000 };
    let (a, b) = (run(&mut without, &day), run(&mut with, &day));
    assert_eq!(joined(&b), [], "pick another seed: this one's pet came");
    assert_eq!(a, b);
    assert_eq!(without.hash(), with.hash());
    // Another pet in the list changes nothing of the first's hour.
    let one = PETS.replace(", (id: \"fighting\")", "");
    let one = content(&[fixtures::TINY, &one]);
    for seed in 0..50 {
        let (a, b) = (Sim::new(one.clone(), seed), Sim::new(with_pets(), seed));
        assert_eq!(felling_due(&a), felling_due(&b));
    }
}

#[test]
fn the_away_report_names_it() {
    let mut sim = felling(with_pets(), 5);
    nearly(&mut sim, 40_000);
    let mut live = sim.clone();
    let (felling, due) = (skill(&sim, "woodcutting"), felling_due(&sim));
    run(&mut live, &Command::Advance { steps: 216_000 });
    run(&mut sim, &Command::Away { seconds: 3_600 });
    let mut events = Vec::new();
    for _ in 0..5 {
        events.extend(run(&mut sim, &Command::CatchUp { steps: 50_000 }));
    }
    let [Event::AwayOver(report)] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(report.pets, [(felling, due)]);
    assert_eq!(sim.world.pets.found[&felling].at, Steps(40_000));
    assert_eq!(sim.world, live.world);
}

fn saved(sim: &Sim, orphans: std::collections::BTreeMap<String, String>) -> String {
    use shuyi_core::made::{ContentHash, Made};
    let meta = rules::save::SaveMeta {
        saved_at_ms: 1,
        newest_wall_ms: 1,
        orphans,
        ..Default::default()
    };
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    rules::save::to_text(sim, &made, &meta)
}

fn loaded(content: Arc<Content>, text: &str) -> (Sim, rules::save::SaveMeta) {
    match rules::save::from_text(content, text) {
        Ok((sim, meta, _)) => (sim, meta),
        Err(e) => panic!("the save doesn't load: {e:?}"),
    }
}

#[test]
fn a_save_keeps_them_and_those_of_a_skill_it_lost() {
    let mut sim = felling(with_pets(), 5);
    nearly(&mut sim, 1);
    run(&mut sim, &Command::Advance { steps: 90 });
    let text = saved(&sim, std::collections::BTreeMap::new());
    let (back, _) = loaded(sim.content.clone(), &text);
    assert_eq!(back.world, sim.world);
    // Its skill gone from the content, its hours and its pet are kept aside,
    // and come back with it.
    let lost = text.replace("\"woodcutting\"", "\"old_felling\"");
    let (without, meta) = loaded(sim.content.clone(), &lost);
    assert!(without.world.pets.found.is_empty());
    assert_eq!(without.world.pets.shown, None);
    assert!(meta.orphans.contains_key("pet_found:old_felling"));
    assert!(meta.orphans.contains_key("pet_worked:old_felling"));
    let again = saved(&without, meta.orphans).replace("old_felling", "woodcutting");
    let (again, _) = loaded(sim.content.clone(), &again);
    assert_eq!(again.world.pets.found, sim.world.pets.found);
    let felling = skill(&sim, "woodcutting");
    assert!(again.world.pets.worked(felling) >= sim.world.pets.worked(felling));
    // A pet this content has no row for stays, and gives nothing.
    let (bare, _) = loaded(fixtures::tiny(), &text);
    assert_eq!(bare.world.pets, sim.world.pets);
    assert_eq!(pets::mods(&bare.content, &bare.world).count(), 0);
}

/// Two skills that are part of woodcutting now and one that is gone, each
/// with the pet it had.
const OLD: &str = r#"(
    pets: [(id: "woodcutting"), (id: "fighting"), (id: "carving", old: true),
        (id: "whittling", old: true), (id: "flying", old: true)],
    renames: [(kind: Skill, from: "carving", to: "woodcutting"),
        (kind: Skill, from: "whittling", to: "woodcutting")],
    text: {
        "pet.woodcutting": "Owl", "pet.woodcutting.kind": "Owl", "pet.woodcutting.about": "An owl.",
        "pet.fighting": "Wolf", "pet.fighting.kind": "Wolf", "pet.fighting.about": "A wolf.",
        "pet.carving": "Tit", "pet.carving.kind": "Tit", "pet.carving.about": "A tit.",
        "pet.whittling": "Rat", "pet.whittling.kind": "Rat", "pet.whittling.about": "A rat.",
        "pet.flying": "Jay", "pet.flying.kind": "Jay", "pet.flying.about": "A jay.",
        "was.carving": "Carving", "was.whittling": "Whittling", "was.flying": "Flying",
    },
)"#;

/// Pets of skills that became part of another, or are gone, stay with who has
/// them: shown or not, saved, and never two at once for one skill.
#[test]
fn a_pet_of_a_skill_that_is_no_more_stays() {
    let content = content(&[fixtures::TINY, OLD]);
    let mut before = felling(content.clone(), 5);
    nearly(&mut before, 1);
    run(&mut before, &Command::Advance { steps: 90 });
    // The save had felling's pet: here it is the old skills' instead.
    let own = saved(&before, std::collections::BTreeMap::new());
    let row = own.split_once("found:{").map(|(_, rest)| rest);
    let row = row
        .and_then(|rest| rest.split_once('}'))
        .map(|(row, _)| row);
    let row = row.unwrap_or_else(|| panic!("{own}")).to_owned();
    let with = |ids: &[&str], shown: &str| {
        let rows = ids.iter().map(|id| row.replace("woodcutting", id));
        let rows = rows.collect::<Vec<_>>().join(",");
        let text = own.replace(&row, &rows);
        text.replace(
            "shown:Some(\"woodcutting\")",
            &format!("shown:Some(\"{shown}\")"),
        )
    };
    let gives = |sim: &Sim| pets::mods(&sim.content, &sim.world).count();
    for (ids, shown, old, helps) in [
        (&["carving"][..], "carving", 1, 1),
        (&["carving", "whittling"], "whittling", 2, 1),
        (&["flying"], "flying", 1, 0),
        (
            &["woodcutting", "carving", "whittling", "flying"],
            "carving",
            3,
            1,
        ),
    ] {
        let (mut sim, meta) = loaded(content.clone(), &with(ids, shown));
        assert!(meta.orphans.is_empty(), "{:?}", meta.orphans);
        assert_eq!(sim.world.pets.old.len(), old, "{ids:?}");
        assert_eq!(gives(&sim), helps, "{ids:?}");
        let id = sim
            .world
            .pets
            .shown_old
            .unwrap_or_else(|| panic!("{ids:?}"));
        let of = pets::old(&content, id).unwrap_or_else(|| panic!("{id:?}"));
        assert_eq!(of.def.id, shown);
        let (back, _) = loaded(content.clone(), &saved(&sim, meta.orphans));
        assert_eq!(back.world, sim.world);
        // Put away and shown again; what it gives stays.
        run(&mut sim, &Command::Pet(PetCmd::Show(None)));
        assert_eq!((sim.world.pets.shown_old, gives(&sim)), (None, helps));
        run(&mut sim, &Command::Pet(PetCmd::ShowOld(id)));
        assert_eq!(sim.world.pets.shown_old, Some(id));
        // The skill's own pet still comes, and is then the one that helps.
        nearly(&mut sim, 1);
        run(&mut sim, &Command::Advance { steps: 90 });
        assert_eq!(sim.world.pets.found.len(), 1);
        assert_eq!((sim.world.pets.shown_old, gives(&sim)), (Some(id), 1));
    }
    // One that didn't come can't be shown.
    let show = Command::Pet(PetCmd::ShowOld(rules::ids::PetId(0)));
    assert_eq!(before.apply(&show), Err(Refusal::Unknown));
}

#[test]
fn a_world_that_never_worked_is_as_before_pets() {
    let sim = Sim::new(with_pets(), 7);
    assert!(!saved(&sim, std::collections::BTreeMap::new()).contains("pets"));
    assert_eq!(sim.hash(), Sim::new(fixtures::tiny(), 7).hash());
}

#[test]
fn a_pet_is_told_of_once_its_skill_has_work() {
    let only = r#"(
        pets: [(id: "woodcutting"), (id: "normal_fighting"), (id: "fighting")],
        text: {
            "pet.woodcutting": "A", "pet.woodcutting.kind": "A", "pet.woodcutting.about": "A.",
            "pet.normal_fighting": "B", "pet.normal_fighting.kind": "B",
            "pet.normal_fighting.about": "B.",
            "pet.fighting": "C", "pet.fighting.kind": "C", "pet.fighting.about": "C.",
        },
    )"#;
    let mut sim = Sim::new(content(&[fixtures::TINY, only]), 5);
    let open = |sim: &Sim| -> BTreeSet<String> {
        let skills = sim.content.skills.iter();
        let open = skills.filter(|(s, _)| pets::open(&sim.content, &sim.world, *s));
        open.map(|(_, d)| d.id.clone()).collect()
    };
    let names = |ids: &[&str]| ids.iter().map(|&s| s.to_owned()).collect::<BTreeSet<_>>();
    assert_eq!(open(&sim), names(&["fighting", "woodcutting"]));
    let normal = skill(&sim, "normal_fighting");
    sim.world.pets.found.insert(normal, Found::default());
    assert_eq!(
        open(&sim),
        names(&["fighting", "normal_fighting", "woodcutting"])
    );
}

#[test]
fn bad_rows_and_numbers_are_refused() {
    let bad = |text: &str| built(&[fixtures::TINY, text]).err().unwrap_or_default();
    assert!(bad(r#"(pets: [(id: "flying")])"#).contains("no skill `flying`"));
    let there = bad(r#"(pets: [(id: "woodcutting", old: true)])"#);
    assert!(there.contains("its skill is still there"), "{there}");
    assert!(bad(r#"(pets: [(id: "woodcutting")])"#).contains("no text `pet.woodcutting.kind`"));
    let tuning = |t: &str| bad(&format!("(tuning: [Pets({t})])"));
    let good = r#"(one_in: 383, certain: "1080h", faster: "3%")"#;
    assert_eq!(tuning(good), "");
    assert!(tuning(&good.replace("383", "1")).contains("one_in"));
    assert!(tuning(&good.replace("1080h", "10001h")).contains("certain"));
    assert!(tuning(&good.replace("3%", "51%")).contains("faster"));
    // The numbers the rules fall back to are the ones content writes.
    let text = format!("(tuning: [Pets({good})])");
    let content = content(&[fixtures::TINY, &text]);
    assert_eq!(content.tuning.pets, PetsTuning::default());
    assert_eq!(content.tuning.pets.faster, Mult(300));
}

#[test]
fn every_activity_says_whose_hours_it_counts() {
    let sim = felling(with_pets(), 5);
    let at = |activity: Activity| {
        let world = World {
            activity,
            ..sim.world.clone()
        };
        pets::at_work(&sim.content, &world)
    };
    assert_eq!(at(Activity::Idle), None);
    let work: Option<Work> = match &sim.world.activity {
        Activity::Working(w) => Some(w.clone()),
        _ => None,
    };
    let working = work.map_or_default(Activity::Working);
    assert_eq!(at(working), Some(skill(&sim, "woodcutting")));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Any split of a span with a pet due inside it is as the whole, and so
    /// is the same span away.
    #[test]
    fn the_same_pet_comes_at_the_same_step(
        seed in any::<u64>(),
        short in 0u64..400_000,
        cuts in proptest::collection::vec(1u32..90_000, 0..12),
    ) {
        let n = 432_000u32;
        let mut whole = felling(with_pets(), seed);
        nearly(&mut whole, short);
        let (mut split, mut away) = (whole.clone(), whole.clone());
        run(&mut whole, &Command::Advance { steps: n });
        let mut left = n;
        for cut in cuts {
            let steps = cut.min(left);
            run(&mut split, &Command::Advance { steps });
            left -= steps;
        }
        run(&mut split, &Command::Advance { steps: left });
        prop_assert_eq!(&split.world, &whole.world);
        run(&mut away, &Command::Away { seconds: u64::from(n) / 60 });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 70_001 });
        }
        prop_assert_eq!(&away.world, &whole.world);
        prop_assert_eq!(whole.world.pets.found.len(), 1);
    }
}
