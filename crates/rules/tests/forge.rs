//! Work at a station that needs a fire (ticket 0730): what it burns, what it
//! leaves alone, and that it stops for want of fuel, live, away and forecast.

use std::sync::Arc;

use rules::allow::{Allow, Off, Taker};
use rules::content::{Content, ContentFile};
use rules::projects::ProjectCmd;
use rules::settings::SettingCmd;
use rules::state::{Activity, Until};
use rules::units::{Mult, Ql};
use rules::{
    ActionId, Command, Event, ItemId, ProjectId, Refusal, Sim, StopReason, TagId, VecSink,
};
use rules::{fires, save, work};
use shuyi_core::made::{ContentHash, Made};

const FORGE: &str = r#"(
    items: [
        (id: "ore", stack: true, weight: "1kg", value: "0.01c", icon: "o"),
        (id: "nail", stack: true, weight: "1kg", value: "0.02c", icon: "n"),
        (id: "elm", stack: true, tags: ["log", "fuel"], weight: "1kg", value: "0.01c", icon: "e"),
        (id: "yew", stack: true, tags: ["log", "fuel"], weight: "1kg", value: "0.09c", icon: "y"),
        (id: "coal", stack: true, tags: ["fuel"], weight: "1kg", value: "0.02c", icon: "c",
         fuel: (heat: "10%", burns: "1m")),
    ],
    skills: [
        (id: "stoking", kind: Main, page: "woodland", icon: "s"),
        (id: "smith", kind: Main, page: "woodland", icon: "b"),
    ],
    projects: [(id: "forge", station: (of: "forge", heat: "8%", needs_fire: true))],
    actions: [
        (id: "nails", skill: "smith", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "forge", never_fails: true,
         inputs: [Item(item: "ore", count: 1)], outputs: [(item: "nail")]),
        (id: "hafted", skill: "smith", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "forge", never_fails: true,
         inputs: [Item(item: "ore", count: 1), Tag(tag: "log", count: 1)], outputs: [(item: "nail")]),
        (id: "smelt", skill: "smith", kind: Make, time: "10s", difficulty: "0", base_gain: "0.05",
         station: "forge", never_fails: true,
         inputs: [Item(item: "ore", count: 1), Tag(tag: "fuel", count: 1)], outputs: [(item: "nail")]),
    ],
    text: {
        "item.ore": "Ore", "item.ore.about": "Ore.", "item.nail": "Nail", "item.nail.about": "Nail.",
        "item.elm": "Elm log", "item.elm.about": "Log.", "item.yew": "Yew log", "item.yew.about": "Log.",
        "item.coal": "Coal", "item.coal.about": "Coal.",
        "skill.stoking": "Stoking", "skill.smith": "Smith", "project.forge": "Forge",
        "action.nails": "Nails", "action.hafted": "Hafted", "action.smelt": "Smelt",
    },
)"#;

const TUNING: &str = r#"(tuning: [
    Fires((tag: "fuel", basic: "log", heat: "4%", burns: "2m", skill: "stoking", share: "10%")),
])"#;

/// A forge, a thousand ore, and `held` at quality 50.
fn sim(held: &[(&str, u32)]) -> Sim {
    use rules::content::fixtures::{PARTS, TINY};
    let tiny = TINY.replace(
        "Start((tools",
        r#"Start((stations: ["forge"], bank_slots: 60, tools"#,
    );
    let files = [
        ("tiny.ron", tiny.as_str()),
        ("parts.ron", PARTS),
        ("forge.ron", FORGE),
        ("tuning.ron", TUNING),
    ];
    let content = Content::build(&files.map(|(path, text)| ContentFile { path, text }));
    let mut sim = Sim::new(Arc::new(content.unwrap_or_else(|e| panic!("{e:#?}"))), 5);
    for &(id, n) in [("ore", 1_000)].iter().chain(held) {
        let (content, item) = (Arc::clone(&sim.content), item(&sim, id));
        sim.world.grant(&content, item, n, Ql(50 * Ql::SCALE));
    }
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    sim.content
        .items
        .find(id)
        .map_or_else(|| panic!("no such id"), |(id, _)| id)
}

