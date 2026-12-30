//! Buying from shops (`docs/architecture.md` §7.3; ticket 0406): items,
//! bank slots and upgrades, each offer at its content price.
//!
//! An offer's price grows by its `growth` with each purchase, floored at
//! each step (`20.00c`, `×1.5`: 20, 30, 45, 67.5 copper...), and each purchase
//! costs that in whole copper, rounded up. What costs less than a copper, or no
//! whole number of them, comes in a pack ([`packs`]): one purchase then gives
//! several and costs whole copper. An offer with
//! a `limit` sells that many times in all; an upgrade sells once. Buying
//! `count` at once costs the sum of the next `count` prices. What was
//! bought is counted per offer in the world (`Shops`), so prices hold
//! across saves; lessons are counted by their skill ([`crate::lessons`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::shop::{Give, Offer};
use crate::event::{Event, Sink};
use crate::ids::{InstanceId, ShopId, Table};
use crate::lessons;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Rarity, StackKey, World};
use crate::units::{Coins, Pts, Worth};

/// What the player asks of a shop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopCmd {
    /// Buys offer number `offer` of `shop` `count` times.
    Buy {
        /// The shop.
        shop: ShopId,
        /// Its offer, by place.
        offer: u16,
        /// How many times.
        count: u32,
    },
}

/// What has been bought from each shop: purchases by offer place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shops {
    /// Purchases of each offer, by shop and offer place.
    pub bought: BTreeMap<ShopId, BTreeMap<u16, u32>>,
}

impl Shops {
    /// Whether nothing has been bought (a world that never bought hashes
    /// and saves as one from before shops counted).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bought.is_empty()
    }

    /// How many times offer `offer` of `shop` has been bought.
    #[must_use]
    pub fn count(&self, shop: ShopId, offer: u16) -> u32 {
        self.bought
            .get(&shop)
            .and_then(|o| o.get(&offer))
            .copied()
            .unwrap_or(0)
    }
}

/// How many times `offer`, number `place` of `shop`, has been bought.
#[must_use]
pub fn bought(world: &World, shop: ShopId, place: u16, offer: &Offer) -> u32 {
    match offer.give {
        Give::Lesson(skill) => world.lessons.count(skill),
        _ => world.shops.count(shop, place),
    }
}

/// Makes packs of the items sold for less than a copper or a part of one: the fewest
/// units whose price in whole copper is at most a tenth over what they are worth, the
/// most of them that copper buys. Of a single thing, which a slot each takes, as many
/// as one copper buys, and just one of what costs more.
pub(crate) fn packs(content: &mut Content) {
    let items = &content.items;
    let shops = content.shops.iter().map(|(_, own)| {
        let mut own = own.clone();
        for offer in &mut own.offers {
            if let Give::Item { item, .. } = offer.give {
                offer.pack = pack(offer.price, items.get(item).stack);
            }
        }
        (own.id.clone(), own)
    });
    content.shops = Table::new(shops.collect::<Vec<_>>());
}

/// How many of what costs `price` each come in a pack ([`packs`]).
fn pack(price: Worth, stacks: bool) -> u32 {
    let one = Worth::SCALE;
    if price.0.is_multiple_of(one) || (!stacks && price.0 > one) {
        return 1;
    }
    let of = |copper: u64| copper * one / price.0;
    let fair = |copper: &u64| {
        let (paid, worth) = (copper * one, of(*copper) * price.0);
        worth > 0 && (paid - worth) * 10 <= worth
    };
    let first = price.copper_up().0;
    // A hundred times the price is whole copper, so one is fair by then.
    let found = (first..=price.0.max(1)).find(|copper| !stacks || fair(copper));
    u32::try_from(of(found.unwrap_or(price.0)))
        .unwrap_or(1)
        .max(1)
}

/// What purchase number `n` (from 0) of `offer` costs, all of its pack: whole copper.
#[must_use]
pub fn cost_at(offer: &Offer, n: u32) -> Coins {
    cost(offer, price_at(offer, n))
}

/// What one purchase of `offer` costs at `price` for each of its pack.
fn cost(offer: &Offer, price: Worth) -> Coins {
    Worth(price.0.saturating_mul(offer.pack.into())).copper_up()
}

/// The price of `offer`'s purchase number `n` (from 0), of each of its pack: its first
/// price grown `n` times, floored at each step.
#[must_use]
pub fn price_at(offer: &Offer, n: u32) -> Worth {
    let mut price = offer.price.0;
    for _ in 0..n {
        let next = offer.growth.apply(price);
        if next == price {
            // A fixed point (no growth, nothing, or the most there is).
            break;
        }
        price = next;
    }
    Worth(price)
}

/// What buying `offer` `count` more times costs after `bought` purchases: each in
/// whole copper, so many at once cost what they do one by one.
#[must_use]
pub fn total_price(offer: &Offer, bought: u32, count: u32) -> Coins {
    let mut price = price_at(offer, bought).0;
    let mut total: u64 = 0;
    for i in 0..count {
        let one = cost(offer, Worth(price)).0;
        total = total.saturating_add(one);
        let next = offer.growth.apply(price);
        if next == price {
            // Every later purchase costs the same: no need to step.
            let rest = u64::from(count - i - 1);
            return Coins(total.saturating_add(one.saturating_mul(rest)));
        }
        price = next;
    }
    Coins(total)
}

