//! The glyph skin's modal: the page dimmed under it (one `MODAL` hit, the
//! outside, whose click closes it), a double-edged box sized to its body
//! in the middle of the page, its title on the top edge and its close mark
//! at the top right, its body, and its buttons along its foot, each a
//! `MODAL` hit of its index.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::{cols, print_to};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::skin::{FrameKind, Ink, Look, Skin, target, widget};
use crate::view::ButtonView;
use crate::view::overlay::{AwayView, ModalBody, ModalView};

/// How much the page under a modal keeps of its brightness.
const DIM: f32 = 0.45;
/// A button's brackets.
const OPEN: &str = "[ ";
/// A button's closing bracket.
const SHUT: &str = " ]";
/// Between buttons.
const GAP: i32 = 2;
/// A small modal's width.
const SMALL_COLS: i32 = 58;
/// Where an away row's value starts, from the box's inside.
const VALUE_AT: i32 = 30;
/// Where an away row's note starts.
const NOTE_AT: i32 = 64;

/// Paints `view` over `page`, in the box `modal` holds at most.
pub fn paint(
    skin: &dyn Skin,
    view: &ModalView,
    page: &Region,
    modal: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    buf.dim(page.cells, DIM);
    target(buf, page, widget::MODAL, hit::OUTSIDE);
    let rows = match &view.body {
        ModalBody::Away(_) => modal.cells.h,
        ModalBody::CatchingUp(_) => 7,
        ModalBody::ItemMenu => 6,
        ModalBody::Confirm(_) | ModalBody::Quantity(_) | ModalBody::StorageFull(_) => 9,
    };
    let width = match &view.body {
        ModalBody::Away(_) => modal.cells.w,
        _ => SMALL_COLS,
    };
    let boxed = modal.centered(width, rows);
    if boxed.cells.w < 8 || boxed.cells.h < 4 {
        return;
    }
    skin.frame(FrameKind::Modal, &boxed, look, buf);
    target(buf, &boxed, widget::MODAL, hit::BOX);
    let b = boxed.cells;
    print_to(
        buf,
        b.x + 2,
        b.y,
        b.x + b.w - 6,
        &format!(" {} ", view.title),
        look.ink(Ink::Parchment),
    );
    if let Some(mark) = &view.close {
        let x = b.x + b.w - 2 - cols(mark);
        print_to(buf, x, b.y, b.x + b.w - 1, mark, look.ink(Ink::Ochre));
        let at = Region::new(Rect::new(x, b.y, cols(mark), 1), boxed.cell);
        target(buf, &at, widget::MODAL, hit::CLOSE);
    }
    let inner = boxed.inset(1);
    let i = inner.cells;
    let (x, right) = (i.x + 1, i.x + i.w - 1);
    match &view.body {
        ModalBody::CatchingUp(bar) => {
            print_to(buf, x, i.y + 1, right, &bar.note, look.ink(Ink::Text));
            let at = Region::new(Rect::new(x, i.y + 3, right - x, 1), boxed.cell);
            let (done, total) = (scale(bar.done, bar.total), scale(bar.total, bar.total));
            skin.bar(at.px(), done, total, Ink::Moss, look, buf);
        }
        ModalBody::Away(away) => away_body(away, &inner, look, buf),
        ModalBody::Confirm(confirm) => {
            lines(
                std::slice::from_ref(&confirm.question),
                x,
                i.y + 1,
                right,
                look,
                buf,
            );
        }
        ModalBody::Quantity(quantity) => {
            let line = format!("{} / {}", quantity.count_text, quantity.max);
            let mid = x + (right - x - cols(&line)) / 2;
            print_to(buf, mid, i.y + 2, right, &line, look.ink(Ink::Parchment));
        }
        ModalBody::StorageFull(text) => lines(text, x, i.y + 1, right, look, buf),
        ModalBody::ItemMenu => {}
    }
    buttons(&view.buttons, &boxed, look, buf);
}

