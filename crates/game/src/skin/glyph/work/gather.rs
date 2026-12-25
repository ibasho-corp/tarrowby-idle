//! Work done at its place: a hand among the leaves, a spade, the water.
//! The focus is where the hand closes, or the spade goes in, or the water
//! is broken; the basket stands at the left, the tray's corner is right.

use super::{SPADE, Set, What, at};
use crate::skin::Ink;

/// Where the basket stands, and how far left a hand is out of sight.
const BASKET: (i32, i32) = (-32, 9);
const OUT: i32 = -86;
/// How far right the other hand is.
const OUT_RIGHT: i32 = 96;
/// The water, and the ground over the spade.
const WATER: i32 = 6;
const GROUND: i32 = 9;
/// How far a hand is from the middle of what it holds, so that it shows.
const NEAR: i32 = 5;
const SPRAY: [Ink; 2] = [Ink::QlBlue, Ink::Parchment];

/// A hand's way: in, a hold until `free`, over to the basket until what it
/// holds is over the middle of it, and out by `end`. Gives where it is, and whether it is closed.
fn hand(set: &Set<'_>, free: i32, end: i32) -> ((i32, i32), bool) {
    let (over, let_go) = (free + 16, free + 22);
    let x = if set.t < free {
        set.go(2, 28, OUT, -NEAR)
    } else if set.t < let_go {
        set.go(free, over, -NEAR, BASKET.0 - NEAR)
    } else {
        set.go(let_go + 4, end, BASKET.0 - NEAR, OUT)
    };
    let y = set.go(free, over, 0, -8) - set.arc(free, over, 4);
    ((x, y), set.in_(34, let_go))
}

/// What the hand holds from tick 34 on, and where it falls to.
fn load<'a>(set: &mut Set<'a>, id: &'a str, (x, y): (i32, i32), free: i32) {
    let let_go = free + 22;
    if set.t < let_go {
        set.icon(id, x + NEAR, y);
    } else if set.t < let_go + 12 {
        // Into the basket: out of sight behind its rim.
        let y = set.fall(let_go, let_go + 12, y, BASKET.1 + 8);
        set.icon(id, BASKET.0, y).shown[3] = BASKET.1 + 2;
    }
}

/// A leaf or two shaken loose at `from`, floating down.
fn leaves(set: &mut Set<'_>, from: i32) {
    const FALLS: [(i32, i32, i32); 4] = [(5, -6, 0), (-4, -3, 3), (11, -2, 5), (1, -8, 8)];
    for (n, (x, y, wait)) in (0..).zip(FALLS) {
        let age = set.t - from - wait;
        if (0..34).contains(&age) {
            let sway = [0, 1, 2, 2, 1, 0, -1, -1][at(age / 4 + n, 8)];
            let name = if (age / 8 + n) % 2 == 0 {
                "leaf.0"
            } else {
                "leaf.1"
            };
            set.prop(name, x + sway + n * age / 16, y + age / 2);
        }
    }
}

fn basket<'a>(set: &mut Set<'a>, thing: impl FnOnce(&mut Set<'a>)) {
    set.prop("basket.back", BASKET.0, BASKET.1);
    thing(set);
    // It gives a little under what lands in it.
    set.prop("basket.front", BASKET.0, BASKET.1);
}

/// Foraging: a hand reaches in, closes, tugs, and puts it in the basket.
pub fn pick(set: &mut Set<'_>) {
    const FREE: i32 = 54;
    let id = set.brought();
    let ((mut x, y), closed) = hand(set, FREE, 95);
    if set.in_(40, FREE) {
        // Two small tugs, the second harder.
        x -= [0, 1, 2, 1, 0, 0, 2, 4, 5, 5][at((set.t - 40) * 9 / 13, 10)];
    }
    let shaken = i32::from(set.in_(42, 64) && set.t / 3 % 2 == 0);
    basket(set, |set| {
        if set.t < 34 {
            // It is there to be found, among the leaves.
            let y = set.go(0, 13, 12, 0);
            set.icon(id, 0, y).shown[3] = 9;
        } else {
            load(set, id, (x, y), FREE);
        }
    });
    // The hand goes behind the leaves, and the thing comes out of them.
    set.prop(if closed { "hand.grip" } else { "hand.open" }, x, y);
    set.prop("tuft", shaken, 4);
    leaves(set, 48);
}

