//! Patients pay coins (ticket 0697): how much, by the quality and the prices, that
//! nothing is lost of small sums, live as away, and what the report says.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{ROADS, TINY};
use rules::content::{Content, ContentFile};
use rules::state::Until;
use rules::units::{Chance, Coins, Pts, Ql, Worth};
use rules::work::pay;
use rules::{ActionId, Command, Event, Sim, VecSink, bank_cmd, save};
use shuyi_core::made::{ContentHash, Made};

/// A patient who pays, one who pays little, and one who gives a plank.
const PATIENTS: &str = r#"(
    items: [(id: "rag", stack: true, weight: "1g", value: "0.01c", icon: "r"),
        (id: "pack", weight: "1kg", value: "0.09c", icon: "p", equip: (slot: "back", counts: Points,
            mods: [(target: Double(Group("gathering")), op: Pct("0.5%"))]))],
    actions: [
        (id: "see_cut", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "0",
         base_gain: "0.03", inputs: [Item(item: "rag", count: 1)], pays: ("40.00c", "80.00c")),
        (id: "see_scratch", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "0",
         base_gain: "0.03", inputs: [Item(item: "rag", count: 1)], pays: ("0.30c", "0.30c")),
        (id: "see_knee", skill: "carpentry", kind: Make, tab: "saw", time: "4s", difficulty: "0",
         base_gain: "0.03", inputs: [Item(item: "rag", count: 1)],
         outputs: [(item: "plank_oak", count: (1, 2))]),
    ],
    text: { "item.rag": "Rag", "item.rag.about": "A rag.", "item.pack": "Pack",
            "item.pack.about": "A pack.", "action.see_cut": "See a cut",
            "action.see_scratch": "See a scratch", "action.see_knee": "See a knee" },
)"#;

