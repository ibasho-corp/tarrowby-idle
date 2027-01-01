//! The painter of a find's card (ticket 0414): a leather tag over the page's
//! head, between its name and the toasts, with the thing large in its tray, the
//! rim its rarity's, what it does, and its buttons. The card is a `FIND` hit,
//! its buttons their own.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::header::SKILL_END;
use crate::shell::finds::hit;
use crate::shell::layout::Region;
use crate::skin::space::{GAP, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, widget};
use crate::view::overlay::FindView;

/// The card's width and height over a scene, and its tray: wide enough for both buttons
/// beside it.
const TALL: (i32, i32, i32) = (366, 116, 80);
/// The same over a low head.
const LOW: (i32, i32, i32) = (500, 72, 48);
/// A button's height.
const PRESS: i32 = 28;

/// Where the card lies over the head `head`.
pub fn place(head: &Region) -> PxRect {
    let over = head.px();
    let low = over.h < TALL.1 + S2;
    let (wide, tall, _) = if low { LOW } else { TALL };
    // Past the page's name, and its skill's bar where it has one.
    let from = if low { SKILL_END - 140 } else { SKILL_END + S2 };
    let wide = wide.min(over.w - from - S2);
    Rect::new(over.x + from, over.y + S1, wide, tall)
}

/// Paints `view` over the head `head`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(skin: &dyn Skin, view: &FindView, head: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let over = head.px();
    let low = over.h < TALL.1 + S2;
    let (_, _, side) = if low { LOW } else { TALL };
    let at = place(head);
    if at.w < side * 3 {
        return;
    }
    let mut kit = Kit::new(skin, look, buf);
    kit.plate(at, Ink::Copper);
    kit.buf.hit(at, widget::FIND, hit::CARD);
    let tray = Rect::new(at.x + GAP, at.y + (at.h - side) / 2, side, side);
    kit.item(&view.icon.id, false, tray, Rim::of_rarity(view.rarity));
    kit.spark(tray.x + side - S1, tray.y + S1);
    let widths: Vec<i32> = view
        .buttons
        .iter()
        .map(|b| kit.button_width(&b.label))
        .collect();
    let x = tray.x + side + S3;
    // Under the words, or at their right where the head is low.
    let mut press = if low {
        let all: i32 = widths.iter().map(|w| w + S2).sum();
        (at.x + at.w - all - S1, at.y + (at.h - PRESS) / 2)
    } else {
        (x, at.y + at.h - PRESS - S2)
    };
    let right = if low { press.0 } else { at.x + at.w } - S2;
    let name = kit.fitted(Face::Name, &view.name, right - x);
    let lines = kit.some_lines(Face::Note, &view.line, right - x, 2);
    let line = kit.line_height(Face::Note) - 2;
    let y = at.y + if low { 2 } else { S1 };
    kit.text(Face::Name, &name, x, y, Ink::Parchment);
    let mut y = y + kit.line_height(Face::Name) - 2;
    for words in &lines {
        kit.text(Face::Note, words, x, y, Ink::Tan);
        y += line;
    }
    for (item, (button, w)) in (hit::SEE..).zip(view.buttons.iter().zip(widths)) {
        let at = Rect::new(press.0, press.1, w, PRESS);
        kit.button(&button.label, at, Press::Quiet, (widget::FIND, item));
        press.0 += w + S2;
    }
}