/// Looking after an animal, which the picture shows: a hand comes to it and
/// strokes it twice.
pub fn stroke(set: &mut Set<'_>) {
    const TO: i32 = 66;
    let down = set.arc(18, 40, 9) + set.arc(42, 64, 9);
    let x = set.go(2, 18, OUT, -8) + set.go(20, 62, 0, 14) - set.go(TO, 82, 0, 14 - 8 - OUT);
    set.prop("hand.open", x, -8 + down);
    for (n, from) in (0..).zip([38, 60]) {
        if set.in_(from, from + 14) {
            let long = 1 + set.arc(from, from + 14, 3);
            set.dot(Ink::Glint, 14 + n * 5, -9 - n * 3, long, 1);
            set.dot(Ink::Glint, 14 + n * 5, -9 - n * 3, 1, long);
        }
    }
}

/// Milking: two hands draw down in turn, and a stream falls in the pail.
pub fn milk(set: &mut Set<'_>) {
    const RIM: i32 = 4;
    for (n, side) in (0..).zip([-1, 1]) {
        // Half a turn apart: down while the stream falls, up without it.
        let t = (set.t + n * 36) % 72;
        let down = if t < 24 { t / 6 } else { (72 - t) / 12 };
        if (8..30).contains(&t) {
            for y in (-6 + down..RIM).step_by(2) {
                set.dot(Ink::Parchment, side * 3, y, 1, 2);
            }
        }
        set.prop("hand.grip", side * 2, -12 + down).flip = side > 0;
    }
    let id = set.brought();
    set.icon(id, 0, RIM + 7);
    for (n, x) in (0..).zip([-3, 3]) {
        set.splash([Ink::Parchment, Ink::Vellum], 12 + n * 36, (x, RIM));
    }
}

/// Digging with bare hands: the same, out of a hole in the ground.
pub fn grub(set: &mut Set<'_>) {
    const FREE: i32 = 54;
    let id = set.brought();
    let ((x, y), closed) = hand(set, FREE, 95);
    let deep = set.go(26, 34, 0, 5) - set.go(44, FREE, 0, 5);
    hole(set);
    basket(set, |set| {
        if set.t >= 40 {
            load(set, id, (x, y + deep), FREE);
        }
    });
    let hand = if closed { "hand.grip" } else { "hand.open" };
    let ground = if x > -20 { GROUND } else { super::FAR };
    set.prop(hand, x, y + deep).shown[3] = ground;
    set.burst(id, 34, (2, GROUND), GROUND + 5);
}

/// Herb picking: one hand holds the plant, a sickle cuts it low.
pub fn cut(set: &mut Set<'_>) {
    const SNIP: i32 = 56;
    const FREE: i32 = 66;
    let id = set.brought();
    let ((x, y), closed) = hand(set, FREE, 110);
    let up = if set.t < FREE {
        set.go(SNIP, FREE, 0, 3)
    } else {
        3
    };
    // The blade comes over the plant, hooks it, and is drawn back fast.
    let (sx, sy) = if set.t < SNIP - 6 {
        (set.go(20, 44, OUT_RIGHT, 22), set.go(34, 48, -9, 0))
    } else {
        let drawn = set.fall(SNIP - 6, SNIP + 2, 22, 34);
        (drawn + set.go(SNIP + 10, 88, 0, OUT_RIGHT - 34), 0)
    };
    let pose = if set.t < 36 {
        30
    } else if set.t < 44 || set.t > SNIP + 14 {
        50
    } else if set.t < 49 {
        70
    } else {
        90
    };
    basket(set, |set| {
        if set.t < 34 {
            let y = set.go(0, 13, 12, 0);
            set.icon(id, 0, y).shown[3] = 9;
        } else {
            load(set, id, (x, y - up), FREE);
        }
    });
    set.prop(if closed { "hand.grip" } else { "hand.open" }, x, y - up);
    let icon = set.work.tool.unwrap_or("item.sickle");
    set.add(What::Tool(icon, "", pose), sx, sy).flip = true;
    set.prop("hand.grip", sx - 10, sy + 1).flip = true;
    set.prop("tuft", 0, 6);
    // Petals: bits of the plant itself.
    for n in 0..7 {
        let age = set.t - SNIP - n % 3 * 2;
        if (0..40).contains(&age) {
            let sway = [0, 1, 2, 1, 0, -1, -2, -1][at(age / 4 + n, 8)];
            let out = (n * 5 - 14) * age.min(12) / 12;
            let y = -6 + n % 4 * 2 - (12 - age.min(12)) / 4 + age * 2 / 5;
            set.add(What::Crumb(id, n), out + sway, y);
        }
    }
}

