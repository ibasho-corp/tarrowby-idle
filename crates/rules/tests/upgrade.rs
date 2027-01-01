//! Upgrading (`docs/architecture.md` §9.6, tickets 0220 and 0231) on
//! `fixtures::with_upgrade()`, whose saw is trimmed with a saw and patched
//! with a log, and brought back to its best with planks: the numbers worked
//! by hand, a pass, what stops one, a worn thing brought back by hand and as
//! the character works, and the properties that hold whatever is done.

use proptest::prelude::*;
use rules::allow::{Allow, Taker};
use rules::combat::FightCmd;
use rules::content::Content;
use rules::content::ContentFile;
use rules::content::fixtures::{TINY, UPGRADE, dear, with_upgrade};
use rules::improve::{self, Stuff, finished, part};
use rules::save::{SaveMeta, from_text, to_text};
use rules::settings::SettingCmd;
use rules::state::{Activity, Instance, Pass, Pick, Rarity, StackKey, Until};
use rules::units::Band;
use rules::{
    ActionId, AreaId, Command, Event, InstanceId, ItemId, Pts, Ql, Refusal, Sim, Sink, StopReason,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    there(sim.content.actions.names.get(name))
}

fn item(sim: &Sim, name: &str) -> ItemId {
    there(sim.content.items.names.get(name))
}

/// The start part's things: a hatchet, then a saw.
const HATCHET: InstanceId = InstanceId(0);
const SAW: InstanceId = InstanceId(1);

/// A carpenter of `skill` with a QL 20 saw, and `logs` logs and `planks`
/// planks of QL 20.
fn carpenter(seed: u64, skill: u32, logs: u64, planks: u64) -> Sim {
    let mut sim = Sim::new(with_upgrade(), seed);
    let (carpentry, _) = there(sim.content.skills.find("carpentry"));
    sim.world.skills[usize::from(carpentry.0)] = Pts::points(skill);
    for (name, n) in [("log_birch", logs), ("plank_birch", planks)] {
        let id = item(&sim, name);
        if n > 0 {
            sim.world.bank.put(id, Rarity::Common, n, ql(20));
        }
    }
    sim
}

/// The number the thing `id` of the start has now: with nothing to remember it is
/// counted, and taken out again under a new one. There is one saw and one hatchet.
fn now(sim: &Sim, id: InstanceId) -> InstanceId {
    let singles = &sim.world.bank.instances;
    let name = match id {
        HATCHET => "hatchet",
        SAW => "saw",
        _ => return id,
    };
    if singles.contains_key(&id) {
        return id;
    }
    the(sim, name)
}

/// The number of the only `name`.
fn the(sim: &Sim, name: &str) -> InstanceId {
    let mut all = sim.world.bank.instances.of_with(item(sim, name));
    let (now, _, n) = there(all.next());
    assert!(n == 1 && all.next().is_none(), "one {name}");
    now
}

fn held(sim: &Sim, id: InstanceId) -> &Instance {
    there(sim.world.bank.instances.get(&now(sim, id)))
}

/// Wears `id` down to `to`: its best stays.
fn worn(sim: &mut Sim, id: InstanceId, to: Ql) {
    let id = now(sim, id);
    let id = sim.world.own(id);
    there(sim.world.bank.instances.get_mut(&id)).ql = to;
}

fn count(sim: &Sim, name: &str) -> u64 {
    sim.world.bank.count(StackKey::common(item(sim, name)))
}

fn upgrade(sim: &Sim, id: InstanceId, until: Until) -> Command {
    Command::Start {
        action: action(sim, "improve_wood"),
        target: Some(now(sim, id)),
        until,
    }
}

/// Brings `id` back to its best and no more.
fn restore(sim: &Sim, id: InstanceId) -> Command {
    upgrade(sim, id, Until::QlAtLeast(held(sim, id).best))
}

/// Keeps every event.
#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All::default();
    done(sim.apply_to(&Command::Advance { steps }, &mut all));
    all.0
}

/// One attempt of the work under way.
fn attempt(sim: &mut Sim) -> Vec<Event> {
    let Activity::Working(work) = &sim.world.activity else {
        panic!("not working");
    };
    let steps = work.timer.remaining();
    advance(sim, steps)
}

fn worked(events: &[Event]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::Completed { success: true, .. }))
}

fn stopped(events: &[Event]) -> Option<StopReason> {
    events.iter().find_map(|e| match e {
        Event::Stopped { why } => Some(why.clone()),
        _ => None,
    })
}

fn saved(sim: &Sim) -> String {
    to_text(sim, &Made::new("t", ContentHash(0)), &SaveMeta::default())
}

/// The world of save `text` on `sim`'s content.
fn loaded(text: &str, sim: &Sim) -> Sim {
    done(from_text(sim.content.clone(), text)).0
}

const AN_HOUR: u32 = 60 * 60 * 60;

