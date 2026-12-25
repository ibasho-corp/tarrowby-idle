//! The first day of a new player who follows the guide, by the bots (tickets
//! 0603 and 0211): the beats of `docs/design/progression.md` §7, by the median
//! of a few worlds, with room for the bot's slow looks. `balance/targets.ron` has
//! the same for more of them.

use std::sync::Arc;

use rules::bots::{self, Persona};
use rules::units::Steps;

/// The worlds played.
const WORLDS: u64 = 9;

#[test]
fn the_beats_of_the_first_day_come_in_time() {
    let content = game::content_files::build(&game::game().bundle());
    let content = Arc::new(content.unwrap_or_else(|errors| panic!("{errors:?}")));
    if content.actions.find("raise_kiln_1").is_none() {
        // The public files have no kiln to build.
        return;
    }
    let newcomer = Persona {
        guide: game::shell::guide::lessons(&content),
        ..Persona::casual()
    };
    let day = [Steps::secs(86_400)];
    let reports = std::thread::scope(|scope| {
        let worlds = (0..WORLDS).map(|seed| {
            let (content, newcomer) = (&content, &newcomer);
            scope.spawn(move || bots::play(content, newcomer, seed, &day))
        });
        let worlds: Vec<_> = worlds.collect();
        let worlds = worlds.into_iter().map(std::thread::ScopedJoinHandle::join);
        let all = worlds.map(|w| w.unwrap_or_else(|_| panic!("a world failed")));
        all.collect::<Vec<_>>()
    });
    // At the screen, in minutes; the kiln and its load on the wall.
    for (mark, minutes, at_screen) in [
        ("got.lump_iron", 10, true),
        ("kill", 25, true),
        ("made_tool", 35, true),
        ("upgraded", 40, true),
        ("tool_ql.20", 75, true),
        ("built.kiln_1", 24 * 60, false),
        ("burnt", 24 * 60, false),
    ] {
        let mut at: Vec<u64> = reports
            .iter()
            .map(|r| {
                let beat = r.firsts.get(mark);
                beat.map_or(u64::MAX, |b| if at_screen { b.played.0 } else { b.wall.0 })
            })
            .collect();
        at.sort_unstable();
        let most = Steps::secs(minutes * 60).0;
        let seconds: Vec<u64> = at.iter().map(|t| t / Steps::PER_SECOND).collect();
        assert!(at[at.len() / 2] <= most, "{mark}: {seconds:?} seconds");
    }
    for r in &reports {
        assert!(!r.firsts.contains_key("stuck"), "a bot with nothing to do");
    }
}
