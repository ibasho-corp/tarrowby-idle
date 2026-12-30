//! Finding recipes (ticket 0215): what ingredients put together come to, the
//! hints that lead to every dish, and what is learned, by what, and kept.

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use rules::content::fixtures::{KITCHEN, TINY, with_kitchen};
use rules::content::kinds::action::Input;
use rules::content::{Content, ContentFile};
use rules::kitchen::{self, KitchenCmd, Larder, Supply, Tasted, Vessel};
use rules::save::{SaveMeta, from_text, to_text};
use rules::state::{Activity, StackKey, Until};
use rules::{ActionId, Command, Event, ItemId, Pts, Ql, Refusal, Sim, StopReason};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

const GOODS: [&str; 6] = ["trout", "salmon", "onion", "carrot", "sage", "dill"];

/// A new world of `seed` with a pan, a pot and nothing to put in them.
fn bare(seed: u64) -> Sim {
    let mut sim = Sim::new(with_kitchen(), seed);
    for tool in ["pan", "pot"] {
        give(&mut sim, tool, 1, 20);
    }
    sim
}

/// The same with ten of every ingredient, the salmon the best.
fn stocked(seed: u64) -> Sim {
    let mut sim = bare(seed);
    for good in GOODS {
        give(&mut sim, good, 10, if good == "salmon" { 80 } else { 20 });
    }
    sim
}

fn give(sim: &mut Sim, name: &str, count: u32, ql: u32) {
    let (id, content) = (item(sim, name), sim.content.clone());
    sim.world.grant(&content, id, count, Ql(ql * Ql::SCALE));
}

fn item(sim: &Sim, name: &str) -> ItemId {
    let found = sim.content.items.find(name);
    found.map_or_else(|| panic!("no item {name}"), |(id, _)| id)
}

fn action(sim: &Sim, name: &str) -> ActionId {
    let found = sim.content.actions.find(name);
    found.map_or_else(|| panic!("no action {name}"), |(id, _)| id)
}

fn items(sim: &Sim, names: &[&str]) -> Vec<ItemId> {
    names.iter().map(|n| item(sim, n)).collect()
}

/// The vessel `name` is made in.
fn vessel(sim: &Sim, name: &str) -> Vessel {
    Vessel::of(sim.content.actions.get(action(sim, name)))
}

/// What `names` come to in what `like` is made in.
fn taste(sim: &Sim, like: &str, names: &[&str]) -> Tasted {
    let (vessel, items) = (vessel(sim, like), items(sim, names));
    kitchen::taste(sim, &Larder::of(sim), vessel, &items)
}

fn cook(sim: &Sim, like: &str, names: &[&str]) -> Command {
    let (vessel, items) = (vessel(sim, like), items(sim, names));
    Command::Kitchen(KitchenCmd::Cook { vessel, items })
}

fn learn(sim: &Sim, like: &str, names: &[&str]) -> Command {
    let (vessel, items) = (vessel(sim, like), items(sim, names));
    Command::Kitchen(KitchenCmd::Learn { vessel, items })
}

fn knows(sim: &Sim, name: &str) -> bool {
    kitchen::knows(&sim.content, &sim.world, action(sim, name))
}

fn start(sim: &Sim, name: &str) -> Command {
    Command::Start {
        action: action(sim, name),
        target: None,
        until: Until::Forever,
    }
}

fn count(sim: &Sim, name: &str) -> u64 {
    sim.world.bank.count(StackKey::common(item(sim, name)))
}

/// What `result` holds, which is no error.
fn ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|e| panic!("{e:?}"))
}

/// Cooks what `command` says until it is done, and says what happened.
fn done(sim: &mut Sim, command: &Command) -> Vec<Event> {
    ok(sim.apply(command));
    ok(sim.apply(&Command::Advance { steps: 3_600 }))
}

