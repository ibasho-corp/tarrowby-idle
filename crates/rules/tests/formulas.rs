//! The action engine's formulas (`docs/architecture.md` §9), each as a
//! worked example on `fixtures::tiny()` (its stand-in curves are in
//! `content/fixtures.rs`): effective skill, chance, time, quality, gain and
//! its shares, the tool pick, wear and breaking, familiarity,
//! the fixed six draws, and the plan a card shows being the one a
//! completion rolls.

use std::sync::Arc;

use rules::content::fixtures::{TINY, tiny};
use rules::content::{Content, ContentFile};
use rules::state::{Activity, Instance, Rarity, StackKey, Until};
use rules::units::Curve;
use rules::work::check::{self, Parts};
use rules::work::gain::{self, Basis, Lesson};
use rules::work::{familiarity, quality, tools};
use rules::{
    ActionId, Chance, CharId, Command, Event, InstanceId, ItemId, Mult, Pts, Ql, Refusal, Sim,
    SkillId, StopReason, gear,
};
use shuyi_core::TurnRules;
use shuyi_core::rng::SimRng;

fn sim() -> Sim {
    Sim::new(tiny(), 7)
}

fn action(sim: &Sim, name: &str) -> ActionId {
    match sim.content.actions.find(name) {
        Some((id, _)) => id,
        None => panic!("no action {name}"),
    }
}

fn item(sim: &Sim, name: &str) -> ItemId {
    match sim.content.items.find(name) {
        Some((id, _)) => id,
        None => panic!("no item {name}"),
    }
}

fn skill(sim: &Sim, name: &str) -> SkillId {
    match sim.content.skills.find(name) {
        Some((id, _)) => id,
        None => panic!("no skill {name}"),
    }
}

fn start(action: ActionId, until: Until) -> Command {
    Command::Start {
        action,
        target: None,
        until,
    }
}

/// The instance of the start part's tool `name`.
fn tool(sim: &Sim, name: &str) -> InstanceId {
    let item = item(sim, name);
    match sim
        .world
        .bank
        .instances
        .iter()
        .find(|(_, i)| i.item == item)
    {
        Some((id, _)) => *id,
        None => panic!("no {name} owned"),
    }
}

/// The tiny content with a few more rows for the cases it lacks: a tool
/// skill on a second saw, an action whose tool only helps, one that
/// never fails, and a skill that gains nothing on failure.
fn extended() -> Arc<Content> {
    extended_on(TINY)
}

/// [`extended`] on `tiny`.
fn extended_on(tiny: &str) -> Arc<Content> {
    let extra = r#"(
        skills: [
            (id: "sawing", kind: Combat, icon: "skill_sawing"),
            (id: "picking", kind: Main, fail_gain: "0", icon: "skill_picking"),
        ],
        items: [
            (id: "bow_saw", tags: ["tool"], material: "oak", weight: "1kg", value: "2.00c",
             icon: "saw", tool: (kind: "saw", skill: "sawing")),
        ],
        actions: [
            (id: "gather_twigs", skill: "woodcutting", kind: Gather, time: "3s",
             min_time: "1s", difficulty: "0", base_gain: "0.01",
             tool: (kind: "felling", need: Helps),
             outputs: [(item: "log_birch")]),
            (id: "stack_logs", skill: "woodcutting", kind: Gather, time: "2s",
             difficulty: "90", base_gain: "0.01", never_fails: true,
             outputs: [(item: "log_birch")]),
            (id: "pick_bark", skill: "picking", kind: Gather, time: "2s",
             difficulty: "90", base_gain: "0.01", outputs: [(item: "log_birch")]),
        ],
        text: {
            "skill.sawing": "Sawing", "skill.picking": "Picking",
            "item.bow_saw": "Bow saw", "item.bow_saw.about": "A saw on a bow.",
            "action.gather_twigs": "Gather twigs", "action.stack_logs": "Stack logs",
            "action.pick_bark": "Pick bark",
        },
    )"#;
    let files = [
        ContentFile {
            path: "tiny.ron",
            text: tiny,
        },
        ContentFile {
            path: "extra.ron",
            text: extra,
        },
    ];
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("doesn't build: {errors:?}"),
    }
}

