//! The painter of the title ([`crate::title`]): a painted place that
//! moves a little (the clouds drift, the smoke climbs, the fire and the
//! lamp flicker, fireflies come and go over the grass), the game's name
//! struck in copper over the sky, its line under it, and the menu's rows
//! as buttons on the grass; or, while a question is asked, the question on
//! a patch of leather in their place.
//!
//! Without the title's pictures (the public files) all of it stands on the
//! shell's dark hide. A console too small for that layout stacks the same
//! lines in its middle, in smaller letters.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::text::Shadow;
use shuyi::ui::frame::{Layer, PxRect, Sprite, WidgetKey};

use super::hover;
use crate::shell::modal::hit;
use crate::skin::place::{Part, TitlePlace};
use crate::skin::space::{MARGIN, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, motion, widget};
use crate::title::TitleView;

/// Console pixels to one of the scene's.
const ZOOM: i32 = 2;
/// The smallest console the full layout stands on.
const FULL: (i32, i32) = (1024, 640);
/// Where the full layout's lines are: their middle from the left, the
/// name's top, and the menu's.
const NAME_AT: (i32, i32) = (400, 36);
/// The menu's middle from the left, and its foot from the console's.
const MENU_AT: (i32, i32) = (400, 40);
/// A menu row's size, and from one to the next.
const ROW: (i32, i32, i32) = (264, 38, 46);
/// How far the name's copper stands off the sky, in pixels.
const DEPTH: i32 = 5;
/// The ticks the clouds take to move one of the scene's pixels.
const DRIFT: u64 = 24;
/// The ticks a picture of the fire, of the smoke, shows.
const FIRE_TICKS: u64 = 7;
/// The same for the smoke.
const SMOKE_TICKS: u64 = 9;
/// Fireflies: where each floats about, in the scene's pixels, and how long
/// it takes to glow once.
const FIREFLIES: [(i32, i32, u64); 9] = [
    (150, 292, 420),
    (196, 270, 530),
    (232, 304, 610),
    (286, 276, 470),
    (318, 322, 560),
    (346, 286, 640),
    (506, 334, 500),
    (560, 338, 590),
    (270, 338, 450),
];
/// Sparks off the hearth: how far from its middle each climbs, and its
/// time.
const SPARKS: [(i32, u64); 6] = [(-9, 0), (6, 23), (-3, 51), (11, 74), (2, 98), (-13, 121)];
/// How long a spark climbs.
const SPARK_TICKS: u64 = 140;

/// Paints `view` over the whole of `buf`.
pub fn paint(skin: &dyn Skin, view: &TitleView, look: &Look, buf: &mut GlyphBuffer) {
    let whole = buf.pixel_bounds();
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(whole);
    match skin.art().and_then(|art| art.title()) {
        Some(place) => scene(&mut kit, place, look, whole),
        None => kit.strap(whole),
    }
    if whole.w >= FULL.0 && whole.h >= FULL.1 {
        full(&mut kit, view, look, whole);
    } else {
        stacked(&mut kit, view, whole);
    }
    hover::paint(skin, look, buf);
}

