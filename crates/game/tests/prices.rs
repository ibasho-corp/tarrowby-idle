//! What the game's own content is sold for (ticket 0719, ADR-0018): the sizes of a few
//! bundles, and that nothing a shop offers can be bought and sold back for a gain.

use std::sync::Arc;

use rules::bank_cmd::BankCmd;
use rules::content::kinds::shop::Give;
use rules::roads::Laid;
use rules::shop::total_price;
use rules::state::{Instance, Rarity, StackKey};
use rules::{Command, Content, Holding, ItemId, Ql, Sim, bundle, mods, trade};
use shuyi::core::TurnRules;

#[allow(dead_code)]
mod earnings;

const Q50: Ql = Ql(50 * Ql::SCALE);

fn content() -> Arc<Content> {
    match game::content_files::build(&game::game().bundle()) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

fn run(sim: &mut Sim, command: &Command) {
    let done = sim.apply(command);
    done.unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
}

/// A world with nothing in its bank, which has room for much.
fn empty(content: &Arc<Content>) -> Sim {
    let mut sim = Sim::new(content.clone(), 1);
    sim.world.bank.slots = u16::MAX;
    sim.world.bank.stacks.clear();
    sim.world.bank.instances.clear();
    sim
}

/// Keeps the best there can be of `item`, if it is a single thing: that is what is worn
/// or worked with, on both hands, and any other is free to go.
fn own(sim: &mut Sim, item: ItemId) {
    if sim.content.items.get(item).stack {
        return;
    }
    for _ in 0..2 {
        let id = sim.world.new_instance();
        let mut best = Instance::new(item, Ql::MAX);
        best.locked = true;
        sim.world.bank.instances.insert(id, best);
    }
}

/// What asks for the `item` in the bank that isn't [`own`]: a stack each, or any one of the
/// single things.
fn free(sim: &Sim, item: ItemId) -> Vec<Holding> {
    let bank = &sim.world.bank;
    let stacks = bank.stacks_of(item).map(|(key, _)| Holding::Stack(key));
    let single = bank.instances.of(item).find(|(_, i)| !i.locked);
    let single = single.map(|(id, _)| Holding::Instance(id));
    stacks.chain(single).collect()
}

/// Sells every one of `item` but [`own`], the cheap ones in bundles, and says what they
/// paid.
fn sell_all(sim: &mut Sim, item: ItemId) -> u64 {
    let before = sim.world.coins.0;
    for what in free(sim, item) {
        let count = u64::MAX;
        for cmd in [
            BankCmd::Sell { what, count },
            BankCmd::Bundle { what, count },
        ] {
            if sim.check(&Command::Bank(cmd.clone())).is_ok() {
                run(sim, &Command::Bank(cmd));
            }
        }
    }
    let bundles: Vec<StackKey> = sim.world.bank.bundles.keys().copied().collect();
    for key in bundles {
        let count = u64::MAX;
        run(sim, &Command::Bank(BankCmd::SellBundles { key, count }));
    }
    sim.world.coins.0 - before
}

#[test]
fn bundles_of_quality_50_are_as_large_as_was_decided() {
    let content = content();
    for (id, size, pays) in [
        ("nails", 125, 1),
        ("wool", 32, 1),
        ("garnet", 12, 1),
        ("hatchet", 3, 1),
        ("carved_button", 25, 1),
        ("wooden_comb", 7, 1),
        ("pewter_mug", 3, 1),
        ("small_crate", 3, 1),
    ] {
        let found = content.items.find(id);
        // Some of them are in the private files.
        if found.is_none() && !game::has_private_files() {
            continue;
        }
        let (item, _) = there(found);
        let mut sim = empty(&content);
        own(&mut sim, item);
        // One fewer is too few for a bundle.
        sim.world.grant(&content, item, size - 1, Q50);
        let what = free(&sim, item)[0];
        assert_eq!(there(bundle::offer(&sim, what)).most(), 0, "{id}");
        sim.world.grant(&content, item, 1, Q50);
        let offer = there(bundle::offer(&sim, what));
        assert_eq!((offer.size, offer.most()), (size.into(), 1), "{id}");
        assert_eq!(offer.pays(&sim, 1).0, pays, "{id}");
        assert_eq!(sell_all(&mut sim, item), pays, "{id}");
    }
    // Worth more than a copper: it sells by itself, and two bring three.
    let found = content.items.find("moonstone");
    if found.is_none() && !game::has_private_files() {
        return;
    }
    let (moonstone, _) = there(found);
    let mut sim = empty(&content);
    sim.world.grant(&content, moonstone, 2, Q50);
    let what = free(&sim, moonstone)[0];
    assert_eq!(bundle::offer(&sim, what), None);
    assert_eq!(sell_all(&mut sim, moonstone), 3);
}

/// By the best prices there are: every road built whole.
#[test]
fn nothing_bought_sells_back_for_a_gain() {
    let content = content();
    let mut rich = empty(&content);
    for (road, def) in content.roads.iter() {
        let stretches = def.stretches();
        rich.world
            .roads
            .laid
            .insert(road, Laid { stretches, part: 0 });
    }
    assert!(mods::prices(&content, &rich.world) > rules::Mult::ONE || !game::has_private_files());
    let (mut tried, mut cheap) = (0, 0);
    for (_, def) in content.shops.iter() {
        for offer in &def.offers {
            let Give::Item { item, ql } = offer.give else {
                continue;
            };
            let one = trade::cheap(&content, (item, Rarity::Common), ql);
            cheap += u32::from(one);
            let limit = offer.limit.map_or(u32::MAX, u32::from);
            // Few and many: a bundle's size is fitted to neither.
            for count in [1, 2, 3, 7, 50, 400].map(|n: u32| n.min(limit)) {
                let paid = total_price(offer, 0, count).0;
                let mut sim = rich.clone();
                own(&mut sim, item);
                sim.world.grant(&content, item, count * offer.pack, ql);
                let back = sell_all(&mut sim, item);
                let id = &content.items.get(item).id;
                assert!(back <= paid, "{count} times {id}: {paid}c, back {back}c");
                tried += 1;
            }
        }
    }
    assert!(
        (tried > 100 && cheap > 10) || !game::has_private_files(),
        "{tried} {cheap}"
    );
}

/// What sells only in bundles is told by one quality, below which all of it does.
#[test]
fn a_price_never_falls_as_quality_rises() {
    let content = content();
    for (item, def) in content.items.iter() {
        for rarity in [Rarity::Common, Rarity::Rare, Rarity::Supreme] {
            let cheap = trade::cheap_ones(&content, (item, rarity));
            for ql in (0..=Ql::MAX.0).step_by(3_333).map(Ql) {
                let one = trade::cheap(&content, (item, rarity), ql);
                assert_eq!(cheap(ql), one, "{} {rarity:?} at {ql:?}", def.id);
            }
        }
    }
}

/// Star sapphires are the last work of Prospecting and of cutting stones: at the level that
/// opens them, each earns a third to a half of the best work.
#[test]
fn a_star_sapphire_is_worth_finding() {
    let content = content();
    if content.actions.find("search_star_sapphire").is_none() && !game::has_private_files() {
        return;
    }
    let at = earnings::measure(&content, 80);
    let best = there(at.best.first()).copper;
    for id in ["search_star_sapphire", "cut_star_sapphire"] {
        let own = there(at.all.iter().find(|e| e.action == id));
        let share = own.copper / best;
        assert!(
            (0.33..=0.5).contains(&share),
            "{id}: {share:.2} of {best:.0}c"
        );
    }
}

/// The rule of `docs/design/economy.md` §2, by the limits in `balance/targets.ron`.
/// `--example worth -- spread` prints the whole ranking.
#[test]
fn no_work_earns_far_more_than_the_next() {
    // The public files alone have too few skills to compare.
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let limits = earnings::limits();
    let levels = earnings::levels(&content, &limits);
    assert!(levels.iter().all(|l| l.best.len() >= 10));
    let beasts = earnings::beasts(&content);
    assert!(beasts.len() > 5);
    let faults = earnings::faults(&limits, &levels, &beasts);
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// What a sure material makes Rare for certain never beats plain work (ticket 0788), by the
/// limit in `balance/targets.ron`. If it does, the wait for the material grows, and no price falls.
#[test]
fn a_sure_material_never_beats_the_best_work() {
    if !game::has_private_files() {
        return;
    }
    let content = content();
    let limits = earnings::limits();
    let uses = earnings::sure::uses(&content, &limits);
    for material in ["prime_hide", "pure_lump", "clear_heartwood"] {
        let last = uses.iter().rfind(|u| u.material == material);
        assert_eq!(there(last).level, 99, "{material}");
    }
    let faults = earnings::sure::faults(&limits, &uses);
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}