#[test]
fn felling_birch_worked_example() {
    let sim = sim();
    let fell = action(&sim, "fell_birch");
    let plan = sim.plan(fell, None).unwrap();
    // Woodcutting 1, a QL 20 hatchet (tool_bonus 0..100 -> 0..10: +2),
    // Might 10 (char_bonus is 0 there), no familiarity.
    assert_eq!(
        plan.parts,
        Parts {
            help: Pts::ZERO,
            skill: Pts::ONE,
            parent: Pts::ZERO,
            tool_skill: Pts::ZERO,
            tool: Pts(2_000_000),
            char: Pts::ZERO,
            familiarity: Pts::ZERO,
        }
    );
    assert_eq!(plan.eff, Pts(3_000_000));
    assert_eq!((plan.difficulty, plan.margin), (Pts::ZERO, 3_000_000));
    // success: 50% at 0, 98% at +40: +3 is 50% + 48% x 3/40.
    assert_eq!(plan.chance, Chance(536_000_000));
    // 360 steps x speed(3) 0.985 x tool_speed(20) 0.96 = 340.4.
    assert_eq!(plan.steps, 340);
    // ql_from_skill(3) = 3.97, under the birch's cap of 40; spread 60-100%.
    assert_eq!(plan.target, Ql(39_700));
    assert_eq!(plan.spread, (Mult(6_000), Mult::ONE));
    assert_eq!(plan.ql, (Ql(23_820), Ql(39_700)));
    // 0.05 x 340/600 x chance_factor(53.6%) 0.9424 x headroom(1) 0.99.
    assert_eq!(plan.gain, Pts(26_434));
    assert_eq!(plan.gain_fail, Pts(26_434), "the skill's failures gain all");
    // Without the hatchet's +2: 51.2%, a little nearer the peak.
    assert_eq!(plan.pre_tool, (Pts(27_511), Pts(27_511)));
    assert_eq!(plan.stars, 4);
    assert_eq!(plan.gain_per_hour, Pts(16_793_364));
    // 53.6% of 216,000 / 340 attempts, one log each.
    assert_eq!(plan.made_per_hour_milli, 340_517);
    assert_eq!(plan.tool, Some(tool(&sim, "hatchet")));
    assert_eq!(plan.tool_ql, Ql(200_000));
    assert!(plan.takes.is_empty() && plan.missing.is_empty());
}

#[test]
fn sawing_planks_worked_example() {
    let mut sim = sim();
    let saw = action(&sim, "saw_plank_birch");
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 5, Ql(300_000));
    let plan = sim.plan(saw, None).unwrap();
    // Carpentry 1 + Woodcutting 1 / 10 + the QL 20 saw's +2.
    assert_eq!(plan.parts.parent, Pts(100_000));
    assert_eq!(plan.eff, Pts(3_100_000));
    assert_eq!(plan.margin, 100_000);
    assert_eq!(plan.chance, Chance(501_200_000));
    // 240 x 0.9845 x 0.96 = 226.8.
    assert_eq!(plan.steps, 226);
    assert_eq!(plan.takes.len(), 1);
    assert_eq!(
        (
            plan.takes[0].from.clone(),
            plan.takes[0].count,
            plan.takes[0].ql
        ),
        (
            rules::work::Source::Stack(StackKey::common(log)),
            1,
            Ql(300_000)
        )
    );
    // Making: the lower of ql_cap_make(3.1) = 7.945 and the logs' 30 plus
    // the saw's term (its +2 read as quality).
    assert_eq!(
        quality::tool_term(&sim.content.tuning.core, Ql(200_000)),
        Ql(20_000)
    );
    assert_eq!(plan.target, Ql(79_450));
    assert_eq!(plan.ql, (Ql(47_670), Ql(79_450)));
    assert_eq!(plan.gain, Pts(11_164));
    assert_eq!(plan.pre_tool.0, Pts(10_778));
    // Four planks a success.
    assert_eq!(
        plan.made_per_hour_milli,
        501_200_000 * 4 * 216_000 * 1_000 / (1_000_000_000 * 226)
    );
}

