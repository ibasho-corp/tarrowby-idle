//! The hold (ticket 0755): what a full bank has no room for waits there, and
//! rare things take no slot of the bank.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use rules::bank_cmd::BankCmd;
use rules::command::Holding;
use rules::content::Content;
use rules::content::fixtures::with_finds;
use rules::event::StopReason;
use rules::state::{Rarity, StackKey, Until};
use rules::{ActionId, Command, Event, ItemId, Ql, Refusal, Sim, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const QL: Ql = Ql(200_000);

/// The world with finds, whose hold has room for `kinds`.
fn content(kinds: u16) -> Arc<Content> {
    let mut content = (*with_finds()).clone();
    content.tuning.start.hold_kinds = kinds;
    Arc::new(content)
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let found = sim.content.actions.find(name);
    found.unwrap_or_else(|| panic!("no action {name}")).0
}

fn item(sim: &Sim, name: &str) -> ItemId {
    let found = sim.content.items.find(name);
    found.unwrap_or_else(|| panic!("no item {name}")).0
}

fn key(sim: &Sim, name: &str) -> StackKey {
    StackKey::common(item(sim, name))
}

fn start(sim: &Sim, name: &str, until: Until) -> Command {
    Command::Start {
        action: action(sim, name),
        target: None,
        until,
    }
}

/// A character whose bank has no slot free, with a hold for `kinds`.
fn full(kinds: u16) -> Sim {
    let mut sim = Sim::new(content(kinds), 5);
    sim.world.bank.slots = sim.world.bank.used(&sim.content);
    sim
}

/// Does `command`, or fails the test.
fn run(sim: &mut Sim, command: &Command) -> Vec<Event> {
    sim.apply(command)
        .unwrap_or_else(|e| panic!("{command:?}: {e:?}"))
}

/// Works at `name` until `count` attempts are done.
fn work(sim: &mut Sim, name: &str, count: u32) -> Vec<Event> {
    let begin = start(sim, name, Until::Count(count));
    let mut events = run(sim, &begin);
    while !sim.world.activity.is_idle() {
        events.extend(run(sim, &Command::Advance { steps: 60 }));
    }
    events
}

/// What the hold has of each item, the oldest kind first.
fn hold(sim: &Sim) -> Vec<(ItemId, u64)> {
    let kinds = sim.world.bank.hold.iter();
    kinds.map(|(key, units)| (key.item, units.count)).collect()
}

/// The units of each item that `count` says an event is about.
fn tally(events: &[Event], count: fn(&Event) -> Option<(ItemId, u64)>) -> BTreeMap<ItemId, u64> {
    let mut all = BTreeMap::new();
    for (item, n) in events.iter().filter_map(count) {
        *all.entry(item).or_insert(0) += n;
    }
    all
}

fn got(event: &Event) -> Option<(ItemId, u64)> {
    match event {
        Event::Got { key, count, .. } => Some((key.item, *count)),
        _ => None,
    }
}

fn put_aside(event: &Event) -> Option<(ItemId, u64)> {
    match event {
        Event::Held { item, count } => Some((*item, *count)),
        _ => None,
    }
}

fn thrown(event: &Event) -> Option<(ItemId, u64)> {
    match event {
        Event::ThrownAway { item, count } => Some((*item, *count)),
        _ => None,
    }
}

#[test]
fn a_rare_thing_takes_no_slot() {
    let mut sim = full(10);
    let (berry, used) = (item(&sim, "berry"), sim.world.bank.used(&sim.content));
    for rarity in [Rarity::Rare, Rarity::Supreme, Rarity::Fantastic] {
        let key = StackKey {
            rarity,
            ..StackKey::common(berry)
        };
        assert!(sim.world.bank.has_room_for(&sim.content, key));
        sim.world.bank.put(berry, rarity, 3, QL);
        assert_eq!(sim.world.bank.used(&sim.content), used);
        // Nor does an empty one kept for its lock, or one all in bundles.
        let what = Holding::Stack(key);
        let lock = Command::Bank(BankCmd::Lock { what, on: true });
        sim.apply(&lock).unwrap();
        sim.world.bank.take(key, 3);
        assert_eq!(sim.world.bank.used(&sim.content), used);
    }
    assert!(
        !sim.world
            .bank
            .has_room_for(&sim.content, StackKey::common(berry))
    );
}

#[test]
fn gathering_with_a_full_bank_goes_on_into_the_hold() {
    let mut roomy = Sim::new(content(10), 5);
    let all = tally(&work(&mut roomy, "walk", 200), got);
    let mut sim = full(10);
    let records = sim.world.records.clone();
    let events = work(&mut sim, "walk", 200);
    let (berry, nut) = (item(&sim, "berry"), item(&sim, "nut"));
    assert_eq!(tally(&events, put_aside), all);
    assert!(tally(&events, got).is_empty() && tally(&events, thrown).is_empty());
    assert_eq!(hold(&sim).into_iter().collect::<BTreeMap<_, _>>(), all);
    // It is no stock: not owned, not counted, and no work takes it.
    for id in [berry, nut] {
        assert!(!sim.world.bank.owns(id) && sim.world.bank.plain(id) == 0);
        let what = Holding::Stack(StackKey::common(id));
        for cmd in [
            BankCmd::Sell { what, count: 1 },
            BankCmd::Bundle { what, count: 1 },
        ] {
            assert!(sim.check(&Command::Bank(cmd)).is_err());
        }
    }
    assert_eq!(sim.world.records.things, records.things);
    let cast = sim.plan(action(&sim, "cast"), None).unwrap();
    assert!(!cast.missing.is_empty(), "the bait is in the hold");
    // What has a stack in the bank goes there.
    let content = Arc::clone(&sim.content);
    sim.world.grant(&content, berry, 1, QL);
    let before = hold(&sim);
    let events = work(&mut sim, "walk", 50);
    let came = tally(&events, got);
    assert!(came[&berry] > 0 && !came.contains_key(&nut));
    let more = tally(&events, put_aside)[&nut];
    let after = before
        .iter()
        .map(|&(id, n)| (id, if id == nut { n + more } else { n }));
    assert_eq!(hold(&sim), after.collect::<Vec<_>>());
}

#[test]
fn work_that_uses_things_up_still_stops_at_a_full_bank() {
    let mut sim = full(10);
    let content = Arc::clone(&sim.content);
    let log = item(&sim, "log_birch");
    sim.world.grant(&content, log, 9, QL);
    sim.world.bank.slots = sim.world.bank.used(&content);
    let saw = start(&sim, "saw_plank_birch", Until::Forever);
    assert_eq!(sim.check(&saw), Err(Refusal::BankFull));
    assert_eq!(hold(&sim), []);
}

#[test]
fn the_kind_worth_least_is_thrown_away_when_there_is_one_too_many() {
    // A gem is worth more than the few nuts; a pile of nuts is worth more than it.
    let mut sim = full(1);
    let (nut, gem) = (item(&sim, "nut"), item(&sim, "gem"));
    let events = work(&mut sim, "dig", 1);
    assert_eq!(hold(&sim), [(gem, 1)]);
    assert_eq!(tally(&events, thrown), BTreeMap::from([(nut, 1)]));
    // The new one is counted among them: the nut is gone at once, and never was held.
    let events = work(&mut sim, "dig", 5);
    assert_eq!(hold(&sim), [(gem, 6)]);
    assert_eq!(tally(&events, thrown), BTreeMap::from([(nut, 5)]));
    assert_eq!(tally(&events, put_aside), BTreeMap::from([(gem, 5)]));
}

#[test]
fn of_two_worth_the_same_the_older_is_thrown_away() {
    // Berries and nuts are worth the same, and an attempt's two finds are as good.
    let mut sim = full(1);
    let mut ties = 0;
    for _ in 0..200 {
        sim.world.bank.hold.clear();
        let events = work(&mut sim, "walk", 1);
        let found = events.iter().filter_map(put_aside).collect::<Vec<_>>();
        if let [first, second] = found[..]
            && first.0 != second.0
        {
            assert_eq!(hold(&sim), [second], "the older went");
            assert_eq!(tally(&events, thrown), BTreeMap::from([first]));
            ties += 1;
        }
    }
    assert!(ties > 10, "{ties}");
}

#[test]
fn a_kind_is_taken_only_with_room_for_it() {
    let mut sim = full(10);
    work(&mut sim, "walk", 100);
    let all: BTreeMap<_, _> = hold(&sim).into_iter().collect();
    let (berry, nut) = (key(&sim, "berry"), key(&sim, "nut"));
    let bank = |cmd| Command::Bank(cmd);
    for cmd in [BankCmd::Take(berry), BankCmd::TakeAll] {
        assert_eq!(sim.apply(&bank(cmd)), Err(Refusal::BankFull));
    }
    let gem = key(&sim, "gem");
    for cmd in [BankCmd::Take(gem), BankCmd::Throw(vec![(gem, 1)])] {
        assert_eq!(sim.apply(&bank(cmd)), Err(Refusal::Unknown));
    }
    // A free slot does for one kind: the oldest first.
    sim.world.bank.slots += 1;
    let first = sim.world.bank.hold[0].clone();
    let events = sim.apply(&bank(BankCmd::TakeAll)).unwrap();
    let count = first.1.count;
    assert_eq!(tally(&events, got), BTreeMap::from([(first.0.item, count)]));
    let stack = sim.world.bank.stack(first.0).unwrap();
    assert_eq!((stack.count, stack.ql_sum), (count, first.1.ql_sum));
    assert_eq!(sim.world.records.things[&first.0.item].count, count);
    // So does a stack of it, with no slot free.
    let other = if first.0 == berry { nut } else { berry };
    assert_eq!(
        sim.apply(&bank(BankCmd::Take(other))),
        Err(Refusal::BankFull)
    );
    let content = Arc::clone(&sim.content);
    sim.world.grant(&content, other.item, 1, QL);
    sim.apply(&bank(BankCmd::Take(other))).unwrap();
    assert_eq!(sim.world.bank.count(other), 1 + all[&other.item]);
    for cmd in [BankCmd::TakeAll, BankCmd::Throw(vec![(berry, 1), (nut, 1)])] {
        assert_eq!(sim.apply(&bank(cmd)), Err(Refusal::Unknown), "it is empty");
    }
}

#[test]
fn what_is_thrown_away_is_gone() {
    let mut sim = full(10);
    work(&mut sim, "walk", 100);
    let (berry, bank) = (key(&sim, "berry"), sim.world.bank.stacks.clone());
    let throw = |kinds: &[(StackKey, u64)]| Command::Bank(BankCmd::Throw(kinds.to_vec()));
    sim.apply(&throw(&[(berry, u64::MAX)])).unwrap();
    assert_eq!(hold(&sim).len(), 1);
    // What is not there any more is passed over.
    sim.apply(&throw(&[(berry, 5), (key(&sim, "nut"), u64::MAX)]))
        .unwrap();
    assert_eq!(hold(&sim), []);
    assert_eq!(sim.world.bank.stacks, bank);
}

/// Only as many go as the command says, the worst of the kind: what came since stays.
#[test]
fn what_came_since_is_not_thrown_away() {
    let mut sim = full(10);
    work(&mut sim, "walk", 100);
    let all = hold(&sim);
    let shown = sim.world.bank.hold.iter();
    let shown: Vec<_> = shown.map(|(key, units)| (*key, units.count)).collect();
    let best = Ql(100 * Ql::SCALE);
    sim.world.bank.hold[0].1.put(3, best);
    let new = (key(&sim, "gem"), sim.world.bank.hold[1].1.clone());
    sim.world.bank.hold.push(new.clone());
    let throw = |kinds: Vec<_>| Command::Bank(BankCmd::Throw(kinds));
    // Nothing named, none of a kind, and one that isn't there: refused, all stays.
    let before = sim.world.clone();
    let gone = key(&sim, "log_oak");
    for odd in [vec![], vec![(shown[0].0, 0)], vec![(gone, 7)]] {
        assert_eq!(sim.check(&throw(odd.clone())), Err(Refusal::Unknown));
        assert_eq!(sim.apply(&throw(odd)), Err(Refusal::Unknown));
        assert_eq!(sim.world, before);
    }
    assert_eq!(all.len(), 2);
    sim.apply(&throw(shown.clone())).unwrap();
    let left = &sim.world.bank.hold;
    assert_eq!(left.len(), 2);
    let (key, units) = &left[0];
    assert_eq!((*key, units.count, units.ql()), (shown[0].0, 3, best));
    assert_eq!(left[1], new);
}

#[test]
fn a_split_kind_is_two_until_the_split_is_gone() {
    let mut sim = full(10);
    let nut = item(&sim, "nut");
    let split = |below| Command::Bank(BankCmd::Split { item: nut, below });
    sim.world.bank.hold.clear();
    work(&mut sim, "dig", 60);
    let line = sim.world.bank.hold[0].1.ql();
    sim.world.bank.hold.clear();
    sim.apply(&split(Some(line))).unwrap();
    work(&mut sim, "dig", 60);
    let nuts = |sim: &Sim| -> Vec<u64> {
        let kinds = hold(sim).into_iter().filter(|(id, _)| *id == nut);
        kinds.map(|(_, n)| n).collect()
    };
    let two = nuts(&sim);
    assert_eq!((two.len(), two.iter().sum::<u64>()), (2, 60));
    sim.apply(&split(None)).unwrap();
    assert_eq!(nuts(&sim), [60]);
}

#[test]
fn a_night_away_is_the_same_as_the_time_played() {
    for kinds in [1, 10] {
        let mut sim = full(kinds);
        let mut gone = sim.clone();
        for sim in [&mut sim, &mut gone] {
            sim.apply(&start(sim, "walk", Until::Forever)).unwrap();
        }
        let mut events = Vec::new();
        for _ in 0..8 * 60 {
            events.extend(sim.apply(&Command::Advance { steps: 3_600 }).unwrap());
        }
        gone.apply(&Command::Away { seconds: 8 * 3_600 }).unwrap();
        let steps = 8 * 3_600 * 60;
        let over = gone.apply(&Command::CatchUp { steps }).unwrap();
        let Some(Event::AwayOver(report)) = over.last() else {
            panic!("no report");
        };
        let stopped = |e: &Event| matches!(e, Event::Stopped { .. });
        assert!(!events.iter().any(stopped), "it never stops");
        assert_eq!(report.held, tally(&events, put_aside));
        assert_eq!(report.thrown_away, tally(&events, thrown));
        assert_eq!(report.thrown_away.is_empty(), kinds > 1);
        assert_eq!(gone.world.bank, sim.world.bank);
        assert_eq!(gone.hash(), sim.hash());
    }
}

/// `sim` saved, and the text.
fn saved(sim: &Sim) -> String {
    let made = Made::new("test", ContentHash(1));
    save::to_text(sim, &made, &save::SaveMeta::default())
}

#[test]
fn a_save_keeps_the_hold_and_one_from_before_it_has_none() {
    let mut sim = full(10);
    let before = saved(&sim);
    assert!(!before.contains("hold:"), "nothing to write");
    let (old, _, notes) = save::from_text(Arc::clone(&sim.content), &before).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert!(old.world.bank.hold.is_empty() && old.hash() == sim.hash());
    work(&mut sim, "walk", 100);
    let (back, _, notes) = save::from_text(Arc::clone(&sim.content), &saved(&sim)).unwrap();
    assert_eq!(notes, save::LoadNotes::default());
    assert_eq!(back.world, sim.world);
}

#[test]
fn a_craft_that_ends_goes_back_to_gathering_with_a_full_bank() {
    let mut sim = full(10);
    let content = Arc::clone(&sim.content);
    let log = item(&sim, "log_birch");
    sim.world.grant(&content, log, 9, QL);
    sim.world.bank.slots = sim.world.bank.used(&content);
    let walk = start(&sim, "walk", Until::Forever);
    sim.apply(&walk).unwrap();
    sim.world.bank.slots += 1;
    let saw = start(&sim, "saw_plank_birch", Until::Forever);
    sim.apply(&saw).unwrap();
    sim.world.bank.slots -= 1;
    let events = sim.apply(&Command::Advance { steps: 7_200 }).unwrap();
    let to = action(&sim, "walk");
    assert!(events.contains(&Event::WentBack { to }), "{events:?}");
    assert_eq!(sim.world.activity.action(), Some(to));
    let why = StopReason::BankFull;
    let stops = events
        .iter()
        .filter(|e| **e == Event::Stopped { why: why.clone() });
    assert_eq!(stops.count(), 1);
}

/// What `kinds` have of each item, none left out.
fn units<'a>(
    kinds: impl IntoIterator<Item = (&'a StackKey, &'a rules::state::Stack)>,
) -> BTreeMap<ItemId, u64> {
    let kinds = kinds.into_iter().filter(|(_, units)| units.count > 0);
    kinds.map(|(key, units)| (key.item, units.count)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// Whatever the player does, each unit that came is in the bank, in the hold or
    /// thrown away, once, and the events say which.
    #[test]
    fn no_unit_is_lost_or_doubled(
        kinds in 1_u16..4,
        steps in prop::collection::vec((0_u8..8, 0_usize..5, 0_u64..9), 1..40),
    ) {
        let mut sim = full(kinds);
        let mut bank = units(&sim.world.bank.stacks);
        let mut hold: BTreeMap<ItemId, u64> = BTreeMap::new();
        for (what, which, count) in steps {
            let key = key(&sim, ["berry", "nut", "gem", "log_birch", "log_oak"][which]);
            let command = match what {
                0 => start(&sim, "walk", Until::Forever),
                1 => start(&sim, "dig", Until::Forever),
                2 => Command::Advance { steps: 900 },
                3 => Command::Bank(BankCmd::Take(key)),
                4 => Command::Bank(BankCmd::TakeAll),
                5 => Command::Bank(BankCmd::Throw(vec![(key, count)])),
                6 => {
                    let kinds = sim.world.bank.hold.iter();
                    let kinds = kinds.map(|(key, units)| (*key, units.count));
                    Command::Bank(BankCmd::Throw(kinds.collect()))
                }
                _ => {
                    sim.world.bank.slots += 1;
                    continue;
                }
            };
            let before = sim.world.clone();
            let checked = sim.check(&command);
            let done = sim.apply(&command);
            prop_assert_eq!(checked.is_ok(), done.is_ok());
            let Ok(events) = done else {
                prop_assert_eq!(&sim.world, &before, "a refusal changes nothing");
                continue;
            };
            match what {
                5 => {
                    let had = hold.remove(&key.item).unwrap_or(0);
                    if had > count {
                        hold.insert(key.item, had - count);
                    }
                }
                6 => hold.clear(),
                _ => {}
            }
            for event in &events {
                if let Some((item, n)) = got(event) {
                    *bank.entry(item).or_default() += n;
                    if matches!(what, 3 | 4) {
                        prop_assert_eq!(hold.remove(&item), Some(n), "all of it was taken");
                    }
                } else if let Some((item, n)) = put_aside(event) {
                    *hold.entry(item).or_default() += n;
                } else if let Some((item, n)) = thrown(event) {
                    // A new kind that goes at once was never said to be there.
                    prop_assert!(hold.remove(&item).is_none_or(|had| had == n));
                }
            }
            prop_assert_eq!(&units(&sim.world.bank.stacks), &bank);
            let kept = sim.world.bank.hold.iter().map(|(key, units)| (key, units));
            prop_assert_eq!(&units(kept), &hold);
            prop_assert!(hold.len() <= usize::from(kinds));
        }
    }
}