#[test]
fn a_part_and_a_pass_by_hand() {
    let content = with_upgrade();
    let core = &content.tuning.core;
    // Gain at QL 20: 4 - 2 x 0.2 = 3.6. Room of 5 below the limit: 0.75.
    // A saw 10 better: x1.1. Over two steps: 3.6 x 0.75 x 1.1 / 2.
    assert_eq!(part(core, ql(20), ql(25), ql(30), 2), Ql(14_850));
    // Room is whole from 10 below; a material 25 worse: x0.75.
    assert_eq!(part(core, ql(40), ql(90), ql(15), 2), Ql(12_000));
    // Two parts of 1.485, and a clean pass half as much again.
    let gained = Ql(29_700);
    assert_eq!(finished(core, ql(20), ql(25), gained, false), Ql(229_700));
    assert_eq!(finished(core, ql(20), ql(25), gained, true), Ql(244_550));
    // Never past the limit, and never down to it.
    assert_eq!(finished(core, ql(23), ql(25), gained, false), ql(25));
    assert_eq!(finished(core, ql(30), ql(25), gained, true), ql(30));
}

#[test]
fn the_plan_says_the_step_the_limit_and_the_part() {
    let mut sim = carpenter(1, 10, 1, 0);
    let improve = action(&sim, "improve_wood");
    let plan = sim.plan(improve, Some(now(&sim, SAW))).expect("a plan");
    assert_eq!(plan.missing, []);
    let up = plan.upgrade.expect("an upgrade");
    // Skill 10, its parent 1 / 10 and nothing of the saw's: 20 + 0.8 x 10.1.
    assert_eq!(up.limit, Ql(280_800));
    assert_eq!(improve::limit(&sim.content, &sim.world, improve), up.limit);
    assert_eq!((up.at, up.of, plan.tool), (0, 2, Some(SAW)));
    // Difficulty is the thing's quality, and 5 for its oak.
    assert_eq!(plan.difficulty, Pts::points(25));
    assert_eq!(plan.margin, plan.eff.diff(Pts::points(25)));
    // A better tool changes the part, never the limit.
    let better = item(&sim, "crude_saw");
    let content = sim.content.clone();
    sim.world.grant(&content, better, 1, ql(80));
    let with = sim
        .plan(improve, Some(now(&sim, SAW)))
        .unwrap()
        .upgrade
        .unwrap();
    assert_eq!(with.limit, up.limit);
    assert!(with.part > up.part);
}

#[test]
fn a_pass_goes_step_by_step_and_the_quality_rises_once() {
    let (mut clean, mut missed) = (0, 0);
    for seed in 0..60 {
        let mut sim = carpenter(seed, 20, 3, 0);
        sim.apply(&upgrade(&sim, SAW, Until::Count(2))).unwrap();
        let mut gained = 0;
        let mut good = true;
        for step in 0..2u8 {
            let plan = sim
                .plan(action(&sim, "improve_wood"), Some(now(&sim, SAW)))
                .expect("a plan");
            let up = plan.upgrade.expect("an upgrade");
            assert_eq!((up.at, held(&sim, SAW).ql), (step, ql(20)));
            let (logs, used_for) = (count(&sim, "log_birch"), held(&sim, SAW).used);
            let events = attempt(&mut sim);
            let used = logs - count(&sim, "log_birch");
            assert_eq!(used, u64::from(step), "a material goes, hit or miss");
            assert_eq!(held(&sim, SAW).used > used_for, step == 0, "a tool wears");
            if worked(&events) {
                gained += up.part.0;
            } else {
                good = false;
            }
            if step == 0 {
                assert_eq!(held(&sim, SAW).pass.at, 1);
                assert!(!events.iter().any(|e| matches!(e, Event::Improved { .. })));
                assert!(sim.world.records.upgraded.is_empty());
                continue;
            }
            let core = &sim.content.tuning.core;
            let now = finished(core, ql(20), up.limit, Ql(gained), good);
            assert_eq!(held(&sim, SAW).ql, now);
            assert_eq!(held(&sim, SAW).pass, Pass::default());
            let kind = held(&sim, SAW).item;
            assert_eq!(sim.world.records.upgraded, [(kind, now)].into());
            assert!(events.contains(&Event::Improved {
                instance: SAW,
                item: held(&sim, SAW).item,
                from: ql(20),
                ql: now,
                clean: good,
            }));
            clean += u32::from(good);
            missed += u32::from(!good);
        }
    }
    assert!(clean > 5 && missed > 5, "{clean} clean, {missed} not");
}

#[test]
fn a_pass_waits_on_the_thing_also_in_a_save() {
    let mut sim = carpenter(3, 20, 3, 0);
    sim.apply(&upgrade(&sim, SAW, Until::Forever)).unwrap();
    attempt(&mut sim);
    let pass = held(&sim, SAW).pass;
    assert_eq!(pass.at, 1);
    sim.apply(&Command::Stop).unwrap();
    let text = saved(&sim);
    let back = loaded(&text, &sim);
    assert_eq!(back.hash(), sim.hash());
    let up = back
        .plan(action(&back, "improve_wood"), Some(now(&back, SAW)))
        .unwrap();
    assert_eq!(up.upgrade.unwrap().at, 1);
    // One of a profile that lost its steps since starts over.
    let moved = text.replace("at: 1,", "at: 2,").replace("at:1,", "at:2,");
    assert_ne!(moved, text);
    assert_eq!(held(&loaded(&moved, &sim), SAW).pass, Pass::default());
}

