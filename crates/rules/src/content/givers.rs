//! What gives each item (ticket 0615): every piece of work, crop, shop, foe
//! and casket that can bring one, and how many on average. Worked out from
//! the content once, so what asks where a thing is had reads a short list and
//! never the whole game.

use std::collections::BTreeMap;

use super::Content;
use super::kinds::action::{ActionDef, ActionKind, Input};
use super::kinds::loot::LootDef;
use super::kinds::shop::Give;
use crate::combat::{self, spawn};
use crate::grove;
use crate::ids::{ActionId, AreaId, CasketId, CreatureId, CropId, ItemId, LootId, ShopId};
use crate::loot;
use crate::rarity::sure;
use crate::units::{Chance, Mult, mul_div};
use crate::veins;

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
        /// patient gives for a cure is a present, unless it is only for selling:
        /// then it is their pay.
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
    /// How often one success brings some, and how many.
    pub share: Share,
    /// Whether it is cut from what `by` leaves.
    pub cut: bool,
}

/// What gives each item.
pub type Givers = BTreeMap<ItemId, Vec<Gives>>;

/// How often something comes, and how many at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// The chance that any comes.
    pub chance: Chance,
    /// The fewest and the most there are where some come.
    pub count: (u32, u32),
    /// How many come on average, in billionths.
    average: u64,
}

impl Share {
    /// One, every time.
    pub const ONE: Share = Share {
        chance: Chance::ONE,
        count: (1, 1),
        average: Chance::ONE.0 as u64,
    };

    /// `count` as often as `chance`.
    #[must_use]
    pub fn of((least, most): (u32, u32), chance: Chance) -> Share {
        let one = |n: u32| u64::from(n) * u64::from(chance.0);
        // A wrong content file may have them the other way round.
        let (least, most) = (least.min(most), least.max(most));
        let all = u64::from(most - least) + 1;
        // A count of none is no hit: it comes less often.
        let (shown, some) = if least == 0 {
            (most.min(1), all - 1)
        } else {
            (least, all)
        };
        Share {
            chance: part(chance.0.into(), some, all),
            count: (shown, most),
            average: one(least).midpoint(one(most)),
        }
    }

    /// How many come on average, in thousandths.
    #[must_use]
    pub fn milli(&self) -> u64 {
        // A third of three is one: what the divisions cut off is put back.
        (self.average + 1_000) / (u64::from(Chance::ONE.0) / ONE)
    }

    /// Whether some always come.
    #[must_use]
    pub fn sure(&self) -> bool {
        self.chance >= Chance::ONE
    }

    /// What comes of this and `other`, each by its own luck.
    fn and(self, other: Share) -> Share {
        if self.chance.0 == 0 || other.chance.0 == 0 {
            return if self.chance.0 == 0 { other } else { self };
        }
        let one = Chance::ONE.0;
        let [a, b] = [self, other].map(|s| u64::from(one - s.chance.0.min(one)));
        let least = match (self.sure(), other.sure()) {
            (true, true) => self.count.0 + other.count.0,
            (true, false) => self.count.0,
            (false, true) => other.count.0,
            (false, false) => self.count.0.min(other.count.0),
        };
        Share {
            chance: Chance(one - part(a, b, one.into()).0),
            count: (least, self.count.1 + other.count.1),
            average: self.average + other.average,
        }
    }

    /// What comes of it `n` times over.
    fn times(self, n: u32) -> Share {
        (0..n).fold(Share::default(), |all, _| all.and(self))
    }

    /// It, only as often as `chance`.
    fn only(self, chance: Chance) -> Share {
        let own = u64::from(chance.0);
        one_of(&[(self, own)], Chance::ONE.0.into())
    }
}

/// `n` of `of` parts of `whole`, as a chance.
fn part(whole: u64, n: u64, of: u64) -> Chance {
    Chance(u32::try_from(mul_div(whole, n, of.max(1))).unwrap_or(u32::MAX))
}

/// What comes where one of `all` does, each as often as its weight of `total`.
fn one_of(all: &[(Share, u64)], total: u64) -> Share {
    let some = all
        .iter()
        .filter(|(s, weight)| s.chance.0 > 0 && *weight > 0);
    // Summed before it is divided: what every one of them brings is sure.
    let sum = |of: fn(&Share) -> u64| {
        let all = some
            .clone()
            .map(|(s, w)| u128::from(of(s)) * u128::from(*w));
        u64::try_from(all.sum::<u128>() / u128::from(total.max(1))).unwrap_or(u64::MAX)
    };
    let counts = some.clone().map(|(s, _)| s.count);
    let least = counts.clone().map(|(least, _)| least).min();
    Share {
        chance: part(sum(|s| s.chance.0.into()), 1, 1),
        count: (
            least.unwrap_or(0),
            counts.map(|(_, most)| most).max().unwrap_or(0),
        ),
        average: sum(|s| s.average),
    }
}

