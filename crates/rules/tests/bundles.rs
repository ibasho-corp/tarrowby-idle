//! Bundles (ticket 0719): what is worth less than a copper apiece sells only in bundles
//! made first, for whole copper, and nothing is made or lost on the way.

use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::{self, BankCmd};
use rules::content::ContentFile;
use rules::content::fixtures::{self, ROADS, TINY};
use rules::roads::Laid;
use rules::save::{SaveMeta, from_text, to_text};
use rules::shop::ShopCmd;
use rules::state::{Instance, Lot, Pick, Rarity, StackKey};
use rules::trade::Goods;
use rules::units::{Coins, Ql};
use rules::{Command, Content, Holding, InstanceId, ItemId, Refusal, Sim, bundle, mods};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const Q50: Ql = Ql(500_000);

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T>(value: Result<T, Refusal>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn sim() -> Sim {
    Sim::new(fixtures::tiny(), 3)
}

fn item(sim: &Sim, name: &str) -> ItemId {
    there(sim.content.items.find(name)).0
}

/// `n` logs of birch of quality `ql` in the bank; one at 50 is worth 0.8 hundredths.
fn logs(sim: &mut Sim, n: u64, ql: Ql) -> StackKey {
    let log = item(sim, "log_birch");
    sim.world.bank.put(log, Rarity::Common, n, ql)
}

fn bank(sim: &mut Sim, cmd: BankCmd) -> Result<(), Refusal> {
    sim.apply(&Command::Bank(cmd)).map(|_| ())
}

fn make(sim: &mut Sim, key: StackKey, count: u64) -> Result<(), Refusal> {
    let what = Holding::Stack(key);
    bank(sim, BankCmd::Bundle { what, count })
}

/// What selling `count` bundles of `key` paid.
fn sold(sim: &mut Sim, key: StackKey, count: u64) -> u64 {
    let before = sim.world.coins.0;
    done(bank(sim, BankCmd::SellBundles { key, count }));
    sim.world.coins.0 - before
}

/// `n` more hatchets of quality `ql`.
fn hatchets(sim: &mut Sim, n: u32, ql: Ql) -> Vec<InstanceId> {
    let hatchet = item(sim, "hatchet");
    let new = |_| {
        let id = sim.world.new_instance();
        let one = Instance::new(hatchet, ql);
        sim.world.bank.instances.insert(id, one);
        id
    };
    (0..n).map(new).collect()
}

#[test]
fn a_cheap_thing_sells_only_in_a_bundle() {
    let mut sim = sim();
    let key = logs(&mut sim, 300, Q50);
    let what = Holding::Stack(key);
    let loose = Err(Refusal::Rule(bundle::REFUSED_LOOSE));
    assert_eq!(bank(&mut sim, BankCmd::Sell { what, count: 300 }), loose);
    let offer = bundle::offer(&sim, what).unwrap();
    // 1c is 125 of 0.008c.
    assert_eq!((offer.size, offer.most(), offer.loose), (125, 2, 300));
    make(&mut sim, key, u64::MAX).unwrap();
    assert_eq!(sim.world.bank.count(key), 50, "what is over stays loose");
    assert_eq!(sim.world.bank.bundled(key), (2, 250));
    assert_eq!(
        make(&mut sim, key, 1),
        Err(Refusal::Rule(bundle::REFUSED_TOO_FEW))
    );
    assert_eq!(sold(&mut sim, key, 1), 1);
    assert_eq!(sold(&mut sim, key, 9), 1, "at most what there is");
    assert_eq!(sim.world.bank.count(key), 50);
    assert_eq!(sim.world.bank.bundled(key), (0, 0));
}

#[test]
fn one_quality_band_is_bundled_alone() {
    let mut sim = sim();
    let poor = Pick::Only(Ql(200_000).band());
    let key = logs(&mut sim, 1_000, Ql(200_000));
    logs(&mut sim, 300, Q50);
    let what = Holding::Stack(key);
    let whole = there(bundle::offer(&sim, what)).size;
    let pick = Pick::Only(Q50.band());
    let offer = there(bundle::offer_of(&sim, what, pick));
    assert_eq!((offer.size, offer.most(), offer.loose), (125, 2, 300));
    assert!(whole > offer.size, "the poorest settle it: {whole}");
    let pays = offer.pays(&sim, 2).0;
    let count = 9;
    done(bank(&mut sim, BankCmd::BundleOf { key, pick, count }));
    let left = &sim.world.bank.stacks[&key];
    assert_eq!((left.count_of(poor), left.count_of(pick)), (1_000, 50));
    assert_eq!(sold(&mut sim, key, 2), pays);
    let few = Err(Refusal::Rule(bundle::REFUSED_TOO_FEW));
    assert_eq!(bank(&mut sim, BankCmd::BundleOf { key, pick, count }), few);
}

#[test]
fn breaking_up_gives_back_the_same_units() {
    let mut sim = sim();
    let key = logs(&mut sim, 301, Ql(431_234));
    logs(&mut sim, 77, Ql(120_007));
    // The first command counts the tools that are alike.
    sim.apply(&Command::Advance { steps: 1 }).unwrap();
    let hash = sim.hash();
    let used = sim.world.bank.used(&sim.content);
    make(&mut sim, key, u64::MAX).unwrap();
    assert_ne!(sim.hash(), hash);
    assert_eq!(sim.world.bank.used(&sim.content), used, "no slot more");
    let count = u64::MAX;
    bank(&mut sim, BankCmd::BreakUp { key, count }).unwrap();
    assert_eq!(sim.hash(), hash, "as if nothing had been done");
}

#[test]
fn many_bundles_at_once_pay_no_less_than_in_parts() {
    for ql in [30_000, 199_999, 355_000, 500_000, 512_345, 690_000] {
        let mut whole = sim();
        let key = logs(&mut whole, 40_000, Ql(ql));
        logs(&mut whole, 999, Ql(ql / 2));
        let worth: u64 = [(40_000, ql), (999, ql / 2)]
            .map(|(n, ql)| bank_cmd::sale_value(&whole.content, key.item, Ql(ql), n).0)
            .iter()
            .sum();
        make(&mut whole, key, u64::MAX).unwrap();
        let mut parts = whole.clone();
        let (bundles, _) = whole.world.bank.bundled(key);
        let at_once = sold(&mut whole, key, u64::MAX);
        let in_parts: u64 = (0..bundles).map(|_| sold(&mut parts, key, 1)).sum();
        assert!(at_once >= in_parts, "{ql}: {at_once} < {in_parts}");
        assert!(in_parts >= bundles, "{ql}: each pays a copper at least");
        assert!(
            at_once * 100 <= worth + 1,
            "{ql}: no more than they are worth"
        );
    }
}

#[test]
fn single_things_go_the_worst_first_and_never_one_in_use() {
    let mut sim = sim();
    let own = hatchets(&mut sim, 1, Ql(900_000))[0];
    sim.world.bank.instances.retain(|id, _| *id == own);
    let good = hatchets(&mut sim, 1, Q50)[0];
    let poor = hatchets(&mut sim, 3, Ql(400_000));
    let locked = hatchets(&mut sim, 1, Ql(100_000))[0];
    sim.world.bank.instances.get_mut(&locked).unwrap().locked = true;
    let what = Holding::Instance(good);
    let key = bundle::key_of(&sim, what).unwrap();
    let used = sim.world.bank.used(&sim.content);
    let offer = bundle::offer(&sim, what).unwrap();
    assert_eq!(offer.loose, 4, "not the best, in use, nor the locked one");
    assert_eq!(offer.size, 3);
    let ids: Vec<_> = offer.takes(1).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, poor);
    let count = 1;
    bank(&mut sim, BankCmd::Bundle { what, count }).unwrap();
    assert!(!sim.world.bank.instances.contains_key(&poor[0]));
    assert_eq!(
        sim.world.bank.used(&sim.content),
        used,
        "no slot, bundled or not"
    );
    assert_eq!(sold(&mut sim, key, 1), 1);
    let left = sim.world.bank.instances.of_with(key.item);
    let mut left: Vec<_> = left.map(|(_, i, n)| (i.ql, n, i.locked)).collect();
    left.sort_unstable();
    let best = (Ql(900_000), 1, false);
    assert_eq!(left, [(Ql(100_000), 1, true), (Q50, 1, false), best]);
    assert!(sim.world.bank.instances[&locked].locked);
}