#[test]
fn an_item_fills_what_names_it_before_what_takes_its_kind() {
    let sim = stocked(1);
    // The onion is the onion, whichever went in first.
    for names in [["onion", "carrot"], ["carrot", "onion"]] {
        let tasted = taste(&sim, "root_soup", &names);
        assert_eq!(tasted.new, Some(action(&sim, "root_soup")), "{names:?}");
    }
    // One onion can't be both, and a carrot is no herb.
    assert_eq!(taste(&sim, "root_soup", &["onion"]).new, None);
    // The salmon and the carrot are named; the trout and the onion any.
    let names = ["trout", "onion", "carrot", "salmon"];
    let feast = taste(&sim, "feast", &names).new;
    assert_eq!(feast, Some(action(&sim, "feast")));
}

#[test]
fn of_two_dishes_the_one_that_names_more_comes_first_and_then_the_other() {
    let mut sim = stocked(1);
    let trout = ["trout", "sage"];
    assert_eq!(
        taste(&sim, "fry_trout", &trout).new,
        Some(action(&sim, "fry_trout"))
    );
    let command = cook(&sim, "fry_trout", &trout);
    done(&mut sim, &command);
    let then = taste(&sim, "fry_trout", &trout);
    assert_eq!(then.new, Some(action(&sim, "herb_fish")));
    assert_eq!(then.known, Some(action(&sim, "fry_trout")));
    done(&mut sim, &command);
    let last = taste(&sim, "fry_trout", &trout);
    assert_eq!((last.new, last.hint), (None, None));
    assert_eq!(
        sim.apply(&command),
        Err(Refusal::Rule(kitchen::NO_NEW_DISH))
    );
    // The same ingredients to the letter: both are found, the easier first.
    let onion = cook(&sim, "onion_tea", &["dill", "onion"]);
    done(&mut sim, &onion);
    assert!(knows(&sim, "onion_tea") && !knows(&sim, "onion_soup"));
    done(&mut sim, &onion);
    assert!(knows(&sim, "onion_soup"));
}

#[test]
fn a_hint_leads_to_what_can_be_had_soonest() {
    // The shop sells the herb; nothing gives the salmon, which the feast
    // needs beside a level, so that comes last, whatever the seed.
    for seed in 0..40 {
        let mut sim = bare(seed);
        give(&mut sim, "trout", 1, 20);
        let hint = taste(&sim, "fry_trout", &["trout"]).hint.unwrap();
        assert_eq!((hint.supply, hint.far.0), (Supply::Near, Pts::ZERO));
        let feast = taste(&sim, "feast", &["carrot"]).hint.unwrap();
        assert_eq!(
            (feast.action, feast.far.0),
            (action(&sim, "feast"), Pts::MAX)
        );
    }
}

#[test]
fn a_hint_names_what_lacks_what_is_at_hand_first() {
    let mut sim = bare(1);
    give(&mut sim, "onion", 1, 20);
    give(&mut sim, "sage", 1, 20);
    let hint = taste(&sim, "onion_soup", &["onion"]).hint.unwrap();
    let herb = sim.content.tags.get("herb").unwrap();
    // The herb is held; the vegetable of the root soup isn't, but the onion.
    assert!(matches!(hint.input, Input::Tag { tag, .. } if tag == herb));
    assert_eq!(hint.supply, Supply::Held);
    // The feast waits for a level: it is hinted at only when nothing else is.
    let tasted = taste(&stocked(1), "fry_trout", &["trout"]);
    assert!(
        tasted
            .hint
            .is_some_and(|h| h.action != action(&sim, "feast"))
    );
    let tasted = taste(&stocked(1), "feast", &["carrot"]);
    assert!(
        tasted
            .hint
            .is_some_and(|h| h.action == action(&sim, "feast"))
    );
    // How many dishes there are, here and in the others.
    let pots = |t: &Tasted, like: &str| {
        let at = &sim.content.kitchen.vessels;
        t.fits[at.iter().position(|v| *v == vessel(&sim, like)).unwrap()]
    };
    let none = taste(&sim, "salad", &[]);
    assert_eq!((none.new, none.known, &none.hint), (None, None, &None));
    assert_eq!(
        ["feast", "onion_tea", "salad"].map(|v| pots(&none, v)),
        [3, 3, 1]
    );
    let egg = taste(&sim, "feast", &["sage", "onion"]);
    assert!(egg.hint.is_none() && egg.leads.is_empty());
    assert_eq!(
        ["feast", "onion_tea", "salad"].map(|v| pots(&egg, v)),
        [0, 2, 1]
    );
    // What still leads somewhere: a herb with the trout, or the feast's.
    let leads = taste(&sim, "feast", &["trout"]).leads;
    let all = ["sage", "dill", "onion", "carrot", "salmon"];
    assert_eq!(
        leads,
        items(&sim, &all).into_iter().collect::<BTreeSet<_>>()
    );
}

