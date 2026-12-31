//! The farm (ticket 0350): what grows and waits, the jobs of a round, seed
//! kept back, soil, the garden's age, and time that is the same however it is
//! split, live or away.

use std::sync::Arc;

use proptest::prelude::*;
use std::collections::BTreeSet;

use rules::content::fixtures::{self, FARM, TINY};
use rules::content::{Content, ContentFile};
use rules::event::StopReason;
use rules::farm::{self, Do, FarmCmd, FarmEvent, Growing, Plot, Seed};
use rules::state::{Activity, Lot, Rarity, Stack, StackKey, Until};
use rules::units::{Chance, Ql};
use rules::{
    ActionId, Command, CropId, Event, ItemId, Pts, Refusal, Sim, Steps, VecSink, save, work,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u32 = 3_600 * 60;

fn sim() -> Sim {
    Sim::new(fixtures::with_farm(), 21)
}

/// A farmer who never misses, with good tools, skilled enough for all.
fn skilled() -> Sim {
    let mut sim = bare(sim());
    set_skill(&mut sim, "farming", 80);
    for tool in ["rake", "scythe"] {
        give(&mut sim, tool, 1, 90);
    }
    sim
}

/// What was looked up by `id`.
fn known<T>(found: Option<T>, id: &str) -> T {
    found.unwrap_or_else(|| panic!("no {id}"))
}

fn set_skill(sim: &mut Sim, id: &str, to: u32) {
    let (skill, _) = known(sim.content.skills.find(id), id);
    sim.world.skills[usize::from(skill.0)] = Pts::points(to);
}

fn item(sim: &Sim, id: &str) -> ItemId {
    known(sim.content.items.find(id), id).0
}

fn crop(sim: &Sim, id: &str) -> CropId {
    known(sim.content.crops.find(id), id).0
}

fn action(sim: &Sim, id: &str) -> ActionId {
    known(sim.content.actions.find(id), id).0
}

fn give(sim: &mut Sim, id: &str, count: u32, ql: u32) {
    let content = Arc::clone(&sim.content);
    let item = item(sim, id);
    sim.world.grant(&content, item, count, Ql(ql * Ql::SCALE));
}

fn held(sim: &Sim, id: &str) -> u64 {
    let stacks = sim.world.bank.stacks_of(item(sim, id));
    stacks.map(|(_, s)| s.count).sum()
}

fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    let mut sink = VecSink::new(0);
    if let Err(why) = sim.apply_to(command, &mut sink) {
        panic!("{command:?} refused: {why:?}");
    }
    sink.events
}

fn plan_all(sim: &mut Sim, id: &str) {
    let crop = crop(sim, id);
    run(sim, &Command::Farm(FarmCmd::PlanAll { crop }));
}

fn plan(sim: &mut Sim, plot: u8, id: Option<&str>) -> Result<Vec<Event>, Refusal> {
    let crop = id.map(|id| crop(sim, id));
    sim.apply(&Command::Farm(FarmCmd::Plan { plot, crop }))
}

fn start(sim: &Sim, id: &str, until: Until) -> Command {
    Command::Start {
        action: action(sim, id),
        target: None,
        until,
    }
}

/// Does everything due, and says what happened.
fn round(sim: &mut Sim) -> Vec<Event> {
    let action = known(farm::round(sim), "job due");
    let until = Until::Due;
    let mut events = run(
        sim,
        &Command::Start {
            action,
            target: None,
            until,
        },
    );
    for _ in 0..400 {
        if !work::is_errand(&sim.world, &sim.world.activity) {
            return events;
        }
        events.extend(run(sim, &Command::Advance { steps: 600 }));
    }
    panic!("the round never ends");
}

fn pass(sim: &mut Sim, steps: u32) -> Vec<Event> {
    run(sim, &Command::Advance { steps })
}

fn plots(sim: &Sim) -> Vec<Plot> {
    farm::plots(&sim.content, &sim.world).into_owned()
}

/// What the harvests of `events` gave: how much, and how good.
fn harvests(events: &[Event]) -> Vec<(u8, u64, Ql)> {
    let all = events.iter().filter_map(|e| match e {
        Event::Farm(FarmEvent::Harvest {
            plot, count, ql, ..
        }) => Some((*plot, *count, *ql)),
        _ => None,
    });
    all.collect()
}

#[test]
fn a_new_farm_is_only_written_down_once_it_is_worked() {
    let mut sim = sim();
    let plots = plots(&sim);
    assert_eq!(plots.iter().filter(|p| !p.garden).count(), 3);
    assert_eq!(plots.iter().filter(|p| p.garden).count(), 1);
    assert!(plots.iter().all(|p| p.soil == Ql(100_000)));
    assert_eq!(sim.world.farm.plots, []);
    pass(&mut sim, HOUR);
    assert_eq!(sim.world.farm.plots, [], "only the date moves");
    assert_eq!(sim.world.farm.year.date, sim.world.now);
    // With nothing due a round is refused; work on the soil isn't.
    let round = start(&sim, "work_fields", Until::Due);
    assert_eq!(
        sim.check(&round),
        Err(Refusal::Rule(work::REFUSED_NOTHING_DUE))
    );
    let on = start(&sim, "work_fields", Until::Forever);
    run(&mut sim, &on);
    pass(&mut sim, 3_600);
    assert_eq!(sim.world.farm.plots.len(), 4);
}

