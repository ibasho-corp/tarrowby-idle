//! The painter of the game's menu ([`crate::shell::pause`]): the whole
//! world darkened under it (a click there resumes), a patch of leather in
//! the middle with its close mark, its rows as wide buttons, and under
//! them how the save went.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::hover;
use super::modal::{TITLE, close_mark, heading};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::pause::PauseView;
use crate::skin::space::{PAD, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, target, widget};

/// How bright the world stays under the menu.
const DARKER: f32 = 0.35;
/// The box's width in cells.
const COLS: i32 = 40;
/// A row's height, and from one to the next.
const ROW: (i32, i32) = (36, 44);

/// Paints `view` over `buf`.
pub fn paint(skin: &dyn Skin, view: &PauseView, look: &Look, buf: &mut GlyphBuffer) {
    buf.fade(DARKER);
    let whole = Region::whole(buf);
    target(buf, &whole, widget::MODAL, hit::OUTSIDE);
    let rows = i32::try_from(view.rows.len()).unwrap_or(0);
    let tall = TITLE + rows * ROW.1 + 2 * S2 + 24;
    let boxed = whole.centered(COLS, (tall + whole.cell.1 - 1) / whole.cell.1);
    let r = boxed.px();
    if r.w < 8 * S3 || r.h < TITLE {
        return;
    }
    target(buf, &boxed, widget::MODAL, hit::BOX);
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    heading(&mut kit, &view.title, r, Ink::Copper);
    close_mark(&mut kit, &view.close, r);
    let mut y = r.y + TITLE;
    for (item, (_, label)) in (0..).zip(&view.rows) {
        let at = Rect::new(r.x + PAD + S2, y, r.w - 2 * (PAD + S2), ROW.0);
        let press = if item == 0 { Press::Main } else { Press::Quiet };
        kit.button(label, at, press, (widget::MODAL, item));
        y += ROW.1;
    }
    let ink = if view.failed { Ink::Danger } else { Ink::Dim };
    kit.text_center(Face::Note, &view.note, r, y, ink);
    hover::paint(skin, look, buf);
}
