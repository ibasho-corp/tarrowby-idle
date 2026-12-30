//! The painter of what the player chooses in the bank (ticket 0735): the box ticked on
//! a slot, and the sheet beside the grid with the filters, what is chosen, what stays
//! and what to do with it (`BUTTON` hits, items from `bank_select::ALL` on).

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::bank::{facts, number, press};
use super::workbench::strap;
use crate::pages::bank_select::{ALL, CLEAR, NUMBER, SELL, STEP, SelectView};
use crate::skin::space::{BUTTON, LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, widget};
use crate::view::ButtonView;

/// The box of a slot's tick.
pub const BOX: i32 = 18;
/// How tall a filter's button is.
const FILTER: i32 = 28;

/// The box at `x`, `y`, `side` wide: empty, ticked, or with a bar for some of it.
pub fn tick(kit: &mut Kit<'_>, ticked: Option<bool>, (x, y): (i32, i32), side: i32) {
    let rim = if ticked.is_some() { Ink::Lit } else { Ink::Tan };
    kit.fill(Rect::new(x, y, side, side), Ink::Well);
    for (at, up, w, h) in [
        (0, 0, side, 2),
        (0, side - 2, side, 2),
        (0, 0, 2, side),
        (side - 2, 0, 2, side),
    ] {
        kit.fill(Rect::new(x + at, y + up, w, h), rim);
    }
    match ticked {
        Some(true) => {
            // Down to the right, then up, in blocks as the pictures have.
            for at in (4..side - 4).step_by(2) {
                let up = side - 8 - (at - 6).abs();
                kit.fill(Rect::new(x + at, y + up, 2, 4), Ink::Lit);
            }
        }
        Some(false) => kit.fill(Rect::new(x + 4, y + side / 2 - 1, side - 8, 2), Ink::Lit),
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

/// The buttons that move the mark over `r`, and between them where it is.
fn steps(kit: &mut Kit<'_>, view: &SelectView, r: PxRect) {
    let half = view.steps.len() / 2;
    let side = r.w * 2 / 5 / 2 * 2;
    let (less, more) = view.steps.split_at(half);
    row(kit, less, Rect::new(r.x, r.y, side, r.h), STEP);
    let of = Rect::new(r.x + side, r.y, r.w - 2 * side, r.h);
    if let Some(mark) = &view.mark {
        let r = Rect::new(of.x + S1, of.y, of.w - 2 * S1, of.h);
        let look = (Face::Body, Ink::Parchment);
        number(kit, (mark, None), look, r, (widget::BUTTON, NUMBER));
    }
    let next = STEP + u32::try_from(half).unwrap_or(0);
    let end = Rect::new(r.x + r.w - side, r.y, side, r.h);
    row(kit, more, end, next);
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
    let wide = view.filters.iter();
    let wide = wide.map(|filter| kit.width(Face::Note, &filter.name));
    let side = wide.max().unwrap_or(0) / 2 * 2 + S3;
    for filter in &view.filters {
        let of = line(y, FILTER);
        let at = kit.middle(Face::Note, of);
        kit.text(Face::Note, &filter.name, x, at, Ink::ScriptDim);
        let menu = Rect::new(x + side, y, w - side, FILTER);
        strap(
            kit,
            (&filter.shows, &filter.icons),
            menu,
            filter.opens,
            true,
        );
        y += FILTER + S1;
    }
    y += S1;
    if !view.steps.is_empty() {
        steps(kit, view, line(y, BUTTON));
        y += BUTTON + S2;
    }
    kit.fill(line(y, 2), Ink::ScriptRule);
    y += S2;
    let does = r.y + r.h - S3 - BUTTON;
    // Why nothing can be sold, right over the button.
    let why = view.why.iter();
    let why: Vec<_> = why.flat_map(|why| kit.lines(Face::Note, why, w)).collect();
    let tall = kit.line_height(Face::Note);
    let mut over = does - S2 - tall * i32::try_from(why.len()).unwrap_or(0);
    let end = over;
    for words in &why {
        kit.text(Face::Note, words, x, over, Ink::ScriptCoin);
        over += tall;
    }
    // What is chosen, and what of it stays.
    let named = if view.left.is_empty() { 0 } else { LINE + S1 };
    let rows = i32::try_from(view.facts.len() + view.left.len()).unwrap_or(1);
    let step = ((end - S1 - named - y) / rows.max(1)).min(LINE);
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
