//! Work at a stream's edge, seen from above and in front: a gold pan swirled
//! round, a sieve shaken. Each is one sweep from the job's start to its end:
//! full, then less and less, then what was worth it, on its way to the tray.
//! The focus is the middle of the rim.

use super::{Set, at};
use crate::skin::Ink;

/// How far from its middle a hand holds the rim.
const HELD: i32 = 20;
/// About how long a swirl is, in ticks.
const ROUND: i32 = 44;
/// How far under the rim's middle the far lip is.
const LIP: i32 = -10;

/// The pictures of a thing by how much is left in it, each at eight turns.
type Turns = [[&'static str; 8]; 5];

macro_rules! turns {
    ($($name:literal)*) => {
        [$([
            concat!($name, ".0"), concat!($name, ".1"),
            concat!($name, ".2"), concat!($name, ".3"),
            concat!($name, ".4"), concat!($name, ".5"),
            concat!($name, ".6"), concat!($name, ".7"),
        ],)*]
    };
}

// check-text: not player text, pictures' names
const PAN: Turns = turns!("gold_pan.0" "gold_pan.1" "gold_pan.2" "gold_pan.3" "gold_pan.4");
// check-text: not player text, pictures' names
const SIEVE: Turns = turns!("sieve.0" "sieve.1" "sieve.2" "sieve.3" "sieve.4");

/// When what happens in a sweep, in ticks of `long`.
struct Sweep {
    /// It breaks the water, and is up.
    out: i32,
    up: i32,
    /// Only what is heavy is left.
    clean: i32,
    /// The find leaves for the tray, and is there.
    leaves: i32,
    there: i32,
}

impl Sweep {
    const fn of(long: i32) -> Sweep {
        Sweep {
            out: long * 3 / 100,
            up: long * 8 / 100,
            clean: long * 70 / 100,
            leaves: long * 82 / 100,
            there: long * 94 / 100,
        }
    }
}

/// The thing in its two hands at `(x, y)`, in or out of the water, with
/// what it is worth at its end.
fn held(set: &mut Set<'_>, sweep: &Sweep, (dx, dy): (i32, i32), all: &Turns, turn: usize) {
    let long = set.long;
    let sunk = set.t < sweep.out || set.t >= long - sweep.out;
    let deep = set.go(0, sweep.up, 4, 0) + set.go(sweep.there, long, 0, 4);
    let (x, y) = (dx, dy + deep);
    let spent = (set.t - sweep.up).max(0) * 5 / (sweep.clean - sweep.up);
    let level = at(spent.min(4), 5);
    // check-text: not player text, pictures' names
    let under = if all[0][0] == PAN[0][0] {
        "gold_pan.under"
    } else {
        "sieve.under"
    };
    set.prop(if sunk { under } else { all[level][turn % 8] }, x, y);
    if !sunk && set.t >= sweep.clean - 6 && set.t < sweep.there {
        // What was too heavy, or too big, to go with the rest.
        for (n, ink) in [Ink::Heat1, Ink::HeatTip, Ink::Heat1]
            .into_iter()
            .enumerate()
        {
            let n = i32::try_from(n).unwrap_or(0);
            set.dot(ink, x - 7 + n * 6, y + 3 + n % 2, 1, 1);
        }
    }
    let id = set.work.makes;
    if set.in_(sweep.clean + (sweep.leaves - sweep.clean) / 3, sweep.leaves) {
        set.icon(id, x, y);
    }
    set.prop("hand.hold", x - HELD, y);
    set.prop("hand.hold", x + HELD, y).flip = true;
    set.glint(sweep.clean, (x - 2, y + 2));
    set.glint(sweep.leaves - 10, (x + 5, y - 4));
    set.found(id, sweep.leaves, sweep.there, (x, y));
    for from in [sweep.out, sweep.out + 8, long - sweep.out - 14] {
        wake(set, set.t - from);
    }
    set.splash([Ink::QlBlue, Ink::Parchment], sweep.out, (-15, 6));
    set.splash([Ink::QlBlue, Ink::Parchment], sweep.out, (15, 6));
}

/// The water parting round the rim, `age` ticks after it was broken.
fn wake(set: &mut Set<'_>, age: i32) {
    if (0..24).contains(&age) {
        let out = age / 4;
        for (x, y, w) in [
            (-24_i32, -6_i32, 4),
            (-14, -11, 6),
            (13, -11, 6),
            (23, -6, 4),
        ] {
            let (x, y) = (x + x.signum() * out, y - out / 2);
            set.dot(Ink::Parchment, x, y, w - out / 2, 1);
        }
    }
}

/// Panning: it comes up out of the brook full of gravel, is swirled round
/// and round, water and grit going over the far lip and off with the
/// stream, and something glints on its floor.
pub fn wash(set: &mut Set<'_>) {
    const X: [i32; 8] = [2, 1, 0, -1, -2, -1, 0, 1];
    const Y: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
    let sweep = Sweep::of(set.long);
    let swirling = sweep.clean - sweep.up;
    let rounds = (swirling / ROUND).max(1);
    let turned = (set.t - sweep.up).clamp(0, swirling) * rounds * 8 / swirling;
    let step = at(turned, 8);
    let moves = set.in_(sweep.up, sweep.clean);
    let by = if moves { (X[step], Y[step]) } else { (0, 0) };
    // Behind the pan: what has gone over its far lip.
    for round in 0..rounds {
        let from = sweep.up + (round * 8 + 5) * swirling / (rounds * 8);
        for n in 0..12 {
            let age = set.t - from - n % 4 * 2;
            if (0..34).contains(&age) {
                let ink = [Ink::Tan, Ink::Parchment, Ink::Bark, Ink::QlBlue][at(n, 4)];
                // Up and over, then off with the stream.
                let over = set.arc(from, from + 14, 3);
                let x = n * 5 / 2 - 14 + age * (3 + n % 3) / 6;
                let y = LIP - 1 - age.min(9) * (1 + n % 3) / 5 - over;
                let wide = if age < 24 { 2 } else { 1 };
                set.dot(ink, x, y, wide, 1 + i32::from(age < 8 && n % 4 != 1));
            }
        }
    }
    held(set, &sweep, by, &PAN, step);
}

/// Sifting: a sieve comes up full of sand and is shaken from side to side;
/// the sand falls through into the water, and the stones stay.
pub fn sift(set: &mut Set<'_>) {
    const X: [i32; 8] = [0, 2, 3, 2, 0, -2, -3, -2];
    let sweep = Sweep::of(set.long);
    let shakes = set.in_(sweep.up, sweep.clean);
    let step = if shakes {
        at((set.t - sweep.up) / 3, 8)
    } else {
        0
    };
    let dx = X[step];
    if set.in_(sweep.up + 2, sweep.clean + 12) {
        // Behind the sieve, from under it.
        for n in 0..16 {
            let age = (set.t + n * 7) % 20;
            if set.t - age < sweep.clean && set.t - age > sweep.up {
                let y = 9 + age * age / 40;
                let ink = [Ink::Vellum, Ink::Tan, Ink::HeatTip][at(n, 3)];
                set.dot(ink, dx + n * 2 - 15, y, 1, 2);
            }
        }
    }
    held(set, &sweep, (dx, 0), &SIEVE, step);
}
