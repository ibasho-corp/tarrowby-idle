//! No dead end (ticket 0211): on the game's own content, a player with no
//! tool, no coins and an empty bank gets going again, all the way to a
//! hammer made from ore and logs.

use rules::bank_cmd::BankCmd;
use rules::event::Discard;
use rules::shop::ShopCmd;
use rules::state::{Activity, Until};
use rules::{Coins, Command, ItemId, Ql, Sim};

/// A new world of `seed` with everything the player owns gone.
fn stripped(seed: u64) -> Sim {
    let content = game::stages::own(&game::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut sim = Sim::new(content, seed);
    sim.world.bank.instances.clear();
    sim.world.bank.stacks.clear();
    sim.world.coins = Coins(0);
    sim
}

fn item(sim: &Sim, name: &str) -> ItemId {
    let found = sim.content.items.names.get(name);
    found.unwrap_or_else(|| panic!("no item {name}"))
}

/// Buys one `name` from whoever sells it; whether that went through.
fn buy(sim: &mut Sim, name: &str) -> bool {
    use rules::content::kinds::shop::Give;
    let wanted = item(sim, name);
    let content = sim.content.clone();
    content.shops.iter().any(|(shop, def)| {
        (0u16..).zip(&def.offers).any(|(offer, o)| {
            let gives = matches!(o.give, Give::Item { item, .. } if item == wanted);
            let count = 1;
            let cmd = Command::Shop(ShopCmd::Buy { shop, offer, count });
            gives && sim.apply_to(&cmd, &mut Discard).is_ok()
        })
    })
}

/// Works `name` up to `count` times (rests included) until it stops,
/// taking another crude tool when one breaks.
fn work(sim: &mut Sim, name: &str, count: u32) {
    for tool in ["crude_hatchet", "crude_pickaxe"] {
        assert!(sim.world.bank.owns(item(sim, tool)) || buy(sim, tool));
    }
    let action = sim.content.actions.names.get(name);
    let start = Command::Start {
        action: action.unwrap_or_else(|| panic!("no action {name}")),
        target: None,
        until: Until::Count(count),
    };
    sim.apply_to(&start, &mut Discard)
        .unwrap_or_else(|why| panic!("{name}: {why:?}"));
    while !matches!(sim.world.activity, Activity::Idle) {
        sim.apply_to(&Command::Advance { steps: 60 }, &mut Discard)
            .unwrap_or_else(|why| panic!("time stopped: {why:?}"));
    }
}

/// Sells everything of `name`.
fn sell(sim: &mut Sim, name: &str) {
    let what = Some(item(sim, name));
    let below = Ql::MAX;
    // Nothing to sell is refused: the round made none.
    let _ = sim.apply_to(
        &Command::Bank(BankCmd::SellBelow { item: what, below }),
        &mut Discard,
    );
}

#[test]
fn a_player_with_no_tools_and_no_coins_recovers() {
    for seed in 0..12 {
        let mut sim = stripped(seed);
        let began = sim.world.now.0;
        // Ore and logs to lumps, sold (six hours or so), until the trader's hammer and
        // knife are paid for.
        while !(sim.world.bank.owns(item(&sim, "hammer")) || buy(&mut sim, "hammer"))
            || !(sim.world.bank.owns(item(&sim, "carving_knife")) || buy(&mut sim, "carving_knife"))
        {
            work(&mut sim, "mine_iron", 20);
            work(&mut sim, "fell_birch", 20);
            sell(&mut sim, "lump_iron");
            if sim.world.bank.owns(item(&sim, "ore_iron")) {
                work(&mut sim, "smelt_iron", 20);
            }
            sell(&mut sim, "lump_iron");
            let hours = (sim.world.now.0 - began) / (3_600 * 60);
            assert!(
                hours < 12,
                "seed {seed}: {:?} after half a day",
                sim.world.coins
            );
        }
        // Then a hammer of its own, from the ground up.
        let hammers = |sim: &Sim| {
            let hammer = item(sim, "hammer");
            let all = sim.world.bank.instances.values();
            all.filter(|i| i.item == hammer).count()
        };
        let bought = hammers(&sim);
        while hammers(&sim) == bought {
            work(&mut sim, "mine_iron", 20);
            work(&mut sim, "fell_birch", 20);
            for action in [
                "smelt_iron",
                "smith_hammer_head",
                "carve_shaft",
                "assemble_hammer",
            ] {
                let id = sim.content.actions.names.get(action).expect("an action");
                if sim.plan(id, None).is_ok_and(|p| p.missing.is_empty()) {
                    work(&mut sim, action, 4);
                }
            }
            let hours = (sim.world.now.0 - began) / (3_600 * 60);
            assert!(hours < 14, "seed {seed}: no hammer after {hours} h");
        }
    }
}

#[test]
fn the_free_tools_are_no_way_to_make_money() {
    let mut sim = stripped(1);
    for tool in ["crude_hatchet", "crude_pickaxe"] {
        assert!(buy(&mut sim, tool));
        sell(&mut sim, tool);
        assert!(!sim.world.bank.owns(item(&sim, tool)));
    }
    assert_eq!(sim.world.coins, Coins(0));
}
