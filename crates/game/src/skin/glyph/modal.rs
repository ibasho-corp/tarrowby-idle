//! The modals' painter: over the page (one `MODAL` hit, the outside, whose
//! click closes it; [`super::shell`] darkened it by [`DIM`]), a sheet of
//! vellum for a report, which is read, or a patch of leather for a
//! question, which is answered; its title and its close mark at the top,
//! its body, and its buttons along its foot, each a `MODAL` hit of its
//! index.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::shell::cols;
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, BUTTON, PAD, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, Tone, target, widget};
use crate::view::overlay::{AwayView, ModalBody, ModalView};
use crate::view::{ButtonView, ScrollView};

/// How much the page under a modal keeps of its brightness.
pub const DIM: f32 = 0.45;
/// A modal's title and the space under it.
pub const TITLE: i32 = 64;
/// A small modal's size in cells.
const SMALL: (i32, i32) = (66, 13);
/// What a modal's buttons take at its foot.
const FOOT: i32 = BUTTON + PAD + S2;
/// A line of the away report.
const LINE: i32 = 22;
/// Where an away row's value starts, from the report's words' left.
const VALUE_AT: i32 = 230;
/// Where an away row's note ends, from the same.
const NOTE_AT: i32 = 600;

/// Paints `view` over `under`, in the box `modal` holds at most.
pub fn paint(
    skin: &dyn Skin,
    view: &ModalView,
    under: &Region,
    modal: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    target(buf, under, widget::MODAL, hit::OUTSIDE);
    let report = matches!(view.body, ModalBody::Away(_));
    let boxed = if report {
        *modal
    } else {
        modal.centered(SMALL.0, SMALL.1)
    };
    let r = boxed.px();
    if r.w < 8 * S3 || r.h < TITLE + FOOT {
        return;
    }
    target(buf, &boxed, widget::MODAL, hit::BOX);
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    if report {
        kit.vellum(r, false);
        heading(&mut kit, &view.title, r, Ink::Script);
    } else {
        kit.patch(r, Patch::Rest);
        heading(&mut kit, &view.title, r, Ink::Copper);
    }
    if let Some(mark) = &view.close {
        close_mark(&mut kit, mark, r);
    }
    let body = Rect::new(
        r.x + PAD + S2,
        r.y + TITLE,
        r.w - 2 * (PAD + S2),
        r.h - TITLE - FOOT,
    );
    match &view.body {
        ModalBody::CatchingUp(bar) => {
            let h = kit.text_wrapped(Face::Body, &bar.note, body, Ink::Parchment);
            let at = Rect::new(body.x, body.y + h + S3, body.w, BAR);
            kit.bar(at, bar.done, bar.total, Tone::Work);
        }
        ModalBody::Away(away) => {
            let list = away_summary(&mut kit, away, body);
            away_lists(skin, away, view.scroll, &list, look, buf);
        }
        ModalBody::Confirm(confirm) => {
            kit.text_wrapped(Face::Body, &confirm.question, body, Ink::Parchment);
        }
        ModalBody::Quantity(quantity) => {
            let most = format!("/ {}", quantity.max);
            let count = &quantity.count_text;
            let wide = kit.width(Face::Display, count) + S2 + kit.width(Face::Body, &most);
            let x = body.x + (body.w - wide) / 2;
            let end = kit.text(Face::Display, count, x, body.y, Ink::Ochre);
            kit.text(Face::Body, &most, end + S2, body.y + 24, Ink::Dim);
        }
        ModalBody::StorageFull(lines) => {
            let mut at = body;
            for line in lines {
                let h = kit.text_wrapped(Face::Body, line, at, Ink::Parchment);
                at = Rect::new(at.x, at.y + h, at.w, at.h - h);
            }
        }
    }
    buttons(&mut Kit::new(skin, look, buf), &view.buttons, r);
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

/// `title` in the middle of the top of `r`, in `ink`.
pub fn heading(kit: &mut Kit<'_>, title: &str, r: PxRect, ink: Ink) {
    let title = kit.fitted(Face::Head, title, r.w - 2 * TITLE);
    kit.text_center(Face::Head, &title, r, r.y + PAD / 2 + 2, ink);
}

/// The close mark `mark` at the top right of `r`: a button, the `MODAL`
/// hit [`hit::CLOSE`].
pub fn close_mark(kit: &mut Kit<'_>, mark: &str, r: PxRect) {
    let at = Rect::new(r.x + r.w - S4 - 22, r.y + 14, 28, 28);
    kit.button(mark, at, Press::Quiet, (widget::MODAL, hit::CLOSE));
}

/// The buttons along the foot of `r`, centred.
fn buttons(kit: &mut Kit<'_>, buttons: &[ButtonView], r: PxRect) {
    let widths: Vec<i32> = buttons.iter().map(|b| kit.button_width(&b.label)).collect();
    let gaps = i32::try_from(buttons.len().saturating_sub(1)).unwrap_or(0);
    let all = widths.iter().sum::<i32>() + gaps * S2;
    let mut x = r.x + ((r.w - all) / 2).max(PAD) / 2 * 2;
    let y = r.y + r.h - PAD - BUTTON;
    for (item, (one, w)) in (0..).zip(buttons.iter().zip(widths)) {
        let press = match (one.enabled, one.lit) {
            (false, _) => Press::Off,
            (true, true) => Press::Main,
            (true, false) => Press::Quiet,
        };
        let at = Rect::new(x, y, w, BUTTON);
        kit.button(&one.label, at, press, (widget::MODAL, item));
        x += w + S2;
    }
}

/// How many cells of a report's box `modal` its lists take, from the row
/// under its summary to its buttons.
fn list_rows(view: &AwayView, modal: &Region) -> i32 {
    let ch = modal.cell.1.max(1);
    let summary = i32::try_from(view.summary.len()).unwrap_or(0) * LINE;
    ((modal.px().h - TITLE - summary - S3 - FOOT) / ch).max(0)
}

/// The lines the away report's lists show in the box `modal` holds: what
/// its summary leaves above the buttons.
pub fn away_rows(view: &AwayView, modal: &Region) -> usize {
    usize::try_from(list_rows(view, modal) * modal.cell.1 / LINE).unwrap_or(0)
}

/// The away report's summary at the top of `body` and a rule under it;
/// says the cells left for its lists.
fn away_summary(kit: &mut Kit<'_>, view: &AwayView, body: PxRect) -> Region {
    let mut y = body.y - S2;
    for line in &view.summary {
        let line = kit.fitted(Face::Body, line, body.w);
        kit.text_center(Face::Body, &line, body, y, Ink::ScriptDim);
        y += LINE;
    }
    kit.fill(Rect::new(body.x, y + 6, body.w, 2), Ink::ScriptRule);
    let (cw, ch) = kit.buf.spec().cell_px();
    let top = (y + S3 + ch - 1) / ch;
    let foot = (body.y + body.h) / ch;
    let left = body.x / cw;
    let cells = Rect::new(
        left,
        top,
        (body.x + body.w) / cw - left,
        (foot - top).max(0),
    );
    Region::new(cells, (cw, ch))
}

/// The away report's lists in `list`, from the line they are scrolled to.
// check-text: not a data name, the view's words in the player's language
fn away_lists(
    skin: &dyn Skin,
    view: &AwayView,
    scroll: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let at = super::scroll::paint(skin, Bar::Modal, scroll, list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let lines = view.sections.iter().flat_map(|section| {
        let rows = section.rows.iter().map(Some);
        std::iter::once((section, None)).chain(rows.map(move |row| (section, row)))
    });
    let shown = usize::from(scroll.shown);
    let mut y = at.y;
    for (section, row) in lines.skip(usize::from(scroll.first)).take(shown) {
        match row {
            None => {
                kit.text(Face::Action, &section.title, at.x, y, Ink::ScriptCoin);
            }
            Some(row) => {
                let name = kit.fitted(Face::Body, &row.name, VALUE_AT - 2 * S3);
                kit.text(Face::Body, &name, at.x + S3, y, Ink::Script);
                let value = kit.fitted(Face::Body, &row.value, NOTE_AT - VALUE_AT - 60);
                kit.text(Face::Body, &value, at.x + VALUE_AT, y, Ink::ScriptDim);
                let right = (at.x + NOTE_AT).min(at.x + at.w);
                kit.text_right(Face::Action, &row.note, right, y - 1, Ink::ScriptCoin);
            }
        }
        y += LINE;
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
}