/// A hole in the ground, crumbs of what is dug at its sides.
fn hole(set: &mut Set<'_>) {
    let id = set.brought();
    for (w, y) in [(14, 0), (18, 1), (16, 2), (10, 3)] {
        set.dot(Ink::Shade, 0, GROUND + y, w, 1);
    }
    for (n, (x, y)) in (0..).zip([(-10, 1), (-8, 3), (9, 0), (11, 2), (-12, 3), (7, 4)]) {
        set.add(What::Crumb(id, n), x, GROUND + y);
    }
}

/// Digging: the blade down and in, a second push as with a foot, levered
/// back, the load lifted and tossed to the right.
pub fn dig(set: &mut Set<'_>) {
    const TOSS: i32 = 72;
    const LAND: i32 = 94;
    let id = set.brought();
    // Where the shaft meets the blade, 13 over its point.
    let down = set.fall(8, 13, -8, 1) + set.fall(24, 28, 0, 5);
    let y = down - set.go(50, 62, 0, 10) - set.go(TOSS - 5, TOSS, 0, 2);
    let x = -set.go(34, 50, 0, 3) + set.go(54, 64, 0, 1) + set.go(TOSS + 4, 104, 0, 2);
    let turn = if set.t < TOSS - 6 {
        // Levered against the ground, then level with its load on it.
        set.go(34, 48, 0, 3) + set.go(50, 62, 0, 2)
    } else if set.t < TOSS + 6 {
        5 + set.go(TOSS - 6, TOSS, 0, 2)
    } else {
        set.go(TOSS + 6, 102, 7, 0)
    };
    let pose = SPADE[at(turn, 8)];
    hole(set);
    // What is in the ground is out of sight.
    let sunk = set.in_(8, 57);
    let icon = set.work.tool.unwrap_or("item.shovel");
    let spade = set.add(What::Tool(icon, "", pose), x, y);
    if sunk {
        spade.shown[3] = GROUND + 1;
    }
    if set.in_(38, TOSS) {
        // The load rides on the blade.
        let dx = [3, 4, 5, 6, 7, 8, 8, 7][at(turn, 8)];
        let dy = [6, 5, 3, 1, -2, -4, -7, -10][at(turn, 8)];
        let foot = if set.t < 57 { GROUND + 1 } else { super::FAR };
        set.icon(id, x + dx, y + dy).shown[3] = foot;
    } else if set.in_(TOSS, LAND) {
        let over = set.t - TOSS;
        let x = 7 + over * 32 / (LAND - TOSS);
        let y = set.go(TOSS, LAND, -14, 4) - set.arc(TOSS, LAND, 5);
        set.icon(id, x, y).flip = over > 10;
    }
    for (when, x) in [(12, 0), (27, 1), (50, 4), (LAND, 39)] {
        set.burst(id, when, (x, GROUND), GROUND + 4);
    }
}

/// Fishing with a rod: the bobber floats, dips twice, goes under, and a
/// fish comes up on the line.
pub fn rod(set: &mut Set<'_>) {
    const BITE: i32 = 72;
    const LIFT: i32 = 86;
    const FLOAT: i32 = 18;
    let id = set.brought();
    let bitten = set.in_(BITE, LIFT);
    let raised = set.t >= LIFT && set.t < 124;
    let (pose, tip) = match (bitten, raised) {
        (true, _) => (1, (-1, -6)),
        (_, true) => (2, (-12, -22)),
        _ => (0, (0, -14)),
    };
    let butt = (-46, if bitten { 8 + set.t / 3 % 2 } else { 8 });
    let tug = if bitten { set.t / 3 % 2 } else { 0 };
    // The end of the line, and what is on it.
    let end = if set.t < 14 {
        let x = set.go(0, 14, 2, FLOAT);
        (x, set.fall(0, 14, 2, WATER) - set.arc(0, 14, 7))
    } else if set.t < BITE {
        let dip = [(50, 54), (60, 65)].iter().any(|&(a, b)| set.in_(a, b));
        (FLOAT, WATER + if dip { 3 } else { set.t / 16 % 2 })
    } else if bitten {
        (FLOAT + set.t / 4 % 3 - 1, WATER + 8)
    } else {
        let x = set.go(LIFT, 100, FLOAT, -10) + set.go(108, 122, 0, -26);
        let y = set.go(LIFT, 100, WATER, -9) - set.go(108, 122, 0, 34);
        (x, y)
    };
    let fish = set.in_(LIFT, 124);
    let end = if set.t >= 124 {
        (set.go(124, 132, -4, 2), set.go(124, 132, -10, 2))
    } else {
        end
    };
    for from in [14, 34, 50, 60, BITE + 1, LIFT + 2] {
        set.ring(FLOAT, WATER + 2, set.t - from);
    }
    set.tool("item.fishing_rod", "", pose, butt);
    line(set, (tip.0, tip.1 + tug), end);
    if fish {
        let wriggle = set.t / 5 % 2 == 0;
        let under = if set.t < 94 { WATER + 2 } else { super::FAR };
        let bit = set.icon(id, end.0, end.1 + 7);
        bit.flip = wriggle;
        bit.shown[3] = under;
    } else {
        set.prop("bobber", end.0, end.1).shown[3] = WATER + 3;
    }
    set.splash(SPRAY, 14, (FLOAT, WATER));
    set.splash(SPRAY, BITE, (FLOAT, WATER));
    set.splash(SPRAY, LIFT, (FLOAT, WATER));
    drips(set, LIFT + 6, 112, end);
}