#[test]
fn a_completion_gives_the_parent_and_characteristics_their_shares() {
    let mut sim = sim();
    let saw = action(&sim, "saw_plank_birch");
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 5, Ql(300_000));
    let plan = sim.plan(saw, None).unwrap();
    sim.apply(&start(saw, Until::Count(1))).unwrap();
    let events = sim.apply(&Command::Advance { steps: plan.steps }).unwrap();
    let success = events.contains(&Event::Completed {
        action: saw,
        success: true,
    });
    let (gain, pre) = if success {
        (plan.gain, plan.pre_tool.0)
    } else {
        (plan.gain_fail, plan.pre_tool.1)
    };
    let (carpentry, woodcutting) = (skill(&sim, "carpentry"), skill(&sim, "woodcutting"));
    assert!(events.contains(&Event::Gained {
        skill: carpentry,
        by: gain
    }));
    // The parent: 20% of the gain without the tool's help.
    assert_eq!(pre, Pts(10_778));
    assert!(events.contains(&Event::Gained {
        skill: woodcutting,
        by: Pts(2_155)
    }));
    // Each characteristic: 1% of it x char_headroom(10) 0.9.
    for ch in [CharId(0), CharId(1)] {
        assert!(events.contains(&Event::CharGained { ch, by: Pts(97) }));
    }
    assert_eq!(sim.world.skills[usize::from(woodcutting.0)], Pts(1_002_155));
    assert_eq!(sim.world.chars[0], Pts(10_000_097));
}

#[test]
fn parents_and_tool_skills_take_no_tool_bonus() {
    let content = extended();
    let mut sim = Sim::new(content, 3);
    let saw = action(&sim, "saw_plank_birch");
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 5, Ql(300_000));
    let per_step = |sim: &Sim| {
        let plan = sim.plan(saw, None).unwrap();
        (
            plan.pre_tool.0.0 * 1_000 / plan.steps,
            plan.gain,
            plan.steps,
        )
    };
    let (low, gain_low, _) = per_step(&sim);
    // A better saw: the action's own gain moves with the chance, the
    // shares' basis only with the attempt's length.
    let id = tool(&sim, "saw");
    sim.world.bank.instances.get_mut(&id).unwrap().ql = Ql(900_000);
    let (high, gain_high, _) = per_step(&sim);
    assert_ne!(gain_low, gain_high);
    // (Equal but for the floors.)
    assert!(low.abs_diff(high) <= low / 1_000, "{low} vs {high}");
    // A saw with a tool skill: it adds the skill / 10 and gains a share.
    let bow = item(&sim, "bow_saw");
    sim.world.bank.instances.clear();
    let bow_id = InstanceId(50);
    sim.world
        .bank
        .instances
        .insert(bow_id, Instance::new(bow, Ql(200_000)));
    let sawing = skill(&sim, "sawing");
    sim.world.skills[usize::from(sawing.0)] = Pts::points(20);
    let plan = sim.plan(saw, None).unwrap();
    assert_eq!(plan.tool_skill, Some(sawing));
    assert_eq!(plan.parts.tool_skill, Pts::points(2));
    sim.apply(&start(saw, Until::Count(1))).unwrap();
    let events = sim.apply(&Command::Advance { steps: plan.steps }).unwrap();
    let pre = if events.contains(&Event::Completed {
        action: saw,
        success: true,
    }) {
        plan.pre_tool.0
    } else {
        plan.pre_tool.1
    };
    // 50% of the gain without the tool's help.
    assert!(events.contains(&Event::Gained {
        skill: sawing,
        by: Pts(pre.0 / 2)
    }));
}

/// Practice with a hand tool, which has no skill of its own (ticket 0715), adds a share
/// of the work's skill; other tools, a tool with a skill and no tool add none; and what
/// the parent and the characteristics get is as without a tool.
#[test]
fn practice_with_a_hand_tool_adds_a_share_of_the_works_skill() {
    let plan = |practice: &str, level: u32, tool: &str| {
        let tiny = TINY.replace("tool_practice: []", practice);
        let mut sim = Sim::new(extended_on(&tiny), 7);
        let held = Instance::new(item(&sim, tool), Ql(200_000));
        sim.world.bank.instances.clear();
        sim.world.bank.instances.insert(InstanceId(50), held);
        let carpentry = skill(&sim, "carpentry");
        sim.world.skills[usize::from(carpentry.0)] = Pts::points(level);
        let saw = action(&sim, "saw_plank_birch");
        sim.plan(saw, None).unwrap()
    };
    let saws = r#"tool_practice: [(kind: "rake", share: "9%"), (kind: "saw", share: "5%")]"#;
    for level in [1, 40, 90] {
        let (with, without) = (
            plan(saws, level, "saw"),
            plan("tool_practice: []", level, "saw"),
        );
        assert_eq!(with.parts.tool_skill, Pts(Pts::points(level).0 / 20));
        assert_eq!(without.parts.tool_skill, Pts::ZERO);
        assert_eq!(with.eff.0 - without.eff.0, Pts::points(level).0 / 20);
        assert_eq!(with.parts.pre_tool(), without.parts.pre_tool());
    }
    // The bow saw has a skill, at 1.
    assert_eq!(plan(saws, 40, "bow_saw").parts.tool_skill, Pts(100_000));
}

