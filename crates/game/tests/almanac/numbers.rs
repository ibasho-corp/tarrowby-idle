//! The numbers on the Almanac's pages against what the rules do (ticket 0743): each
//! creature is killed and butchered, each casket opened and each work done many times
//! with fixed seeds, and each thing is sold at qualities between the table's steps.

use std::collections::BTreeMap;

use rules::combat::{self, spawn};
use rules::content::kinds::action::{ActionDef, ActionKind};
use rules::event::{Event, VecSink};
use rules::loot;
use rules::state::Instance;
use rules::trade::Goods;
use rules::work::brought;

use game::pages::bundles::many;

use super::*;

/// What came of an item over many tries.
#[derive(Default)]
struct Tally {
    /// The tries that brought some.
    hits: u32,
    /// The fewest and the most one brought, but for foes that leave twice the loot.
    span: Option<(u64, u64)>,
}

/// What came of each item.
type Tallies = BTreeMap<ItemId, Tally>;

/// Notes what one try brought; `twice` for a foe that leaves twice the loot.
fn note(all: &mut Tallies, brought: impl IntoIterator<Item = (ItemId, u64)>, twice: bool) {
    let mut own: BTreeMap<ItemId, u64> = BTreeMap::new();
    for (item, count) in brought {
        *own.entry(item).or_default() += count;
    }
    for (item, count) in own.into_iter().filter(|(_, count)| *count > 0) {
        let tally = all.entry(item).or_default();
        tally.hits += 1;
        if !twice {
            let (least, most) = tally.span.unwrap_or((count, count));
            tally.span = Some((least.min(count), most.max(count)));
        }
    }
}

/// What a row's amount says: the chance in percent, how far it may be rounded down,
/// and the fewest and the most (`10%, 1-3`, `2-4 ×`; nothing for one, always).
fn read(amount: &str) -> (f64, f64, (u64, u64)) {
    let (chance, count) = match amount.split_once('%') {
        Some((chance, count)) => (chance, count.trim_start_matches(", ")),
        None => ("", amount.trim_end_matches(" ×")),
    };
    let part = |n: &str| n.parse().unwrap_or_else(|e| panic!("{amount}: {e}"));
    let (chance, grain) = match chance {
        "" | "100" => (100.0, 0.0),
        "<0.1" => (0.0, 0.1),
        tenths if tenths.contains('.') => (part(tenths), 0.1),
        whole => (part(whole), 1.0),
    };
    let count = if count.is_empty() { "1" } else { count };
    let (least, most) = count.split_once('-').unwrap_or((count, count));
    let read = |n: &str| n.parse().unwrap_or_else(|e| panic!("{amount}: {e}"));
    (chance, grain, (read(least), read(most)))
}

/// What is wrong with the rows `shown` for what `rolled` says came of `tries`, of
/// which one adds up at most `parts` counts of an item.
fn wrong(shown: &[(ItemId, String)], rolled: &Tallies, tries: u32, parts: u64) -> Vec<String> {
    let mut out = Vec::new();
    let none = Tally::default();
    let unsaid = rolled
        .keys()
        .filter(|item| !shown.iter().any(|(i, _)| i == *item));
    out.extend(unsaid.map(|item| format!("{item:?} comes and is not there")));
    for (item, amount) in shown {
        let tally = rolled.get(item).unwrap_or(&none);
        let (chance, grain, (least, most)) = read(amount);
        let came = f64::from(tally.hits) * 100.0 / f64::from(tries);
        // Five times the usual miss of so many tries.
        let p = came.max(0.05) / 100.0;
        let miss = 500.0 * (p * (1.0 - p) / f64::from(tries)).sqrt();
        if came < chance - miss || came > chance + grain + miss {
            out.push(format!("{item:?}: {amount:?}, came {came:.2}%"));
        }
        let Some((fewest, highest)) = tally.span else {
            continue;
        };
        let mut good = least <= fewest && highest <= most;
        if u64::from(tally.hits) >= 40 * (most - least + 1) {
            good &= least == fewest && highest * parts >= most;
        }
        if !good {
            out.push(format!("{item:?}: {amount:?}, came {fewest}-{highest}"));
        }
    }
    out
}