/// A line hanging a little from `from` to `to`.
fn line(set: &mut Set<'_>, from: (i32, i32), to: (i32, i32)) {
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
    for n in 0..=steps {
        let sag = 4 * 3 * n * (steps - n) / (steps * steps);
        let x = from.0 + (to.0 - from.0) * n / steps;
        let y = from.1 + (to.1 - from.1) * n / steps + sag;
        if y < WATER + 2 {
            set.dot(Ink::Parchment, x, y, 1, 1);
        }
    }
}

/// Drops off what was lifted out, wherever it is then.
fn drips(set: &mut Set<'_>, from: i32, to: i32, (x, y): (i32, i32)) {
    if set.in_(from, to) {
        for n in 0..3 {
            let age = (set.t + n * 7) % 20;
            let y = y + 12 + age * age / 24;
            if y < WATER + 4 {
                set.dot(SPRAY[at(n, 2)], x - 4 + n * 4, y, 1, 2);
            }
        }
    }
}

/// Archery: the bow is drawn back, and the arrow flies to what stands at the
/// right.
pub fn shoot(set: &mut Set<'_>) {
    const LOOSE: i32 = 38;
    const HIT: i32 = 46;
    const MARK: i32 = 26;
    let bow = set.work.tool.unwrap_or("item.birch_bow");
    // A target asks for no arrow, and one is shot all the same.
    let arrow = set
        .work
        .takes
        .first()
        .copied()
        .unwrap_or("item.plain_arrow");
    let mark = set.brought();
    let shake = if set.in_(HIT, HIT + 12) {
        [2, -2, 1, -1][at((set.t - HIT) / 3, 4)]
    } else {
        0
    };
    set.icon(mark, MARK + shake, 2);
    let drawn = set.go(6, 30, 0, 5) - set.fall(LOOSE, LOOSE + 3, 0, 5);
    if set.t < LOOSE {
        set.icon(arrow, -20 - drawn, 0);
    } else if set.t < HIT {
        let x = set.fall(LOOSE, HIT, -25, MARK - 6);
        set.icon(arrow, x, 0);
    } else if set.t < 70 {
        set.icon(arrow, MARK - 6 + shake, 0);
    } else {
        // The next one from the quiver.
        let y = set.go(70, 82, 30, 0);
        set.icon(arrow, -20, y);
    }
    set.icon(bow, -22, 0);
    set.splash([Ink::Tan, Ink::Parchment], HIT, (MARK - 4, 0));
}

/// A spear held over a ring, thrust in, and drawn out with a fish on it.
pub fn spear(set: &mut Set<'_>) {
    const HIT: i32 = 40;
    let id = set.brought();
    // Its point; the shaft goes up to the left.
    let back = set.go(26, 36, 0, 6);
    let thrust = set.fall(36, HIT, 0, 26 + 6);
    let out = set.go(54, 72, 0, 20) + set.go(80, 94, 0, 56);
    let along = set.go(0, 16, -56, -6) - back + thrust - out;
    let shake = if set.in_(HIT, 52) { set.t / 2 % 2 } else { 0 };
    let (x, y) = (4 + along * 64 / 100 + shake, 2 + along * 77 / 100);
    for from in [2, 20, HIT, HIT + 10, 62] {
        set.ring(12, WATER + 3, set.t - from);
    }
    if set.t < HIT {
        // It swims there, half seen.
        let swim = [0, 1, 1, 2, 2, 1, 1, 0][at(set.t / 5, 8)];
        set.icon(id, 12 + swim, WATER + 7).shown = [-super::FAR, WATER + 3, super::FAR, WATER + 9];
    }
    let under = if set.in_(37, 74) {
        WATER + 3
    } else {
        super::FAR
    };
    let icon = set.work.tool.unwrap_or("item.fishing_spear");
    set.add(What::Tool(icon, "", 0), x, y).shown[3] = under;
    if set.t >= HIT {
        let flip = set.t < 80 && set.t / 6 % 2 == 0;
        let bit = set.icon(id, x - 1, y - 2);
        bit.flip = flip;
        bit.shown[3] = under;
    }
    set.splash(SPRAY, HIT, (13, WATER + 2));
    set.splash(SPRAY, HIT + 5, (11, WATER + 2));
    drips(set, 62, 84, (x, y - 4));
}