/// A lesson no skill has outgrown.
const NEW: Lesson = Lesson::Foe(Pts::MAX);

/// What is far below a skill teaches it little (ticket 0620), and what teaches at
/// all never teaches nothing.
#[test]
fn a_lesson_outgrown_teaches_less_and_never_nothing() {
    let mut core = tiny().tuning.core.clone();
    // Content that says nothing of it: all of it, always.
    assert_eq!(
        Lesson::Foe(Pts::ZERO).share(&core, Pts::points(99)),
        Mult::ONE
    );
    let points = [(10, 10_000), (20, 3_000), (40, 100)];
    let points = points.map(|(at, share)| (i64::from(Pts::points(at).0), share));
    core.outgrown_foe = Curve::new(points.into()).unwrap();
    let at = |lesson, skill| {
        let basis = Basis {
            base_gain: Pts(30_000),
            steps: 600,
            skill: Pts::points(skill),
            fail_gain: Mult(5_000),
            lesson,
        };
        gain::per_attempt(&core, &basis, Chance(500_000_000), true, &[]).0
    };
    let foe = Lesson::Foe(Pts::points(5));
    assert_eq!(at(foe, 15), at(NEW, 15));
    assert_eq!(at(foe, 25), at(NEW, 25) * 3 / 10);
    assert_eq!(at(foe, 60), at(NEW, 60) / 100);
    assert!(at(NEW, 99) > 0 && at(foe, 99) > 0);
    // A foe above the skill is no better a teacher for it.
    assert_eq!(at(Lesson::Foe(Pts::points(90)), 15), at(NEW, 15));
    // Work has a curve of its own.
    assert_eq!(at(Lesson::Work(Pts::ZERO), 60), at(NEW, 60));
}

#[test]
fn gain_peaks_near_even_odds_falls_with_skill_and_is_capped() {
    let core = &tiny().tuning.core;
    let basis = |skill: Pts| Basis {
        base_gain: Pts(50_000),
        steps: 600,
        skill,
        fail_gain: Mult(5_000),
        lesson: NEW,
    };
    let at =
        |pct: u32| gain::per_attempt(core, &basis(Pts::ONE), Chance(pct * 10_000_000), true, &[]);
    let gains: Vec<Pts> = [5, 25, 50, 75, 95].into_iter().map(at).collect();
    assert_eq!(gains.iter().max(), Some(&gains[2]));
    assert!(gains[1] < gains[2] && gains[3] < gains[2]);
    assert_eq!(gains[0], gains[4], "the chance factor is symmetric");
    // 0.05 x 1 x chance_factor(50%) 1.0 x headroom(1) 0.99.
    assert_eq!(gains[2], Pts(49_500));
    let half = Chance(500_000_000);
    let by_skill: Vec<Pts> = [1, 25, 50, 75, 99]
        .into_iter()
        .map(|s| gain::per_attempt(core, &basis(Pts::points(s)), half, true, &[]))
        .collect();
    assert!(by_skill.windows(2).all(|w| w[1] < w[0]), "{by_skill:?}");
    assert_eq!(
        gain::per_attempt(core, &basis(Pts::points(100)), half, true, &[]),
        Pts::ZERO
    );
    // A failure gains its share.
    assert_eq!(
        gain::per_attempt(core, &basis(Pts::ONE), half, false, &[]),
        Pts(24_750)
    );
    // However long the attempt, never past the cap.
    let huge = Basis {
        base_gain: Pts::points(50),
        steps: 6_000,
        ..basis(Pts::ONE)
    };
    assert_eq!(
        gain::per_attempt(core, &huge, half, true, &[]),
        core.gain_cap
    );
    // Linear in the attempt's length.
    let long = Basis {
        steps: 1_200,
        ..basis(Pts::ONE)
    };
    assert_eq!(gain::per_attempt(core, &long, half, true, &[]), Pts(99_000));
    // The pips: five at the peak with headroom, one with none.
    assert_eq!(gain::stars(core, half, Pts::ZERO, NEW), 5);
    assert_eq!(gain::stars(core, half, Pts::points(100), NEW), 1);
    assert_eq!(gain::stars(core, Chance(50_000_000), Pts::ZERO, NEW), 2);
    assert_eq!(gain::stars(core, Chance::ZERO, Pts::ZERO, NEW), 1);
}

