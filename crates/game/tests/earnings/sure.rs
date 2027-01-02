//! What the three sure materials (ticket 0765) are worth at each level: the dearest thing one
//! unit makes Rare or better for certain, against the hours of work the unit takes.
//!
//! ```text
//! price   = the thing's price x the mean over the tiers a sure material gives
//! an hour = (price - what else is bought) / (hours for a unit + hours for the rest of the recipe)
//! ```
//!
//! Where the thing is the one part whose rarity another keeps (a pickaxe's head), that one is
//! as rare for certain (ticket 0789), so it counts as a use too, with the work of both.
//!
//! What comes beside a unit (ore, small finds, logs) is not in it.

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::content::kinds::action::{ActionDef, Input};
use rules::rarity::{gives, pass, sure};
use rules::state::Rarity;
use rules::units::Chance;
use rules::{ActionId, Content, ItemId, Ql, Sim, grove, veins};

use super::{
    Cost, HOUR, Limits, Row, Worked, cost, middle, odds, opens, real, sale, sale_between, worked,
};

/// The dearest use of a sure material at a level.
pub struct Use {
    pub material: String,
    pub level: u32,
    /// The hours a unit takes at the best pace there is at the level.
    pub wait: f64,
    /// What makes the thing.
    pub action: String,
    /// What the thing sells for on average over the tiers, in copper.
    pub price: f64,
    /// Copper an hour.
    pub hour: f64,
    /// The best work of the level, copper an hour.
    pub best: f64,
}

impl Use {
    pub fn share(&self) -> f64 {
        self.hour / self.best
    }
}

/// The hours of tries at `action` until one works.
fn tries(sim: &Sim, action: ActionId) -> Option<f64> {
    let plan = sim.plan(action, None).ok()?;
    Some(f64::from(plan.steps) / HOUR / odds(plan.chance))
}

/// The hours the whole trail `action` takes.
pub(super) fn trail(sim: &Sim, action: ActionId) -> Option<f64> {
    let (signs, ..) = sim.content.actions.get(action).trail?;
    Some(tries(sim, action)? * f64::from(signs))
}

/// The hours of searching for what `mine` mines and mining it that bring one lump, for one who
/// has found so many veins of it that they grow no more (the sizes are those of `rules::veins`).
fn seam(sim: &Sim, mine: ActionId, level: u32) -> Option<f64> {
    let content = &sim.content;
    let search = veins::search_for(content, mine).filter(|&s| sim.unlocked(s))?;
    let mut world = sim.world.clone();
    world.veins.found.insert(mine, 20);
    let chance = odds(veins::seam_odds(content, &world, mine)?);
    let size = middle(content.actions.get(mine).vein.as_ref()?.size);
    let size = size * 5.0 * (1.0 + f64::from(level) / 100.0) * 1.25;
    let twice = 1.0 + odds(sim.plan(mine, None).ok()?.double);
    Some((tries(sim, search)? + tries(sim, mine)? * size / twice) / chance)
}

/// The least hours a unit of each sure material takes at `level`.
fn waits(sim: &Sim, level: u32) -> BTreeMap<ItemId, f64> {
    let content = &sim.content;
    let mut all = BTreeMap::new();
    let mut add = |item: ItemId, hours: f64| {
        let least = all.entry(item).or_insert(hours);
        *least = hours.min(*least);
    };
    for (action, def) in content.actions.iter().filter(|(a, _)| sim.unlocked(*a)) {
        if let (Some((_, leaves, _)), Some(hours)) = (def.trail, trail(sim, action)) {
            add(leaves, hours);
        }
        if let (Some(lump), Some(hours)) = (content.tuning.seams.item, seam(sim, action, level)) {
            add(lump, hours);
        }
        if let (Some((clear, chance)), true) = (
            grove::clear_odds(content, action),
            grove::ancients(content, &sim.world, action),
        ) {
            let old = real(grove::stands(content, action, grove::Fell::Ancient)) / HOUR;
            let places = real(grove::open(content, &sim.world) as u64);
            add(clear, old / odds(chance) / places);
        }
    }
    all
}

/// What a thing's price is multiplied by, on average over the tiers.
fn times(content: &Content, item: ItemId) -> f64 {
    let tiers = [Rarity::Rare, Rarity::Supreme, Rarity::Fantastic];
    let each = tiers
        .into_iter()
        .zip(sure::odds(content, [Chance::ZERO; 3]));
    let one = f64::from(rules::units::Mult::SCALE);
    each.map(|(tier, chance)| odds(chance) * f64::from(gives::price(content, item, tier).0) / one)
        .sum()
}

