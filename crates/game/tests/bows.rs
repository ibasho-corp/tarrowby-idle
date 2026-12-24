//! What a bow (tickets 0328 and 0423) and focus (0396) are worth. A bow: the
//! kills an hour of a fight opened with a good bow of the level against those of
//! the same fight without one, the time its arrows take to make taken off.

use std::sync::Arc;

use fighter::{FIGHTERS, Fighter, armed, content, item, opens};
use rules::combat::FightCmd;
use rules::event::Discard;
use rules::settings::SettingCmd;
use rules::state::Rarity;
use rules::{Command, Content, Mult, Pts, Ql};
use shuyi::core::TurnRules;

mod fighter;

/// The hours fought each way, each with its own seed: with 40 a level's figure
/// was up to four points off by luck.
const HOURS: u64 = 200;
const HOUR: u64 = 3_600;
/// More arrows than an hour shoots.
const ARROWS: u64 = 10_000;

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
    let &(level, place, _, _, [bow, arrow], _) = who;
    let mut sim = armed(content, who, seed);
    let ql = Ql(level.clamp(15, 90) * Ql::SCALE);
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

/// `who` with the longsword of its table, with a light weapon of the same metal,
/// and with one for both hands (its shield is put down for it).
fn arms(who: &Fighter) -> [Fighter; 3] {
    let [sword, shield] = who.2;
    let metal = sword.strip_prefix("longsword_").unwrap_or("iron");
    let of = |kind: &str| -> &'static str { format!("{kind}_{metal}").leak() };
    [
        [sword, shield],
        [of("dagger"), shield],
        [shield, of("greatsword")],
    ]
    .map(|hands| (who.0, who.1, hands, who.3, who.4, who.5))
}

/// About 10 to 30% more at every level and with every kind of weapon, over many
/// hours. One figure is still some points off by luck, so each has a wider band
/// than their average; the least is at level 5
/// (7 to 14% over 600 hours).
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
        shot.kills * HOURS * HOUR * 100 / seconds / plain.kills
    };
    let all = of_each(|who| (who.0, arms(who).map(|armed| share(&armed))));
    let shares = all.iter().flat_map(|(_, shares)| shares);
    let mean = shares.clone().sum::<u64>() / shares.clone().count() as u64;
    assert!((112..=128).contains(&mean), "{mean}: {all:?}");
    assert!(shares.clone().all(|s| (105..=140).contains(s)), "{all:?}");
}
