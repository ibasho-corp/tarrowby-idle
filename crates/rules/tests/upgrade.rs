//! Wear, and what keeps gear up as the character works
//! (`docs/architecture.md` §9.5 and §9.6, ticket 0231) on
//! `fixtures::with_upgrade()`, whose saw is brought back to its best with
//! planks: by hand, and the properties that hold whatever is done.

use proptest::prelude::*;
use rules::combat::FightCmd;
use rules::content::Content;
use rules::content::ContentFile;
use rules::content::fixtures::{TINY, UPGRADE, with_upgrade};
use rules::save::{SaveMeta, from_text, to_text};
use rules::settings::SettingCmd;
use rules::state::{Activity, Instance, Rarity, StackKey, Until};
use rules::{ActionId, AreaId, Command, Event, InstanceId, ItemId, Pts, Ql, Sim, Sink, StopReason};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

/// The value, or a failed test.
fn there<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("none"))
}

/// The value, or a failed test.
fn done<T, E: std::fmt::Debug>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("{e:?}"))
}

fn action(sim: &Sim, name: &str) -> ActionId {
    there(sim.content.actions.names.get(name))
}

fn item(sim: &Sim, name: &str) -> ItemId {
    there(sim.content.items.names.get(name))
}

/// The start part's things: a hatchet, then a saw.
const HATCHET: InstanceId = InstanceId(0);
const SAW: InstanceId = InstanceId(1);

/// A carpenter of `skill` with a QL 20 saw, and `logs` logs and `planks`
/// planks of QL 20.
fn carpenter(seed: u64, skill: u32, logs: u64, planks: u64) -> Sim {
    let mut sim = Sim::new(with_upgrade(), seed);
    let (carpentry, _) = there(sim.content.skills.find("carpentry"));
    sim.world.skills[usize::from(carpentry.0)] = Pts::points(skill);
    for (name, n) in [("log_birch", logs), ("plank_birch", planks)] {
        let id = item(&sim, name);
        if n > 0 {
            sim.world.bank.put(id, Rarity::Common, n, ql(20));
        }
    }
    sim
}

fn held(sim: &Sim, id: InstanceId) -> &Instance {
    there(sim.world.bank.instances.get(&id))
}

/// Wears `id` down to `to`: its best stays.
fn worn(sim: &mut Sim, id: InstanceId, to: Ql) {
    there(sim.world.bank.instances.get_mut(&id)).ql = to;
}

fn count(sim: &Sim, name: &str) -> u64 {
    sim.world.bank.count(StackKey::common(item(sim, name)))
}

/// Works at `name` until told otherwise.
fn work(sim: &mut Sim, name: &str) {
    let start = Command::Start {
        action: action(sim, name),
        target: None,
        until: Until::Forever,
    };
    done(sim.apply(&start));
}

/// Keeps every event.
#[derive(Default)]
struct All(Vec<Event>);

impl Sink for All {
    fn push(&mut self, e: Event) {
        self.0.push(e);
    }
}

fn advance(sim: &mut Sim, steps: u32) -> Vec<Event> {
    let mut all = All::default();
    done(sim.apply_to(&Command::Advance { steps }, &mut all));
    all.0
}

/// One attempt of the work under way.
fn attempt(sim: &mut Sim) -> Vec<Event> {
    let Activity::Working(work) = &sim.world.activity else {
        panic!("not working");
    };
    let steps = work.timer.remaining();
    advance(sim, steps)
}

fn stopped(events: &[Event]) -> Option<StopReason> {
    events.iter().find_map(|e| match e {
        Event::Stopped { why } => Some(why.clone()),
        _ => None,
    })
}

fn saved(sim: &Sim) -> String {
    to_text(sim, &Made::new("t", ContentHash(0)), &SaveMeta::default())
}

/// The world of save `text` on `sim`'s content.
fn loaded(text: &str, sim: &Sim) -> Sim {
    done(from_text(sim.content.clone(), text)).0
}

const AN_HOUR: u32 = 60 * 60 * 60;

/// An hour of sawing with a saw worn to `from`.
fn sawing(from: Ql, planks: u64, on: bool) -> (Vec<Event>, Sim) {
    let mut sim = carpenter(1, 40, 9_000, planks);
    worn(&mut sim, SAW, from);
    done(sim.apply(&Command::Setting(SettingCmd::Upkeep(on))));
    work(&mut sim, "saw_plank_birch");
    let events = advance(&mut sim, AN_HOUR);
    (events, sim)
}

