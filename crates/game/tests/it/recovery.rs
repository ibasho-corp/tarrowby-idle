//! No dead end (tickets 0211, 0214): on the game's own content, a player
//! with no tool, no coins and an empty bank gets going again, all the way to
//! a hammer and a saw made from ore and logs.

use rules::bank_cmd::BankCmd;
use rules::command::Holding;
use rules::event::Discard;
use rules::shop::ShopCmd;
use rules::state::{Activity, Until};
use rules::{Coins, Command, ItemId, Sim};

/// The trader's free tools.
const CRUDE: [&str; 5] = [
    "crude_hatchet",
    "crude_pickaxe",
    "crude_hammer",
    "crude_carving_knife",
    "crude_saw",
];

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
/// with a basic tool of each kind.
fn work(sim: &mut Sim, name: &str, count: u32) {
    for tool in CRUDE {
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

/// Sells every single thing of `name`, one by one: the one in use too.
fn sell(sim: &mut Sim, name: &str) {
    let what = item(sim, name);
    let held = sim.world.bank.instances.iter();
    let held: Vec<_> = held
        .filter(|(_, i)| i.item == what)
        .map(|(id, _)| Holding::Instance(*id))
        .collect();
    for what in held {
        let sale = Command::Bank(BankCmd::Sell { what, count: 1 });
        sim.apply_to(&sale, &mut Discard)
            .unwrap_or_else(|why| panic!("{name}: {why:?}"));
    }
}

#[test]
fn a_player_with_no_tools_and_no_coins_recovers() {
    for seed in 0..12 {
        let mut sim = stripped(seed);
        let began = sim.world.now.0;
        for tool in ["hammer", "saw"] {
            while !sim.world.bank.owns(item(&sim, tool)) {
                work(&mut sim, "mine_rock", 20);
                work(&mut sim, "fell_birch", 20);
                let (head, part, fit) = match tool {
                    "hammer" => ("smith_hammer_head", "carve_shaft", "assemble_hammer"),
                    _ => ("smith_saw_blade", "carve_handle", "assemble_saw"),
                };
                // Nails until the smith knows how to make a blade.
                for action in ["smelt_iron", head, "smith_nails", part, fit] {
                    let id = sim.content.actions.names.get(action).expect("an action");
                    let open = sim.unlocked(id);
                    if action == "smith_nails"
                        && sim.unlocked(sim.content.actions.names.get(head).expect("a head"))
                    {
                        continue;
                    }
                    if open && sim.plan(id, None).is_ok_and(|p| p.missing.is_empty()) {
                        work(&mut sim, action, 4);
                    }
                }
                let hours = (sim.world.now.0 - began) / (3_600 * 60);
                assert!(hours < 14, "seed {seed}: no {tool} after {hours} h");
            }
        }
    }
}

#[test]
fn the_free_tools_are_no_way_to_make_money() {
    let mut sim = stripped(1);
    for tool in CRUDE {
        assert!(buy(&mut sim, tool));
        sell(&mut sim, tool);
        assert!(!sim.world.bank.owns(item(&sim, tool)));
    }
    assert_eq!(sim.world.coins, Coins(0));
}