#[test]
fn a_dish_is_learned_when_it_is_done_burned_or_not() {
    let mut burned = 0;
    for seed in 0..40 {
        let mut sim = stocked(seed);
        let command = cook(&sim, "herb_fish", &["trout", "dill"]);
        assert_eq!(
            sim.apply(&start(&sim, "fry_trout")),
            Err(Refusal::Rule(kitchen::NOT_LEARNED))
        );
        let events = done(&mut sim, &command);
        let learned = Event::Learned {
            action: action(&sim, "fry_trout"),
        };
        assert_eq!(events.iter().filter(|e| **e == learned).count(), 1);
        let failed = |e: &Event| matches!(e, Event::Completed { success: false, .. });
        burned += u32::from(events.iter().any(failed));
        assert!(knows(&sim, "fry_trout") && !knows(&sim, "herb_fish"));
        assert!(
            matches!(sim.world.activity, Activity::Idle),
            "one is cooked"
        );
        assert_eq!(sim.check(&start(&sim, "fry_trout")), Ok(()));
    }
    assert!((1..40).contains(&burned), "{burned} burned");
    // Stopped before it is done, nothing is used and nothing learned.
    let mut sim = stocked(1);
    let command = cook(&sim, "fry_trout", &["trout", "dill"]);
    sim.apply(&command).unwrap();
    sim.apply(&Command::Advance { steps: 60 }).unwrap();
    sim.apply(&Command::Stop).unwrap();
    assert!(!knows(&sim, "fry_trout"));
    assert_eq!((count(&sim, "trout"), count(&sim, "dill")), (10, 10));
}

#[test]
fn what_was_chosen_goes_in_and_later_cooking_picks_as_usual() {
    let mut sim = stocked(3);
    let command = cook(&sim, "fry_trout", &["trout", "dill"]);
    done(&mut sim, &command);
    assert_eq!(count(&sim, "salmon"), 10);
    // Now both of any fish: the trout again, not the better salmon.
    let before = count(&sim, "trout");
    sim.apply(&command).unwrap();
    let herb_fish = action(&sim, "herb_fish");
    let plan = sim.plan(herb_fish, None).unwrap();
    assert_eq!(plan.takes[0].item, item(&sim, "trout"));
    sim.apply(&Command::Advance { steps: 3_600 }).unwrap();
    assert!(count(&sim, "trout") < before && count(&sim, "salmon") == 10);
    assert_eq!(sim.world.settings.pins.len(), 0);
    let plan = sim.plan(herb_fish, None).unwrap();
    assert_eq!(plan.takes[0].item, item(&sim, "salmon"));
}