/// What a table brings of each item.
type Shares = BTreeMap<ItemId, Share>;

/// Adds `share` of `item` to `all`, each by its own luck.
fn put(all: &mut Shares, item: ItemId, share: Share) {
    let own = all.entry(item).or_default();
    *own = own.and(share);
}

/// What `table` brings, rolled as a drop is ([`crate::loot::drops`]) with `bonus`.
fn drawn(table: &LootDef, bonus: Mult) -> Shares {
    let weights = table.entries.iter().map(|r| u64::from(r.weight));
    let total = loot::nothing(table, bonus) + weights.sum::<u64>();
    let mut once: BTreeMap<ItemId, Vec<(Share, u64)>> = BTreeMap::new();
    for row in &table.entries {
        let own = once.entry(row.item).or_default();
        own.push((Share::of(row.count, Chance::ONE), row.weight.into()));
    }
    let rolled = |all: Vec<_>| one_of(&all, total).times(table.rolls.into());
    let mut out: Shares = once.into_iter().map(|(i, all)| (i, rolled(all))).collect();
    for row in &table.always {
        put(&mut out, row.item, Share::of(row.count, Chance::ONE));
    }
    out.retain(|_, share| share.chance.0 > 0);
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

/// What a creature leaves, over all the ways it comes: plain or with a prefix.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// What it drops, its corpse too.
    pub drops: Vec<(ItemId, Share)>,
    /// What butchering its corpse gives.
    pub cuts: Vec<(ItemId, Share)>,
}

/// What each corpse is cut into.
pub type Cuts = BTreeMap<ItemId, Vec<(ItemId, Share)>>;

/// What the corpses of `content` are cut into.
#[must_use]
pub fn butchered(content: &Content) -> Cuts {
    let mut cut = Cuts::new();
    let actions = content.actions.iter().map(|(_, def)| def);
    for def in actions.filter(|def| def.kind == ActionKind::Butcher) {
        if let [Input::Item { item, .. }] = def.inputs[..] {
            let own = cut.entry(item).or_default();
            let parts = def.outputs.iter();
            own.extend(parts.map(|o| (o.item, Share::of(o.count, o.chance))));
        }
    }
    cut
}

/// Of each item: the share of each way its creature comes, that way's weight, and
/// whether it leaves its loot once.
type Ways = BTreeMap<ItemId, Vec<(Share, u64, bool)>>;

/// What a kill of `foe` leaves, by the tables a kill rolls ([`combat::tables`]) and
/// the prefixes a spawn draws ([`spawn::kinds`]). The counts are those of one that
/// leaves its loot once; how often and how many on average is of them all.
#[must_use]
pub fn left(content: &Content, foe: CreatureId, cut: &Cuts) -> Left {
    let mut kinds: Vec<_> = spawn::kinds(content, foe).collect();
    kinds.retain(|(_, weight)| *weight > 0);
    if kinds.is_empty() {
        kinds.push((None, 1));
    }
    let total = kinds.iter().map(|(_, weight)| u64::from(*weight)).sum();
    let [mut drops, mut cuts] = [Ways::new(), Ways::new()];
    for (prefix, weight) in kinds {
        let once = prefix.is_none_or(|p| content.prefixes.get(p).rolls <= 1);
        let (bonus, tables) = combat::tables(content, (foe, prefix));
        let [mut own, mut parts] = [Shares::new(), Shares::new()];
        for table in tables {
            for (item, share) in drawn(content.loot.get(table), bonus) {
                put(&mut own, item, share);
            }
        }
        for (corpse, share) in &own {
            for &(item, each) in cut.get(corpse).into_iter().flatten() {
                let (least, most) = share.count;
                let some = (least..=most).map(|n| (each.times(n), 1));
                let some = one_of(&some.collect::<Vec<_>>(), u64::from(most - least) + 1);
                put(&mut parts, item, some.only(share.chance));
            }
        }
        for (all, own) in [(&mut drops, own), (&mut cuts, parts)] {
            for (item, share) in own {
                let ways = all.entry(item).or_default();
                ways.push((share, weight.into(), once));
            }
        }
    }
    let over_all = |ways: Vec<(Share, u64, bool)>| {
        let all: Vec<_> = ways.iter().map(|&(s, w, _)| (s, w)).collect();
        let once = ways.iter().filter(|(.., once)| *once);
        let once: Vec<_> = once.map(|&(s, w, _)| (s, w)).collect();
        let of = if once.is_empty() { &all } else { &once };
        Share {
            count: one_of(of, total).count,
            ..one_of(&all, total)
        }
    };
    let [drops, cuts] = [drops, cuts].map(|all| {
        let all = all.into_iter().map(|(item, ways)| (item, over_all(ways)));
        all.collect()
    });
    Left { drops, cuts }
}

