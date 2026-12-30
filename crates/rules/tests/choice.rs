//! Many slots of the bank sold or turned into bundles in one go (ticket 0735): never what
//! is locked or in use, never more than was chosen, and for what was said before.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::{BankCmd, sale_of};
use rules::choice::{self, Chosen, Kept, Takes, kept};
use rules::content::{Content, ContentFile, fixtures};
use rules::in_use::InUse;
use rules::state::{Activity, Instance, Pick, Pile, Rarity, Stack, StackKey, Until, Way};
use rules::trade::Sale;
use rules::units::{Coins, Ql};
use rules::work::Source;
use rules::{Command, Event, Holding, InstanceId, ItemId, Refusal, Sim, bundle};
use shuyi_core::TurnRules;

const ALL: Ql = Ql(u32::MAX);

fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

fn item(sim: &Sim, name: &str) -> ItemId {
    sim.content
        .items
        .find(name)
        .unwrap_or_else(|| panic!("{name}"))
        .0
}

fn all_of(what: Holding) -> Chosen {
    Chosen {
        what,
        packed: false,
        from: Ql(0),
        to: ALL,
        count: u64::MAX,
    }
}

/// Two things worth nothing, and one that sells by itself.
const DREGS: &str = r#"(
    items: [
        (id: "slag", stack: true, weight: "1kg", value: "0", icon: "s"),
        (id: "shard", weight: "1kg", value: "0", icon: "s"),
        (id: "ring", weight: "10g", value: "90.00c", icon: "r"),
    ],
    text: {
        "item.slag": "Slag", "item.slag.about": "Slag.", "item.shard": "Shard",
        "item.shard.about": "A shard.", "item.ring": "Ring", "item.ring.about": "A ring.",
    },
)"#;

fn bank(sim: &mut Sim, cmd: BankCmd) -> Result<Vec<Event>, Refusal> {
    sim.apply(&Command::Bank(cmd))
}

/// A game with nothing in the bank, where a thing may sell by itself.
fn bare() -> Sim {
    let mut sim = Sim::new(fixtures::dear(&[]), 3);
    sim.world.bank.instances.clear();
    sim.world.equipped.clear();
    sim
}

/// `n` plain copies of `name`.
fn copies(sim: &mut Sim, name: &str, n: u64, at: Ql) -> StackKey {
    let item = item(sim, name);
    sim.world.bank.instances.add(&Instance::new(item, at), n);
    StackKey::common(item)
}

/// The slots of the bank there are to choose.
fn slots(sim: &Sim) -> Vec<(Holding, bool)> {
    let bank = &sim.world.bank;
    let stacks = bank.stacks.keys().map(|&key| Holding::Stack(key));
    let trays = bank.instances.copies().map(|((item, rarity), _)| {
        Holding::Stack(StackKey {
            rarity,
            ..StackKey::common(item)
        })
    });
    let own = bank.instances.own().keys().map(|&id| Holding::Instance(id));
    let loose = stacks.chain(trays).chain(own).map(|what| (what, false));
    let packed = bank.bundles.keys().map(|&key| (Holding::Stack(key), true));
    loose.chain(packed).collect()
}

#[test]
fn a_part_of_a_tray_and_of_a_stack_is_sold_by_its_quality() {
    let mut sim = bare();
    let key = copies(&mut sim, "saw", 5, ql(20));
    copies(&mut sim, "saw", 7, ql(40));
    let log = item(&sim, "log_birch");
    let stack = sim.world.bank.put(log, Rarity::Common, 4, ql(29));
    sim.world.bank.put(log, Rarity::Common, 6, ql(30));
    let below = |what| Chosen {
        to: ql(30),
        ..all_of(what)
    };
    let chosen = vec![below(Holding::Stack(key)), below(Holding::Stack(stack))];
    let said = choice::takes(&sim, &chosen);
    assert_eq!((said.units, said.sale.count), (9, 9));
    let before = sim.world.coins.0;
    let events = bank(&mut sim, BankCmd::SellMany(chosen)).unwrap();
    assert_eq!(sim.world.coins.0 - before, said.sale.pays.0);
    let sold = events.iter().filter(|e| matches!(e, Event::Sold { .. }));
    assert_eq!(sold.count(), 2, "one event for each thing");
    assert_eq!(sim.world.bank.count(stack), 6);
    let left = sim.world.bank.instances.copies_of(key.item, key.rarity);
    let left: Vec<_> = left.into_iter().flatten().map(|(_, c)| c.count).collect();
    assert_eq!(left, [7]);
}

