//! How long the Almanac's pages take to make (ticket 0754): in a file of its own, for
//! cargo runs those one after another and what runs beside it would be timed too.

use std::time::{Duration, Instant};

use game::fmt::Fmt;
use game::pages::almanac::{Almanac, Entry};
use game::text::Text;

#[path = "almanac/worlds.rs"]
mod worlds;

use worlds::{game, learned};

/// How long `run` takes: the least of several runs, more of them while it is
/// over `most`, for what else the machine does is no fault of it.
fn quickest(most: Duration, mut run: impl FnMut()) -> Duration {
    let mut least = Duration::MAX;
    for n in 0..60 {
        let start = Instant::now();
        run();
        least = least.min(start.elapsed());
        if n >= 3 && least < most {
            break;
        }
    }
    least
}

#[test]
fn it_is_quick() {
    let ctx = game();
    let content = &ctx.game.own;
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let (start, page) = (Duration::from_millis(10), Duration::from_millis(1));
    let index = quickest(start, || drop(Almanac::of(content)));
    let almanac = Almanac::of(content);
    let sim = learned(content);
    let mut slow = (Duration::ZERO, String::new());
    for entry in almanac.entries().filter(|e| matches!(e, Entry::Item(_))) {
        let mut name = String::new();
        let time = quickest(page, || {
            let own = almanac.page(&sim, entry, &text, &fmt);
            name = own.map_or_default(|p| p.name);
        });
        slow = slow.max((time, name));
    }
    assert!(index < start, "{index:?}");
    assert!(slow.0 < page, "{slow:?}");
}
