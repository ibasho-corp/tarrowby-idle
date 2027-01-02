//! What makes the skill pages' work look alive, shared by the cards and
//! the workbench: a card's painted place ([`place`]), the tool that swings
//! at it ([`strike`]) with what flies off, and the embers off a bar's hot
//! end ([`embers`]). Everything moves from the look's time alone, so any
//! moment of it can be drawn and tested.

use shuyi::assets::image::Picture;
use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, PxRect, Sprite};

use crate::skin::space::S2;
use crate::skin::{Ink, Kit, Look, Skin, motion};

/// A swing, from one blow to the next, in ticks.
pub const SWING: u64 = 54;
/// How far into a swing the blow lands: the tool is raised slowly until
/// [`FALL`] ticks before it.
pub const BLOW: u64 = 30;
/// How long the tool falls.
pub const FALL: u64 = 6;
/// How long what a blow throws up flies.
const FLIGHT: i32 = 22;
/// The tool in the picture: a 16-pixel icon at three times.
pub const TOOL: i32 = 48;
/// What flies off a blow: how far right and up each goes, in halves of a
/// pixel a tick, and its size.
const CHIPS: [(i32, i32, i32); 8] = [
    (-5, 9, 6),
    (-2, 12, 4),
    (3, 11, 6),
    (6, 8, 4),
    (-7, 6, 4),
    (1, 8, 6),
    (8, 11, 4),
    (-4, 14, 2),
];
/// How long a place shakes after a blow.
const JOLT: u64 = 4;
/// The embers off a bar: how far each drifts, and when in the second it
/// leaves.
const EMBERS: [(i32, u64); 5] = [(-7, 0), (5, 13), (-2, 25), (9, 37), (1, 49)];

/// How bright a place is, of 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hour {
    /// Something runs there: all its light.
    Lit,
    /// The same, and each blow of a tool knocks it aside.
    Struck,
    /// It can be started.
    Dusk,
    /// It can't be yet: night, its shapes still to be seen.
    Night,
}

impl Hour {
    const fn light(self) -> u8 {
        match self {
            Hour::Lit | Hour::Struck => 255,
            Hour::Dusk => 218,
            Hour::Night => 104,
        }
    }
}

/// The part of `picture` that fills `room`, and how many console pixels to
/// one of its own: two, or four for a picture too low to fill it at two.
/// From its middle, or for a page's band a stretch of its own for each
/// `nth` thing on the page.
fn part(picture: Picture, room: PxRect, nth: i32) -> (PxRect, i32) {
    let low = PxRect::from(picture.rect).h * 2 < room.h;
    part_at(picture, room, nth, if low { 4 } else { 2 })
}

/// The same at a `zoom` of its own.
fn part_at(picture: Picture, room: PxRect, nth: i32, zoom: i32) -> (PxRect, i32) {
    let all = PxRect::from(picture.rect);
    let (w, h) = ((room.w / zoom).min(all.w), (room.h / zoom).min(all.h));
    let spare = all.w - w;
    let x = if spare > 2 * w {
        (spare / 2 + nth * w * 2 / 3).rem_euclid(spare).max(1)
    } else {
        spare / 2
    };
    // Its foot matters more than its sky.
    let part = Rect::new(all.x + x, all.y + (all.h - h) * 2 / 3, w, h);
    (part, zoom)
}

/// Paints the picture `name` over `r` from twice as near as [`place`] does, and darker: a
/// thing that outgrew its window. Without a picture, as [`place`] does.
pub fn near(
    skin: &dyn Skin,
    (name, page): (&str, &str),
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let Some(picture) = skin.art().and_then(|art| art.card(name)) else {
        place(skin, (name, page, 0), r, Hour::Dusk, look, buf);
        return;
    };
    let mut kit = Kit::new(skin, look, buf);
    kit.fill(r, Ink::Hide);
    let (src, zoom) = part_at(picture, r, 0, 4);
    let (w, h) = (src.w * zoom, src.h * zoom);
    let dest = Rect::new(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h);
    let mut sprite = Sprite::new(picture.image, src, dest, Layer::Under);
    sprite.brightness = NEAR;
    kit.buf.add_sprite(sprite);
    kit.window(r);
}

/// The light on what [`near`] paints.
const NEAR: u8 = 180;

/// Paints the place of action `action`, the `n`th of page `page`, over
/// `r`: its own picture, a stretch of its page's band, or dark hide with
/// neither.
pub fn place(
    skin: &dyn Skin,
    (action, page, n): (&str, &str, i32),
    r: PxRect,
    hour: Hour,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    kit.fill(r, Ink::Hide);
    let own = skin.art().and_then(|art| match hour {
        Hour::Lit | Hour::Struck => art.card_at_work(action),
        Hour::Dusk | Hour::Night => art.card(action),
    });
    if let Some(picture) = own.or_else(|| skin.art().and_then(|art| art.scene(page))) {
        let (mut src, zoom) = part(picture, r, n);
        if hour == Hour::Struck && src.x > i32::try_from(picture.rect.x).unwrap_or(0) {
            src.x -= jolt(look.now());
        }
        // What a cut leaves over is under the window's frame.
        let (w, h) = (src.w * zoom, src.h * zoom);
        let dest = Rect::new(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, w, h);
        let mut sprite = Sprite::new(picture.image, src, dest, Layer::Under);
        sprite.brightness = hour.light();
        kit.buf.add_sprite(sprite);
    }
    kit.window(r);
}