/// A stack keeps its units by whole points of quality, and a cut lies between two of
/// them: no unit goes with a filter that doesn't show it, and both sides are all.
#[test]
fn a_cut_lies_between_the_whole_points_a_stack_keeps() {
    let mut sim = bare();
    let log = item(&sim, "log_birch");
    let points = Ql::SCALE;
    let mut stack = StackKey::common(log);
    let lots = [
        (3, 29 * points),
        (4, 30 * points - 1),
        (5, 30 * points),
        (6, 31 * points - 1),
        (7, 31 * points),
    ];
    for (n, at) in lots {
        stack = sim.world.bank.put(log, Rarity::Common, n, Ql(at));
    }
    let what = Holding::Stack(stack);
    let units = |from, to| {
        let one = Chosen {
            from,
            to,
            ..all_of(what)
        };
        choice::takes(&sim, &[one]).units
    };
    for (at, under) in [(29, 0), (30, 7), (31, 18), (32, 25)] {
        assert_eq!(units(Ql(0), ql(at)), under, "below {at}");
        assert_eq!(units(ql(at), ALL), 25 - under, "from {at}");
    }
}

#[test]
fn a_thing_named_as_itself_and_as_a_bundle_sells_once() {
    let mut sim = bare();
    let mut saw = Instance::new(item(&sim, "saw"), ql(40));
    saw.best = ql(60);
    let id = InstanceId(7);
    sim.world.bank.instances.insert(id, saw);
    // The better one is the saw in use.
    copies(&mut sim, "saw", 1, ql(90));
    let own = all_of(Holding::Instance(id));
    let once = choice::takes(&sim, &[own]);
    assert_eq!(once.sale.count, 1);
    let twice = vec![
        own,
        Chosen {
            packed: true,
            ..own
        },
    ];
    assert_eq!(choice::takes(&sim, &twice), once);
    let before = sim.world.coins.0;
    bank(&mut sim, BankCmd::SellMany(twice)).unwrap();
    assert_eq!(sim.world.coins.0 - before, once.sale.pays.0);
}

#[test]
fn what_is_locked_or_used_after_it_was_chosen_stays() {
    let mut sim = bare();
    let log = item(&sim, "log_birch");
    let stack = Holding::Stack(sim.world.bank.put(log, Rarity::Common, 4, ql(50)));
    let tray = Holding::Stack(copies(&mut sim, "saw", 3, ql(20)));
    let chosen = vec![all_of(stack), all_of(tray)];
    bank(
        &mut sim,
        BankCmd::Lock {
            what: stack,
            on: true,
        },
    )
    .unwrap();
    let used = InUse::of(&sim);
    assert_eq!(kept(&sim, &used, stack, false), Some(Kept::Locked));
    assert_eq!(kept(&sim, &used, tray, false), None);
    drop(used);
    bank(&mut sim, BankCmd::SellMany(chosen.clone())).unwrap();
    assert_eq!(sim.world.bank.count(StackKey::common(log)), 4);
    // Nothing is left that may go.
    let nothing = Err(Refusal::Rule("refused.nothing_to_sell"));
    let hash = sim.hash();
    assert_eq!(bank(&mut sim, BankCmd::SellMany(chosen.clone())), nothing);
    let few = Err(Refusal::Rule(bundle::REFUSED_TOO_FEW));
    assert_eq!(bank(&mut sim, BankCmd::BundleMany(chosen)), few);
    assert_eq!(sim.hash(), hash);
}