#[test]
fn it_stops_for_a_reason_it_names() {
    let run = |mut sim: Sim, until| {
        sim.apply(&upgrade(&sim, SAW, until)).unwrap();
        let events = advance(&mut sim, AN_HOUR);
        (stopped(&events), sim)
    };
    let (why, sim) = run(carpenter(1, 40, 200, 900), Until::QlAtLeast(ql(30)));
    assert_eq!(why, Some(StopReason::UntilMet));
    assert!(held(&sim, SAW).ql >= ql(30) && held(&sim, SAW).pass.is_none());
    // Beyond the skill: 20 + 0.8 x 5.1 is about 24.
    let (why, sim) = run(carpenter(1, 5, 900, 900), Until::QlAtLeast(ql(90)));
    let at_limit = StopReason::Rule(improve::STOPPED_AT_LIMIT.into());
    assert_eq!(why, Some(at_limit));
    assert!(held(&sim, SAW).ql < ql(40), "{:?}", held(&sim, SAW).ql);
    let (why, sim) = run(carpenter(1, 40, 2, 9), Until::Forever);
    let log = sim.content.tags.get("log").unwrap();
    assert_eq!(why, Some(StopReason::OutOfAny(log)));
    // The pass waits where it stopped.
    assert_eq!(held(&sim, SAW).pass.at, 1);
    // With no end it goes on at the limit, which rises with the skill.
    let (why, sim) = run(carpenter(1, 5, 900, 900), Until::Forever);
    assert_eq!(why, None);
    assert!(matches!(sim.world.activity, Activity::Working(_)));
    // A quality it has already: nothing starts.
    let mut sim = carpenter(1, 5, 9, 0);
    let events = sim.apply(&upgrade(&sim, SAW, Until::QlAtLeast(ql(20))));
    let why = StopReason::UntilMet;
    assert_eq!(events, Ok(vec![Event::Stopped { why }]));
}

#[test]
fn an_upgrade_and_its_forecast_use_the_quality_picked() {
    let mut sim = carpenter(4, 60, 0, 0);
    for q in [10, 90] {
        for name in ["log_birch", "plank_birch"] {
            let id = item(&sim, name);
            sim.world.bank.put(id, Rarity::Common, 2, ql(q));
        }
    }
    let action = action(&sim, "improve_wood");
    let of = |sim: &Sim| {
        let steps = improve::steps(sim, action, Some(now(sim, SAW)));
        let taken: Vec<Ql> = steps.iter().flat_map(|p| &p.takes).map(|t| t.ql).collect();
        let forecast = there(improve::forecast(
            sim,
            action,
            Some(now(sim, SAW)),
            Until::Forever,
        ));
        (taken, forecast)
    };
    let (best, all) = of(&sim);
    assert!(!best.is_empty() && best.iter().all(|q| *q == ql(90)));
    for (pick, q) in [(Pick::Worst, 10), (Pick::Only(Band(4)), 90)] {
        let cmd = Command::Setting(SettingCmd::Pick { action, pick });
        done(sim.apply(&cmd));
        let (taken, forecast) = of(&sim);
        assert!(taken.iter().all(|t| *t == ql(q)), "{pick:?}");
        if pick != Pick::Worst {
            assert!(forecast.steps < all.steps, "half the wood: {forecast:?}");
            assert!(forecast.runs_out.is_some());
        }
    }
}

#[test]
fn what_cant_be_upgraded_says_why_and_changes_nothing() {
    let mut sim = carpenter(1, 10, 5, 0);
    let content = sim.content.clone();
    let crude = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item(&sim, "crude_saw"), 1, ql(5));
    let no_target = Command::Start {
        action: action(&sim, "improve_wood"),
        target: None,
        until: Until::Forever,
    };
    let refused = |sim: &mut Sim, command: &Command, why: Refusal| {
        let hash = sim.hash();
        assert_eq!(sim.apply(command), Err(why), "{command:?}");
        assert_eq!(sim.hash(), hash);
    };
    refused(&mut sim, &no_target, Refusal::NoTarget);
    // At its best a crude one gets no better, and an axe is no carpenter's.
    let not = Refusal::Rule(improve::REFUSED_NOT_UPGRADABLE);
    for id in [crude, HATCHET] {
        let command = upgrade(&sim, id, Until::Forever);
        refused(&mut sim, &command, not.clone());
    }
    worn(&mut sim, SAW, ql(12));
    let plank = there(sim.content.tags.get("plank"));
    let again = upgrade(&sim, SAW, Until::Forever);
    refused(&mut sim, &again, Refusal::NoneOf(plank));
    let good = there(sim.world.bank.instances.get_mut(&SAW));
    (good.ql, good.best) = (ql(29), ql(29));
    refused(&mut sim, &again, Refusal::Rule(improve::REFUSED_AT_LIMIT));
}

