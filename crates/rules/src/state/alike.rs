//! Plain copies counted come to the same as each thing by itself (ticket 0722):
//! the same commands on two worlds, one of which never counts.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use shuyi_core::TurnRules;

use super::singles::{WALKED, address};
use super::{Activity, Instance, Rarity, Until, World};
use crate::bank_cmd::{BankCmd, in_use};
use crate::command::{Command, Holding};
use crate::content::fixtures::{PARTS, TINY, UPGRADE};
use crate::content::{Content, ContentFile};
use crate::event::Event;
use crate::ids::{InstanceId, ShopId};
use crate::in_use::InUse;
use crate::shop::ShopCmd;
use crate::sim::Sim;
use crate::units::{Coins, Pts, Ql};
use crate::work::ends::ends;

/// What a single thing is, but for its number.
type Seen = String;

/// All single things there are, bundled ones too, and whether each is worn or
/// worked on, with how many there are.
fn seen(world: &World) -> BTreeMap<(Seen, bool, bool), u64> {
    let mut all = BTreeMap::new();
    let bundled = world.bank.bundles.values().flatten();
    let bundled = bundled.map(|pile| (&pile.singles, true));
    for (singles, bundled) in bundled.chain([(&world.bank.instances, false)]) {
        for (id, thing, n) in singles.entries() {
            let mut used = 0;
            if !bundled && in_use(world, id) {
                used = 1;
                *all.entry((format!("{thing:?}"), true, false)).or_default() += 1;
            }
            if n > used {
                let key = (format!("{thing:?}"), false, bundled);
                *all.entry(key).or_default() += n - used;
            }
        }
    }
    all
}

/// A thing of `world` that is `seen`: the one the game uses, or if not `used` another
/// where there is one.
fn find(sim: &Sim, thing: &Seen, used: bool) -> Option<InstanceId> {
    let in_use_now = InUse::of(sim);
    let all = sim.world.bank.instances.entries();
    let alike = all.filter(|(_, own, _)| format!("{own:?}") == *thing);
    let first = |id| in_use_now.uses(Holding::Instance(id)) || in_use(&sim.world, id);
    let alike = alike.map(|(id, ..)| (first(id) != used, id));
    alike.min().map(|(_, id)| id)
}

/// A command for the world, by a number for the kind and others for which and how
/// many. The thing it is about is told by what it is.
fn command(sim: &Sim, thing: Option<&Seen>, (kind, n): (u8, u16)) -> Option<Command> {
    let start = |name: &str, target, until| {
        Some(Command::Start {
            action: sim.content.actions.names.get(name)?,
            target,
            until,
        })
    };
    let count = u64::from(n % 7 + 1);
    let one = |used| Some(Holding::Instance(find(sim, thing?, used)?));
    let bank = |cmd| Some(Command::Bank(cmd));
    match kind {
        0 | 1 => start("saw_plank_birch", None, Until::Forever),
        2 | 3 => start("fit_saw", None, Until::Count(u32::from(n % 9) + 1)),
        4 | 5 => {
            let target = Some(find(sim, thing?, true)?);
            let best = sim.world.bank.instances[&target?].best;
            let until = match n % 3 {
                0 => Until::QlAtLeast(best),
                1 => Until::Count(3),
                _ => Until::Forever,
            };
            start("improve_wood", target, until)
        }
        6 => bank(BankCmd::Lock {
            what: one(true)?,
            on: n % 4 < 3,
        }),
        7 | 8 => bank(BankCmd::Sell {
            what: one(false)?,
            count,
        }),
        9 => bank(BankCmd::SellBelow {
            item: None,
            below: Ql(u32::from(n % 50) * 10_000),
        }),
        10 | 11 => bank(BankCmd::Bundle {
            what: one(false)?,
            count,
        }),
        12 | 13 => Some(Command::Shop(ShopCmd::Buy {
            shop: ShopId(0),
            offer: 0,
            count: u32::from(n % 7 + 1),
        })),
        14 => start("fell_birch", None, Until::Forever),
        _ => Some(Command::Stop),
    }
}