/// What gives each item of `content`.
#[must_use]
pub(super) fn of(content: &Content) -> Givers {
    let mut out = Givers::new();
    let mut push = |item: ItemId, by: Giver, share: Share, cut: bool| {
        let milli = share.milli();
        if milli > 0 {
            let own = out.entry(item).or_default();
            own.push(Gives {
                by,
                milli,
                share,
                cut,
            });
        }
    };
    let table = |loot: LootId| drawn(content.loot.get(loot), Mult::ONE);
    let cut = butchered(content);
    for (action, def) in content.actions.iter() {
        let present = treats(content, def);
        let mut finds = def.extra.map_or_default(table);
        for output in &def.outputs {
            let mut share = Share::of(output.count, output.chance);
            // Worms dug for may turn up beside those as well.
            if let Some(more) = finds.remove(&output.item) {
                share = share.and(more);
            }
            let own = !present || content.only_sold.contains(&output.item);
            push(output.item, Giver::Work { action, own }, share, false);
        }
        // Looking after a field or a herd is not done for what turns up at it, nor is a
        // trail followed for its small finds.
        let own = def.only_finds() && def.kind != ActionKind::Tend && def.trail.is_none();
        for (item, share) in finds {
            push(item, Giver::Work { action, own }, share, false);
        }
        // A searched vein may be a pure seam: told at the level from which they come.
        if let (Some(mine), Some(lump)) = (def.seeks, content.tuning.seams.item) {
            let chance = veins::first_seam(content, mine);
            let share = Share::of((1, 1), chance);
            push(lump, Giver::Work { action, own: false }, share, false);
        }
        if let Some(heart) = def.tree.as_ref().and_then(|t| t.heart) {
            push(heart, Giver::Tree(action), Share::ONE, false);
        }
        if let Some((clear, chance)) = grove::clear_odds(content, action) {
            let share = Share::of((1, 1), chance);
            push(clear, Giver::Tree(action), share, false);
        }
        if let Some((signs, leaves, count)) = def.trail {
            let share = Share::of((count, count), Chance(Chance::ONE.0 / signs));
            // Ordinary hides come from the hunt first: a trail is one more way to them.
            let own = sure::is_sure(content, leaves);
            push(leaves, Giver::Work { action, own }, share, false);
        }
    }
    for (id, crop) in content.crops.iter() {
        push(crop.item, Giver::Crop(id), Share::ONE, false);
    }
    for (shop, def) in content.shops.iter() {
        for (n, offer) in (0u16..).zip(&def.offers) {
            if let Give::Item { item, .. } = offer.give {
                push(item, Giver::Offer(shop, n), Share::ONE, false);
            }
        }
    }
    for (area, def) in content.areas.iter() {
        let foes = def.foes.iter().filter(|(_, weight)| *weight > 0);
        let foes = foes.map(|&(foe, _)| (foe, Giver::Foe(area, foe)));
        let beasts = def.beasts.iter();
        let beasts = beasts.map(|&(foe, _)| (foe, Giver::Beast(area, foe)));
        for (foe, by) in foes.chain(beasts) {
            let Left { drops, cuts } = left(content, foe, &cut);
            for (all, cut) in [(drops, false), (cuts, true)] {
                for (item, share) in all {
                    push(item, by, share, cut);
                }
            }
        }
    }
    for (id, casket) in content.caskets.iter() {
        let mut all = table(casket.loot);
        if let Some((chance, loot)) = casket.only {
            for (item, share) in table(loot) {
                put(&mut all, item, share.only(chance));
            }
        }
        for (item, share) in all {
            push(item, Giver::Casket(id), share, false);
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
