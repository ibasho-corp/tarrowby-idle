//! Work done at the bench, the fire and the forge, in the recipe's tray: 48
//! of the art's pixels square, the focus its middle.

use super::{BACK, Set, What, at};
use crate::skin::Ink;

/// The top of what things stand on.
const TOP: i32 = 12;

/// A board across the tray's foot.
fn board(set: &mut Set<'_>) {
    set.prop("board", 0, TOP);
}

/// A pan shakes over the fire, and its food flies up and turns over.
pub fn pan(set: &mut Set<'_>) {
    const TOSS: i32 = 46;
    const LAND: i32 = 78;
    let food = set.work.makes;
    let shakes = !set.in_(36, LAND + 2);
    let shake = if shakes {
        [0, 1, 2, 1][at(set.t / 4, 4)]
    } else {
        1
    };
    let y = 3 + set.go(36, 43, 0, 3) - set.fall(43, TOSS, 0, 5) + set.go(TOSS, 56, 0, 2);
    let y = y + i32::from(set.in_(LAND, LAND + 5));
    let pose = if set.in_(38, TOSS) { 10 } else { 0 };
    let x = 4 + shake;
    set.fire(15);
    set.tool("item.frying_pan", BACK, pose, (x, y));
    let up = set.arc(TOSS, LAND, 19);
    // The food slides a beat behind the pan.
    let slides = if shakes {
        [1, 0, 1, 2][at(set.t / 4, 4)]
    } else {
        1
    };
    // Over once in the air: it lands turned, and is turned back by the next.
    let flip = (set.t >= i32::midpoint(TOSS, LAND)) != (set.turn % 2 == 1);
    set.icon(food, 4 + slides, y - 5 - up).flip = flip;
    set.tool("item.frying_pan", "front", pose, (x, y));
    set.splash([Ink::Heat1, Ink::Glint], LAND, (6, 2));
    if shakes {
        set.steam(6, -4);
    }
}

/// Something drops in the pot; it bubbles, and a spoon goes round.
pub fn pot(set: &mut Set<'_>) {
    const PLOP: i32 = 18;
    const LEANS: [&str; 5] = ["spoon.0", "spoon.12", "spoon.24", "spoon.36", "spoon.48"];
    let goes_in = set.taken(set.turn);
    let mouth = -5;
    set.fire(15);
    set.tool("item.cooking_pot", BACK, 0, (0, mouth));
    // Round: across, and a little nearer and farther.
    let turns = [0, 3, 6, 7, 6, 3, 0, -3, -6, -7, -6, -3];
    let step = at((set.t - 28).max(0) / 4, 12);
    let (x, y) = (turns[step], turns[(step + 3) % 12] / 6);
    let stirring = set.in_(24, 116);
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, mouth + 6);
        set.icon(goes_in, 0, y).shown[3] = mouth + 2;
    }
    if stirring {
        let y = mouth + y - set.go(24, 30, 26, 0).max(set.go(108, 116, 0, 26));
        let lean = LEANS[at((x + 8) / 3, 5)];
        set.prop(lean, x, y).shown[3] = mouth + 2;
    }
    for (n, bx) in (0..).zip([-7, 3, 7, -2]) {
        // A bubble swells and is gone.
        let age = (set.t + n * 11) % 30;
        if age < 12 {
            let side = 1 + age / 5;
            set.dot(Ink::Heat1, bx, mouth + n % 2, side, side);
        }
    }
    set.tool("item.cooking_pot", "front", 0, (0, mouth));
    set.splash([Ink::Heat2, Ink::Heat1], PLOP, (0, mouth));
    if set.t > PLOP {
        set.steam(3, mouth - 3);
    }
}

/// Food on a grate over the flames; a long fork takes it up and turns it.
pub fn roast(set: &mut Set<'_>) {
    const TURN: i32 = 44;
    const DOWN: i32 = 62;
    let top = 3;
    set.fire(16);
    set.prop("grate", 0, top);
    let up = set.go(36, TURN, 0, 9) - set.go(TURN + 4, DOWN, 0, 9);
    let flip = (set.t >= TURN + 2) != (set.turn % 2 == 1);
    set.icon(set.work.makes, 0, top - 7 - up).flip = flip;
    let away = set.go(18, 34, 34, 0) + set.go(DOWN + 2, 80, 0, 34);
    set.prop("fork.0", 3 + away, top - 9 - up - away);
    // Fat drips, and the fire spits back.
    for (n, from) in (0..).zip([4, 70]) {
        if set.in_(from, from + 12) {
            let y = set.fall(from, from + 12, top + 3, 13);
            set.dot(Ink::Heat1, n * 7 - 4, y, 1, 2);
        }
        set.splash([Ink::Heat2, Ink::HeatTip], from + 12, (n * 7 - 4, 12));
    }
    set.steam(1, top - 17);
}