#[test]
fn nothing_else_goes_in_for_what_was_chosen() {
    let mut sim = stocked(3);
    ok(sim.apply(&cook(&sim, "fry_trout", &["trout", "dill"])));
    // It names the trout; the herb is of a kind, so that is what is pinned.
    let sage = count(&sim, "sage");
    let dill = StackKey::common(item(&sim, "dill"));
    sim.world.bank.take(dill, 10);
    let events = ok(sim.apply(&Command::Advance { steps: 3_600 }));
    let why = StopReason::OutOfInputs(dill.item);
    assert_eq!(events, [Event::Stopped { why }]);
    assert_eq!((count(&sim, "sage"), count(&sim, "trout")), (sage, 10));
    assert!(!knows(&sim, "fry_trout"));
}

#[test]
fn a_dish_that_names_all_it_takes_pins_nothing() {
    let mut content = (*with_kitchen()).clone();
    let id = content.actions.find("root_soup").map(|(id, _)| id).unwrap();
    let mut all: Vec<_> = content.actions.iter().map(|(_, d)| d.clone()).collect();
    all[usize::from(id.0)].inputs.remove(0);
    all[usize::from(id.0)].inputs.truncate(1);
    let named = all.into_iter().map(|d| (d.id.clone(), d));
    content.actions = rules::ids::Table::new(named.collect::<Vec<_>>());
    content.index();
    let mut sim = Sim::new(Arc::new(content), 1);
    for name in ["pot", "onion"] {
        give(&mut sim, name, 5, 20);
    }
    ok(sim.apply(&cook(&sim, "root_soup", &["onion"])));
    assert!(sim.world.settings.pins.is_empty());
    assert_eq!(reloaded(&sim).0.hash(), sim.hash(), "as it cooks");
}

#[test]
fn what_cant_be_cooked_is_refused_and_changes_nothing() {
    let mut sim = stocked(1);
    give(&mut sim, "saw", 1, 20);
    sim.world
        .bank
        .take(StackKey::common(item(&sim, "carrot")), 10);
    sim.world
        .bank
        .take(StackKey::common(item(&sim, "salmon")), 9);
    let before = sim.hash();
    let no = |command: Command| sim.check(&command).unwrap_err();
    let none: [&str; 0] = [];
    assert_eq!(no(cook(&sim, "feast", &none)), Refusal::Unknown);
    assert_eq!(
        no(cook(&sim, "feast", &["trout", "trout"])),
        Refusal::Unknown
    );
    assert_eq!(no(cook(&sim, "feast", &["trout"; 7])), Refusal::Unknown);
    assert_eq!(no(cook(&sim, "fell_birch", &["trout"])), Refusal::Unknown);
    let carrot = item(&sim, "carrot");
    assert_eq!(
        no(cook(&sim, "salad", &["carrot"])),
        Refusal::NoInputs(carrot)
    );
    let known = no(cook(&sim, "fry_fish", &["trout"]));
    assert_eq!(known, Refusal::Rule(kitchen::NO_NEW_DISH));
    // It takes two of them, and there is one.
    let salmon = item(&sim, "salmon");
    let few = no(cook(&sim, "herb_fish", &["salmon", "sage"]));
    assert_eq!(few, Refusal::NoInputs(salmon));
    // A dish that can be cooked is cooked, not written down.
    let easy = no(learn(&sim, "herb_fish", &["trout", "sage"]));
    assert_eq!(easy, Refusal::Rule(kitchen::COOK_IT));
    assert_eq!(sim.hash(), before);
}

#[test]
fn a_dish_too_hard_is_written_down_for_later() {
    let mut sim = stocked(1);
    let names = ["trout", "onion", "carrot", "salmon"];
    let hard = sim.check(&cook(&sim, "feast", &names)).unwrap_err();
    assert!(matches!(hard, Refusal::Locked(_)), "{hard:?}");
    let before = GOODS.map(|g| count(&sim, g));
    let events = sim.apply(&learn(&sim, "feast", &names)).unwrap();
    let feast = action(&sim, "feast");
    assert_eq!(events, [Event::Learned { action: feast }]);
    assert_eq!(GOODS.map(|g| count(&sim, g)), before);
    assert!(knows(&sim, "feast"));
    let too_hard = sim.check(&start(&sim, "feast")).unwrap_err();
    assert!(matches!(too_hard, Refusal::Locked(_)));
    let (cooking, _) = sim.content.skills.find("cooking").unwrap();
    sim.world.skills[usize::from(cooking.0)] = Pts::points(50);
    assert_eq!(sim.check(&start(&sim, "feast")), Ok(()));
}

