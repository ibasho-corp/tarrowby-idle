//! What a bow is worth (tickets 0328 and 0423): the kills an hour of a fight
//! opened with a good bow of the fighter's level against those of the same fight
//! without one, in armor of the level, the time its arrows take to make taken off.

use std::sync::Arc;

use rules::combat::FightCmd;
use rules::content::kinds::action::Req;
use rules::event::Discard;
use rules::gear::GearCmd;
use rules::settings::SettingCmd;
use rules::state::Rarity;
use rules::{Command, Content, InstanceId, ItemId, Pts, Ql, Sim};
use shuyi::core::TurnRules;

/// A fighter of each place: the level, the place, sword and shield, the armor's
/// weight and metal, the bow, the arrow and the seconds of work in one of these
/// (`--example worth`: with its shaft, feathers and head).
type Fighter = (
    u32,
    &'static str,
    [&'static str; 2],
    (&'static str, &'static str),
    [&'static str; 2],
    u64,
);
const FIGHTERS: [Fighter; 8] = [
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
/// The hours fought each way, each with its own seed.
const HOURS: u64 = 40;
const HOUR: u64 = 3_600;
/// More arrows than an hour shoots.
const ARROWS: u64 = 10_000;

/// The game's content, or none on the public files alone, which have no bows.
fn content() -> Option<Arc<Content>> {
    let content = game::content_files::build(&game::game().bundle());
    let content = content.unwrap_or_else(|errors| panic!("{errors:?}"));
    let there = content.items.find("hedge_bow").is_some();
    there.then(|| Arc::new(content))
}

fn item(content: &Content, id: &str) -> ItemId {
    let found = content.items.find(id);
    found.unwrap_or_else(|| panic!("no {id}")).0
}

/// The level of any skill the first way to make `id` asks for.
fn opens(content: &Content, id: &str) -> u32 {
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

/// The kills of an hour's fight as `who`, and the arrows it used up.
fn hour(content: &Arc<Content>, who: &Fighter, seed: u64, with_bow: bool) -> (u64, u64) {
    let &(level, place, hands, (weight, metal), [bow, arrow], _) = who;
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
    sim.world.grant(content, item(content, bow), 1, ql);
    let arrow = item(content, arrow);
    sim.world.bank.put(arrow, Rarity::Common, ARROWS, ql);
    let (area, _) = content
        .areas
        .find(place)
        .unwrap_or_else(|| panic!("no {place}"));
    let engage = FightCmd::Engage {
        area,
        creature: None,
    };
    for command in [
        Command::Setting(SettingCmd::Bow(with_bow)),
        Command::Fight(engage),
    ] {
        sim.apply(&command)
            .unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
    }
    // Counted in the state: a long time passed tells only its first events.
    let passed = sim.apply_to(&Command::Advance { steps: 60 * 3_600 }, &mut Discard);
    assert_eq!(passed, Ok(()));
    let left = sim.world.bank.stacks_of(arrow).map(|(_, s)| s.count);
    (sim.world.stats.kills, ARROWS - left.sum::<u64>())
}

/// About 10 to 30% more at every level, over many hours. One level's figure is
/// still some points off by luck, so each has a wider band than their average.
#[test]
fn a_good_bow_is_worth_ten_to_thirty_percent_more_kills_at_every_level() {
    let Some(content) = content() else {
        return;
    };
    let share = |who: &Fighter| {
        assert!(opens(&content, who.4[0]) <= who.0.max(10), "{}", who.4[0]);
        let of = |with_bow| {
            let hours = (0..HOURS).map(|seed| hour(&content, who, seed, with_bow));
            hours.fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1))
        };
        let ((plain, _), (shot, arrows)) = (of(false), of(true));
        // The kills an hour, fought or making arrows, in percent of those without.
        let seconds = HOURS * HOUR + arrows * who.5;
        (who.0, shot * HOURS * HOUR * 100 / seconds / plain)
    };
    let all: Vec<(u32, u64)> = std::thread::scope(|scope| {
        let each: Vec<_> = FIGHTERS
            .iter()
            .map(|who| scope.spawn(|| share(who)))
            .collect();
        let each = each.into_iter().map(std::thread::ScopedJoinHandle::join);
        each.map(|one| one.unwrap_or_else(|_| panic!("a level failed")))
            .collect()
    });
    let mean = all.iter().map(|(_, share)| share).sum::<u64>() / FIGHTERS.len() as u64;
    assert!((112..=128).contains(&mean), "{mean}: {all:?}");
    for (level, share) in &all {
        assert!((103..=140).contains(share), "level {level}: {all:?}");
    }
}