/// Ore drops in a crucible and melts, bellows blowing at the fire.
pub fn smelt(set: &mut Set<'_>) {
    const PUFFS: [&str; 3] = ["bellows.2", "bellows.1", "bellows.0"];
    const PLOP: i32 = 20;
    let (x, mouth) = (7, 0);
    // Three breaths each time round, and the fire's light with them.
    let breath = at(set.t % 30 / 5, 6);
    let blown = (1..4).contains(&breath);
    set.fire(15);
    set.add(What::Glow(if blown { 80 } else { 56 }, 190), x, mouth);
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, mouth - 2);
        set.icon(set.taken(set.turn), x, y);
    }
    set.prop("crucible", x, mouth);
    set.prop(PUFFS[breath.min(5 - breath)], -7, 14);
    set.splash([Ink::Heat1, Ink::HeatTip], PLOP, (x, mouth));
    if blown {
        for n in 0..3 {
            let age = set.t % 30 - 5 + n * 2;
            let ink = if n == 1 { Ink::HeatTip } else { Ink::Heat2 };
            set.dot(ink, x - 6 + n * 6, 10 - age * 2 / 3, 1, 1);
        }
    }
    for (n, bx) in (0..).zip([-4, 3, 0]) {
        let age = (set.t + n * 10) % 30;
        if age < 10 {
            let side = 1 + age / 4;
            set.dot(Ink::HeatTip, x + bx, mouth, side, side);
        }
    }
    set.steam(x, mouth - 6);
}

/// A loaf on a hot stone; a peel slides under it and flips it.
pub fn bake(set: &mut Set<'_>) {
    const FLIP: i32 = 48;
    const LAND: i32 = 76;
    let stone = 7;
    set.fire(17);
    set.prop("slab", 0, stone);
    let slide = set.go(20, 38, -46, 0) - set.go(FLIP + 6, 74, 0, 46);
    let lift = set.go(38, 44, 0, 1) + set.arc(44, 58, 5);
    set.prop("peel", slide, stone - 2 - lift);
    let up = set.arc(FLIP, LAND, 15) + if set.in_(40, FLIP) { 2 } else { 0 };
    let flip = (set.t >= i32::midpoint(FLIP, LAND)) != (set.turn % 2 == 1);
    let bit = set.icon(set.work.makes, 0, stone - 8 - up);
    bit.flip = flip;
    set.splash([Ink::Vellum, Ink::Parchment], LAND, (0, stone));
    if !set.in_(FLIP, LAND) {
        set.steam(1, -9);
    }
}

/// Two fists press a dough by turns, flour flying.
pub fn knead(set: &mut Set<'_>) {
    board(set);
    let left = set.t < 36;
    let half = set.t % 36;
    let press = match half {
        0..8 => half * 12 / 8,
        8..20 => 12,
        _ => 12 - (half - 20) * 12 / 16,
    };
    let down = press > 8;
    let dough = match (down, left) {
        (false, _) => "dough.rest",
        (true, true) => "dough.left",
        (true, false) => "dough.right",
    };
    set.prop(dough, 0, TOP - 3);
    for (side, x) in [(true, -9), (false, 9)] {
        let low = if side == left { press } else { 0 };
        set.prop("hand.down", x, -4 + low);
    }
    for (when, x) in [(8, -9), (44, 9)] {
        set.splash([Ink::Parchment, Ink::Vellum], when, (x, TOP - 2));
    }
}

