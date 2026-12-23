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
    let bits = scene(work, now);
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
                scene(work, t),
                scene(work, t + length * round),
                "{motion:?}"
            );
        }
        // Hands and tools are where they were, not in the middle of things.
        let hands = |t: u64| {
            let bits = scene(work, t).into_iter();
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
        if work.motion.strikes() {
            return;
        }
        let sizes: &[(i32, i32)] = if work.motion.outdoors() {
            &[(218, 84), (304, 188)]
        } else {
            &[(104, 104)]
        };
        for &(w, h) in sizes {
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
            for bit in scene(work, now) {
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
            let bits = scene(work, t);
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
    assert!(baskets > 0);
}