/// Where the pixel `(x, y)` of action `action`'s own picture is on the
/// console, when [`place`] paints it over `r`; nothing without one.
pub fn spot(skin: &dyn Skin, action: &str, r: PxRect, (x, y): (i32, i32)) -> Option<(i32, i32)> {
    let picture = skin.art()?.card_at_work(action)?;
    let all = PxRect::from(picture.rect);
    let (src, zoom) = part(picture, r, 0);
    let (left, top) = (
        r.x + (r.w - src.w * zoom) / 2,
        r.y + (r.h - src.h * zoom) / 2,
    );
    let (dx, dy) = (x - (src.x - all.x), y - (src.y - all.y));
    Some((left + dx * zoom, top + dy * zoom))
}

/// How far a place is knocked aside at `now`, in its own pixels.
const fn jolt(now: u64) -> i32 {
    if now % SWING >= BLOW && now % SWING < BLOW + JOLT {
        1
    } else {
        0
    }
}

/// Where the tool is at `now` from where its blow lands: raised to the
/// left and up, then down fast.
fn swing(now: u64) -> (i32, i32) {
    let at = now % SWING;
    let up = if at < BLOW - FALL {
        motion::ease_out(clip(at), clip(BLOW - FALL), 12)
    } else if at < BLOW {
        12 * i32::try_from(BLOW - at).unwrap_or(0) / i32::try_from(FALL).unwrap_or(1)
    } else {
        0
    };
    (-up, -2 * up)
}

/// `n` on the art's pixels, which are two of the console's.
const fn even(n: i32) -> i32 {
    n / 2 * 2
}

/// `n` ticks as the motions count them.
fn clip(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// How a page's tool is swung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swing {
    /// What a blow throws up.
    pub chip: Ink,
    /// Whether it comes from the right: a tool whose picture has its head
    /// at the left.
    pub from_right: bool,
}

/// Paints the tool `icon` swinging at `(x, y)`, where its blow lands, and
/// what each blow throws up, inside `within`.
pub fn strike(
    skin: &dyn Skin,
    icon: Option<&str>,
    (x, y): (i32, i32),
    within: PxRect,
    how: Swing,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let now = look.now();
    let mut kit = Kit::new(skin, look, buf);
    let age = i32::try_from(now % SWING).unwrap_or(0) - i32::try_from(BLOW).unwrap_or(0);
    if (0..FLIGHT).contains(&age) {
        if age < 5 {
            kit.glow_in(x, y, 90, 200, within);
        }
        for (right, up, side) in CHIPS {
            let (right, up) = (right * age / 2, up * age / 2 - age * age * 3 / 8);
            let bit = Rect::new(even(x + right), even(y - up), side, side);
            if within.contains(bit.x, bit.y) && within.contains(bit.x + bit.w, bit.y + bit.h) {
                kit.fill(Rect::new(bit.x, bit.y + 2, bit.w, bit.h), Ink::Shade);
                kit.fill(bit, how.chip);
            }
        }
    }
    if let Some(icon) = icon {
        let (dx, dy) = swing(now);
        let left = if how.from_right {
            x - S2 - dx
        } else {
            x - TOOL + S2 + dx
        };
        kit.icon(icon, false, Rect::new(left, y - TOOL / 2 + dy, TOOL, TOOL));
    }
}

/// Paints embers rising off `(x, y)`, a bar's hot end.
pub fn embers(skin: &dyn Skin, (x, y): (i32, i32), look: &Look, buf: &mut GlyphBuffer) {
    const LIFE: u32 = 46;
    let mut kit = Kit::new(skin, look, buf);
    for (drift, from) in EMBERS {
        let age = clip((look.now() + from) % 60);
        if age >= LIFE {
            continue;
        }
        let up = motion::rise(age, LIFE, 34);
        let across = drift * i32::try_from(age).unwrap_or(0) / 46;
        let ink = match age {
            0..12 => Ink::HeatTip,
            12..26 => Ink::Heat2,
            26..38 => Ink::Heat3,
            _ => Ink::Heat4,
        };
        let at = Rect::new(even(x + across), even(y - up), 2, 2);
        kit.fill(at, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swing_rises_slowly_and_falls_fast_onto_its_mark() {
        assert_eq!(swing(0), (0, 0));
        assert_eq!(swing(BLOW - FALL), (-12, -24), "at its highest");
        assert!(swing(BLOW - 1).1 > -24 / 2, "nearly down");
        assert_eq!(swing(BLOW), (0, 0), "the blow lands");
        assert_eq!(swing(SWING * 7 + 5), swing(5), "again and again");
        assert_eq!((jolt(BLOW - 1), jolt(BLOW), jolt(BLOW + JOLT)), (0, 1, 0));
    }

    #[test]
    fn a_picture_fills_its_room_and_never_leaves_its_sheet() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let skin = crate::skin::of(&ctx.game);
        let Some(band) = skin.art().and_then(|art| art.scene("mining")) else {
            return;
        };
        let all = PxRect::from(band.rect);
        for n in 0..40 {
            for (room, want) in [((218, 86), (109, 43, 2)), ((304, 188), (76, 47, 4))] {
                let (src, zoom) = part(band, Rect::new(0, 0, room.0, room.1), n);
                assert_eq!((src.w, src.h, zoom), want);
                assert!(src.x >= all.x && src.x + src.w <= all.x + all.w, "{n}");
                assert!(src.y >= all.y && src.y + src.h <= all.y + all.h, "{n}");
            }
        }
    }
}
