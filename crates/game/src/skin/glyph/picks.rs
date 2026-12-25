//! The button that says which quality a craft uses and its menu
//! ([`crate::pages::picks`]): a small strap, a `BUTTON` hit, and under it a
//! patch of leather with a `MODAL` hit a row.

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use crate::pages::picks::{ITEM, PickView};
use crate::shell::modal::hit;
use crate::skin::space::{GAP, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Patch, widget};

/// The button's height.
pub const TALL: i32 = 24;
/// The menu's width, and a row of it.
const MENU: (i32, i32) = (200, 28);

/// The button of `view`, its right end at `right` and its top at `y`.
// check-text: not a data name, the view's words in the player's language
pub fn button(kit: &mut Kit<'_>, view: &PickView, (right, y): (i32, i32)) {
    let w = kit.width(Face::Note, &view.label) + 2 * S2 + S3 + S1;
    let at = Rect::new(right - w, y, w, TALL);
    kit.tag(at, view.chosen);
    let ink = if view.chosen {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let line = kit.middle(Face::Note, at) - 1;
    kit.text(Face::Note, &view.label, at.x + S2, line, ink);
    kit.arrow(Rect::new(right - S3 - S2, y, S3 + S1, TALL), true, true);
    kit.buf.hit(at, widget::BUTTON, ITEM);
}

/// The open menu of `view` under its button, or over it where the page `r`
/// ends first. Painted last.
// check-text: not a data name, the view's words in the player's language
pub fn menu(kit: &mut Kit<'_>, view: &PickView, r: PxRect) {
    let mut hits = kit.buf.hits().iter().rev();
    let button = hits.find(|h| (h.widget, h.item) == (widget::BUTTON, ITEM));
    let (Some(button), false) = (button.map(|h| h.rect), view.menu.is_empty()) else {
        return;
    };
    let rows = i32::try_from(view.menu.len()).unwrap_or(0);
    // On whole cells, which are what is cleared under it.
    let tall = (rows * MENU.1 + 2 * GAP + S3 - 1) / S3 * S3;
    let under = button.y + button.h + S1;
    let y = if under + tall > r.y + r.h {
        button.y - S1 - tall
    } else {
        under
    };
    let rows = view.menu.iter();
    let held = rows
        .clone()
        .map(|row| kit.width(Face::Note, &row.held))
        .max();
    let beside = 2 * GAP + S1 + 22 + S3 + held.unwrap_or(0) + S2;
    let labels = rows.map(|row| row.label.as_str());
    let most = button.x + button.w - r.x;
    let wide = kit.measure().menu(labels, beside, (MENU.0, most));
    let at = Rect::new(button.x + button.w - wide, y, wide, tall);
    kit.clear(at);
    kit.patch(at, Patch::Plain);
    kit.buf.hit(at, widget::MODAL, hit::BOX);
    for (n, (item, row)) in (0..).zip((0..).zip(&view.menu)) {
        let line = Rect::new(at.x + GAP, at.y + GAP + n * MENU.1, at.w - 2 * GAP, MENU.1);
        if row.lit {
            kit.tag(line, true);
        }
        let ink = if row.lit { Ink::Parchment } else { Ink::Text };
        let y = kit.middle(Face::Action, line) - 1;
        match row.band {
            Some(band) => {
                kit.quality_in(Face::Action, band, &row.label, (line.x + S1, y), ink);
            }
            None => {
                kit.text(Face::Action, &row.label, line.x + S1 + 22, y, ink);
            }
        }
        let y = kit.middle(Face::Note, line);
        kit.text_right(Face::Note, &row.held, line.x + line.w - S2, y, ink);
        kit.buf.hit(line, widget::MODAL, item);
    }
}
