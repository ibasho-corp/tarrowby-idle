//! The ranch's herd book, painted: a patch for each kind of animal, its name,
//! the best numbers owned and what its set gives at the left, its four coats
//! beside them, the ones never owned as their shapes alone.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::coats::{BookView, CoatView, KindView};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Rim, Skin, widget};
use crate::view::ScrollView;

/// A row's height, and from one to the next.
const ROW: (i32, i32) = (132, 140);
/// A coat's tray: its picture at twice its size, with its rim.
const TRAY: (i32, i32) = (108, 84);
/// What the lines over the rows take.
const TOP: i32 = 68;
/// The padlock's width at twice its size, and what stands before its words.
const LOCK: i32 = 32;

/// The rows' part of `r`, the page's inside, in whole cells for the scroll
/// bar.
fn list_of(r: PxRect, body: &Region) -> Region {
    let (cw, ch) = body.cell;
    let top = (r.y + TOP + ch - 1) / ch;
    let cells = Rect::new(r.x / cw, top, r.w / cw, (body.bottom() - top).max(0));
    Region::new(cells, body.cell)
}

/// How many rows fit in `r`, the inside of the page `body`.
pub fn shown(r: PxRect, body: &Region) -> usize {
    let fit = (list_of(r, body).px().h + ROW.1 - ROW.0) / ROW.1;
    usize::try_from(fit.max(1)).unwrap_or(1)
}

/// Paints `view` in `r`, the inside of the page `body`.
pub fn paint(
    skin: &dyn Skin,
    view: &BookView,
    scroll: ScrollView,
    (r, body): (PxRect, &Region),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let list = list_of(r, body);
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    kit.text(Face::Name, &view.count, r.x, r.y - 2, Ink::Copper);
    let about = kit.fitted(Face::Note, &view.about, r.w);
    kit.text(Face::Note, &about, r.x, r.y + LINE, Ink::Tan);
    let numbers = kit.fitted(Face::Note, &view.numbers, r.w);
    kit.text(Face::Note, &numbers, r.x, r.y + 2 * LINE - 4, Ink::Tan);
    let rows = view.kinds.iter().skip(scroll.first.into());
    for (n, one) in (0..i32::from(scroll.shown.max(1))).zip(rows) {
        let place = Rect::new(list.x, list.y + n * ROW.1, list.w, ROW.0);
        kind(&mut kit, one, place);
        kit.buf.hit(place, widget::RANCH, one.hit);
    }
}

/// A kind over `r`.
// check-text: not a data name, the view's words in the player's language
fn kind(kit: &mut Kit<'_>, view: &KindView, r: PxRect) {
    kit.patch(r, Patch::Plain);
    let count = i32::try_from(view.coats.len()).unwrap_or(0);
    let each = TRAY.0 + S2;
    let coats = r.x + r.w - PAD + S2 - count * each;
    let (x, w) = (r.x + PAD, coats - S3 - r.x - PAD);
    // What is missing stands at the end of the name's line, but for what opens it.
    let mut room = w;
    if !view.locked {
        let ink = if view.whole { Ink::Lit } else { Ink::Tan };
        let y = r.y + S3 + 1;
        kit.text_right(Face::Note, &view.count, x + w, y, ink);
        room -= kit.width(Face::Note, &view.count) + S3;
    }
    let name = kit.fitted(Face::Name, &view.name, room);
    let ink = if view.locked {
        Ink::Dim
    } else {
        Ink::Parchment
    };
    kit.text(Face::Name, &name, x, r.y + S3 - 2, ink);
    let mut y = r.y + S3 + LINE + S1;
    if !view.best.is_empty() {
        let best = kit.fitted(Face::Note, &view.best, w);
        kit.text(Face::Note, &best, x, y, Ink::Tan);
        y += LINE;
    }
    if view.locked {
        y += S1;
        kit.padlock(x, y - S2, 2);
        let words = Rect::new(x + LOCK, y, w - LOCK, 2 * LINE);
        let taken = kit.text_wrapped(Face::Body, &view.count, words, Ink::Tan);
        y += taken.max(LINE);
    }
    y += S1;
    let ink = if view.whole { Ink::Parchment } else { Ink::Dim };
    let words = Rect::new(x, y, w, r.y + r.h - y);
    kit.text_wrapped(Face::Body, &view.gives, words, ink);
    for (n, one) in (0..).zip(&view.coats) {
        let place = Rect::new(coats + n * each, r.y + S3 - 2, TRAY.0, r.h - S3);
        coat(kit, one, &view.icon.id, place);
    }
}

/// A coat over `r`: its picture in a tray and its name.
// check-text: not a data name, the view's words in the player's language
fn coat(kit: &mut Kit<'_>, view: &CoatView, icon: &str, r: PxRect) {
    let tray = Rect::new(r.x, r.y, TRAY.0, TRAY.1);
    let rim = if view.owned { Rim::Common } else { Rim::Empty };
    kit.tray(tray, rim);
    let inside = Rect::new(tray.x + 6, tray.y + 2, tray.w - 12, tray.h - 4);
    if view.owned {
        kit.animal(&view.picture, icon, inside);
    } else {
        kit.animal_shape(&view.picture, icon, inside);
    }
    let ink = if view.owned { Ink::Parchment } else { Ink::Dim };
    let name = kit.fitted(Face::Note, &view.name, r.w);
    kit.text_center(Face::Note, &name, r, tray.y + tray.h + 2, ink);
}