/// How many more times `offer` sells: its limit less what was bought (an
/// upgrade sells once, and a skill at its most has no use for a lesson), or
/// `None` with no limit.
#[must_use]
pub fn left(world: &World, offer: &Offer, bought: u32) -> Option<u32> {
    if let Give::Upgrade(id) = &offer.give {
        return Some(u32::from(!world.upgrades.contains(id)));
    }
    if matches!(offer.give, Give::Lesson(skill) if world.skill(skill) >= Pts::MAX) {
        return Some(0);
    }
    offer
        .limit
        .map(|limit| u32::from(limit).saturating_sub(bought))
}

/// Whether the bank has room for what buying `offer` gives.
#[must_use]
pub fn fits(content: &Content, world: &World, offer: &Offer) -> bool {
    match offer.give {
        Give::Item { item, ql } => {
            if content.items.get(item).stack {
                world.bank.has_room_for(
                    content,
                    StackKey {
                        item,
                        rarity: Rarity::Common,
                        tier: world.bank.tier_of(item, ql),
                    },
                )
            } else {
                true
            }
        }
        Give::BankSlots(_) | Give::Upgrade(_) | Give::Lesson(_) => true,
    }
}

/// Applies `cmd`: an unknown shop or offer is `Unknown`; an unmet
/// requirement `Locked`; past the limit `sold_out`; `NotEnoughCoins` for
/// the whole price; an item that doesn't fit `BankFull`.
pub(crate) fn apply(sim: &mut Sim, cmd: &ShopCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let ShopCmd::Buy { shop, offer, count } = *cmd;
    let content = sim.content.clone();
    if shop.0 >= content.shops.len() {
        return Err(Refusal::Unknown);
    }
    let Some(def) = content.shops.get(shop).offers.get(usize::from(offer)) else {
        return Err(Refusal::Unknown);
    };
    if count == 0 {
        return Err(Refusal::Rule("refused.no_count"));
    }
    if let Some(req) = sim.first_unmet(&def.requires) {
        return Err(Refusal::Locked(req.clone()));
    }
    let world = &mut sim.world;
    let bought = bought(world, shop, offer, def);
    if left(world, def, bought).is_some_and(|left| count > left) {
        return Err(Refusal::Rule(match def.give {
            Give::Lesson(_) => lessons::REFUSED_NO_MORE,
            _ => "refused.sold_out",
        }));
    }
    let need = total_price(def, bought, count);
    if world.coins < need {
        return Err(Refusal::NotEnoughCoins { need });
    }
    if !fits(&content, world, def) {
        return Err(Refusal::BankFull);
    }
    world.coins = Coins(world.coins.0 - need.0);
    match &def.give {
        Give::Item { item, ql } => {
            let first = InstanceId(world.next_instance);
            let count = def.pack.saturating_mul(count);
            world.grant(&content, *item, count, *ql);
            crate::gear::take_up(&content, world, first);
            sink.push(Event::Bought {
                item: *item,
                count: u64::from(count),
                ql: (*ql).clamp(crate::units::Ql::MIN_MADE, crate::units::Ql::MAX),
            });
        }
        Give::BankSlots(n) => {
            let more = u32::from(*n).saturating_mul(count);
            let slots = u32::from(world.bank.slots).saturating_add(more);
            world.bank.slots = u16::try_from(slots).unwrap_or(u16::MAX);
        }
        Give::Upgrade(id) => {
            world.upgrades.insert(id.clone());
        }
        Give::Lesson(_) => {}
    }
    let n = match def.give {
        Give::Lesson(skill) => world.lessons.learned.entry(skill).or_default(),
        _ => (world.shops.bought.entry(shop).or_default())
            .entry(offer)
            .or_default(),
    };
    *n = n.saturating_add(count);
    // What is free moves no coins.
    if need.0 > 0 {
        sink.push(Event::Coins {
            delta: i64::try_from(need.0).map_or(i64::MIN, |paid| -paid),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;
    use crate::units::{Mult, Ql};
    use shuyi_core::TurnRules;

    fn sim() -> Sim {
        Sim::new(fixtures::tiny(), 5)
    }

    fn buy(sim: &mut Sim, offer: u16, count: u32) -> Result<Vec<Event>, Refusal> {
        sim.apply(&crate::Command::Shop(ShopCmd::Buy {
            shop: ShopId(0),
            offer,
            count,
        }))
    }

    fn offer(price: u64, growth: u32) -> Offer {
        Offer {
            give: Give::BankSlots(1),
            price: Worth(price),
            pack: 1,
            growth: Mult(growth),
            limit: None,
            requires: Vec::new(),
        }
    }

    #[test]
    fn prices_grow_and_floor_at_each_step() {
        let o = offer(2_000, 15_000);
        let prices: Vec<u64> = (0..5).map(|n| price_at(&o, n).0).collect();
        assert_eq!(prices, [2_000, 3_000, 4_500, 6_750, 10_125]);
        // Each is paid in whole copper: 30, 45, and 67.5 made 68.
        assert_eq!(total_price(&o, 1, 3), Coins(30 + 45 + 68));
        let odd = offer(3, 15_000);
        // 3 -> 4.5 floored 4 -> 6.
        assert_eq!(price_at(&odd, 2), Worth(6));
        let flat = offer(150, Mult::SCALE);
        assert_eq!(total_price(&flat, 7, 1_000_000), Coins(2_000_000));
        let huge = offer(u64::MAX / 2, 30_000);
        assert_eq!(price_at(&huge, 1_000), Worth(u64::MAX));
        assert_eq!(total_price(&huge, 0, u32::MAX), Coins(u64::MAX));
    }

    #[test]
    fn buying_an_item_pays_and_grants_it() {
        let mut sim = sim();
        let coins = sim.world.coins;
        let used = sim.world.bank.used(&sim.content);
        let events = buy(&mut sim, 0, 2).unwrap();
        let saw = sim.content.items.find("saw").unwrap().0;
        assert_eq!(
            events,
            vec![
                Event::Bought {
                    item: saw,
                    count: 2,
                    ql: Ql(200_000)
                },
                Event::Coins { delta: -4 },
            ]
        );
        assert_eq!(sim.world.coins, Coins(coins.0 - 4));
        assert_eq!(
            sim.world.bank.used(&sim.content),
            used,
            "tools take no slot"
        );
        assert_eq!(sim.world.bank.instances.of(saw).count(), 1, "alike ones");
        let counts = sim.world.bank.instances.of_with(saw);
        assert_eq!(counts.map(|(_, _, n)| n).sum::<u64>(), 3);
        assert_eq!(sim.world.shops.count(ShopId(0), 0), 2);
    }

    #[test]
    fn what_is_free_moves_no_coins() {
        let mut sim = Sim::new(fixtures::with_upgrade(), 5);
        let shop = sim.content.shops.find("giver").unwrap().0;
        let buy = ShopCmd::Buy {
            shop,
            offer: 0,
            count: 1,
        };
        let events = sim.apply(&crate::Command::Shop(buy)).unwrap();
        assert!(matches!(events.as_slice(), [Event::Bought { .. }]));
    }

    #[test]
    fn bank_slots_grow_in_price_and_stop_at_their_limit() {
        let mut sim = sim();
        sim.world.coins = Coins(u64::MAX / 4);
        let slots = sim.world.bank.slots;
        buy(&mut sim, 1, 1).unwrap();
        assert_eq!(sim.world.bank.slots, slots + 8);
        let before = sim.world.coins;
        let events = buy(&mut sim, 1, 1).unwrap();
        assert_eq!(events, vec![Event::Coins { delta: -30 }]);
        assert_eq!(sim.world.coins, Coins(before.0 - 30));
        buy(&mut sim, 1, 18).unwrap();
        assert_eq!(sim.world.bank.slots, slots + 160);
        let hash = sim.hash();
        assert_eq!(buy(&mut sim, 1, 1), Err(Refusal::Rule("refused.sold_out")));
        assert_eq!(sim.hash(), hash);
    }

    #[test]
    fn refusals_change_nothing() {
        let mut sim = sim();
        let hash = sim.hash();
        assert_eq!(buy(&mut sim, 9, 1), Err(Refusal::Unknown));
        assert_eq!(buy(&mut sim, 0, 0), Err(Refusal::Rule("refused.no_count")));
        assert_eq!(
            buy(&mut sim, 1, 3),
            Err(Refusal::NotEnoughCoins {
                need: Coins(20 + 30 + 45)
            })
        );
        sim.world.coins = Coins(1_000_000);
        sim.world.bank.slots = sim.world.bank.used(&sim.content);
        let hash_full = sim.hash();
        assert_ne!(hash, hash_full);
        let log = Offer {
            give: Give::Item {
                item: sim.content.items.find("log_birch").unwrap().0,
                ql: Ql(200_000),
            },
            ..offer(10, Mult::SCALE)
        };
        assert!(
            !fits(&sim.content, &sim.world, &log),
            "a stack needs a slot"
        );
        let bad = sim.apply(&crate::Command::Shop(ShopCmd::Buy {
            shop: ShopId(7),
            offer: 0,
            count: 1,
        }));
        assert_eq!(bad, Err(Refusal::Unknown));
        assert_eq!(sim.hash(), hash_full);
        buy(&mut sim, 0, 1).expect("a tool takes no slot");
    }

    #[test]
    fn an_upgrade_sells_once() {
        let mut sim = sim();
        let o = Offer {
            give: Give::Upgrade("bigger_pockets".to_owned()),
            ..offer(10, Mult::SCALE)
        };
        assert_eq!(left(&sim.world, &o, 0), Some(1));
        sim.world.upgrades.insert("bigger_pockets".to_owned());
        assert_eq!(left(&sim.world, &o, 0), Some(0));
        assert_eq!(left(&sim.world, &offer(1, 1), 4), None);
    }
}