/// The bank's hatchets by quality, how many and whether locked.
fn held(sim: &Sim, item: ItemId) -> Vec<(u32, u64, bool)> {
    let held = sim.world.bank.instances.of_with(item);
    let mut held: Vec<_> = held
        .map(|(_, i, n)| (i.ql.0 / Ql::SCALE, n, i.locked))
        .collect();
    held.sort_unstable();
    held
}

#[test]
fn plain_copies_are_bundled_and_sold_whole_or_by_one_quality_band() {
    for dear in [false, true] {
        let (content, name) = if dear {
            (fixtures::dear(&[]), "saw")
        } else {
            (fixtures::tiny(), "hatchet")
        };
        let mut sim = Sim::new(content, 3);
        let key = StackKey::common(item(&sim, name));
        sim.world.bank.instances.clear();
        // The best is in use, one is locked.
        for (n, ql) in [(1, 90), (6, 50), (4, 45), (6, 10)] {
            let content = sim.content.clone();
            sim.world.grant(&content, key.item, n, Ql(ql * Ql::SCALE));
        }
        let mut poor = sim.world.bank.instances.of(key.item);
        let locked = poor.find(|(_, i)| i.ql == Ql(100_000)).unwrap().0;
        drop(poor);
        let (what, on) = (Holding::Instance(locked), true);
        bank(&mut sim, BankCmd::Lock { what, on }).unwrap();
        let only = Pick::Only(Q50.band());
        let count = u64::MAX;
        let paid = sim.world.coins;
        if dear {
            let sale = bank_cmd::sale_of(&sim, key, only, count);
            assert_eq!(sale.count, 10);
            let pick = only;
            bank(&mut sim, BankCmd::SellOf { key, pick, count }).unwrap();
            assert_eq!(sim.world.coins.0, paid.0 + sale.pays.0);
            assert_eq!(
                held(&sim, key.item),
                [(10, 1, true), (10, 5, false), (90, 1, false)]
            );
            let what = Holding::Stack(key);
            bank(&mut sim, BankCmd::Sell { what, count: 2 }).unwrap();
            assert_eq!(
                held(&sim, key.item),
                [(10, 1, true), (10, 3, false), (90, 1, false)]
            );
        } else {
            let offer = bundle::offer_of(&sim, Holding::Stack(key), only).unwrap();
            assert_eq!((offer.loose, offer.size), (10, 3));
            let pick = only;
            bank(&mut sim, BankCmd::BundleOf { key, pick, count }).unwrap();
            // The worst of the band go first.
            let left = [
                (10, 1, true),
                (10, 5, false),
                (50, 1, false),
                (90, 1, false),
            ];
            assert_eq!(held(&sim, key.item), left);
            assert_eq!(sim.world.bank.bundled(key), (3, 9));
            assert_eq!(make(&mut sim, key, 9), Ok(()));
        }
        let pick = Pick::Worst;
        let gone = StackKey::common(item(&sim, "log_birch"));
        let none = bank(
            &mut sim,
            BankCmd::SellOf {
                key: gone,
                pick,
                count,
            },
        );
        assert_eq!(none, Err(Refusal::Unknown));
    }
}

