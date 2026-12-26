//! Work at a tree, and the pickaxe at its rock: the tool alone, its edge on
//! the mark of the card's picture, which is the focus.

use super::{Set, What, at};
use crate::skin::Ink;
use crate::skin::glyph::live::{BLOW, FALL};

const SPRAY: [Ink; 2] = [Ink::Vellum, Ink::Tan];

/// A tool that turns round the foot of its handle: where its edge is from
/// its mark at each of the five angles it is drawn at.
type Swing = [(i32, i32, i32); 5];

const AXE: Swing = [
    (0, 0, 0),
    (15, -6, -6),
    (30, -14, -11),
    (45, -23, -14),
    (60, -32, -14),
];
const PICK: Swing = [
    (0, 0, 0),
    (15, -7, -3),
    (30, -14, -4),
    (45, -21, -4),
    (60, -28, -1),
];

/// Raises the tool slowly, brings it down fast and leaves it there a little.
/// It lands when the place is jolted ([`BLOW`]).
fn blow(set: &mut Set<'_>, other: &'static str, swing: Swing) -> i32 {
    let hit = i32::try_from(BLOW).unwrap_or(0);
    let falls = hit - i32::try_from(FALL).unwrap_or(0);
    let raised = if set.t < falls {
        set.go(2, falls - 4, 0, 4)
    } else {
        set.fall(falls, hit, 4, 0)
    };
    let (pose, x, y) = swing[at(raised, 5)];
    set.tool(other, "", pose, (x, y));
    hit
}

/// Felling: the hatchet swings into the side of the trunk, chips flying out
/// of the cut.
pub fn fell(set: &mut Set<'_>) {
    // The cut it has made already.
    for (y, w) in [(-1, 3), (0, 5), (1, 3)] {
        set.dot(Ink::Vellum, w / 2, y, w, 1);
    }
    let hit = blow(set, "item.hatchet", AXE);
    set.splash(SPRAY, hit, (0, 0));
    set.splash(SPRAY, hit + 2, (-2, 2));
}

/// Mining: the pickaxe's point goes into the rock; sparks, and crumbs of what
/// is in it.
pub fn mine(set: &mut Set<'_>) {
    let hit = blow(set, "item.pickaxe", PICK);
    if set.in_(hit, hit + 5) {
        set.add(What::Glow(36, 200), 0, 0);
    }
    let id = set.brought();
    set.burst(id, hit, (0, 0), 18);
    set.splash([Ink::Iron, Ink::Parchment], hit, (0, 0));
}

/// Tapping: sap swells at the spout over the cup, drops and rings in it;
/// then a full cup's worth is on its way.
pub fn tap(set: &mut Set<'_>) {
    const SPOUT: i32 = -12;
    const DROP: i32 = 30;
    for n in 0..3 {
        let from = n * DROP;
        // It swells, hangs, and falls.
        if set.in_(from, from + 18) {
            let big = 1 + (set.t - from) / 7;
            set.dot(Ink::Heat1, 0, SPOUT + big / 2, big.min(2), big);
        } else if set.in_(from + 18, from + 26) {
            let y = set.fall(from + 18, from + 26, SPOUT + 2, -1);
            set.dot(Ink::Heat1, 0, y, 2, 3);
        }
        set.splash([Ink::Heat1, Ink::HeatTip], from + 26, (0, -1));
    }
    let id = set.brought();
    set.glint(86, (0, -2));
    set.found(id, 92, 114, (0, -3));
}

/// Peeling: a blade goes down the trunk and a strip of bark curls off
/// behind it.
pub fn peel(set: &mut Set<'_>) {
    const DOWN: (i32, i32) = (20, 66);
    let id = set.brought();
    let y = set.go(DOWN.0, DOWN.1, -12, 12) - set.go(82, 106, 0, 24);
    let away = set.go(2, 18, 80, 0) + set.go(70, 82, 0, 80);
    let top = -13;
    if set.in_(DOWN.0, 84) {
        // The bark's strip leans out more the longer it is.
        let long = set.go(DOWN.0, DOWN.1, 0, 24);
        let drop = set.fall(70, 84, 0, 34);
        for n in 0..long {
            let lean = (long - n) * (long - n) / 60;
            set.dot(Ink::Bark, -4 - lean, top + n + drop, 4, 1);
            set.dot(Ink::Tan, -2 - lean, top + n + drop, 1, 1);
        }
    }
    let icon = set.work.tool.unwrap_or("item.sickle");
    set.add(What::Tool(icon, "", 90), 22 + away, y).flip = true;
    set.prop("hand.grip", 12 + away, y + 1).flip = true;
    if set.in_(DOWN.0, DOWN.1) && set.t % 6 < 3 {
        set.add(What::Crumb(id, set.t % 5), 2, y + 3);
    }
    set.found(id, 84, 106, (0, 4));
}

/// Where a hand is that closes at the focus, tugs, and goes the way it came
/// with what it holds; and whether it is closed.
fn takes(set: &Set<'_>, free: i32, end: i32) -> (i32, bool) {
    const OUT: i32 = -100;
    let x = if set.t < free {
        set.go(2, 28, OUT, -5)
    } else {
        set.go(free + 4, end, -5, OUT)
    };
    let tug = if set.in_(40, free) {
        [0, 1, 2, 1, 0, 0, 2, 3][at((set.t - 40) / 2, 8)]
    } else {
        0
    };
    (x - tug, set.t >= 34)
}

/// Picking what hangs from a bough: a hand closes on it, tugs, and has it.
pub fn pluck(set: &mut Set<'_>) {
    let id = set.brought();
    let (x, closed) = takes(set, 56, 94);
    let y = set.go(0, 12, -20, 0);
    let bit = if set.t < 34 {
        set.icon(id, 0, y)
    } else {
        set.icon(id, x + 5, 0)
    };
    bit.shown[1] = -14;
    set.prop(if closed { "hand.grip" } else { "hand.open" }, x, 0);
    super::gather::leaves(set, 48);
}

/// Cutting what hangs from a bough: a hand holds it, a sickle hooks it and is
/// drawn back, and the hand has it.
pub fn lop(set: &mut Set<'_>) {
    const SNIP: i32 = 54;
    let id = set.brought();
    let (x, closed) = takes(set, SNIP + 8, 108);
    let (at_x, y) = if set.t < 34 {
        (0, set.go(0, 12, -20, 0))
    } else {
        (x + 5, 0)
    };
    set.icon(id, at_x, y).shown[1] = -14;
    set.prop(if closed { "hand.grip" } else { "hand.open" }, x, 0);
    let away =
        set.go(20, 44, 74, 0) + set.fall(SNIP - 6, SNIP, 0, 10) + set.go(SNIP + 8, 90, 0, 64);
    let icon = set.work.tool.unwrap_or("item.sickle");
    let pose = if set.in_(42, SNIP + 12) { 90 } else { 50 };
    set.add(What::Tool(icon, "", pose), 22 + away, -5).flip = true;
    set.prop("hand.grip", 12 + away, -4).flip = true;
    super::gather::leaves(set, SNIP);
}