#[test]
fn a_crop_is_ripe_at_its_step_and_then_waits() {
    let mut sim = skilled();
    give(&mut sim, "oats", 12, 30);
    plan_all(&mut sim, "oats");
    round(&mut sim);
    assert_eq!(held(&sim, "oats"), 0, "three fields of four");
    let sown = sim.world.farm.plots[0].grows.unwrap();
    assert_eq!(sown.ripe.0 - sown.sown.0, u64::from(HOUR));
    // Its care comes due at a quarter, a half and three quarters.
    let at = |n: u64| Steps(sown.sown.0 + u64::from(HOUR) * n / 4);
    for (now, due) in [
        (Steps(at(1).0 - 1), 0),
        (at(1), 1),
        (Steps(at(2).0 - 1), 1),
        (at(2), 2),
        (at(3), 3),
        (at(4), 3),
        (at(400), 3),
    ] {
        assert_eq!(farm::care_due(&sim.content, &sown, now), due, "{now:?}");
    }
    assert_eq!(farm::growth(&sown, at(2)), 500);
    let left = u32::try_from(sown.ripe.0 - sim.world.now.0).unwrap();
    let told = |events: &[Event]| {
        let ripe = |e: &&Event| matches!(e, Event::Farm(FarmEvent::Ripe { .. }));
        events.iter().filter(ripe).count()
    };
    assert_eq!(told(&pass(&mut sim, left - 1)), 0);
    assert!(!sim.world.farm.plots[0].grows.unwrap().told);
    assert_eq!(told(&pass(&mut sim, 1)), 1);
    // The other two follow, once each; nothing is lost by waiting.
    assert_eq!(told(&pass(&mut sim, 20 * HOUR)), 2);
    let due = farm::due(&sim.content, &sim.world, false);
    assert_eq!((due.ripe, due.care, due.sow), (3, 9, 0));
    let events = round(&mut sim);
    assert_eq!(harvests(&events).len(), 3);
}

#[test]
fn a_round_does_all_that_is_due_and_the_work_before_goes_on() {
    let mut sim = skilled();
    give(&mut sim, "oats", 40, 30);
    give(&mut sim, "mint", 4, 30);
    plan_all(&mut sim, "oats");
    plan_all(&mut sim, "mint");
    let fell = start(&sim, "fell_birch", Until::Forever);
    run(&mut sim, &fell);
    pass(&mut sim, 100);
    let events = round(&mut sim);
    // The fields, then the garden, then the birch.
    let sown: Vec<u8> = events
        .iter()
        .filter_map(|e| match e {
            Event::Farm(FarmEvent::Sown { plot, .. }) => Some(*plot),
            _ => None,
        })
        .collect();
    assert_eq!(sown, [0, 1, 2, 3]);
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    let birch = action(&sim, "fell_birch");
    assert_eq!(sim.world.activity.action(), Some(birch));
    assert!(sim.world.back.is_idle());
    // One that starts in the garden comes back for the fields.
    pass(&mut sim, 2 * HOUR);
    let garden = start(&sim, "work_garden", Until::Due);
    run(&mut sim, &garden);
    let events = pass(&mut sim, 20 * 600);
    assert_eq!(harvests(&events).len(), 4);
    assert_eq!(sim.world.activity.action(), Some(birch));
    assert_eq!(farm::round(&sim), None);
}

#[test]
fn a_fight_goes_on_after_a_round() {
    let mut sim = skilled();
    give(&mut sim, "oats", 40, 30);
    plan_all(&mut sim, "oats");
    let (area, _) = sim.content.areas.find("edge").unwrap();
    let engage = rules::combat::FightCmd::Engage {
        area,
        creature: None,
    };
    run(&mut sim, &Command::Fight(engage));
    round(&mut sim);
    assert!(matches!(sim.world.activity, Activity::Fighting(_)));
}

#[test]
fn a_miss_only_takes_its_time() {
    let mut missed = 0;
    for seed in 0..12 {
        let mut sim = Sim::new(fixtures::with_farm(), seed);
        // Rye asks for 20: by hand and with no more than that, some try misses.
        set_skill(&mut sim, "farming", 20);
        give(&mut sim, "rye", 4, 30);
        sim.world.farm.plots = plots(&sim);
        sim.world.farm.plots[0].plan = Some(crop(&sim, "rye"));
        let fields = start(&sim, "work_fields", Until::Due);
        run(&mut sim, &fields);
        let mut n = 0;
        while sim.world.farm.plots[0].grows.is_none() {
            assert_eq!(held(&sim, "rye"), 4, "a miss used seed up");
            for event in pass(&mut sim, 60) {
                if let Event::Completed { success, .. } = event {
                    missed += u32::from(!success);
                }
            }
            n += 1;
            assert!(n < 2_000, "never sown");
        }
        assert_eq!(held(&sim, "rye"), 0);
        // What grows is never lost by one either.
        pass(&mut sim, 3 * HOUR);
        let events = round(&mut sim);
        assert_eq!(harvests(&events).len(), 1);
    }
    assert!(missed > 0, "nothing was missed: this proves nothing");
}

/// No plan for any plot, so that a test sows what it says.
fn bare(mut sim: Sim) -> Sim {
    sim.world.farm.plots = plots(&sim);
    for plot in &mut sim.world.farm.plots {
        (plot.row, plot.plan, plot.turn) = ([None; farm::STEPS], None, 0);
        plot.auto = false;
    }
    sim
}