/// A trap hauled up on its rope, hand over hand, and let down again.
pub fn trap(set: &mut Set<'_>) {
    const CATCH: i32 = 74;
    let id = set.brought();
    let hauls = set.go(8, 20, 0, 9) + set.go(24, 36, 0, 10) + set.go(40, 54, 0, 11);
    let y = 26 - hauls + set.fall(94, 110, 0, 30);
    let swing = if set.in_(50, 94) {
        [0, 1, 1, 0, -1, -1][at(set.t / 6, 6)]
    } else {
        0
    };
    for from in [0, 12, 28, 46, 104, 112] {
        set.ring(4, WATER + 3, set.t - from);
    }
    for up in 0..40 {
        // A rope's two strands.
        let ink = if up % 3 == 0 { Ink::Bark } else { Ink::Vellum };
        let at = y - 12 - up;
        if at < WATER + 2 {
            set.dot(ink, 4 + swing, at, 1, 1);
        }
    }
    let under = WATER + 3;
    // The catch looks out at the top, then leaps for the basket.
    if set.t < CATCH {
        let peep = i32::from(set.t / 7 % 2 == 0);
        let flip = set.t / 14 % 2 == 0;
        let bit = set.icon(id, 5 + swing, y - 9 - peep);
        bit.shown[3] = under;
        bit.flip = flip;
    }
    set.tool("item.fish_trap", "", 0, (4 + swing, y));
    let last = set.bits.len() - 1;
    set.bits[last].shown[3] = under;
    basket(set, |set| {
        if set.in_(CATCH, CATCH + 20) {
            let x = set.go(CATCH, CATCH + 20, 5, BASKET.0);
            let y = set.fall(CATCH, CATCH + 20, -13, BASKET.1 + 8) - set.arc(CATCH, CATCH + 20, 6);
            let flip = set.t / 5 % 2 == 0;
            let bit = set.icon(id, x, y);
            bit.flip = flip;
            if x < BASKET.0 + 8 {
                bit.shown[3] = BASKET.1 + 2;
            }
        }
    });
    set.splash(SPRAY, 34, (4, WATER + 1));
    set.splash(SPRAY, 103, (4, WATER + 1));
    drips(set, 40, 92, (4 + swing, y - 2));
}

/// Fishing with bare hands: a cupped hand goes in and comes up with a fish.
pub fn scoop(set: &mut Set<'_>) {
    const IN: i32 = 28;
    const UP: i32 = 46;
    let id = set.brought();
    let x = set.go(0, 20, OUT, -8) + set.go(IN, UP, 0, 12) + set.go(70, 98, 0, OUT - 4);
    let y = -10 + set.fall(20, IN, 0, 16) - set.go(UP - 6, 60, 0, 14);
    for from in [0, 14, IN, UP - 6, UP + 6] {
        set.ring(3, WATER + 3, set.t - from);
    }
    if set.t < IN {
        let swim = [3, 2, 2, 1, 1, 0, 0, 1][at(set.t / 5, 8)];
        set.icon(id, 6 + swim, WATER + 7).shown = [-super::FAR, WATER + 3, super::FAR, WATER + 9];
    }
    let under = if set.in_(IN - 6, 62) {
        WATER + 3
    } else {
        super::FAR
    };
    if set.t >= UP - 8 {
        // It flaps in the palm.
        let leap = [0, 2, 3, 2, 0, 0][at(set.t / 3, 6)];
        let flip = set.t / 9 % 2 == 0;
        let bit = set.icon(id, x, y - leap + 1);
        bit.flip = flip;
        bit.shown[3] = under;
    }
    set.prop("hand.cup", x, y).shown[3] = under;
    set.splash(SPRAY, IN - 2, (-2, WATER + 2));
    set.splash(SPRAY, UP - 4, (4, WATER + 2));
    drips(set, UP + 6, 84, (x + 2, y));
}
