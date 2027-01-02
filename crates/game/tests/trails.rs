//! The trails of Tracking (ticket 0784), on the game's own files: how long each trail
//! takes (ticket 0790), and what the Tracking page (ticket 0785) shows of them.

use std::sync::Arc;

use game::content_files;
use game::pages::cards::{self, CardView, CardsView, click};
use game::pages::trails::TrailCard;
use game::pages::{ends, source};
use game::shell::intent::PageRef;
use game::shell::state::UiState;
use game::text::Text;
use game::view::sidebar::{Standing, standing_of};
use rules::rarity::sure::is_sure;
use rules::state::Until;
use rules::trail::{forecast, found};
use rules::{ActionId, Command, Content, Pts, Sim, Steps};
use shuyi::core::TurnRules;

#[allow(dead_code)]
mod earnings;

/// The levels the trails open at, from the easiest up.
const LEVELS: [u32; 9] = [1, 12, 24, 36, 48, 60, 72, 84, 92];

fn mean(all: &[u64]) -> u64 {
    all.iter().sum::<u64>() / u64::try_from(all.len()).unwrap_or(u64::MAX)
}

/// A new game, and its trails from the easiest up; none on the public files.
fn trails() -> Option<(Sim, Vec<ActionId>)> {
    let content = content_files::build(&game::game().bundle());
    let content: Arc<Content> = Arc::new(content.unwrap_or_else(|e| panic!("{e:?}")));
    let all = content.actions.iter().filter(|(_, d)| d.trail.is_some());
    let mut all: Vec<_> = all.map(|(id, d)| (d.difficulty, id)).collect();
    all.sort_unstable();
    let all: Vec<ActionId> = all.into_iter().map(|(_, id)| id).collect();
    (!all.is_empty()).then(|| (Sim::new(content, 1), all))
}

/// The minutes each of the first `ends` of `trail` takes one who begins it at level
/// `level` and learns on the way.
fn minutes(sim: &Sim, trail: ActionId, level: u32, ends: u32) -> Vec<u64> {
    let mut sim = sim.clone();
    let skill = sim.content.actions.get(trail).skill;
    sim.world.skills[usize::from(skill.0)] = Pts::points(level);
    let follow = Command::Start {
        action: trail,
        target: None,
        until: Until::Forever,
    };
    let run = |sim: &mut Sim, command: &Command| {
        let ran = sim.apply(command);
        ran.unwrap_or_else(|why| panic!("{command:?}: {why:?}"));
    };
    run(&mut sim, &follow);
    let minute = u32::try_from(Steps::secs(60).0).unwrap_or(1);
    let mut took = Vec::new();
    for end in 1..=ends {
        let mut minutes = 0;
        while found(&sim.world, trail) < end {
            run(&mut sim, &Command::Advance { steps: minute });
            minutes += 1;
            assert!(minutes < 6_000, "no end to the trail");
        }
        took.push(minutes);
    }
    took
}

#[test]
fn an_ordinary_trail_takes_twenty_to_forty_minutes_from_the_level_it_opens_at() {
    let Some((sim, all)) = trails() else {
        return;
    };
    assert_eq!(all.len(), LEVELS.len());
    for (level, trail) in LEVELS.into_iter().zip(all).take(8) {
        let took = mean(&minutes(&sim, trail, level, 12));
        assert!((20..=40).contains(&took), "level {level}: {took} minutes");
        let (_, hide, count) = sim.content.actions.get(trail).trail.unwrap();
        assert!(!is_sure(&sim.content, hide) && count > 1);
    }
}

/// `--example worth -- trails` prints what this holds.
#[test]
fn the_best_trail_pays_as_gathering_does_and_no_trail_beats_the_hunt() {
    let Some((sim, _)) = trails() else {
        return;
    };
    for level in LEVELS.into_iter().take(8).flat_map(|at| [at, at + 8]) {
        let all = earnings::trail::trails(&sim.content, level);
        let best = all.iter().max_by(|a, b| a.worked.total_cmp(&b.worked));
        let best = best.unwrap_or_else(|| panic!("no trail at {level}"));
        let share = best.worked / best.middle();
        // About half to all of what the middle one of the other gathering skills pays.
        assert!(
            (0.45..=1.02).contains(&share),
            "{} at {level}: {share}",
            best.id
        );
        // No corpse is cut up at level 1.
        for trail in all.iter().filter(|_| level > 1) {
            let (hides, hunt) = (trail.hides, trail.best_hunt);
            assert!(hides <= hunt, "{} at {level}: {hides} to {hunt}", trail.id);
            let (animal, hunt) = &trail.hunt;
            let near = level <= trail.opens + 8;
            assert!(
                !near || hides <= *hunt,
                "{} at {level}: {animal} {hunt}",
                trail.id
            );
        }
    }
}