/// The place, its foot and middle on `whole`'s.
fn scene(kit: &mut Kit<'_>, place: &TitlePlace, look: &Look, whole: PxRect) {
    let now = look.now();
    let origin = (
        whole.x + (whole.w - place.size.0 * ZOOM) / 2,
        whole.y + whole.h - place.size.1 * ZOOM,
    );
    let at = |x: i32, y: i32| (origin.0 + x * ZOOM, origin.1 + y * ZOOM);
    let put = |kit: &mut Kit<'_>, part: &Part, shift: i32| {
        let src = PxRect::from(part.picture.rect);
        let (x, y) = at(part.to.0 + shift, part.to.1);
        let dest = Rect::new(x, y, src.w * ZOOM, src.h * ZOOM);
        kit.buf
            .add_sprite(Sprite::new(part.picture.image, src, dest, Layer::Under));
    };
    put(kit, &place.sky, 0);
    let wide = place.size.0.max(1);
    let drift = turn(now / DRIFT, u64::from(wide.unsigned_abs()));
    put(kit, &place.clouds, drift);
    put(kit, &place.clouds, drift - wide);
    put(kit, &place.land, 0);
    if let Some(smoke) = frame(&place.smoke, now / SMOKE_TICKS) {
        put(kit, smoke, 0);
    }
    if let Some(fire) = frame(&place.fire, now / FIRE_TICKS) {
        put(kit, fire, 0);
    }
    let part = i32::from(motion::flicker(now));
    for (n, &(x, y, size)) in place.lights.iter().enumerate() {
        let (x, y) = at(x, y);
        let most = if n == 0 { 105 } else { 85 };
        kit.glow(x, y, size * ZOOM, strength(most * part / 100));
    }
    if let Some(&(x, y, _)) = place.lights.first() {
        for (aside, late) in SPARKS {
            let age = turn(now + late, SPARK_TICKS);
            let sway = motion::pulse(now + late * 3, 46, 4);
            let (x, y) = at(x + aside + sway, y - age / 4);
            let ink = if age < 60 { Ink::Heat1 } else { Ink::Heat3 };
            if age < 128 {
                kit.fill(Rect::new(x, y, ZOOM, ZOOM), ink);
            }
        }
    }
    for (n, &(x, y, period)) in FIREFLIES.iter().enumerate() {
        let late = 97 * u64::try_from(n).unwrap_or(0);
        let lit = motion::pulse(now + late, period, 300) - 120;
        if lit <= 0 {
            continue;
        }
        let over = motion::pulse(now + late * 5, 900, 26);
        let up = motion::pulse(now + late * 7, 700, 12);
        let (x, y) = at(x + over, y - up);
        kit.glow(x + 1, y + 1, 44, strength(lit));
        kit.fill(Rect::new(x, y, ZOOM, ZOOM), Ink::HeatTip);
    }
}

/// The picture of `parts` shown at `step`.
fn frame(parts: &[Part], step: u64) -> Option<&Part> {
    let of = u64::try_from(parts.len()).ok().filter(|&n| n > 0)?;
    parts.get(usize::try_from(step % of).ok()?)
}

/// `n` counted round `of`.
fn turn(n: u64, of: u64) -> i32 {
    i32::try_from(n % of.max(1)).unwrap_or(0)
}

/// `n` as a light's strength.
fn strength(n: i32) -> u8 {
    u8::try_from(n.clamp(0, 255)).unwrap_or(u8::MAX)
}

/// The name in `face`, its middle at `mid`: copper with a lit edge, stood
/// off what is behind it.
fn name(kit: &mut Kit<'_>, look: &Look, face: Face, words: &str, mid: i32, y: i32) {
    let x = mid - kit.width(face, words) / 2;
    kit.text_on_scene(face, words, x, y + DEPTH, Ink::Heat4);
    kit.text_on_scene(face, words, x, y, Ink::Heat4);
    if let Some((font, mut style)) = look.letters().font(face) {
        style.color = Some(look.ink(Ink::Copper));
        style.layer = Layer::Under;
        style.shadow = Some(Shadow::new(look.ink(Ink::HeatTip), 0, -2));
        kit.buf.add_text(font, words, (x, y), &style);
    }
}

/// The whole layout, for a console it fits.
fn full(kit: &mut Kit<'_>, view: &TitleView, look: &Look, whole: PxRect) {
    let mid = whole.x + NAME_AT.0;
    let room = 2 * (NAME_AT.0 - MARGIN);
    let face = [Face::Title, Face::Display]
        .into_iter()
        .find(|&face| kit.width(face, &view.title) <= room)
        .unwrap_or(Face::Head);
    let words = kit.fitted(face, &view.title, room);
    let y = whole.y + NAME_AT.1;
    name(kit, look, face, &words, mid, y);
    let y = y + kit.line_height(face) - S2;
    let line = kit.fitted(Face::Name, &view.subtitle, room);
    let x = mid - kit.width(Face::Name, &line) / 2;
    kit.text_on_scene(Face::Name, &line, x, y, Ink::Parchment);

    let made = kit.width(Face::Note, &view.made_with);
    kit.text_on_scene(
        Face::Note,
        &view.made_with,
        whole.x + whole.w - made - MARGIN,
        whole.y + whole.h - kit.line_height(Face::Note) - S1,
        Ink::Tan,
    );

    let mid = whole.x + MENU_AT.0;
    let foot = whole.y + whole.h - MENU_AT.1;
    if view.asking.is_some() {
        question(kit, view, Rect::new(mid - 220, foot - 148, 440, 136));
        return;
    }
    let rows = i32::try_from(view.menu.items.len()).unwrap_or(0);
    let said = view.message.is_some() || view.menu.items.iter().any(|i| i.note.is_some());
    let extra = if said { S4 } else { 0 };
    let top = foot - rows * ROW.2 - extra;
    menu(kit, view, (mid, top), extra);
}