#[test]
fn a_locked_stack_is_neither_bundled_nor_its_bundles_sold() {
    let mut sim = sim();
    let key = logs(&mut sim, 300, Q50);
    make(&mut sim, key, 1).unwrap();
    let what = Holding::Stack(key);
    bank(&mut sim, BankCmd::Lock { what, on: true }).unwrap();
    let locked = Err(Refusal::Rule(bank_cmd::REFUSED_ITEM_LOCKED));
    assert_eq!(make(&mut sim, key, 1), locked);
    let count = 1;
    assert_eq!(bank(&mut sim, BankCmd::SellBundles { key, count }), locked);
}

#[test]
fn bundles_are_out_of_reach_of_work_and_of_the_other_sales() {
    let mut sim = sim();
    let key = logs(&mut sim, 250, Q50);
    make(&mut sim, key, 2).unwrap();
    assert_eq!(sim.world.bank.plain(key.item), 0);
    assert_eq!(sim.world.bank.pick_item(key.item, 1, None), None);
    let below = Ql::MAX;
    let (item, before) = (Some(key.item), sim.world.coins);
    assert!(bank(&mut sim, BankCmd::SellBelow { item, below }).is_err());
    assert_eq!(
        (sim.world.coins, sim.world.bank.bundled(key)),
        (before, (2, 250))
    );
}

