//! Random walks over the bank: thousands of random commands, and after each a second
//! bookkeeping, kept here and simpler than the game's, says that nothing is lost, doubled
//! or made from nothing. A walk that fails is cut to the fewest steps that still fail.
//!
//! `WALKS=20000 cargo test --release -p tarrowby-idle-rules --test walk` walks longer, and
//! `WALK_SEED=7` walks one seed.

#![allow(clippy::unwrap_used, reason = "a test stops where it goes wrong")]

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rules::autosell::AutoSell;
use rules::away::AwayReport;
use rules::bank_cmd::{BankCmd, sale_of};
use rules::choice::{self, Chosen};
use rules::content::fixtures::{PANTRY, PARTS, TINY, UPGRADE};
use rules::content::{Content, ContentFile};
use rules::gear::GearCmd;
use rules::in_use::InUse;
use rules::projects::ProjectCmd;
use rules::save::{SaveMeta, from_text, to_text};
use rules::settings::SettingCmd;
use rules::shop::ShopCmd;
use rules::state::{Activity, Instance, Lot, Pick, Rarity, StackKey, Until};
use rules::units::{Band, Coins, Ql};
use rules::{
    ActionId, Command, Event, Holding, InstanceId, ItemId, ShopId, Sim, VecSink, bundle, mods,
    rarity,
};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

/// A kiln that is loaded and unloaded, what goes in it, and things to wear and keep.
const YARD: &str = r#"(
    items: [
        (id: "clay", stack: true, tags: ["earth"], weight: "1kg", value: "0.01c", icon: "clay"),
        (id: "mud", stack: true, tags: ["earth"], weight: "1kg", value: "0.02c", icon: "mud"),
        (id: "brick", stack: true, weight: "1kg", value: "0.03c", icon: "brick"),
        (id: "nugget", stack: true, weight: "9g", value: "2.00c", icon: "nugget"),
        (id: "chest", weight: "9kg", value: "9.00c", icon: "chest", home: (spot: "chest", holds: 3)),
        (id: "helm", weight: "2kg", value: "0.09c", icon: "helm",
         equip: (slot: "head", armour: (zone: High, reduce: {Bite: "40%"}))),
        (id: "rivet", weight: "1kg", value: "0.90c", icon: "r"),
        (id: "peg", stack: true, weight: "1kg", value: "0.20c", icon: "p"),
        (id: "blade", weight: "1kg", value: "90.00c", icon: "b"),
        (id: "tile", stack: true, weight: "1kg", value: "9.00c", icon: "t"),
        (id: "yew", stack: true, tags: ["log", "fuel"], weight: "1kg", value: "0.09c", icon: "y"),
        (id: "coal", stack: true, tags: ["fuel"], weight: "1kg", value: "0.02c", icon: "c",
         fuel: (heat: "10%", burns: "1m")),
    ],
    skills: [(id: "stoking", kind: Main, page: "woodland", icon: "s")],
    projects: [
        (id: "kiln"),
        (id: "kiln_1", station: (of: "kiln", rooms: 2, room: 10),
         parts: [(id: "course", pieces: 2, inputs: [Item(item: "clay", count: 1)])]),
        (id: "forge", station: (of: "forge", heat: "8%", needs_fire: true)),
    ],
    actions: [
        (id: "dig_clay", skill: "woodcutting", kind: Gather, tab: "fell", time: "5s", difficulty: "0",
         base_gain: "0.05", outputs: [(item: "clay")], never_fails: true),
        (id: "raise_kiln_1", skill: "carpentry", kind: Build, tab: "saw", project: "kiln_1", time: "10s",
         difficulty: "0", base_gain: "0.05"),
        (id: "fire_brick", skill: "carpentry", kind: Burn, tab: "saw", station: "kiln", time: "20m",
         difficulty: "0", base_gain: "0.002",
         inputs: [Tag(tag: "earth", count: 2), Tag(tag: "log", count: 1)],
         outputs: [(item: "brick", count: (3, 3))]),
        (id: "make_rivet", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", station: "forge", inputs: [Item(item: "clay")],
         outputs: [(item: "rivet")], rarity: true),
        (id: "make_peg", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "clay")], outputs: [(item: "peg", count: (2, 3))],
         rarity: true),
        (id: "make_blade", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", station: "forge", inputs: [Item(item: "clay"), Tag(tag: "log")],
         outputs: [(item: "blade")], rarity: true),
        (id: "make_tile", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", station: "forge", inputs: [Item(item: "clay"), Tag(tag: "fuel")],
         outputs: [(item: "tile", count: (1, 3))]),
        (id: "make_saw", skill: "carpentry", kind: Make, tab: "saw", time: "5s", difficulty: "3",
         base_gain: "0.03", inputs: [Item(item: "clay")], outputs: [(item: "saw")]),
    ],
    text: {
        "item.clay": "Clay", "item.clay.about": "Clay.", "item.mud": "Mud", "item.mud.about": "Mud.",
        "item.brick": "Brick", "item.brick.about": "A brick.",
        "item.nugget": "Nugget", "item.nugget.about": "A nugget.",
        "item.chest": "Chest", "item.chest.about": "A chest.",
        "item.helm": "Helm", "item.helm.about": "A helm.",
        "project.kiln": "Kiln", "project.kiln_1": "Kiln", "part.course": "Courses",
        "action.dig_clay": "Dig clay", "action.raise_kiln_1": "Raise a kiln",
        "action.fire_brick": "Fire bricks",
        "item.rivet": "Rivet", "item.rivet.about": "A rivet.", "item.peg": "Peg",
        "item.peg.about": "A peg.", "item.blade": "Blade", "item.blade.about": "A blade.",
        "item.tile": "Tile", "item.tile.about": "A tile.", "item.yew": "Yew log",
        "item.yew.about": "A log.", "item.coal": "Coal", "item.coal.about": "Coal.",
        "skill.stoking": "Stoking", "project.forge": "Forge", "action.make_rivet": "Rivet",
        "action.make_peg": "Peg", "action.make_blade": "Blade", "action.make_tile": "Tile",
        "action.make_saw": "Saw",
    },
)"#;

