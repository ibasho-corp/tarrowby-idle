//! What gives each item (ticket 0615): every piece of work, crop, shop, foe
//! and casket that can bring one, and how many on average. Worked out from
//! the content once, so what asks where a thing is had reads a short list and
//! never the whole game.

use std::collections::BTreeMap;

use super::Content;
use super::kinds::action::{ActionDef, ActionKind, Input, Output};
use super::kinds::loot::{LootDef, LootRow};
use super::kinds::shop::Give;
use crate::ids::{ActionId, AreaId, CasketId, CreatureId, CropId, ItemId, LootId, ShopId};
use crate::units::{Chance, mul_div};

/// The thousandths of one unit.
pub const ONE: u64 = 1_000;

/// Something that gives an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Giver {
    /// A piece of work.
    Work {
        /// The action.
        action: ActionId,
        /// Whether it is what the work is done for: one of its outputs, or
        /// what a walk or a cast that makes nothing else finds. What a
        /// patient gives for a cure is a present.
        own: bool,
    },
    /// A tree of the grove, once it is old.
    Tree(ActionId),
    /// A crop's harvest.
    Crop(CropId),
    /// An offer of a shop, by its place.
    Offer(ShopId, u16),
    /// A creature of an area, killed: what it drops, or what its corpse gives.
    Foe(AreaId, CreatureId),
    /// A great beast of an area.
    Beast(AreaId, CreatureId),
    /// A casket, opened.
    Casket(CasketId),
}

/// A [`Giver`], and how much it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gives {
    /// What gives it.
    pub by: Giver,
    /// How many one success brings on average, in thousandths.
    pub milli: u64,
}

/// What gives each item.
pub type Givers = BTreeMap<ItemId, Vec<Gives>>;

/// The middle of a count's span, in thousandths.
fn middle((least, most): (u32, u32)) -> u64 {
    (u64::from(least) + u64::from(most)) * ONE / 2
}

/// How many of each item `table` gives on average, in thousandths.
fn drawn(table: &LootDef) -> BTreeMap<ItemId, u64> {
    let weights = table.entries.iter().map(|r| u64::from(r.weight));
    let total = u64::from(table.nothing) + weights.sum::<u64>();
    let mut out = BTreeMap::new();
    let mut add = |row: &LootRow, milli: u64| *out.entry(row.item).or_default() += milli;
    for row in &table.always {
        add(row, middle(row.count));
    }
    for row in &table.entries {
        let rolls = u64::from(table.rolls) * u64::from(row.weight);
        add(row, mul_div(middle(row.count), rolls, total.max(1)));
    }
    out.retain(|_, milli| *milli > 0);
    out
}

/// Whether `def` uses up cures and makes none: a patient is looked after, and
/// what comes of it is a present.
fn treats(content: &Content, def: &ActionDef) -> bool {
    let cure = |item: &ItemId| content.items.get(*item).cure.is_some();
    let used = |input: &Input| matches!(input, Input::Item { item, .. } if cure(item));
    !def.inputs.is_empty()
        && def.inputs.iter().all(used)
        && !def.outputs.iter().any(|out| cure(&out.item))
}

/// What a table brings on average, in thousandths.
pub fn table(content: &Content, loot: LootId) -> BTreeMap<ItemId, u64> {
    drawn(content.loot.get(loot))
}

/// What a creature leaves, in thousandths of one on average.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Leaves {
    /// What it drops, its corpse too.
    pub drops: Vec<(ItemId, u64)>,
    /// What butchering its corpse gives.
    pub cuts: Vec<(ItemId, u64)>,
}

/// What each corpse is cut into.
type Cuts = BTreeMap<ItemId, Vec<(ItemId, u64)>>;

/// What one success of a work's `output` brings.
fn brings(output: &Output) -> u64 {
    let (chance, one) = (u64::from(output.chance.0), u64::from(Chance::ONE.0));
    mul_div(middle(output.count), chance, one)
}

fn butchered(content: &Content) -> Cuts {
    let mut cut = Cuts::new();
    let actions = content.actions.iter().map(|(_, def)| def);
    for def in actions.filter(|def| def.kind == ActionKind::Butcher) {
        if let [Input::Item { item, .. }] = def.inputs[..] {
            let own = cut.entry(item).or_default();
            own.extend(def.outputs.iter().map(|o| (o.item, brings(o))));
        }
    }
    cut
}

/// What `creature` leaves.
pub fn leaves(content: &Content, creature: CreatureId) -> Leaves {
    leaves_of(content, creature, &butchered(content))
}

