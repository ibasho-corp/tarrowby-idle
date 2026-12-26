//! The farm's year and crop rotation (ticket 0352): the date, what is in
//! season, what a season that turns leaves alone, what a crop does to the
//! soil, what a field is sown with in turn, and that none of it pays twice.

use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{FARM, TINY};
use rules::content::{Content, ContentFile};
use rules::farm::rotation::{self, Order};
use rules::farm::{self, FarmCmd, FarmEvent, Plot, Season};
use rules::state::Until;
use rules::units::{Coins, Ql};
use rules::{Command, CropId, Event, ItemId, Pts, Refusal, Sim, Steps, VecSink, save, work};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const HOUR: u32 = 3_600 * 60;
const DAY: u32 = 24 * HOUR;
const WEEK: u32 = 7 * DAY;

/// The fixture's farm with seasons: oats in spring and summer, rye and roots
/// in fall and winter, beans and leaves in all.
fn content() -> Arc<Content> {
    let text = FARM
        .replace(
            r#"seed: 4, gives: (40, 60), family: "grain", tool: "scythe"),
        (id: "rye", level: "20""#,
            r#"seed: 4, gives: (40, 60), family: "grain", tool: "scythe", seasons: [Spring, Summer]),
        (id: "rye", level: "2", seasons: [Fall, Winter]"#,
        )
        .replace(
            "gives: (20, 20), garden: true",
            "gives: (20, 20), garden: true, seasons: [Spring]",
        )
        .replace(r#"in_season: "0%""#, r#"in_season: "10%""#);
    assert_ne!(text, FARM);
    let files = [("tiny.ron", TINY), ("farm.ron", text.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

/// A farmer of 80 with good tools and nothing planned.
fn farmer(seed: u64) -> Sim {
    let mut sim = Sim::new(content(), seed);
    let farming = farming(&sim);
    sim.world.skills[farming] = Pts::points(80);
    for tool in ["rake", "scythe"] {
        give(&mut sim, tool, 1, 90);
    }
    sim.world.farm.plots = farm::plots(&sim.content, &sim.world).into_owned();
    for plot in &mut sim.world.farm.plots {
        *plot = Plot {
            garden: plot.garden,
            soil: Ql(300_000),
            ..Plot::default()
        };
    }
    sim
}

/// What was looked up by `id`.
fn known<T>(found: Option<T>, id: &str) -> T {
    found.unwrap_or_else(|| panic!("no {id}"))
}

fn farming(sim: &Sim) -> usize {
    usize::from(known(sim.content.skills.find("farming"), "farming").0.0)
}

fn item(sim: &Sim, id: &str) -> ItemId {
    known(sim.content.items.find(id), id).0
}

fn crop(sim: &Sim, id: &str) -> CropId {
    known(sim.content.crops.find(id), id).0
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

fn pass(sim: &mut Sim, steps: u32) -> Vec<Event> {
    run(sim, &Command::Advance { steps })
}

fn start(sim: &Sim, until: Until) -> Command {
    let (action, _) = known(sim.content.actions.find("work_fields"), "work_fields");
    Command::Start {
        action,
        target: None,
        until,
    }
}

/// Does everything due; nothing, if nothing is.
fn round(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    let Some(action) = farm::round(sim) else {
        return events;
    };
    let (target, until) = (None, Until::Due);
    events.extend(run(
        sim,
        &Command::Start {
            action,
            target,
            until,
        },
    ));
    while work::is_errand(&sim.world, &sim.world.activity) {
        events.extend(pass(sim, 600));
    }
    events
}

/// Has field `plot` sown with `crops` in turn.
fn rotate(sim: &mut Sim, plot: u8, crops: &[&str]) {
    let plan = |crop| Command::Farm(FarmCmd::Plan { plot, crop });
    run(sim, &plan(Some(crop(sim, crops[0]))));
    for (step, id) in (1u8..).zip(&crops[1..]) {
        let crop = Some(crop(sim, id));
        run(sim, &Command::Farm(FarmCmd::Step { plot, step, crop }));
    }
}

fn sown(events: &[Event]) -> Vec<(u8, CropId)> {
    let all = events.iter().filter_map(|e| match e {
        Event::Farm(FarmEvent::Sown { plot, crop }) => Some((*plot, *crop)),
        _ => None,
    });
    all.collect()
}

fn turned(events: &[Event]) -> Vec<Season> {
    let all = events.iter().filter_map(|e| match e {
        Event::Farm(FarmEvent::Season { season }) => Some(*season),
        _ => None,
    });
    all.collect()
}

fn season(sim: &Sim) -> Season {
    farm::season(&sim.content, &sim.world)
}

fn plot(sim: &Sim, at: usize) -> Plot {
    sim.world.farm.plots[at]
}

#[test]
fn a_year_is_four_seasons_of_a_week_each_told_of_once() {
    let mut sim = farmer(1);
    assert_eq!(season(&sim), Season::Spring);
    let left = farm::seasons::season_left(&sim.content, &sim.world);
    assert_eq!(left, Steps(WEEK.into()));
    assert_eq!(turned(&pass(&mut sim, WEEK - 1)), []);
    assert_eq!(turned(&pass(&mut sim, 1)), [Season::Summer]);
    let mut all = Vec::new();
    for _ in 0..28 {
        all.extend(turned(&pass(&mut sim, DAY)));
    }
    let mut year = Season::ALL;
    year.rotate_left(2);
    assert_eq!(all, year);
}

#[test]
fn time_away_past_the_cap_moves_the_date_and_nothing_else() {
    let mut sim = farmer(2);
    give(&mut sim, "oats", 40, 30);
    rotate(&mut sim, 0, &["oats", "bean"]);
    round(&mut sim);
    let fields = start(&sim, Until::Forever);
    run(&mut sim, &fields);
    let cap = sim.content.tuning.core.offline_cap;
    let away = |sim: &Sim, seconds: u64| {
        let mut sim = sim.clone();
        run(&mut sim, &Command::Away { seconds });
        let mut over = Vec::new();
        while sim.world.away.is_some() {
            over = run(&mut sim, &Command::CatchUp { steps: 1_000_000 });
        }
        let Some(Event::AwayOver(report)) = over.pop() else {
            panic!("no report");
        };
        (sim, report)
    };
    // A clock set a year and a half forward is a long time away, no more.
    let (day, report) = away(&sim, cap);
    assert_eq!(report.season, None);
    let far = 42 * 86_400;
    let (mut year, report) = away(&sim, far);
    assert_eq!(report.season, Some(Season::Fall), "named once, the last");
    assert_eq!(season(&year), Season::Fall);
    assert_eq!(year.world.farm.year.date.0 - sim.world.now.0, far * 60);
    // Set back, it gives nothing: all but the date is as after the cap.
    year.world.farm.year = day.world.farm.year;
    year.world.buffs = day.world.buffs.clone();
    assert_eq!(year.world, day.world);
}

#[test]
fn what_grows_keeps_its_pace_when_the_season_turns() {
    let mut sim = farmer(3);
    give(&mut sim, "oats", 80, 30);
    give(&mut sim, "mint", 2, 30);
    rotate(&mut sim, 0, &["oats"]);
    let mint = Some(crop(&sim, "mint"));
    let plant = FarmCmd::Plan {
        plot: 3,
        crop: mint,
    };
    run(&mut sim, &Command::Farm(plant));
    // Sown in the last minutes of summer.
    pass(&mut sim, 2 * WEEK - HOUR / 4);
    round(&mut sim);
    let before = plot(&sim, 0).grows.unwrap();
    assert_eq!(
        (before.ripe.0 - before.sown.0, before.off),
        (HOUR.into(), false)
    );
    let counts = |sim: &Sim| farm::harvest(sim, &plot(sim, 0), 3).unwrap().count;
    let count = counts(&sim);
    assert_eq!(turned(&pass(&mut sim, HOUR)), [Season::Fall]);
    assert_eq!(plot(&sim, 0).grows.unwrap().ripe, before.ripe);
    assert_eq!(counts(&sim), count);
    // The next is sown out of season: half as long again, and smaller.
    round(&mut sim);
    let after = plot(&sim, 0).grows.unwrap();
    assert_eq!(after.ripe.0 - after.sown.0, u64::from(HOUR) * 3 / 2);
    assert!(after.off);
    // 10% more in season, 25% less out of it, with soil 30 and three cares.
    assert_eq!((count.0, counts(&sim).0), (40 * 155 / 100, 40 * 120 / 100));
    // A bed's plant rests through the year and loses neither age nor quality.
    let first = plot(&sim, 3).grows.unwrap().picked + 1;
    for picked in first..first + 30 {
        pass(&mut sim, DAY);
        round(&mut sim);
        let plant = plot(&sim, 3).grows.unwrap();
        assert!(plant.picked == picked && plant.crop == crop(&sim, "mint"));
    }
    assert!(held(&sim, "mint") > 300);
}

#[test]
fn good_order_betters_the_soil_and_the_same_again_wears_it_no_lower_than_new() {
    let sim = farmer(4);
    let content = &*sim.content;
    let limit = Ql(800_000);
    let after = |last: Option<&str>, soil: u32, id: &str| {
        let plot = Plot {
            soil: Ql(soil * Ql::SCALE),
            last: last.map(|id| crop(&sim, id)),
            ..Plot::default()
        };
        let crop = crop(&sim, id);
        let order = rotation::order(content, plot.last, crop);
        (order, rotation::soil_after(content, &plot, crop, limit).0)
    };
    // To 80 from 30 the way is 50, down to 10 it is 20.
    assert_eq!(after(Some("oats"), 30, "bean"), (Order::Next, 370_000));
    assert_eq!(after(None, 30, "bean"), (Order::First, 330_000));
    assert_eq!(after(Some("bean"), 30, "flax"), (Order::Next, 325_000));
    assert_eq!(after(Some("bean"), 30, "oats"), (Order::Other, 300_000));
    assert_eq!(after(Some("oats"), 30, "rye"), (Order::Again, 280_000));
    assert_eq!(after(Some("bean"), 30, "bean"), (Order::Again, 292_000));
    assert_eq!(after(Some("flax"), 30, "flax"), (Order::Again, 274_000));
    // It ends at new soil, and at the limit.
    assert_eq!(after(Some("oats"), 10, "oats").1, 100_000);
    assert_eq!(after(Some("oats"), 80, "bean").1, 800_000);
    assert_eq!(
        after(Some("oats"), 90, "bean").1,
        900_000,
        "none is lost to the limit"
    );
}

#[test]
fn a_rotation_is_sown_in_turn_and_keeps_back_seed_of_each() {
    let mut sim = farmer(5);
    for id in ["oats", "bean", "flax"] {
        give(&mut sim, id, 4, 30);
    }
    rotate(&mut sim, 0, &["bean", "flax", "oats"]);
    let mut order = Vec::new();
    for n in 0..7 {
        order.extend(sown(&round(&mut sim)).into_iter().map(|(_, crop)| crop));
        if n == 2 {
            // From now on it lives by what it kept back.
            for id in ["oats", "bean", "flax"] {
                let item = item(&sim, id);
                let keys: Vec<_> = sim.world.bank.stacks_of(item).map(|(k, _)| k).collect();
                for key in keys {
                    sim.world.bank.take(key, u64::MAX);
                }
            }
        }
        pass(&mut sim, 2 * HOUR);
    }
    let turn = ["bean", "flax", "oats", "bean", "flax", "oats", "bean"];
    assert_eq!(order, turn.map(|id| crop(&sim, id)));
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, ..) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(back.world, sim.world);
    assert_eq!(back.hash(), sim.hash());
    // A step taken out gives its seed back; all taken out leaves it empty.
    let flax = held(&sim, "flax");
    let out = |step| {
        Command::Farm(FarmCmd::Step {
            plot: 0,
            step,
            crop: None,
        })
    };
    run(&mut sim, &out(1));
    assert_eq!(held(&sim, "flax"), flax + 2);
    assert_eq!(
        plot(&sim, 0).steps(),
        ["bean", "oats"].map(|id| crop(&sim, id))
    );
    run(&mut sim, &out(1));
    assert!(!plot(&sim, 0).rotates());
    run(&mut sim, &out(0));
    assert_eq!(plot(&sim, 0).plan, None);
    assert_eq!(sim.check(&out(0)), Err(Refusal::Unknown));
}

#[test]
fn what_is_out_of_season_has_the_best_of_its_family_sown_in_its_place() {
    let mut sim = farmer(6);
    rotate(&mut sim, 0, &["oats", "bean"]);
    rotate(&mut sim, 1, &["oats"]);
    pass(&mut sim, 2 * WEEK);
    let next = |sim: &Sim, at| farm::to_sow(&sim.content, &sim.world, &plot(sim, at)).unwrap();
    let of = |sim: &Sim, id| crop(sim, id);
    // With no seed of any it says what is planned, and what lacks.
    assert_eq!(next(&sim, 0), of(&sim, "oats"));
    give(&mut sim, "oats", 8, 30);
    assert_eq!(next(&sim, 0), of(&sim, "oats"), "better than nothing");
    give(&mut sim, "rye", 4, 30);
    assert_eq!(next(&sim, 0), of(&sim, "rye"));
    assert_eq!(next(&sim, 1), of(&sim, "oats"), "one alone is as chosen");
    let events = round(&mut sim);
    assert_eq!(sown(&events), [(0, of(&sim, "rye")), (1, of(&sim, "oats"))]);
    // The other step has no seed: the first again, never a stop.
    pass(&mut sim, 3 * HOUR);
    let events = round(&mut sim);
    assert_eq!(sown(&events).len(), 2);
    assert_eq!(sown(&events)[0], (0, of(&sim, "rye")));
    // In spring it is oats again, its rye back in the bank or kept.
    pass(&mut sim, 2 * WEEK);
    give(&mut sim, "oats", 8, 30);
    let events = round(&mut sim);
    assert_eq!(sown(&events)[0], (0, of(&sim, "oats")));
}

#[test]
fn a_field_dug_up_goes_on_with_its_rotation_and_no_seed_is_lost() {
    let mut sim = farmer(10);
    for id in ["oats", "bean", "flax"] {
        give(&mut sim, id, 4, 30);
    }
    rotate(&mut sim, 0, &["bean", "flax", "oats"]);
    // Once around, so that it keeps back seed of each.
    for _ in 0..3 {
        round(&mut sim);
        pass(&mut sim, 2 * HOUR);
    }
    round(&mut sim);
    let before = plot(&sim, 0);
    assert_eq!(before.stock.iter().flatten().count(), 2);
    let beans = held(&sim, "bean");
    let dig = Command::Farm(FarmCmd::DigUp { plot: 0 });
    run(&mut sim, &dig);
    let after = plot(&sim, 0);
    assert_eq!((after.row, after.stock), (before.row, before.stock));
    assert_eq!(held(&sim, "bean"), beans + 2);
    // What comes after it is sown, with the seed it kept.
    assert_eq!(sown(&round(&mut sim)), [(0, crop(&sim, "flax"))]);
    // Planned for the player, it stays so.
    run(&mut sim, &Command::Farm(FarmCmd::Auto { plot: 0 }));
    run(&mut sim, &dig);
    assert!(plot(&sim, 0).auto && plot(&sim, 0).rotates());
    assert_eq!(sown(&round(&mut sim)).len(), 1);
    // One crop alone was chosen for this once: the field is left empty.
    rotate(&mut sim, 0, &["oats"]);
    run(&mut sim, &dig);
    assert_eq!((plot(&sim, 0).plan, plot(&sim, 0).stock), (None, [None; 4]));
}

#[test]
fn a_planned_field_is_sown_with_whatever_there_is_seed_for() {
    // A young farmer's fall: beans, leaves and grains in season, no roots.
    let mut sim = farmer(11);
    pass(&mut sim, 2 * WEEK);
    run(&mut sim, &Command::Farm(FarmCmd::Auto { plot: 0 }));
    let next = |sim: &Sim| farm::to_sow(&sim.content, &sim.world, &plot(sim, 0));
    let none = next(&sim);
    assert!(
        none.is_some() && sown(&round(&mut sim)).is_empty(),
        "no seed"
    );
    // Only the beans of the plan are out of reach: whatever is held goes in.
    let mut only = plot(&sim, 0);
    let steps = [crop(&sim, "bean"), crop(&sim, "flax")];
    only.row = [Some(steps[0]), Some(steps[1]), None, None];
    (only.plan, only.turn) = (Some(steps[0]), 0);
    sim.world.farm.plots[0] = only;
    give(&mut sim, "oats", 4, 30);
    assert_eq!(
        next(&sim),
        Some(crop(&sim, "oats")),
        "out of season at worst"
    );
    give(&mut sim, "rye", 4, 30);
    assert_eq!(next(&sim), Some(crop(&sim, "rye")), "in season first");
    // The player's own rotation waits for the player's seed.
    sim.world.farm.plots[0].auto = false;
    assert_eq!(next(&sim), Some(steps[0]));
    sim.world.farm.plots[0].auto = true;
    let events = round(&mut sim);
    assert_eq!(sown(&events), [(0, crop(&sim, "rye"))]);
    // Planned with one crop, or none, it does the same.
    for row in [Some(steps[0]), None] {
        let own = &mut sim.world.farm.plots[0];
        (own.grows, own.row, own.plan) = (None, [None; 4], row);
        assert_eq!(next(&sim), Some(crop(&sim, "oats")));
    }
}

#[test]
fn a_new_field_is_planned_in_good_order_and_one_click_plans_any() {
    let mut sim = Sim::new(content(), 7);
    let fields = farm::plots(&sim.content, &sim.world).into_owned();
    let orders = |sim: &Sim, steps: &[CropId]| {
        let pairs = steps.windows(2);
        let next = |w: &&[CropId]| rotation::order(&sim.content, Some(w[0]), w[1]) == Order::Next;
        pairs.filter(next).count()
    };
    for field in fields.iter().filter(|p| !p.garden) {
        let steps = field.steps();
        assert_eq!(steps.len(), 3, "oats, beans and flax");
        assert!(orders(&sim, &steps) >= 1);
        let crops = &sim.content.crops;
        assert!(
            steps
                .iter()
                .all(|&c| crops.get(c).seasons.contains(&Season::Spring))
        );
    }
    assert!(fields.iter().all(|p| p.garden == p.plan.is_none()));
    rotate(&mut sim, 0, &["oats"]);
    pass(&mut sim, 2 * WEEK);
    let farming = farming(&sim);
    sim.world.skills[farming] = Pts::points(10);
    run(&mut sim, &Command::Farm(FarmCmd::Auto { plot: 0 }));
    let steps = plot(&sim, 0).steps();
    assert!(steps.contains(&crop(&sim, "rye")) && !steps.contains(&crop(&sim, "oats")));
    // It goes to every field, and never to a bed.
    run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
    let all = &sim.world.farm.plots;
    assert!(all.iter().all(|p| p.garden || p.steps() == steps));
    assert!(all.iter().all(|p| !p.garden || p.plan.is_none()));
    let bed = |cmd| Command::Farm(cmd);
    let hash = sim.hash();
    for refused in [
        bed(FarmCmd::Auto { plot: 3 }),
        bed(FarmCmd::Auto { plot: 99 }),
        bed(FarmCmd::RotateAll { plot: 99 }),
        bed(FarmCmd::Step {
            plot: 0,
            step: 9,
            crop: None,
        }),
        bed(FarmCmd::Step {
            plot: 0,
            step: 0,
            crop: Some(CropId(900)),
        }),
        bed(FarmCmd::Step {
            plot: 0,
            step: 0,
            crop: Some(crop(&sim, "mint")),
        }),
    ] {
        assert!(sim.apply(&refused).is_err(), "{refused:?}");
        assert_eq!(sim.hash(), hash, "{refused:?}");
    }
}

#[test]
fn a_rotation_changed_by_hand_goes_on_after_what_grows() {
    let mut sim = farmer(12);
    for id in ["oats", "bean", "flax", "rye"] {
        give(&mut sim, id, 40, 30);
    }
    let of = |sim: &Sim, id| crop(sim, id);
    let step = |sim: &Sim, step, id| {
        let crop = Some(crop(sim, id));
        Command::Farm(FarmCmd::Step {
            plot: 0,
            step,
            crop,
        })
    };
    // One crop alone grows; another is put after it, in no order of the wheel.
    rotate(&mut sim, 0, &["bean"]);
    round(&mut sim);
    let second = step(&sim, 1, "oats");
    run(&mut sim, &second);
    assert_eq!(
        plot(&sim, 0).plan,
        Some(of(&sim, "oats")),
        "not beans again"
    );
    // The one that comes next is changed: the new one comes next.
    let changed = step(&sim, 1, "rye");
    run(&mut sim, &changed);
    assert_eq!(plot(&sim, 0).plan, Some(of(&sim, "rye")));
    run(&mut sim, &second);
    pass(&mut sim, 2 * HOUR);
    assert_eq!(sown(&round(&mut sim)), [(0, of(&sim, "oats"))]);
    // After the last one the first is next.
    assert_eq!(plot(&sim, 0).plan, Some(of(&sim, "bean")));
}

#[test]
fn seed_that_goes_back_leaves_the_harvest_its_place_in_the_bank() {
    // Two crops of one family, neither of which the pantry keeps.
    let of_flax = r#"item: "flax", level: "1", grow: "30m", care: 1, seed: 2, gives: (10, 20), family: "leaf""#;
    let text = FARM.replace(
        r#"level: "1", grow: "30m", care: 1, seed: 2, gives: (10, 20), family: "bean""#,
        &of_flax.replace("flax", "log_birch"),
    );
    assert_ne!(text, FARM);
    let files = [("tiny.ron", TINY), ("farm.ron", text.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")));
    for free in [1, 2] {
        let mut sim = farmer(13);
        sim.content = Arc::clone(&content);
        give(&mut sim, "flax", 2, 30);
        rotate(&mut sim, 0, &["flax", "oats"]);
        round(&mut sim);
        // Seed of its family is kept from before.
        let old = (crop(&sim, "bean"), Ql(300_000));
        sim.world.farm.plots[0].stock[0] = Some(old);
        assert_eq!((held(&sim, "flax"), held(&sim, "log_birch")), (0, 0));
        sim.world.bank.slots = sim.world.bank.used(&content) + free;
        pass(&mut sim, 2 * HOUR);
        round(&mut sim);
        let bank = &sim.world.bank;
        assert!(bank.used(&content) <= bank.room(&content), "{free} free");
        assert!(held(&sim, "flax") > 0, "it is harvested");
        // It goes back only where there is a place for it too.
        let kept = plot(&sim, 0).stock.contains(&Some(old));
        assert_eq!(
            (kept, held(&sim, "log_birch")),
            (free == 1, 2 * u64::from(free - 1))
        );
    }
}

/// The steps the first `n` fields stand at, and what grows in them.
fn together(sim: &Sim, n: usize) -> Vec<(u8, Option<CropId>)> {
    let fields = sim.world.farm.plots.iter().take(n);
    fields.map(|p| (p.turn, p.grows.map(|g| g.crop))).collect()
}

/// Whether all of `all` are the same.
fn alike<T: PartialEq>(all: &[T]) -> bool {
    all.windows(2).all(|w| w[0] == w[1])
}

#[test]
fn a_rotation_given_to_every_field_goes_on_at_one_step_whatever_seed_there_is() {
    let row = ["oats", "bean", "flax"];
    // Seed of the next step for one field alone, of none, and for all.
    for beans in [2, 0, 6] {
        let mut sim = farmer(21);
        give(&mut sim, "oats", 12, 30);
        // One kind of grain in all, but each field's last crop is another.
        for (at, last) in [(0, "oats"), (1, "bean"), (2, "flax")] {
            sim.world.farm.plots[at].last = Some(crop(&sim, last));
        }
        rotate(&mut sim, 0, &row);
        run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
        let first = together(&sim, 3);
        assert!(alike(&first), "{beans} beans: {first:?}");
        give(&mut sim, "bean", beans, 30);
        for lap in 0..7 {
            let events = round(&mut sim);
            let stand = together(&sim, 3);
            let turns: Vec<u8> = stand.iter().map(|(turn, _)| *turn).collect();
            assert!(alike(&turns), "{beans} beans, lap {lap}: {stand:?}");
            assert_eq!(
                usize::from(turns[0]),
                (usize::from(first[0].0) + lap + 1) % 3
            );
            // What went in the place of beans is told of, field by field.
            let instead = events.iter().filter(|e| {
                matches!(e, Event::Farm(FarmEvent::Instead { planned, .. })
                    if *planned == crop(&sim, "bean"))
            });
            if lap == 0 {
                assert_eq!(instead.count(), 3 - usize::try_from(beans / 2).unwrap());
            }
            if beans == 6 && lap < 1 {
                assert!(alike(&stand), "{stand:?}");
            }
            pass(&mut sim, 3 * HOUR);
        }
        if beans == 6 {
            // Seed of the last one comes in: from then on all grow the same.
            give(&mut sim, "flax", 6, 30);
            for lap in 0..6 {
                round(&mut sim);
                let stand = together(&sim, 3);
                assert!(alike(&stand) || lap < 3, "lap {lap}: {stand:?}");
                pass(&mut sim, 3 * HOUR);
            }
        }
    }
}

#[test]
fn a_field_dug_up_waits_at_its_step_for_the_others_that_share_its_rotation() {
    let mut sim = farmer(22);
    for id in ["oats", "bean", "flax"] {
        give(&mut sim, id, 40, 30);
    }
    rotate(&mut sim, 0, &["bean", "flax", "oats"]);
    run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
    round(&mut sim);
    let before = together(&sim, 3);
    assert!(alike(&before));
    run(&mut sim, &Command::Farm(FarmCmd::DigUp { plot: 1 }));
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    let (back, ..) = save::from_text(sim.content.clone(), &text).unwrap();
    assert_eq!(back.world, sim.world);
    round(&mut sim);
    assert_eq!(together(&sim, 3), before);
    // Fields put out of step by an older version are set right by one click.
    sim.world.farm.plots[1].turn = 2;
    sim.world.farm.plots[1].plan = Some(crop(&sim, "oats"));
    let own = |sim: &Sim| (plot(sim, 0), plot(sim, 1));
    let (a, b) = own(&sim);
    assert!(rotation::shares(&a, &b) && !rotation::in_step(&a, &b, sim.world.now));
    run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
    let (a, b) = own(&sim);
    assert!(rotation::in_step(&a, &b, sim.world.now));
    assert_eq!(together(&sim, 3), before);
}

/// One rotation made by hand field by field is one schedule too.
#[test]
fn a_field_given_the_rotation_of_another_goes_on_with_it() {
    let mut sim = farmer(24);
    for id in ["oats", "bean", "flax"] {
        give(&mut sim, id, 60, 30);
    }
    for (at, last) in [(0, "oats"), (1, "bean"), (2, "flax")] {
        sim.world.farm.plots[at].last = Some(crop(&sim, last));
    }
    for field in 0..3 {
        rotate(&mut sim, field, &["oats", "bean", "flax"]);
    }
    for lap in 0..5 {
        round(&mut sim);
        assert!(alike(&together(&sim, 3)), "{lap}: {:?}", together(&sim, 3));
        pass(&mut sim, 3 * HOUR);
    }
}

/// A field made once all have one order has it too, at their step: whether they
/// grow, are ripe or are empty when it is made.
#[test]
fn a_new_field_joins_what_every_field_was_given() {
    let row = ["oats", "bean", "flax"];
    for (rounds, waits) in [(0, 0), (1, HOUR / 4), (1, 3 * HOUR), (2, HOUR / 4)] {
        let mut sim = farmer(26);
        for id in row {
            give(&mut sim, id, 80, 30);
        }
        sim.world.coins = Coins(1_000_000_000);
        give(&mut sim, "plank_birch", 6, 30);
        give(&mut sim, "shard", 2, 30);
        rotate(&mut sim, 0, &row);
        run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
        for lap in 0..rounds {
            if lap > 0 {
                pass(&mut sim, 3 * HOUR);
            }
            round(&mut sim);
        }
        pass(&mut sim, waits);
        run(&mut sim, &Command::Farm(FarmCmd::Clear { garden: false }));
        let (own, new) = (plot(&sim, 0), new_field(&sim));
        assert!(rotation::shares(&own, &new), "{new:?}");
        for lap in 0..5 {
            round(&mut sim);
            let (own, new) = (plot(&sim, 0), new_field(&sim));
            let grows = |p: &Plot| p.grows.map(|g| (g.crop, g.step));
            assert_eq!(grows(&own), grows(&new), "{rounds}, {waits}, lap {lap}");
            assert!(rotation::in_step(&own, &new, sim.world.now));
            pass(&mut sim, 3 * HOUR);
        }
    }
    // One crop for all, too.
    let mut sim = farmer(27);
    sim.world.coins = Coins(1_000_000_000);
    give(&mut sim, "plank_birch", 6, 30);
    give(&mut sim, "shard", 2, 30);
    let clear = Command::Farm(FarmCmd::Clear { garden: false });
    let mut apart = sim.clone();
    let oats = crop(&sim, "oats");
    run(&mut sim, &Command::Farm(FarmCmd::PlanAll { crop: oats }));
    run(&mut sim, &clear);
    let new = new_field(&sim);
    assert_eq!(
        (new.auto, new.plan, new.rotates()),
        (false, Some(oats), false)
    );
    // Not given to all: it is planned for the player, as every new field is.
    rotate(&mut apart, 0, &row);
    run(&mut apart, &clear);
    assert!(new_field(&apart).auto);
}

/// Whatever stands in each field as a rotation is given, by one click or field
/// by field, or as a field is made: once what grows is in, all are sown alike.
#[test]
fn fields_that_share_a_rotation_are_sown_alike_whatever_stood_in_them() {
    let row = ["oats", "bean", "flax"];
    // What each of three fields holds: nothing, or a crop still growing, which
    // may be one the rotation has not.
    let kinds = [None, Some("oats"), Some("flax"), Some("rye")];
    for case in 0..64 {
        let holds = [kinds[case % 4], kinds[case / 4 % 4], kinds[case / 16]];
        for way in ["all", "each", "made"] {
            let mut sim = farmer(28);
            for id in row {
                give(&mut sim, id, 200, 30);
            }
            sim.world.coins = Coins(1_000_000_000);
            give(&mut sim, "plank_birch", 6, 30);
            give(&mut sim, "shard", 2, 30);
            pass(&mut sim, HOUR);
            let now = sim.world.now;
            for (at, held) in holds.iter().enumerate() {
                let id = held.map(|id| crop(&sim, id));
                sim.world.farm.plots[at].grows = id.map(|crop| farm::Growing {
                    crop,
                    sown: now,
                    ripe: Steps(now.0 + u64::from(HOUR)),
                    off: false,
                    cared: 0,
                    ql: Ql(300_000),
                    picked: 0,
                    told: false,
                    step: None,
                });
            }
            rotate(&mut sim, 0, &row);
            if way == "each" {
                rotate(&mut sim, 1, &row);
                rotate(&mut sim, 2, &row);
            } else {
                run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
            }
            if way == "made" {
                run(&mut sim, &Command::Farm(FarmCmd::Clear { garden: false }));
            }
            if holds.contains(&None) || way == "made" {
                round(&mut sim);
            }
            for lap in 0..4 {
                pass(&mut sim, 3 * HOUR);
                round(&mut sim);
                let fields = sim.world.farm.plots.iter().filter(|p| !p.garden);
                let fields = fields.map(|p| (p.turn, p.grows.map(|g| g.crop)));
                let fields: Vec<_> = fields.collect();
                assert!(alike(&fields), "{holds:?} {way}, lap {lap}: {fields:?}");
            }
        }
    }
}

/// The field made last.
fn new_field(sim: &Sim) -> Plot {
    let mut fields = sim.world.farm.plots.iter().filter(|p| !p.garden);
    known(fields.next_back().copied(), "field")
}

/// Fields that drifted apart in an older version, which noted no step on what
/// grew, are at one step once the save is loaded; those of this one stay as they
/// are, in the middle of a round too.
#[test]
fn fields_an_older_save_has_out_of_step_go_on_together() {
    let mut sim = farmer(25);
    for id in ["oats", "bean", "flax"] {
        give(&mut sim, id, 60, 30);
    }
    rotate(&mut sim, 0, &["oats", "bean", "flax"]);
    run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
    round(&mut sim);
    let load = |sim: &Sim| {
        let made = Made::new("tests", ContentHash(sim.content.fingerprint));
        let text = save::to_text(sim, &made, &save::SaveMeta::default());
        save::from_text(sim.content.clone(), &text).unwrap().0
    };
    let next = |sim: &Sim| -> Vec<Option<CropId>> {
        let fields = sim.world.farm.plots.iter().take(3);
        fields.map(|p| p.plan).collect()
    };
    let drift = |sim: &mut Sim| {
        for (at, id) in [(1, "flax"), (2, "oats")] {
            let id = crop(sim, id);
            let field = &mut sim.world.farm.plots[at];
            field.turn =
                u8::try_from(field.steps().iter().position(|c| *c == id).unwrap()).unwrap();
            field.plan = Some(id);
        }
    };
    drift(&mut sim);
    assert_eq!(load(&sim).world, sim.world, "a round under way");
    for field in &mut sim.world.farm.plots {
        if let Some(grows) = &mut field.grows {
            grows.step = None;
        }
    }
    drift(&mut sim);
    assert!(!alike(&next(&sim)));
    let mut sim = load(&sim);
    assert!(alike(&next(&sim)), "{:?}", next(&sim));
    for lap in 0..4 {
        pass(&mut sim, 3 * HOUR);
        round(&mut sim);
        assert!(alike(&together(&sim, 3)), "{lap}: {:?}", together(&sim, 3));
    }
}

#[test]
fn what_seed_a_rotation_lacks_is_counted_for_every_field_that_shares_it() {
    let mut sim = farmer(23);
    let of = |sim: &Sim, id| crop(sim, id);
    rotate(&mut sim, 0, &["bean", "flax", "oats"]);
    let short = |sim: &Sim, due| rotation::short(&sim.content, &sim.world, &plot(sim, 0), due);
    let all = |sim: &Sim, n: u64| {
        vec![
            (of(sim, "bean"), 2 * n),
            (of(sim, "flax"), 2 * n),
            (of(sim, "oats"), 4 * n),
        ]
    };
    assert_eq!(short(&sim, false), all(&sim, 1), "one field");
    run(&mut sim, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
    assert_eq!(short(&sim, false), all(&sim, 3), "three");
    assert_eq!(short(&sim, true), all(&sim, 3)[..1]);
    // A stack too small for a sowing is none.
    give(&mut sim, "bean", 3, 30);
    assert_eq!(short(&sim, true), [(of(&sim, "bean"), 4)]);
    give(&mut sim, "bean", 3, 30);
    assert_eq!(short(&sim, true), []);
}

#[test]
fn a_save_from_before_starts_in_spring_with_the_soil_it_had() {
    let mut sim = farmer(8);
    give(&mut sim, "oats", 8, 30);
    rotate(&mut sim, 0, &["oats"]);
    round(&mut sim);
    pass(&mut sim, 5 * WEEK + 3 * DAY);
    round(&mut sim);
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = save::to_text(&sim, &made, &save::SaveMeta::default());
    // As it was written before there were seasons.
    let cut = |text: &str, from: &str| {
        let at = text.find(from).unwrap_or_else(|| panic!("no {from}"));
        let end = at + text[at..].find([',', ')']).unwrap();
        let rest = text[end..].trim_start_matches(',');
        format!("{}{rest}", &text[..at])
    };
    let old = cut(&cut(&text, "date:"), "turns:");
    let (mut back, ..) = save::from_text(sim.content.clone(), &old).unwrap();
    assert_eq!(season(&back), Season::Spring);
    let left = farm::seasons::season_left(&back.content, &back.world);
    assert_eq!(left, Steps(WEEK.into()));
    assert_eq!(back.world.farm.plots, sim.world.farm.plots);
    assert_eq!(turned(&pass(&mut back, DAY)), []);
}

#[test]
fn sowing_and_digging_up_again_gains_nothing() {
    let mut sim = farmer(9);
    for id in ["oats", "bean", "flax", "rye"] {
        give(&mut sim, id, 8, 30);
    }
    let all = ["oats", "bean", "flax", "rye"];
    let units = |sim: &Sim| all.map(|id| held(sim, id));
    let (before, coins, soil) = (units(&sim), sim.world.coins, plot(&sim, 0).soil);
    let quality = |sim: &Sim| {
        let stacks = all.iter().flat_map(|id| {
            let all: Vec<_> = sim.world.bank.stacks_of(item(sim, id)).collect();
            all.into_iter().map(|(_, s)| s.ql()).collect::<Vec<_>>()
        });
        stacks.max()
    };
    let best = quality(&sim);
    for n in 0..24 {
        rotate(&mut sim, 0, &["bean", "flax", "oats"]);
        round(&mut sim);
        assert!(plot(&sim, 0).grows.is_some());
        pass(&mut sim, if n % 3 == 0 { 2 * DAY } else { 60 });
        run(&mut sim, &Command::Farm(FarmCmd::DigUp { plot: 0 }));
        assert_eq!(plot(&sim, 0).steps().len(), 3, "it keeps its rotation");
    }
    assert_eq!((units(&sim), sim.world.coins), (before, coins));
    assert_eq!((plot(&sim, 0).soil, plot(&sim, 0).last), (soil, None));
    assert_eq!(quality(&sim), best);
}

const MINUTE: u32 = 60 * 60;

/// Works the fields without end from `seed` and puts a crop at a step of a
/// field's rotation every eight hours: (field, step, crop) each. Looks at every
/// minute of it. A field is empty between its harvest and its next sowing, which
/// is one job of a few seconds, so an empty one must have its sowing due and
/// must not have been empty for all of the minute before.
fn works_on(seed: u64, rows: &[(u8, u8, u16)]) -> Result<(), TestCaseError> {
    let mut sim = farmer(seed);
    for id in ["oats", "bean", "flax", "rye"] {
        give(&mut sim, id, 40, 25);
    }
    let fields = start(&sim, Until::Forever);
    run(&mut sim, &fields);
    let mut waited = vec![false; sim.world.farm.plots.len()];
    for &(plot, step, crop) in rows {
        let crop = Some(CropId(crop));
        let _ = sim.apply(&Command::Farm(FarmCmd::Step { plot, step, crop }));
        for minute in 0..DAY / 3 / MINUTE {
            let events = pass(&mut sim, MINUTE);
            let action = sim.world.activity.action();
            let action = action.ok_or_else(|| TestCaseError::fail("the work ended"))?;
            let limit = rules::improve::limit(&sim.content, &sim.world, action);
            let plots = (0u8..).zip(&sim.world.farm.plots);
            for ((at, own), waited) in plots.zip(&mut waited) {
                prop_assert!((Ql(100_000)..=limit).contains(&own.soil));
                let empty = !own.garden && own.plan.is_some() && own.grows.is_none();
                if empty {
                    let due = farm::wants(&sim.content, &sim.world, own);
                    prop_assert_eq!(due, Ok(Some(farm::Do::Sow)), "field {}", at);
                }
                let sown = |e: &Event| matches!(e, Event::Farm(FarmEvent::Sown { plot, .. }) if *plot == at);
                prop_assert!(
                    !(*waited && empty) || events.iter().any(sown),
                    "field {} stood empty for all of minute {}",
                    at,
                    minute
                );
                *waited = empty;
            }
        }
    }
    Ok(())
}

/// The input that found a field between its harvest and its sowing (ticket 0701):
/// eight hours after the last row it is harvested, and four seconds later sown.
#[test]
fn a_field_just_harvested_is_sown_next() {
    let rows = [
        (0, 2, 0),
        (2, 0, 1),
        (2, 2, 0),
        (2, 3, 2),
        (0, 1, 3),
        (2, 3, 2),
        (2, 0, 3),
        (0, 2, 2),
        (0, 2, 1),
        (1, 2, 0),
    ];
    works_on(3_149_396_801_586_687_666, &rows).unwrap_or_else(|e| panic!("{e}"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]

    /// A whole year on the farm, or two days of work day and night over the end
    /// of a season, live in one go, cut anywhere, and away.
    #[test]
    fn a_year_is_the_same_live_away_and_however_it_is_split(
        seed in any::<u64>(),
        forever in any::<bool>(),
        offset in 1u32..2 * DAY,
        cuts in proptest::collection::vec(1u32..=3 * DAY, 1..8),
    ) {
        let mut whole = farmer(seed);
        for id in ["oats", "bean", "flax", "rye", "mint"] {
            give(&mut whole, id, 60, 25);
        }
        rotate(&mut whole, 0, &["bean", "flax", "oats"]);
        run(&mut whole, &Command::Farm(FarmCmd::RotateAll { plot: 0 }));
        rotate(&mut whole, 2, &["oats"]);
        let days = if forever { 2 } else { 28 };
        pass(&mut whole, WEEK - offset);
        round(&mut whole);
        if forever {
            let fields = start(&whole, Until::Forever);
            run(&mut whole, &fields);
        }
        let (mut split, mut away) = (whole.clone(), whole.clone());
        let half = DAY / 2;
        let mut cuts = cuts.into_iter().cycle();
        // A half day at a time, what the cap credits at once.
        for _ in 0..2 * days {
            pass(&mut whole, half);
            run(&mut away, &Command::Away { seconds: 12 * 3_600 });
            while away.world.away.is_some() {
                run(&mut away, &Command::CatchUp { steps: 777_777 });
            }
        }
        let mut left = days * DAY;
        while left > 0 {
            let n = cuts.next().unwrap_or(left).min(left);
            pass(&mut split, n);
            left -= n;
        }
        prop_assert_eq!(&split.world, &whole.world);
        prop_assert_eq!(&away.world, &whole.world);
        prop_assert_eq!(whole.world.farm.year.turns, (WEEK - offset + days * DAY) / WEEK);
    }

    /// Whatever is planned, no field gets worse than new or better than the
    /// skill allows, and none stands empty while there is seed for it but for
    /// the moment it takes to sow it.
    #[test]
    fn soil_stays_within_its_bounds_and_work_never_stops(
        seed in any::<u64>(),
        rows in proptest::collection::vec((0u8..3, 0u8..4, 0u16..6), 1..12),
    ) {
        works_on(seed, &rows)?;
    }
}
