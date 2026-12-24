//! What a bow (tickets 0328 and 0423) and focus (0396) are worth. A bow: the kills an hour of a fight
//! opened with a good bow of the fighter's level against those of the same fight
//! without one, in armor of the level, the time its arrows take to make taken off.

use std::sync::Arc;

use rules::combat::FightCmd;
use rules::content::kinds::action::Req;
use rules::event::Discard;
use rules::gear::GearCmd;
use rules::settings::SettingCmd;
use rules::state::Rarity;
use rules::{Command, Content, InstanceId, ItemId, Mult, Pts, Ql, Sim};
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
/// The hours fought each way, each with its own seed: with 40 a level's figure
/// was up to four points off by luck.
const HOURS: u64 = 200;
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

/// What an hour's fight came to.
#[derive(Clone, Copy, Default)]
struct Hour {
    kills: u64,
    arrows: u64,
    /// What Fighting gained.
    learned: u64,
}

impl std::iter::Sum for Hour {
    fn sum<I: Iterator<Item = Hour>>(hours: I) -> Hour {
        hours.fold(Hour::default(), |sum, one| Hour {
            kills: sum.kills + one.kills,
            arrows: sum.arrows + one.arrows,
            learned: sum.learned + one.learned,
        })
    }
}

/// An hour's fight as `who`.
fn hour(content: &Arc<Content>, who: &Fighter, seed: u64, with_bow: bool) -> Hour {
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
    let fighting = content.tuning.combat.fighting.map(|s| sim.world.skill(s).0);
    Hour {
        kills: sim.world.stats.kills,
        arrows: ARROWS - left.sum::<u64>(),
        learned: u64::from(fighting.unwrap_or(0) - Pts::points(level).0),
    }
}

/// `share` of every fighter, side by side.
fn of_each<T: Send>(share: impl Fn(&'static Fighter) -> T + Sync) -> Vec<T> {
    let share = &share;
    std::thread::scope(|scope| {
        let each = FIGHTERS.iter().map(|who| scope.spawn(move || share(who)));
        let each: Vec<_> = each.collect();
        let each = each.into_iter().map(std::thread::ScopedJoinHandle::join);
        each.map(|one| one.unwrap_or_else(|_| panic!("a level failed")))
            .collect()
    })
}

/// Focus fells more of what the fighter meets, most of what lives long, and
/// teaches as much an hour as without it.
#[test]
fn focus_fells_more_and_teaches_as_much() {
    let Some(content) = content() else {
        return;
    };
    let mut without = (*content).clone();
    without.tuning.combat.focus = (0, Mult::ZERO);
    let without = Arc::new(without);
    let all = of_each(|who| {
        let of = |content| {
            (0..HOURS)
                .map(|seed| hour(content, who, seed, false))
                .sum::<Hour>()
        };
        let (with, without) = (of(&content), of(&without));
        let percent = |a: u64, b: u64| a * 100 / b.max(1);
        let kills = percent(with.kills, without.kills);
        (who.0, kills, percent(with.learned, without.learned))
    });
    let mean = all.iter().map(|(_, kills, _)| kills).sum::<u64>() / FIGHTERS.len() as u64;
    assert!((105..=125).contains(&mean), "{mean}: {all:?}");
    for (level, kills, learned) in &all {
        assert!((97..=145).contains(kills), "level {level}: {all:?}");
        assert!((92..=108).contains(learned), "level {level}: {all:?}");
    }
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
            hours.sum::<Hour>()
        };
        let (plain, shot) = (of(false), of(true));
        // The kills an hour, fought or making arrows, in percent of those without.
        let seconds = HOURS * HOUR + shot.arrows * who.5;
        (
            who.0,
            shot.kills * HOURS * HOUR * 100 / seconds / plain.kills,
        )
    };
    let all = of_each(share);
    let mean = all.iter().map(|(_, share)| share).sum::<u64>() / FIGHTERS.len() as u64;
    assert!((112..=128).contains(&mean), "{mean}: {all:?}");
    for (level, share) in &all {
        assert!((103..=140).contains(share), "level {level}: {all:?}");
    }
}