/// A knife goes down through what is on the board, slice by slice.
pub fn chop(set: &mut Set<'_>) {
    const CUTS: [i32; 3] = [24, 42, 60];
    let id = set.taken(set.turn);
    board(set);
    let done = i32::try_from(CUTS.iter().filter(|&&c| set.t >= c).count()).unwrap_or(0);
    // It drops on the board; sliced, it is swept off to the right.
    let drop = set.fall(0, 10, -34, 0);
    let swept = set.fall(80, 94, 0, 44);
    for n in 0..4 {
        // Cut from the right: each slice falls a little away.
        let away = (n + done - 3).max(0) * 2;
        set.add(What::Slice(id, n), n * 4 - 4 + away + swept, TOP - 8 + drop);
    }
    let last = CUTS.iter().rev().find(|&&c| set.t >= c - 8).copied();
    let last = last.unwrap_or(CUTS[0]);
    let up = if set.t < CUTS[0] - 8 {
        set.go(4, 16, 45, 15)
    } else if set.t < last {
        set.fall(last - 6, last, 15, 0)
    } else {
        set.go(last + 4, last + 10, 0, 15) + set.go(74, 86, 0, 30)
    };
    let cut = i32::try_from(CUTS.iter().position(|&c| c == last).unwrap_or(0)).unwrap_or(0);
    // Its edge ends where the cut is; its point leads.
    let pose = if up > 9 {
        24
    } else if up > 2 {
        12
    } else {
        0
    };
    let x = if cut > 0 { 1 } else { 3 } - cut * 4;
    set.tool("item.carving_knife", "", pose, (x, TOP - up));
    for when in CUTS {
        set.burst(id, when, (6, TOP - 2), TOP);
    }
}

/// A jug tips, and what it holds runs into what is made.
pub fn pour(set: &mut Set<'_>) {
    const FROM: i32 = 28;
    const TO: i32 = 74;
    board(set);
    let tip = set.go(12, FROM, 0, 2) - set.go(TO - 4, 90, 0, 2);
    let jug = ["jug.0", "jug.35", "jug.70"][at(tip, 3)];
    let (x, y) = (-2 + tip * 3, -7 - tip * 2);
    let id = set.taken(0);
    set.icon(set.work.makes, 7, TOP - 8);
    if set.in_(FROM - 2, TO) {
        // It starts at the lip and ends at the lip.
        let head = set.fall(FROM - 2, FROM + 6, y, 3);
        let tail = set.fall(TO - 8, TO, y, 3);
        for n in tail..head {
            let wave = (n + set.t / 2) % 5;
            let lean = (n - y).max(0) / 6;
            set.add(What::Crumb(id, wave), x + 1 + lean, n);
        }
        if set.t > FROM + 6 {
            for n in 0..4 {
                let age = (set.t + n * 5) % 10;
                set.add(
                    What::Crumb(id, 2),
                    9 + (n * 2 - 3) * age / 5,
                    2 - age * (10 - age) / 6,
                );
            }
        }
    }
    set.prop(jug, x, y);
}

/// A dasher goes up and down in a churn.
pub fn churn(set: &mut Set<'_>) {
    let half = set.t % 30;
    let up = match half {
        0..8 => 9 - half * 9 / 8,
        8..12 => 0,
        _ => (half - 12) * 9 / 18,
    };
    board(set);
    let x = -5;
    set.prop("dasher", x, -13 - up);
    set.prop("churn", x, -7);
    set.prop("hand.grip", x + 10, -20 - up);
    set.icon(set.work.makes, 14, TOP - 8);
    for when in [8, 38] {
        set.splash([Ink::Parchment, Ink::HeatTip], when, (x, -10));
    }
}