/// `n` of `total` in a `u32`, kept in proportion.
fn scale(n: u64, total: u64) -> u32 {
    let shift = 64 - total.leading_zeros();
    let shift = shift.saturating_sub(31);
    u32::try_from(n >> shift).unwrap_or(u32::MAX)
}

/// `texts` wrapped at word breaks from `(x, y)` to the column `right`.
fn lines(texts: &[String], x: i32, y: i32, right: i32, look: &Look, buf: &mut GlyphBuffer) {
    let mut row = y;
    for text in texts {
        for line in wrap(text, right - x) {
            print_to(buf, x, row, right, &line, look.ink(Ink::Text));
            row += 1;
        }
    }
}

/// `text` broken at spaces into lines of at most `width` characters.
pub fn wrap(text: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && cols(&line) + 1 + cols(word) > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// The buttons along the foot of `boxed`, centred.
fn buttons(buttons: &[ButtonView], boxed: &Region, look: &Look, buf: &mut GlyphBuffer) {
    if buttons.is_empty() {
        return;
    }
    let b = boxed.cells;
    let width = |button: &ButtonView| cols(OPEN) + cols(&button.label) + cols(SHUT);
    let all: i32 = buttons.iter().map(width).sum::<i32>()
        + GAP * i32::try_from(buttons.len() - 1).unwrap_or(0);
    let mut x = b.x + ((b.w - all) / 2).max(1);
    let y = b.y + b.h - 2;
    for (i, button) in buttons.iter().enumerate() {
        let ink = if button.enabled { Ink::Ochre } else { Ink::Dim };
        let label = format!("{OPEN}{}{SHUT}", button.label);
        let end = print_to(buf, x, y, b.x + b.w - 1, &label, look.ink(ink));
        let at = Region::new(Rect::new(x, y, end - x, 1), boxed.cell);
        target(
            buf,
            &at,
            widget::MODAL,
            u32::try_from(i).unwrap_or(u32::MAX),
        );
        x = end + GAP;
    }
}

/// The away report inside `inner`: its summary, then its lists from the
/// row it is scrolled to, above the buttons' row.
// check-text: not a data name, the view's words in the player's language
fn away_body(view: &AwayView, inner: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let i = inner.cells;
    let (x, right) = (i.x + 1, i.x + i.w - 1);
    let mut y = i.y + 1;
    for line in &view.summary {
        print_to(buf, x, y, right, line, look.ink(Ink::Text));
        y += 1;
    }
    y += 1;
    let last = i.y + i.h - 2;
    let mut rows: Vec<(&str, &str, &str, Ink)> = Vec::new();
    for section in &view.sections {
        rows.push((&section.title, "", "", Ink::Ochre));
        for row in &section.rows {
            rows.push((&row.name, &row.value, &row.note, Ink::Parchment));
        }
    }
    let room = usize::try_from((last - y).max(0)).unwrap_or(0);
    let most = rows.len().saturating_sub(room);
    let first = usize::from(view.scroll).min(most);
    for ((name, value, note, ink), row) in rows.iter().skip(first).zip(y..last) {
        let indent = if *ink == Ink::Ochre { 0 } else { 2 };
        print_to(buf, x + indent, row, x + VALUE_AT - 1, name, look.ink(*ink));
        print_to(buf, x + VALUE_AT, row, right, value, look.ink(Ink::Text));
        print_to(buf, x + NOTE_AT, row, right, note, look.ink(Ink::Moss));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_at_spaces() {
        // check-text: not player text, test text
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("", 5), Vec::<String>::new());
        // check-text: not player text, test text
        assert_eq!(wrap("toolongword x", 4), ["toolongword", "x"]);
    }

    #[test]
    fn a_bar_scales_any_count_into_u32() {
        assert_eq!(scale(5, 10), 5);
        assert_eq!(scale(10, 10), 10);
        let big = u64::MAX / 2;
        assert!(scale(big / 2, big) * 2 <= scale(big, big));
        assert!(scale(big, big) > 0);
    }
}
