//! What wear and upgrading come to with the game's own content (tickets
//! 0220 and 0231): how little a night's use takes, that everything worn can be
//! brought back, how long a tool's upgrade takes, that it earns little, and
//! that all it takes can be had without a fight.

use std::collections::BTreeMap;
use std::sync::Arc;

use game::fmt::Fmt;
use game::shell::modal::away_view;
use game::text::Text;
use rules::combat::FightCmd;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::content::kinds::item::ItemDef;
use rules::content::kinds::shop::Give;
use rules::settings::SettingCmd;
use rules::state::{Activity, ImproveStep, Rarity, Until};
use rules::units::Worth;
use rules::{Command, Content, Event, InstanceId, ItemId, Pts, Ql, Sim, bank_cmd, gear, improve};
use shuyi::core::TurnRules;

const HOUR: u64 = 3_600 * 60;

fn content() -> Arc<Content> {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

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

/// A world on `content` whose trades are all at `skill`, with tools and as
/// much of every material as it could use at quality `goods`, and an item of
/// `id` at quality `from`.
fn at(
    content: &Arc<Content>,
    seed: u64,
    (skill, goods): (u32, u32),
    id: &str,
    from: u32,
) -> (Sim, InstanceId) {
    let mut sim = Sim::new(content.clone(), seed);
    // Every trade that upgrades, and the one it is under.
    let trades = content.actions.iter();
    let trades = trades.filter(|(_, def)| def.kind == ActionKind::Improve);
    for (_, def) in trades {
        let parent = content.skills.get(def.skill).parent;
        for id in [Some(def.skill), parent].into_iter().flatten() {
            sim.world.skills[usize::from(id.0)] = Pts::points(skill);
        }
    }
    sim.world.bank.slots = 900;
    for held in sim.world.bank.instances.values_mut() {
        (held.ql, held.best) = (ql(goods), ql(goods));
    }
    // A tool of each kind an upgrade uses that no new world starts with.
    for (_, profile) in content.improve.iter() {
        for step in &profile.steps {
            if let ImproveStep::Tool(kind) = step.uses
                && gear::best_tool(content, &sim.world, &sim.world.bank, (kind, None)).is_none()
            {
                let of_kind = |d: &ItemDef| d.tool.as_ref().is_some_and(|t| t.kind == kind);
                let (item, _) = there(content.items.iter().find(|(_, d)| of_kind(d)));
                sim.world.grant(content, item, 1, ql(goods));
            }
        }
        let steps = profile.steps.iter().filter_map(|s| match s.uses {
            ImproveStep::Material(tag) => Some(tag),
            ImproveStep::Tool(_) | ImproveStep::Inputs => None,
        });
        for tag in steps.chain([profile.restore]) {
            // What is used until the player says otherwise.
            let mut of = content.items_with_tag[&tag].iter();
            let asked = |i: ItemId| content.items.get(i).asked.contains(&tag);
            let item = *there(of.find(|&&i| !asked(i)));
            sim.world.bank.stacks.retain(|key, _| key.item != item);
            sim.world.bank.put(item, Rarity::Common, 90_000, ql(goods));
        }
    }
    let thing = InstanceId(sim.world.next_instance);
    let (item, _) = there(content.items.find(id));
    sim.world.grant(content, item, 1, ql(from));
    (sim, thing)
}

/// A saw repaired by the player's word and later by the work has two numbers, as it was
/// counted between: the report of the time away has one row of it (ticket 0742).
#[test]
fn a_tool_repaired_twice_is_told_of_once() {
    let content = content();
    let (mut sim, saw) = at(&content, 1, (50, 50), "saw", 50);
    let (item, _) = there(content.items.find("saw"));
    there(sim.world.bank.instances.get_mut(&saw)).ql = ql(41);
    let (planks, _) = there(content.actions.find("saw_plank_birch"));
    let (logs, _) = there(content.items.find("log_birch"));
    sim.world.bank.put(logs, Rarity::Common, 90_000, ql(50));
    let first = (planks, None, Until::Forever);
    let repair = there(improve::action_for(&content, item));
    let repair = (repair, Some(saw), Until::QlAtLeast(ql(50)));
    for (action, target, until) in [first, repair] {
        done(sim.apply(&Command::Start {
            action,
            target,
            until,
        }));
    }
    done(sim.apply(&Command::Away { seconds: 36_000 }));
    let over = done(sim.apply(&Command::CatchUp { steps: 36_000 * 60 }));
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    let of_saw = |id: &&InstanceId| report.thing(&sim.world, **id) == Some(item);
    let numbers = report.restored.keys().filter(of_saw).count();
    assert!(numbers > 1, "{:?}", report.restored);
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let text = Text::over(&ctx, &content.text);
    let view = away_view(report, &sim, &text, &Fmt::of(&ctx));
    let rows = view.sections.iter().flat_map(|s| &s.rows);
    let rows: Vec<_> = rows
        .filter(|r| r.id == "saw" && r.value == "Repaired")
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    let all: u32 = report
        .restored
        .iter()
        .filter(|(id, _)| of_saw(id))
        .map(|(_, back)| back.0)
        .sum();
    assert_eq!(rows[0].raw, (0, i64::from(all)));
}

/// The quality of the best of `item` there is: a thing done with is counted among those
/// alike, by another number.
fn best(sim: &Sim, item: rules::ItemId) -> Ql {
    let all = sim.world.bank.instances.of(item);
    all.map(|(_, i)| i.ql).max().unwrap_or_default()
}

/// The passes and minutes that upgrading `id` from one quality to another
/// takes, and the skill it teaches: the mean of a few seeds.
fn upgrade(
    content: &Arc<Content>,
    (skill, goods): (u32, u32),
    id: &str,
    (from, to): (u32, u32),
) -> (u64, u64, u64) {
    const SEEDS: u64 = 4;
    let (item, _) = there(content.items.find(id));
    let action = there(improve::action_for(content, item));
    let trained = content.actions.get(action).skill;
    let (mut passes, mut steps, mut taught) = (0, 0, 0);
    for seed in 0..SEEDS {
        let (mut sim, thing) = at(content, seed, (skill, goods), id, from);
        done(sim.apply(&Command::Start {
            action,
            target: Some(thing),
            until: Until::QlAtLeast(ql(to)),
        }));
        while !matches!(sim.world.activity, Activity::Idle) {
            let events = done(sim.apply(&Command::Advance { steps: 600 }));
            let ended = events
                .iter()
                .filter(|e| matches!(e, Event::Improved { .. }));
            passes += ended.count() as u64;
            assert!(
                sim.world.now.0 < 40 * HOUR,
                "{id} {from} to {to} at {skill}"
            );
        }
        assert!(best(&sim, item) >= ql(to));
        steps += sim.world.now.0;
        taught += u64::from(sim.world.skill(trained).0 - Pts::points(skill).0);
    }
    (passes / SEEDS, steps / SEEDS / (HOUR / 60), taught / SEEDS)
}

/// The table of `docs/design/quality.md` §5: within a fifth of it.
#[test]
fn upgrading_takes_the_time_the_design_says() {
    let content = content();
    let near = |got: u64, want: u64, what: &str| {
        assert!(got.abs_diff(want) * 5 <= want, "{what}: {got}, not {want}");
    };
    for (skill, goods, span, passes, minutes, tenths) in [
        (15, 15, (10, 30), 16, 21, 45),
        (35, 35, (30, 50), 33, 35, 25),
        (55, 55, (50, 70), 103, 90, 28),
        (80, 80, (70, 90), 271, 181, 11),
        // Poor goods, and better ones.
        (35, 12, (30, 50), 43, 46, 32),
        (35, 48, (30, 50), 29, 31, 22),
    ] {
        let what = format!("{span:?} at {skill} with {goods}");
        let got = upgrade(&content, (skill, goods), "hatchet", span);
        near(got.0, passes, &what);
        near(got.1, minutes, &what);
        near(got.2 / 100_000, tenths, &what);
    }
}

/// Copper an hour of making is worth at quality 50, all it uses made too, by
/// the skill (docs/design/economy.md).
const FAIR_HOUR: [(u32, u64); 6] = [
    (5, 4_200),
    (15, 5_400),
    (35, 9_600),
    (55, 20_700),
    (80, 42_900),
    (95, 55_200),
];

#[test]
fn upgrading_pays_a_fifth_of_making_at_most() {
    let content = content();
    let sells = |item| {
        let mut offers = content.shops.iter().flat_map(|(_, s)| &s.offers);
        offers.any(|o| matches!(o.give, Give::Item { item: i, .. } if i == item))
    };
    let had = |item, skill: u32| {
        let gives = |d: &&ActionDef| d.outputs.iter().any(|o| o.item == item);
        let within = |r: &Req| !matches!(r, Req::Skill(_, at) if *at > Pts::points(skill));
        let mut makers = content.actions.iter().map(|(_, d)| d).filter(gives);
        sells(item) || makers.any(|d| d.requires.iter().all(within))
    };
    // The dearest thing of each trade that a maker of `skill` can have: made
    // at that level, or bought.
    let dearest = |skill: u32| {
        let mut dearest: BTreeMap<_, (Worth, &str)> = BTreeMap::new();
        let (sim, _) = at(&content, 1, (skill, skill), "hatchet", 10);
        for (item, def) in content.items.iter().filter(|(item, _)| had(*item, skill)) {
            if let Some(action) = improve::action_for(&content, item) {
                // A trade that waits for another's level.
                if !sim.unlocked(action) {
                    continue;
                }
                let profile = improve::profile(&content, content.actions.get(action), item);
                let steps = profile.is_some_and(|p| !p.steps.is_empty());
                if !steps {
                    continue;
                }
                let best = dearest.entry(action).or_insert((def.value, &def.id));
                *best = (*best).max((def.value, &def.id));
            }
        }
        dearest
    };
    assert!(dearest(5).len() >= 3 || !game::has_private_files());
    let sold = |id: &str, q: u32, n| {
        let (item, _) = content.items.find(id).expect(id);
        bank_cmd::sale_value(&content, item, ql(q), n).0
    };
    let mut over = Vec::new();
    // What an hour of making is worth at a skill, all it uses made too, at
    // quality 50 (docs/design/economy.md, *What an hour is worth*).
    for (skill, hour) in FAIR_HOUR {
        let (sim, _) = at(&content, 1, (skill, skill), "hatchet", 10);
        let by_ql = content.tuning.core.price_by_ql.at(i64::from(ql(skill).0));
        let making = by_ql.apply(hour);
        for (&action, (_, id)) in &dearest(skill) {
            let most = improve::limit(&content, &sim.world, action).0 / Ql::SCALE - 1;
            for from in (10..most).step_by(20) {
                let to = (from + 20).min(most);
                let (_, minutes, _) = upgrade(&content, (skill, skill), id, (from, to));
                let more = sold(id, to, 1) - sold(id, from, 1);
                let hourly = more * 60 / minutes.max(1);
                if hourly * 5 > making {
                    over.push(format!("{id} at {skill}: {hourly}, making {making}"));
                }
            }
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

/// Every tool, weapon and shield, the crude ones too, can be brought back
/// to its best by a trade's Upgrade tab, whatever its skill is.
#[test]
fn everything_that_wears_can_be_brought_back() {
    let content = content();
    let mut n = 0;
    for (item, def) in content.items.iter() {
        if def.tool.is_none() && def.equip.is_none() {
            // Jewelry never wears: upgrading only raises it.
            if let Some((profile, _)) = def.improve {
                let steps = &content.improve.get(profile).steps;
                assert!(!steps.is_empty(), "{} never wears", def.id);
            }
            continue;
        }
        n += 1;
        let (mut sim, thing) = at(&content, 1, (1, 20), &def.id, 30);
        there(sim.world.bank.instances.get_mut(&thing)).ql = ql(22);
        let action = there(improve::action_for(&content, item));
        done(sim.apply(&Command::Start {
            action,
            target: Some(thing),
            until: Until::QlAtLeast(ql(30)),
        }));
        // Eight points: two units, six seconds each.
        done(sim.apply(&Command::Advance { steps: 12 * 60 }));
        assert_eq!(best(&sim, item), ql(30), "{}", def.id);
        let mut left = sim.world.bank.instances.of(item);
        assert!(left.all(|(_, i)| i.ql == i.best), "{} is worn", def.id);
        assert!(matches!(sim.world.activity, Activity::Idle));
    }
    assert!(n > 25, "{n}");
}

/// The bound of `docs/design/quality.md` §6: a night of twelve hours with
/// nothing keeping gear up takes a tenth of a thing's quality at most,
/// whatever the work, and the same away as live.
#[test]
fn a_night_away_takes_a_tenth_of_a_things_quality_at_most() {
    const NIGHT: u32 = 12 * 3_600;
    let content = content();
    let steps = NIGHT * 60;
    let mut nights = Vec::new();
    for (action, def) in content.actions.iter() {
        // One action of each kind of tool, and the quickest.
        let Some(tool) = &def.tool else { continue };
        // What takes single things would need thousands of them in the bank.
        let single = def.inputs.iter().any(|input| match input {
            Input::Item { item, .. } => !content.items.get(*item).stack,
            Input::Tag { .. } => false,
        });
        nights.push((tool.kind, (single, def.min_time), action));
    }
    nights.sort_unstable();
    nights.dedup_by_key(|(kind, ..)| *kind);
    assert!(nights.len() > 8 || !game::has_private_files(), "{nights:?}");
    let off = Command::Setting(SettingCmd::Upkeep(false));
    let lost = |sim: &Sim| {
        for held in sim.world.bank.instances.values() {
            assert!(held.ql.0 >= held.best.0 * 9 / 10, "{held:?}");
        }
        let all = sim.world.bank.instances.values();
        all.map(|i| i.lost().0).max().unwrap_or(0)
    };
    for goods in [5, 100] {
        for &(kind, _, action) in &nights {
            let id = &content.actions.get(action).id;
            let mut tools = content.items.iter();
            let tool = tools.find(|(_, i)| i.tool.as_ref().is_some_and(|t| t.kind == kind));
            let (_, tool) = there(tool);
            let (mut sim, _) = at(&content, 3, (90, goods), &tool.id, goods);
            // Skilled enough for the work, with all it takes.
            for level in &mut sim.world.skills {
                *level = Pts::points(90);
            }
            for req in &content.actions.get(action).requires {
                match *req {
                    Req::Skill(skill, least) => {
                        let level = &mut sim.world.skills[usize::from(skill.0)];
                        *level = (*level).max(least);
                    }
                    // The boat that work goes by.
                    Req::Station(built) => {
                        sim.world.projects.built.insert(built, ql(goods));
                    }
                    _ => {}
                }
            }
            sim.world.kitchen.learned.insert(action);
            stock(&mut sim, action, goods);
            done(sim.apply(&off));
            let start = Command::Start {
                action,
                target: None,
                until: Until::Forever,
            };
            let started = sim.apply(&start);
            assert!(started.is_ok(), "{id}: {started:?}");
            let mut away = sim.clone();
            done(sim.apply(&Command::Advance { steps }));
            done(away.apply(&Command::Away {
                seconds: NIGHT.into(),
            }));
            done(away.apply(&Command::CatchUp { steps }));
            assert_eq!(away.hash(), sim.hash(), "{id}");
            assert!(matches!(sim.world.activity, Activity::Working(_)), "{id}");
            assert!(lost(&sim) > 0, "{id}");
        }
        // A fight wears a sword and a shield, death too.
        let (mut sim, _) = at(&content, 3, (90, goods), "hatchet", goods);
        for level in &mut sim.world.skills {
            *level = Pts::points(90);
        }
        done(sim.apply(&off));
        done(sim.apply(&Command::Fight(FightCmd::Engage {
            area: rules::combat::first_area(&content).unwrap(),
            creature: None,
        })));
        done(sim.apply(&Command::Advance { steps }));
        assert!(lost(&sim) > 0);
    }
}

/// Room and plenty of what `action` takes, and of nothing it makes too much.
fn stock(sim: &mut Sim, action: rules::ActionId, goods: u32) {
    let content = sim.content.clone();
    sim.world.bank.slots = u16::MAX;
    for input in &content.actions.get(action).inputs {
        let item = match input {
            Input::Item { item, .. } => *item,
            Input::Tag { tag, .. } => {
                let mut of = content.items_with_tag[tag].iter();
                *there(of.find(|&&i| {
                    let def = content.items.get(i);
                    def.stack && !def.asked.contains(tag)
                }))
            }
        };
        if content.items.get(item).stack {
            let bank = &mut sim.world.bank;
            bank.put(item, Rarity::Common, 9_000_000, ql(goods));
        } else {
            sim.world.grant(&content, item, 9_000, ql(goods));
        }
    }
}

#[test]
fn all_that_upgrading_takes_can_be_had_without_a_fight() {
    let content = content();
    let made = content.actions.iter().flat_map(|(_, d)| d.gives(&content));
    let sold = content.shops.iter().flat_map(|(_, s)| &s.offers);
    let sold = sold.filter_map(|o| match o.give {
        Give::Item { item, .. } => Some(item),
        _ => None,
    });
    let had: Vec<_> = made.chain(sold).collect();
    for (_, profile) in content.improve.iter() {
        // A station's own material is what it was built from.
        let steps = profile.steps.iter().map(|s| s.uses);
        let steps = steps.filter(|&uses| uses != ImproveStep::Inputs);
        for uses in steps.chain([ImproveStep::Material(profile.restore)]) {
            let fits = |item: &rules::ItemId| {
                let def = content.items.get(*item);
                match uses {
                    ImproveStep::Material(tag) => def.tags.contains(&tag),
                    ImproveStep::Tool(kind) => def.tool.as_ref().is_some_and(|t| t.kind == kind),
                    ImproveStep::Inputs => false,
                }
            };
            assert!(had.iter().any(fits), "{}: {uses:?}", profile.id);
        }
    }
}