#[test]
fn a_prime_hide_takes_about_eight_hours_on_the_last_trail_alone() {
    let Some((sim, all)) = trails() else {
        return;
    };
    let ends = |&t: &ActionId| {
        sim.content
            .actions
            .get(t)
            .trail
            .map(|t| is_sure(&sim.content, t.1))
    };
    let sure: Vec<bool> = all.iter().filter_map(ends).collect();
    assert_eq!(sure.iter().filter(|s| **s).count(), 1);
    assert_eq!(sure.last(), Some(&true));
    let [early, late] = [92, 99].map(|level| mean(&minutes(&sim, all[8], level, 4)));
    assert!((430..=530).contains(&early), "{early} minutes at 92");
    assert!((370..early).contains(&late), "{late} minutes at 99");
}

#[test]
fn the_time_left_is_close_to_what_the_trail_takes() {
    let Some((sim, all)) = trails() else {
        return;
    };
    for (level, trail) in [(1, all[0]), (20, all[1]), (50, all[4]), (99, all[8])] {
        let (signs, ..) = sim.content.actions.get(trail).trail.unwrap();
        for had in [0, signs / 2] {
            // A short trail is as long as its luck: many of them tell.
            let games = (0..20).map(|seed| {
                let mut sim = Sim::new(sim.content.clone(), seed);
                let skill = sim.content.actions.get(trail).skill;
                sim.world.skills[usize::from(skill.0)] = Pts::points(level);
                sim.world.trails.signs.insert(trail, had);
                sim
            });
            let games: Vec<Sim> = games.collect();
            let plan = games[0]
                .plan(trail, None)
                .unwrap_or_else(|e| panic!("{e:?}"));
            let says = forecast(&games[0], &plan) / Steps::secs(60).0;
            let took: Vec<u64> = games
                .iter()
                .map(|sim| minutes(sim, trail, level, 1)[0])
                .collect();
            let took = mean(&took);
            let off = says.abs_diff(took) * 100 / took;
            assert!(off <= 15, "level {level}: {says} for {took} minutes");
        }
    }
}

/// Starts `trail` in `sim`'s world.
fn follow(sim: &mut Sim, action: ActionId) {
    let start = Command::Start {
        action,
        target: None,
        until: Until::Forever,
    };
    sim.apply(&start).unwrap_or_else(|e| panic!("{e:?}"));
}

/// The cards of the Tracking page in `sim`'s world.
fn page(sim: &Sim) -> CardsView {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let ui = UiState::on(PageRef::Page("tracking".to_owned()));
    cards::build(sim, &ui, &Text::over(&ctx, &sim.content.text))
}

/// What the card of a trail says of it.
fn trail(card: &CardView) -> &TrailCard {
    let trail = card.trail.as_ref();
    trail.unwrap_or_else(|| panic!("{} is no trail", card.action))
}

#[test]
fn a_new_player_has_one_trail_open_and_sees_the_others_locked() {
    let Some((sim, all)) = trails() else {
        return;
    };
    let (_, def) = sim.content.pages.find("tracking").unwrap();
    assert_eq!(standing_of(&sim, def), Standing::Open);
    let view = page(&sim);
    let ids: Vec<u16> = view.cards.iter().map(|c| c.id).collect();
    assert_eq!(ids, all.iter().map(|a| a.0).collect::<Vec<_>>());
    let boar = &view.cards[0];
    assert_eq!(boar.locked, None);
    assert!(boar.new && !boar.active);
    assert_eq!(boar.name, "Acorn boar trail");
    let its = trail(boar);
    assert_eq!(
        (its.text.as_str(), its.level.as_str()),
        (format!("Signs 0 / {}", its.signs.1).as_str(), "Level 1")
    );
    assert_eq!(its.found, None);
    assert!(its.hide.book.is_some(), "the hide leads to its page");
    // The hides first, then the small finds with their chances.
    let (signs, _, count) = sim.content.actions.get(all[0]).trail.unwrap();
    let end = (format!("{count} × Hide"), format!("{signs} signs"));
    let finds = &boar.plan.finds;
    assert_eq!((finds[0].name.clone(), finds[0].chance.clone()), end);
    assert_eq!(view.cards[8].name, "Champion stag trail");
    assert_eq!(view.cards[8].plan.finds[0].name, "Prime hide");
    assert!(finds.len() > 1);
    assert!(finds[1..].iter().all(|f| f.chance.ends_with('%')));
    for (n, level) in LEVELS.into_iter().enumerate().skip(1) {
        let why = format!("Needs Tracking {level}");
        assert_eq!(view.cards[n].locked, Some(why));
        assert_eq!(trail(&view.cards[n]).left, "", "no time is worked out");
        assert_eq!(click(&view, n), []);
    }
}