/// The content whose upgrades ask for `level` in carpentry.
fn asking(level: u32) -> std::sync::Arc<Content> {
    let asks = format!(r#"base_gain: "0.06", requires: [Skill("carpentry", "{level}")]),"#);
    let up = UPGRADE.replace(r#"base_gain: "0.06"),"#, &asks);
    assert_ne!(up, UPGRADE);
    let files = [("tiny", TINY), ("up", up.as_str())];
    let files = files.map(|(path, text)| ContentFile { path, text });
    std::sync::Arc::new(done(Content::build(&files)))
}

#[test]
fn a_worn_thing_gets_back_to_its_best_with_no_skill_and_never_past_it() {
    let mut sim = Sim::new(asking(50), 1);
    let (birch, oak) = (item(&sim, "plank_birch"), item(&sim, "plank_oak"));
    sim.world.bank.put(birch, Rarity::Common, 9, ql(20));
    sim.world.bank.put(oak, Rarity::Common, 9, ql(80));
    worn(&mut sim, SAW, ql(8));
    let plan = done(sim.plan(action(&sim, "improve_wood"), Some(now(&sim, SAW))));
    assert_eq!((plan.chance, plan.steps), (rules::units::Chance::ONE, 360));
    done(sim.apply(&restore(&sim, SAW)));
    // Five, five and two: a plank and six seconds each, the plainest first.
    for (n, now) in [(1, 13), (2, 18), (3, 20)] {
        let events = attempt(&mut sim);
        assert!(worked(&events));
        assert_eq!(held(&sim, SAW).ql, ql(now));
        assert_eq!(count(&sim, "plank_birch"), 9 - n);
        let why = (n == 3).then_some(StopReason::UntilMet);
        assert_eq!(stopped(&events), why);
    }
    assert_eq!((count(&sim, "plank_oak"), sim.world.now.0), (9, 3 * 360));
    // From there on it is upgrading, which asks for the skill.
    let more = upgrade(&sim, SAW, Until::QlAtLeast(ql(25)));
    assert!(matches!(sim.apply(&more), Err(Refusal::Locked(_))));
    worn(&mut sim, SAW, ql(19));
    let more = upgrade(&sim, SAW, Until::QlAtLeast(ql(25)));
    done(sim.apply(&more));
    let events = attempt(&mut sim);
    assert_eq!(held(&sim, SAW).ql, ql(20));
    assert!(matches!(stopped(&events), Some(StopReason::Rule(_))));
    let improve = action(&sim, "improve_wood");
    assert_eq!(sim.world.familiarity.get(&improve), None, "no practice");
    assert!(sim.world.records.upgraded.is_empty(), "only brought back");
}

#[test]
fn a_worn_thing_is_caught_up_first_then_upgraded_in_one_go() {
    let mut sim = carpenter(2, 40, 90, 90);
    let there_is = |sim: &Sim| held(sim, SAW).clone();
    worn(&mut sim, SAW, ql(11));
    let until = Until::QlAtLeast(ql(24));
    let said = there(improve::forecast(
        &sim,
        action(&sim, "improve_wood"),
        Some(SAW),
        until,
    ));
    assert_eq!(said.restores, 2);
    assert!(said.passes > 0 && said.reaches >= ql(24), "{said:?}");
    let plank = there(sim.content.tags.get("plank"));
    assert!(said.uses.contains(&(Stuff::Kind(plank), 2)), "{said:?}");
    done(sim.apply(&upgrade(&sim, SAW, until)));
    let mut best = there_is(&sim).best;
    let mut events = Vec::new();
    while !sim.world.activity.is_idle() {
        events.extend(attempt(&mut sim));
        let now = there_is(&sim);
        assert!(now.best >= best && now.ql <= now.best);
        best = now.best;
    }
    assert!(there_is(&sim).ql >= ql(24));
    assert_eq!(stopped(&events), Some(StopReason::UntilMet));
    // Worn or sold later, it was brought there; a plainer one lowers nothing.
    let saw = there_is(&sim).item;
    assert_eq!(sim.world.records.upgraded, [(saw, best)].into());
    assert_eq!(loaded(&saved(&sim), &sim).world.records, sim.world.records);
    // Every pass started from its best.
    for event in &events {
        if let Event::Improved { from, .. } = event {
            assert!(*from >= ql(20), "{event:?}");
        }
    }
}

#[test]
fn a_saw_that_trims_itself_goes_on_with_nothing_to_bring_it_back_with() {
    let mut sim = carpenter(1, 40, 9_000, 0);
    done(sim.apply(&upgrade(&sim, SAW, Until::Forever)));
    let events = advance(&mut sim, AN_HOUR / 2);
    assert_eq!(stopped(&events), None);
    assert!(held(&sim, SAW).best > ql(25), "{:?}", held(&sim, SAW));
}

#[test]
fn a_crude_thing_gets_back_to_its_best_and_stops_there() {
    let mut sim = carpenter(1, 1, 0, 9);
    let content = sim.content.clone();
    let crude = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item(&sim, "crude_saw"), 1, ql(5));
    worn(&mut sim, crude, ql(3));
    done(sim.apply(&upgrade(&sim, crude, Until::Forever)));
    let events = attempt(&mut sim);
    assert_eq!(stopped(&events), Some(StopReason::UntilMet));
    let crude = the(&sim, "crude_saw");
    assert_eq!(held(&sim, crude).ql, ql(5));
    let improve = action(&sim, "improve_wood");
    let said = there(improve::forecast(
        &sim,
        improve,
        Some(crude),
        Until::Forever,
    ));
    assert_eq!((said.passes, said.reaches), (0, ql(5)));
}

/// Starts bringing the saw back, in the middle of `first`.
fn restore_during(sim: &mut Sim, first: &Command) {
    done(sim.apply(first));
    advance(sim, 100);
    worn(sim, SAW, ql(11));
    done(sim.apply(&restore(sim, SAW)));
}

#[test]
fn catching_up_goes_back_to_the_work_also_away_and_in_a_save() {
    let mut sim = carpenter(1, 40, 0, 9);
    let fell = action(&sim, "fell_birch");
    let first = Command::Start {
        action: fell,
        target: None,
        until: Until::Count(3),
    };
    restore_during(&mut sim, &first);
    // One more, asked for during the first, goes back to the wood too.
    done(sim.apply(&restore(&sim, SAW)));
    let mut back = loaded(&saved(&sim), &sim);
    assert_eq!(back.world, sim.world);
    // Away it is the same, and nothing has stopped until the three are done.
    let events = advance(&mut sim, AN_HOUR);
    done(back.apply(&Command::Away { seconds: 3_600 }));
    done(back.apply(&Command::CatchUp { steps: 400 }));
    let mut back = loaded(&saved(&back), &back);
    let over = done(back.apply(&Command::CatchUp { steps: AN_HOUR }));
    assert_eq!(back.hash(), sim.hash());
    let whole = |e: &&Event| matches!(e, Event::Completed { action, .. } if *action == fell);
    assert_eq!(events.iter().filter(whole).count(), 3);
    let stops = |e: &&Event| matches!(e, Event::Stopped { .. });
    assert_eq!(events.iter().filter(stops).count(), 1);
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    assert!(matches!(report.stopped, Some((StopReason::UntilMet, _))));
    // It says the wood was what ran, and what the saw got back.
    assert_eq!(report.activity_at_start, Some(fell));
    let restored: Vec<_> = report.restored.iter().collect();
    let [(&id, &back)] = restored[..] else {
        panic!("{restored:?}");
    };
    // The saw is as new, so counted: the report knows what it was.
    assert_eq!(back, ql(9));
    assert_eq!(report.thing(&sim.world, id), Some(item(&sim, "saw")));
    assert!(sim.world.activity.is_idle() && sim.world.back.is_idle());
}

#[test]
fn catching_up_goes_back_to_the_fight_and_upgrading_does_not() {
    let engage = Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: Some(rules::CreatureId(0)),
    });
    let mut sim = carpenter(1, 40, 0, 9);
    restore_during(&mut sim, &engage);
    // Nine lost, five a time: a second one, then the fight.
    let events = attempt(&mut sim);
    assert_eq!(stopped(&events), None);
    advance(&mut sim, 400);
    let Activity::Fighting(fight) = &sim.world.activity else {
        panic!("{:?}", sim.world.activity);
    };
    assert_eq!(fight.pick, Some(rules::CreatureId(0)));
    assert!(sim.world.back.is_idle());
    // Past its best it is work of its own.
    let mut sim = carpenter(1, 40, 90, 9);
    done(sim.apply(&engage));
    worn(&mut sim, SAW, ql(11));
    done(sim.apply(&upgrade(&sim, SAW, Until::Forever)));
    assert!(sim.world.back.is_idle());
}