/// The menu's rows from `top`, their middle at `mid`: buttons, a row's
/// note under it, and `extra` of room after the first for one.
fn menu(kit: &mut Kit<'_>, view: &TitleView, (mid, top): (i32, i32), extra: i32) {
    let mut y = top;
    let (w, h, step) = ROW;
    for (item, row) in (0..).zip(&view.menu.items) {
        let at = Rect::new((mid - w / 2) / 2 * 2, y / 2 * 2, w, h);
        let press = match (row.enabled, row.focused) {
            (false, _) => Press::Off,
            (true, true) => Press::Main,
            (true, false) => Press::Quiet,
        };
        let label = view.labels.get(usize::try_from(item).unwrap_or(0));
        kit.button(
            label.map_or("", String::as_str),
            at,
            press,
            (view.menu.widget, item),
        );
        y += step;
        if item > 0 {
            continue;
        }
        if let Some(note) = view.message.as_ref().or(row.note.as_ref()) {
            let wrong = view.message.is_some();
            let ink = if wrong { Ink::Danger } else { Ink::Tan };
            let x = mid - kit.width(Face::Note, note) / 2;
            kit.text_on_scene(Face::Note, note, x, at.y + h + 2, ink);
            y += extra;
        }
    }
}

/// The question over `r`, a patch of leather, its answers along its foot.
fn question(kit: &mut Kit<'_>, view: &TitleView, r: PxRect) {
    let Some(asking) = &view.asking else {
        return;
    };
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    kit.buf.hit(r, widget::MODAL, hit::BOX);
    let inside = Rect::new(r.x + PAD, r.y + PAD, r.w - 2 * PAD, r.h - 2 * PAD);
    let mut y = inside.y;
    for line in kit.lines(Face::Body, &asking.text, inside.w) {
        kit.text_center(Face::Body, &line, inside, y, Ink::Parchment);
        y += kit.line_height(Face::Body);
    }
    let count = i32::try_from(asking.answers.len()).unwrap_or(1).max(1);
    let w = ((inside.w - (count - 1) * S3) / count) / 2 * 2;
    let mut x = inside.x;
    for (item, answer) in (0..).zip(&asking.answers) {
        let at = Rect::new(x, inside.y + inside.h - ROW.1, w, ROW.1);
        let press = if answer.focused {
            Press::Main
        } else {
            Press::Danger
        };
        let on: (WidgetKey, u32) = (widget::MODAL, item);
        kit.button(&answer.label, at, press, on);
        x += w + S3;
    }
}

/// The lines one under the other in the middle of a small `whole`.
fn stacked(kit: &mut Kit<'_>, view: &TitleView, whole: PxRect) {
    let room = whole.w - 2 * S2;
    let face = [Face::Display, Face::Head, Face::Name]
        .into_iter()
        .find(|&face| kit.width(face, &view.title) <= room)
        .unwrap_or(Face::Note);
    let rows = i32::try_from(view.menu.items.len()).unwrap_or(0);
    let said = view.message.is_some() || view.menu.items.iter().any(|i| i.note.is_some());
    let extra = if said { S4 } else { 0 };
    let heads = kit.line_height(face) + kit.line_height(Face::Note) + S2;
    let tall = heads + rows * ROW.2 + extra;
    let y = whole.y + ((whole.h - tall) / 2).max(0);
    let words = kit.fitted(face, &view.title, room);
    kit.text_center(face, &words, whole, y, Ink::Copper);
    let line = kit.fitted(Face::Note, &view.subtitle, room);
    kit.text_center(
        Face::Note,
        &line,
        whole,
        y + kit.line_height(face),
        Ink::Tan,
    );
    let mid = whole.x + whole.w / 2;
    if view.asking.is_some() {
        let w = room.min(440);
        question(kit, view, Rect::new(mid - w / 2, y + heads, w, 160));
    } else {
        menu(kit, view, (mid, y + heads), extra);
    }
}