#[test]
fn what_is_worth_nothing_is_never_sold_by_a_choice() {
    let files = [
        ("tiny.ron", fixtures::TINY),
        ("parts.ron", fixtures::PARTS),
        ("upgrade.ron", fixtures::UPGRADE),
        ("pantry.ron", fixtures::PANTRY),
        ("dregs.ron", DREGS),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}"));
    let mut sim = Sim::new(Arc::new(content), 3);
    let slag = item(&sim, "slag");
    let slag = sim.world.bank.put(slag, Rarity::Common, 9, ql(50));
    let shard = copies(&mut sim, "shard", 4, ql(50));
    let dear = copies(&mut sim, "ring", 2, ql(50));
    let worthless = [slag, shard].map(|key| all_of(Holding::Stack(key)));
    let said = choice::takes(&sim, &worthless);
    assert_eq!((said.units, said.sale), (13, Sale::default()));
    assert_eq!((said.bundles, said.worthless), (0, 13));
    let before = sim.world.clone();
    assert!(bank(&mut sim, BankCmd::SellMany(worthless.to_vec())).is_err());
    assert_eq!(sim.world, before);
    // With what pays, only that goes.
    let mut all = worthless.to_vec();
    all.push(all_of(Holding::Stack(dear)));
    let said = choice::takes(&sim, &all);
    assert_eq!((said.units, said.sale.count), (15, 2));
    let coins = sim.world.coins.0;
    let events = bank(&mut sim, BankCmd::SellMany(all)).unwrap();
    let sales = events.iter().filter(|e| matches!(e, Event::Sold { .. }));
    assert_eq!(sales.count(), 1);
    assert_eq!(sim.world.coins.0 - coins, said.sale.pays.0);
    assert_eq!(there(&sim, Holding::Stack(slag)), 9);
    let left = |key: StackKey| {
        let things = sim.world.bank.instances.of_with(key.item);
        things.map(|(.., n)| n).sum::<u64>()
    };
    assert_eq!((left(shard), left(dear)), (4, 0));
}

#[test]
fn what_sells_only_in_bundles_goes_in_whole_ones() {
    let mut sim = Sim::new(fixtures::tiny(), 3);
    let log = item(&sim, "log_birch");
    let key = sim.world.bank.put(log, Rarity::Common, 1000, ql(50));
    let chosen = vec![all_of(Holding::Stack(key))];
    let said = choice::takes(&sim, &chosen);
    assert_eq!(said.units, 1000);
    // The bank's own numbers.
    let offer = bundle::offer(&sim, Holding::Stack(key)).unwrap();
    let own = (offer.most(), offer.pays(&sim, offer.most()));
    assert_eq!((said.bundles, said.bundles_pay), own);
    assert_eq!(
        (said.sale.count, said.sale.pays),
        (said.bundled, said.bundles_pay)
    );
    let mut at_once = sim.clone();
    bank(&mut at_once, BankCmd::SellMany(chosen.clone())).unwrap();
    assert_eq!(at_once.world.bank.count(key), 1000 - said.bundled);
    // What is left is too little for one.
    assert!(bank(&mut at_once, BankCmd::SellMany(chosen.clone())).is_err());
    bank(&mut sim, BankCmd::BundleMany(chosen)).unwrap();
    assert_eq!(sim.world.bank.bundled(key).0, said.bundles);
    let packed = Chosen {
        packed: true,
        ..all_of(Holding::Stack(key))
    };
    let before = sim.world.coins.0;
    bank(&mut sim, BankCmd::SellMany(vec![packed])).unwrap();
    assert_eq!(sim.world.coins.0 - before, said.bundles_pay.0);
    assert_eq!(at_once.world, sim.world);
}

