//! The credits' painter ([`crate::credits`]): the world darkened under it
//! (a click there closes it), a sheet of vellum with its close mark, the
//! works in two columns under their kinds' headings, and what was changed
//! in them along its foot, beside the buttons to its other sheets.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::hover;
use super::modal::{close_mark, heading};
use crate::credits::{
    COLUMN_LINES, CreditLine, CreditsView, EARLIER, HEADING_LINES, LATER, WORK_LINES,
};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::skin::space::{BUTTON, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Skin, target, widget};

/// How bright the world stays under the credits.
const DARKER: f32 = 0.35;
/// The sheet's size in cells, at most.
const SIZE: (i32, i32) = (130, 43);
/// The title and the line under it.
const HEAD: i32 = 82;
/// What the foot takes.
const FOOT: i32 = BUTTON + S2;
/// Between the two columns.
const GUTTER: i32 = 40;

/// Paints `view` over `buf`.
pub fn paint(skin: &dyn Skin, view: &CreditsView, look: &Look, buf: &mut GlyphBuffer) {
    buf.fade(DARKER);
    let whole = Region::whole(buf);
    target(buf, &whole, widget::MODAL, hit::OUTSIDE);
    let boxed = whole.centered(SIZE.0, SIZE.1);
    let r = boxed.px();
    if r.w < 2 * GUTTER || r.h < HEAD + FOOT {
        return;
    }
    target(buf, &boxed, widget::MODAL, hit::BOX);
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    kit.vellum(r, false);
    heading(&mut kit, &view.title, r, Ink::Script);
    close_mark(&mut kit, &view.close, r);
    kit.text_center(Face::Note, &view.thanks, r, r.y + 48, Ink::ScriptDim);
    let inside = Rect::new(
        r.x + PAD + S2,
        r.y + HEAD,
        r.w - 2 * (PAD + S2),
        r.h - HEAD - FOOT - PAD,
    );
    let columns = i32::try_from(view.columns.len()).unwrap_or(1).max(1);
    let wide = if columns > 1 {
        (inside.w - GUTTER) / 2
    } else {
        inside.w
    };
    let lines = i32::try_from(COLUMN_LINES).unwrap_or(1);
    let step = inside.h / lines;
    for (n, column) in (0..).zip(&view.columns) {
        let at = Rect::new(inside.x + n * (wide + GUTTER), inside.y, wide, step);
        paint_column(&mut kit, column, at);
    }
    foot(&mut kit, view, r);
    hover::paint(skin, look, buf);
}

/// Paints `column` from `at`, its lines `at.h` tall.
fn paint_column(kit: &mut Kit<'_>, column: &[CreditLine], at: PxRect) {
    let tall = |lines: usize| i32::try_from(lines).unwrap_or(1) * at.h;
    let mut y = at.y;
    for line in column {
        match line {
            CreditLine::Heading(name) => {
                let end = kit.text(Face::Name, name, at.x, y - S1, Ink::ScriptCoin);
                let rule = y + at.h / 2 - 2;
                let from = end + S2;
                kit.fill(
                    Rect::new(from, rule, (at.x + at.w - from).max(0), 2),
                    Ink::ScriptRule,
                );
                y += tall(HEADING_LINES);
            }
            CreditLine::Work(work) => {
                let title = kit.fitted(Face::Action, &work.title, at.w);
                kit.text(Face::Action, &title, at.x, y, Ink::Script);
                let who = kit.fitted(Face::Note, &work.author, at.w);
                kit.text(Face::Note, &who, at.x, y + 21, Ink::Script);
                let terms = kit.fitted(Face::Note, &work.license, at.w);
                kit.text(Face::Note, &terms, at.x, y + 38, Ink::ScriptDim);
                y += tall(WORK_LINES);
            }
        }
    }
}

/// The sheet's foot: what was changed in the works, and the buttons to the
/// other sheets.
fn foot(kit: &mut Kit<'_>, view: &CreditsView, r: PxRect) {
    let y = r.y + r.h - PAD - BUTTON;
    let mut right = r.x + r.w - PAD - S2;
    kit.fill(
        Rect::new(r.x + PAD + S2, y - S3, r.w - 2 * (PAD + S2), 2),
        Ink::ScriptRule,
    );
    if let Some(turn) = &view.turn {
        for (item, (label, more)) in [EARLIER, LATER].into_iter().zip(turn).rev() {
            let w = kit.button_width(label);
            let press = if *more { Press::Quiet } else { Press::Off };
            let at = Rect::new(right - w, y, w, BUTTON);
            kit.button(label, at, press, (widget::MODAL, item));
            right -= w + S2;
        }
    }
    let x = r.x + PAD + S2;
    let room = Rect::new(x, y - S1, right - x - S4, BUTTON + S3);
    kit.text_wrapped(Face::Note, &view.changes, room, Ink::ScriptDim);
}
