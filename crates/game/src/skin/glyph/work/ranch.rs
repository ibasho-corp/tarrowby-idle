//! Work with animals, at the size the card's picture has them: a brush along
//! a back, grain before beaks, something to eat held out to a mouth. No hand
//! is ever over a head. The focus is the mark of the card's picture.

use super::{Set, What, at};
use crate::skin::Ink;

/// Tending birds: grain falls from a hand over them, and they peck it up by
/// turns. The focus is the ground between them.
pub fn feed(set: &mut Set<'_>) {
    const APART: i32 = 25;
    const SOWN: (i32, i32) = (12, 42);
    const HEN: [(i32, i32); 3] = [(46, 54), (64, 72), (84, 92)];
    const GOOSE: [(i32, i32); 3] = [(52, 60), (72, 82), (92, 99)];
    let down = |set: &Set<'_>, all: [(i32, i32); 3]| all.iter().any(|&(a, b)| set.in_(a, b));
    let hen = if down(set, HEN) { "hen.peck" } else { "hen.up" };
    let goose = if down(set, GOOSE) {
        "goose.peck"
    } else {
        "goose.up"
    };
    // A small window cuts little more than its tail off.
    set.prop(goose, 1 - APART, 0);
    set.prop(hen, APART, 0);
    // The grain: from the hand to the ground, and there till it is eaten.
    for n in 0..14 {
        let from = SOWN.0 + n * 2;
        let x = [-1, 5, -6, 2, -8, 8, 0, -4, 7, -2, 4, -9, 9, 1][at(n, 14)];
        let gone = 50 + n * 3;
        if set.in_(from, from + 14) {
            let y = set.fall(from, from + 14, -18, -1);
            set.dot(Ink::HeatTip, x * (set.t - from + 4) / 18, y, 1, 2);
        } else if set.in_(from + 14, gone) {
            set.dot(Ink::HeatTip, x, -1 + n % 3, 1, 1);
        }
    }
    // As low as a short window shows all of it. It stays there: fingers alone at the
    // picture's top look cut off.
    let y = -24;
    let shake = if set.in_(SOWN.0, SOWN.1) {
        i32::from(set.t % 6 < 3)
    } else {
        0
    };
    set.prop("hand.sow", shake, y);
}

/// Grooming: a brush goes along the back, from the shoulders to the rump,
/// twice, dust coming off it.
pub fn groom(set: &mut Set<'_>) {
    const LONG: i32 = 34;
    let half = set.stage.wide / 2;
    let (turn, t) = (set.t / 50, set.t % 50);
    let from = turn * 50;
    let x = set.go(from + 2, from + LONG, -half, half)
        - set.go(from + LONG + 2, from + 50, 0, 2 * half);
    let up = set.arc(from + LONG, from + 50, 7);
    set.prop("brush", x, -up);
    for n in 0..6 {
        let born = from + 6 + n * 5;
        let age = set.t - born;
        if (0..16).contains(&age) && t < 50 {
            let at_x = -half + (born - from) * 2 * half / LONG;
            let ink = if n % 2 == 0 { Ink::Vellum } else { Ink::Tan };
            set.dot(ink, at_x + n % 3 - 1, -4 - age * 2 / 3, 1, 1);
        }
    }
    set.glint(from + LONG, (half - 4, -2));
}

/// Shearing: the shears snip along the back, from the rump to the
/// shoulders, tufts of wool falling, till there is a fleece.
pub fn shear(set: &mut Set<'_>) {
    const TO: i32 = 74;
    let half = set.stage.wide / 2;
    let id = set.brought();
    let away = set.go(0, 12, 60, 0) + set.go(TO + 2, 92, 0, 60);
    let x = set.go(12, TO, half, -half) + away;
    let open = ["shears.0", "shears.1", "shears.2", "shears.1"][at(set.t / 4, 4)];
    set.prop(open, x, -1).flip = true;
    for n in 0..8 {
        let born = 16 + n * 7;
        let age = set.t - born;
        if (0..30).contains(&age) {
            let at_x = half - (born - 12) * 2 * half / (TO - 12) + (n % 3 - 1) * age / 8;
            let y = age * age / 26 - age / 3;
            set.dot(Ink::Parchment, at_x, y, 3, 2);
            set.dot(Ink::Vellum, at_x, y + 2, 2, 1);
        }
    }
    set.glint(TO + 6, (0, -4));
    set.found(id, 90, 114, (0, -2));
}

