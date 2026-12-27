//! More work at the bench: a bowl, a loom, a tub, a knife on the thing
//! itself, stones in a row. The focus is the tray's middle.

use super::{Set, What, at};
use crate::skin::Ink;

/// The top of what things stand on, and how far over it a thing's middle is.
const TOP: i32 = 12;
const LIES: i32 = 7;

/// Something drops in a bowl, and a spoon goes round in it.
pub fn mix(set: &mut Set<'_>) {
    const PLOP: i32 = 18;
    const LEANS: [&str; 5] = ["spoon.0", "spoon.12", "spoon.24", "spoon.36", "spoon.48"];
    const ACROSS: [i32; 12] = [0, 4, 8, 9, 8, 4, 0, -4, -8, -9, -8, -4];
    let mouth = -3;
    set.prop("board", 0, TOP);
    set.prop("bowl.back", 0, mouth);
    let goes_in = set.taken(set.turn);
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, mouth + 7);
        set.icon(goes_in, 0, y).shown[3] = mouth + 3;
    } else {
        // What is in it, turning.
        for n in 0..9 {
            let step = at(set.t / 4 + n * 4, 12);
            let (x, y) = (ACROSS[step] * (4 + n % 3) / 6, ACROSS[(step + 3) % 12] / 4);
            set.add(What::Crumb(goes_in, n), x, mouth + y);
        }
    }
    if set.in_(24, 116) {
        let step = at((set.t - 28).max(0) / 4, 12);
        let (x, y) = (ACROSS[step], ACROSS[(step + 3) % 12] / 5);
        let y = mouth + y - set.go(24, 30, 26, 0).max(set.go(108, 116, 0, 26));
        set.prop(LEANS[at((x + 10) / 4, 5)], x, y).shown[3] = mouth + 3;
    }
    set.prop("bowl.front", 0, mouth);
}

/// A shuttle goes to and fro between the threads, and the cloth grows under
/// it.
pub fn weave(set: &mut Set<'_>) {
    const PASS: i32 = 24;
    const PASSES: i32 = 4;
    const FOOT: i32 = 15;
    set.prop("loom", 0, 0);
    let made = (set.t / PASS).min(PASSES);
    // At the end it is wound on, and there is room again.
    let high = 9 + made * 2 - set.go(PASS * PASSES, 110, 0, PASSES * 2);
    let top = FOOT - high;
    for up in 0..high {
        let ink = if (up + set.t / PASS / PASSES) % 2 == 0 {
            Ink::Parchment
        } else {
            Ink::Vellum
        };
        set.dot(ink, 0, FOOT - up, 30, 1);
    }
    let n = set.t / PASS;
    if n < PASSES {
        let from = n * PASS;
        let side = if n % 2 == 0 { -1 } else { 1 };
        let x = set.go(from, from + PASS - 4, 13 * side, -13 * side);
        // Its thread lies behind it.
        let (a, b) = (x.min(13 * side), x.max(13 * side));
        set.dot(
            Ink::Parchment,
            i32::midpoint(a, b),
            top - 1,
            (b - a).max(1),
            1,
        );
        set.prop("shuttle", x, top - 2);
    } else {
        set.prop("shuttle", -13, top - 2);
    }
}

/// A thing goes down into a tub and comes up dripping, three times.
pub fn dip(set: &mut Set<'_>) {
    const DIPS: [i32; 3] = [14, 46, 78];
    let mouth = 3;
    let down: i32 = DIPS
        .iter()
        .map(|&d| set.fall(d, d + 8, 0, 21) - set.go(d + 12, d + 24, 0, 21))
        .sum();
    let away = set.go(0, 12, 46, 0) + set.fall(106, 119, 0, 46);
    let y = -13 + down;
    set.prop("tub.back", 0, mouth);
    // Candles are not lit yet: their wicks hang from a rod.
    let dipped = if set.work.makes == "item.candle" {
        set.prop("tapers", away, y + 4)
    } else {
        set.icon(set.work.makes, away, y)
    };
    dipped.shown[3] = mouth + 3;
    for d in DIPS {
        set.splash([Ink::HeatTip, Ink::Vellum], d + 6, (0, mouth));
        for n in 0..3 {
            let age = set.t - d - 22 - n * 3;
            if (0..9).contains(&age) {
                let y = set.fall(d + 22 + n * 3, d + 31 + n * 3, -4, mouth);
                set.dot(Ink::HeatTip, n * 4 - 4, y, 1, 2);
            }
        }
    }
    set.prop("tub.front", 0, mouth);
}