/// A quern's upper stone goes round by its peg; grain goes in, flour sifts
/// out all round.
pub fn mill<'a>(set: &mut Set<'a>) {
    const ACROSS: [i32; 16] = [10, 9, 7, 4, 0, -4, -7, -9, -10, -9, -7, -4, 0, 4, 7, 9];
    const NEARER: [i32; 16] = [0, 1, 2, 3, 3, 3, 2, 1, 0, -1, -2, -3, -3, -3, -2, -1];
    let id = set.taken(0);
    let step = at(set.t / 3, 16);
    let y = -3;
    set.prop("quern.low", 0, y);
    // What has sifted out lies round the foot.
    let heaps = [(-15, 9), (15, 9), (-9, 13), (10, 13), (0, 14)];
    for (n, (x, w)) in (0..).zip(heaps) {
        let foot = if n < 2 { 18 } else { 20 };
        for up in 0..4 {
            let ink = if up == 3 {
                Ink::HeatTip
            } else {
                Ink::Parchment
            };
            set.dot(ink, x, foot - up, (w - up * 4).max(1), 1);
        }
    }
    for n in 0..12 {
        let age = (set.t + n * 8) % 24;
        let x = n * 3 - 17;
        let edge = 6 + (17 - x.abs()) / 4;
        set.dot(Ink::Parchment, x, edge + age * age / 60, 1, 1);
    }
    set.prop("quern.top", 0, y);
    for n in [5, 11] {
        // The pecks on the stone go round with it.
        let (dx, dy) = (ACROSS[(step + n) % 16], NEARER[(step + n) % 16]);
        set.dot(Ink::Dim, dx * 9 / 10, y + dy, 2, 1);
    }
    let (px, py) = (ACROSS[step], NEARER[step]);
    let grain = |set: &mut Set<'a>| {
        for n in 0..4 {
            let age = (set.t + n * 6) % 24;
            set.add(What::Crumb(id, n), n % 3 - 1, -24 + age * age / 27);
        }
    };
    if py > 0 {
        grain(set);
    }
    set.prop("peg", px, y + py);
    if py <= 0 {
        grain(set);
    }
}

/// A saw goes through a board; its end drops off.
pub fn saw(set: &mut Set<'_>) {
    const THROUGH: i32 = 88;
    const CUT: i32 = 7;
    let slide = set.go(0, 14, -14, 0);
    let deep = (set.t - 16).clamp(0, THROUGH - 16) * 9 / (THROUGH - 16);
    let top = 2;
    set.prop("beam", CUT + slide, top);
    let drop = set.fall(THROUGH, THROUGH + 22, 0, 40);
    set.prop("offcut", CUT + slide + i32::from(drop > 0), top + drop);
    set.dot(Ink::Shade, CUT + slide, top + deep / 2, 1, deep);
    let stroke = if set.in_(16, THROUGH) {
        [0, 2, 4, 6, 7, 6, 4, 2, 0, -2, -4, -6, -7, -6, -4, -2][at((set.t - 16) * 16 / 18, 16)]
    } else {
        0
    };
    let away = set.go(0, 15, 42, 0) + set.go(THROUGH + 2, 114, 0, 42);
    let along = stroke - 2;
    let x = CUT + along * 82 / 100 - away * 5 / 10;
    let y = top + deep + along * 57 / 100 - away;
    set.tool("item.saw", "", 0, (x, y));
    if set.in_(20, THROUGH + 14) {
        for n in 0..9 {
            // Dust falls from the cut's foot.
            let age = (set.t + n * 5) % 24;
            let ink = if n % 3 == 0 {
                Ink::HeatTip
            } else {
                Ink::Vellum
            };
            let y = top + 10 + age * age / 40;
            set.dot(ink, CUT + (n % 5 - 2) * (6 + age) / 12, y, 1 + n % 2, 1);
        }
    }
    let heap = (set.t / 14).min(6);
    for up in 0..heap / 2 {
        set.dot(Ink::Vellum, CUT - 1, 23 - up, heap * 2 - up * 3, 1);
    }
}

/// A knife draws a long shaving off a stick, bare wood behind it.
pub fn carve(set: &mut Set<'_>) {
    const PASS: (i32, i32) = (18, 62);
    const LEFT: i32 = -17;
    let y = 5;
    let along = set.go(PASS.0, PASS.1, -5, 24);
    let next = set.t >= 78;
    // The next one comes as the bare one goes.
    let (seam, dy) = if next {
        (-5, set.go(78, 92, 30, 0))
    } else {
        (along, set.fall(66, 78, 0, 30))
    };
    set.prop("stick", seam, y + dy).shown = [LEFT, -super::FAR, 24, super::FAR];
    let off = set.go(64, 72, 0, 20) - set.go(86, 96, 0, 20);
    set.prop("hand.grip", -5 - off, y + 3);
    // The shaving curls up before the edge, then falls.
    let long = (along + 5) / 6;
    if set.in_(PASS.0, PASS.1) {
        for n in 0..long.clamp(1, 3) {
            let name = if n % 2 == 0 { "curl.0" } else { "curl.1" };
            set.prop(name, along + 2 + n * 3, y - 4 - n * 5);
        }
    }
    for n in 0..3 {
        let from = PASS.1 + n * 2;
        if set.in_(from, from + 26) {
            let x = 24 - n * 9 - (set.t - from) / 5;
            let fall = set.fall(from, from + 26, y - 6 - n * 2, 30);
            set.prop(if n % 2 == 0 { "curl.1" } else { "curl.0" }, x, fall);
        }
    }
    let lift = set.go(PASS.1, 72, 0, 16) - set.go(82, 96, 0, 16) + set.go(0, 14, 12, 0);
    let lift = if set.t >= 82 {
        lift + set.go(82, 96, 0, 12)
    } else {
        lift
    };
    let x = if set.t < PASS.1 {
        along
    } else {
        set.go(66, 92, 24, -5)
    };
    set.tool("item.carving_knife", "", 12, (x, y - lift));
}