fn log(sim: &Sim) -> TagId {
    fires::basic(&sim.content).unwrap_or_else(|| panic!("no logs"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    sim.content
        .actions
        .find(id)
        .map_or_else(|| panic!("no such id"), |(id, _)| id)
}

fn forge(sim: &Sim) -> ProjectId {
    sim.content
        .projects
        .find("forge")
        .map_or_else(|| panic!("no such id"), |(id, _)| id)
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Result<Vec<Event>, Refusal> {
    let mut sink = VecSink::new(0);
    sim.apply_to(command, &mut sink)?;
    Ok(sink.events)
}

fn begin(sim: &mut Sim, id: &str) -> Result<Vec<Event>, Refusal> {
    let start = Command::Start {
        action: action(sim, id),
        target: None,
        until: Until::Forever,
    };
    run(sim, &start)
}

fn pass(sim: &mut Sim, seconds: u32) -> Vec<Event> {
    let steps = seconds * 60;
    run(sim, &Command::Advance { steps }).unwrap_or_else(|why| panic!("{why:?}"))
}

fn feed(sim: &mut Sim, fuel: Option<&str>) {
    let fuel = fuel.map(|f| item(sim, f));
    let station = forge(sim);
    run(sim, &Command::Project(ProjectCmd::Feed { station, fuel }))
        .unwrap_or_else(|why| panic!("{why:?}"));
}

fn burning(sim: &Sim) -> Option<ItemId> {
    sim.world
        .projects
        .fires
        .get(&forge(sim))?
        .burning
        .map(|b| b.item)
}

fn stopped(events: &[Event]) -> Option<&StopReason> {
    events.iter().find_map(|e| match e {
        Event::Stopped { why } => Some(why),
        _ => None,
    })
}

#[test]
fn work_at_the_forge_starts_only_with_fuel() {
    let mut bare = sim(&[]);
    assert_eq!(
        begin(&mut bare, "nails"),
        Err(Refusal::NoFuel(log(&bare), None))
    );
    // Coal is a better fuel, which is never taken unasked.
    let mut coal = sim(&[("coal", 5)]);
    assert_eq!(
        begin(&mut coal, "nails"),
        Err(Refusal::NoFuel(log(&coal), None))
    );
    feed(&mut coal, Some("coal"));
    begin(&mut coal, "nails").unwrap();
    assert_eq!(
        (burning(&coal), held(&coal, "coal")),
        (Some(item(&coal, "coal")), 4)
    );
}

#[test]
fn any_log_burns_and_the_plainest_goes_first() {
    let mut sim = sim(&[("yew", 5), ("elm", 1), ("coal", 5)]);
    // The time beside the button has the fire it will have.
    let before = sim.plan(action(&sim, "nails"), None).unwrap().steps;
    begin(&mut sim, "nails").unwrap();
    let after = sim.plan(action(&sim, "nails"), None).unwrap().steps;
    assert_eq!(before, after);
    assert_eq!(
        fires::lit(&sim.content, &sim.world, forge(&sim)).unwrap().1,
        Mult(400)
    );
    assert_eq!((held(&sim, "elm"), held(&sim, "yew")), (0, 5));
    pass(&mut sim, 200);
    assert_eq!((held(&sim, "yew"), held(&sim, "coal")), (4, 5));
}

#[test]
fn the_fuel_picked_runs_out_and_logs_go_on_and_then_nothing() {
    let mut sim = sim(&[("coal", 1), ("elm", 1)]);
    feed(&mut sim, Some("coal"));
    begin(&mut sim, "nails").unwrap();
    assert_eq!(burning(&sim), Some(item(&sim, "coal")));
    let says = work::ends::ends_now(&sim).unwrap();
    assert_eq!(says.why, StopReason::OutOfFuel(log(&sim), None));
    let events = pass(&mut sim, 90);
    let out = |e: &&Event| matches!(e, Event::Project(rules::projects::ProjectEvent::Out { .. }));
    assert_eq!(events.iter().filter(out).count(), 1, "said once");
    assert_eq!(burning(&sim), Some(item(&sim, "elm")));
    let events = pass(&mut sim, 200);
    assert_eq!(
        stopped(&events),
        Some(&StopReason::OutOfFuel(log(&sim), None))
    );
    assert_eq!(sim.world.activity, Activity::Idle);
    // As long as it was said to go on.
    let made = held(&sim, "nail");
    assert!(made.abs_diff(says.made) <= 1, "{made} of {}", says.made);
}

#[test]
fn a_long_forecast_is_what_happens() {
    let mut sim = sim(&[("elm", 7), ("yew", 3)]);
    begin(&mut sim, "nails").unwrap();
    let says = work::ends::ends_now(&sim).unwrap();
    assert_eq!(says.why, StopReason::OutOfFuel(log(&sim), None));
    pass(&mut sim, 3_600);
    let made = held(&sim, "nail");
    assert!(made.abs_diff(says.made) <= 2, "{made} of {}", says.made);
}

#[test]
fn a_fire_takes_nothing_the_recipe_needs() {
    // One log is the handle's: none is left for the fire.
    let mut one = sim(&[("elm", 1)]);
    assert_eq!(
        begin(&mut one, "hafted"),
        Err(Refusal::NoFuel(log(&one), None))
    );
    // Of two kinds the recipe takes one, and the fire the other.
    let mut two = sim(&[("elm", 1), ("yew", 1)]);
    begin(&mut two, "hafted").unwrap();
    assert!(burning(&two).is_some());
    pass(&mut two, 15);
    assert_eq!(held(&two, "nail"), 1);
}

fn switch(sim: &mut Sim, name: &str, what: Allow) {
    let tag = sim.content.tags.get(name);
    let tag = tag.unwrap_or_else(|| panic!("no such tag"));
    let by = if name == "log" { "hafted" } else { "smelt" };
    let taker = Taker::Action(action(sim, by));
    let allow = SettingCmd::Allow { taker, tag, what };
    run(sim, &Command::Setting(allow)).unwrap_or_else(|why| panic!("{why:?}"));
}

fn reload(sim: &Sim) -> Sim {
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(sim, &made, &save::SaveMeta::default());
    let (back, _, notes) =
        save::from_text(Arc::clone(&sim.content), &text).unwrap_or_else(|why| panic!("{why:?}"));
    assert_eq!(notes, save::LoadNotes::default());
    back
}

#[test]
fn smelting_burns_only_its_own_fuel_with_nothing_picked() {
    let mut sim = sim(&[("elm", 10), ("coal", 5)]);
    let both = |sim: &Sim| held(sim, "elm") + held(sim, "coal");
    begin(&mut sim, "smelt").unwrap();
    assert_eq!(burning(&sim), None);
    pass(&mut sim, 45);
    assert_eq!(both(&sim) + held(&sim, "nail"), 15);
    // A log other work has lit waits for more of it, and doesn't help.
    let plain = sim.plan(action(&sim, "smelt"), None).unwrap().steps;
    begin(&mut sim, "nails").unwrap();
    let left = |sim: &Sim| sim.world.projects.fires[&forge(sim)].burning;
    let (alight, fuel) = (left(&sim), both(&sim));
    begin(&mut sim, "smelt").unwrap();
    let smelted = held(&sim, "nail");
    assert_eq!(sim.plan(action(&sim, "smelt"), None).unwrap().steps, plain);
    pass(&mut sim, 30);
    assert_eq!(left(&sim), alight);
    assert_eq!(both(&sim) + held(&sim, "nail") - smelted, fuel);
}

#[test]
fn the_fuel_picked_burns_while_smelting_and_makes_it_faster() {
    let mut sim = sim(&[("elm", 30), ("coal", 2)]);
    let elm = item(&sim, "elm");
    switch(&mut sim, "fuel", Allow::Only(elm));
    let plain = sim.plan(action(&sim, "smelt"), None).unwrap().steps;
    feed(&mut sim, Some("coal"));
    begin(&mut sim, "smelt").unwrap();
    assert_eq!(burning(&sim), Some(item(&sim, "coal")));
    let quick = sim.plan(action(&sim, "smelt"), None).unwrap().steps;
    assert!(quick < plain, "{quick} of {plain}");
    // With no more of it, it goes on without: no log is lit for it.
    let events = pass(&mut sim, 200);
    let out = |e: &&Event| matches!(e, Event::Project(rules::projects::ProjectEvent::Out { .. }));
    assert_eq!(events.iter().filter(out).count(), 1, "said once");
    assert_eq!((burning(&sim), held(&sim, "coal")), (None, 0));
    assert_eq!(held(&sim, "elm") + held(&sim, "nail"), 30);
    assert_eq!(sim.plan(action(&sim, "smelt"), None).unwrap().steps, plain);
}

#[test]
fn a_log_switched_off_for_every_recipe_stays() {
    // As a log or as fuel: off in one of the two is off.
    for tag in ["log", "fuel"] {
        let mut sim = sim(&[("yew", 5)]);
        let yew = item(&sim, "yew");
        if tag == "log" {
            switch(&mut sim, tag, Allow::Everywhere(true));
        }
        switch(&mut sim, tag, Allow::Item(yew, false));
        let of = sim.content.tags.get(tag).unwrap();
        let off = Some(Off::Held(yew));
        assert_eq!(begin(&mut sim, "nails"), Err(Refusal::NoFuel(of, off)));
        let elm = item(&sim, "elm");
        switch(&mut sim, tag, Allow::Item(elm, false));
        let off = Some(Off::All);
        assert_eq!(begin(&mut sim, "nails"), Err(Refusal::NoFuel(of, off)));
        // Picked for the forge itself, it burns.
        feed(&mut sim, Some("yew"));
        begin(&mut sim, "nails").unwrap();
        assert_eq!(held(&sim, "yew"), 4);
    }
}

#[test]
fn a_stop_for_what_is_switched_off_is_saved_with_why() {
    let mut sim = sim(&[("elm", 1), ("yew", 5)]);
    let yew = item(&sim, "yew");
    switch(&mut sim, "fuel", Allow::Item(yew, false));
    begin(&mut sim, "nails").unwrap();
    let events = pass(&mut sim, 200);
    let fuel = sim.content.tags.get("fuel").unwrap();
    let why = StopReason::OutOfFuel(fuel, Some(Off::Held(yew)));
    assert_eq!(stopped(&events), Some(&why));
    assert_eq!(reload(&sim).world, sim.world);
}