#[test]
fn bundles_are_saved() {
    let mut sim = sim();
    let key = logs(&mut sim, 300, Q50);
    make(&mut sim, key, 2).unwrap();
    let good = hatchets(&mut sim, 7, Ql(300_000))[0];
    let what = Holding::Instance(good);
    bank(&mut sim, BankCmd::Bundle { what, count: 1 }).unwrap();
    let content: Arc<Content> = sim.content.clone();
    let made = Made::new("tests", ContentHash(content.fingerprint));
    let text = to_text(&sim, &made, &SaveMeta::default());
    let (back, ..) = from_text(content, &text).unwrap();
    assert_eq!(back.world, sim.world);
    assert_ne!(back.world.coins, Coins(0));
}

/// Goods as the game's own content has them, by what each is worth, and a shop that sells
/// them. The game's test `prices` asks the same of the content itself.
fn goods(offers: &str) -> Arc<Content> {
    let text = format!(
        r#"(items: [
            (id: "nails", stack: true, weight: "150g", value: "0.02c", icon: "a"),
            (id: "wool", stack: true, weight: "300g", value: "0.08c", icon: "b"),
            (id: "glass_bead", stack: true, weight: "10g", value: "0.21c", icon: "c"),
            (id: "axe", weight: "2kg", value: "1.20c", icon: "d"),
            (id: "brooch", stack: true, weight: "20g", value: "4.00c", icon: "e"),
        ], shops: [(id: "stall", offers: [{offers}])],
        text: {{ "item.nails": "Nails", "item.nails.about": "Nails.", "item.wool": "Wool",
            "item.wool.about": "Wool.", "item.glass_bead": "Glass bead", "item.glass_bead.about": "A bead.",
            "item.axe": "Axe", "item.axe.about": "An axe.", "item.brooch": "Brooch",
            "item.brooch.about": "A brooch.", "shop.stall": "Stall" }})"#
    );
    let files = [
        ("tiny.ron", TINY),
        ("roads.ron", ROADS),
        ("goods.ron", &text),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    match Content::build(&files) {
        Ok(content) => Arc::new(content),
        Err(errors) => panic!("{errors:?}"),
    }
}