/// Saws and hatchets that sell in bundles, or `dear` ones that sell one by one.
fn content(dear: bool) -> Arc<Content> {
    let mut tiny = TINY.to_owned();
    if dear {
        tiny = tiny.replace(r#"value: "0.90c""#, r#"value: "9.00c""#);
        tiny = tiny.replace(r#"value: "1.20c""#, r#"value: "12.00c""#);
    }
    assert_eq!(dear, tiny != TINY);
    let files = [("tiny", tiny.as_str()), ("up", UPGRADE), ("parts", PARTS)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    Arc::new(Content::build(&files).unwrap_or_else(|e| panic!("{e:#?}")))
}

fn world(seed: u64, skill: u32, dear: bool) -> Sim {
    let mut sim = Sim::new(content(dear), seed);
    sim.world.skills.fill(Pts::points(skill));
    sim.world.coins = Coins(1_000_000);
    let content = Arc::clone(&sim.content);
    for (name, n, ql) in [
        ("log_birch", 400, 300_000),
        ("plank_birch", 300, 300_000),
        ("saw_blade", 5, 300_000),
        ("saw_blade", 5, 300_050),
        ("saw_blade", 9, 410_000),
        ("saw", 12, 230_000),
        ("hatchet", 6, 200_000),
        ("crude_saw", 3, 50_000),
    ] {
        let item = content.items.names.get(name).unwrap();
        sim.world.grant(&content, item, n, Ql(ql));
    }
    sim
}

/// Plays `plays` on two worlds, one of which counts plain copies, and holds the two against
/// each other after each. Says the one that counts.
fn both(
    (seed, skill, dear): (u64, u32, bool),
    plays: Vec<(u8, u16, u32)>,
) -> Result<Sim, TestCaseError> {
    let mut counted = world(seed, skill, dear);
    let mut single = counted.clone();
    single.world.bank.instances.apart = true;
    for (kind, n, steps) in plays {
        let things = seen(&counted.world);
        let things: Vec<_> = things.keys().filter(|(.., bundled)| !bundled).collect();
        let thing = things.get(usize::from(n / 7) % things.len().max(1));
        let thing = thing.map(|(thing, ..)| thing);
        let said = [&mut counted, &mut single].map(|sim| {
            let command = command(sim, thing, (kind, n));
            let said = command.map(|command| sim.apply(&command).map(|_| ()));
            sim.apply(&Command::Advance { steps }).unwrap();
            said
        });
        prop_assert_eq!(&said[0], &said[1]);
        let (one, other) = (&counted.world, &single.world);
        prop_assert_eq!(seen(one), seen(other), "after {:?}", (kind, n, steps));
        prop_assert_eq!(&one.bank.stacks, &other.bank.stacks);
        prop_assert_eq!((one.coins, &one.skills), (other.coins, &other.skills));
        prop_assert_eq!(&one.rng, &other.rng);
        prop_assert_eq!(one.activity.action(), other.activity.action());
        prop_assert_eq!(single.world.bank.instances.copies().count(), 0);
    }
    Ok(counted)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn counted_or_each_by_itself_all_comes_out_the_same(
        seed in any::<u64>(),
        skill in 1u32..70,
        dear in any::<bool>(),
        plays in proptest::collection::vec((0u8..16, any::<u16>(), 0u32..60_000), 1..25),
    ) {
        let mut counted = both((seed, skill, dear), plays)?;
        // Nor does a save change any of it, or what comes of it.
        let made = shuyi_core::made::Made::new("test", shuyi_core::made::ContentHash(1));
        let text = crate::save::to_text(&counted, &made, &crate::save::SaveMeta::default());
        let (mut back, ..) = crate::save::from_text(content(dear), &text).unwrap();
        prop_assert_eq!(&back.world, &counted.world);
        for sim in [&mut back, &mut counted] {
            sim.apply(&Command::Advance { steps: 9_000 }).unwrap();
        }
        prop_assert_eq!(back.world, counted.world);
    }
}

/// A saw kept up just as its use came round to nothing was as new to the step, so it was
/// counted with those at rest and the locked one was used from there on. Kept one by one it
/// was still the one in use.
#[test]
fn a_saw_kept_up_to_the_step_stays_the_one_in_use() {
    let plays = [
        (0, 0, 16_495),
        (15, 0, 0),
        (6, 59_318, 0),
        (14, 0, 0),
        (4, 1_442, 54_270),
        (0, 0, 2_080),
    ];
    let sim = both((0, 6, false), plays.to_vec()).unwrap();
    let saw = sim.content.items.names.get("saw").unwrap();
    let own = sim.world.bank.instances.own().values();
    let own = own.filter(|i| i.item == saw);
    let own: Vec<_> = own.map(|i| (i.locked, i.used > 0, i.best)).collect();
    // Of one that is locked and one that was in use before, that one is.
    let best = Ql(230_000);
    assert_eq!(own, [(false, true, best), (true, false, best)]);
}

/// Of saws as good as each other: the one in use whatever the others are, then a locked
/// one, then any; and the numbers they have say nothing.
#[test]
fn of_equal_saws_the_one_in_use_goes_first_whatever_their_numbers_are() {
    let sim = world(2, 50, false);
    let named = |name: &str| sim.content.items.names.get(name).unwrap();
    let (saw, hatchet) = (named("saw"), named("hatchet"));
    let kind = sim.content.items.get(saw).tool.as_ref().unwrap().kind;
    let rest = Instance::new(saw, Ql(230_000));
    let locked = Instance {
        locked: true,
        ..rest.clone()
    };
    let used = Instance {
        used: 7,
        ..rest.clone()
    };
    let lost = Instance {
        ql: Ql(225_000),
        used: 3,
        ..rest.clone()
    };
    let better = Instance::new(saw, Ql(230_100));
    let other = Instance::new(hatchet, Ql(900_000));
    let order = [better, lost, used, locked, rest];
    for from in 0..order.len() {
        let mut things = order[from..].to_vec();
        things.push(other.clone());
        for turned in [false, true] {
            things.reverse();
            for apart in [false, true] {
                let mut sim = sim.clone();
                sim.world.bank.instances = super::Singles::default();
                sim.world.bank.instances.apart = apart;
                for thing in &things {
                    let id = sim.world.new_instance();
                    sim.world.bank.instances.insert(id, thing.clone());
                }
                sim.world.gather();
                let world = &sim.world;
                let all = crate::gear::Work::All;
                let picked = crate::gear::best_tool(&sim.content, world, &world.bank, (kind, all));
                let picked = &world.bank.instances[&picked.unwrap().0];
                assert_eq!(picked, &order[from], "{turned} {apart}");
            }
        }
    }
}

/// The one in use and the best are what a sale of many alike things leaves.
#[test]
fn of_many_alike_the_one_in_use_and_better_ones_are_safe() {
    let mut sim = world(1, 50, true);
    let saw = sim.content.items.names.get("saw").unwrap();
    let start = sim.content.actions.names.get("saw_plank_birch").unwrap();
    let start = Command::Start {
        action: start,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap();
    sim.apply(&Command::Advance { steps: 40_000 }).unwrap();
    // Worn a hair, it is still the one in use: one, not each in its turn.
    let own = |sim: &Sim| {
        let own = sim.world.bank.instances.own().values();
        own.filter(|i| i.item == saw).cloned().collect::<Vec<_>>()
    };
    let worn = own(&sim);
    assert_eq!(worn.len(), 1, "{worn:?}");
    assert!(worn[0].used > 0 && worn[0].best == Ql(230_000));
    let all = BankCmd::SellBelow {
        item: Some(saw),
        below: Ql(900_000),
    };
    sim.apply(&Command::Bank(all)).unwrap();
    assert_eq!(own(&sim), worn);
    let left = sim.world.bank.instances.of_with(saw);
    let left = left.map(|(_, i, n)| (i.best, n)).collect::<Vec<_>>();
    assert_eq!(left, [(Ql(230_000), 1)], "it alone is left");
    // None used yet: as many as there are but one go by themselves.
    let mut sim = world(1, 50, false);
    sim.apply(&Command::Advance { steps: 1 }).unwrap();
    let what = address(saw, Rarity::Common, Ql(230_000)).unwrap();
    let offer = crate::bundle::offer(&sim, Holding::Instance(what)).unwrap();
    assert_eq!(offer.loose, 11 + 1, "eleven of twelve and the worse one");
    assert_eq!(offer.takes(1)[0].1, 1, "the worse one first");
}

/// What anything costs goes by how many kinds and qualities there are, not by how many
/// things: 100,000 saws of ten qualities are as many entries as ten, and nothing a
/// player does nor a save goes through them one by one. (The rules have no clock to
/// time it by.)
#[test]
fn a_hundred_thousand_copies_cost_about_as_much_as_ten() {
    let play = |each: u64| {
        let mut sim = world(3, 50, true);
        let saw = sim.content.items.names.get("saw").unwrap();
        for at in 1..=10 {
            let thing = Instance::new(saw, Ql(at * 50_000));
            sim.world.bank.instances.add(&thing, each);
        }
        // Counts what the world began with.
        sim.apply(&Command::Advance { steps: 1 }).unwrap();
        let entries = sim.world.bank.instances.entries().count();
        WALKED.set(0);
        let what = address(saw, Rarity::Common, Ql(250_000)).unwrap();
        let what = Holding::Instance(what);
        let sell = BankCmd::Sell { what, count: 1 };
        let below = BankCmd::SellBelow {
            item: Some(saw),
            below: Ql(490_000),
        };
        for name in ["saw_plank_birch", "fit_saw", "improve_wood"] {
            let start = Command::Start {
                action: sim.content.actions.names.get(name).unwrap(),
                target: find(
                    &sim,
                    &format!("{:?}", Instance::new(saw, Ql(500_000))),
                    true,
                )
                .filter(|_| name == "improve_wood"),
                until: Until::Forever,
            };
            for command in [
                start,
                Command::Advance { steps: 20_000 },
                Command::Bank(sell.clone()),
                Command::Away { seconds: 900 },
                Command::CatchUp { steps: 54_000 },
            ] {
                sim.apply(&command).unwrap();
            }
        }
        sim.apply(&Command::Bank(below)).unwrap();
        let made = shuyi_core::made::Made::new("test", shuyi_core::made::ContentHash(1));
        let text = crate::save::to_text(&sim, &made, &crate::save::SaveMeta::default());
        assert_eq!(WALKED.get(), 0, "copy by copy");
        (
            entries,
            sim.world.bank.instances.entries().count(),
            text.len(),
        )
    };
    let (few, many) = (play(10), play(10_000));
    assert_eq!((few.0, few.1), (many.0, many.1));
    assert!(many.2 < few.2 + 200, "{} and {} bytes", few.2, many.2);
}

/// The tool a job takes out of the count is kept up at the end of that same job, in
/// play and in what is worked out ahead of it.
#[test]
fn a_tool_just_taken_into_use_is_kept_up_at_once() {
    let mut sim = world(5, 50, false);
    let named = |name: &str| sim.content.items.names.get(name).unwrap();
    let (saw, blade) = (named("saw"), named("saw_blade"));
    let action = sim.content.actions.names.get("saw_plank_birch").unwrap();
    sim.world
        .bank
        .instances
        .retain(|_, i| i.item != saw && i.item != blade);
    sim.world
        .bank
        .instances
        .add(&Instance::new(saw, Ql::MAX), 9);
    let mut single = sim.clone();
    single.world.bank.instances.clear();
    for _ in 0..9 {
        let id = single.world.new_instance();
        let thing = Instance::new(saw, Ql::MAX);
        single.world.bank.instances.insert(id, thing);
    }
    let ahead = |sim: &Sim| ends(sim, (action, None, Until::Forever), &[]);
    let told = ahead(&sim);
    assert!(told.is_some());
    assert_eq!(told, ahead(&single));
    // One long job, which wears the saw by more than a point.
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap();
    if let Activity::Working(work) = &mut sim.world.activity {
        work.timer = shuyi_core::timer::Countdown::new(9_000);
    }
    let events = sim.apply(&Command::Advance { steps: 9_000 }).unwrap();
    let kept =
        |e: &Event| matches!(e, Event::Restored { item, ql, .. } if (*item, *ql) == (saw, Ql::MAX));
    assert_eq!(events.iter().filter(|e| kept(e)).count(), 1, "{events:?}");
}