#[test]
fn the_running_works_material_is_told_of() {
    let mut sim = Sim::new(fixtures::dear(&[]), 3);
    // Work that takes a material and can start with plenty of all there is.
    let content = sim.content.clone();
    let stacking = content.items.iter().filter(|(_, def)| def.stack);
    for (id, _) in stacking {
        sim.world.bank.slots = 500;
        sim.world.bank.put(id, Rarity::Common, 1000, ql(50));
    }
    let idle = sim.clone();
    let takes = |sim: &Sim, action| {
        let plan = sim.plan(action, None).ok()?;
        let one = plan.takes.iter().find_map(|take| match take.from {
            Source::Stack(key) => Some(key),
            Source::Instances(_) => None,
        });
        one.filter(|_| plan.missing.is_empty())
    };
    let found = content.actions.iter().find_map(|(action, _)| {
        let key = takes(&idle, action)?;
        let mut sim = idle.clone();
        let (target, until) = (None, Until::Forever);
        let start = Command::Start {
            action,
            target,
            until,
        };
        sim.apply(&start).ok()?;
        let works = matches!(sim.world.activity, Activity::Working(_));
        let used = InUse::of(&sim).uses(Holding::Stack(key));
        (works && !used).then_some((sim, key))
    });
    let (sim, key) = found.unwrap_or_else(|| panic!("no work takes a stack"));
    let sell = |key| BankCmd::SellMany(vec![all_of(Holding::Stack(key))]);
    assert!(sale_of(&sim, key, Pick::Worst, 1).count > 0);
    assert!(choice::stops_work(&sim, &sell(key)));
    assert!(!choice::stops_work(&idle, &sell(key)), "nothing runs");
    let mut chosen = all_of(Holding::Stack(key));
    chosen.count = 1;
    assert!(!choice::stops_work(&sim, &BankCmd::SellMany(vec![chosen])));
}

/// Something of the bank: which item, rarity, quality to the hundredth, how many, and
/// whether it is locked or a worn thing of its own.
type Put = (u16, bool, u32, u64, bool, bool);
/// Whether a slot is chosen, its span of quality, how many, and what happens to it after.
type Pickd = (bool, u32, u32, u64, u8);

fn filled(dear: bool, put: &[Put], bundles: bool) -> Sim {
    let content = if dear {
        fixtures::dear(&[])
    } else {
        fixtures::tiny()
    };
    let mut sim = Sim::new(content.clone(), 3);
    sim.world.bank.slots = 1000;
    let items: Vec<ItemId> = content.items.iter().map(|(id, _)| id).collect();
    for &(at, rare, hundredths, n, lock, own) in put {
        let item = items[usize::from(at) % items.len()];
        let rarity = if rare { Rarity::Rare } else { Rarity::Common };
        let at = Ql(hundredths * Ql::HUNDREDTH);
        let what = if content.items.get(item).stack {
            Holding::Stack(sim.world.bank.put(item, rarity, n, at))
        } else {
            let mut thing = Instance::new(item, at);
            thing.rarity = rarity;
            if own {
                // Worn: it was better once.
                thing.best = Ql(at.0 + Ql::HUNDREDTH);
                let id = sim.world.new_instance();
                sim.world.bank.instances.insert(id, thing);
                Holding::Instance(id)
            } else {
                sim.world.bank.instances.add(&thing, n);
                continue;
            }
        };
        if lock {
            let locked = bank(&mut sim, BankCmd::Lock { what, on: true });
            assert!(locked.is_ok(), "{what:?}");
        } else if bundles {
            // Some lie in bundles already.
            let _few = bank(&mut sim, BankCmd::Bundle { what, count: 1 });
        }
    }
    sim
}

