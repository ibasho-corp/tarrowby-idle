//! Work on the roads (ticket 0227): a load tipped and patted flat, a stone
//! set and knocked level, and stone broken in the yard. The focus is where
//! the load falls; the ground is a little under it.

use super::bench::swung;
use super::{SPADE, Set, What, at};
use crate::skin::Ink;

/// The top of the ground.
const GROUND: i32 = 12;
/// How far from one crumb of the road to the next.
const STEP: i32 = 7;

/// The road's bed, laid up to the focus with crumbs of what goes in.
fn bed(set: &mut Set<'_>, laid: i32) {
    set.dot(Ink::Shade, 0, GROUND + 3, 96, 6);
    set.dot(Ink::Heat4, 0, GROUND + 6, 96, 2);
    for n in 0..13 {
        let x = -44 + n * STEP;
        if x <= laid {
            for (k, dy) in [(0, 1), (1, 3)] {
                let id = set.taken(usize::try_from(n + k).unwrap_or(0));
                set.add(What::Crumb(id, n + k), x + k * 3, GROUND + dy);
            }
        }
    }
}

/// Laying: with a shovel the load is tipped and patted; with a hammer a stone
/// is set and knocked level.
pub fn lay(set: &mut Set<'_>) {
    const TIP: i32 = 26;
    const DOWN: i32 = 42;
    const PATS: [i32; 2] = [62, 82];
    // check-text: not player text, the tools' icon ids
    if set.work.tool.is_some_and(|tool| tool.contains("hammer")) {
        return set_stone(set);
    }
    let laid = if set.t < DOWN { -8 } else { 6 };
    bed(set, laid);
    let x = set.go(0, 22, -40, -12) + set.go(92, 109, 0, -28);
    let turn = set.go(TIP, TIP + 10, 5, 7) - set.go(46, 54, 0, 2);
    let pat =
        |set: &Set<'_>, hit: i32| set.fall(hit - 6, hit, 0, 9) - set.go(hit + 3, hit + 12, 0, 9);
    let y = -6 + PATS.iter().map(|&hit| pat(set, hit)).sum::<i32>();
    set.tool("item.shovel", "", SPADE[at(turn, 8)], (x, y));
    let load = set.taken(set.turn);
    if set.t < TIP {
        set.icon(load, x + 8, y - 4);
    } else if set.t < DOWN {
        let y = set.fall(TIP, DOWN, -10, GROUND + 2);
        set.icon(load, x + 9, y).shown[3] = GROUND + 1;
    }
    set.burst(load, DOWN, (0, GROUND), GROUND + 4);
    for hit in PATS {
        set.splash([Ink::Tan, Ink::Parchment], hit, (0, GROUND - 1));
    }
}

/// A stone comes down in its place, three knocks set it, and the road moves
/// on by its width.
fn set_stone(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [38, 58, 78];
    const LAND: i32 = 20;
    const WIDE: i32 = 15;
    bed(set, -6);
    let slide = set.go(92, 109, 0, -WIDE);
    let stone = set.taken(0);
    let top = GROUND - 4;
    for n in 1..4 {
        set.icon(stone, slide - n * WIDE, top);
    }
    let sunk = i32::try_from(HITS.iter().filter(|&&hit| set.t >= hit).count()).unwrap_or(0);
    let y = set.fall(0, LAND, -34, top - 3) + sunk;
    set.icon(stone, slide, y);
    let ((dx, dy), pose) = swung(set, HITS);
    set.tool("item.hammer", "", pose, (dx, top - 10 + dy));
    for hit in HITS {
        set.splash([Ink::Iron, Ink::Vellum], hit, (0, top - 6));
    }
}

/// The yard: a hammer breaks a stone, chips fly, and there is what it makes.
pub fn break_stone(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [26, 46, 66];
    const TOP: i32 = 12;
    set.prop("board", 0, TOP);
    let whole = set.t < HITS[2];
    let y = TOP - 9;
    if whole {
        let y = set.fall(0, 14, -36, y);
        set.icon(set.taken(0), 0, y);
    } else {
        let hop = set.arc(HITS[2], HITS[2] + 14, 4);
        let gone = set.fall(88, 100, 0, 44);
        set.icon(set.work.makes, 0, y - hop + gone);
    }
    let ((dx, dy), pose) = swung(set, HITS);
    set.tool("item.hammer", "", pose, (dx, y - 8 + dy));
    for hit in HITS {
        set.splash([Ink::Iron, Ink::Vellum], hit, (0, y - 4));
        set.burst(set.taken(0), hit, (0, y), TOP + 6);
    }
}
