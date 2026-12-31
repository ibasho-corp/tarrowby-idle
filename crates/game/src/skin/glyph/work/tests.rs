//! Every motion of the game's own actions, at every tick.

use super::*;
use crate::view::HoverRef;
use shuyi::prelude::{Cell, ConsoleSpec, Rgb};

/// Runs `check` on the work of one action, and of one step of an upgrade, of
/// each motion in the game's content, by both the first and the last tool it can be done with.
fn each_motion(mut check: impl FnMut(&Work<'_>)) {
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut seen = Vec::new();
    for (_, def) in data.own.actions.iter() {
        for last in [false, true] {
            let work = Work::shown(&data.own, def, last);
            if !seen.contains(&(work.motion, last)) {
                seen.push((work.motion, last));
                check(&work);
            }
        }
    }
    for (_, profile) in data.own.improve.iter() {
        for work in Work::steps(&data.own, profile, "item.hatchet") {
            if !seen.contains(&(work.motion, true)) || work.tool.is_some() {
                seen.push((work.motion, true));
                check(&work);
            }
        }
    }
    assert!(seen.len() > 8, "{seen:?}");
}

/// The bits of `work` that show in a card's window.
fn seen(work: &Work<'_>, now: u64) -> Vec<String> {
    let room = |b: &&Bit<'_>| b.x.abs() < 50 && b.y.abs() < 24;
    let bits = scene(work, Stage::default(), now);
    bits.iter().filter(room).map(|b| format!("{b:?}")).collect()
}

#[test]
fn a_motion_ends_where_it_starts_and_brings_the_next_thing() {
    each_motion(|work| {
        let motion = work.motion;
        let (length, _) = motion.script();
        assert!((54..=132).contains(&length), "{motion:?}: 1 to 2 seconds");
        let length = u64::try_from(length).unwrap();
        // The same again once everything it brings and takes has been round.
        let round = (work.brings.len() * work.takes.len().max(1) * 2) as u64;
        for t in [0, 7, length / 2, length - 1] {
            assert_eq!(
                scene(work, Stage::default(), t),
                scene(work, Stage::default(), t + length * round),
                "{motion:?}"
            );
        }
        // Hands and tools are where they were, not in the middle of things.
        let hands = |t: u64| {
            let bits = scene(work, Stage::default(), t).into_iter();
            let held = |b: &Bit<'_>| match b.what {
                What::Prop(name) => name.starts_with("hand"),
                What::Tool(..) => true,
                _ => false,
            };
            bits.filter(held).map(|b| (b.x, b.y)).collect::<Vec<_>>()
        };
        for (a, b) in hands(length - 1).into_iter().zip(hands(length)) {
            let apart = (a.0 - b.0).abs().max((a.1 - b.1).abs());
            let out = a.0.abs().min(b.0.abs()) > 60 || a.1.max(b.1) < -24;
            assert!(out || apart <= 8, "{motion:?} jumps: {a:?} {b:?}");
        }
        if !motion.strikes() {
            assert!(
                seen(work, 0) != seen(work, length * 2 / 5),
                "{motion:?} moves"
            );
        }
    });
}

#[test]
fn nothing_of_a_motion_leaves_its_window() {
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let black = Rgb::new(0, 0, 0);
    each_motion(|work| {
        if work.motion == Motion::Swing {
            return;
        }
        for &(w, h) in sizes(work.motion) {
            let within = Rect::new(80, 64, w, h);
            for now in 0..264 {
                let look = Look::of(&ctx).pointed(None::<HoverRef>, false).at(now);
                let empty = Cell::new(' ', black, black);
                let mut buf = GlyphBuffer::with_spec(ConsoleSpec::text(60, 20), empty);
                paint(skin.as_ref(), work, within, &look, &mut buf);
                buf.seal();
                let (sprites, flat) = (buf.sprites(), buf.overlays());
                let drawn = sprites.iter().map(|s| s.clip);
                for r in drawn.chain(flat.iter().map(|o| o.rect)) {
                    assert_eq!(both(r, within), r, "{:?} at {now}", work.motion);
                }
            }
        }
    });
}