#[test]
fn catching_up_short_of_material_says_so_and_goes_back() {
    let mut sim = carpenter(1, 40, 0, 1);
    let first = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    restore_during(&mut sim, &first);
    let events = attempt(&mut sim);
    let cant = Event::CantRestore {
        item: item(&sim, "saw"),
        tag: there(sim.content.tags.get("plank")),
    };
    assert!(events.contains(&cant) && stopped(&events).is_none());
    assert_eq!(
        sim.world.activity.action(),
        sim.content.actions.names.get("fell_birch")
    );
    // Stopped, or put to something else, it goes back to nothing.
    let plank = item(&sim, "plank_birch");
    for other in [Command::Stop, first.clone()] {
        sim.world.bank.put(plank, Rarity::Common, 9, ql(20));
        done(sim.apply(&restore(&sim, SAW)));
        assert!(!sim.world.back.is_idle());
        done(sim.apply(&other));
        assert!(sim.world.back.is_idle());
        done(sim.apply(&first));
    }
    // What it goes back to can't be sold from under it.
    done(sim.apply(&Command::Stop));
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 9, ql(20));
    worn(&mut sim, SAW, ql(20));
    done(sim.apply(&upgrade(&sim, SAW, Until::Forever)));
    let content = sim.content.clone();
    let saw = now(&sim, SAW);
    let spare = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item(&sim, "saw"), 1, ql(10));
    worn(&mut sim, spare, ql(4));
    done(sim.apply(&restore(&sim, spare)));
    assert!(rules::bank_cmd::in_use(&sim.world, saw));
}

