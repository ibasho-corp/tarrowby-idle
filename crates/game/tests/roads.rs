//! The game's own roads (ticket 0227): with every one laid nothing bought
//! sells at a gain, each helps work the game has, and a night's laying is the
//! same live and away. A build without the private files has one road.

use std::sync::Arc;

use rules::content::kinds::action::Input;
use rules::content::kinds::shop::Give;
use rules::mods::{Op, Sel, Target};
use rules::roads::{self, Laid};
use rules::state::{Rarity, Until};
use rules::{Command, Content, Pts, Ql, Sim, mods, rarity};
use shuyi::core::TurnRules;

/// The game's content, the private files' rows included where there are any.
fn content() -> Arc<Content> {
    let built = game::content_files::build(&game::game().bundle());
    Arc::new(built.unwrap_or_else(|errors| panic!("{errors:?}")))
}

/// Every road laid to its end.
fn all_laid(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(Arc::clone(content), 3);
    for (road, def) in content.roads.iter() {
        let stretches = def.stretches();
        let laid = Laid { stretches, part: 0 };
        sim.world.roads.laid.insert(road, laid);
    }
    sim
}

#[test]
fn nothing_bought_sells_at_a_gain_with_every_road_laid() {
    let content = content();
    let sim = all_laid(&content);
    let better = mods::prices(&content, &sim.world);
    for (_, shop) in content.shops.iter() {
        for offer in &shop.offers {
            let Give::Item { item, ql } = offer.give else {
                continue;
            };
            let sold = rarity::sells_for(&content, (item, Rarity::Common), ql, 100, better).0;
            let name = &content.items.get(item).id;
            assert!(sold < offer.price.0 * 100 || sold == 0, "{name}: {sold}");
        }
    }
}

#[test]
fn every_road_helps_work_there_is_and_two_never_the_same() {
    let content = content();
    let mut helped = Vec::new();
    for (_, road) in content.roads.iter() {
        for gives in &road.gives {
            assert!(matches!(gives.op, Op::Pct(p) if p != 0), "{}", road.id);
            match gives.target {
                Target::Speed(Sel::Skill(skill)) => {
                    assert!(content.actions_of_skill.contains_key(&skill), "{}", road.id);
                    helped.push(Some(skill));
                }
                Target::Prices => helped.push(None),
                ref other => panic!("{}: {other:?}", road.id),
            }
        }
    }
    let all = helped.len();
    helped.sort();
    helped.dedup();
    assert_eq!(helped.len(), all, "a place with two roads");
    assert!(all > 0);
}

#[test]
fn a_night_of_laying_is_the_same_live_and_away_and_never_ends_in_silence() {
    let content = content();
    let mut sim = Sim::new(Arc::clone(&content), 11);
    sim.world.skills.fill(Pts::points(100));
    sim.world.bank.slots = 500;
    for (_, road) in content.roads.iter() {
        for grade in &road.grades {
            for input in &content.actions.get(grade.lay).inputs {
                let item = match input {
                    Input::Item { item, .. } => *item,
                    Input::Tag { tag, .. } => content.items_with_tag[tag][0],
                };
                sim.world.grant(&content, item, 700, Ql(40 * Ql::SCALE));
            }
        }
    }
    let tools: Vec<_> = content
        .items
        .iter()
        .filter(|(_, d)| d.tool.is_some())
        .collect();
    for (item, _) in tools {
        sim.world.grant(&content, item, 1, Ql(40 * Ql::SCALE));
    }
    let (road, _) = roads::in_order(&content)[0];
    let action = roads::lay_now(&content, &sim.world, road).unwrap_or_else(|| panic!("laid"));
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap_or_else(|e| panic!("{e:?}"));
    let hours = 11;
    let mut live = sim.clone();
    let mut told = Vec::new();
    for _ in 0..hours * 60 {
        let events = live.apply(&Command::Advance { steps: 3_600 });
        told.extend(events.unwrap_or_else(|e| panic!("{e:?}")));
    }
    let away = Command::Away {
        seconds: hours * 3_600,
    };
    sim.apply(&away).unwrap_or_else(|e| panic!("{e:?}"));
    let steps = u32::MAX;
    let over = sim.apply(&Command::CatchUp { steps });
    let over = over.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(sim.world, live.world);
    let laid: u32 = live
        .world
        .roads
        .laid
        .values()
        .map(|l| u32::from(l.stretches))
        .sum();
    assert!(laid > 0);
    let Some(rules::Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    assert_eq!(
        report.roads.values().map(|&n| u32::from(n)).sum::<u32>(),
        laid
    );
    let ended = told
        .iter()
        .filter(|e| matches!(e, rules::Event::Stopped { .. }));
    assert_eq!(live.world.activity.is_idle(), ended.count() > 0);
    assert_eq!(live.world.activity.is_idle(), report.stopped.is_some());
}
