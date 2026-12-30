//! Which quality a craft uses (ticket 0380): a stack keeps its units by
//! quality band, and each craft takes the best first, the worst first or one
//! band's only; its plan, a load, an upgrade, a sale and a save all agree.

use std::sync::Arc;

use rules::bank_cmd::{BankCmd, sale_of, sale_value};
use rules::content::fixtures;
use rules::settings::SettingCmd;
use rules::state::{Activity, Pick, Rarity, StackKey, Until};
use rules::trade::Sale;
use rules::units::{Band, Worth};
use rules::{ActionId, Command, Event, ItemId, Ql, Refusal, Sim, StopReason, save};
use shuyi_core::TurnRules;
use shuyi_core::made::{ContentHash, Made};

fn ql(whole: u32) -> Ql {
    Ql(whole * Ql::SCALE)
}

fn item(sim: &Sim, id: &str) -> ItemId {
    let found = sim.content.items.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}

fn action(sim: &Sim, id: &str) -> ActionId {
    let found = sim.content.actions.find(id).map(|(id, _)| id);
    found.unwrap_or_else(|| panic!("no action {id}"))
}

/// A world with birch logs that sell one by one: 5 of quality 10, 5 of 30 and 5 of 90.
fn world() -> (Sim, ActionId, StackKey) {
    let mut sim = Sim::new(fixtures::dear(&[]), 9);
    let log = item(&sim, "log_birch");
    for q in [10, 30, 90] {
        sim.world.bank.put(log, Rarity::Common, 5, ql(q));
    }
    let saw = action(&sim, "saw_plank_birch");
    (sim, saw, StackKey::common(log))
}

fn pick(sim: &mut Sim, action: ActionId, pick: Pick) {
    let cmd = Command::Setting(SettingCmd::Pick { action, pick });
    assert_eq!(sim.apply(&cmd), Ok(vec![]));
}

fn start(sim: &mut Sim, action: ActionId) {
    let cmd = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    assert_eq!(sim.apply(&cmd).map(|_| ()), Ok(()));
}

#[test]
fn one_slot_keeps_each_band_at_its_own_average() {
    let (sim, _, key) = world();
    assert_eq!(sim.world.bank.stacks_of(key.item).count(), 1);
    let stack = sim.world.bank.stack(key).unwrap();
    assert_eq!((stack.count, stack.ql()), (15, Ql(433_333)));
    let bands: Vec<_> = stack
        .bands()
        .map(|(b, lot)| (b.0, lot.count, lot.ql()))
        .collect();
    assert_eq!(bands, [(0, 5, ql(10)), (1, 5, ql(30)), (4, 5, ql(90))]);
}

#[test]
fn a_craft_takes_the_units_its_player_picked() {
    let (mut sim, saw, key) = world();
    let takes = |sim: &Sim| sim.plan(saw, None).unwrap().takes[0].ql;
    assert_eq!(takes(&sim), ql(90), "the best first, unless told");
    pick(&mut sim, saw, Pick::Worst);
    assert_eq!(takes(&sim), ql(10));
    pick(&mut sim, saw, Pick::Only(Band(1)));
    assert_eq!(takes(&sim), ql(30));
    // Only that craft.
    let other = action(&sim, "saw_plank_oak");
    assert_eq!(sim.world.settings.pick(other), Pick::Best);
    // And the best again leaves nothing behind.
    pick(&mut sim, saw, Pick::Best);
    assert!(sim.world.settings.picks.is_empty());
    assert_eq!(sim.world.bank.count(key), 15);
}

#[test]
fn one_band_only_stops_when_it_runs_out_and_says_so() {
    let (mut sim, saw, key) = world();
    pick(&mut sim, saw, Pick::Only(Band(1)));
    start(&mut sim, saw);
    let mut stopped = None;
    for _ in 0..200 {
        for event in sim.apply(&Command::Advance { steps: 600 }).unwrap() {
            if let Event::Stopped { why } = event {
                stopped = Some(why);
            }
        }
    }
    let log = key.item;
    assert_eq!(stopped, Some(StopReason::OutOfInputsIn(log, Band(1))));
    let stack = sim.world.bank.stack(key).unwrap();
    let left = Band::ALL.map(|b| stack.band(b).count);
    assert_eq!(left, [5, 0, 0, 0, 5, 0], "the others are untouched");
    let again = Command::Start {
        action: saw,
        target: None,
        until: Until::Forever,
    };
    assert_eq!(sim.apply(&again), Err(Refusal::NoInputsIn(log, Band(1))));
}