/// `sim` saved and loaded, and the keys of what the content didn't know.
fn reloaded(sim: &Sim) -> (Sim, Vec<String>) {
    let made = Made::new("test", ContentHash(0));
    let text = to_text(sim, &made, &SaveMeta::default());
    let (back, _, notes) = ok(from_text(sim.content.clone(), &text));
    (back, notes.orphaned)
}

#[test]
fn what_is_known_is_kept_and_an_old_saves_dishes_stay_known() {
    // A world from before: a dish of the full list was cooked, others weren't.
    let mut sim = stocked(1);
    let soup = action(&sim, "onion_soup");
    sim.world.familiarity.insert(soup, 3);
    let (mut sim, orphans) = reloaded(&sim);
    assert_eq!(orphans, [""; 0]);
    assert!(knows(&sim, "onion_soup") && !knows(&sim, "onion_tea"));
    assert_eq!(sim.check(&start(&sim, "onion_soup")), Ok(()));
    let (_, page) = sim.content.pages.find("hearth").unwrap();
    assert_eq!(kitchen::found(&sim.content, &sim.world, page), (2, 8));
    // One running when it became a dish to find goes on, and is learned.
    let salad = action(&sim, "salad");
    sim.world.familiarity.insert(salad, 1);
    sim.apply(&start(&sim, "salad")).unwrap();
    sim.world.familiarity.remove(&salad);
    let (mut running, _) = reloaded(&sim);
    let events = running.apply(&Command::Advance { steps: 600 }).unwrap();
    assert!(events.contains(&Event::Learned { action: salad }));
    // What is written down goes through a save, as does one this content
    // doesn't know.
    let feast = action(&sim, "feast");
    sim.world.kitchen.learned.insert(feast);
    let (back, _) = reloaded(&sim);
    assert_eq!((back.hash(), knows(&back, "feast")), (sim.hash(), true));
    let made = Made::new("test", ContentHash(0));
    let text = to_text(&sim, &made, &SaveMeta::default()).replace("\"feast\"", "\"banquet\"");
    let (gone, meta, notes) = from_text(sim.content.clone(), &text).unwrap();
    assert!(!knows(&gone, "feast"));
    assert_eq!(notes.orphaned, ["learned:banquet"]);
    let text = to_text(&gone, &made, &meta).replace("learned:banquet", "learned:feast");
    let (again, _, _) = from_text(sim.content.clone(), &text).unwrap();
    assert!(knows(&again, "feast"));
}

/// Puts `first` in what is at `vessel`, follows the hints to a dish and
/// learns it, until they lead nowhere: how many dishes that was.
fn follow(sim: &mut Sim, vessel: Vessel, first: ItemId) -> usize {
    let mut found = 0;
    loop {
        let mut items = vec![first];
        let mut to = None;
        let new = loop {
            let tasted = kitchen::taste(sim, &Larder::of(sim), vessel, &items);
            if tasted.new.is_some() {
                break tasted.new;
            }
            let Some(hint) = tasted.hint else { break None };
            // It keeps to one dish.
            assert!(to.is_none_or(|to| to == hint.action), "{items:?}");
            to = Some(hint.action);
            let held = match hint.input {
                Input::Item { item, .. } => Some(item),
                Input::Tag { tag, .. } => {
                    let mut of = sim.content.items_with_tag[&tag].iter().copied();
                    of.find(|i| !items.contains(i))
                }
            };
            items.extend(held);
        };
        let Some(new) = new else { return found };
        sim.world.kitchen.learned.insert(new);
        found += 1;
    }
}