/// How many units there are, by the item and rarity, the quality's whole points, and
/// whether they are in bundles.
fn count(sim: &Sim) -> BTreeMap<(ItemId, Rarity, bool, u32), u64> {
    let mut all: BTreeMap<_, u64> = BTreeMap::new();
    let bank = &sim.world.bank;
    let mut put = |key: (ItemId, Rarity, bool), at: Ql, n: u64| {
        *all.entry((key.0, key.1, key.2, at.0 / Ql::SCALE))
            .or_default() += n;
    };
    for (key, stack) in &bank.stacks {
        for lot in stack.lots() {
            put((key.item, key.rarity, false), lot.ql(), lot.count);
        }
    }
    for (_, thing, n) in bank.instances.entries() {
        put((thing.item, thing.rarity, false), thing.ql, n);
    }
    for (key, piles) in &bank.bundles {
        for lot in piles.iter().flat_map(|pile| pile.first(u64::MAX)) {
            put((key.item, key.rarity, true), lot.ql(), lot.count);
        }
    }
    all
}

/// Every single thing in use, and every locked or used stack with its count.
fn kept_now(sim: &Sim) -> Vec<(Holding, u64)> {
    let used = InUse::of(sim);
    let bank = &sim.world.bank;
    let stacks = bank
        .stacks
        .iter()
        .map(|(&key, s)| (Holding::Stack(key), s.locked, s.count));
    let things = bank.instances.entries();
    let things = things.map(|(id, i, _)| (Holding::Instance(id), i.locked, 1));
    let all = stacks.chain(things);
    all.filter(|&(what, locked, _)| locked || used.uses(what))
        .map(|(what, _, n)| (what, n))
        .collect()
}

fn there(sim: &Sim, what: Holding) -> u64 {
    match what {
        Holding::Stack(key) => sim.world.bank.count(key),
        Holding::Instance(id) => sim.world.bank.instances.count(id),
    }
}

/// Sells what of `slots` sells one by one with the buttons of each thing; what it paid.
fn sell_dear(sim: &mut Sim, slots: &[(Holding, bool)]) -> u64 {
    let had = sim.world.coins.0;
    // A thing of its own takes the plain ones like it along.
    for &(what, _) in slots.iter().rev() {
        let count = u64::MAX;
        let cmd = match what {
            Holding::Stack(key) => BankCmd::SellOf {
                key,
                pick: Pick::Worst,
                count,
            },
            Holding::Instance(_) => BankCmd::Sell { what, count },
        };
        let _none = bank(sim, cmd);
    }
    sim.world.coins.0 - had
}

