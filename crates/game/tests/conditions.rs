//! The conditions a foe comes in (ticket 0310), on the game's content: with all
//! of them the average foe costs a fighter what it did with the first three.

use std::sync::Arc;

use rules::combat::{self, Foe, swing};
use rules::units::{Wounds, apply_mults};
use rules::{Content, CreatureId, PrefixId, Pts, Ql, Sim};
use shuyi::core::timer::Countdown;

/// The first three, with a plain foe's weight before them.
const FIRST: [(Option<&str>, u64); 4] = [
    (None, 60),
    (Some("hardy"), 20),
    (Some("sickly"), 15),
    (Some("alpha"), 1),
];

/// The game's content, or none on the public files alone, which have two
/// conditions.
fn content() -> Option<Arc<Content>> {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|errors| panic!("{errors:?}"));
    let there = content.prefixes.names.get("frenzied").is_some();
    there.then(|| Arc::new(content))
}

/// What `creature` in condition `prefix` costs in wounds, and how long it takes
/// to fell, each in parts of its own unit.
fn weighs(sim: &Sim, creature: CreatureId, prefix: Option<PrefixId>) -> (u64, u64) {
    let foe = Foe {
        creature,
        prefix,
        wounds: Wounds::ZERO,
        swing: Countdown::new(1),
    };
    let Some((mine, ..)) = swing::character(&sim.content, &sim.world, &foe) else {
        panic!("no weapon");
    };
    let dealt = apply_mults(mine.hit.0.into(), &mine.mults);
    let life = u64::from(combat::health(&sim.content, &foe).0);
    let time = life * 1_000_000_000 / dealt;
    let its = swing::foe(&sim.content, &sim.world, &foe);
    let hurts = apply_mults(its.hit.0.into(), &its.mults);
    (time * hurts / u64::from(its.steps) / 1_000, time)
}

/// The mean of [`weighs`] over `foes` by their weights.
fn mean(sim: &Sim, creature: CreatureId, foes: &[(Option<PrefixId>, u64)]) -> (u64, u64) {
    let all: u64 = foes.iter().map(|(_, weight)| weight).sum();
    let sum = foes.iter().fold((0, 0), |sum, &(prefix, weight)| {
        let (cost, time) = weighs(sim, creature, prefix);
        (sum.0 + cost * weight, sum.1 + time * weight)
    });
    (sum.0 / all, sum.1 / all)
}

#[test]
fn the_average_foe_is_as_strong_as_with_the_first_three_conditions() {
    let Some(content) = content() else {
        return;
    };
    let prefix = |id| {
        let there = content.prefixes.names.get(id);
        there.unwrap_or_else(|| panic!("no {id}"))
    };
    let first = FIRST.map(|(id, weight)| (id.map(prefix), weight));
    let mut all = Vec::new();
    for (_, area) in content.areas.iter() {
        // A fighter some levels past the place's first, its things as good.
        let level = area.level().whole() + 5;
        let mut sim = Sim::new(content.clone(), 1);
        sim.world.skills.fill(Pts::points(level.into()));
        for thing in sim.world.bank.instances.values_mut() {
            thing.ql = Ql(u32::from(level) * Ql::SCALE);
        }
        for &(creature, _) in &area.foes {
            let def = content.creatures.get(creature);
            let weight = |p: PrefixId| u64::from(content.prefixes.get(p).weight);
            let mut now = vec![(None, u64::from(content.tuning.combat.plain_weight))];
            now.extend(def.prefixes.iter().map(|&p| (Some(p), weight(p))));
            assert_eq!(now.len(), 8, "{}", def.id);
            let (was, is) = (mean(&sim, creature, &first), mean(&sim, creature, &now));
            let of = |is: u64, was: u64| is * 1_000 / was;
            all.push((def.id.as_str(), of(is.0, was.0), of(is.1, was.1)));
        }
    }
    let average = |by: fn(&(&str, u64, u64)) -> u64| {
        all.iter().map(by).sum::<u64>() / u64::try_from(all.len()).unwrap()
    };
    let (cost, time) = (average(|a| a.1), average(|a| a.2));
    assert!((970..=1_030).contains(&cost), "wounds {cost}: {all:?}");
    assert!((970..=1_030).contains(&time), "time {time}: {all:?}");
    for (id, cost, time) in &all {
        assert!((950..=1_050).contains(cost), "{id}: {all:?}");
        assert!((950..=1_050).contains(time), "{id}: {all:?}");
    }
}

/// The weight of a plain foe stands in one file and those of the conditions in
/// others, which the private files may replace: they have to be of one measure.
#[test]
fn a_foe_is_plain_about_half_the_time() {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|errors| panic!("{errors:?}"));
    let plain = u64::from(content.tuning.combat.plain_weight);
    for (_, area) in content.areas.iter() {
        for &(creature, _) in &area.foes {
            let def = content.creatures.get(creature);
            let weights = def.prefixes.iter().map(|&p| content.prefixes.get(p).weight);
            let share = plain * 100 / (plain + weights.map(u64::from).sum::<u64>());
            assert!((40..=70).contains(&share), "{}: {share}%", def.id);
        }
    }
}

#[test]
fn an_alpha_stays_about_one_foe_in_a_hundred_and_no_great_beast_has_a_condition() {
    let Some(content) = content() else {
        return;
    };
    let plain = u64::from(content.tuning.combat.plain_weight);
    let alpha = content.prefixes.names.get("alpha").unwrap();
    for (_, area) in content.areas.iter() {
        for &(creature, _) in &area.foes {
            let def = content.creatures.get(creature);
            let weights = def.prefixes.iter().map(|&p| content.prefixes.get(p).weight);
            let all = plain + weights.map(u64::from).sum::<u64>();
            let one_in = all / u64::from(content.prefixes.get(alpha).weight);
            assert!((90..=100).contains(&one_in), "{}: {one_in}", def.id);
        }
        if let Some((beast, _)) = area.beast {
            assert_eq!(content.creatures.get(beast).prefixes, []);
        }
    }
}