#[test]
fn what_is_used_is_kept_up_as_the_work_goes_on() {
    let restored = |events: &[Event]| {
        let of = |e: &&Event| matches!(e, Event::Restored { .. });
        events.iter().filter(of).count()
    };
    let (events, sim) = sawing(ql(20), 9, true);
    assert!(restored(&events) > 3);
    assert_eq!(stopped(&events), None);
    let saw = held(&sim, SAW);
    // Once a whole point is gone, and never above its best.
    assert!(saw.lost() < Ql(12_000), "{saw:?}");
    assert_eq!(saw.best, ql(20));
    let past = |e: &Event| matches!(e, Event::Restored { ql: now, .. } if *now > ql(20));
    assert!(!events.iter().any(past));
    // Told not to: none, and an hour at a hundredth a minute shows.
    let (events, sim) = sawing(ql(20), 9, false);
    assert_eq!((restored(&events), stopped(&events)), (0, None));
    assert!(held(&sim, SAW).ql < ql(12));
    assert!(sim.world.settings.no_upkeep);
}

#[test]
fn keeping_up_takes_its_time_at_the_front_of_the_next_attempt() {
    let mut sim = carpenter(1, 40, 90, 2);
    work(&mut sim, "saw_plank_birch");
    worn(&mut sim, SAW, ql(18));
    let events = attempt(&mut sim);
    let restored = |e: &Event| matches!(e, Event::Restored { instance: SAW, from, ql: now, .. } if *from <= ql(18) && *now == ql(20));
    assert!(events.iter().any(restored), "{events:?}");
    let Activity::Working(work) = &sim.world.activity else {
        panic!("{events:?}");
    };
    let plan = done(sim.plan(work.action, work.target));
    assert_eq!(work.upkeep, 360);
    assert_eq!(work.timer.length(), plan.steps + 360);
}

/// The content whose hatchet is brought back with planks too, and whose
/// carpenter can block with a shield.
fn armed() -> std::sync::Arc<Content> {
    let text = TINY
        .replace(
            r#"drop_ql: "20","#,
            r#"drop_ql: "20", block: [("0", "50%")], block_gain: "1","#,
        )
        .replace(
            r#"tool: (kind: "felling"),"#,
            r#"tool: (kind: "felling"), improve: ("wood", "carpentry"),"#,
        );
    let shield = r#"(items: [(id: "shield", tags: ["shield"], weight: "1kg", value: "1c",
        icon: "x", improve: ("wood", "carpentry"), equip: (slot: "off_hand", shield: "hatchet"))],
        shops: [(id: "smith", offers: [(give: Item(item: "shield", ql: "20"), price: "1c")])],
        text: {"item.shield": "Shield", "item.shield.about": "Blocks.", "shop.smith": "Smith"})"#;
    let files = [("tiny", text.as_str()), ("up", UPGRADE), ("shield", shield)];
    let files = files.map(|(path, text)| ContentFile { path, text });
    std::sync::Arc::new(done(Content::build(&files)))
}

#[test]
fn a_unit_brings_back_five_and_the_last_what_is_missing() {
    let mut sim = carpenter(1, 1, 90, 0);
    let (birch, oak) = (item(&sim, "plank_birch"), item(&sim, "plank_oak"));
    sim.world.bank.put(birch, Rarity::Common, 9, ql(5));
    sim.world.bank.put(oak, Rarity::Common, 9, ql(80));
    worn(&mut sim, SAW, ql(8));
    work(&mut sim, "saw_plank_birch");
    // Five, five and two, less a hair of wear: the plainest planks go.
    let mut got = Vec::new();
    while got.len() < 3 {
        for event in attempt(&mut sim) {
            if let Event::Restored { from, ql: now, .. } = event {
                got.push(now.0 - from.0);
            }
        }
    }
    assert_eq!(got[..2], [50_000, 50_000]);
    assert!(got[2] < 25_000, "{got:?}");
    assert_eq!(held(&sim, SAW).best, ql(20));
    assert_eq!(count(&sim, "plank_oak"), 9);
}