#[test]
fn every_prop_and_pose_has_its_picture_and_its_letter() {
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let letters = crate::skin::GlyphSkin::game();
    each_motion(|work| {
        for now in 0..264 {
            for bit in scene(work, Stage::default(), now) {
                match bit.what {
                    What::Prop(name) => {
                        let kind = name.split('.').next().unwrap_or(name);
                        assert!(letters.has(&format!("prop.{kind}")), "{name}");
                        let drawn = skin.art().is_none_or(|art| art.prop(name).is_some());
                        assert!(drawn, "{name} is not drawn");
                    }
                    What::Tool(icon, part, pose) if skin.art().is_some() => {
                        let drawn = held(skin.as_ref(), icon, part, pose).is_some();
                        assert!(drawn, "{icon} {part} {pose} is not drawn");
                    }
                    _ => {}
                }
            }
        }
    });
}

/// What goes in the basket is over the middle of it when it is let go, and
/// falls down its middle (ticket 0382).
#[test]
fn what_is_picked_drops_into_the_middle_of_the_basket() {
    let mut baskets = 0;
    each_motion(|work| {
        let (length, _) = work.motion.script();
        let falls = (0..u64::try_from(length).unwrap()).filter_map(|t| {
            let bits = scene(work, Stage::default(), t);
            let basket = |b: &Bit<'_>| b.what == What::Prop("basket.back");
            let at = bits.iter().position(basket)?;
            let front = bits
                .iter()
                .rposition(|b| b.what == What::Prop("basket.front"))?;
            // Hidden behind the rim: it is going in.
            let thing = bits[at..front].iter().rfind(|b| {
                matches!(b.what, What::Icon(_)) && b.shown[3] > bits[at].y && b.shown[3] < FAR
            })?;
            (thing.y > bits[at].y).then_some((thing.x, bits[at].x))
        });
        let falls: Vec<_> = falls.collect();
        if let Some(&(x, middle)) = falls.last() {
            baskets += 1;
            // A leap may be a pixel short of its end on its last tick.
            assert!((x - middle).abs() <= 1, "{:?}: {x}", work.motion);
        }
    });
    // What is picked is in the private files.
    assert!(baskets > 0 || !crate::has_private_files());
}