proptest! {
    #[test]
    fn hints_from_any_ingredient_lead_to_every_dish_it_goes_in(
        seed in 0u64..500,
        first in 0..GOODS.len(),
        held in prop::collection::vec(0u32..4, GOODS.len()),
    ) {
        let mut sim = bare(seed);
        for (good, n) in GOODS.into_iter().zip(held) {
            give(&mut sim, good, n, 20);
        }
        let first = item(&sim, GOODS[first]);
        for vessel in sim.content.kitchen.vessels.clone() {
            let content = sim.content.clone();
            let takes = content.kitchen.hidden.iter().filter(|&&id| {
                let def = content.actions.get(id);
                Vessel::of(def) == vessel && def.uses_up(&content, first)
            });
            prop_assert_eq!(follow(&mut sim, vessel, first), takes.count());
        }
    }

    #[test]
    fn the_order_they_went_in_changes_nothing(
        seed in 0u64..500,
        (all, some) in (Just(GOODS.to_vec()).prop_shuffle(), 1..5usize),
    ) {
        let sim = stocked(seed);
        let mut sorted = all[..some].to_vec();
        sorted.sort_unstable();
        for like in ["feast", "onion_tea", "salad"] {
            prop_assert_eq!(taste(&sim, like, &all[..some]), taste(&sim, like, &sorted));
        }
    }
}

#[test]
fn a_worlds_hints_are_its_own_and_tasting_changes_nothing() {
    let first = |seed| {
        taste(&stocked(seed), "onion_tea", &["onion"])
            .hint
            .map(|h| h.action)
    };
    let all: BTreeSet<_> = (0..40).map(first).collect();
    assert_eq!(all.len(), 3, "each of the pot's");
    let sim = stocked(5);
    let before = sim.hash();
    let tasted = taste(&sim, "onion_tea", &["onion"]);
    assert_eq!(sim.hash(), before);
    let (back, _) = reloaded(&sim);
    assert_eq!(taste(&back, "onion_tea", &["onion"]), tasted);
}

#[test]
fn a_dish_goes_back_to_the_work_also_away_and_in_a_save() {
    let mut sim = stocked(5);
    let fell = start(&sim, "fell_birch");
    ok(sim.apply(&fell));
    ok(sim.apply(&Command::Advance { steps: 100 }));
    let command = cook(&sim, "fry_trout", &["trout", "dill"]);
    ok(sim.apply(&command));
    let made = Made::new("tests", ContentHash(sim.content.fingerprint));
    let text = to_text(&sim, &made, &SaveMeta::default());
    let (mut away, ..) = ok(from_text(sim.content.clone(), &text));
    assert_eq!(away.world, sim.world, "the save keeps the way back");
    // Live, away and loaded: the dish, then the wood.
    let events = ok(sim.apply(&Command::Advance { steps: 36_000 }));
    let is_stop = |e: &Event| matches!(e, Event::Stopped { .. });
    assert!(!events.iter().any(is_stop), "nothing has stopped");
    ok(away.apply(&Command::Away { seconds: 600 }));
    let over = ok(away.apply(&Command::CatchUp { steps: 36_000 }));
    assert_eq!(away.hash(), sim.hash());
    let fell = action(&sim, "fell_birch");
    assert_eq!(sim.world.activity.action(), Some(fell));
    assert!(sim.world.back.is_idle());
    let Some(Event::AwayOver(report)) = over.last() else {
        panic!("{over:?}");
    };
    assert_eq!(report.learned, Some(action(&sim, "fry_trout")));
    assert_eq!(report.activity_at_start, Some(fell));
    assert_eq!(report.stopped, None);
    // Stopping it by hand goes back to nothing.
    let command = cook(&sim, "root_soup", &["onion", "carrot"]);
    ok(sim.apply(&command));
    ok(sim.apply(&Command::Stop));
    assert!(sim.world.activity.is_idle() && sim.world.back.is_idle());
}