#[test]
fn with_nothing_to_keep_it_up_with_it_says_so_once_and_the_work_goes_on() {
    // Felling makes no planks.
    let mut sim = Sim::new(armed(), 1);
    work(&mut sim, "fell_birch");
    let events = advance(&mut sim, AN_HOUR / 3);
    let cant = Event::CantRestore {
        item: item(&sim, "hatchet"),
        tag: there(sim.content.tags.get("plank")),
    };
    assert_eq!(events.iter().filter(|e| **e == cant).count(), 1);
    assert_eq!(stopped(&events), None);
    assert!(held(&sim, HATCHET).lost() > ql(1));
}

#[test]
fn a_worn_thing_sells_as_it_is_and_is_no_worse_than_a_poor_spare() {
    let mut sim = carpenter(1, 1, 0, 0);
    let value = |sim: &Sim| {
        let saw = held(sim, SAW);
        rules::bank_cmd::sale_value(&sim.content, saw.item, saw.ql, 1)
    };
    let before = value(&sim);
    let content = sim.content.clone();
    let spare = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item(&sim, "saw"), 1, ql(15));
    worn(&mut sim, SAW, ql(12));
    assert!(value(&sim) < before);
    let what = Some(item(&sim, "saw"));
    let below = ql(20);
    let bulk = Command::Bank(rules::bank_cmd::BankCmd::SellBelow { item: what, below });
    done(sim.apply(&bulk));
    assert!(sim.world.bank.instances.contains_key(&SAW));
    assert!(!sim.world.bank.instances.contains_key(&spare));
}

#[test]
fn a_weapon_and_a_shield_wear_and_are_kept_up_between_foes() {
    let content = armed();
    let mut sim = Sim::new(content.clone(), 7);
    let shield = InstanceId(sim.world.next_instance);
    sim.world.grant(&content, item(&sim, "shield"), 1, ql(20));
    let plank = item(&sim, "plank_birch");
    sim.world.bank.put(plank, Rarity::Common, 500, ql(20));
    sim.apply(&Command::Fight(FightCmd::Engage {
        area: AreaId(0),
        creature: None,
    }))
    .unwrap();
    let mut kept = [false; 2];
    let events = advance(&mut sim, AN_HOUR);
    for event in &events {
        if let Event::Restored { instance, .. } = event {
            kept[usize::from(*instance == shield)] = true;
            assert!([HATCHET, shield].contains(instance));
        }
    }
    assert_eq!(kept, [true; 2]);
    // The time it takes is time with no foe.
    let first = events
        .iter()
        .position(|e| matches!(e, Event::Restored { .. }))
        .unwrap();
    let kill = |e: &Event| matches!(e, Event::Combat(rules::combat::CombatEvent::Killed { .. }));
    assert!(events[..first].iter().any(kill));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn whatever_is_done_the_best_stays_and_away_equals_live(
        seed in any::<u64>(),
        skill in 1u32..100,
        (logs, planks) in (0u64..60, 0u64..6),
        from in 10_000u32..=200_000,
        (off, fells) in any::<(bool, bool)>(),
        slices in proptest::collection::vec(1u32..9_000, 1..8),
    ) {
        let mut sim = carpenter(seed, skill, logs + 1, planks);
        worn(&mut sim, SAW, Ql(from));
        sim.apply(&Command::Setting(SettingCmd::Upkeep(!off))).unwrap();
        work(&mut sim, if fells { "fell_birch" } else { "saw_plank_birch" });
        let mut away = sim.clone();
        for &steps in &slices {
            sim.apply(&Command::Advance { steps }).unwrap();
            for id in [HATCHET, SAW] {
                let Instance { ql: at, best, .. } = *held(&sim, id);
                prop_assert!(at <= best && at >= Ql::MIN_MADE);
                prop_assert_eq!(best, ql(20));
            }
        }
        let total: u32 = slices.iter().sum();
        // Whole seconds away, the rest live.
        away.apply(&Command::Away { seconds: (total / 60).into() }).unwrap();
        for steps in [total / 180 * 60, total] {
            if away.world.away.is_some() {
                away.apply(&Command::CatchUp { steps }).unwrap();
            }
        }
        away.apply(&Command::Advance { steps: total % 60 }).unwrap();
        prop_assert_eq!(away.hash(), sim.hash());
        prop_assert_eq!(loaded(&saved(&sim), &sim).world, sim.world);
    }
}