#[test]
fn its_best_never_goes_past_it_with_nothing_to_bring_it_back_with() {
    // Half a point lost, and only the steps' own material: at any skill it
    // lacks a plank.
    let plank = |sim: &Sim| there(sim.content.tags.get("plank"));
    for skill in [1, 40] {
        let mut sim = carpenter(1, skill, 90, 0);
        worn(&mut sim, SAW, Ql(195_000));
        let its_best = restore(&sim, SAW);
        assert_eq!(sim.check(&its_best), Err(Refusal::NoneOf(plank(&sim))));
        let improve = action(&sim, "improve_wood");
        let until = Until::QlAtLeast(ql(20));
        let said = there(improve::forecast(
            &sim,
            improve,
            Some(now(&sim, SAW)),
            until,
        ));
        assert_eq!(
            (said.passes, said.runs_out),
            (0, Some(Stuff::Kind(plank(&sim))))
        );
        assert!(!improve::skips_restoring(&sim, held(&sim, SAW), until));
    }
    // Asked for more than its best, it goes on from where it is.
    let mut sim = carpenter(1, 40, 90, 0);
    worn(&mut sim, SAW, Ql(195_000));
    let more = Until::QlAtLeast(ql(22));
    assert!(improve::skips_restoring(&sim, held(&sim, SAW), more));
    done(sim.apply(&upgrade(&sim, SAW, more)));
    // The last plank leaves a scratch: it says so, and the wood goes on.
    for skill in [1, 40] {
        let mut sim = carpenter(1, skill, 90, 1);
        let fell = action(&sim, "fell_birch");
        done(sim.apply(&Command::Start {
            action: fell,
            target: None,
            until: Until::Forever,
        }));
        worn(&mut sim, SAW, Ql(145_000));
        done(sim.apply(&restore(&sim, SAW)));
        let events = attempt(&mut sim);
        let cant = Event::CantRestore {
            item: item(&sim, "saw"),
            tag: plank(&sim),
        };
        assert!(events.contains(&cant), "{events:?}");
        assert_eq!(sim.world.activity.action(), Some(fell));
        assert_eq!(held(&sim, SAW).ql, Ql(195_000));
    }
    // One sold as it was to be used: the same.
    let mut sim = carpenter(1, 40, 90, 1);
    worn(&mut sim, SAW, Ql(195_000));
    done(sim.apply(&restore(&sim, SAW)));
    sim.world.bank.stacks.retain(|_, stack| stack.count > 1);
    let events = attempt(&mut sim);
    assert_eq!(stopped(&events), Some(StopReason::OutOfAny(plank(&sim))));
    assert_eq!(held(&sim, SAW).pass, Pass::default());
}

/// What it is brought back with is switched off as it is used: that is said too, and
/// the work it was taken from goes on.
#[test]
fn a_repair_whose_material_is_switched_off_says_so_and_the_work_goes_on() {
    let mut sim = carpenter(1, 40, 90, 9);
    let fell = action(&sim, "fell_birch");
    done(sim.apply(&Command::Start {
        action: fell,
        target: None,
        until: Until::Forever,
    }));
    worn(&mut sim, SAW, Ql(145_000));
    done(sim.apply(&restore(&sim, SAW)));
    let tag = there(sim.content.tags.get("plank"));
    done(sim.apply(&Command::Setting(SettingCmd::Allow {
        taker: Taker::Action(action(&sim, "improve_wood")),
        tag,
        what: Allow::Nothing,
    })));
    let events = attempt(&mut sim);
    let cant = Event::CantRestore {
        item: item(&sim, "saw"),
        tag,
    };
    assert!(events.contains(&cant), "{events:?}");
    assert_eq!(sim.world.activity.action(), Some(fell));
}

#[test]
fn a_scratch_teaches_less_than_a_whole_unit() {
    let mut sim = carpenter(1, 1, 0, 9);
    let gain = |sim: &Sim| done(sim.plan(action(sim, "improve_wood"), Some(now(sim, SAW)))).gain;
    worn(&mut sim, SAW, ql(10));
    let whole = gain(&sim);
    worn(&mut sim, SAW, Ql(175_000));
    assert_eq!(gain(&sim).0, whole.0 / 2);
}

/// An hour of sawing with a saw worn to `from`.
fn sawing(from: Ql, planks: u64, on: bool) -> (Vec<Event>, Sim) {
    let mut sim = carpenter(1, 40, 9_000, planks);
    worn(&mut sim, SAW, from);
    done(sim.apply(&Command::Setting(SettingCmd::Upkeep(on))));
    let saw = Command::Start {
        action: action(&sim, "fell_birch"),
        target: None,
        until: Until::Forever,
    };
    done(sim.apply(&saw));
    // The hatchet of the tiny content has nothing that restores it.
    done(sim.apply(&Command::Start {
        action: action(&sim, "saw_plank_birch"),
        target: None,
        until: Until::Forever,
    }));
    let events = advance(&mut sim, AN_HOUR);
    (events, sim)
}