/// Taming: a hand holds something to eat out before its mouth, waits, and
/// it is taken.
pub fn offer(set: &mut Set<'_>) {
    const EATEN: i32 = 64;
    const OUT: i32 = -76;
    let near = set.go(2, 30, OUT, -9) + set.go(46, 56, 0, 5) - set.go(EATEN + 12, 106, 0, -4 - OUT);
    let hand = if set.t < EATEN {
        "hand.offer"
    } else {
        "hand.empty"
    };
    set.prop(hand, near, 1);
    for n in 0..5 {
        let age = set.t - EATEN - n * 2;
        if (0..16).contains(&age) {
            let ink = if n % 2 == 0 { Ink::Vellum } else { Ink::Tan };
            set.dot(ink, -2 + n % 3 - 1, 2 + age * age / 20, 1, 1);
        }
    }
    set.glint(EATEN + 12, (4, -15));
    set.glint(EATEN + 20, (10, -18));
}

/// Milking: milk falls from the udder in the pail under it, now on this
/// side, now on that, till there is a pail of it. The focus is the middle of
/// the pail's mouth. No hands: at this size they would hide it all.
pub fn milk(set: &mut Set<'_>) {
    const FULL: i32 = 84;
    // The udder is so far over the pail.
    const FROM: i32 = -6;
    let id = set.brought();
    set.prop("pail.back", 0, 0);
    for t in (0..FULL).step_by(14) {
        let side = if t % 28 == 0 { -3 } else { 3 };
        if set.in_(t, t + 11) {
            let top = FROM + set.fall(t + 5, t + 11, 0, 5);
            let foot = set.fall(t, t + 4, FROM, 0);
            for y in top..foot {
                set.dot(Ink::Parchment, side, y, 1, 1);
            }
        }
        let out = (set.t - t - 5) / 2;
        if set.in_(t + 5, t + 13) {
            for way in [-1, 1] {
                let up = 2 - (2 - out).abs() / 2;
                set.dot(Ink::Parchment, side + way * (1 + out), -up, 1, 1);
            }
        }
    }
    set.prop("pail.front", 0, 0);
    set.glint(FULL, (0, -2));
    set.found(id, FULL + 6, 110, (0, -4));
}

/// Shoeing: a hammer knocks a nail's end flat on the sloping wall of a foot
/// put forward.
pub fn shoe(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [20, 42, 64];
    let hammered = HITS.iter().filter(|&&hit| set.t > hit).count();
    let out = 4 - i32::try_from(hammered).unwrap_or(0);
    set.dot(Ink::Parchment, -out / 2, 0, out, 1);
    let ((dx, dy), pose) = super::bench::swung(set, HITS);
    // It leans as the wall does, so that its face meets it square.
    let pose = if pose < 40 { 40 } else { 60 };
    set.add(What::Tool("item.hammer", "", pose), dx * 2, dy);
    for hit in HITS {
        set.splash([Ink::HeatTip, Ink::Iron], hit, (0, 0));
    }
}

/// Paring a hoof: a knife goes along its edge and shavings fall.
pub fn trim(set: &mut Set<'_>) {
    let half = set.stage.wide / 2;
    let x = set.go(8, 46, -half, half) - set.go(52, 78, 0, 2 * half);
    let y = -set.arc(48, 78, 10);
    for n in 0..4 {
        let age = set.t - 16 - n * 8;
        if (0..30).contains(&age) {
            let at_x = -half + (8 + n * 8) * 2 * half / 38;
            let name = if n % 2 == 0 { "curl.0" } else { "curl.1" };
            set.prop(name, at_x + 4, 1 + age * age / 24);
        }
    }
    set.add(What::Tool("item.carving_knife", "", 12), x, y);
}