/// Sells every `name`, the cheap ones in bundles, and says what they paid.
fn sell_all(sim: &mut Sim, name: &str) -> u64 {
    let item = item(sim, name);
    let before = sim.world.coins.0;
    let held = &sim.world.bank;
    let single = held.instances.of(item).next();
    let what = single.map_or(Holding::Stack(StackKey::common(item)), |(id, _)| {
        Holding::Instance(id)
    });
    let key = there(bundle::key_of(sim, what));
    let count = u64::MAX;
    for cmd in [
        BankCmd::Sell { what, count },
        BankCmd::Bundle { what, count },
        BankCmd::SellBundles { key, count },
    ] {
        if sim.check(&Command::Bank(cmd.clone())).is_ok() {
            done(bank(sim, cmd));
        }
    }
    sim.world.coins.0 - before
}

#[test]
fn a_bundle_of_quality_50_is_as_large_as_was_decided() {
    let content = goods("");
    for (name, size) in [("nails", 125), ("wool", 32), ("glass_bead", 12), ("axe", 3)] {
        let mut sim = Sim::new(content.clone(), 3);
        let own = item(&sim, name);
        sim.world.bank.slots = 99;
        sim.world.grant(&content, own, size - 1, Q50);
        assert_eq!(sell_all(&mut sim, name), 0, "{name}: one too few");
        sim.world.grant(&content, own, 1, Q50);
        let what = sim.world.bank.instances.of(own).next();
        let what = what.map_or(Holding::Stack(StackKey::common(own)), |(id, _)| {
            Holding::Instance(id)
        });
        let offer = bundle::offer(&sim, what).unwrap();
        assert_eq!((offer.size, offer.most()), (size.into(), 1), "{name}");
        assert_eq!(offer.pays(&sim, 1), Coins(1), "{name}");
        assert_eq!(sell_all(&mut sim, name), 1, "{name}");
    }
    // Worth more than a copper: it sells by itself, and two bring three.
    let mut sim = Sim::new(content.clone(), 3);
    let own = item(&sim, "brooch");
    sim.world.grant(&content, own, 2, Q50);
    let what = Holding::Stack(StackKey::common(own));
    assert_eq!(bundle::offer(&sim, what), None);
    assert_eq!(sell_all(&mut sim, "brooch"), 3);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// A shop that asks no less than a thing is worth, however little over, never pays
    /// more for it than it got: neither the packs nor the bundles add anything.
    #[test]
    fn what_is_bought_never_sells_back_for_a_gain(
        name in prop::sample::select(vec!["nails", "wool", "glass_bead", "axe", "brooch"]),
        ql in 1_u32..=100, over in 0_u64..4, count in 1_u32..150, stretches in 0_u8..=3,
    ) {
        let plain = goods("");
        let mut sim = Sim::new(plain.clone(), 3);
        let (market, _) = plain.roads.find("market").unwrap();
        sim.world.roads.laid.insert(market, Laid { stretches, part: 0 });
        let better = mods::prices(&plain, &sim.world);
        // What a thousand are worth, for each, and up to a hundredth.
        let kind = (item(&sim, name), Rarity::Common);
        let lot = Lot { count: 1_000, ql_sum: u64::from(ql * Ql::SCALE) * 1_000 };
        let worth = Goods::new(&plain, kind, better, [lot]).worth();
        let price = worth.0 / 1_000 + 1 + over;
        let content = goods(&format!(
            r#"(give: Item(item: "{name}", ql: "{ql}"), price: "{}.{:02}c")"#,
            price / 100, price % 100,
        ));
        let mut sim = Sim::new(content.clone(), 3);
        sim.world.roads.laid.insert(market, Laid { stretches, part: 0 });
        sim.world.bank.slots = u16::MAX;
        sim.world.coins = Coins(1_000_000);
        let (shop, _) = content.shops.find("stall").unwrap();
        let buy = ShopCmd::Buy { shop, offer: 0, count };
        prop_assert!(sim.apply(&Command::Shop(buy)).is_ok());
        let paid = 1_000_000 - sim.world.coins.0;
        let back = sell_all(&mut sim, name);
        prop_assert!(back <= paid, "{count} times {name}: {paid}c, back {back}c");
    }
}