#[test]
fn chance_is_clamped_unless_the_action_never_fails() {
    // A success curve from 0% to 100%: the ends are clamped.
    let mut core = tiny().tuning.core.clone();
    core.success = Curve::new(vec![(-40_000_000, 0), (40_000_000, 1_000_000_000)]).unwrap();
    assert_eq!(check::chance(&core, -100_000_000, false), check::CHANCE_MIN);
    assert_eq!(check::chance(&core, 100_000_000, false), check::CHANCE_MAX);
    assert_eq!(check::chance(&core, 0, false), Chance(500_000_000));
    assert_eq!(check::chance(&core, -100_000_000, true), Chance::ONE);
    let sim = Sim::new(extended(), 1);
    let plan = sim.plan(action(&sim, "stack_logs"), None).unwrap();
    assert_eq!(plan.chance, Chance::ONE);
    let plan = sim.plan(action(&sim, "pick_bark"), None).unwrap();
    // The tiny curve's own floor, 2%, is above the clamp.
    assert_eq!(plan.chance, Chance(20_000_000));
    assert_eq!(
        plan.gain_fail,
        Pts::ZERO,
        "a skill that gains nothing on failure"
    );
}

#[test]
fn tools_are_picked_by_quality_then_lowest_id() {
    let mut sim = sim();
    let content = sim.content.clone();
    let felling = content.tool_kinds.get("felling").unwrap();
    let hatchet = item(&sim, "hatchet");
    let bank = &mut sim.world.bank;
    bank.instances.clear();
    // The second was the best once: what it has now counts.
    for (id, ql, best) in [(10, 300_000, 0), (11, 200_000, 400_000), (12, 300_000, 0)] {
        let mut inst = Instance::new(hatchet, Ql(ql));
        inst.best = Ql(best.max(ql));
        bank.instances.insert(InstanceId(id), inst);
    }
    let best = |sim: &Sim| {
        let world = &sim.world;
        gear::best_tool(&content, world, &world.bank, (felling, None))
    };
    assert_eq!(
        best(&sim),
        Some((InstanceId(10), Ql(300_000))),
        "a tie goes to the lowest id"
    );
    let bank = &mut sim.world.bank;
    bank.instances.get_mut(&InstanceId(12)).unwrap().ql = Ql(300_001);
    assert_eq!(best(&sim).map(|t| t.0), Some(InstanceId(12)));
    sim.world.bank.instances.clear();
    assert_eq!(best(&sim), None);
    let fell = action(&sim, "fell_birch");
    assert_eq!(
        sim.plan(fell, None).unwrap().missing,
        vec![Refusal::NoTool(felling)]
    );
}

#[test]
fn a_tool_that_only_helps_is_slower_without() {
    let mut sim = Sim::new(extended(), 1);
    let twigs = action(&sim, "gather_twigs");
    let with = sim.plan(twigs, None).unwrap();
    assert!(with.tool.is_some());
    sim.world.bank.instances.clear();
    let without = sim.plan(twigs, None).unwrap();
    assert_eq!(without.missing, Vec::new());
    assert_eq!(without.tool, None);
    assert!(without.steps > with.steps, "{with:?}\n{without:?}");
    assert!(without.chance < with.chance);
}

fn reason_id(sim: &Sim) -> CharId {
    match sim.content.chars.find("reason") {
        Some((id, _)) => id,
        None => panic!("no reason"),
    }
}