/// What a success of `row` costs without one unit of the input `is_it` finds. What
/// has no cost in `of` (an old tree's heartwood, a great beast's hide) counts at its price.
fn rest(
    (at, of): (&Worked, &BTreeMap<ItemId, Cost>),
    row: &Row,
    def: &ActionDef,
    is_it: impl FnMut(&Input) -> bool,
) -> Option<Cost> {
    let input = def.inputs.iter().position(is_it)?;
    let (Input::Item { count, .. } | Input::Tag { count, .. }) = &def.inputs[input];
    let mut uses = row.uses.clone();
    uses.get_mut(input)?.1 *= 1.0 - 1.0 / f64::from((*count).max(1));
    let whole = cost(row.hours, &uses, of, at.hour)?;
    let hits = row.gives.first()?.1;
    Some(Cost {
        hours: whole.hours / hits,
        money: whole.money / hits,
    })
}

/// The dearest use at a level of each sure material that can be had there, with the best
/// work of the level worth `best` copper an hour.
pub(super) fn dearest(at: &Worked, level: u32, best: f64) -> Vec<(ItemId, Use)> {
    let content = &at.sim.content;
    let mut costs = at.of.clone();
    for (item, _) in content.items.iter() {
        let money = sale(content, item, Ql(level * Ql::SCALE));
        costs.entry(item).or_insert(Cost { hours: 0.0, money });
    }
    let of = |(material, wait): (ItemId, f64)| {
        let rows = at.rows.iter();
        let rows = rows.map(|row| (row, content.actions.get(row.action)));
        let rows = rows.filter(|(_, def)| opens(def) <= level);
        // What it makes, and the cost without the unit.
        let made = rows.clone().filter_map(|(row, def)| {
            let is_it = |i: &Input| sure::stands_for(content, material, i);
            let rest = rest((at, &costs), row, def, is_it)?;
            sure::makes_one(content, def).then_some((row, def, rest))
        });
        let made: Vec<_> = made.collect();
        // What is as rare for certain as one of those, which is its part.
        let fitted = made.iter().flat_map(|(_, part, before)| {
            let part = part.outputs[0].item;
            let fits = rows.clone().filter(move |(_, def)| {
                sure::makes_one(content, def) && pass::one_part(content, def) == Some(part)
            });
            let costs = &costs;
            fits.filter_map(move |(row, def)| {
                let is_it = |i: &Input| matches!(i, Input::Item { item, .. } if *item == part);
                let own = rest((at, costs), row, def, is_it)?;
                let both = Cost {
                    hours: before.hours + own.hours,
                    money: before.money + own.money,
                };
                Some((row, def, both))
            })
        });
        let fitted: Vec<_> = fitted.collect();
        let all = made.iter().chain(&fitted).filter_map(|(row, def, rest)| {
            let out = def.outputs.first()?.item;
            let ql = at.sim.plan(row.action, None).ok()?.ql;
            let price = sale_between(content, out, ql) * times(content, out);
            let hour = (price - rest.money) / (wait + rest.hours) / 100.0;
            Some((def.id.clone(), price / 100.0, hour))
        });
        let (action, price, hour) = all.max_by(|a, b| a.2.total_cmp(&b.2))?;
        let dearest = Use {
            material: content.items.get(material).id.clone(),
            level,
            wait,
            action,
            price,
            hour,
            best,
        };
        Some((material, dearest))
    };
    waits(&at.sim, level).into_iter().filter_map(of).collect()
}

/// The dearest uses at each of the rule's levels, at the one from which pure seams come, and at 99.
pub fn uses(content: &Arc<Content>, limits: &Limits) -> Vec<Use> {
    let mut levels = limits.levels.clone();
    levels.extend([content.tuning.seams.from, 99]);
    let of = |level: u32| {
        let best = super::measure(content, level);
        let best = best.best.first().map_or(0.0, |e| e.copper);
        dearest(&worked(content, level), level, best)
    };
    let all = levels.into_iter().filter(|&l| l > 0).flat_map(of);
    all.map(|(_, one)| one).collect()
}

/// The uses that pass the limit.
pub fn faults(limits: &Limits, uses: &[Use]) -> Vec<String> {
    let past = uses.iter().filter(|u| u.share() > limits.sure);
    past.map(|u| {
        format!(
            "level {}: one {} in {:.1} hours makes {} worth {:.0}c, {:.0}c an hour: {:.0}% of the \
             best work ({:.0}c); at most {:.0}%. Make the wait for it longer, never the price lower.",
            u.level,
            u.material,
            u.wait,
            u.action,
            u.price,
            u.hour,
            u.share() * 100.0,
            u.best,
            limits.sure * 100.0,
        )
    })
    .collect()
}

/// The uses as lines to print.
pub fn lines(uses: &[Use]) -> impl Iterator<Item = String> + '_ {
    uses.iter().map(|u| {
        format!(
            "{:>3} {:<16} {:>5.1} h  {:<32} {:>7.0}c  {:>6.0}c an hour, {:>3.0}% of the best",
            u.level,
            u.material,
            u.wait,
            u.action,
            u.price,
            u.hour,
            u.share() * 100.0
        )
    })
}
