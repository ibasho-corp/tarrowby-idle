//! What a tier does and sells for (ticket 0233, `docs/design/quality.md` §7):
//! one table in the tuning, and one function a kind of thing.
//!
//! ```text
//! tool    attempts of its work quicker, by one more factor under the shortest
//!         time; quality added last to what it makes or gathers
//! weapon  one more damage multiplier          shield  added to the block chance
//! armour  added to the piece's part of what worn armour takes off
//! bed     more Rested                         meal    all it gives, and how long
//! at home counts as so many tens of quality more
//! ```

use serde::Deserialize;

use crate::content::{Content, GoneItem};
use crate::gear;
use crate::ids::{InstanceId, ItemId};
use crate::state::{Bank, Instance, Rarity};
use crate::units::{Chance, Dec, Mult, Ql, Steps, Worth, apply_mults};

/// What one tier gives.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierGives {
    /// How much faster work with the tool is.
    pub tool_speed: Dec<Mult>,
    /// The quality a tool adds to what it makes or gathers, and to its own
    /// when it helps an upgrade.
    pub tool_ql: Dec<Ql>,
    /// More damage by a weapon.
    pub damage: Dec<Mult>,
    /// More chance to block with a shield.
    pub block: Dec<Chance>,
    /// Less damage taken in a whole set of armour.
    pub armour: Dec<Mult>,
    /// More Rested earned in a bed.
    pub rested: Dec<Mult>,
    /// The tens of quality a thing counts for more at home.
    pub home: u32,
    /// What a meal gives is multiplied by this.
    pub meal: Dec<Mult>,
    /// How long a meal lasts.
    pub meal_lasts: Dec<Steps>,
    /// The work each unit used in a recipe teaches as much as.
    pub lesson: Dec<Steps>,
    /// The quality each adds to what is made, times its share of the units.
    pub lesson_ql: Dec<Ql>,
    /// The price of a thing that stacks is multiplied by this.
    pub sells_stack: u32,
    /// The price of a single thing and of food.
    pub sells_single: u32,
}

impl TierGives {
    /// The three tiers' numbers when the tuning doesn't say.
    pub(super) fn defaults() -> [TierGives; 3] {
        let share = |percent: u32| Dec(Mult(percent * 100));
        let row = |[speed, ql, damage, block, armour, rested, home]: [u32; 7],
                   (meal, hours): (u32, u64),
                   (minutes, better): (u64, u32),
                   (sells_stack, sells_single): (u32, u32)| TierGives {
            tool_speed: share(speed),
            tool_ql: Dec(Ql(ql * Ql::SCALE)),
            damage: share(damage),
            block: Dec(Chance(block * 10_000_000)),
            armour: share(armour),
            rested: share(rested),
            home,
            meal: share(meal),
            meal_lasts: Dec(Steps::secs(hours * 3_600)),
            lesson: Dec(Steps::secs(minutes * 60)),
            lesson_ql: Dec(Ql(better * Ql::SCALE)),
            sells_stack,
            sells_single,
        };
        [
            row([5, 3, 6, 3, 3, 25, 1], (150, 6), (15, 10), (50, 10)),
            row([10, 6, 12, 6, 6, 50, 2], (200, 12), (120, 20), (500, 100)),
            row(
                [20, 10, 20, 10, 10, 100, 3],
                (300, 48),
                (1_440, 30),
                (5_000, 1_000),
            ),
        ]
    }
}

/// What `tier` gives; `None` for common.
#[must_use]
pub fn of(content: &Content, tier: Rarity) -> Option<&TierGives> {
    let tuning = &content.tuning.rarity;
    match tier {
        Rarity::Common => None,
        Rarity::Rare => Some(&tuning.rare),
        Rarity::Supreme => Some(&tuning.supreme),
        Rarity::Fantastic => Some(&tuning.fantastic),
    }
}

/// The rarity of instance `id` (common if `bank` lacks it).
#[must_use]
pub fn tier_of(bank: &Bank, id: InstanceId) -> Rarity {
    let held = bank.instances.get(&id);
    held.map_or(Rarity::Common, |i| i.rarity)
}

/// How much faster a tool of `tier` makes its work, and the quality it adds.
#[must_use]
pub fn tool(content: &Content, tier: Rarity) -> (Mult, Ql) {
    of(content, tier).map_or((Mult::ZERO, Ql::ZERO), |g| (g.tool_speed.0, g.tool_ql.0))
}

/// How much more damage a weapon of `tier` deals.
#[must_use]
pub fn weapon(content: &Content, tier: Rarity) -> Mult {
    of(content, tier).map_or(Mult::ZERO, |g| g.damage.0)
}