/// A field with `soil` and a ripe crop looked after `cared` times.
fn ripe(sim: &Sim, id: &str, soil: u32, cared: u8) -> Plot {
    Plot {
        soil: Ql(soil * Ql::SCALE),
        plan: Some(crop(sim, id)),
        grows: Some(Growing {
            crop: crop(sim, id),
            sown: Steps(0),
            ripe: Steps(1),
            off: false,
            cared,
            ql: Ql(500_000),
            picked: 0,
            told: true,
            step: None,
        }),
        garden: sim.content.crops.get(crop(sim, id)).garden,
        ..Plot::default()
    }
}

#[test]
fn what_a_harvest_gives() {
    let sim = skilled();
    let of = |plot: &Plot, cared| farm::harvest(&sim, plot, cared).unwrap();
    // 40 to 60, a tenth more a care, half a share more a point of soil.
    let rows = [
        (0, 0, (40, 60)),
        (0, 3, (52, 78)),
        (50, 0, (50, 75)),
        (100, 0, (60, 90)),
        (100, 3, (72, 108)),
    ];
    for (soil, cared, count) in rows {
        let plot = ripe(&sim, "oats", soil, cared);
        assert_eq!(of(&plot, cared).count, count, "soil {soil}, care {cared}");
    }
    // After the family before it on the wheel 15 points more; after its own or
    // any other, none.
    let after = |last| Plot {
        last: Some(crop(&sim, last)),
        ..ripe(&sim, "oats", 0, 0)
    };
    assert_eq!(of(&after("bean"), 0).count, (40, 60));
    assert_eq!(of(&after("rye"), 0).count, (40, 60));
    // Soil and seed meet half way, and each care adds two.
    let plot = ripe(&sim, "oats", 30, 0);
    assert_eq!(of(&plot, 0).ql, (Ql(320_000), Ql(400_000)));
    assert_eq!(of(&plot, 3).ql, (Ql(368_000), Ql(460_000)));
    // A garden plant gives half at first, and half as much again in the end.
    let picked = |picked| {
        let mut plot = ripe(&sim, "mint", 0, 0);
        plot.grows.as_mut().unwrap().picked = picked;
        of(&plot, 0).count
    };
    assert_eq!(picked(0), (10, 10));
    assert_eq!(picked(1), (12, 12));
    assert_eq!(picked(10), (30, 30));
    assert_eq!(picked(400), (30, 30));
}

#[test]
fn the_skill_caps_a_harvests_quality() {
    let mut sim = sim();
    set_skill(&mut sim, "farming", 10);
    let mut plot = ripe(&sim, "bean", 90, 0);
    plot.grows.as_mut().unwrap().ql = Ql(900_000);
    let found = farm::harvest(&sim, &plot, 1).unwrap();
    assert!(found.ql.1 < Ql(130_000), "{:?}", found.ql);
}

#[test]
fn a_field_keeps_back_its_own_seed_and_its_line_gets_better() {
    let mut sim = skilled();
    give(&mut sim, "oats", 12, 10);
    plan_all(&mut sim, "oats");
    round(&mut sim);
    assert_eq!(held(&sim, "oats"), 0);
    let mut last = Ql(100_000);
    for n in 0..20 {
        // Nothing in the pantry: only what was kept back can be sown.
        let content = Arc::clone(&sim.content);
        let oats = item(&sim, "oats");
        let keys: Vec<_> = sim.world.bank.stacks_of(oats).map(|(k, _)| k).collect();
        for key in keys {
            sim.world.bank.take(key, u64::MAX);
        }
        for plot in &mut sim.world.farm.plots {
            plot.soil = Ql(600_000);
        }
        pass(&mut sim, HOUR);
        let events = round(&mut sim);
        let got = harvests(&events);
        assert_eq!(got.len(), 3, "round {n}");
        assert!(
            farm::plots(&content, &sim.world)[..3]
                .iter()
                .all(|p| p.grows.is_some())
        );
        let sum: u64 = got.iter().map(|(_, count, _)| count).sum();
        assert_eq!(held(&sim, "oats"), sum - 12);
        let first = sim.world.farm.plots[0].grows.unwrap().ql;
        if n < 3 {
            assert!(first > last, "round {n}: {last:?} then {first:?}");
        }
        last = first;
    }
    // It settles near what soil and three cares allow.
    assert!((Ql(500_000)..=Ql(720_000)).contains(&last), "{last:?}");
}

#[test]
fn another_plan_gives_the_kept_seed_back() {
    let mut sim = skilled();
    give(&mut sim, "oats", 4, 30);
    plan(&mut sim, 0, Some("oats")).unwrap();
    round(&mut sim);
    pass(&mut sim, HOUR);
    // No room to sow again in the same breath: only the harvest.
    let fields = start(&sim, "work_fields", Until::Due);
    run(&mut sim, &fields);
    while sim.world.farm.plots[0].stock[0].is_none() {
        pass(&mut sim, 10);
    }
    let (_, ql) = sim.world.farm.plots[0].stock[0].unwrap();
    let before = held(&sim, "oats");
    let events = plan(&mut sim, 0, Some("bean")).unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Got { count: 4, ql: q, .. } if *q == ql))
    );
    assert_eq!(held(&sim, "oats"), before + 4);
    assert_eq!(sim.world.farm.plots[0].stock, [None; farm::STEPS]);
}

