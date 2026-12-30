//! The stations work is done at and the fires in them (ticket 0336): which
//! serves what, what a grade gives, and fuel that burns only at work.

use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{PARTS, TINY};
use rules::content::{Content, ContentError, ContentFile};
use rules::event::Discard;
use rules::fires;
use rules::projects::{ProjectCmd, ProjectEvent};
use rules::state::{Activity, Until};
use rules::units::{Mult, Ql};
use rules::{ActionId, Command, Event, ItemId, ProjectId, Refusal, Sim, VecSink, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// A hearth given, an oven to build, coal and logs to burn, bread and stew.
const FIRES: &str = r#"(
    items: [
        (id: "dough", stack: true, weight: "1kg", value: "0.01c", icon: "dough"),
        (id: "bread", stack: true, weight: "1kg", value: "0.02c", icon: "bread"),
        (id: "coal", stack: true, weight: "1kg", value: "0.02c", icon: "coal", fuel: (heat: "20%", burns: "1m")),
    ],
    skills: [
        (id: "stoking", kind: Main, page: "woodland", icon: "s"),
        (id: "bakery", kind: Main, page: "woodland", icon: "b"),
    ],
    projects: [
        (id: "hearth", station: (of: "hearth", heat: "8%")),
        (id: "hearth_2", station: (of: "hearth", grade: 2, heat: "16%",
            helps: [(target: Speed(All), op: Pct("-1%")), (target: Effective(All), op: Add("0.2"))]),
         parts: [(id: "course", pieces: 2, inputs: [Item(item: "dough", count: 1)])]),
        (id: "oven"),
        (id: "oven_1", station: (of: "oven", serves: ["bakery"], heat: "10%",
            helps: [(target: Speed(All), op: Pct("-2%")), (target: Double(All), op: Pct("1%"))]),
         parts: [(id: "course", pieces: 2, inputs: [Item(item: "dough", count: 1)])]),
    ],
    actions: [
        (id: "bake", skill: "bakery", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "hearth", never_fails: true,
         inputs: [Item(item: "dough", count: 1)], outputs: [(item: "bread")]),
        (id: "boil", skill: "stoking", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "hearth", never_fails: true,
         inputs: [Item(item: "dough", count: 1)], outputs: [(item: "bread")]),
        (id: "knead", skill: "bakery", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         never_fails: true,
         inputs: [Item(item: "dough", count: 1)], outputs: [(item: "bread")]),
        (id: "toast", skill: "bakery", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "hearth", never_fails: true,
         inputs: [Item(item: "log_birch", count: 1)], outputs: [(item: "bread")]),
    ],
    text: {
        "item.dough": "Dough", "item.dough.about": "Dough.", "item.bread": "Bread", "item.bread.about": "Bread.",
        "item.coal": "Coal", "item.coal.about": "Coal.",
        "skill.stoking": "Stoking", "skill.bakery": "Baking",
        "project.hearth": "Hearth", "project.hearth_2": "Stone hearth",
        "project.oven": "Oven", "project.oven_1": "Clay oven", "part.course": "Courses",
        "action.bake": "Bake", "action.boil": "Boil", "action.knead": "Knead", "action.toast": "Toast",
    },
)"#;

const TUNING: &str = r#"(tuning: [
    Fires((tag: "log", heat: "4%", burns: "2m", skill: "stoking", share: "10%")),
])"#;

fn content() -> Arc<Content> {
    built(FIRES).unwrap_or_else(|e| panic!("{e:#?}"))
}

/// The content with `hearths` for its fires and ovens.
fn built(hearths: &str) -> Result<Arc<Content>, Vec<ContentError>> {
    let tiny = TINY.replace(
        "Start((tools",
        r#"Start((stations: ["hearth"], bank_slots: 60, tools"#,
    );
    assert_ne!(tiny, TINY);
    let files = [
        ("tiny.ron", tiny.as_str()),
        ("parts.ron", PARTS),
        ("fires.ron", hearths),
        ("tuning.ron", TUNING),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files).map(Arc::new)
}