/// Turns `chosen` into bundles and sells those; how many units went and what they paid.
fn sell_bundled(sim: &mut Sim, chosen: &[Chosen]) -> (u64, u64) {
    let had = sim.world.coins.0;
    if bank(sim, BankCmd::BundleMany(chosen.to_vec())).is_err() {
        return (0, 0);
    }
    let keys: Vec<_> = sim.world.bank.bundles.keys().copied().collect();
    let mut gone = 0;
    for key in keys {
        gone += sim.world.bank.bundled(key).1;
        let count = u64::MAX;
        let sold = bank(sim, BankCmd::SellBundles { key, count });
        assert!(sold.is_ok(), "{key:?}");
    }
    (gone, sim.world.coins.0 - had)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    /// One click on Sell pays and leaves what the steps do that a player has without it:
    /// to turn all into bundles, to sell those, and to sell the rest one by one.
    #[test]
    fn a_sale_does_what_bundling_and_selling_do(
        dear in any::<bool>(),
        put in prop::collection::vec(
            (0_u16..200, any::<bool>(), 100_u32..=10_000, 1_u64..3_000, prop::bool::weighted(0.1), any::<bool>()),
            1..40,
        ),
    ) {
        let mut sim = filled(dear, &put, false);
        sim.apply(&Command::Advance { steps: 1 }).unwrap();
        // A thing's own button also sells what is put to use.
        let mut slots = slots(&sim);
        slots.retain(|&(what, packed)| kept(&sim, &InUse::of(&sim), what, packed).is_none());
        let chosen: Vec<_> = slots.iter().map(|&(what, _)| all_of(what)).collect();
        let said = choice::takes(&sim, &chosen);
        let mut steps = sim.clone();
        let (gone, paid) = sell_bundled(&mut steps, &chosen);
        prop_assert_eq!((gone, Coins(paid)), (said.bundled, said.bundles_pay));
        let paid = paid + sell_dear(&mut steps, &slots);
        let had = sim.world.coins.0;
        prop_assert_eq!(bank(&mut sim, BankCmd::SellMany(chosen)).is_ok(), paid > 0);
        prop_assert_eq!((sim.world.coins.0 - had, paid), (said.sale.pays.0, said.sale.pays.0));
        prop_assert_eq!(&sim.world, &steps.world);
    }

    /// So it does with only some qualities chosen, and with bundles there that weren't:
    /// those stay.
    #[test]
    fn a_sale_of_some_qualities_does_what_bundling_and_selling_do(
        dear in any::<bool>(),
        put in prop::collection::vec(
            (0_u16..200, any::<bool>(), 100_u32..=10_000, 1_u64..3_000, Just(false), Just(false)),
            1..40,
        ),
        (from, wide) in (0_u32..60, 1_u32..=60),
    ) {
        let (from, to) = (ql(from), ql(from + wide));
        let mut sim = filled(dear, &put, false);
        sim.apply(&Command::Advance { steps: 1 }).unwrap();
        let slots = slots(&sim);
        let slots = slots.iter().filter(|(what, _)| matches!(what, Holding::Stack(_)));
        let chosen: Vec<_> = slots.map(|&(what, _)| Chosen { from, to, ..all_of(what) }).collect();
        let (mut one_by_one, mut pays) = (0, 0);
        for one in &chosen {
            let Holding::Stack(key) = one.what else { continue };
            if InUse::of(&sim).uses(one.what) {
                continue;
            }
            let sale = sale_of(&sim, key, Way { best_first: false, from, to }, u64::MAX);
            one_by_one += sale.count;
            pays += sale.pays.0;
        }
        let bundled = sell_bundled(&mut sim.clone(), &chosen);
        let said = choice::takes(&sim, &chosen);
        prop_assert_eq!(
            (said.sale.count, said.sale.pays.0),
            (one_by_one + bundled.0, pays + bundled.1)
        );
        // Others lie in bundles already, and aren't chosen.
        for one in &chosen {
            let Holding::Stack(key) = one.what else { continue };
            let pile = Pile { size: 7, units: { let mut own = Stack::default(); own.put(70, ql(3)); own }, ..Pile::default() };
            sim.world.bank.set_aside(key, pile);
        }
        let (had, piles) = (sim.world.coins.0, sim.world.bank.bundles.clone());
        let _none = bank(&mut sim, BankCmd::SellMany(chosen));
        prop_assert_eq!(sim.world.coins.0 - had, said.sale.pays.0);
        prop_assert_eq!(&sim.world.bank.bundles, &piles);
    }

    /// Whatever is in the bank and whatever of it is chosen: a sale and a bundling leave
    /// what is locked or in use, take no more than was chosen and only of the qualities
    /// meant, and bring what was said.
    #[test]
    fn no_more_goes_than_was_chosen(
        dear in any::<bool>(), bundles in any::<bool>(), sells in any::<bool>(),
        put in prop::collection::vec(
            (0_u16..200, any::<bool>(), 100_u32..=10_000, 1_u64..400, prop::bool::weighted(0.2), any::<bool>()),
            1..24,
        ),
        picks in prop::collection::vec(
            (prop::bool::weighted(0.8), 0_u32..60, 1_u32..=101, 1_u64..500, 0_u8..6), 48,
        ),
    ) {
        let mut sim = filled(dear, &put, bundles);
        let picks: &[Pickd] = &picks;
        let slots = slots(&sim);
        let mut chosen: Vec<Chosen> = Vec::new();
        for (&(what, packed), &(on, from, wide, count, _)) in slots.iter().zip(picks) {
            if on {
                let (from, to) = (ql(from), ql(from + wide));
                chosen.push(Chosen { what, packed, from, to, count });
                // Named twice it counts once.
                if count % 7 == 0 {
                    chosen.push(Chosen { packed, ..all_of(what) });
                }
            }
        }
        // After that some are locked, and more comes in.
        for (&(what, _), &(.., after)) in slots.iter().zip(picks) {
            match (after, what) {
                (0, _) if there(&sim, what) > 0 => {
                    bank(&mut sim, BankCmd::Lock { what, on: true }).unwrap();
                }
                (1, Holding::Stack(key)) if sim.world.bank.stack(key).is_some() => {
                    sim.world.bank.put(key.item, key.rarity, 50, ql(12));
                }
                _ => {}
            }
        }
        // What is plain is counted with its like after any command.
        sim.apply(&Command::Advance { steps: 1 }).unwrap();
        let twice = chosen.clone();
        chosen.retain(|one| one.count != u64::MAX);
        let named = |what: Holding| match what {
            Holding::Stack(key) => Some((key.item, key.rarity)),
            Holding::Instance(id) => sim.world.bank.instances.get(&id).map(|i| (i.item, i.rarity)),
        };
        let kinds: Vec<_> = chosen.iter().map(|one| named(one.what)).collect();
        let (before, stays, coins) = (count(&sim), kept_now(&sim), sim.world.coins.0);
        let said: Takes = choice::takes(&sim, &twice);
        let hash = sim.hash();
        let cmd = if sells { BankCmd::SellMany(twice) } else { BankCmd::BundleMany(twice) };
        let done = bank(&mut sim, cmd).is_ok();
        let paid = Coins(sim.world.coins.0 - coins);
        prop_assert_eq!(done, if sells { said.sale.count > 0 } else { said.bundles > 0 });
        prop_assert!(done || sim.hash() == hash, "refused, and something changed");
        for (what, n) in stays {
            prop_assert!(there(&sim, what) >= n, "{:?} was to stay", what);
        }
        let after = count(&sim);
        let mut gone = 0;
        let mut of_kind: BTreeMap<(ItemId, Rarity, bool), u64> = BTreeMap::new();
        for (&(item, rarity, packed, point), &n) in &before {
            let lost = n.saturating_sub(after.get(&(item, rarity, packed, point)).copied().unwrap_or(0));
            gone += lost;
            *of_kind.entry((item, rarity, packed)).or_default() += lost;
            if lost > 0 {
                let meant = chosen.iter().zip(&kinds).any(|(one, kind)| {
                    let span = packed || (one.from <= ql(point) && ql(point) < one.to);
                    one.packed == packed && span && *kind == Some((item, rarity))
                });
                prop_assert!(meant, "{:?} of quality {} wasn't chosen", item, point);
            }
        }
        for ((item, rarity, packed), lost) in of_kind.into_iter().filter(|(k, _)| !k.2) {
            let most = chosen.iter().zip(&kinds);
            let most = most.filter(|(one, kind)| !one.packed && **kind == Some((item, rarity)));
            let most: u64 = most.map(|(one, _)| one.count).fold(0, u64::saturating_add);
            prop_assert!(lost <= most, "{:?}: {} of {} ({})", item, lost, most, packed);
        }
        if sells {
            prop_assert_eq!((gone, paid), (said.sale.count, said.sale.pays));
        } else {
            prop_assert_eq!((gone, paid), (said.bundled, Coins(0)));
            let all = |all: &BTreeMap<_, u64>| all.values().sum::<u64>();
            prop_assert_eq!(all(&before), all(&after), "a unit was made or lost");
        }
        prop_assert!(said.sale.count <= said.units && said.bundled <= said.units);
    }
}