#[test]
fn digging_up_loses_nothing() {
    let mut sim = skilled();
    give(&mut sim, "oats", 4, 30);
    give(&mut sim, "mint", 2, 30);
    plan(&mut sim, 0, Some("oats")).unwrap();
    plan(&mut sim, 3, Some("mint")).unwrap();
    round(&mut sim);
    let dig = |plot| Command::Farm(FarmCmd::DigUp { plot });
    run(&mut sim, &dig(0));
    let oats = sim.world.bank.stacks_of(item(&sim, "oats")).next().unwrap();
    assert_eq!((oats.1.count, oats.1.ql()), (4, Ql(300_000)));
    assert_eq!(
        sim.check(&dig(0)),
        Err(Refusal::Rule(farm::REFUSED_NOTHING_GROWS))
    );
    // A plant keeps its age: picked twice, dug up, planted again.
    for _ in 0..2 {
        pass(&mut sim, HOUR);
        round(&mut sim);
    }
    let was = sim.world.farm.plots[3].grows.unwrap();
    assert_eq!(was.picked, 2);
    assert_eq!(
        plan(&mut sim, 3, Some("citrus")),
        Err(Refusal::Rule(farm::REFUSED_PLANTED))
    );
    run(&mut sim, &dig(3));
    assert_eq!(sim.world.farm.nursery.len(), 1);
    let mint = held(&sim, "mint");
    plan(&mut sim, 3, Some("mint")).unwrap();
    let plot = sim.world.farm.plots[3];
    let seed = farm::seed(&sim.content, &sim.world, &plot, crop(&sim, "mint"));
    assert!(matches!(seed, Some(Seed::Plant(0, p)) if p.picked == 2));
    round(&mut sim);
    let now = sim.world.farm.plots[3].grows.unwrap();
    assert_eq!((now.picked, now.ql), (was.picked, was.ql));
    assert_eq!(held(&sim, "mint"), mint);
    assert_eq!(sim.world.farm.nursery, []);
}

#[test]
fn a_plant_grown_from_a_sapling_takes_the_sapling() {
    let mut sim = skilled();
    plan(&mut sim, 3, Some("citrus")).unwrap();
    let plot = sim.world.farm.plots[3];
    let sapling = item(&sim, "sapling");
    assert_eq!(
        farm::wants(&sim.content, &sim.world, &plot),
        Err(Refusal::NoInputs(sapling))
    );
    give(&mut sim, "sapling", 1, 30);
    round(&mut sim);
    assert_eq!(held(&sim, "sapling"), 0);
    pass(&mut sim, 3 * HOUR);
    round(&mut sim);
    assert!(held(&sim, "lemon") >= 10);
}

#[test]
fn soil_only_gets_better_up_to_the_skills_limit() {
    let mut sim = sim();
    set_skill(&mut sim, "farming", 30);
    let fields = start(&sim, "work_fields", Until::Forever);
    run(&mut sim, &fields);
    let mut was = plots(&sim);
    for _ in 0..60 {
        pass(&mut sim, HOUR);
        let now = plots(&sim);
        let limit = rules::improve::limit(&sim.content, &sim.world, action(&sim, "work_fields"));
        for (was, now) in was.iter().zip(&now) {
            assert!(now.soil >= was.soil && now.soil <= limit);
        }
        was = now;
    }
    assert!(was[0].soil > Ql(300_000), "{:?}", was[0].soil);
    assert_eq!(was[3].soil, Ql(100_000), "the garden is other work");
    assert!(held(&sim, "shard") > 0);
}

#[test]
fn compost_is_worth_three_strokes_and_runs_out_quietly() {
    let after = |dung: u32, on: bool| {
        let mut sim = skilled();
        give(&mut sim, "dung", dung, 10);
        run(&mut sim, &Command::Farm(FarmCmd::Compost { on }));
        let fields = start(&sim, "work_fields", Until::Forever);
        run(&mut sim, &fields);
        pass(&mut sim, 60 * 60);
        let gained: u32 = plots(&sim)[..3].iter().map(|p| p.soil.0 - 100_000).sum();
        (gained, held(&sim, "dung"))
    };
    let (plain, kept) = after(50, false);
    assert_eq!(kept, 50);
    let (fed, left) = after(50, true);
    assert!(fed > plain * 2, "{fed} against {plain}");
    assert!(left < 50);
    let (some, left) = after(2, true);
    assert_eq!(left, 0);
    assert!(some > plain && some < fed);
}

#[test]
fn a_harvest_without_room_goes_to_the_hold() {
    let mut sim = skilled();
    give(&mut sim, "flax", 2, 30);
    give(&mut sim, "oats", 4, 30);
    plan(&mut sim, 0, Some("flax")).unwrap();
    plan(&mut sim, 1, Some("oats")).unwrap();
    round(&mut sim);
    pass(&mut sim, HOUR);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let events = round(&mut sim);
    let mut got: Vec<u8> = harvests(&events).iter().map(|h| h.0).collect();
    got.sort_unstable();
    assert_eq!(got, [0, 1]);
    let why = StopReason::BankFull;
    assert!(!events.contains(&Event::Stopped { why }), "{events:?}");
    // Oats are food and take no slot.
    assert_eq!(held(&sim, "flax"), 0);
    let hold = &sim.world.bank.hold;
    let flax = sim.content.items.find("flax").unwrap().0;
    assert_eq!((hold.len(), hold[0].0.item), (1, flax));
    let waits = |e: &Event| matches!(e, Event::Held { item, .. } if *item == flax);
    assert!(events.iter().any(waits));
}