#[test]
fn away_uses_the_same_units_as_live() {
    for how in [Pick::Best, Pick::Worst, Pick::Only(Band(4))] {
        let (mut live, saw, key) = world();
        pick(&mut live, saw, how);
        start(&mut live, saw);
        let mut away = live.clone();
        for _ in 0..90 {
            live.apply(&Command::Advance { steps: 60 }).unwrap();
        }
        away.apply(&Command::Advance { steps: 90 * 60 }).unwrap();
        assert_eq!(live.world, away.world, "{how:?}");
        assert!(live.world.bank.count(key) < 15);
    }
}

#[test]
fn the_worst_go_first_in_a_sale_and_each_band_sells_at_its_own_price() {
    let (mut sim, _, key) = world();
    let (log, content) = (key.item, Arc::clone(&sim.content));
    let one = |q: u32, n: u64| sale_value(&content, log, ql(q), n).0;
    assert_eq!(
        sale_of(&sim, key, Pick::Only(Band(4)), 99),
        Sale {
            count: 5,
            pays: Worth(one(90, 5)).copper()
        }
    );
    let all = sale_of(&sim, key, Pick::Worst, 99).pays;
    let by_band = one(10, 5) + one(30, 5) + one(90, 5);
    let sums = by_band..by_band + 3;
    let near = sums.clone().any(|sum| Worth(sum).copper() == all);
    assert!(near, "{all:?} for {sums:?}");
    let sell = |cmd| Command::Bank(cmd);
    let what = rules::command::Holding::Stack(key);
    sim.apply(&sell(BankCmd::Sell { what, count: 6 })).unwrap();
    let left = |sim: &Sim| Band::ALL.map(|b| sim.world.bank.stack(key).unwrap().band(b).count);
    assert_eq!(left(&sim), [0, 4, 0, 0, 5, 0]);
    let below = BankCmd::SellBelow {
        item: None,
        below: ql(50),
    };
    sim.apply(&sell(below)).unwrap();
    assert_eq!(left(&sim), [0, 0, 0, 0, 5, 0], "what is good stays");
    let band = BankCmd::SellOf {
        key,
        pick: Pick::Only(Band(0)),
        count: 1,
    };
    let none = Err(Refusal::Rule("refused.nothing_to_sell"));
    assert_eq!(sim.apply(&sell(band)), none);
}

#[test]
fn a_choice_that_fits_nothing_is_refused() {
    let (mut sim, saw, _) = world();
    let fell = action(&sim, "fell_birch");
    let past = ActionId(sim.content.actions.len());
    let bad = [
        (fell, Pick::Worst),
        (past, Pick::Worst),
        (saw, Pick::Only(Band(6))),
    ];
    for (action, pick) in bad {
        let cmd = Command::Setting(SettingCmd::Pick { action, pick });
        assert_eq!(sim.apply(&cmd), Err(Refusal::Unknown));
    }
}

#[test]
fn a_save_keeps_the_bands_and_the_choice() {
    let made = Made::new("tests", ContentHash(1));
    for how in [Pick::Worst, Pick::Only(Band(4))] {
        let (mut sim, saw, _) = world();
        pick(&mut sim, saw, how);
        start(&mut sim, saw);
        let text = save::to_text(&sim, &made, &save::SaveMeta::default());
        let (back, _, notes) = save::from_text(fixtures::tiny(), &text).unwrap();
        assert_eq!(notes, save::LoadNotes::default());
        assert_eq!(back.world, sim.world);
        assert_eq!(back.hash(), sim.hash());
        assert!(matches!(back.world.activity, Activity::Working(_)));
    }
}

#[test]
fn a_stack_of_an_older_save_goes_in_the_band_of_its_average() {
    let old = save::dto::StackDto {
        item: "log_birch".to_owned(),
        rarity: "common".to_owned(),
        count: 4,
        ql_sum: 4 * 450_000,
        ..save::dto::StackDto::default()
    };
    let text = ron::to_string(&old).unwrap();
    assert!(!text.contains("bands"), "{text}");
    let whole = rules::state::Lot::of(4, Ql(450_000));
    let stack = rules::state::Stack::of_bands(whole, &old.bands, &old.tops);
    assert_eq!(stack.band(Band(2)).count, 4);
}