/// A blade goes over the thing itself, bits of it coming off.
pub fn scrape(set: &mut Set<'_>) {
    const PASSES: [i32; 2] = [10, 54];
    set.prop("board", 0, TOP);
    let id = set.work.makes;
    let y = TOP - LIES;
    set.icon(id, 0, y);
    let from = PASSES[usize::from(set.t >= 48)];
    let x = set.go(from, from + 24, -9, 9) - set.go(from + 26, from + 42, 0, 18);
    let up = set.arc(from + 24, from + 42, 8);
    // check-text: not player text, the tools' icon ids
    let icon = set.work.tool.unwrap_or("item.carving_knife");
    let pose = if icon.contains("knife") { 12 } else { 0 };
    for from in PASSES {
        for n in 0..5 {
            let age = set.t - from - 4 - n * 4;
            if (0..26).contains(&age) {
                let at_x = -6 + n * 3 + age / 4;
                let y = y - 6 - age / 2 + age * age / 18;
                if n % 2 == 0 {
                    set.prop("curl.1", at_x, y);
                } else {
                    set.add(What::Crumb(id, n), at_x, y);
                }
            }
        }
    }
    set.add(What::Tool(icon, "", pose), x, y - 4 - up);
}

/// A stone comes down in its place in the row, three knocks set it, and the
/// row moves on.
pub fn wall(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [38, 58, 78];
    const LAND: i32 = 20;
    const WIDE: i32 = 15;
    let stone = set.taken(0);
    set.prop("board", 0, TOP);
    let slide = set.go(92, 109, 0, -WIDE);
    let y = TOP - LIES;
    for n in 1..3 {
        set.icon(stone, slide - n * WIDE, y);
    }
    let sunk = i32::try_from(HITS.iter().filter(|&&hit| set.t >= hit).count()).unwrap_or(0);
    let fall = set.fall(0, LAND, -34, y - 3) + sunk;
    // The mortar it is set in.
    set.dot(Ink::Parchment, slide - WIDE / 2, y + 1, 2, 10);
    set.icon(stone, slide, fall);
    let ((dx, dy), pose) = super::bench::swung(set, HITS);
    set.tool("item.hammer", "", pose, (dx, y - 9 + dy + sunk));
    for hit in HITS {
        set.splash([Ink::Iron, Ink::Vellum], hit, (0, y - 7));
    }
}

/// A remedy comes down on what hurts, is held there a moment and goes away;
/// it is better. Once, and nothing slides over it: a hand, an arm or a leg
/// that is rubbed looks rude.
pub fn treat(set: &mut Set<'_>) {
    const ON: i32 = 32;
    const OFF: i32 = 62;
    set.prop("board", 0, TOP);
    let lies = TOP - LIES;
    set.icon(set.work.makes, 0, lies);
    let remedy = set.taken(set.turn);
    let away = set.go(4, ON, 40, 0) + set.go(OFF, 84, 0, 40);
    // Just over it, so that both are seen.
    set.icon(remedy, 4 + away / 3, lies - 11 - away);
    for (n, (x, up)) in (0..).zip([(-7, 5), (0, 9), (7, 4)]) {
        set.glint(OFF + 6 + n * 10, (x, lies - up));
    }
}