#[test]
fn a_lucky_job_brings_one_rare_unit_of_what_the_plot_grows() {
    let mut sim = skilled();
    give(&mut sim, "oats", 8, 30);
    let rares = |sim: &Sim, id: &str| {
        let stacks = sim.world.bank.stacks_of(item(sim, id));
        let rare = stacks.filter(|(key, _)| key.rarity != Rarity::Common);
        rare.map(|(_, s)| s.count).sum::<u64>()
    };
    let lucky = |sim: &mut Sim| {
        sim.world.rarity.lucky = true;
        let events = pass(sim, 700);
        assert!(!sim.world.rarity.lucky);
        assert!(!events.iter().any(|e| matches!(e, Event::LuckLost { .. })));
    };
    // The bare soil hides a shard; a field with a plan gives of its crop.
    let fields = start(&sim, "work_fields", Until::Forever);
    run(&mut sim, &fields);
    lucky(&mut sim);
    assert_eq!(rares(&sim, "shard"), 1);
    plan_all(&mut sim, "oats");
    lucky(&mut sim);
    assert_eq!(rares(&sim, "oats"), 1);
    // A rare unit is never sown.
    assert_eq!(held(&sim, "oats") % 4, 1);
}

#[test]
fn one_more_plot_asks_for_skill_coins_and_wood() {
    let mut sim = sim();
    let clear = Command::Farm(FarmCmd::Clear { garden: false });
    let (farming, _) = sim.content.skills.find("farming").unwrap();
    assert!(matches!(
        sim.check(&clear),
        Err(Refusal::Locked(rules::content::kinds::action::Req::Skill(s, _))) if s == farming
    ));
    set_skill(&mut sim, "farming", 10);
    assert!(matches!(sim.check(&clear), Err(Refusal::NoneOf(_))));
    give(&mut sim, "plank_oak", 4, 20);
    give(&mut sim, "plank_birch", 4, 20);
    give(&mut sim, "shard", 2, 20);
    let coins = sim.world.coins.0;
    run(&mut sim, &clear);
    assert_eq!(sim.world.coins.0, coins - 2);
    assert_eq!(held(&sim, "plank_oak") + held(&sim, "plank_birch"), 2);
    assert_eq!(held(&sim, "shard"), 0);
    let all = plots(&sim);
    assert_eq!(all.len(), 5);
    assert!(!all[4].garden);
    set_skill(&mut sim, "farming", 20);
    sim.world.coins.0 = 0;
    assert!(matches!(
        sim.check(&clear),
        Err(Refusal::NotEnoughCoins { .. })
    ));
    sim.world.coins.0 = 9_999;
    run(&mut sim, &clear);
    assert_eq!(
        sim.check(&clear),
        Err(Refusal::Rule(farm::REFUSED_ALL_PLOTS))
    );
}

#[test]
fn what_is_refused_changes_nothing() {
    let mut sim = sim();
    set_skill(&mut sim, "farming", 4);
    let hash = sim.hash();
    let farm = |cmd| Command::Farm(cmd);
    let (oats, rye, mint) = (crop(&sim, "oats"), crop(&sim, "rye"), crop(&sim, "mint"));
    let plan = |plot, crop| {
        farm(FarmCmd::Plan {
            plot,
            crop: Some(crop),
        })
    };
    for command in [
        plan(0, rye),
        plan(0, mint),
        plan(3, oats),
        plan(9, oats),
        plan(0, CropId(900)),
        farm(FarmCmd::PlanAll { crop: rye }),
        farm(FarmCmd::DigUp { plot: 0 }),
        farm(FarmCmd::DigUp { plot: 77 }),
        farm(FarmCmd::Clear { garden: true }),
        start(&sim, "work_garden", Until::Due),
    ] {
        assert!(sim.apply(&command).is_err(), "{command:?}");
        assert_eq!(sim.hash(), hash, "{command:?}");
    }
}

