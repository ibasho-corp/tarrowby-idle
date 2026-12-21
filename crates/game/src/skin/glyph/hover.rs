//! What the pointer is over, lit (ADR-0011: hover takes the place of a
//! keyboard's focus): a card or a slot by a line round it, a row, a tab or
//! a button by a lighter ground. Painted last, from the hits the painters
//! recorded, so everything a click reaches lights up without its painter
//! knowing.

use shuyi::prelude::{Cell, GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay, PxRect};

use crate::shell::modal::hit;
use crate::skin::{Ink, Look, widget};
use crate::view::HoverRef;
use crate::view::header::MENU;

/// How far a row's ground goes to the frames' colour.
const LIGHTER: f32 = 0.45;

/// Lights what `over` names in the frame painted in `buf`.
pub fn paint(over: Option<HoverRef>, look: &Look, buf: &mut GlyphBuffer) {
    let Some(over) = over else {
        return;
    };
    let found = buf.hits().iter().rev().find(|h| over.is(h)).copied();
    let Some(found) = found else {
        return;
    };
    match found.widget {
        widget::CARD | widget::SLOT => outline(found.rect, look.ink(Ink::Lit), buf),
        widget::HEADER if found.item != MENU => {}
        widget::MODAL if matches!(found.item, hit::BOX | hit::OUTSIDE) => {}
        _ => lighten(found.rect, look, buf),
    }
}

/// A one-pixel line round the pixels `px`.
pub fn outline(px: PxRect, color: shuyi::prelude::Rgb, buf: &mut GlyphBuffer) {
    for edge in [
        Rect::new(px.x, px.y, px.w, 1),
        Rect::new(px.x, px.y + px.h - 1, px.w, 1),
        Rect::new(px.x, px.y, 1, px.h),
        Rect::new(px.x + px.w - 1, px.y, 1, px.h),
    ] {
        buf.add_overlay(Overlay::new(edge, color, Layer::Over));
    }
}

/// The quiet grounds of the cells under `px`, lighter; a lit one (a tab
/// shown, a row picked) stays.
fn lighten(px: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let quiet = [Ink::Ground, Ink::Panel, Ink::Well].map(|ink| look.ink(ink));
    let (cw, ch) = buf.spec().cell_px();
    for y in px.y / ch..(px.y + px.h) / ch {
        for x in px.x / cw..(px.x + px.w) / cw {
            let Some(cell) = buf.get(x, y).filter(|c| quiet.contains(&c.bg)) else {
                continue;
            };
            let bg = cell.bg.lerp(look.ink(Ink::Edge), LIGHTER);
            buf.set(x, y, Cell { bg, ..*cell });
        }
    }
}