#[test]
fn a_trail_left_keeps_its_signs_on_its_card() {
    let Some((mut sim, all)) = trails() else {
        return;
    };
    sim.world.skills.fill(Pts::points(50));
    follow(&mut sim, all[0]);
    let fresh = page(&sim);
    sim.apply(&Command::Advance { steps: 36_000 }).unwrap();
    let view = page(&sim);
    let (had, of) = trail(&view.cards[0]).signs;
    assert!(had > 5 && had < of, "{had}");
    assert!(view.cards[0].active);
    assert_ne!(trail(&view.cards[0]).left, trail(&fresh.cards[0]).left);
    follow(&mut sim, all[1]);
    sim.apply(&Command::Advance { steps: 36_000 }).unwrap();
    let view = page(&sim);
    assert!(!view.cards[0].active && view.cards[1].active);
    assert_eq!(trail(&view.cards[0]).text, format!("Signs {had} / {of}"));
    assert!(trail(&view.cards[1]).signs.0 > 0);
}

#[test]
fn a_trail_done_begins_again_and_is_counted() {
    let Some((mut sim, all)) = trails() else {
        return;
    };
    sim.world.skills.fill(Pts::points(50));
    let steps = u64::from(sim.plan(all[0], None).unwrap().steps);
    let (signs, ..) = sim.content.actions.get(all[0]).trail.unwrap();
    sim.world.trails.signs.insert(all[0], signs - 1);
    let minutes = trail(&page(&sim).cards[0]).left.clone();
    assert!(!minutes.contains('h'), "one sign is left: {minutes}");
    follow(&mut sim, all[0]);
    while found(&sim.world, all[0]) == 0 {
        let steps = u32::try_from(steps).unwrap();
        sim.apply(&Command::Advance { steps }).unwrap();
    }
    let view = page(&sim);
    let its = trail(&view.cards[0]);
    assert!(view.cards[0].active);
    assert!(its.signs.0 < 5, "{}", its.text);
    assert_eq!(its.found.as_deref(), Some("Trails finished: 1"));
}

#[test]
fn work_that_ends_says_it_goes_back_to_a_trail_and_the_hide_leads_to_it() {
    let Some((mut sim, all)) = trails() else {
        return;
    };
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = sim.content.clone();
    let text = Text::over(&ctx, &content.text);
    let (hide, _) = content.items.find("prime_hide").unwrap();
    let place = source::source(&sim, &[hide]).unwrap_or_else(|| panic!("no way to a hide"));
    assert_eq!(place.page, "tracking");
    // Ordinary hides come from the hunt first.
    let (plain, _) = content.items.find("hide").unwrap();
    let place = source::source(&sim, &[plain]).unwrap_or_else(|| panic!("no way to a hide"));
    assert_ne!(place.page, "tracking");
    follow(&mut sim, all[0]);
    let (saw, _) = content.actions.find("saw_plank_birch").unwrap();
    let then = ends::then(&sim, Some((saw, Until::Forever)), &text);
    assert_eq!(then.as_deref(), Some("Then back to: Acorn boar trail"));
}

/// Most tries of a trail bring nothing, so a lucky moment would be lost there: it waits for
/// other work, as it does while a vein is searched for.
#[test]
fn a_lucky_moment_waits_until_the_trail_is_left() {
    let Some((mut sim, all)) = trails() else {
        return;
    };
    sim.world.skills.fill(Pts::points(99));
    for trail in all {
        follow(&mut sim, trail);
        let before = sim.world.rarity.clone();
        // Longer than any wait.
        sim.apply(&Command::Advance {
            steps: 10 * 216_000,
        })
        .unwrap();
        assert!(found(&sim.world, trail) > 0);
        assert_eq!(sim.world.rarity, before);
        assert!(sim.world.finds.is_empty());
    }
}
