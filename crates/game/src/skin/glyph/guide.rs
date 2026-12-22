//! The painter of the guide's note ([`crate::shell::guide`]): a slip of
//! vellum pinned to the sidebar's strap, where it lies on no page, with its
//! goal's picture, name and how, and how much of it is done. A click on it
//! goes there; its close mark puts it away. It comes up as it changes, and
//! a goal just met glints.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::shell::guide::item;
use crate::skin::space::{GAP, S1, S2};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, Tone, motion, widget};
use crate::view::GuideView;

/// Its picture's tray.
const TRAY: i32 = 44;
/// How far it comes up from, and the ticks it takes.
const RISE: (i32, u32) = (8, 14);
/// The height of the bar of a goal that is counted.
const BAR_H: i32 = 10;
/// Its close mark's side.
const CLOSE: i32 = 28;

/// Paints `view` over `r`, its sidebar's room for it.
pub fn paint(skin: &dyn Skin, view: &GuideView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    if r.h < 2 * TRAY {
        return;
    }
    let up = RISE.0 - motion::ease_out(view.age, RISE.1, RISE.0);
    let low = if view.done { 0 } else { up / 2 * 2 };
    let r = Rect::new(r.x, r.y + low, r.w, r.h - RISE.0);
    let mut kit = Kit::new(skin, look, buf);
    kit.vellum(r, false);
    kit.buf.hit(r, widget::GUIDE, item::GO);
    let tray = Rect::new(r.x + GAP, r.y + GAP, TRAY, TRAY);
    kit.item(&view.icon.id, false, tray, Rim::Common);
    let close = Rect::new(r.x + r.w - CLOSE - S2, r.y + S2, CLOSE, CLOSE);
    let (left, right) = (r.x + GAP, r.x + r.w - GAP);
    // The note's largest letters its name fits in.
    let room = right - left;
    let faces = [Face::Name, Face::Action];
    let fits = |face: &Face| kit.width(*face, &view.title) <= room;
    let face = faces.into_iter().find(fits).unwrap_or(Face::Action);
    let line = Rect::new(left, tray.y + TRAY + S1, room, kit.line_height(Face::Name));
    let title = kit.fitted(face, &view.title, room);
    kit.text(face, &title, left, kit.middle(face, line), Ink::Script);
    let beside = tray.x + TRAY + S2;
    let count = Rect::new(beside, tray.y, close.x - beside, TRAY);
    if view.done {
        kit.spark(tray.x + TRAY - S1, tray.y + S1);
        let y = kit.middle(Face::Action, count);
        kit.text(Face::Action, &view.how, beside, y, Ink::ScriptCoin);
    } else {
        let y = line.y + line.h;
        let how = Rect::new(left, y, room, r.y + r.h - y);
        kit.text_wrapped(Face::Note, &view.how, how, Ink::ScriptDim);
        if view.progress.1 > 1 {
            let y = kit.middle(Face::Action, count);
            kit.text(Face::Action, &view.count, beside, y, Ink::ScriptCoin);
            let bar = Rect::new(left, r.y + r.h - S2 - BAR_H, room / 2 * 2, BAR_H);
            kit.bar(bar, view.progress.0, view.progress.1, Tone::Kept);
        }
    }
    kit.button(
        &view.close,
        close,
        Press::Quiet,
        (widget::GUIDE, item::CLOSE),
    );
}