/// Where a hammer that lands at each of `hits` is from its mark, and how it
/// is turned.
pub fn swung(set: &Set<'_>, hits: [i32; 3]) -> ((i32, i32), i32) {
    let next = hits.iter().find(|&&hit| set.t <= hit).copied();
    let last = hits.iter().rev().find(|&&hit| set.t > hit).copied();
    let raised = match (last, next) {
        (_, Some(hit)) if set.t > hit - 5 => set.fall(hit - 5, hit, 100, 0),
        (Some(hit), _) if set.t < hit + 14 => set.go(hit + 2, hit + 14, 0, 100),
        _ => 100,
    };
    let pose = match raised {
        0..20 => 0,
        20..55 => 20,
        55..85 => 40,
        _ => 60,
    };
    ((-raised * 7 / 100, -raised * 13 / 100), pose)
}

/// A hammer drives a nail into a board, three blows to each.
pub fn nail(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [20, 42, 64];
    const GAP: i32 = 12;
    let top = 9;
    let x = 8;
    let slide = set.go(74, 88, 0, -GAP);
    set.prop("board", 0, top + 5);
    set.prop("board", 0, top);
    for n in 1..4 {
        // The ones before, home.
        let x = x - GAP * n + slide;
        set.dot(Ink::Iron, x, top, 4, 1);
        set.dot(Ink::Shade, x, top + 1, 4, 1);
    }
    let sunk = i32::try_from(HITS.iter().filter(|&&hit| set.t >= hit).count()).unwrap_or(0);
    let head = top - 10 + [0, 3, 6, 9][at(sunk, 4)] - set.go(0, 10, 16, 0);
    set.prop("nail", x + slide, head).shown[3] = top + 1;
    let ((dx, dy), pose) = swung(set, HITS);
    // It is raised again to where the next one stands.
    let aim = head.max(top - 10) - set.go(74, 88, 0, 9);
    set.tool("item.hammer", "", pose, (x + dx, aim + dy));
    for hit in HITS {
        set.splash([Ink::HeatTip, Ink::Vellum], hit, (x, head));
    }
}

/// A hammer on hot metal, sparks flying.
pub fn forge(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [22, 48, 74];
    let face = 8;
    let struck = HITS.iter().any(|&hit| set.in_(hit, hit + 6));
    set.prop("anvil", 2, face);
    let squash = i32::from(struck);
    set.icon(set.work.makes, 3, face - 8 + squash);
    // It glows, and flares under each blow.
    let heat = if struck { 255 } else { 150 };
    set.add(What::Glow(if struck { 60 } else { 40 }, heat), 3, face - 7);
    let ((dx, dy), pose) = swung(set, HITS);
    set.tool("item.hammer", "", pose, (4 + dx, face - 11 + dy));
    for hit in HITS {
        set.splash([Ink::Heat2, Ink::HeatTip], hit, (4, face - 9));
        set.splash([Ink::HeatTip, Ink::Heat1], hit + 2, (3, face - 6));
    }
}