#[test]
fn growing_faster_is_worked_out_when_it_is_sown() {
    let text = FARM.replace(
        r#"(id: "shard", stack: true, weight: "1kg", value: "0.01c", icon: "shard"),"#,
        r#"(id: "shard", stack: true, weight: "1kg", value: "0.01c", icon: "shard"),
           (id: "bell", weight: "1kg", value: "0.01c", icon: "bell",
            home: (spot: "bell", mods: [(target: Growth, op: Pct("-10%"))])),"#,
    );
    let text = text.replace(
        r#""item.shard": "Shard","#,
        r#""item.shard": "Shard", "item.bell": "Bell", "item.bell.about": "A bell.","#,
    );
    let files = [("tiny.ron", TINY), ("farm.ron", text.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}"));
    let mut sim = Sim::new(Arc::new(content), 4);
    set_skill(&mut sim, "farming", 90);
    // Ten times at quality 100: twice as many an hour.
    give(&mut sim, "bell", 1, 100);
    give(&mut sim, "oats", 4, 30);
    plan(&mut sim, 0, Some("oats")).unwrap();
    round(&mut sim);
    let grows = sim.world.farm.plots[0].grows.unwrap();
    assert_eq!(grows.ripe.0 - grows.sown.0, u64::from(HOUR / 2));
}

#[test]
fn a_farm_is_saved_and_an_unknown_crop_comes_back() {
    let mut sim = skilled();
    give(&mut sim, "oats", 8, 30);
    give(&mut sim, "bean", 8, 30);
    give(&mut sim, "mint", 2, 30);
    plan(&mut sim, 0, Some("oats")).unwrap();
    plan(&mut sim, 1, Some("bean")).unwrap();
    plan(&mut sim, 3, Some("mint")).unwrap();
    round(&mut sim);
    run(&mut sim, &Command::Farm(FarmCmd::DigUp { plot: 3 }));
    run(&mut sim, &Command::Farm(FarmCmd::Compost { on: true }));
    pass(&mut sim, HOUR / 2);
    let fields = start(&sim, "work_fields", Until::Due);
    run(&mut sim, &fields);
    let made = |c: &Content| Made::new("tests", ContentHash(c.fingerprint));
    let meta = save::SaveMeta::default();
    let text = save::to_text(&sim, &made(&sim.content), &meta);
    let (back, _, notes) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(back.world, sim.world);
    assert_eq!(notes, save::LoadNotes::default());
    // Without oats the field shows empty, its soil as it was.
    let line = FARM
        .lines()
        .find(|l| l.contains(r#"(id: "oats", level"#))
        .unwrap();
    let less = FARM.replace(line, "");
    let files = [("tiny.ron", TINY), ("farm.ron", less.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let less = Arc::new(Content::build(&files).unwrap());
    let (without, meta, _) = save::from_text(less.clone(), &text).unwrap();
    assert_eq!(without.world.farm.plots[0].grows, None);
    assert_eq!(
        without.world.farm.plots[0].soil,
        sim.world.farm.plots[0].soil
    );
    assert!(without.world.farm.plots[1].grows.is_some());
    assert_eq!(meta.orphans.len(), 1);
    // Known again, it grows on.
    let text = save::to_text(&without, &made(&less), &meta);
    let (again, meta, _) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(again.world.farm, sim.world.farm);
    assert!(meta.orphans.is_empty());
}

#[test]
fn a_crop_that_cant_be_grown_is_a_problem() {
    let bad = |from: &str, to: &str, says: &str| {
        let text = FARM.replacen(from, to, 1);
        assert_ne!(text, FARM);
        let files = [("tiny.ron", TINY), ("farm.ron", text.as_str())];
        let files = files.map(|(path, text)| ContentFile { path, text });
        let errors = Content::build(&files).unwrap_err();
        let found = errors.iter().any(|e| e.message.contains(says));
        assert!(found, "{says}: {errors:?}");
    };
    bad(r#"family: "bean""#, r#"family: """#, "give it a `family`");
    bad(
        "seed: 4, gives: (40, 60)",
        "seed: 40, gives: (40, 60)",
        "no more than is sown",
    );
    bad(
        r#"(id: "bean", level"#,
        r#"(id: "pea", level"#,
        "no item `pea`",
    );
}

/// A farm in the middle of things.
fn busy(seed: u64, crops: [u16; 4], hours: u32) -> Sim {
    let mut sim = Sim::new(fixtures::with_farm(), seed);
    set_skill(&mut sim, "farming", 25);
    for id in ["oats", "rye", "bean", "flax", "mint", "sapling", "dung"] {
        give(&mut sim, id, 30, 25);
    }
    for (plot, crop) in (0u8..).zip(crops) {
        let crop = CropId(crop % sim.content.crops.len());
        let crop = Some(crop);
        let _ = sim.apply(&Command::Farm(FarmCmd::Plan { plot, crop }));
    }
    if farm::round(&sim).is_some() {
        round(&mut sim);
    }
    pass(&mut sim, hours * HOUR / 2);
    sim
}

/// What the character does while the time passes: nothing, birch, a round
/// over birch, or the fields without end.
fn doing(sim: &mut Sim, what: u8) {
    let fell = start(sim, "fell_birch", Until::Forever);
    match what {
        0 => {}
        1 => drop(sim.apply(&fell)),
        2 => {
            let _ = sim.apply(&fell);
            if let Some(action) = farm::round(sim) {
                let (target, until) = (None, Until::Due);
                run(
                    sim,
                    &Command::Start {
                        action,
                        target,
                        until,
                    },
                );
            }
        }
        _ => {
            let fields = start(sim, "work_fields", Until::Forever);
            run(sim, &fields);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn away_equals_live_however_it_is_split(
        seed in any::<u64>(),
        crops in any::<[u16; 4]>(),
        hours in 0u32..6,
        what in 0u8..4,
        share in 1u64..=1_000,
        cuts in proptest::collection::vec(1u32..=400_000, 0..12),
    ) {
        let mut whole = busy(seed, crops, hours);
        doing(&mut whole, what);
        let (mut split, mut away) = (whole.clone(), whole.clone());
        let seconds = whole.content.tuning.core.offline_cap * share / 1_000;
        let steps = Steps::secs(seconds).clamp_u32();
        pass(&mut whole, steps);
        let mut left = steps;
        for cut in cuts {
            let n = cut.min(left);
            pass(&mut split, n);
            left -= n;
        }
        pass(&mut split, left);
        run(&mut away, &Command::Away { seconds });
        while away.world.away.is_some() {
            run(&mut away, &Command::CatchUp { steps: 77_777 });
        }
        prop_assert_eq!(&split.world, &whole.world);
        prop_assert_eq!(&away.world, &whole.world);
    }

    #[test]
    fn units_in_and_out_add_up_and_no_plant_is_lost(
        seed in any::<u64>(),
        steps in proptest::collection::vec((0u8..6, any::<u16>(), 0u8..4), 1..24),
    ) {
        let mut sim = busy(seed, [0, 0, 0, 0], 0);
        let units = |sim: &Sim, id: &str| {
            let crop = crop(sim, id);
            let seed = u64::from(sim.content.crops.get(crop).seed);
            let plots = plots(sim);
            let sown = plots.iter().filter(|p| {
                p.grows.is_some_and(|g| g.crop == crop) || p.kept(crop).is_some()
            });
            held(sim, id) + seed * sown.count() as u64
        };
        let mints = |sim: &Sim| {
            let grown = plots(sim).iter().filter(|p| p.garden && p.grows.is_some()).count();
            grown + sim.world.farm.nursery.len()
        };
        let mut have: Vec<u64> = ["oats", "rye", "bean", "flax"].map(|id| units(&sim, id)).into();
        let mut plants = mints(&sim);
        for (what, crop, plot) in steps {
            let crop = Some(CropId(crop % sim.content.crops.len()));
            let command = match what {
                0 | 1 => Command::Farm(FarmCmd::Plan { plot, crop }),
                2 => Command::Farm(FarmCmd::DigUp { plot }),
                3 => Command::Advance { steps: HOUR },
                4 => start(&sim, "work_fields", Until::Due),
                _ => start(&sim, "work_garden", Until::Due),
            };
            let mut sink = VecSink::new(0);
            let _ = sim.apply_to(&command, &mut sink);
            sim.apply_to(&Command::Advance { steps: 9_000 }, &mut sink).unwrap();
            for (n, id) in ["oats", "rye", "bean", "flax"].into_iter().enumerate() {
                let own = self::crop(&sim, id);
                // A harvest puts back what was sown, among the rest.
                let grew: u64 = sink.events.iter().map(|e| match e {
                    Event::Farm(FarmEvent::Harvest { crop, count, .. }) if *crop == own => {
                        *count - u64::from(sim.content.crops.get(own).seed)
                    }
                    _ => 0,
                }).sum();
                let now = units(&sim, id);
                prop_assert_eq!(now, have[n] + grew, "{} after {:?}", id, command);
                have[n] = now;
            }
            let now = mints(&sim);
            prop_assert!(now >= plants, "a plant was lost");
            plants = now;
        }
    }
}

#[test]
fn work_out_of_reach_stays_so() {
    let text = FARM.replace(
        r#"Skill("woodcutting", "1")"#,
        r#"Skill("woodcutting", "6")"#,
    );
    let files = [("tiny.ron", TINY), ("farm.ron", text.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let mut sim = Sim::new(Arc::new(Content::build(&files).unwrap()), 4);
    let fields = start(&sim, "work_fields", Until::Forever);
    assert!(matches!(sim.check(&fields), Err(Refusal::Locked(_))));
    let farms = |c: &Command| matches!(c, Command::Farm(_));
    assert!(!sim.legal_commands().iter().any(farms));
    set_skill(&mut sim, "woodcutting", 6);
    assert_eq!(sim.check(&fields), Ok(()));
    for command in sim.legal_commands() {
        assert_eq!(sim.check(&command), Ok(()), "{command:?}");
    }
    assert!(sim.legal_commands().iter().any(farms));
}

#[test]
fn sowing_teaches_no_more_than_the_soil_so_digging_up_is_no_school() {
    let mut sim = skilled();
    give(&mut sim, "oats", 4, 30);
    plan(&mut sim, 0, Some("oats")).unwrap();
    let fields = action(&sim, "work_fields");
    let gain = |sim: &Sim| {
        let plan = sim.plan(fields, None).unwrap();
        (plan.plot.unwrap().what, plan.gain_per_hour)
    };
    let (sow, sown) = gain(&sim);
    assert_eq!(sow, Do::Sow);
    round(&mut sim);
    pass(&mut sim, HOUR);
    let (care, cared) = gain(&sim);
    assert_eq!(care, Do::Care);
    assert!(cared.0 > 2 * sown.0, "{cared:?} {sown:?}");
}

#[test]
fn a_plan_says_what_the_next_job_is() {
    let mut sim = skilled();
    give(&mut sim, "oats", 4, 30);
    let fields = action(&sim, "work_fields");
    let job = |sim: &Sim| sim.plan(fields, None).unwrap().plot.unwrap();
    assert_eq!(job(&sim).what, Do::Soil);
    plan(&mut sim, 1, Some("oats")).unwrap();
    let next = sim.plan(fields, None).unwrap();
    assert_eq!(next.plot.unwrap().what, Do::Sow);
    assert_eq!((next.plot.unwrap().plot, next.takes.len()), (1, 1));
    assert!(next.chance > Chance(900_000_000));
    assert!(next.gain.0 > 0 && next.gain_per_hour.0 > 0);
}

/// How often the work passed a plot by for want of room, and of seed.
fn passed(events: &[Event]) -> (usize, usize) {
    let of = |f: fn(&FarmEvent) -> bool| {
        let all = events.iter();
        all.filter(|e| matches!(e, Event::Farm(news) if f(news)))
            .count()
    };
    (
        of(|e| matches!(e, FarmEvent::NoRoom { .. })),
        of(|e| matches!(e, FarmEvent::NoSeed { .. })),
    )
}

#[test]
fn work_without_end_says_once_what_it_passes_by() {
    let mut sim = skilled();
    give(&mut sim, "flax", 4, 30);
    plan(&mut sim, 0, Some("flax")).unwrap();
    plan(&mut sim, 1, Some("flax")).unwrap();
    round(&mut sim);
    // The third has no seed left; what has no room goes to the hold.
    plan(&mut sim, 2, Some("bean")).unwrap();
    assert_eq!(held(&sim, "flax"), 0);
    sim.world.bank.slots = 0;
    let fields = start(&sim, "work_fields", Until::Forever);
    let events = run(&mut sim, &fields);
    assert_eq!(passed(&events), (0, 1));
    let due = farm::due(&sim.content, &sim.world, false);
    assert_eq!((due.no_seed, due.no_room), (1, 0));
    let mut away = sim.clone();
    let events = pass(&mut sim, 12 * HOUR);
    assert_eq!(passed(&events).0, 0);
    let fields: BTreeSet<u8> = harvests(&events).iter().map(|h| h.0).collect();
    assert_eq!(fields, BTreeSet::from([0, 1]), "each ripe field");
    let due = farm::due(&sim.content, &sim.world, false);
    assert_eq!((due.ripe, due.no_room), (0, 0));
    let flax = sim.content.items.find("flax").unwrap().0;
    assert!(sim.world.bank.hold.iter().any(|(key, _)| key.item == flax));
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    run(
        &mut away,
        &Command::Away {
            seconds: 12 * 3_600,
        },
    );
    run(&mut away, &Command::CatchUp { steps: 12 * HOUR });
    assert_eq!(away.hash(), sim.hash());
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let meta = save::SaveMeta::default();
    let text = save::to_text(&sim, &made, &meta);
    let (back, ..) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(back.hash(), sim.hash());
}

#[test]
fn a_round_with_no_room_ends_as_any_other() {
    let mut sim = skilled();
    give(&mut sim, "flax", 2, 30);
    plan(&mut sim, 0, Some("flax")).unwrap();
    round(&mut sim);
    pass(&mut sim, HOUR);
    sim.world.bank.slots = 0;
    let fields = start(&sim, "work_fields", Until::Due);
    let mut events = run(&mut sim, &fields);
    events.extend(pass(&mut sim, HOUR));
    assert_eq!(passed(&events), (0, 0));
    let full = |e: &Event| {
        let why = StopReason::BankFull;
        *e == Event::Stopped { why }
    };
    assert!(!events.iter().any(full), "{events:?}");
    assert_eq!(harvests(&events).len(), 1);
}

#[test]
fn another_plan_without_seed_is_told_of_too() {
    let mut sim = skilled();
    plan(&mut sim, 1, Some("bean")).unwrap();
    let fields = start(&sim, "work_fields", Until::Forever);
    let mut lacks = run(&mut sim, &fields);
    lacks.extend(pass(&mut sim, HOUR / 4));
    assert_eq!(passed(&lacks), (0, 1));
    // The same plan again is no news, another is.
    plan(&mut sim, 1, Some("bean")).unwrap();
    assert_eq!(passed(&pass(&mut sim, HOUR / 4)), (0, 0));
    plan(&mut sim, 1, Some("flax")).unwrap();
    let events = pass(&mut sim, HOUR / 4);
    let crop = crop(&sim, "flax");
    assert_eq!(passed(&events), (0, 1));
    let told = Event::Farm(FarmEvent::NoSeed { plot: 1, crop });
    assert!(events.contains(&told));
}

/// Fills the hold with ten kinds of `filler`.
fn hold_full(sim: &mut Sim, filler: ItemId) -> Vec<(StackKey, Stack)> {
    let kinds = usize::from(sim.content.tuning.start.hold_kinds);
    let kinds = (0..=u8::MAX).take(kinds).map(|tier| StackKey {
        tier,
        ..StackKey::common(filler)
    });
    let one = Lot::of(1, Ql(200_000));
    let one = Stack::of_lots(one, &[one], Ql(200_000));
    sim.world.bank.hold = kinds.map(|key| (key, one.clone())).collect();
    sim.world.bank.hold.clone()
}

#[test]
fn a_ripe_crop_waits_while_the_hold_is_full_too() {
    let mut sim = skilled();
    give(&mut sim, "flax", 2, 30);
    give(&mut sim, "oats", 4, 30);
    plan(&mut sim, 0, Some("flax")).unwrap();
    plan(&mut sim, 1, Some("oats")).unwrap();
    round(&mut sim);
    pass(&mut sim, HOUR);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    let bean = item(&sim, "bean");
    let hold = hold_full(&mut sim, bean);
    let mut endless = sim.clone();
    let events = round(&mut sim);
    let got: Vec<u8> = harvests(&events).iter().map(|h| h.0).collect();
    assert_eq!(got, [1], "oats are food and take no slot");
    let why = StopReason::BankFull;
    assert!(events.contains(&Event::Stopped { why }), "{events:?}");
    assert_eq!(sim.world.bank.hold, hold);
    assert_eq!(farm::due(&sim.content, &sim.world, false).no_room, 1);
    // Work without end tells once of the plot it passes by; away it is the same.
    let begin = start(&endless, "work_fields", Until::Forever);
    let mut events = run(&mut endless, &begin);
    let mut away = endless.clone();
    events.extend(pass(&mut endless, 6 * HOUR));
    assert_eq!(passed(&events).0, 1, "{events:?}");
    // What is found beside the work may push a kind out; the crop never does.
    let flax = item(&endless, "flax");
    let mut kinds = endless.world.bank.hold.iter();
    assert!(kinds.all(|(key, _)| key.item != flax));
    assert!(harvests(&events).iter().all(|h| h.0 != 0));
    assert!(endless.world.farm.plots[0].grows.is_some());
    let seconds = 6 * HOUR / 60;
    run(
        &mut away,
        &Command::Away {
            seconds: seconds.into(),
        },
    );
    run(&mut away, &Command::CatchUp { steps: 6 * HOUR });
    assert_eq!(away.hash(), endless.hash());
    // With a kind less in the hold there is room.
    sim.world.bank.hold.pop();
    assert_eq!(harvests(&round(&mut sim)).len(), 1);
    assert_eq!(sim.world.bank.hold.len(), hold.len());
}