/// The tiny content whose Reason gives `mods` per point above 10.
fn with_reason(mods: &str) -> Sim {
    let text = TINY.replace(
        r#"(id: "reason", group: "wits", start: "10", base: "10")"#,
        &format!(r#"(id: "reason", group: "wits", start: "10", base: "10", per_point: [{mods}])"#),
    );
    assert_ne!(text, TINY);
    let file = ContentFile {
        path: "tiny.ron",
        text: &text,
    };
    let content = Content::build(&[file]).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(Arc::new(content), 7);
    let reason = reason_id(&sim);
    // Ten whole points above its base.
    sim.world.chars[usize::from(reason.0)] = Pts(20_400_000);
    sim
}

#[test]
fn a_characteristic_makes_the_work_it_reaches_quicker() {
    let plain = sim();
    let fell = action(&plain, "fell_birch");
    let base = plain.plan(fell, None).unwrap();
    let quick = with_reason(r#"(target: Speed(All), op: Pct("-0.2%"))"#);
    let steps = quick.plan(fell, None).unwrap().steps;
    // 2% off, to the step.
    assert!(steps < base.steps, "{steps} < {}", base.steps);
    assert!(steps.abs_diff(base.steps * 98 / 100) <= 1);
    // Another skill's bonus doesn't reach it.
    let other = with_reason(r#"(target: Speed(Skill("carpentry")), op: Pct("-0.2%"))"#);
    assert_eq!(other.plan(fell, None).unwrap().steps, base.steps);
}

#[test]
fn a_characteristic_raises_the_chance_of_the_work_it_reaches() {
    let plain = sim();
    let fell = action(&plain, "fell_birch");
    let base = plain.plan(fell, None).unwrap();
    let sure = with_reason(r#"(target: Chance(Kind(Gather)), op: Add("0.002"))"#);
    // Ten points of 0.2%: 2% more.
    let chance = sure.plan(fell, None).unwrap().chance;
    assert_eq!(chance, Chance(base.chance.0 + 20_000_000));
    // Never past 99%.
    let sure = with_reason(r#"(target: Chance(All), op: Add("0.9"))"#);
    assert_eq!(sure.plan(fell, None).unwrap().chance, check::CHANCE_MAX);
    // Another kind's bonus doesn't reach it.
    let other = with_reason(r#"(target: Chance(Kind(Make)), op: Add("0.002"))"#);
    assert_eq!(other.plan(fell, None).unwrap().chance, base.chance);
}

#[test]
fn time_speed_and_wear_by_their_curves() {
    let sim = sim();
    let core = &sim.content.tuning.core;
    let def = sim.content.actions.get(action(&sim, "fell_birch"));
    // speed(100) 0.5 x tool_speed(100) 0.8 x fam_speed(100) 0.9: 129.6, but
    // never under the least time of 2.5 s.
    assert_eq!(
        tools::steps(core, def, Pts::MAX, Ql::MAX, Pts::MAX, Mult::ONE),
        def.min_time
    );
    assert_eq!(
        tools::steps(core, def, Pts::ZERO, Ql::ZERO, Pts::ZERO, Mult::ONE),
        360
    );
}

#[test]
fn a_tool_loses_a_share_of_its_quality_by_the_time_it_is_used() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    let held = |sim: &Sim| sim.world.bank.instances[&tool(sim, "hatchet")].clone();
    let steps = sim.plan(fell, None).unwrap().steps;
    sim.apply(&start(fell, Until::Count(1))).unwrap();
    sim.apply(&Command::Advance { steps }).unwrap();
    // Under a minute: counted, and nothing lost yet.
    assert_eq!((held(&sim).ql, held(&sim).used), (Ql(200_000), steps));
    // In use it is a thing of its own. The minute is full: a hundredth of what it has goes.
    let hatchet = tool(&sim, "hatchet");
    sim.world.bank.instances.get_mut(&hatchet).unwrap().used = 3_600 - steps;
    let steps = sim.plan(fell, None).unwrap().steps;
    sim.apply(&start(fell, Until::Forever)).unwrap();
    sim.apply(&Command::Advance { steps }).unwrap();
    assert_eq!(held(&sim).ql, Ql(198_000));
    assert_eq!(held(&sim).best, Ql(200_000));
    // Never below 1, and the work goes on.
    sim.world.bank.instances.get_mut(&hatchet).unwrap().ql = Ql(10_050);
    let events = sim.apply(&Command::Advance { steps: 60_000 }).unwrap();
    assert_eq!(held(&sim).ql, Ql::MIN_MADE);
    assert!(!events.iter().any(|e| matches!(e, Event::Stopped { .. })));
    assert!(matches!(sim.world.activity, Activity::Working(_)));
}

#[test]
fn familiarity_counts_completions_and_its_level_follows_the_curve() {
    let mut sim = sim();
    let core = &sim.content.tuning.core.clone();
    let fell = action(&sim, "fell_birch");
    assert_eq!(familiarity::level(core, 0), Pts::ZERO);
    // fam_level: 0 at 0 completions, 100 at 1,000.
    assert_eq!(familiarity::level(core, 250), Pts::points(25));
    assert_eq!(familiarity::level(core, 5_000), Pts::MAX);
    assert_eq!(familiarity::bonus(core, Pts::points(50)), Pts(2_500_000));
    assert_eq!(familiarity::speed(core, Pts::points(50)), Mult(9_500));
    assert_eq!(familiarity::floor(core, Pts::points(50)), Mult(7_000));
    sim.apply(&start(fell, Until::Count(5))).unwrap();
    sim.apply(&Command::Advance { steps: 100_000 }).unwrap();
    assert_eq!(familiarity::completions(&sim.world, fell), 5);
    // Familiarity raises the spread's low end.
    sim.world.familiarity.insert(fell, 500);
    let plan = sim.plan(fell, None).unwrap();
    assert_eq!(plan.familiarity, Pts::points(50));
    assert_eq!(plan.spread.0, Mult(7_000));
    assert_eq!(plan.parts.familiarity, Pts(2_500_000));
}

#[test]
fn quality_rolls_within_the_spread() {
    let target = Ql(500_000);
    let spread = (Mult(6_000), Mult::ONE);
    assert_eq!(quality::range(target, spread), (Ql(300_000), target));
    assert_eq!(quality::roll(target, spread, 0), Ql(300_000));
    assert_eq!(quality::roll(target, spread, u32::MAX), target);
    assert_eq!(quality::roll(target, spread, 1 << 31), Ql(400_000));
    // Never below the least made quality.
    assert_eq!(
        quality::range(Ql(100), spread),
        (Ql::MIN_MADE, Ql::MIN_MADE)
    );
}

#[test]
fn a_completion_draws_exactly_six_whether_used_or_not() {
    for name in ["fell_birch", "stack_logs", "pick_bark"] {
        let mut sim = Sim::new(extended(), 11);
        let act = action(&sim, name);
        let steps = sim.plan(act, None).unwrap().steps;
        let mut expected: SimRng = sim.world.rng.work.clone();
        for _ in 0..6 {
            expected.next_u32();
        }
        sim.apply(&start(act, Until::Count(1))).unwrap();
        sim.apply(&Command::Advance { steps }).unwrap();
        assert_eq!(sim.world.rng.work, expected, "{name}");
    }
    // A completion that can't run stops before any draw.
    let mut sim = sim();
    let saw = action(&sim, "saw_plank_birch");
    let log = item(&sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, 1, Ql(300_000));
    sim.apply(&start(saw, Until::Forever)).unwrap();
    sim.world.bank.take(StackKey::common(log), 1);
    let before = sim.world.rng.work.clone();
    let events = sim.apply(&Command::Advance { steps: 1_000 }).unwrap();
    assert_eq!(sim.world.rng.work, before);
    assert_eq!(
        events,
        vec![Event::Stopped {
            why: StopReason::OutOfInputs(log)
        }]
    );
}

#[test]
fn the_card_is_what_the_completion_rolls() {
    let mut sim = sim();
    let fell = action(&sim, "fell_birch");
    for _ in 0..40 {
        let plan = sim.plan(fell, None).unwrap();
        if !matches!(sim.world.activity, Activity::Working(_)) {
            sim.apply(&start(fell, Until::Forever)).unwrap();
        }
        let Activity::Working(work) = &sim.world.activity else {
            panic!("not working: {:?}", sim.world.activity);
        };
        assert_eq!(work.timer.remaining(), plan.steps, "the attempt's length");
        let events = sim.apply(&Command::Advance { steps: plan.steps }).unwrap();
        for e in &events {
            if let Event::Got { ql, .. } = e {
                assert!(
                    (plan.ql.0..=plan.ql.1).contains(ql),
                    "{ql:?} vs {:?}",
                    plan.ql
                );
            }
            if let Event::Gained { skill, by } = e
                && *skill == sim.content.actions.get(fell).skill
            {
                assert!(*by == plan.gain || *by == plan.gain_fail);
            }
        }
    }
}

/// Ticket 0381: the time said until the next level is the time it takes.
#[test]
fn the_next_level_comes_when_it_was_said() {
    for (from, name) in [
        (5, "fell_birch"),
        (38, "fell_birch"),
        (22, "saw_plank_birch"),
    ] {
        let mut sim = sim();
        let content = Arc::clone(&sim.content);
        let id = action(&sim, name);
        let own = content.actions.get(id).skill;
        sim.world.skills[usize::from(own.0)] = Pts::points(from);
        let log = item(&sim, "log_birch");
        let common = Rarity::Common;
        sim.world.bank.put(log, common, 1_000_000, Ql(400_000));
        sim.apply(&start(id, Until::Forever)).unwrap();
        let plan = sim.plan(id, None).unwrap();
        let to_next =
            |sim: &Sim| gain::to_next(&content, &sim.world, std::slice::from_ref(&plan), own);
        let (level, said) = to_next(&sim).unwrap();
        assert_eq!(u32::from(level), from + 1);
        let began = sim.world.now;
        while sim.world.skill(own) < Pts::points(from + 1) {
            sim.apply(&Command::Advance { steps: 600 }).unwrap();
        }
        let took = sim.world.now.0 - began.0;
        let off = took.abs_diff(said) * 100 / took;
        assert!(off <= 8, "{name} from {from}: said {said}, took {took}");
    }
}

/// The skill of a tool and an action's parent go by their own level too, and the
/// time told to their next level is by the same (ticket 0620).
#[test]
fn the_shares_of_a_lesson_go_by_the_level_of_who_gets_them() {
    let content = |curve: &str| {
        let tiny = TINY.replace(" headroom: [", &format!(" {curve} headroom: ["));
        extended_on(&tiny)
    };
    let run = |curve: &str| {
        let mut sim = Sim::new(content(curve), 7);
        let bow = item(&sim, "bow_saw");
        sim.world.bank.instances.clear();
        let held = Instance::new(bow, Ql(200_000));
        sim.world.bank.instances.insert(InstanceId(50), held);
        let log = item(&sim, "log_birch");
        sim.world.bank.put(log, Rarity::Common, 5, Ql(300_000));
        let high = ["sawing", "woodcutting"].map(|name| skill(&sim, name));
        for id in high {
            sim.world.skills[usize::from(id.0)] = Pts::points(60);
        }
        let saw = action(&sim, "saw_plank_birch");
        let plan = [sim.plan(saw, None).unwrap()];
        let told = high.map(|id| {
            gain::to_next(&sim.content, &sim.world, &plan, id)
                .unwrap()
                .1
        });
        sim.apply(&start(saw, Until::Count(1))).unwrap();
        let steps = plan[0].steps;
        let events = sim.apply(&Command::Advance { steps }).unwrap();
        let by = high.map(|id| {
            let mut all = events.iter();
            let by = all.find_map(|e| match e {
                Event::Gained { skill, by } if *skill == id => Some(by.0),
                _ => None,
            });
            by.unwrap_or_else(|| panic!("nothing gained"))
        });
        (told, by)
    };
    let (told, by) = run("");
    let (told_old, by_old) = run(r#"outgrown_work: [("30", "1"), ("40", "0.1")],"#);
    for n in 0..2 {
        assert!(by_old[n].abs_diff(by[n] / 10) <= 1, "{by_old:?} of {by:?}");
        let times = told_old[n] / told[n];
        assert!((9..=11).contains(&times), "{told_old:?} for {told:?}");
    }
}

#[test]
fn work_says_no_next_level_of_a_skill_it_doesnt_teach() {
    let mut sim = sim();
    let content = Arc::clone(&sim.content);
    let plan = [sim.plan(action(&sim, "saw_plank_birch"), None).unwrap()];
    let of = |sim: &Sim, name: &str| gain::to_next(&content, &sim.world, &plan, skill(sim, name));
    assert_eq!(of(&sim, "fighting"), None);
    let own = of(&sim, "carpentry").unwrap().1;
    // Carpentry's parent here takes a fifth of what is taught without the tool.
    assert!(of(&sim, "woodcutting").unwrap().1 > 4 * own);
    let carpentry = usize::from(skill(&sim, "carpentry").0);
    sim.world.skills[carpentry] = Pts::MAX;
    assert_eq!(of(&sim, "carpentry"), None, "nothing past 100");
}