/// What a forge burns.
const FIRES: &str = r#"(tuning: [
    Fires((tag: "fuel", basic: "log", heat: "4%", burns: "2m", skill: "stoking", share: "10%")),
])"#;

fn content() -> Arc<Content> {
    let tiny = TINY.replace(
        "Start((tools",
        r#"Start((stations: ["forge"], bank_slots: 60, tools"#,
    );
    assert_ne!(tiny, TINY);
    let files = [
        ("tiny.ron", tiny.as_str()),
        ("parts.ron", PARTS),
        ("upgrade.ron", UPGRADE),
        ("pantry.ron", PANTRY),
        ("yard.ron", YARD),
        ("fires.ron", FIRES),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn made(content: &Content) -> Made {
    Made::new("com.example.walk 0.1.0", ContentHash(content.fingerprint))
}

fn save(sim: &Sim) -> String {
    to_text(sim, &made(&sim.content), &SaveMeta::default())
}

/// The test's own dice (`SplitMix64`), so that a step depends on nothing but its number.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Below `n`.
    fn to(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        let at = usize::try_from(self.to(of.len() as u64)).ok()?;
        of.get(at).copied()
    }

    /// A quality, often a round one or an end of the scale.
    fn ql(&mut self) -> Ql {
        match self.to(8) {
            0 => Ql(0),
            1 => Ql::MAX,
            2 | 3 => Ql(u32::try_from(self.to(101)).unwrap() * Ql::SCALE),
            4 => Ql(u32::try_from(self.to(10_001)).unwrap() * (Ql::SCALE / 100)),
            _ => Ql(u32::try_from(self.to(u64::from(Ql::MAX.0) + 1)).unwrap()),
        }
    }

    fn count(&mut self) -> u64 {
        match self.to(6) {
            0 => 1,
            1 => 10,
            2 => u64::MAX,
            3 => 1 + self.to(5_000),
            _ => 1 + self.to(60),
        }
    }

    fn rarity(&mut self) -> Rarity {
        match self.to(12) {
            0 => Rarity::Rare,
            1 => Rarity::Supreme,
            2 => Rarity::Fantastic,
            _ => Rarity::Common,
        }
    }

    fn pick(&mut self) -> Pick {
        match self.to(4) {
            0 => Pick::Best,
            1 => Pick::Worst,
            _ => Pick::Only(self.one(&Band::ALL).unwrap()),
        }
    }
}

/// A random bank, with something worn and something locked.
fn start(content: &Arc<Content>, seed: u64) -> Sim {
    let mut dice = Dice(seed);
    let mut sim = Sim::new(Arc::clone(content), seed);
    sim.world.coins = Coins(dice.to(5_000));
    for skill in &mut sim.world.skills {
        *skill = rules::Pts::points(u32::try_from(dice.to(70)).unwrap());
    }
    let items: Vec<ItemId> = content.items.names.ids().collect();
    for _ in 0..40 {
        let what = dice.one(&items).unwrap();
        let (rarity, ql) = (dice.rarity(), dice.ql());
        if content.items.get(what).stack {
            let n = 1 + dice.to(900);
            sim.world.bank.put(what, rarity, n, ql);
        } else {
            let n = 1 + dice.to(30);
            let mut thing = Instance::new(what, ql.to_hundredth());
            thing.rarity = rarity;
            sim.world.bank.instances.add(&thing, n);
        }
    }
    let kiln = content.projects.find("kiln_1").map(|(id, _)| id).unwrap();
    sim.world.projects.built.insert(kiln, Ql(50 * Ql::SCALE));
    sim
}

/// What there is of an item: how many and their quality summed.
type Book = BTreeMap<ItemId, (u64, u128)>;

fn enter(book: &mut Book, item: ItemId, n: u64, sum: u128) {
    let own = book.entry(item).or_default();
    own.0 += n;
    own.1 += sum;
}

/// All that the bank holds, loose and in bundles, and what is saved up to be sold, counted
/// unit by unit.
fn in_bank(sim: &Sim) -> Book {
    let (mut book, bank) = (Book::new(), &sim.world.bank);
    let lots = |book: &mut Book, item, lots: &[Lot]| {
        for lot in lots {
            enter(book, item, lot.count, lot.ql_sum.into());
        }
    };
    for (key, stack) in &bank.stacks {
        lots(&mut book, key.item, stack.lots());
    }
    let piles = bank.bundles.iter();
    let piles = piles.flat_map(|(key, piles)| piles.iter().map(|pile| (key.item, pile)));
    let saved = sim.world.autosell.values().flat_map(|rule| &rule.saved);
    let piles = piles.chain(saved.map(|(key, pile)| (key.item, pile)));
    let mut singles: Vec<_> = bank.instances.entries().collect();
    for (item, pile) in piles {
        lots(&mut book, item, pile.units.lots());
        singles.extend(pile.singles.entries());
    }
    for (_, thing, n) in singles {
        enter(
            &mut book,
            thing.item,
            n,
            u128::from(n) * u128::from(thing.ql.0),
        );
    }
    book
}

/// The bank, and what lies in the kiln: what went in, or what came of it.
fn everywhere(sim: &Sim) -> Book {
    let mut book = in_bank(sim);
    let rooms = sim.world.projects.rooms.values();
    for load in rooms.flat_map(|rooms| rooms.loads.iter().flatten()) {
        for units in if load.done { &load.out } else { &load.taken } {
            enter(&mut book, units.item, units.count, units.ql_sum.into());
        }
    }
    book
}

fn counts(book: &Book) -> BTreeMap<ItemId, i128> {
    let counts = book.iter().map(|(&item, &(n, _))| (item, i128::from(n)));
    counts.filter(|&(_, n)| n != 0).collect()
}

/// What `events` say of goods and coins.
fn told(events: &[Event]) -> (BTreeMap<ItemId, i128>, i128) {
    let (mut goods, mut coins) = (BTreeMap::new(), 0);
    for event in events {
        let (item, n) = match event {
            Event::Got { key, count, .. } => (key.item, i128::from(*count)),
            Event::Made { item, .. } => (*item, 1),
            Event::Used { key, count } => (key.item, -i128::from(*count)),
            Event::Sold { item, count, .. } => (*item, -i128::from(*count)),
            Event::Bought { item, count, .. } => (*item, i128::from(*count)),
            Event::AutoSold {
                item,
                count,
                coins: paid,
            } => {
                coins += i128::from(paid.0);
                (*item, -i128::from(*count))
            }
            Event::Coins { delta } => {
                coins += i128::from(*delta);
                continue;
            }
            _ => continue,
        };
        *goods.entry(item).or_insert(0) += n;
    }
    (goods, coins)
}

/// What the open run of a time away has told so far, of what came less what was used and
/// sold.
fn reported(report: &AwayReport) -> BTreeMap<ItemId, i128> {
    let mut goods = BTreeMap::new();
    for (key, (n, _)) in &report.got {
        *goods.entry(key.item).or_insert(0) += i128::from(*n);
    }
    for (key, n) in &report.used {
        *goods.entry(key.item).or_insert(0) -= i128::from(*n);
    }
    for (item, (n, _)) in &report.sold {
        *goods.entry(*item).or_insert(0) -= i128::from(*n);
    }
    goods
}

/// The next command of a walk, out of what there is; `None` for a save and a load.
#[expect(clippy::too_many_lines, reason = "one arm for each command")]
fn command(sim: &Sim, dice: &mut Dice) -> Option<Command> {
    let bank = &sim.world.bank;
    if sim.world.away.is_some() {
        let steps = 1 + u32::try_from(dice.to(200_000)).unwrap();
        return Some(Command::CatchUp { steps });
    }
    let mut keys: Vec<StackKey> = bank.stacks.keys().copied().collect();
    keys.extend(bank.instances.copies().map(|((item, rarity), _)| StackKey {
        rarity,
        ..StackKey::common(item)
    }));
    let packed: Vec<StackKey> = bank.bundles.keys().copied().collect();
    let things: Vec<InstanceId> = bank.instances.entries().map(|(id, ..)| id).collect();
    let nothing = StackKey::common(ItemId(0));
    let key = dice.one(&keys).unwrap_or(nothing);
    let pack = dice.one(&packed).unwrap_or(nothing);
    let thing = dice.one(&things).unwrap_or(InstanceId(0));
    let what = if dice.to(2) == 0 {
        Holding::Stack(key)
    } else {
        Holding::Instance(thing)
    };
    let (many, way) = (dice.count(), dice.pick());
    let actions: Vec<ActionId> = sim.content.actions.names.ids().collect();
    let action = dice.one(&actions).unwrap();
    let kiln = sim.content.projects.find("kiln").map(|(id, _)| id).unwrap();
    let brick = sim.content.actions.find("fire_brick").map(|(id, _)| id);
    let brick = brick.unwrap();
    let improve = sim.content.actions.find("improve_wood").map(|(id, _)| id);
    let slots: Vec<_> = sim.world.equipped.keys().copied().collect();
    let chosen = |dice: &mut Dice| -> Vec<Chosen> {
        let some = 1 + dice.to(6);
        let one = |dice: &mut Dice| {
            let packed = dice.to(3) == 0;
            let what = match dice.to(3) {
                0 => Holding::Instance(dice.one(&things).unwrap_or(InstanceId(0))),
                _ if packed => Holding::Stack(pack),
                _ => Holding::Stack(dice.one(&keys).unwrap_or(nothing)),
            };
            let (from, to) = (dice.ql(), dice.ql());
            let whole = dice.to(2) == 0;
            Chosen {
                what,
                packed,
                from: if whole { Ql(0) } else { from.min(to) },
                to: if whole { Ql(u32::MAX) } else { from.max(to) },
                count: dice.count(),
            }
        };
        (0..some).map(|_| one(dice)).collect()
    };
    let on = dice.to(3) != 0;
    Some(match dice.to(33) {
        0 | 1 => Command::Bank(BankCmd::Sell { what, count: many }),
        2 | 3 => Command::Bank(BankCmd::SellOf {
            key,
            pick: way,
            count: many,
        }),
        4 => Command::Bank(BankCmd::SellBelow {
            item: (dice.to(6) != 0).then_some(key.item),
            below: dice.ql(),
        }),
        5 | 6 => Command::Bank(BankCmd::Bundle { what, count: many }),
        7 | 8 => Command::Bank(BankCmd::BundleOf {
            key,
            pick: way,
            count: many,
        }),
        9 => Command::Bank(BankCmd::SellBundles {
            key: pack,
            count: many,
        }),
        10 | 11 => Command::Bank(BankCmd::BreakUp {
            key: pack,
            count: many,
        }),
        12 => Command::Bank(BankCmd::Lock { what, on }),
        13 => Command::Bank(BankCmd::SellMany(chosen(dice))),
        14 => Command::Bank(BankCmd::BundleMany(chosen(dice))),
        15 => Command::Bank(BankCmd::Split {
            item: key.item,
            below: on.then(|| dice.ql()),
        }),
        16 => Command::Gear(GearCmd::Wear(thing)),
        17 => Command::Gear(GearCmd::TakeOff(dice.one(&slots)?)),
        18 => Command::Start {
            action: improve?,
            target: Some(thing),
            until: Until::Forever,
        },
        19 => Command::Setting(SettingCmd::Pick { action, pick: way }),
        20 | 21 => Command::Start {
            action,
            target: None,
            until: Until::Forever,
        },
        22 => Command::Project(ProjectCmd::Load {
            action: brick,
            units: u32::try_from(dice.to(12)).unwrap(),
        }),
        23 => Command::Project(ProjectCmd::Unload {
            station: kiln,
            room: u8::try_from(dice.to(3)).unwrap(),
        }),
        24 => Command::Project(ProjectCmd::Take { station: kiln }),
        25 => Command::Shop(ShopCmd::Buy {
            shop: ShopId(u16::try_from(dice.to(3)).unwrap()),
            offer: u16::try_from(dice.to(3)).unwrap(),
            count: 1 + u32::try_from(dice.to(20)).unwrap(),
        }),
        // Mostly of the work that runs, or nothing would ever be sold.
        28..=30 => Command::Setting(SettingCmd::AutoSell {
            action: match &sim.world.activity {
                Activity::Working(work) if on => work.action,
                _ => action,
            },
            what: match dice.to(6) {
                0 => AutoSell::TakeBack,
                1 => AutoSell::Below(None),
                2 => AutoSell::KeepRare(dice.to(2) == 0),
                _ => AutoSell::Below(Some(dice.ql())),
            },
        }),
        31 => {
            let find = |id| sim.content.items.find(id).map(|(item, _)| item);
            let fuels = [None, find("coal"), find("yew"), find("clay")];
            Command::Project(ProjectCmd::Feed {
                station: sim.content.projects.find("forge").map(|(id, _)| id)?,
                fuel: dice.one(&fuels).flatten(),
            })
        }
        26 if on => Command::Advance {
            steps: 1 + u32::try_from(dice.to(20_000)).unwrap(),
        },
        26 => Command::Away {
            seconds: 1 + dice.to(9_000),
        },
        _ => return None,
    })
}

/// Fails the step with what is wrong.
macro_rules! must {
    ($ok:expr, $($why:tt)+) => {
        if !$ok {
            return Err(format!($($why)+));
        }
    };
}

/// The coins `cmd` says it will pay, and how many units go, before it is done.
fn quote(sim: &Sim, cmd: &BankCmd) -> Option<(u64, u64)> {
    let sale = match cmd {
        BankCmd::SellOf { key, pick, count } => sale_of(sim, *key, *pick, *count),
        BankCmd::Sell {
            what: Holding::Stack(key),
            count,
        } => sale_of(sim, *key, Pick::Worst, *count),
        BankCmd::SellBundles { key, count } => bundle::sale(sim, *key, *count),
        BankCmd::SellMany(chosen) => choice::takes(sim, chosen).sale,
        _ => return None,
    };
    Some((sale.count, sale.pays.0))
}

/// What the goods that left the bank are worth in thousandths of a hundredth, reckoned
/// here from what is missing, and in how many lots.
fn worth_of_gone(before: &Sim, after: &Sim) -> (u128, u128) {
    let better = mods::prices(&before.content, &before.world);
    let units = |sim: &Sim| {
        let mut units: BTreeMap<(ItemId, Rarity, u32), (u64, u64)> = BTreeMap::new();
        let mut put = |item, rarity, n: u64, sum: u64| {
            let fine = u32::try_from(sum / n.max(1)).unwrap() / Ql::SCALE;
            let own = units.entry((item, rarity, fine)).or_default();
            *own = (own.0 + n, own.1 + sum);
        };
        let bank = &sim.world.bank;
        for (key, stack) in &bank.stacks {
            for lot in stack.lots() {
                put(key.item, key.rarity, lot.count, lot.ql_sum);
            }
        }
        for (key, pile) in bank
            .bundles
            .iter()
            .flat_map(|(k, p)| p.iter().map(move |p| (k, p)))
        {
            for lot in pile.first(u64::MAX) {
                put(key.item, key.rarity, lot.count, lot.ql_sum);
            }
        }
        for (_, thing, n) in bank.instances.entries() {
            put(thing.item, thing.rarity, n, n * u64::from(thing.ql.0));
        }
        units
    };
    let left = units(after);
    let (mut sum, mut lots) = (0_u128, 0);
    for (key, (n, ql_sum)) in units(before) {
        let (m, less) = left.get(&key).copied().unwrap_or_default();
        if n > m {
            let gone = n - m;
            let ql = Ql(u32::try_from(ql_sum.saturating_sub(less) / gone).unwrap());
            let kind = (key.0, key.1);
            sum += u128::from(rarity::sells_for(&before.content, kind, ql, gone * 1_000, better).0);
            lots += 1;
        }
    }
    (sum, lots)
}

/// How often the walks came by what is rare in them: goods sold as they were made, live and
/// away, what was saved up taken back and saved in a file, and a fire lit in the forge.
static SEEN: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// Counts what the step from `before` came by.
fn note(before: &Sim, after: &Sim, events: &[Event], cmd: Option<&Command>) {
    let saved = |sim: &Sim| {
        sim.world
            .autosell
            .values()
            .any(|rule| !rule.saved.is_empty())
    };
    let run = |sim: &Sim| {
        sim.world
            .away
            .as_ref()
            .map_or(0, |run| run.report.sold.len())
    };
    let lit = |sim: &Sim| {
        sim.world
            .projects
            .fires
            .values()
            .any(|f| f.burning.is_some())
    };
    let takes = matches!(
        cmd,
        Some(Command::Setting(SettingCmd::AutoSell {
            what: AutoSell::TakeBack,
            ..
        }))
    );
    let came = [
        events.iter().any(|e| matches!(e, Event::AutoSold { .. })),
        run(after) > run(before),
        takes && saved(before) && !saved(after),
        cmd.is_none() && saved(before),
        lit(after) && !lit(before),
    ];
    for (seen, _) in SEEN.iter().zip(came).filter(|(_, came)| *came) {
        seen.fetch_add(1, Ordering::Relaxed);
    }
}

/// The first lines in which two worlds differ.
fn unlike(one: &Sim, other: &Sim) -> String {
    // Which things were changed lately is no part of the world (`Singles`).
    let text = |sim: &Sim| {
        let (text, mut skips) = (format!("{:#?}", sim.world), None);
        let mut lines: Vec<String> = Vec::new();
        for line in text.lines() {
            let depth = line.len() - line.trim_start().len();
            match skips {
                Some(own) if depth > own => {}
                Some(_) => skips = None,
                None if line.ends_with("stirred: {") => skips = Some(depth),
                None if line.ends_with("stirred: {},") => {}
                None => lines.push(line.trim().to_owned()),
            }
        }
        lines
    };
    let (one, other) = (text(one), text(other));
    let at = one.iter().zip(&other).position(|(a, b)| a != b);
    let near = |lines: &[String]| {
        let from = at.unwrap_or(0).saturating_sub(12).min(lines.len());
        lines[from..].iter().take(24).cloned().collect::<Vec<_>>()
    };
    format!("{:?}\nbut it was {:?}", near(&one), near(&other))
}

/// Does one step of a walk and checks all of the books.
#[expect(clippy::too_many_lines, reason = "one check after another")]
fn step(sim: &mut Sim, number: u64, log: &mut Vec<String>) -> Result<(), String> {
    let Some(cmd) = command(sim, &mut Dice(number)) else {
        log.push("save and load".into());
        let text = save(sim);
        let (back, _, notes) =
            from_text(Arc::clone(&sim.content), &text).map_err(|e| format!("{e:?}"))?;
        must!(
            !notes.edited && notes.orphaned.is_empty(),
            "notes: {notes:?}"
        );
        must!(
            back.world == sim.world,
            "another game came back: {}",
            unlike(&back, sim)
        );
        must!(save(&back) == text, "saving it again writes another text");
        note(sim, &back, &[], None);
        *sim = back;
        return Ok(());
    };
    log.push(format!("{cmd:?}"));
    let before = sim.clone();
    let mut sink = VecSink::new(0);
    let checked = sim.check(&cmd);
    let done = sim.apply_to(&cmd, &mut sink);
    must!(checked == done, "check says {checked:?}, doing it {done:?}");
    if let Err(why) = done {
        must!(
            sim.world == before.world,
            "refused with {why:?}, yet changed"
        );
        must!(sink.events.is_empty(), "refused, yet it told of something");
        return Ok(());
    }
    note(&before, sim, &sink.events, Some(&cmd));
    let (old, new) = (in_bank(&before), in_bank(sim));
    let (mut goods, mut coins) = told(&sink.events);
    // What a time away brings is told in its report alone.
    if let Some(run) = &before.world.away {
        let over = sink.events.iter().find_map(|event| match event {
            Event::AwayOver(report) => Some(&**report),
            _ => None,
        });
        let now = over.or(sim.world.away.as_ref().map(|run| &run.report));
        let now = now.ok_or("no report of the time away")?;
        coins = i128::from(now.coins) - i128::from(run.report.coins);
        goods = reported(now);
        for (item, n) in reported(&run.report) {
            *goods.entry(item).or_insert(0) -= n;
        }
    }
    let mut want = counts(&old);
    for (item, n) in goods {
        *want.entry(item).or_insert(0) += n;
    }
    want.retain(|_, n| *n != 0);
    let there = counts(&new);
    let off = want.keys().chain(there.keys());
    let off: Vec<_> = off
        .filter(|item| want.get(item) != there.get(item))
        .collect();
    let name = |item: &&ItemId| sim.content.items.names.name(**item).to_owned();
    must!(
        off.is_empty(),
        "goods: of {:?} told {:?}, there {:?}",
        off.iter().map(name).collect::<Vec<_>>(),
        off.iter().map(|item| want.get(item)).collect::<Vec<_>>(),
        off.iter().map(|item| there.get(item)).collect::<Vec<_>>(),
    );
    let paid = i128::from(sim.world.coins.0) - i128::from(before.world.coins.0);
    must!(paid == coins, "coins: told {coins}, paid {paid}");
    // What is saved up is less than a sale, and only of what the recipe makes.
    for (action, rule) in &sim.world.autosell {
        let outputs = &sim.content.actions.get(*action).outputs;
        for (key, pile) in &rule.saved {
            must!(
                pile.count() > 0 && (pile.size == 0 || pile.count() < pile.size),
                "{key:?}: {pile:?} waits"
            );
            must!(
                outputs.iter().any(|out| out.item == key.item),
                "{key:?} of {action:?}"
            );
            must!(
                rule.sell_rare
                    || key.rarity == Rarity::Common
                    || !matches!(cmd, Command::Advance { .. })
                    || {
                        let old = before
                            .world
                            .autosell
                            .get(action)
                            .and_then(|rule| rule.saved.get(key));
                        old.is_some_and(|old| old.count() >= pile.count())
                    },
                "the rare {key:?} was to stay"
            );
        }
    }
    let total = |stack: &rules::state::Stack| {
        let lots = stack.lots().iter();
        lots.fold((0, 0), |all, lot| (all.0 + lot.count, all.1 + lot.ql_sum))
    };
    for (key, stack) in &sim.world.bank.stacks {
        must!(
            total(stack) == (stack.count, stack.ql_sum),
            "{key:?} doesn't add up"
        );
        let lots = stack.lots().iter();
        must!(
            lots.clone().all(|l| l.count > 0 && l.ql() <= Ql::MAX),
            "{key:?}: {stack:?}"
        );
    }
    kept_things(&before, sim, &cmd)?;
    let moves_only = match &cmd {
        Command::Bank(cmd) => {
            quote(&before, cmd).is_none()
                && !matches!(cmd, BankCmd::Sell { .. } | BankCmd::SellBelow { .. })
        }
        Command::Gear(_) | Command::Setting(_) | Command::Project(_) => true,
        _ => false,
    };
    if moves_only {
        let (old, new) = (everywhere(&before), everywhere(sim));
        must!(old == new, "moved only, yet: {old:?} to {new:?}");
        must!(paid == 0, "nobody pays for that");
    } else if let Command::Bank(cmd) = &cmd {
        if let Some((n, pays)) = quote(&before, cmd) {
            let gone: u64 =
                old.values().map(|v| v.0).sum::<u64>() - new.values().map(|v| v.0).sum::<u64>();
            must!(gone == n, "{n} said to go, {gone} went");
            must!(
                paid == i128::from(pays),
                "{pays} said to be paid, {paid} were"
            );
        }
        let (worth, lots) = worth_of_gone(&before, sim);
        let (worth, paid) = (worth / 100_000, paid.unsigned_abs());
        // The quality of a lot is floored, and what is sold together is floored once.
        let bundles = before.world.bank.bundles.values().flatten();
        let bundles: u64 = bundles.map(rules::state::Pile::bundles).sum();
        let of_packs = matches!(cmd, BankCmd::SellBundles { .. } | BankCmd::SellMany(_));
        let more = if of_packs { u128::from(bundles) } else { 0 };
        must!(
            paid <= worth + worth / 100 + 1 + more,
            "worth {worth}, paid {paid}"
        );
        must!(
            paid + worth / 100 + 1 + lots >= worth,
            "worth {worth}, paid only {paid}"
        );
    }
    Ok(())
}

/// Locked things, what is worn and what is in bundles stay out of all that isn't theirs.
fn kept_things(before: &Sim, after: &Sim, cmd: &Command) -> Result<(), String> {
    let (old, new) = (&before.world.bank, &after.world.bank);
    for (key, stack) in old.stacks.iter().filter(|(_, stack)| stack.locked) {
        let now = new.stacks.get(key).map_or(0, |stack| stack.count);
        let joined = matches!(cmd, Command::Bank(BankCmd::Split { .. }));
        must!(
            joined || now >= stack.count,
            "of the locked {key:?} {} went",
            stack.count - now
        );
    }
    let unlocks = matches!(cmd, Command::Bank(BankCmd::Lock { .. }));
    for (id, thing) in old.instances.own().iter().filter(|(_, thing)| thing.locked) {
        let there = new
            .instances
            .get(id)
            .is_some_and(|now| now.item == thing.item);
        must!(unlocks || there, "the locked {id:?} is gone");
    }
    for id in after.world.equipped.values() {
        must!(new.instances.contains_key(id), "the worn {id:?} is gone");
    }
    let taken_off = matches!(cmd, Command::Gear(_));
    let worn = before.world.equipped.len() <= after.world.equipped.len();
    must!(taken_off || worn, "a worn thing came off by itself");
    let Command::Bank(cmd) = cmd else {
        must!(old.bundles == new.bundles, "work changed the bundles");
        return Ok(());
    };
    // One that is asked for by itself may go though a role has it: only what is worn or
    // worked on may not (`bank_cmd::in_use`).
    let asked =
        |id| matches!(cmd, BankCmd::Sell { what: Holding::Instance(own), .. } if *own == id);
    let sells = !matches!(
        cmd,
        BankCmd::Lock { .. } | BankCmd::Split { .. } | BankCmd::BreakUp { .. }
    );
    let used = InUse::of(before);
    for (id, ..) in old.instances.entries().filter(|_| sells) {
        // A thing with nothing left to remember is counted under the number of its like.
        let now = old.instances.counts_as(id).unwrap_or(id);
        let there = new.instances.contains_key(&id) || new.instances.contains_key(&now);
        let there = !used.uses(Holding::Instance(id)) || there;
        must!(there || asked(id), "{id:?} was in use and went");
    }
    Ok(())
}

/// Walks `steps` from the bank of `seed`: the step that failed, why, and what was done.
fn walk(
    content: &Arc<Content>,
    seed: u64,
    steps: &[u64],
) -> Result<(), (usize, String, Vec<String>)> {
    let mut sim = start(content, seed);
    let mut log = Vec::new();
    for (at, &number) in steps.iter().enumerate() {
        let done = catch_unwind(AssertUnwindSafe(|| step(&mut sim, number, &mut log)));
        let done = done.unwrap_or_else(|why| {
            let text = why.downcast_ref::<String>().cloned();
            let text = text.or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            Err(format!("panicked: {}", text.unwrap_or_default()))
        });
        done.map_err(|why| (at, why, std::mem::take(&mut log)))?;
    }
    Ok(())
}

/// The fewest of `steps` that still fail.
fn shrink(content: &Arc<Content>, seed: u64, mut steps: Vec<u64>) -> Vec<u64> {
    let mut size = steps.len().div_ceil(2);
    loop {
        let mut at = 0;
        while at < steps.len() {
            let mut fewer = steps.clone();
            fewer.drain(at..(at + size).min(steps.len()));
            match walk(content, seed, &fewer) {
                Err((last, ..)) => {
                    fewer.truncate(last + 1);
                    steps = fewer;
                }
                Ok(()) => at += size,
            }
        }
        if size == 1 {
            return steps;
        }
        size = size.div_ceil(2);
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "how long to walk is asked of who runs the test, never by the rules"
)]
fn number(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.parse().ok()
}

#[test]
fn random_walks_lose_double_and_make_nothing() {
    const STEPS: u64 = 120;
    let content = content();
    let (first, walks) = match number("WALK_SEED") {
        Some(seed) => (seed, 1),
        None => (0, number("WALKS").unwrap_or(1_500)),
    };
    let next = AtomicU64::new(first);
    let one = || {
        loop {
            let seed = next.fetch_add(1, Ordering::Relaxed);
            if seed >= first + walks {
                return;
            }
            let mut dice = Dice(seed ^ 0xbad_cafe);
            let steps: Vec<u64> = (0..STEPS).map(|_| dice.next()).collect();
            let Err((last, ..)) = walk(&content, seed, &steps) else {
                continue;
            };
            let steps = shrink(&content, seed, steps[..=last].to_vec());
            let (_, why, log) = walk(&content, seed, &steps).unwrap_err();
            panic!("seed {seed}: {why}\n{}", log.join("\n"));
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(one);
        }
    });
    let seen = SEEN.each_ref().map(|n| n.load(Ordering::Relaxed));
    assert!(walks < 1_500 || seen.iter().all(|&n| n > 20), "{seen:?}");
}