/// The items and amounts of the section `key` of `page`.
fn listed(page: &Page, key: &str) -> Vec<(ItemId, String)> {
    let recipes = page.recipes.iter().filter_map(|r| r.gives.as_ref());
    let all = page.sections.iter().chain(recipes);
    let rows = all.filter(|s| s.key == key).flat_map(|s| &s.rows);
    let rows = rows.filter_map(|row| match row.leads {
        Entry::Item(item) => Some((item, row.amount.clone())),
        _ => None,
    });
    rows.collect()
}

/// A success of `def`: its outputs, then its finds.
fn done(content: &Content, def: &ActionDef, sim: &mut Sim) -> Vec<(ItemId, u64)> {
    let work = &mut sim.world.rng.work;
    let draws = (work.next_u32(), work.next_u32());
    let outputs = def.outputs.iter();
    let mut out: Vec<_> = outputs.map(|o| (o.item, brought(o, draws))).collect();
    if let Some(table) = def.extra {
        let table = content.loot.get(table);
        let loot = &mut sim.world.rng.loot;
        let rolls: Vec<_> = (0..table.rolls)
            .map(|_| [loot.next_u32(), loot.next_u32()])
            .collect();
        let finds = loot::drops(table, Mult::ONE, Ql::MAX, &rolls);
        out.extend(finds.into_iter().map(|d| (d.item, d.count)));
    }
    out
}