fn built(patients: &str) -> Result<Arc<Content>, String> {
    let files = [
        ("tiny.ron", TINY),
        ("roads.ron", ROADS),
        ("patients.ron", patients),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Content::build(&files)
        .map(Arc::new)
        .map_err(|e| format!("{e:?}"))
}

fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// A carpenter of `level` with rags of quality `ql`.
fn sim(seed: u64, level: u32, ql: u32) -> Sim {
    let content = built(PATIENTS).unwrap_or_else(|e| panic!("{e}"));
    let mut sim = Sim::new(content.clone(), seed);
    let (skill, _) = there(content.skills.find("carpentry"));
    sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    let (rag, _) = there(content.items.find("rag"));
    sim.world.grant(&content, rag, 100_000, Ql(ql * Ql::SCALE));
    sim.world.coins = Coins(0);
    sim
}

fn action(sim: &Sim, id: &str) -> ActionId {
    there(sim.content.actions.names.get(id))
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    let done = sim.apply_to(command, &mut sink);
    done.unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
    sink.events
}

fn start(sim: &mut Sim, id: &str) {
    let action = action(sim, id);
    let command = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    run(sim, &command);
}

/// The range a success of `id` pays now, by the card.
fn says(sim: &Sim, id: &str) -> (u64, u64) {
    let def = sim.content.actions.get(action(sim, id));
    let plan = sim.plan(action(sim, id), None);
    let plan = plan.unwrap_or_else(|e| panic!("{e:?}"));
    let (least, most) = there(pay::range(&sim.content, &sim.world, def, &plan));
    (least.0, most.0)
}

/// What an hour of `id` pays, by the card.
fn hour(sim: &Sim, id: &str) -> u64 {
    let def = sim.content.actions.get(action(sim, id));
    let plan = sim.plan(action(sim, id), None);
    let plan = plan.unwrap_or_else(|e| panic!("{e:?}"));
    there(pay::per_hour(&sim.content, &sim.world, def, &plan)).0
}

/// The road to the market built whole: better prices.
fn market(sim: &mut Sim) {
    let (road, _) = there(sim.content.roads.find("market"));
    sim.world.roads.laid.entry(road).or_default().stretches = 3;
}

#[test]
fn a_patient_pays_within_what_the_card_says() {
    let mut sim = sim(3, 40, 40);
    let (least, most) = says(&sim, "see_cut");
    assert!(0 < least && least < most, "{least} {most}");
    start(&mut sim, "see_cut");
    let mut paid = Vec::new();
    for _ in 0..3_000 {
        for event in run(&mut sim, &Command::Advance { steps: 60 }) {
            if let Event::Paid { action: by, coins } = event {
                assert_eq!(by, action(&sim, "see_cut"));
                paid.push(coins.0);
            }
        }
    }
    assert!(paid.len() > 100, "{}", paid.len());
    // The skill moves while it works: the range is no wider than the last.
    let (_, most) = says(&sim, "see_cut");
    assert!(paid.iter().all(|&n| least <= n && n <= most), "{paid:?}");
    assert!(paid.iter().any(|&n| n < least + (most - least) / 4));
    assert!(paid.iter().any(|&n| n > most - (most - least) / 4));
    assert_eq!(sim.world.coins.0, paid.iter().sum::<u64>());
}

#[test]
fn an_hour_pays_what_the_card_says() {
    for id in ["see_cut", "see_scratch"] {
        let mut sim = sim(5, 100, 60);
        market(&mut sim);
        let by = action(&sim, id);
        sim.world.familiarity.insert(by, 1_000_000);
        let hour = hour(&sim, id);
        start(&mut sim, id);
        run(
            &mut sim,
            &Command::Advance {
                steps: 40 * 216_000,
            },
        );
        let paid = sim.world.coins.0 / 40;
        assert!(
            paid.abs_diff(hour) * 100 <= hour * 2,
            "{id}: {paid}, {hour}"
        );
    }
}

#[test]
fn better_cures_and_better_prices_raise_the_pay() {
    let low = says(&sim(1, 60, 5), "see_cut");
    let high = says(&sim(1, 60, 95), "see_cut");
    assert!(high.1 > low.1, "{low:?} {high:?}");
    let mut road = sim(1, 60, 95);
    market(&mut road);
    let road = says(&road, "see_cut");
    assert!(road.1 > high.1, "{high:?} {road:?}");
}

/// A pack that finds a second one half the time: the patient pays twice then.
/// Thanks in a thing: the skill holds its quality down, unless the work says it goes by
/// what is used alone (ticket 0772).
#[test]
fn thanks_are_as_good_as_the_cure() {
    let usual = r#"count: 1)],
         outputs: [(item: "plank_oak""#;
    let marked = usual.replace("outputs", "ql_by: Inputs, outputs");
    let by_cure = PATIENTS.replace(usual, &marked);
    assert_ne!(by_cure, PATIENTS);
    let target = |patients: &str, ql: u32| {
        let mut sim = sim(1, 1, ql);
        sim.content = built(patients).unwrap_or_else(|e| panic!("{e}"));
        let plan = sim.plan(action(&sim, "see_knee"), None);
        plan.unwrap_or_else(|e| panic!("{e:?}")).target
    };
    assert!(target(PATIENTS, 80) < Ql(10 * Ql::SCALE));
    assert_eq!(target(&by_cure, 80), Ql(80 * Ql::SCALE));
    assert_eq!(target(&by_cure, 3), Ql(3 * Ql::SCALE));
    // Without anything it is as good as, it is an error.
    let none = by_cure.replace(
        r#"inputs: [Item(item: "rag", count: 1)],
         ql_by"#,
        "ql_by",
    );
    let errors = built(&none).err().unwrap_or_else(|| panic!("it builds"));
    assert!(errors.contains("quality of its inputs"), "{errors}");
}

#[test]
fn a_second_one_pays_twice() {
    let mut sim = sim(5, 100, 50);
    let by = action(&sim, "see_cut");
    sim.world.familiarity.insert(by, 1_000_000);
    let once = hour(&sim, "see_cut");
    let content = Arc::clone(&sim.content);
    let (pack, _) = there(content.items.find("pack"));
    sim.world.grant(&content, pack, 1, Ql(100 * Ql::SCALE));
    let plan = sim.plan(by, None).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(plan.double.0 > Chance::ONE.0 / 10, "{:?}", plan.double);
    let more = hour(&sim, "see_cut");
    let want = once + once * u64::from(plan.double.0) / u64::from(Chance::ONE.0);
    assert!(more.abs_diff(want) <= 2, "{more}, {want}");
    start(&mut sim, "see_cut");
    // The pack wears: it is kept as good as new.
    let new = sim.world.bank.instances.clone();
    for _ in 0..200 {
        run(&mut sim, &Command::Advance { steps: 10_800 });
        sim.world.bank.instances.clone_from(&new);
    }
    let paid = sim.world.coins.0 / 10;
    assert!(paid.abs_diff(more) * 100 <= more * 3, "{paid}, {more}");
}

#[test]
fn only_a_make_that_gives_nothing_else_pays() {
    for (from, to, words) in [
        (
            "kind: Make, tab: \"saw\", time: \"4s\", difficulty: \"0\",\n         base_gain: \"0.03\", inputs: [Item(item: \"rag\", count: 1)], pays: (\"40.00c\"",
            "kind: Gather, tab: \"saw\", time: \"4s\", difficulty: \"0\",\n         base_gain: \"0.03\", inputs: [Item(item: \"rag\", count: 1)], pays: (\"40.00c\"",
            "must be a `Make`",
        ),
        (
            "pays: (\"0.30c\", \"0.30c\")",
            "outputs: [(item: \"plank_oak\")], pays: (\"0.30c\", \"0.30c\")",
            "gives nothing else",
        ),
        (
            "(\"40.00c\", \"80.00c\")",
            "(\"80.00c\", \"40.00c\")",
            "pays",
        ),
    ] {
        let text = PATIENTS.replacen(from, to, 1);
        assert_ne!(text, PATIENTS);
        let errors = built(&text).err().unwrap_or_else(|| panic!("{to} builds"));
        assert!(errors.contains(words), "{errors}");
    }
}

#[test]
fn the_report_tells_what_patients_paid_from_the_rest() {
    let mut sim = sim(9, 60, 50);
    start(&mut sim, "see_cut");
    run(&mut sim, &Command::Away { seconds: 3_600 });
    let mut reports = Vec::new();
    while sim.world.away.is_some() {
        // A game closed in the middle keeps it.
        let made = Made::new("tests", ContentHash(sim.content.fingerprint));
        let text = save::to_text(&sim, &made, &save::SaveMeta::default());
        let back = save::from_text(sim.content.clone(), &text);
        let (back, _, _) = back.unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(back.world, sim.world);
        sim = back;
        for event in run(&mut sim, &Command::CatchUp { steps: 50_000 }) {
            if let Event::AwayOver(report) = event {
                reports.push(report);
            }
        }
    }
    let [report] = &reports[..] else {
        panic!("{reports:?}");
    };
    let paid = sim.world.coins.0;
    assert!(paid > 0);
    assert_eq!(report.earned(), (paid, 0));
    assert_eq!(
        report.paid,
        BTreeMap::from([(action(&sim, "see_cut"), paid)])
    );
    let mut both = (**report).clone();
    both.coins -= 7;
    both.join((**report).clone());
    assert_eq!(both.earned(), (paid * 2, -7));
}

/// The market's road counts for what is no more as it does for a sale.
#[test]
fn what_is_no_more_pays_with_the_bonus_to_prices() {
    let mut sim = sim(1, 60, 50);
    market(&mut sim);
    let (rag, def) = there(sim.content.items.find("rag"));
    let dear = PATIENTS.replacen("value: \"0.01c\"", "value: \"0.90c\"", 1);
    let content = built(&dear).unwrap_or_else(|e| panic!("{e}"));
    let sells = bank_cmd::sale_value(&content, rag, Ql(50 * Ql::SCALE), 100_000);
    assert_eq!(def.id, "rag");
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let gone = PATIENTS
        .replace("item: \"rag\"", "item: \"log_oak\"")
        .replacen(
            "items: [(id: \"rag\", stack: true, weight: \"1g\", value: \"0.01c\", icon: \"r\"),",
            "gone: [(item: \"rag\", value: \"0.90c\")], items: [",
            1,
        )
        .replacen(
            "\"item.rag\": \"Rag\", \"item.rag.about\": \"A rag.\"",
            "\"gone.rag\": \"Rag\"",
            1,
        );
    let content = built(&gone).unwrap_or_else(|e| panic!("{e}"));
    let (back, _, notes) = save::from_text(content, &text).unwrap_or_else(|e| panic!("{e:?}"));
    let [(_, 100_000, paid)] = notes.gone[..] else {
        panic!("{:?}", notes.gone);
    };
    let better = rules::mods::prices(&sim.content, &sim.world);
    let want = Worth(rules::units::apply_mults(sells.0, &[better]))
        .copper()
        .0;
    assert!(want > sells.copper().0);
    assert_eq!((paid.0, back.world.coins.0), (want, want));
    // Once: the next save has the coins and nothing more to pay for.
    let text = save::to_text(&back, &made, &save::SaveMeta::default());
    let again = save::from_text(back.content.clone(), &text);
    let (again, _, notes) = again.unwrap_or_else(|e| panic!("{e:?}"));
    assert!(notes.gone.is_empty(), "{:?}", notes.gone);
    assert_eq!(again.world, back.world);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn patients_pay_the_same_live_away_and_split(
        seed in any::<u64>(), id in prop::sample::select(vec!["see_cut", "see_scratch", "see_knee"]),
        cuts in prop::collection::vec(1u32..40_000, 1..6),
    ) {
        let whole = cuts.iter().sum::<u32>() / 60 * 60;
        let mut one = sim(seed, 30, 40);
        start(&mut one, id);
        let (mut cut, mut away) = (one.clone(), one.clone());
        run(&mut one, &Command::Advance { steps: whole });
        let mut left = whole;
        for steps in cuts {
            let steps = steps.min(left);
            run(&mut cut, &Command::Advance { steps });
            left -= steps;
        }
        prop_assert_eq!(&one.world, &cut.world);
        run(&mut away, &Command::Away { seconds: u64::from(whole / 60) });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 7_777 });
        }
        prop_assert_eq!(&one.world, &away.world);
        prop_assert_eq!(one.hash(), cut.hash());
    }
}