#[test]
fn what_is_used_is_kept_up_as_the_work_goes_on() {
    let restored = |events: &[Event]| {
        let of = |e: &&Event| matches!(e, Event::Restored { .. });
        events.iter().filter(of).count()
    };
    let (events, sim) = sawing(ql(20), 9, true);
    assert!(restored(&events) > 3);
    assert_eq!(stopped(&events), None);
    let saw = held(&sim, SAW);
    // Once a whole point is gone, and never above its best.
    assert!(saw.lost() < Ql(12_000), "{saw:?}");
    assert_eq!(saw.best, ql(20));
    let past = |e: &Event| matches!(e, Event::Restored { ql: now, .. } if *now > ql(20));
    assert!(!events.iter().any(past));
    // Told not to: none, and an hour at a hundredth a minute shows.
    let (events, sim) = sawing(ql(20), 9, false);
    assert_eq!((restored(&events), stopped(&events)), (0, None));
    assert!(held(&sim, SAW).ql < ql(12));
    assert!(sim.world.settings.no_upkeep);
}

#[test]
fn keeping_up_takes_its_time_at_the_front_of_the_next_attempt() {
    let mut sim = carpenter(1, 40, 90, 2);
    let start = Command::Start {
        action: action(&sim, "saw_plank_birch"),
        target: None,
        until: Until::Forever,
    };
    done(sim.apply(&start));
    worn(&mut sim, SAW, ql(18));
    let events = attempt(&mut sim);
    let saw = item(&sim, "saw");
    let restored = |e: &Event| matches!(e, Event::Restored { item: i, from, ql: now, .. } if *i == saw && *from <= ql(18) && *now == ql(20));
    assert!(events.iter().any(restored), "{events:?}");
    let Activity::Working(work) = &sim.world.activity else {
        panic!("{events:?}");
    };
    let plan = done(sim.plan(work.action, work.target));
    assert_eq!(work.upkeep, 360);
    assert_eq!(work.timer.length(), plan.steps + 360);
}

#[test]
fn with_nothing_to_keep_it_up_with_it_says_so_once_and_the_work_goes_on() {
    let mut sim = carpenter(1, 40, 9_000, 0);
    // Felling makes no planks; the saw's own work would.
    let content = with_upgrade();
    sim.world
        .grant(&content, item(&sim, "crude_saw"), 1, ql(60));
    done(sim.apply(&upgrade(&sim, SAW, Until::Forever)));
    let events = advance(&mut sim, AN_HOUR / 3);
    let cant = Event::CantRestore {
        item: item(&sim, "crude_saw"),
        tag: there(sim.content.tags.get("plank")),
    };
    assert_eq!(events.iter().filter(|e| **e == cant).count(), 1);
    assert_eq!(stopped(&events), None);
    assert!(held(&sim, the(&sim, "crude_saw")).lost() > ql(1));
}

#[test]
fn wearing_and_restoring_makes_no_coins_and_trains_no_one() {
    let mut sim = carpenter(1, 1, 0, 900);
    // The same with a saw that sells by itself.
    sim.content = dear(&[("upgrade.ron", UPGRADE)]);
    let value = |sim: &Sim| {
        let saw = held(sim, SAW);
        rules::bank_cmd::sale_value(&sim.content, saw.item, saw.ql, 1)
    };
    let (carpentry, _) = there(sim.content.skills.find("carpentry"));
    let before = (value(&sim), sim.world.skill(carpentry));
    for _ in 0..20 {
        // Four hours' wear or so on the game's own numbers, each time.
        worn(&mut sim, SAW, ql(19));
        assert!(value(&sim) <= before.0, "a worn thing sells as it is");
        done(sim.apply(&restore(&sim, SAW)));
        attempt(&mut sim);
        assert_eq!(held(&sim, SAW).ql, ql(20));
    }
    assert_eq!(value(&sim), before.0);
    let taught = sim.world.skill(carpentry).0 - before.1.0;
    assert!(taught < Pts::ONE.0 / 5, "{taught} for 80 hours of wear");
    // Worn, it is still no worse than a spare that was never as good; and that is
    // the one in use until it is back at its best.
    let content = sim.content.clone();
    let saw = now(&sim, SAW);
    let saw = sim.world.own(saw);
    sim.world.grant(&content, item(&sim, "saw"), 1, ql(15));
    worn(&mut sim, saw, ql(12));
    let what = Some(item(&sim, "saw"));
    let below = ql(20);
    let bulk = Command::Bank(rules::bank_cmd::BankCmd::SellBelow { item: what, below });
    assert!(sim.apply(&bulk).is_err(), "one worn, one in use");
    worn(&mut sim, saw, ql(16));
    done(sim.apply(&bulk));
    assert_eq!(the(&sim, "saw"), saw, "the spare is sold");
}