/// No card and no recipe shows the sign of a missing picture, whatever it
/// takes and gives: each icon of its work is there, in both skins (ticket
/// 0658).
#[test]
fn no_work_shows_the_sign_of_a_missing_picture() {
    use crate::skin::glyph::UNKNOWN;
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let letters = crate::skin::GlyphSkin::game();
    let drawn = |id: &str| skin.art().is_none() || skin.picture_of(id).is_some();
    let mut wrong = Vec::new();
    for (_, def) in data.own.actions.iter() {
        for last in [false, true] {
            let work = Work::shown(&data.own, def, last);
            let icons = work.brings.iter().chain(&work.takes).copied();
            for id in icons.chain([work.makes]).chain(work.tool) {
                if id == UNKNOWN || !letters.has(id) || !drawn(id) {
                    wrong.push(format!("{}: {id}", def.id));
                }
            }
        }
    }
    wrong.dedup();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a motion's working end is: a prop or a tool by the start of its
/// name, a thing's icon, or a drop.
#[derive(Clone, Copy, Debug)]
enum End {
    Named(&'static str),
    Icon,
    Drop(Ink),
}

/// What it meets: the focus, which is where the card's picture has its mark,
/// a prop by the start of its name, or a thing.
#[derive(Clone, Copy, Debug)]
enum On {
    Focus,
    Named(&'static str),
    Icon,
}

/// At a tick, an end, with the point of it that works, is on something, in
/// the box round that: left, top, right, foot.
type Meets = (u64, End, (i32, i32), On, [i32; 4]);

/// Where each motion's tool or hand meets its work. A new motion says it too:
/// this list has no other arm.
fn meets(motion: Motion) -> Option<Meets> {
    use End::{Drop, Icon, Named as By};
    use On::{Focus, Named as Of};
    const ON: On = On::Icon;
    const THING: [i32; 4] = [-8, -8, 8, 8];
    const SPOT: [i32; 4] = [-2, -2, 4, 2];
    let tool = By("item.");
    Some(match motion {
        // The icon of a tool that has no work of its own: `live` tests it.
        Motion::Swing => return None,
        Motion::Fell | Motion::Mine => (30, tool, (0, 0), Focus, SPOT),
        Motion::Pick => (36, By("hand.grip"), (5, 0), ON, THING),
        Motion::Cut => (50, tool, (-20, 0), Focus, [-6, -9, 6, 9]),
        Motion::Dig => (27, tool, (0, 13), Focus, [-3, 9, 3, 22]),
        Motion::Grub => (44, By("hand.grip"), (5, 0), Focus, [-5, 0, 5, 14]),
        Motion::Rod => (62, By("bobber"), (0, 0), Focus, [16, 4, 20, 12]),
        Motion::Spear => (42, tool, (0, 0), Focus, [6, 6, 20, 26]),
        Motion::Trap => (10, tool, (0, 0), Focus, [0, 6, 8, 30]),
        Motion::Scoop => (44, By("hand.cup"), (0, 0), ON, THING),
        Motion::Pan => (10, tool, (0, -2), ON, THING),
        Motion::Pot => (40, By("spoon"), (0, 0), Of("item."), [-12, -3, 12, 5]),
        Motion::Roast => (46, By("fork"), (0, 0), ON, THING),
        Motion::Bake => (44, By("peel"), (0, 0), ON, [-8, 0, 8, 10]),
        Motion::Knead => (16, By("pin"), (0, 0), Of("rolled"), [-17, -12, 17, 12]),
        Motion::Chop => (24, tool, (0, 0), Of("board"), [-22, -2, 22, 2]),
        Motion::Pour => (50, By("jug"), (0, 0), ON, [-8, -24, 8, 0]),
        Motion::Churn => (10, By("churn"), (0, 18), Of("board"), [-23, -1, 23, 2]),
        Motion::Mill => (10, By("peg"), (0, 0), Of("quern.top"), [-13, -5, 13, 5]),
        Motion::Saw => (40, tool, (0, 0), Of("beam"), [-7, -2, 7, 10]),
        Motion::Carve => (40, tool, (0, 0), Of("stick"), [-26, -2, 26, 4]),
        Motion::Nail => (20, tool, (0, 0), Of("nail"), [-3, -4, 3, 2]),
        Motion::Forge => (22, tool, (0, 0), ON, THING),
        Motion::Smelt | Motion::Heat => (10, By("bellows"), (0, 0), Of("fire"), [-14, -8, 14, 10]),
        Motion::Fit => (37, Icon, (0, 0), ON, THING),
        Motion::File => (20, tool, (0, 0), ON, [-8, -9, 8, 0]),
        Motion::Quench => (40, Icon, (0, 0), Of("tub.front"), [-17, -2, 17, 14]),
        Motion::Dip => (22, Icon, (0, 0), Of("tub.front"), [-17, -2, 17, 14]),
        Motion::Rub => (40, By("cloth"), (0, 0), ON, [-9, -8, 9, 8]),
        Motion::Lay => (62, tool, (0, 0), Focus, [-14, -2, 8, 16]),
        Motion::Break => (26, tool, (0, 0), ON, THING),
        Motion::Wall => (38, tool, (0, 0), ON, [-7, -9, 7, 0]),
        Motion::Throw => (50, By("hand.shape"), (0, 0), ON, THING),
        Motion::Chisel => (
            26,
            By("item.hammer"),
            (0, 0),
            Of("item.stone_chisel"),
            [-3, -15, 3, -10],
        ),
        Motion::Sew => (7, tool, (0, 0), ON, THING),
        Motion::Spin => (30, tool, (0, 0), Focus, [-1, -5, 1, 4]),
        Motion::Twist => (50, By("turner"), (0, 0), Focus, [-1, 16, 1, 18]),
        Motion::Stir => (
            40,
            By("pestle"),
            (0, 0),
            Of("mortar.front"),
            [-10, 0, 10, 13],
        ),
        Motion::Mix => (40, By("spoon"), (0, 0), Of("bowl.front"), [-14, -4, 14, 6]),
        Motion::Weave => (12, By("shuttle"), (0, 0), Of("loom"), [-15, -17, 15, 17]),
        Motion::Scrape => (20, tool, (0, 0), ON, [-9, -9, 9, 0]),
        Motion::Treat => (40, Icon, (0, 0), ON, [-8, -14, 8, -6]),
        Motion::Shoot => (50, By("arrow"), (0, 0), Focus, [-2, -2, 2, 2]),
        Motion::Milk => (4, Drop(Ink::Parchment), (0, 0), Focus, [-8, -2, 8, 2]),
        Motion::Wash => (
            60,
            By("hand.hold"),
            (0, 0),
            Of("gold_pan"),
            [-21, -3, 21, 3],
        ),
        Motion::Sift => (60, By("hand.hold"), (0, 0), Of("sieve"), [-21, -3, 21, 3]),
        Motion::Feed => (50, By("hen.peck"), (-15, -4), Focus, [-10, -6, 12, 3]),
        Motion::Groom => (20, By("brush"), (0, 0), Focus, [-10, -2, 10, 2]),
        Motion::Shear => (40, By("shears"), (0, 0), Focus, [-10, -2, 10, 2]),
        Motion::Offer => (60, By("hand.offer"), (0, 0), Focus, [-7, -3, 2, 4]),
        Motion::Shoe => (20, tool, (0, 0), Focus, [-2, -2, 2, 2]),
        Motion::Trim => (26, tool, (0, 0), Focus, [-10, -2, 10, 2]),
        Motion::Tap => (25, Drop(Ink::Heat1), (0, 0), Focus, [-2, -4, 2, 2]),
        Motion::Peel => (40, tool, (-20, 0), Focus, [-5, -14, 5, 14]),
        Motion::Pluck => (40, By("hand.grip"), (5, 0), ON, THING),
        Motion::Lop => (48, tool, (-20, 4), ON, THING),
    })
}

/// How far a point may be from what it should touch, in the art's pixels.
const NEAR: i32 = 3;

/// The hand or the tool is on its work when it does it: none floats beside
/// it (ticket 0658).
#[test]
fn each_tool_meets_what_it_works_on() {
    each_motion(|work| {
        let Some((tick, end, (dx, dy), on, [left, top, right, foot])) = meets(work.motion) else {
            return;
        };
        let bits = scene(work, Stage::default(), tick);
        let named = |b: &Bit<'_>, start: &str| match b.what {
            What::Prop(name) => name.starts_with(start),
            // Of stone or of any metal.
            What::Tool(name, ..) => name.replacen("crude_", "", 1).starts_with(start),
            _ => false,
        };
        let icon = |b: &Bit<'_>| matches!(b.what, What::Icon(_) | What::Slice(..));
        let ends = bits.iter().filter(|b| match end {
            End::Named(start) => named(b, start),
            End::Icon => icon(b),
            End::Drop(ink) => matches!(b.what, What::Dot(i, ..) if i == ink),
        });
        let mut on: Vec<(i32, i32)> = match on {
            On::Focus => vec![(0, 0)],
            On::Named(start) => bits
                .iter()
                .filter(|b| named(b, start))
                .map(|b| (b.x, b.y))
                .collect(),
            On::Icon => bits
                .iter()
                .filter(|b| icon(b))
                .map(|b| (b.x, b.y))
                .collect(),
        };
        if matches!((end, on.len()), (End::Icon, 2)) && work.motion == Motion::Fit {
            // Each part to the other, not to itself.
            on.pop();
        }
        let off = ends.flat_map(|b| {
            let (x, y) = (b.x + dx, b.y + dy);
            on.iter().map(move |&(ox, oy)| {
                let across = (ox + left - x).max(x - ox - right).max(0);
                across.max((oy + top - y).max(y - oy - foot).max(0))
            })
        });
        let off = off.min();
        assert!(
            off.is_some_and(|off| off <= NEAR),
            "{:?} at tick {tick}: its tool is {off:?} pixels from its work",
            work.motion
        );
    });
}

/// The part of a card's picture a hand hides, round its middle: the arm goes
/// off to the left, or up.
fn hides(name: &str) -> Option<[i32; 4]> {
    Some(match name {
        "hand.open" | "hand.grip" | "hand.cup" => [-72, -9, 12, 9],
        "hand.offer" | "hand.empty" => [-72, -4, 3, 6],
        "hand.sow" => [-6, -48, 6, 4],
        "hand.hold" => [-40, -6, 8, 48],
        _ => return None,
    })
}

/// No hand is over an animal's head, in any card, at any tick (ticket 0659);
/// and each work that has to meet something of its card's picture has a mark
/// there.
#[test]
fn no_hand_covers_an_animals_head() {
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let Some(art) = skin.art() else { return };
    let mut heads = 0;
    let mut wrong = Vec::new();
    for (_, def) in data.own.actions.iter() {
        let work = Work::shown(&data.own, def, false);
        if !work.motion.outdoors() {
            continue;
        }
        let mark = art.mark(&def.id);
        if work.motion.has_a_mark() && mark.is_none() {
            wrong.push(format!(
                "{}: {:?} with no mark in its picture",
                def.id, work.motion
            ));
        }
        let Some(mark) = mark else { continue };
        heads += mark.heads.len();
        let (length, _) = work.motion.script();
        for now in 0..u64::try_from(length).unwrap() {
            for bit in scene(&work, Stage::default(), now) {
                let What::Prop(name) = bit.what else { continue };
                let Some([mut left, top, mut right, foot]) = hides(name) else {
                    continue;
                };
                if bit.flip {
                    (left, right) = (-right, -left);
                }
                let (x, y) = (mark.at.0 + bit.x, mark.at.1 + bit.y);
                for &(hx, hy, w, h) in &mark.heads {
                    let over =
                        x + left < hx + w && x + right > hx && y + top < hy + h && y + foot > hy;
                    if over {
                        wrong.push(format!("{}: {name} over a head at tick {now}", def.id));
                    }
                }
            }
        }
    }
    wrong.dedup_by_key(|w| w.split(" at tick").next().unwrap_or("").to_owned());
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(heads > 0);
}

/// Panning keeps the time of its job's bar: empty hands at neither end, and
/// what is found gone to the tray as the job is done (ticket 0657).
#[test]
fn panning_goes_with_the_jobs_bar() {
    let tray = Rect::new(150, 40, 72, 72);
    for of in [120, 300, 540] {
        let at = |done: u32| {
            let mut work = Work::on(Motion::Wash, None, None, "item.rock_crystal");
            work = work.on_card("pan_brook", Some((done, of)), tray);
            // The clock's own time changes nothing.
            let bits = |now| format!("{:?}", scene(&work, Stage::default(), now));
            assert_eq!(bits(0), bits(77));
            scene(&work, Stage::default(), 0)
                .iter()
                .map(|b| (format!("{:?}", b.what), b.x, b.y))
                .collect::<Vec<_>>()
        };
        let find = |bits: &[(String, i32, i32)]| {
            let mut found = bits.iter().filter(|b| b.0.contains("rock_crystal"));
            found.next().map(|b| (b.1, b.2))
        };
        assert_eq!(find(&at(of / 2)), None, "nothing found half way");
        assert!(find(&at(of * 8 / 10)).is_some(), "it lies in the pan");
        let (x, y) = find(&at(of * 94 / 100 - 1)).unwrap();
        let (tx, ty) = Stage::default().tray;
        assert!((x - tx).abs() <= NEAR && (y - ty).abs() <= NEAR, "{x}, {y}");
        assert_eq!(find(&at(of - 1)), None);
        // The last picture of a job and the first of the next are the same.
        let pan =
            |bits: &[(String, i32, i32)]| bits.iter().find(|b| b.0.contains("gold_pan")).cloned();
        let (last, first) = (pan(&at(of - 1)).unwrap(), pan(&at(0)).unwrap());
        assert_eq!((last.0, last.1), (first.0, first.1));
        assert!((last.2 - first.2).abs() <= 1);
    }
}

/// A tool of each metal is in the hand in its own metal wherever the iron one
/// is drawn, and one with no picture is held as the plain tool, never as
/// nothing (ticket 0666).
#[test]
fn a_tool_is_held_in_its_own_metal() {
    const METALS: [&str; 5] = [
        "bronze",
        "steel",
        "hard_silver",
        "black_bronze",
        "sky_steel",
    ];
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    if skin.art().is_none_or(|a| a.prop("item.saw.0").is_none()) {
        return;
    }
    let mut poses = std::collections::BTreeSet::new();
    each_motion(|work| {
        for now in 0..264 {
            for bit in scene(work, Stage::default(), now) {
                if let What::Tool(icon, part, pose) = bit.what {
                    let ends = |m: &&&str| icon.ends_with(&format!("_{m}"));
                    let metal = METALS.iter().find(ends);
                    let plain = metal.map_or(icon, |m| &icon[..icon.len() - m.len() - 1]);
                    poses.insert((plain.replace("crude_", ""), part, pose));
                }
            }
        }
    });
    let mut kinds = std::collections::BTreeSet::new();
    for (icon, part, pose) in poses {
        let Some(iron) = held(skin.as_ref(), &icon, part, pose) else {
            continue;
        };
        let unknown = held(skin.as_ref(), &format!("{icon}_of_glass"), part, pose);
        assert_eq!(unknown, Some(iron), "{icon} {part} {pose}");
        let looks = METALS.map(|m| held(skin.as_ref(), &format!("{icon}_{m}"), part, pose));
        if looks.iter().all(|l| *l == Some(iron)) {
            continue;
        }
        kinds.insert(icon.clone());
        for (n, look) in looks.iter().enumerate() {
            assert!(look.is_some() && *look != Some(iron), "{icon} {n} {pose}");
            assert!(!looks[..n].contains(look), "{icon} {n} {part} {pose}");
        }
    }
    assert!(kinds.len() >= 12, "{kinds:?}");
}

/// Where each picture's own pixels are: its box in it, from its middle, in
/// the art's pixels. Nothing round them counts.
#[derive(Default)]
struct Drawn {
    images: std::collections::BTreeMap<&'static str, shuyi::assets::image::Image>,
    boxes: std::collections::BTreeMap<String, [i32; 4]>,
}

impl Drawn {
    /// The box of the pixels of `picture`: left, top, right, foot.
    fn of(&mut self, picture: Picture) -> [i32; 4] {
        let key = format!("{picture:?}");
        if let Some(found) = self.boxes.get(&key) {
            return *found;
        }
        let path = picture.image.path();
        let image = self.images.entry(path).or_insert_with(|| {
            crate::skin::ground::decoded(&crate::game().bundle(), picture.image)
                .unwrap_or_else(|| panic!("{path} can't be read"))
        });
        let r = PxRect::from(picture.rect);
        let across = usize::try_from(image.width).unwrap();
        let mut found = [FAR, FAR, -FAR, -FAR];
        for (y, x) in (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (y, x))) {
            let at = usize::try_from(y).unwrap() * across + usize::try_from(x).unwrap();
            if image.rgba[at * 4 + 3] > 0 {
                let (dx, dy) = (x - r.x - r.w / 2, y - r.y - r.h / 2);
                let [left, top, right, foot] = found;
                found = [
                    left.min(dx),
                    top.min(dy),
                    right.max(dx + 1),
                    foot.max(dy + 1),
                ];
            }
        }
        self.boxes.insert(key, found);
        found
    }
}

/// The hand itself in a hand's picture, its cuff too: the arm comes from
/// outside, so it is always cut.
fn without_its_arm(name: &str) -> Option<[i32; 4]> {
    Some(match name {
        "hand.open" => [-32, -9, 2, 9],
        "hand.grip" => [-28, -8, 0, 8],
        "hand.cup" => [-21, -4, 12, 12],
        "hand.shape" => [-15, -5, 1, 5],
        "hand.offer" | "hand.empty" => [-24, -8, 6, 8],
        "hand.sow" => [-8, -8, 8, 8],
        "hand.hold" => [-12, -10, 12, 14],
        _ => return None,
    })
}

/// What runs out of the picture for good: a long handle held from outside, and
/// a wall or a road that goes on.
fn goes_on(motion: Motion, name: &str) -> bool {
    match motion {
        Motion::Fell | Motion::Mine | Motion::Spear => name.starts_with("item."),
        Motion::Wall | Motion::Lay => name == "a thing",
        _ => false,
    }
}

/// How much of it, a percent, may be out of the picture at work: a pail stands
/// as low as the animal's feet, which are at the picture's foot.
fn may_lose(name: &str) -> i32 {
    if name == "pail.front" { 60 } else { 24 }
}

/// The most ticks in a row that a hand may be cut by more than it may lose: it
/// comes in and goes out, and does no work so.
const HAND_CUT: u32 = 30;
/// The same for a tool, a prop or a thing.
const THING_CUT: u32 = 60;

/// How large the pictures of `motion` are, on every page that has one.
fn sizes(motion: Motion) -> &'static [(i32, i32)] {
    match motion {
        Motion::Lay | Motion::Break => &[super::super::roads::WORK],
        _ if motion.outdoors() => &super::super::cards::AT_WORK,
        _ => &[(104, 104)],
    }
}