fn leaves_of(content: &Content, foe: CreatureId, cut: &Cuts) -> Leaves {
    let row = content.creatures.get(foe);
    let left = row.corpse.map(|corpse| (corpse, ONE));
    // What only one with a prefix leaves: an alpha's ear.
    let prefixes = row.prefixes.iter().map(|&p| content.prefixes.get(p));
    let all: u64 = prefixes.clone().map(|p| u64::from(p.weight)).sum();
    let more = prefixes.filter_map(|p| Some((p.extra?, u64::from(p.weight))));
    let more = more.flat_map(|(loot, weight)| {
        let share = move |n| mul_div(n, weight, all.max(1));
        let drops = table(content, loot).into_iter();
        drops.map(move |(item, n)| (item, share(n)))
    });
    let own = table(content, row.loot).into_iter();
    let drops: Vec<(ItemId, u64)> = own.chain(left).chain(more).collect();
    let cuts = drops.iter().flat_map(|&(item, milli)| {
        let parts = cut.get(&item).into_iter().flatten();
        parts.map(move |&(part, each)| (part, mul_div(milli, each, ONE)))
    });
    Leaves {
        cuts: cuts.collect(),
        drops,
    }
}

/// What gives each item of `content`.
#[must_use]
pub(super) fn of(content: &Content) -> Givers {
    let mut out = Givers::new();
    let mut add = |item: ItemId, by: Giver, milli: u64| {
        if milli > 0 {
            out.entry(item).or_default().push(Gives { by, milli });
        }
    };
    let table = |loot: LootId| drawn(content.loot.get(loot));
    let cut = butchered(content);
    for (action, def) in content.actions.iter() {
        let present = treats(content, def);
        for output in &def.outputs {
            let milli = brings(output);
            let own = !present;
            add(output.item, Giver::Work { action, own }, milli);
        }
        // Looking after a field or a herd is not done for what turns up at it.
        let own = def.only_finds() && def.kind != ActionKind::Tend;
        for (item, milli) in def.extra.map_or_default(table) {
            if def.outputs.iter().all(|o| o.item != item) {
                add(item, Giver::Work { action, own }, milli);
            }
        }
        if let Some(heart) = def.tree.as_ref().and_then(|t| t.heart) {
            add(heart, Giver::Tree(action), ONE);
        }
    }
    for (id, crop) in content.crops.iter() {
        add(crop.item, Giver::Crop(id), ONE);
    }
    for (shop, def) in content.shops.iter() {
        for (n, offer) in (0u16..).zip(&def.offers) {
            if let Give::Item { item, .. } = offer.give {
                add(item, Giver::Offer(shop, n), ONE);
            }
        }
    }
    for (area, def) in content.areas.iter() {
        let foes = def.foes.iter().filter(|(_, weight)| *weight > 0);
        let foes = foes.map(|&(foe, _)| (foe, Giver::Foe(area, foe)));
        let beasts = def.beasts.iter();
        let beasts = beasts.map(|&(foe, _)| (foe, Giver::Beast(area, foe)));
        for (foe, by) in foes.chain(beasts) {
            let Leaves { drops, cuts } = leaves_of(content, foe, &cut);
            for (item, milli) in drops.into_iter().chain(cuts) {
                add(item, by, milli);
            }
        }
    }
    for (id, casket) in content.caskets.iter() {
        for (item, milli) in table(casket.loot) {
            add(item, Giver::Casket(id), milli);
        }
        if let Some((chance, loot)) = casket.only {
            for (item, milli) in table(loot) {
                let milli = mul_div(milli, u64::from(chance.0), u64::from(Chance::ONE.0));
                add(item, Giver::Casket(id), milli);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;

    #[test]
    fn each_thing_knows_what_gives_it() {
        let content = fixtures::tiny();
        let gives = |id: &str| {
            let (item, _) = content.items.find(id).unwrap_or_else(|| panic!("{id}"));
            content.givers.get(&item).cloned().unwrap_or_default()
        };
        let (fell, _) = content.actions.find("fell_birch").unwrap();
        let birch = gives("log_birch");
        let work = Giver::Work {
            action: fell,
            own: true,
        };
        assert!(birch.iter().any(|g| g.by == work), "{birch:?}");
        assert!(birch.iter().any(|g| matches!(g.by, Giver::Foe(..))));
        assert!(matches!(gives("saw")[0].by, Giver::Offer(..)));
        assert_eq!(gives("hatchet"), []);
    }
}