fn sim() -> Sim {
    let mut sim = Sim::new(content(), 5);
    give(&mut sim, "dough", 5_000, 50);
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

fn project(sim: &Sim, id: &str) -> ProjectId {
    let found = sim.content.projects.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no project {id}"))
}

fn give(sim: &mut Sim, id: &str, count: u32, ql: u32) {
    let (content, item) = (Arc::clone(&sim.content), item(sim, id));
    sim.world.grant(&content, item, count, Ql(ql * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    sim.apply_to(command, &mut sink)
        .unwrap_or_else(|why| panic!("{command:?} refused: {why:?}"));
    sink.events
}

fn begin(sim: &mut Sim, id: &str) {
    let action = action(sim, id);
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    run(sim, &start);
}

fn feed(sim: &Sim, station: &str, fuel: Option<&str>) -> Command {
    Command::Project(ProjectCmd::Feed {
        station: project(sim, station),
        fuel: fuel.map(|f| item(sim, f)),
    })
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let steps = seconds * 60;
    run(sim, &Command::Advance { steps })
}

fn steps(sim: &Sim, id: &str) -> u32 {
    let plan = sim.plan(action(sim, id), None);
    plan.unwrap_or_else(|why| panic!("{why:?}")).steps
}

fn build(sim: &mut Sim, id: &str, ql: u32) {
    let p = project(sim, id);
    sim.world.projects.built.insert(p, Ql(ql * Ql::SCALE));
}

#[test]
fn an_oven_takes_over_bread_and_nothing_else() {
    let mut sim = sim();
    let at = |sim: &Sim, id: &str| {
        let def = sim.content.actions.get(action(sim, id));
        fires::at(&sim.content, &sim.world, def)
    };
    let before = ["bake", "boil", "knead"].map(|id| steps(&sim, id));
    let hearth = project(&sim, "hearth");
    assert_eq!(at(&sim, "bake"), Some(hearth));
    build(&mut sim, "oven_1", 100);
    let oven = project(&sim, "oven");
    assert_eq!(at(&sim, "bake"), Some(oven));
    assert_eq!((at(&sim, "boil"), at(&sim, "knead")), (Some(hearth), None));
    // Ten times 2% at the oven alone; the skill it needs no station for too.
    assert_eq!(steps(&sim, "bake"), before[0] * 100 / 120);
    assert_eq!(steps(&sim, "boil"), before[1]);
    assert_eq!(steps(&sim, "knead"), before[2]);
    let double = |id: &str| sim.plan(action(&sim, id), None).unwrap().double.0;
    assert_eq!((double("bake"), double("knead")), (100_000_000, 0));
}

/// The oven of one tab leaves the rest of its skill's work where it is, and a tab with none
/// of that work is an error (ticket 0705).
#[test]
fn an_oven_may_serve_one_tab_of_a_skill() {
    let tabbed = FIRES.replace(
        r#"serves: ["bakery"]"#,
        r#"serves: ["bakery"], serves_tab: "loaves""#,
    );
    let errors = built(&tabbed).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].to_string().contains("serves_tab"), "{errors:?}");
    let tabbed = tabbed.replace(r#"(id: "bake","#, r#"(id: "bake", tab: "loaves","#);
    let mut sim = Sim::new(built(&tabbed).unwrap(), 5);
    give(&mut sim, "dough", 50, 50);
    build(&mut sim, "oven_1", 100);
    let at = |id: &str| {
        let def = sim.content.actions.get(action(&sim, id));
        fires::at(&sim.content, &sim.world, def)
    };
    assert_eq!(at("bake"), Some(project(&sim, "oven")));
    assert_eq!(at("toast"), Some(project(&sim, "hearth")));
}

#[test]
fn a_stations_help_is_a_tools_help() {
    let mut sim = sim();
    let bare = sim.plan(action(&sim, "boil"), None).unwrap();
    build(&mut sim, "hearth_2", 1);
    let helped = sim.plan(action(&sim, "boil"), None).unwrap();
    // Five times at its worst.
    assert_eq!(helped.eff.0 - bare.eff.0, 1_000_000);
    assert_eq!(helped.parts.pre_tool(), bare.parts.pre_tool());
}

#[test]
fn a_fire_burns_only_at_its_work_and_goes_out_without_stopping_it() {
    let mut sim = sim();
    give(&mut sim, "coal", 2, 50);
    let cold = steps(&sim, "boil");
    let feed_it = feed(&sim, "hearth", Some("coal"));
    run(&mut sim, &feed_it);
    pass(&mut sim, 600);
    assert_eq!(held(&sim, "coal"), 2, "a fire waits for work");
    begin(&mut sim, "boil");
    assert_eq!(held(&sim, "coal"), 1);
    let hearth = project(&sim, "hearth");
    let (_, heat) = fires::lit(&sim.content, &sim.world, hearth).unwrap();
    assert_eq!(heat, Mult(800), "the most the hearth can use");
    assert_eq!(steps(&sim, "boil"), cold * 10_000 / 10_800);
    // Work elsewhere: what is left of it is left.
    pass(&mut sim, 20);
    let left = |sim: &Sim| sim.world.projects.fires[&hearth].burning.map(|b| b.left);
    begin(&mut sim, "knead");
    let was = left(&sim);
    pass(&mut sim, 300);
    assert_eq!(left(&sim), was);
    begin(&mut sim, "boil");
    let events = pass(&mut sim, 600);
    let out = |e: &&Event| matches!(e, Event::Project(ProjectEvent::Out { .. }));
    assert_eq!(events.iter().filter(out).count(), 1, "said once");
    assert_eq!(held(&sim, "coal"), 0);
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    assert!(fires::lit(&sim.content, &sim.world, hearth).is_none());
    // It lights by itself when there is some again.
    give(&mut sim, "coal", 1, 50);
    pass(&mut sim, 20);
    assert!(fires::lit(&sim.content, &sim.world, hearth).is_some());
}

/// Toast takes a log of its own: the last one is for the work, not for the fire.
#[test]
fn a_fire_never_burns_what_the_work_itself_needs() {
    let mut sim = sim();
    give(&mut sim, "log_birch", 1, 50);
    let logs = feed(&sim, "hearth", Some("log_birch"));
    run(&mut sim, &logs);
    begin(&mut sim, "toast");
    assert_eq!(held(&sim, "log_birch"), 1);
    pass(&mut sim, 60);
    assert_eq!(held(&sim, "bread"), 1, "the last log is work, not heat");
    // With more than it needs, both have theirs.
    give(&mut sim, "log_birch", 2, 50);
    begin(&mut sim, "toast");
    assert_eq!(held(&sim, "log_birch"), 1);
    pass(&mut sim, 60);
    assert_eq!((held(&sim, "bread"), held(&sim, "log_birch")), (2, 0));
}

#[test]
fn work_by_a_fire_teaches_fires_and_lasts_by_quality_and_skill() {
    let mut sim = sim();
    let stoking = sim.content.skills.find("stoking").unwrap().0;
    let at = |sim: &Sim| sim.world.skill(stoking);
    let cold = at(&sim);
    begin(&mut sim, "bake");
    pass(&mut sim, 120);
    assert_eq!(at(&sim), cold);
    give(&mut sim, "log_birch", 1, 10);
    give(&mut sim, "coal", 9, 50);
    let logs = feed(&sim, "hearth", Some("log_birch"));
    run(&mut sim, &logs);
    pass(&mut sim, 60);
    assert!(at(&sim) > cold);
    let lasts = |sim: &Sim, id: &str, ql: u32| {
        let ql = Ql(ql * Ql::SCALE);
        fires::lasts(&sim.content, &sim.world, item(sim, id), ql)
    };
    sim.world.skills[usize::from(stoking.0)] = rules::Pts(0);
    assert_eq!(lasts(&sim, "coal", 50), Some(3_600));
    assert_eq!(lasts(&sim, "coal", 0), Some(1_800));
    assert_eq!(lasts(&sim, "log_birch", 50), Some(7_200));
    sim.world.skills[usize::from(stoking.0)] = rules::Pts::points(100);
    assert_eq!(lasts(&sim, "coal", 50), Some(7_200));
    assert_eq!(lasts(&sim, "dough", 50), None);
}

#[test]
fn a_fire_is_refused_where_nothing_burns() {
    let mut sim = sim();
    let no = Err(Refusal::Rule(fires::REFUSED_NO_FIRE));
    assert_eq!(sim.check(&feed(&sim, "hearth", Some("dough"))), no);
    assert_eq!(sim.check(&feed(&sim, "oven", Some("coal"))), no);
    // The first command counts the tools that are alike.
    run(&mut sim, &Command::Advance { steps: 1 });
    let hash = sim.hash();
    let none = feed(&sim, "hearth", None);
    run(&mut sim, &none);
    assert_eq!(sim.hash(), hash, "no fire asked for is no fire");
}

/// Bread at an oven with a fire, little coal, and a hearth half built.
fn busy(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    give(&mut sim, "dough", 900, 50);
    give(&mut sim, "coal", 7, 30);
    give(&mut sim, "coal", 3, 80);
    build(&mut sim, "oven_1", 60);
    let coal = feed(&sim, "oven", Some("coal"));
    run(&mut sim, &coal);
    begin(&mut sim, "bake");
    sim
}

#[test]
fn a_save_keeps_the_fire() {
    let mut sim = busy(3);
    pass(&mut sim, 47);
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (mut back, _, notes) = save::from_text(content(), &text).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world, sim.world);
    assert_eq!(pass(&mut back, 1_900), pass(&mut sim, 1_900));
    assert_eq!(back.hash(), sim.hash());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Any split of the time burns the same fuel, and so does time away.
    #[test]
    fn a_fire_burns_alike_however_the_time_is_cut(
        seed in 0u64..999,
        cuts in prop::collection::vec(1u32..20_000, 1..12),
    ) {
        let mut whole = busy(seed);
        let (mut parts, mut away) = (whole.clone(), whole.clone());
        let steps: u32 = cuts.iter().sum::<u32>() / 60 * 60;
        whole.apply_to(&Command::Advance { steps }, &mut Discard).unwrap();
        let mut left = steps;
        for cut in cuts {
            let n = cut.min(left);
            parts.apply_to(&Command::Advance { steps: n }, &mut Discard).unwrap();
            left -= n;
        }
        prop_assert_eq!(whole.hash(), parts.hash());
        let seconds = u64::from(steps / 60);
        away.apply_to(&Command::Away { seconds }, &mut Discard).unwrap();
        while away.world.away.is_some() {
            away.apply_to(&Command::CatchUp { steps: 777 }, &mut Discard).unwrap();
        }
        prop_assert_eq!(&whole.world, &away.world);
    }
}

#[test]
fn work_is_done_at_the_station_that_brings_the_most() {
    let mut sim = sim();
    let (hearth, oven) = (project(&sim, "hearth"), project(&sim, "oven"));
    let at = |sim: &Sim| {
        let def = sim.content.actions.get(action(sim, "bake"));
        fires::at(&sim.content, &sim.world, def).unwrap()
    };
    let an_hour = |sim: &Sim| {
        let plan = sim.plan(action(sim, "bake"), None).unwrap();
        plan.made_per_hour_milli
    };
    build(&mut sim, "hearth_2", 100);
    give(&mut sim, "coal", 1, 50);
    let feed_it = feed(&sim, "hearth", Some("coal"));
    run(&mut sim, &feed_it);
    begin(&mut sim, "bake");
    let before = an_hour(&sim);
    // A poor oven is no better than the best hearth with a hot fire.
    build(&mut sim, "oven_1", 1);
    assert_eq!(at(&sim), hearth);
    assert_eq!(an_hour(&sim), before);
    // With the fire out it is: the work moves, and the fire is told of.
    let events = pass(&mut sim, 600);
    assert_eq!(at(&sim), oven);
    let out = |e: &&Event| matches!(e, Event::Project(ProjectEvent::Out { station, .. }) if *station == hearth);
    assert_eq!(events.iter().filter(out).count(), 1);
    // And back with more of that fuel.
    give(&mut sim, "coal", 1, 50);
    assert_eq!(at(&sim), hearth);
    pass(&mut sim, 20);
    assert!(fires::lit(&sim.content, &sim.world, hearth).is_some());
    // A better oven takes over from any.
    build(&mut sim, "oven_1", 100);
    let better = an_hour(&sim);
    assert!(better > before, "{better} {before}");
    assert_eq!(at(&sim), oven);
}