/// Two parts come together with a knock, and there it is.
pub fn fit(set: &mut Set<'_>) {
    const KNOCK: i32 = 38;
    let (left, right) = (set.taken(0), set.taken(1));
    board(set);
    let y = TOP - 9;
    if set.t < KNOCK {
        // Held near, then knocked home.
        let near = set.go(0, 16, 34, 13) + set.go(24, 32, 0, 3);
        let apart = near - set.fall(32, KNOCK, 0, 13);
        set.icon(left, -apart, y);
        set.icon(right, apart, y);
        return;
    }
    let hop = set.arc(KNOCK, KNOCK + 14, 5);
    let gone = set.fall(84, 100, 0, 40);
    let shine = u8::try_from(200 - (set.t - KNOCK).min(40) * 5).unwrap_or(0);
    set.add(What::Glow(56, shine), 0, y);
    set.icon(set.work.makes, 0, y - hop - gone);
    set.splash([Ink::HeatTip, Ink::Vellum], KNOCK, (0, y));
}

/// How a thing lies on the bench or in the fire: its icon's middle over the
/// board's top.
const LIES: i32 = 7;

/// A thing lies in the coals and glows, bellows blowing; what burns drops in
/// beside it.
pub fn heat(set: &mut Set<'_>) {
    const PUFFS: [&str; 3] = ["bellows.2", "bellows.1", "bellows.0"];
    const PLOP: i32 = 20;
    let breath = at(set.t % 30 / 5, 6);
    let blown = (1..4).contains(&breath);
    let x = 7;
    set.fire(15);
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, 12);
        set.icon(set.taken(0), x + 7, y).shown[3] = 12;
    }
    set.icon(set.work.makes, x, 4);
    // Brighter with each breath.
    set.add(What::Glow(if blown { 72 } else { 48 }, 230), x, 5);
    set.prop(PUFFS[breath.min(5 - breath)], -9, 14);
    set.splash([Ink::Heat2, Ink::HeatTip], PLOP, (x + 7, 10));
    for n in 0..4 {
        // Sparks go up past it.
        let age = (set.t + n * 11) % 44;
        let sway = [0, 1, 0, -1][at(age / 6, 4)];
        let ink = if n % 2 == 0 { Ink::HeatTip } else { Ink::Heat2 };
        set.dot(ink, x - 8 + n * 5 + sway, 8 - age * 2 / 3, 1, 1);
    }
}

/// A file goes back and forth over a thing on the bench, dust falling.
pub fn file(set: &mut Set<'_>) {
    const ALONG: [i32; 16] = [0, 3, 6, 8, 9, 8, 6, 3, 0, -3, -6, -8, -9, -8, -6, -3];
    board(set);
    let top = TOP - LIES - 8;
    set.icon(set.work.makes, 2, TOP - LIES);
    let along = ALONG[at(set.t / 5 * 2, 16)] - 2;
    // It bites on the way out, and is lifted a little on the way back.
    let back = i32::from(at(set.t / 5 * 2, 16) > 7);
    set.tool("item.file", "", 0, (along, top + 4 - back));
    for n in 0..8 {
        let age = (set.t + n * 10) % 40;
        if age < 26 {
            let ink = if n % 3 == 0 { Ink::Glint } else { Ink::Iron };
            let y = top + 6 + age * age / 44;
            set.dot(ink, 2 + (n % 5 - 2) * (8 + age / 2) / 4, y, 1, 1);
        }
    }
}

/// A glowing thing goes down into a tub, and comes up cold.
pub fn quench(set: &mut Set<'_>) {
    const IN: i32 = 30;
    const OUT: i32 = 66;
    let mouth = 3;
    let y = -17 + set.fall(18, IN, 0, 26) - set.go(OUT, 84, 0, 26);
    set.prop("tub.back", 0, mouth);
    let hot = u8::try_from(230 - set.go(IN - 4, IN + 16, 0, 230)).unwrap_or(0);
    let away = set.fall(92, 108, 0, 46) - set.go(0, 14, 46, 0);
    set.icon(set.work.makes, away, y).shown[3] = mouth + 3;
    if set.t < IN + 16 {
        set.add(What::Glow(44, hot), away, y.min(mouth));
    }
    set.prop("tub.front", 0, mouth);
    set.splash([Ink::Heat1, Ink::Parchment], IN - 2, (-4, mouth));
    set.splash([Ink::Heat2, Ink::Heat1], IN + 2, (5, mouth));
    if set.in_(IN, 96) {
        for x in [-9, 0, 9] {
            set.steam(x, mouth - 5);
        }
    }
}