/// Beside the kitchen: bacon needs salt, which another skill grinds at 12, and
/// a leaf is picked at 4; each goes with a trout in the pot.
const LATER: &str = r#"(
    items: [
        (id: "salt", stack: true, weight: "1kg", value: "0.01c", icon: "salt"),
        (id: "bacon", stack: true, weight: "1kg", value: "0.01c", icon: "bacon"),
        (id: "leaf", stack: true, weight: "1kg", value: "0.01c", icon: "leaf"),
    ],
    actions: [
        (id: "grind_salt", skill: "carpentry", kind: Gather, time: "2s", difficulty: "1",
         base_gain: "0.05", requires: [Skill("carpentry", "12")], outputs: [(item: "salt")]),
        (id: "pick_leaf", skill: "carpentry", kind: Gather, time: "2s", difficulty: "1",
         base_gain: "0.05", requires: [Skill("carpentry", "4")], outputs: [(item: "leaf")]),
        (id: "cure_bacon", skill: "cooking", kind: Make, tab: "food", time: "2s", difficulty: "1",
         base_gain: "0.05", inputs: [Item(item: "salt")], outputs: [(item: "bacon")]),
        (id: "trout_and_bacon", skill: "cooking", kind: Make, tab: "food", time: "2s", difficulty: "1",
         base_gain: "0.05", tool: (kind: "pot"), hidden: true,
         inputs: [Item(item: "trout"), Item(item: "bacon")], outputs: [(item: "dish")]),
        (id: "trout_in_leaf", skill: "cooking", kind: Make, tab: "food", time: "2s", difficulty: "1",
         base_gain: "0.05", tool: (kind: "pot"), hidden: true,
         inputs: [Item(item: "trout"), Item(item: "leaf")], outputs: [(item: "dish")]),
    ],
    text: {
        "item.salt": "Salt", "item.salt.about": "Salt.", "item.bacon": "Bacon", "item.bacon.about": "Bacon.",
        "item.leaf": "Leaf", "item.leaf.about": "A leaf.", "action.grind_salt": "Grind salt",
        "action.pick_leaf": "Pick a leaf", "action.cure_bacon": "Cure bacon",
        "action.trout_and_bacon": "Trout and bacon", "action.trout_in_leaf": "Trout in a leaf",
    },
)"#;

#[test]
fn a_food_waits_for_what_it_is_made_of_too() {
    let files = [
        ("tiny.ron", TINY),
        ("kitchen.ron", KITCHEN),
        ("later.ron", LATER),
    ];
    let files = files.map(|(path, text)| ContentFile { path, text });
    let content = Arc::new(ok(Content::build(&files)));
    // Whatever the seed: the leaf's dish waits for 4, the bacon's for 12.
    for seed in 0..20 {
        let mut sim = Sim::new(content.clone(), seed);
        give(&mut sim, "pot", 1, 20);
        give(&mut sim, "trout", 10, 20);
        let hint = taste(&sim, "trout_in_leaf", &["trout"])
            .hint
            .expect("a hint");
        assert_eq!(hint.action, action(&sim, "trout_in_leaf"));
        assert_eq!(hint.far, (Pts::points(4), Supply::Far));
        let leaf = familiar(&mut sim, "trout_in_leaf");
        let hint = taste(&sim, "trout_in_leaf", &["trout"])
            .hint
            .expect("a hint");
        assert_ne!(hint.action, leaf);
        assert_eq!(hint.far.0, Pts::points(12), "for the salt in the bacon");
    }
}

/// Has `name` be known, as if it had been cooked.
fn familiar(sim: &mut Sim, name: &str) -> ActionId {
    let id = action(sim, name);
    sim.world.familiarity.insert(id, 1);
    id
}