/// How many of `leaves` are there after the last sign but one of a trail of `signs`, and
/// after the last, by playing the trail.
fn last_signs(content: &Arc<Content>, trail: ActionId, signs: u32, leaves: ItemId) -> [u64; 2] {
    let mut sim = learned(content);
    sim.world.bank.stacks.clear();
    sim.world.skills.fill(Pts::points(99));
    sim.world.trails.signs.insert(trail, signs - 2);
    let start = Command::Start {
        action: trail,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap_or_else(|e| panic!("{e:?}"));
    [signs - 1, 0].map(|then| {
        while rules::trail::signs(content, &sim.world, trail).is_some_and(|(had, _)| had != then) {
            // No more than one try ends in the time of one.
            let plan = sim.plan(trail, None);
            let steps = plan.unwrap_or_else(|e| panic!("{e:?}")).steps;
            let advance = Command::Advance { steps };
            sim.apply(&advance).unwrap_or_else(|e| panic!("{e:?}"));
        }
        sim.world.bank.stacks_of(leaves).map(|(_, s)| s.count).sum()
    })
}

#[test]
fn a_kill_leaves_what_the_creatures_page_says() {
    const KILLS: u32 = 40_000;
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let mut sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let butchers = content.actions.iter().map(|(_, def)| def);
    let butchers = butchers.filter(|def| def.kind == ActionKind::Butcher);
    let cut_of = butchers.filter_map(|def| match def.inputs[..] {
        [Input::Item { item, .. }] => Some((item, def)),
        _ => None,
    });
    let cut_of: BTreeMap<ItemId, &ActionDef> = cut_of.collect();
    let (mut bad, mut seen) = (Vec::new(), 0);
    for (foe, def) in content.creatures.iter() {
        let Some(page) = pages.get(&Entry::Creature(foe)) else {
            continue;
        };
        let (mut drops, mut parts) = (Tallies::new(), Tallies::new());
        for _ in 0..KILLS {
            let prefix = spawn::prefix(content, foe, sim.world.rng.world.next_u32());
            let twice = prefix.is_some_and(|p| content.prefixes.get(p).rolls > 1);
            let left = combat::left(content, &mut sim.world, (foe, prefix), (Ql::MAX, Ql::MAX));
            let mut cut = Vec::new();
            for drop in &left {
                for _ in 0..drop.count {
                    let butcher = cut_of.get(&drop.item);
                    cut.extend(
                        butcher
                            .into_iter()
                            .flat_map(|def| done(content, def, &mut sim)),
                    );
                }
            }
            note(&mut drops, left.iter().map(|d| (d.item, d.count)), twice);
            note(&mut parts, cut, twice);
        }
        let rolls = u64::from(content.loot.get(def.loot).rolls);
        let own = [("almanac.drops", drops), ("almanac.butchering", parts)];
        for (key, rolled) in own {
            let shown = listed(page, key);
            seen += shown.len();
            let wrong = wrong(&shown, &rolled, KILLS, rolls);
            bad.extend(wrong.iter().map(|w| format!("{} {key} {w}", def.id)));
        }
    }
    assert!(seen > 0);
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
}

#[test]
fn a_casket_holds_what_its_page_says() {
    const OPENED: u32 = 10_000;
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let mut sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    sim.world.bank.slots = u16::MAX;
    let (mut bad, mut seen) = (Vec::new(), 0);
    for (casket, def) in content.caskets.iter() {
        let mut rolled = Tallies::new();
        for _ in 0..OPENED {
            sim.world.veins.caskets.held.insert(casket, 1);
            sim.world.bank.instances.clear();
            let mut sink = VecSink::new(VecSink::LIVE_CAP);
            let open = Command::Bank(BankCmd::Open(casket));
            let opened = sim.apply_to(&open, &mut sink);
            assert!(opened.is_ok(), "{}: {opened:?}", def.id);
            let came = sink.events.iter().filter_map(|event| match event {
                Event::Got { key, count, .. } => Some((key.item, *count)),
                Event::Made { item, .. } => Some((*item, 1)),
                _ => None,
            });
            note(&mut rolled, came, false);
        }
        let shown = listed(&pages[&Entry::Casket(casket)], "almanac.gives");
        seen += shown.len();
        let tables = std::iter::once(def.loot).chain(def.only.map(|(_, loot)| loot));
        // The rolls of each table, and what always comes.
        let rolls = tables
            .map(|t| u64::from(content.loot.get(t).rolls) + 1)
            .sum();
        let wrong = wrong(&shown, &rolled, OPENED, rolls);
        bad.extend(wrong.iter().map(|w| format!("{} {w}", def.id)));
    }
    assert!(seen > 0);
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
}

#[test]
fn work_brings_what_its_page_says() {
    const DONE: u32 = 10_000;
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let mut sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let (mut bad, mut seen) = (Vec::new(), 0);
    for (action, def) in content.actions.iter() {
        let Some(page) = pages.get(&Entry::Recipe(action)) else {
            continue;
        };
        // What the skill has a say in, as a tree's logs, has no amount.
        let skill = def.tree.is_some() || def.herd.is_some();
        let sure = def
            .outputs
            .iter()
            .all(|o| o.count == (1, 1) && o.chance == rules::Chance::ONE);
        if skill || (sure && def.extra.is_none()) {
            continue;
        }
        let mut rolled = Tallies::new();
        for _ in 1..=DONE {
            let came = done(content, def, &mut sim);
            note(&mut rolled, came, false);
        }
        let mut shown = listed(page, "almanac.gives");
        seen += shown.len();
        // Its page tells how many signs that takes, not a chance.
        if let Some((signs, leaves, count)) = def.trail {
            let end = shown.iter().position(|(item, _)| *item == leaves);
            let end = end.map(|at| shown.remove(at).1);
            let amount = match count {
                1 => format!("{signs} signs"),
                n => format!("{n} per {signs} signs"),
            };
            assert_eq!(end, Some(amount), "{}", def.id);
            let came = last_signs(content, action, signs, leaves);
            assert_eq!(came, [0, u64::from(count)], "{}", def.id);
        }
        let rolls = def.extra.map_or(1, |t| content.loot.get(t).rolls);
        let wrong = wrong(&shown, &rolled, DONE, rolls.into());
        bad.extend(wrong.iter().map(|w| format!("{} {w}", def.id)));
    }
    assert!(seen > 0);
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
}

/// An item's page says of each creature and casket what the page of that says.
#[test]
fn both_sides_say_the_same_amounts() {
    let ctx = game();
    let content = &ctx.game.own;
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let pages = pages(&ctx, &almanac, &sim);
    let mut seen = 0;
    for (entry, page) in &pages {
        let keys: &[&str] = match entry {
            Entry::Creature(_) => &["almanac.drops", "almanac.butchering"],
            Entry::Casket(_) => &["almanac.gives"],
            _ => continue,
        };
        for key in keys {
            let title = if *key == "almanac.butchering" {
                Text::over(&ctx, &content.text).get(key)
            } else {
                String::new()
            };
            for (item, amount) in listed(page, key) {
                let own = &pages[&Entry::Item(item)];
                let own = own.sections.iter().filter(|s| s.key == "almanac.sources");
                let mut own = own.flat_map(|s| &s.rows);
                let there = own.find(|r| r.leads == *entry && r.note == title);
                let there = there.map(|row| row.amount.clone());
                assert_eq!(there, Some(amount), "{item:?} at {}", page.name);
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}

/// The player's own quality has its own row, between the steps too, and pays what the
/// bank pays; "Bundle Size" is that of their quality.
#[test]
fn the_players_own_quality_is_priced_as_the_bank_does() {
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let (mut sold, mut bundled) = (0, 0);
    let items = content.items.iter();
    for (item, def) in items.filter(|(item, _)| bank_cmd::sold(content, *item)) {
        for raw in [50_000, 123_400, 370_000, 555_500, 600_000, 930_100] {
            let ql = Ql(raw);
            // One more than go: of what is in use the best stays.
            let (mut sim, what) = if def.stack {
                let (sim, key) = holding(content, item, (5_000, ql));
                (sim, Holding::Stack(key))
            } else {
                let (mut sim, _) = holding(content, item, (0, ql));
                sim.world.bank.stacks.clear();
                let ids: Vec<_> = (0..400).map(|_| sim.world.new_instance()).collect();
                for id in &ids {
                    let thing = Instance::new(item, ql);
                    sim.world.bank.instances.insert(*id, thing);
                }
                (sim, Holding::Instance(ids[0]))
            };
            let at = format!("{} at {}", def.id, fmt.ql(raw));
            let page = prices::sells(&sim, item, &text, &fmt);
            assert!(page.rows.len() <= 10, "{at}: no room");
            let yours: Vec<_> = page.rows.iter().filter(|r| r.yours).collect();
            let offer = bundle::offer(&sim, what);
            let size = page.bundle.as_ref().map(|(_, size)| size.clone());
            assert_eq!(size, offer.as_ref().map(|o| many(&fmt, o.size)), "{at}");
            for row in &yours {
                assert_eq!(row.quality, fmt.ql(raw), "{at}");
                if row.bundle {
                    let offer = offer.as_ref().unwrap_or_else(|| panic!("{at}"));
                    assert_eq!(offer.size, row.count, "{at}");
                    assert_eq!(offer.pays(&sim, 1).0, row.pays.copper, "{at}");
                    bundled += 1;
                } else {
                    let mut sim = sim.clone();
                    let before = sim.world.coins.0;
                    let count = row.count;
                    let done = sim.apply(&Command::Bank(BankCmd::Sell { what, count }));
                    assert!(done.is_ok(), "{at}: {done:?}");
                    assert_eq!(sim.world.coins.0 - before, row.pays.copper, "{at}");
                    sold += 1;
                }
            }
            let one = [rules::state::Lot::of(1, ql)];
            let kind = (item, sure::lies_as(content, item, Rarity::Common));
            let worth = Goods::new(content, kind, Mult::ONE, one).pays().0 > 0;
            assert!(!yours.is_empty() || (!worth && offer.is_none()), "{at}");
            sim.world.bank.stacks.clear();
        }
    }
    assert!(sold > 0 && bundled > 0, "{sold} {bundled}");
}
