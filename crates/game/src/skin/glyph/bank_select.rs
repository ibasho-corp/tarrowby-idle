//! The painter of what the player chooses in the bank (ticket 0735): the box ticked on
//! a slot, and the sheet beside the grid with the filters, what is chosen, what stays
//! and what to do with it (`BUTTON` hits, items from `bank_select::ALL` on).

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::bank::{facts, press};
use super::workbench::strap;
use crate::pages::bank_select::{ALL, CLEAR, CUT, RARITY, SELL, STEP, SelectView};
use crate::skin::space::{BUTTON, LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, widget};
use crate::view::ButtonView;

/// A tick's box.
const BOX: i32 = 18;

/// The box at a slot's corner `x`, `y`: empty, ticked, or with a bar for some of it.
pub fn tick(kit: &mut Kit<'_>, ticked: Option<bool>, (x, y): (i32, i32)) {
    let rim = if ticked.is_some() { Ink::Lit } else { Ink::Tan };
    kit.fill(Rect::new(x, y, BOX, BOX), Ink::Well);
    for (at, up, w, h) in [
        (0, 0, BOX, 2),
        (0, BOX - 2, BOX, 2),
        (0, 0, 2, BOX),
        (BOX - 2, 0, 2, BOX),
    ] {
        kit.fill(Rect::new(x + at, y + up, w, h), rim);
    }
    match ticked {
        Some(true) => {
            // Down to the right, then up, in blocks as the pictures have.
            for (at, up) in [(4, 8), (6, 10), (8, 8), (10, 6), (12, 4)] {
                kit.fill(Rect::new(x + at, y + up, 2, 4), Ink::Lit);
            }
        }
        Some(false) => kit.fill(Rect::new(x + 4, y + 8, BOX - 8, 2), Ink::Lit),
        None => {}
    }
}

/// `buttons` side by side over `r`, the first the hit `item`; the lit one is the one shown.
fn row(kit: &mut Kit<'_>, buttons: &[ButtonView], r: PxRect, item: u32) {
    let n = i32::try_from(buttons.len()).unwrap_or(1).max(1);
    let wide = (r.w - (n - 1) * S2) / n / 2 * 2;
    let mut x = r.x;
    for (item, button) in (item..).zip(buttons) {
        let at = Rect::new(x, r.y, wide, r.h);
        kit.button(&button.label, at, press(button), (widget::BUTTON, item));
        x += wide + S2;
    }
}

/// The sheet over `r`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(kit: &mut Kit<'_>, view: &SelectView, r: PxRect) {
    kit.vellum(r, false);
    let (x, w) = (r.x + PAD, r.w - 2 * PAD);
    let line = |y, h| Rect::new(x, y, w, h);
    let mut y = r.y + S3;
    kit.text_center(Face::Head, &view.title, r, y, Ink::Script);
    y += kit.line_height(Face::Head) + S1;
    let (all, clear) = (&view.all, &view.clear);
    let short = kit.width(Face::Action, &clear.label).max(w / 4) / 2 * 2 + S3;
    let wide = Rect::new(x, y, w - short - S2, BUTTON);
    kit.button(&all.label, wide, press(all), (widget::BUTTON, ALL));
    let end = Rect::new(x + w - short, y, short, BUTTON);
    kit.button(&clear.label, end, press(clear), (widget::BUTTON, CLEAR));
    y += BUTTON + S2;
    kit.fill(line(y, 2), Ink::ScriptRule);
    y += S2;
    // What the grid shows.
    kit.text(Face::Note, &view.quality, x, y, Ink::ScriptDim);
    y += kit.line_height(Face::Note) + S1;
    row(kit, &view.cuts, line(y, BUTTON), CUT);
    y += BUTTON + S2;
    let half = view.steps.len() / 2;
    let side = w * 2 / 5 / 2 * 2;
    let (less, more) = view.steps.split_at(half);
    row(kit, less, Rect::new(x, y, side, BUTTON), STEP);
    let of = Rect::new(x + side, y, w - 2 * side, BUTTON);
    let at = kit.middle(Face::Body, of);
    kit.text_center(Face::Body, &view.mark, of, at, Ink::Script);
    let next = STEP + u32::try_from(half).unwrap_or(0);
    row(kit, more, Rect::new(x + w - side, y, side, BUTTON), next);
    y += BUTTON + S2;
    let of = line(y, BUTTON);
    let at = kit.middle(Face::Note, of);
    kit.text(Face::Note, &view.rarity, x, at, Ink::ScriptDim);
    let menu = Rect::new(x + w - w / 2, y, w / 2, BUTTON);
    strap(kit, &view.only, menu, RARITY, true);
    y += BUTTON + S2;
    kit.fill(line(y, 2), Ink::ScriptRule);
    y += S2;
    let does = r.y + r.h - S3 - BUTTON;
    // What is chosen, and what of it stays.
    let named = if view.left.is_empty() { 0 } else { LINE + S1 };
    let rows = i32::try_from(view.facts.len() + view.left.len()).unwrap_or(1);
    let step = ((does - S2 - named - y) / rows.max(1)).min(LINE);
    let foot = |y: i32, n: usize| y + step * i32::try_from(n).unwrap_or(0);
    y = facts(kit, &view.facts, r, y, foot(y, view.facts.len()));
    if !view.left.is_empty() {
        kit.fill(line(y + 2, 2), Ink::ScriptRule);
        let of = line(y + S1, LINE);
        let at = kit.middle(Face::Note, of);
        kit.text(Face::Note, &view.left_name, x, at, Ink::ScriptCoin);
        y += S1;
        y += LINE;
        facts(kit, &view.left, r, y, foot(y, view.left.len()));
    }
    // The longer name has the more room.
    let [sell, bundle] = [0, 1].map(|n| view.does.get(n).cloned().unwrap_or_default());
    let short = w * 2 / 5 / 2 * 2;
    let at = Rect::new(x, does, short, BUTTON);
    kit.button(&sell.label, at, press(&sell), (widget::BUTTON, SELL));
    let at = Rect::new(x + short + S2, does, w - short - S2, BUTTON);
    kit.button(
        &bundle.label,
        at,
        press(&bundle),
        (widget::BUTTON, SELL + 1),
    );
}