/// What a shield of `tier` adds to the chance to block.
#[must_use]
pub fn shield(content: &Content, tier: Rarity) -> Chance {
    of(content, tier).map_or(Chance::ZERO, |g| g.block.0)
}

/// How much more a whole set of armour of `tier` takes off a blow.
#[must_use]
pub fn armour(content: &Content, tier: Rarity) -> Mult {
    of(content, tier).map_or(Mult::ZERO, |g| g.armour.0)
}

/// How much more Rested a bed of `tier` earns.
#[must_use]
pub fn bed(content: &Content, tier: Rarity) -> Mult {
    of(content, tier).map_or(Mult::ZERO, |g| g.rested.0)
}

/// The tens of quality a thing of `tier` counts for more at home
/// ([`crate::home::times`]).
#[must_use]
pub fn home(content: &Content, tier: Rarity) -> u32 {
    of(content, tier).map_or(0, |g| g.home)
}

/// What all a meal of `tier` gives is multiplied by, and how long it lasts if
/// that isn't the food's own time.
#[must_use]
pub fn meal(content: &Content, tier: Rarity) -> (Mult, Option<Steps>) {
    of(content, tier).map_or((Mult::ONE, None), |g| (g.meal.0, Some(g.meal_lasts.0)))
}

/// How good `held` is to work, fight or sleep with: its quality ([`gear::picked_at`]),
/// and what its tier is worth beside it. One of the free ones is worth less than any other, whatever
/// their qualities (ticket 0709).
#[must_use]
pub fn rank(content: &Content, held: &Instance) -> Ql {
    let (_, more) = tool(content, held.rarity);
    let own = gear::picked_at(content, held).0.saturating_add(more.0);
    if gear::rough(content, held.item) {
        // Below the least quality a thing is made at, and still in their order.
        return Ql(own / ROUGH);
    }
    Ql(own)
}

/// What the quality of a free thing is divided by when the game picks what is used.
const ROUGH: u32 = 1_000;

/// What the price of `item` is multiplied by at `tier`: more for a thing that
/// stacks, of which one is worth little.
#[must_use]
pub fn price(content: &Content, item: ItemId, tier: Rarity) -> Mult {
    let Some(g) = of(content, tier) else {
        return Mult::ONE;
    };
    let def = content.items.get(item);
    let stacks = def.stack && def.food.is_none();
    times(content, g, stacks, def.rare_sells)
}

/// What a tier that gives `g` multiplies the price of a thing by, one that
/// `stacks` or not, with its `own` number for a Rare one if it has any.
fn times(content: &Content, g: &TierGives, stacks: bool, own: Option<u32>) -> Mult {
    let of = |g: &TierGives| {
        if stacks {
            g.sells_stack
        } else {
            g.sells_single
        }
    };
    // An item's own number is Rare's: the higher tiers keep their distance.
    let times = own.map_or(of(g), |rare| {
        let first = of(&content.tuning.rarity.rare).max(1);
        rare.saturating_mul(of(g) / first)
    });
    Mult(times.saturating_mul(Mult::SCALE))
}

/// What `count` of `item` of `tier` and quality `ql` are worth to
/// the Trader, floored once (`bank_cmd::sale_value` for common ones), with no bonus to
/// prices. What a sale pays is whole copper: [`crate::trade`].
#[must_use]
pub fn worth(content: &Content, item: ItemId, tier: Rarity, ql: Ql, count: u64) -> Worth {
    sells_for(content, (item, tier), ql, count, Mult::ONE)
}

/// [`worth`] at `better` times the price (`mods::prices`), in the same one
/// floor.
#[must_use]
pub fn sells_for(
    content: &Content,
    (item, tier): (ItemId, Rarity),
    ql: Ql,
    count: u64,
    better: Mult,
) -> Worth {
    let value = content.items.get(item).value;
    let times = [price(content, item, tier), better];
    sale(content, value, times, ql, count)
}

/// The same for `item`, which is no more.
#[must_use]
pub fn gone_worth(content: &Content, item: GoneItem, tier: Rarity, ql: Ql, count: u64) -> Worth {
    let times = of(content, tier).map_or(Mult::ONE, |g| {
        times(content, g, !item.single, item.rare_sells)
    });
    sale(content, item.value, [times, Mult::ONE], ql, count)
}

/// What `count` things worth `value` sell for at `times` the price, each of them.
fn sale(content: &Content, value: Worth, [tier, better]: [Mult; 2], ql: Ql, count: u64) -> Worth {
    let core = &content.tuning.core;
    let by_ql = core.price_by_ql.at(i64::from(ql.0));
    let base = value.0.saturating_mul(count);
    Worth(apply_mults(base, &[by_ql, core.sell_ratio, tier, better]))
}