/// A hand rubs a thing with a cloth, round and round, till it shines.
pub fn rub(set: &mut Set<'_>) {
    const ACROSS: [i32; 12] = [8, 7, 4, 0, -4, -7, -8, -7, -4, 0, 4, 7];
    const DOWN: [i32; 12] = [0, 1, 2, 2, 2, 1, 0, -1, -2, -2, -2, -1];
    const FROM: i32 = 22;
    const TO: i32 = 82;
    board(set);
    let y = TOP - LIES;
    set.icon(set.work.makes, 0, y);
    // First a little of what it is rubbed with.
    let id = set.taken(0);
    for n in 0..5 {
        let from = n * 3;
        if set.in_(from, from + 14) {
            let fall = set.fall(from, from + 14, -26, y - 6);
            set.add(What::Crumb(id, n), n * 3 - 6, fall);
        }
    }
    let step = at((set.t - FROM).max(0) / 3, 12);
    let away = set.go(8, FROM, 34, 0) + set.go(TO, 94, 0, 34);
    if set.in_(8, 94) {
        let (dx, dy) = (ACROSS[step], DOWN[step]);
        set.prop("cloth", dx, y - 5 + dy - away);
        set.prop("hand.down", dx, y - 6 + dy - away);
    }
    // It shines where the cloth has been.
    for (n, (from, x)) in (0..).zip([(40, -6), (58, 5), (74, -1)]) {
        if set.in_(from, from + 14) {
            let long = 1 + set.arc(from, from + 14, 3);
            set.dot(Ink::Glint, x, y - 8 + n * 3, long, 1);
            set.dot(Ink::Glint, x, y - 8 + n * 3, 1, long);
        }
    }
}

/// A hammer drives a chisel into a stone, chips flying, till what is made
/// stands there.
pub fn chisel(set: &mut Set<'_>) {
    const HITS: [i32; 3] = [20, 42, 64];
    const DONE: i32 = 66;
    let stone = set.taken(0);
    board(set);
    let y = TOP - LIES;
    let away = set.fall(80, 90, 0, 40) - set.go(0, 10, 40, 0);
    let shown = if set.t < DONE { stone } else { set.work.makes };
    set.icon(shown, -4 + away, y);
    if set.t >= DONE {
        return;
    }
    // The chisel leans on the stone's edge, and gives at each blow.
    let struck = HITS.iter().any(|&hit| set.in_(hit, hit + 4));
    let (x, top) = (6, y - 9 + i32::from(struck));
    let steel = set.work.tool.unwrap_or("item.stone_chisel");
    set.icon(steel, x, top);
    let ((dx, dy), pose) = swung(set, HITS);
    let hammer = What::Tool("item.hammer", "", pose);
    set.add(hammer, x + 5 + dx, top - 8 + dy);
    for hit in HITS {
        set.burst(stone, hit, (0, y - 4), TOP);
        set.splash([Ink::Vellum, Ink::Iron], hit, (2, y - 4));
    }
}

/// Clay drops on a turning wheel, and two hands draw it up into what is made.
pub fn throw(set: &mut Set<'_>) {
    const PLOP: i32 = 16;
    const UP: i32 = 58;
    const ACROSS: [i32; 12] = [15, 13, 8, 0, -8, -13, -15, -13, -8, 0, 8, 13];
    let top = 11;
    // The wheel, its near half lower, and two marks going round on it.
    for (dy, half, ink) in [
        (-2, 13, Ink::Tan),
        (-1, 17, Ink::Tan),
        (0, 18, Ink::Bark),
        (1, 17, Ink::Bark),
        (2, 13, Ink::Edge),
    ] {
        set.dot(ink, 0, top + dy, half * 2, 1);
    }
    set.dot(Ink::Edge, 0, top + 6, 6, 8);
    let step = at(set.t / 3, 12);
    for n in [0, 6] {
        let x = ACROSS[(step + n) % 12];
        let near = if (1..6).contains(&((step + n) % 12)) {
            1
        } else {
            -1
        };
        set.dot(Ink::Shade, x, top + near, 3, 1);
    }
    let clay = set.taken(0);
    let y = top - 8;
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, y);
        set.icon(clay, 0, y);
        return;
    }
    let away = set.fall(96, 108, 0, 44);
    let made = set.t >= UP;
    let thing = if made { set.work.makes } else { clay };
    // It wobbles till it is centred.
    let wobble = if set.t < 36 {
        [0, 1, 0, -1][at(set.t / 3, 4)]
    } else {
        0
    };
    set.icon(thing, wobble, y - away);
    set.splash([Ink::Tan, Ink::Bark], PLOP, (0, top - 2));
    // The hands close in, rise with the clay, and let go.
    let apart = 24 - set.go(PLOP, 30, 0, 13) + set.go(82, 96, 0, 24);
    let rise = set.go(34, UP, 0, 7) - set.go(UP, 80, 0, 4);
    if set.t < 96 {
        set.prop("hand.down", -apart, y - 6 - rise);
        set.prop("hand.down", apart, y - 6 - rise).flip = true;
    }
}