/// How much of a bit the picture shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Seen {
    #[default]
    Out,
    Cut,
    Whole,
}

/// How a bit stood until now: the last that wasn't cut, and whether it has been cut
/// since.
#[derive(Clone, Copy, Debug, Default)]
struct Stands {
    from: Option<Seen>,
    cut: bool,
}

impl Stands {
    /// Whether it was cut by the edge and has gone back to where it came from: food
    /// thrown up against the edge, or fingers that only look in. What comes in or goes
    /// out passes the edge once.
    fn turns_back(&mut self, how: Seen) -> bool {
        if how == Seen::Cut {
            self.cut = true;
            return false;
        }
        let back = self.cut && self.from == Some(how);
        *self = Stands {
            from: Some(how),
            cut: false,
        };
        back
    }
}

/// Whether `name` is a hand or a thing, which the edge may cut only on its way in or out.
fn may_not_turn(name: &str) -> bool {
    name == "a thing" || name == "hand"
}

/// The first `n` words of a picture's name.
fn words(name: &str, n: usize) -> String {
    let mut parts = name.split('.');
    let own: Vec<&str> = (0..n).filter_map(|_| parts.next()).collect();
    own.join(".")
}

#[test]
fn nothing_at_work_stands_cut_by_the_pictures_edge() {
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let Some(art) = skin.art() else { return };
    let mut drawn = Drawn::default();
    let mut faults = std::collections::BTreeMap::new();
    for (_, def) in data.own.actions.iter() {
        let work = Work::shown(&data.own, def, false);
        let (length, _) = work.motion.script();
        let edge = edge(work.motion);
        for &(w, h) in sizes(work.motion) {
            let within = Rect::new(0, 0, w, h);
            let room = Rect::new(edge, edge, w - 2 * edge, h - 2 * edge);
            let (focus, stage) = set_in(skin.as_ref(), &work, within, room);
            let mut runs = std::collections::BTreeMap::new();
            let mut stood = std::collections::BTreeMap::<(String, usize), Stands>::new();
            // Twice round, so that what goes on over the end counts whole.
            for now in 0..u64::try_from(length).unwrap() * 2 {
                let mut cut = std::collections::BTreeSet::new();
                let mut there = std::collections::BTreeMap::<(String, usize), Seen>::new();
                for bit in scene(&work, stage, now) {
                    let (name, picture) = match bit.what {
                        What::Prop(name) => (name, art.prop(name)),
                        What::Tool(icon, part, pose) => {
                            let own = held(skin.as_ref(), icon, part, pose);
                            (icon, own.or_else(|| skin.picture_of(icon)))
                        }
                        What::Icon(icon) => ("a thing", skin.picture_of(icon)),
                        _ => continue,
                    };
                    let Some(picture) = picture else { continue };
                    let own = without_its_arm(name).unwrap_or_else(|| drawn.of(picture));
                    let [mut left, top, mut right, foot] = own;
                    if bit.flip {
                        (left, right) = (-right, -left);
                    }
                    let shows = Rect::new(
                        focus.0 + (bit.x + left).max(bit.shown[0]) * ZOOM,
                        focus.1 + (bit.y + top).max(bit.shown[1]) * ZOOM,
                        ((bit.x + right).min(bit.shown[2]) - (bit.x + left).max(bit.shown[0]))
                            * ZOOM,
                        ((bit.y + foot).min(bit.shown[3]) - (bit.y + top).max(bit.shown[1])) * ZOOM,
                    );
                    let seen = both(shows, room);
                    // A prop's frames are one prop, and a hand that lets go is that hand.
                    let one = words(name, 2);
                    let same = words(name, if name.starts_with("hand.") { 1 } else { 2 });
                    let nth = there.keys().filter(|(other, _)| *other == same).count();
                    let lost = 100
                        - (seen.w * seen.h * 100)
                            .checked_div(shows.w * shows.h)
                            .unwrap_or(0);
                    // The foot of a thing is behind a basket or in the ground, and an arm
                    // comes over the edge: of these some may be lost.
                    let sides =
                        (shows.x, shows.y, shows.x + shows.w) != (seen.x, seen.y, seen.x + seen.w);
                    let how = match () {
                        () if seen.w <= 0 || seen.h <= 0 => Seen::Out,
                        () if lost > may_lose(name) || sides && same != "hand" => Seen::Cut,
                        () => Seen::Whole,
                    };
                    there.insert((same, nth), how);
                    let much = how == Seen::Cut && lost > may_lose(name);
                    if much && !goes_on(work.motion, name) {
                        cut.insert(one);
                    }
                }
                for key in stood
                    .keys()
                    .chain(there.keys())
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let how = there.get(&key).copied().unwrap_or(Seen::Out);
                    let turned_back = stood.entry(key.clone()).or_default().turns_back(how);
                    if turned_back && may_not_turn(&key.0) && !goes_on(work.motion, &key.0) {
                        let said = format!("{} turns back at the edge", key.0);
                        faults.insert((def.id.clone(), said, (w, h)), 1);
                    }
                }
                runs.retain(|name, _| cut.contains(name));
                for name in cut {
                    let run = runs.entry(name.clone()).or_insert(0);
                    *run += 1;
                    let hand = name.starts_with("hand.");
                    if *run > if hand { HAND_CUT } else { THING_CUT } {
                        faults.insert((def.id.clone(), name, (w, h)), *run);
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "cut by the edge: {faults:#?}");
}

/// A thread runs from the fiber to the spindle, and a cord from what its
/// strands are of to the stick that turns them, with no gap, at every tick
/// (ticket 0718).
#[test]
fn a_thread_and_a_cord_are_never_broken() {
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let skin = crate::skin::of(&ctx.game);
    let Some(art) = skin.art() else { return };
    let mut drawn = Drawn::default();
    let mut lines = 0;
    for (_, def) in data.own.actions.iter() {
        let work = Work::shown(&data.own, def, false);
        if !matches!(work.motion, Motion::Spin | Motion::Twist) {
            continue;
        }
        let (length, _) = work.motion.script();
        for now in 0..u64::try_from(length).unwrap() {
            let bits = scene(&work, Stage::default(), now);
            // From where to where what is named so shows, down the middle.
            let mut span = |start: &str| {
                let named = |b: &&Bit<'_>| match b.what {
                    What::Prop(name) | What::Tool(name, ..) => name.starts_with(start),
                    _ => false,
                };
                let bit = bits.iter().find(named)?;
                let picture = match bit.what {
                    What::Prop(name) => art.prop(name),
                    What::Tool(icon, part, pose) => held(skin.as_ref(), icon, part, pose),
                    _ => None,
                };
                let [_, top, _, foot] = drawn.of(picture?);
                let (top, foot) = (bit.y + top, bit.y + foot);
                Some((bit.x, top.max(bit.shown[1]), foot.min(bit.shown[3])))
            };
            let parts: &[&str] = if work.motion == Motion::Spin {
                &["thread", "item."]
            } else {
                &["loop", "strands", "twisted", "turner"]
            };
            let Some(first) = span(parts[0]) else {
                continue;
            };
            let fiber = bits.iter().find(|b| matches!(b.what, What::Icon(_)));
            let fiber = fiber.unwrap_or_else(|| panic!("{}: a thread of nothing", def.id));
            // An icon's own pixels end a little over its foot.
            assert!(first.1 <= fiber.y + 6, "{} at {now}: off its fiber", def.id);
            if now < 12 {
                // It is still coming down.
                continue;
            }
            lines += 1;
            let mut foot = first.2;
            for part in &parts[1..] {
                let next = span(part).unwrap_or_else(|| panic!("{}: no {part}", def.id));
                assert_eq!(next.0, first.0, "{} at {now}: {part}", def.id);
                assert!(next.1 <= foot, "{} at {now}: a gap over {part}", def.id);
                foot = next.2;
            }
        }
    }
    assert!(lines > 0);
}

/// The thread a needle draws is one line from the seam to its eye, not dots
/// (ticket 0718).
#[test]
fn a_needles_thread_is_one_line() {
    let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    let mut seen = 0;
    for (_, def) in data.own.actions.iter() {
        let work = Work::shown(&data.own, def, false);
        if work.motion != Motion::Sew {
            continue;
        }
        seen += 1;
        for now in 0..u64::try_from(work.motion.script().0).unwrap() {
            let bits = scene(&work, Stage::default(), now);
            let dots = bits
                .iter()
                .filter(|b| matches!(b.what, What::Dot(Ink::Parchment, 1, 1)));
            let thread: Vec<_> = dots.map(|b| (b.x, b.y)).collect();
            assert!(thread.len() > 8, "{} at {now}", def.id);
            for two in thread.windows(2) {
                let (across, down) = (two[1].0 - two[0].0, two[1].1 - two[0].1);
                assert!(
                    across.abs() <= 1 && down.abs() <= 1,
                    "{} at {now}: a gap at {two:?}",
                    def.id
                );
            }
        }
    }
    // What is sewn is in the private files.
    assert!(seen > 0 || !crate::has_private_files());
}
