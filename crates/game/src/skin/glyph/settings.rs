//! The glyph skin's settings painter: the save part (Export and Import as
//! bracketed buttons, the drop line, the browser's note, what the page
//! said last) over the toasts part (one switch per kind, its state in
//! brackets). Every button and switch is a `BUTTON` hit.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::print_to;
use crate::pages::settings::{EXPORT, FIRST_TOAST, IMPORT, SettingsView};
use crate::shell::layout::Region;
use crate::skin::{Ink, Look, target, widget};
use crate::view::ButtonView;

/// A button's opening bracket.
const OPEN: &str = "[ ";
/// A button's closing bracket.
const CLOSE: &str = " ]";
/// Between two buttons.
const GAP: i32 = 3;
/// A switch's label column, in cells.
const LABEL_COLS: i32 = 28;

/// Paints `view` in `body` (the page's inside).
pub fn paint(view: &SettingsView, body: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, end, cell) = (body.cells.x, body.right(), body.cell);
    let mut y = body.cells.y;
    print_to(buf, x, y, end, &view.save_title, look.ink(Ink::Parchment));
    y += 2;
    let after = button(&view.export, EXPORT, (x, y, end), cell, look, buf);
    if let Some(import) = &view.import {
        button(import, IMPORT, (after + GAP, y, end), cell, look, buf);
    }
    y += 1;
    for (line, ink) in [
        (&view.drop_hint, Ink::Dim),
        (&view.web_note, Ink::Ochre),
        (&view.notice, Ink::Moss),
    ] {
        if let Some(line) = line {
            y += 1;
            print_to(buf, x, y, end, line, look.ink(ink));
        }
    }
    y += 3;
    print_to(buf, x, y, end, &view.toasts_title, look.ink(Ink::Parchment));
    y += 1;
    for (i, switch) in view.toasts.iter().enumerate() {
        y += 1;
        if y >= body.bottom() {
            return;
        }
        print_to(
            buf,
            x,
            y,
            x + LABEL_COLS,
            &switch.label,
            look.ink(Ink::Text),
        );
        let state = format!("{OPEN}{}{CLOSE}", switch.state);
        let ink = if switch.on { Ink::Moss } else { Ink::Ash };
        let right = print_to(buf, x + LABEL_COLS, y, end, &state, look.ink(ink));
        let item = FIRST_TOAST + u32::try_from(i).unwrap_or(0);
        let hit = Region::new(Rect::new(x, y, right - x, 1), cell);
        target(buf, &hit, widget::BUTTON, item);
    }
}

/// Paints `b` as a bracketed button at `(x, y)`, its hit `item`; says the
/// column after it.
// check-text: not a data name, the view's words in the player's language
fn button(
    b: &ButtonView,
    item: u32,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    let ink = if b.enabled { Ink::Ochre } else { Ink::Ash };
    let label = format!("{OPEN}{}{CLOSE}", b.label);
    let right = print_to(buf, x, y, end, &label, look.ink(ink));
    target(
        buf,
        &Region::new(Rect::new(x, y, right - x, 1), cell),
        widget::BUTTON,
        item,
    );
    right
}