/// A needle goes through a thing and comes up again, a stitch further each
/// time, its thread behind it.
pub fn sew(set: &mut Set<'_>) {
    const STITCH: i32 = 24;
    const STITCHES: i32 = 4;
    board(set);
    let y = TOP - LIES;
    set.icon(set.work.makes, 0, y);
    let n = set.t / STITCH;
    let from = n * STITCH;
    let place = |n: i32| -7 + n * 4;
    // The stitches made, then the thread from the last one to the needle.
    for done in 0..n {
        set.dot(Ink::Parchment, place(done), y - 1, 2, 1);
        set.dot(Ink::Shade, place(done), y, 2, 1);
    }
    let last = n == STITCHES - 1;
    let on = if last { -4 * (STITCHES - 1) } else { 4 };
    let x = place(n) + set.go(from + 14, from + STITCH, 0, on);
    let up = 11 - set.go(from, from + 6, 0, 11) + set.go(from + 8, from + 14, 0, 11);
    let eye = (x + 3, y - up - 5);
    for step in 0..6 {
        let ink = if step == 0 { Ink::Glint } else { Ink::Iron };
        let at = y - up + 1 - step;
        if at < y {
            set.dot(ink, x + step / 2, at, 1, 1);
        }
    }
    for step in 1..5 {
        let (sx, sy) = (place(n - 1) + 1, y - 2);
        let tx = sx + (eye.0 - sx) * step / 5;
        let ty = sy + (eye.1 - sy) * step / 5 + [0, 2, 3, 2, 0][at(step, 5)];
        set.dot(Ink::Parchment, tx, ty, 1, 1);
    }
    set.prop("hand.grip", eye.0 + 4, eye.1 - 3);
}

/// Two strands wind round each other over what they make.
pub fn twist(set: &mut Set<'_>) {
    const ROUND: [i32; 12] = [0, 2, 4, 5, 4, 2, 0, -2, -4, -5, -4, -2];
    let turned = set.t / 3;
    set.icon(set.work.makes, 0, 9);
    for (strand, inks) in [(0, [Ink::Tan, Ink::Dim]), (6, [Ink::Parchment, Ink::Tan])] {
        for n in -12..=12 {
            let place = at((n + turned + strand).rem_euclid(12), 12);
            // The one in front is lighter.
            let ink = inks[usize::from(ROUND[(place + 3) % 12] < 0)];
            set.dot(ink, n * 2, ROUND[place] - 9, 2, 2);
        }
    }
    let pull = [0, 1, 2, 1][at(set.t / 9, 4)];
    set.prop("hand.grip", 26 + pull, -11);
    set.prop("hand.grip", -26 - pull, -11).flip = true;
}

/// Something drops in a mortar, and is ground.
pub fn stir(set: &mut Set<'_>) {
    const PLOP: i32 = 18;
    const ROUND: [i32; 8] = [0, 2, 3, 2, 0, -2, -3, -2];
    let bowl = set.work.tool.unwrap_or("item.mortar");
    let mouth = 0;
    let goes_in = set.taken(set.turn);
    if set.t < PLOP {
        let y = set.fall(0, PLOP, -34, mouth + 2);
        set.icon(goes_in, 0, y).shown[3] = mouth;
    }
    let step = at((set.t - 26).max(0) / 4, 8);
    let sway = if set.in_(26, 90) { ROUND[step] } else { 0 };
    set.icon(bowl, sway / 2, 5);
    set.burst(goes_in, 40, (0, mouth), 12);
    set.burst(goes_in, 66, (0, mouth), 12);
}