#[test]
fn a_weapon_and_a_shield_wear_and_are_kept_up_between_foes() {
    let text = TINY
        .replace(
            r#"drop_ql: "20","#,
            r#"drop_ql: "20", block: [("0", "50%")], block_gain: "1","#,
        )
        .replace(
            r#"tool: (kind: "felling"),"#,
            r#"tool: (kind: "felling"), improve: ("wood", "carpentry"),"#,
        );
    let shield = r#"(items: [(id: "shield", tags: ["shield"], weight: "1kg", value: "0.01c",
        icon: "x", improve: ("wood", "carpentry"), equip: (slot: "off_hand", shield: "hatchet"))],
        shops: [(id: "smith", offers: [(give: Item(item: "shield", ql: "20"), price: "0.01c")])],
        text: {"item.shield": "Shield", "item.shield.about": "Blocks.", "shop.smith": "Smith"})"#;
    let files = [("tiny", text.as_str()), ("up", UPGRADE), ("shield", shield)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = std::sync::Arc::new(Content::build(&files).expect("builds"));
    let mut sim = Sim::new(content.clone(), 7);
    let (hatchet, shield) = (item(&sim, "hatchet"), item(&sim, "shield"));
    sim.world.grant(&content, shield, 1, ql(20));
    let plank = item(&sim, "plank_birch");
    sim.world.bank.put(plank, Rarity::Common, 500, ql(20));
    sim.apply(&Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    }))
    .unwrap();
    let mut kept = [false; 2];
    let events = advance(&mut sim, AN_HOUR);
    for event in &events {
        if let Event::Restored { item, .. } = event {
            kept[usize::from(*item == shield)] = true;
            assert!([hatchet, shield].contains(item));
        }
    }
    assert_eq!(kept, [true; 2]);
    // The time it takes is time with no foe.
    let first = events
        .iter()
        .position(|e| matches!(e, Event::Restored { .. }))
        .unwrap();
    let kill = |e: &Event| matches!(e, Event::Combat(rules::combat::CombatEvent::Killed { .. }));
    assert!(events[..first].iter().any(kill));
}

#[test]
fn the_forecast_is_what_comes_of_it() {
    let sim = carpenter(0, 30, 400, 40);
    let improve = action(&sim, "improve_wood");
    let until = Until::QlAtLeast(ql(35));
    let said = improve::forecast(&sim, improve, Some(now(&sim, SAW)), until).unwrap();
    assert!(said.reaches >= ql(35) && said.runs_out.is_none());
    let (mut steps, mut passes, mut logs) = (0, 0, 0);
    for seed in 0..200 {
        let mut sim = carpenter(seed, 30, 400, 40);
        sim.apply(&upgrade(&sim, SAW, until)).unwrap();
        while !matches!(sim.world.activity, Activity::Idle) {
            let events = attempt(&mut sim);
            let ended = events
                .iter()
                .filter(|e| matches!(e, Event::Improved { .. }));
            passes += ended.count() as u64;
        }
        steps += sim.world.now.0;
        logs += 400 - count(&sim, "log_birch");
    }
    let near = |said: u64, sum: u64| {
        let mean = sum / 200;
        assert!(said.abs_diff(mean) * 100 <= mean * 15, "{said}, not {mean}");
    };
    near(said.steps, steps);
    near(u64::from(said.passes), passes);
    near(said.uses[0].1, logs);
    // Short of logs it says which runs out, and how far they go.
    let sim = carpenter(0, 30, 2, 0);
    let short = improve::forecast(&sim, improve, Some(now(&sim, SAW)), until).unwrap();
    assert_eq!(short.runs_out, sim.content.tags.get("log").map(Stuff::Kind));
    assert_eq!((short.passes, short.uses[0].1), (2, 2));
    assert!(short.reaches > ql(20) && short.reaches < ql(35));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn whatever_is_done_the_best_never_falls_and_away_equals_live(
        seed in any::<u64>(),
        skill in 1u32..100,
        (logs, planks) in (0u64..60, 0u64..6),
        from in 10_000u32..=200_000,
        (off, forever, by_hand) in any::<(bool, bool, bool)>(),
        slices in proptest::collection::vec(1u32..9_000, 1..8),
    ) {
        let mut sim = carpenter(seed, skill, logs, planks);
        worn(&mut sim, SAW, Ql(from));
        sim.apply(&Command::Setting(SettingCmd::Upkeep(!off))).unwrap();
        let until = if forever { Until::Forever } else { Until::QlAtLeast(ql(60)) };
        let command = if by_hand { restore(&sim, SAW) } else { upgrade(&sim, SAW, until) };
        // Refused at the limit or for want of a thing: idle, a world too.
        let _ = sim.apply(&command);
        let mut away = sim.clone();
        let mut before = held(&sim, SAW).best;
        for &steps in &slices {
            sim.apply(&Command::Advance { steps }).unwrap();
            let Instance { ql: at, best: now, .. } = *held(&sim, SAW);
            prop_assert!(at <= now && at >= Ql::MIN_MADE);
            let limit = improve::limit(&sim.content, &sim.world, action(&sim, "improve_wood"));
            prop_assert!(now >= before && now <= limit.max(ql(20)));
            before = now;
        }
        let total: u32 = slices.iter().sum();
        // Whole seconds away, the rest live.
        away.apply(&Command::Away { seconds: (total / 60).into() }).unwrap();
        let mut report = None;
        for steps in [total / 180 * 60, total] {
            if away.world.away.is_some() {
                for e in away.apply(&Command::CatchUp { steps }).unwrap() {
                    if let Event::AwayOver(r) = e {
                        report = Some(r);
                    }
                }
            }
        }
        if let Some((_, now)) = report.and_then(|r| r.upgraded.get(&SAW).copied()) {
            prop_assert!(now <= held(&sim, SAW).best);
        }
        away.apply(&Command::Advance { steps: total % 60 }).unwrap();
        prop_assert_eq!(away.hash(), sim.hash());
        prop_assert_eq!(loaded(&saved(&sim), &sim).world, sim.world);
    }
}