/// A game with nothing in the bank but `n` nuggets, planks and saws of quality `ql`,
/// and of what stacks as many of 97.
fn hoard(n: u64, ql: Ql) -> Sim {
    let mut sim = Sim::new(content(), 1);
    sim.world.bank.instances.clear();
    sim.world.equipped.clear();
    for name in ["nugget", "plank_birch"] {
        let what = item(&sim, name);
        sim.world.bank.put(what, Rarity::Common, n, ql);
        sim.world.bank.put(what, Rarity::Common, n, Ql(970_000));
    }
    let saw = Instance::new(item(&sim, "saw"), ql);
    sim.world.bank.instances.add(&saw, n);
    sim
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

/// Up to here a stack's qualities can be summed (`Lot::put` says that it caps past it).
const MOST: u64 = u64::MAX / 1_000_000;

#[test]
fn the_largest_stacks_are_sold_bundled_and_saved_without_a_panic() {
    for n in [
        1_u64 << 40,
        MOST - 1,
        MOST,
        MOST + 1,
        u64::MAX / 1_000,
        u64::MAX - 1,
        u64::MAX,
    ] {
        for ql in [Ql(0), Ql(1), Ql(500_000), Ql::MAX] {
            let sim = hoard(n, ql);
            let coins = [0, u64::MAX - 1, u64::MAX];
            for (name, had) in ["nugget", "plank_birch", "saw"]
                .iter()
                .flat_map(|&n| coins.map(|c| (n, c)))
            {
                let mut sim = sim.clone();
                sim.world.coins = Coins(had);
                let key = StackKey::common(item(&sim, name));
                let what = Holding::Stack(key);
                let chosen = |packed| Chosen {
                    what,
                    packed,
                    from: Ql(0),
                    to: Ql(u32::MAX),
                    count: u64::MAX,
                };
                let all = u64::MAX;
                let cmds = [
                    BankCmd::Bundle { what, count: 1 },
                    BankCmd::BreakUp { key, count: all },
                    BankCmd::Bundle { what, count: all },
                    BankCmd::BreakUp { key, count: 1 },
                    BankCmd::BundleMany(vec![chosen(false)]),
                    BankCmd::SellBundles { key, count: 1 },
                    BankCmd::SellMany(vec![chosen(true)]),
                    BankCmd::SellOf {
                        key,
                        pick: Pick::Worst,
                        count: 1,
                    },
                    BankCmd::SellBelow {
                        item: Some(key.item),
                        below: Ql::MAX,
                    },
                    BankCmd::SellMany(vec![chosen(false)]),
                    BankCmd::Sell { what, count: all },
                ];
                for cmd in cmds {
                    let at = format!("{n} {name} of {ql:?}, {had} coins: {cmd:?}");
                    let (before, count) = (sim.world.coins, in_bank(&sim));
                    let moves = matches!(
                        cmd,
                        BankCmd::Bundle { .. } | BankCmd::BreakUp { .. } | BankCmd::BundleMany(_)
                    );
                    if sim.apply(&Command::Bank(cmd)).is_ok() && moves {
                        assert_eq!(counts(&in_bank(&sim)), counts(&count), "{at}");
                        if n <= MOST / 2 {
                            assert_eq!(in_bank(&sim), count, "{at}");
                        }
                    }
                    assert!(sim.world.coins >= before, "{at}");
                    let text = save(&sim);
                    let (back, ..) = from_text(Arc::clone(&sim.content), &text).unwrap();
                    // Past `MOST` units in all the sum of qualities caps.
                    let same = back.world == sim.world || n > MOST / 2;
                    assert!(same, "another game came back: {at}");
                }
            }
        }
    }
}

const OLD: [&str; 8] = [
    include_str!("saves/v2_fresh.ron"),
    include_str!("saves/v2_mid_gather.ron"),
    include_str!("saves/v2_mid_away.ron"),
    include_str!("saves/v2_in_combat.ron"),
    include_str!("saves/v3_fresh.ron"),
    include_str!("saves/v3_mid_gather.ron"),
    include_str!("saves/v3_mid_away.ron"),
    include_str!("saves/v3_in_combat.ron"),
];

/// Reads `text`, which may be damaged: refused, or a game that saves and goes on.
fn opens(content: &Arc<Content>, text: &str) -> Option<Sim> {
    let (mut sim, ..) = from_text(Arc::clone(content), text).ok()?;
    let again = save(&sim);
    let (back, ..) = from_text(Arc::clone(content), &again).unwrap();
    let twice = save(&back);
    let world = |text: &str| text[text.find("world:").unwrap()..].to_owned();
    let (again, twice) = (world(&again), world(&twice));
    let at = again
        .bytes()
        .zip(twice.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let part = |text: &str| {
        text[at.saturating_sub(80)..]
            .chars()
            .take(140)
            .collect::<String>()
    };
    assert!(
        back.world == sim.world,
        "a repaired save comes back as another game: {} / {}",
        part(&again),
        part(&twice)
    );
    let _ = sim.apply(&Command::Advance { steps: 600 });
    Some(back)
}

/// How many stacks, single things and skills of `whole` are not in `sim` as they were.
fn lost(whole: &Sim, sim: &Sim) -> usize {
    let (old, new) = (&whole.world.bank, &sim.world.bank);
    let stacks = old.stacks.iter();
    let stacks = stacks.filter(|(key, stack)| new.stacks.get(key) != Some(stack));
    // By what they are: of two with one number, one gets another.
    let mut there: Vec<_> = new.instances.entries().map(|(_, thing, _)| thing).collect();
    let things = old.instances.entries().filter(|(_, thing, _)| {
        let at = there.iter().position(|own| own == thing);
        at.map(|at| there.swap_remove(at)).is_none()
    });
    let skills = whole.world.skills.iter().zip(&sim.world.skills);
    stacks.count() + things.count() + skills.filter(|(old, new)| old != new).count()
}

#[test]
fn a_save_cut_short_is_refused_at_every_length() {
    let content = rules::content::fixtures::tiny();
    for text in OLD {
        let whole = text.trim_end();
        for at in (0..whole.len()).filter(|&at| whole.is_char_boundary(at)) {
            assert!(
                from_text(Arc::clone(&content), &whole[..at]).is_err(),
                "cut at {at}"
            );
        }
    }
}

#[test]
fn a_damaged_save_is_refused_or_keeps_the_rest() {
    let content = rules::content::fixtures::tiny();
    let (mut dice, mut opened) = (Dice(3), 0);
    for (at, text) in OLD.iter().enumerate() {
        let whole = opens(&content, text).unwrap();
        for _ in 0..number("WALKS").unwrap_or(1_500) {
            let mut bytes = text.as_bytes().to_vec();
            let edits = 1 + usize::try_from(dice.to(4)).unwrap();
            for _ in 0..edits {
                let place = usize::try_from(dice.to(bytes.len() as u64)).unwrap();
                match dice.to(3) {
                    0 => bytes[place] = dice.one(b"0123456789-,:()[]{}\"aZ_ ").unwrap(),
                    1 => drop(bytes.remove(place)),
                    _ => bytes.insert(place, dice.one(b"0123456789").unwrap()),
                }
            }
            let Ok(damaged) = String::from_utf8(bytes) else {
                continue;
            };
            let read = catch_unwind(AssertUnwindSafe(|| opens(&content, &damaged)));
            let read = read.unwrap_or_else(|_| panic!("fixture {at} ends the game:\n{damaged}"));
            if let Some(sim) = read {
                opened += 1;
                let lost = lost(&whole, &sim);
                assert!(
                    lost <= edits,
                    "{edits} edits took {lost} things, and nothing said:\n{damaged}"
                );
            }
        }
    }
    assert!(opened > 100, "only {opened} of the damaged saves opened");
}

#[test]
fn a_stack_past_the_cap_of_its_sum_keeps_what_isnt_taken() {
    let mut stack = rules::state::Stack::default();
    stack.put(MOST, Ql(500_000));
    stack.put(MOST, Ql::MAX);
    assert_eq!(stack.ql_sum, u64::MAX, "it caps");
    assert_eq!(stack.take_as(MOST, Pick::Best).count, MOST);
    assert_eq!((stack.count, stack.ql()), (MOST, Ql(500_000)));
}

#[test]
fn bundles_that_become_alike_are_one_pile_before_a_save_too() {
    let mut sim = Sim::new(content(), 1);
    let key = StackKey::common(item(&sim, "brick"));
    let pile = |lots: &[(u64, u32)]| {
        let mut pile = rules::state::Pile {
            size: 2,
            ..rules::state::Pile::default()
        };
        for &(n, at) in lots {
            pile.put(Lot::of(n, Ql(at * Ql::SCALE)));
        }
        pile
    };
    sim.world.bank.set_aside(key, pile(&[(2, 5), (4, 95)]));
    sim.world.bank.set_aside(key, pile(&[(2, 95)]));
    assert_eq!(sim.world.bank.bundles[&key].len(), 2);
    let cmd = Command::Bank(BankCmd::SellBundles { key, count: 1 });
    sim.apply(&cmd).unwrap();
    assert_eq!(sim.world.bank.bundles[&key].len(), 1);
    assert_eq!(sim.world.bank.bundled(key), (3, 6));
    let (back, ..) = from_text(Arc::clone(&sim.content), &save(&sim)).unwrap();
    assert!(back.world == sim.world, "{}", unlike(&back, &sim));
}

#[test]
fn a_stack_saved_as_better_than_perfect_is_perfect() {
    let content = rules::content::fixtures::tiny();
    let mut sim = Sim::new(Arc::clone(&content), 1);
    let key = sim
        .world
        .bank
        .put(item(&sim, "log_birch"), Rarity::Common, 4, Ql(500_000));
    let mut file = rules::save::SaveFile::of(&sim, &made(&content), &SaveMeta::default());
    file.world.bank.held = rules::save::dto::HeldDto::default();
    file.world.bank.stacks = vec![rules::save::dto::StackDto {
        item: "log_birch".into(),
        rarity: "common".into(),
        count: 4,
        ql_sum: 40_000_000,
        ..Default::default()
    }];
    let sim = opens(&content, &file.to_text()).unwrap();
    assert_eq!(sim.world.bank.stack(key).unwrap().ql(), Ql::MAX);
}

#[test]
fn two_things_saved_with_one_number_are_both_there() {
    let content = rules::content::fixtures::tiny();
    let text = OLD[1].replace("(id:1,item:\"saw\"", "(id:0,item:\"saw\"");
    assert_ne!(text, OLD[1]);
    let (whole, sim) = (opens(&content, OLD[1]), opens(&content, &text));
    assert_eq!(lost(&whole.unwrap(), &sim.unwrap()), 0);
}
