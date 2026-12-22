//! The glyph skin's painter of the game's menu ([`crate::shell::pause`]):
//! the whole world darkened under it (a click there resumes), a modal's
//! box in the middle with its close mark, its rows as wide buttons, and
//! under them how the save went.

use shuyi::prelude::{Cell, GlyphBuffer, Rect};

use super::hover;
use super::modal::{close_mark, heading};
use super::shell::{cols, print_to};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::pause::PauseView;
use crate::skin::{FrameKind, Ink, Look, Skin, target, widget};

/// How bright the world stays under the menu.
const DARKER: f32 = 0.35;
/// The box's width in cells.
const COLS: i32 = 36;
/// The rows of the box that aren't the menu's: its edges, its title, a gap over the
/// rows, the note and a gap under it.
const OTHER_ROWS: i32 = 6;

/// Paints `view` over `buf`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(skin: &dyn Skin, view: &PauseView, look: &Look, buf: &mut GlyphBuffer) {
    buf.fade(DARKER);
    let whole = Region::whole(buf);
    target(buf, &whole, widget::MODAL, hit::OUTSIDE);
    let rows = i32::try_from(view.rows.len()).unwrap_or(0);
    let boxed = whole.centered(COLS, rows * 2 + OTHER_ROWS);
    if boxed.cells.w < 8 || boxed.cells.h < 4 {
        return;
    }
    skin.frame(FrameKind::Modal, &boxed, look, buf);
    target(buf, &boxed, widget::MODAL, hit::BOX);
    heading(&view.title, &boxed, look, buf);
    close_mark(&view.close, &boxed, look, buf);
    let inner = boxed.inset(1).cells;
    let mut y = inner.y + 2;
    for (i, (_, label)) in view.rows.iter().enumerate() {
        let r = Region::new(Rect::new(inner.x + 3, y, inner.w - 6, 1), boxed.cell);
        let ground = Cell::new(' ', look.ink(Ink::Text), look.ink(Ink::Well));
        buf.fill_rect(r.cells, ground);
        let x = r.cells.x + (r.cells.w - cols(label)) / 2;
        print_to(buf, x, y, r.right(), label, look.ink(Ink::Parchment));
        let item = u32::try_from(i).unwrap_or(hit::BOX);
        target(buf, &r, widget::MODAL, item);
        y += 2;
    }
    let ink = if view.failed { Ink::Danger } else { Ink::Dim };
    let x = inner.x + ((inner.w - cols(&view.note)) / 2).max(0);
    print_to(
        buf,
        x,
        inner.y + inner.h - 2,
        inner.x + inner.w,
        &view.note,
        look.ink(ink),
    );
    hover::paint(view.hover, look, buf);
}
