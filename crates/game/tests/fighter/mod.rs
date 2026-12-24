//! A fighter of each place, armed as one of its level is: for the tests that
//! measure fights in the game's own content.

use std::sync::Arc;

use rules::content::kinds::action::Req;
use rules::gear::GearCmd;
use rules::{Command, Content, InstanceId, ItemId, Pts, Ql, Sim};
use shuyi::core::TurnRules;

/// A fighter of each place: the level, the place, sword and shield, the armor's
/// weight and metal, the bow, the arrow and the seconds of work in one of these
/// (`--example worth`: with its shaft, feathers and head).
pub type Fighter = (
    u32,
    &'static str,
    [&'static str; 2],
    (&'static str, &'static str),
    [&'static str; 2],
    u64,
);
pub const FIGHTERS: [Fighter; 8] = [
    (
        5,
        "woodland_edge",
        ["shortsword", "metal_buckler_iron"],
        ("banded", "iron"),
        ["hedge_bow", "plain_arrow"],
        2,
    ),
    (
        15,
        "old_forest",
        ["longsword_iron", "metal_buckler_iron"],
        ("banded", "iron"),
        ["hedge_bow", "nail_arrow"],
        5,
    ),
    (
        28,
        "fen_and_riverbank",
        ["longsword_iron", "heater_iron"],
        ("mail", "iron"),
        ["ash_bow", "broadhead_arrow"],
        9,
    ),
    (
        35,
        "fen_and_riverbank",
        ["longsword_steel", "heater_iron"],
        ("plate", "iron"),
        ["backed_bow", "broadhead_arrow"],
        9,
    ),
    (
        42,
        "highland_crags",
        ["longsword_steel", "heater_steel"],
        ("mail", "steel"),
        ["hornbeam_bow", "broadhead_arrow"],
        9,
    ),
    (
        56,
        "deep_caves",
        ["longsword_folded_steel", "heater_steel"],
        ("plate", "steel"),
        ["curved_bow", "bodkin_arrow"],
        13,
    ),
    (
        70,
        "the_sunderings",
        ["longsword_folded_steel", "heater_folded_steel"],
        ("plate", "folded_steel"),
        ["yew_bow", "lantern_arrow"],
        19,
    ),
    (
        95,
        "the_sunderings",
        ["longsword_sky_steel", "heater_sky_steel"],
        ("plate", "sky_steel"),
        ["stillwood_bow", "star_arrow"],
        17,
    ),
];
/// The game's content, or none on the public files alone, which have no bows.
pub fn content() -> Option<Arc<Content>> {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|errors| panic!("{errors:?}"));
    let there = content.items.find("hedge_bow").is_some();
    there.then(|| Arc::new(content))
}

pub fn item(content: &Content, id: &str) -> ItemId {
    let found = content.items.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// The level of any skill the first way to make `id` asks for.
pub fn opens(content: &Content, id: &str) -> u32 {
    let item = item(content, id);
    let makes = content.actions.iter().map(|(_, def)| def);
    let makes = makes.filter(|def| def.outputs.iter().any(|o| o.item == item));
    let level = |req: &Req| match req {
        Req::Skill(_, level) => level.0 / Pts::SCALE,
        _ => 0,
    };
    let levels = makes.map(|def| def.requires.iter().map(level).max().unwrap_or(0));
    levels.min().unwrap_or(0)
}

/// A world made with `seed` for `who`: its skills, its armor worn, its sword
/// and shield in hand.
pub fn armed(content: &Arc<Content>, who: &Fighter, seed: u64) -> Sim {
    let &(level, _, hands, (weight, metal), _, _) = who;
    let mut sim = Sim::new(content.clone(), seed);
    sim.world.skills.fill(Pts::points(level));
    // What the characteristics have grown to by then, about.
    for points in &mut sim.world.chars {
        points.0 += Pts::points(level / 4).0;
    }
    sim.world.bank.slots = 900;
    let ql = Ql(level.clamp(15, 90) * Ql::SCALE);
    let pieces: &[&str] = match weight {
        "banded" => &["gloves", "boots", "cap", "sleeves", "leggings", "jacket"],
        "mail" => &["mitts", "boots", "coif", "sleeves", "leggings", "shirt"],
        _ => &["gauntlets", "boots", "helm", "arms", "legs", "breastplate"],
    };
    let armor = pieces.iter().map(|p| format!("{weight}_{p}_{metal}"));
    // At the lowest levels not all of it can be made yet.
    let armor = armor.filter(|id| opens(content, id) <= level + 5);
    for id in armor.chain(hands.map(str::to_owned)) {
        let thing = InstanceId(sim.world.next_instance);
        sim.world.grant(content, item(content, &id), 1, ql);
        let worn = sim.apply(&Command::Gear(GearCmd::Wear(thing)));
        assert!(worn.is_ok(), "{id}: {worn:?}");
    }
    sim
}
