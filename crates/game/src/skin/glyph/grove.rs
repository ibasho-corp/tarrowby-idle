//! The Grove tab's painter (ticket 0326): over the leather, a lit button and
//! what there is to do; then twelve beds, four to a row, each a window on what
//! stands there with its name, how far it is, three leaves for its tending and
//! when it is felled. The list of woods hangs over them.
//!
//! Every place, the words that turn, the button and the list's rows are `GROVE`
//! hits ([`crate::pages::grove::item`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row, tip};
use super::live::{self, Hour};
use crate::pages::grove::{GroveView, HeartLine, PlaceView, WoodRow, WoodsView, item};
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BAR, BUTTON, GAP, METER, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};

/// Places to a row, and rows.
const ACROSS: i32 = 4;
const DOWN: i32 = 3;
/// The strip with the button over them.
const STRIP: i32 = 52;
/// A place's window: narrow, so that `Clear heartwood 25%` has room beside it.
const WINDOW: (i32, i32) = (74, 84);
/// From one small line to the next on a place where three have to stand.
const CLOSE: i32 = 14;
/// The page whose band stands in for a picture that isn't there.
// check-text: not player text, a page's id
const WOODS_BAND: &str = "woodcutting";
/// The list of woods: its width and a row of it.
const WOODS: (i32, i32) = (720, 40);

/// Where place `n` of the grove in `r` is.
fn bed(n: usize, r: PxRect) -> PxRect {
    let n = i32::try_from(n).unwrap_or(0);
    let top = r.y + STRIP + S1;
    let w = (r.w - (ACROSS - 1) * GAP) / ACROSS / 2 * 2;
    let h = (r.y + r.h - top - (DOWN - 1) * GAP) / DOWN / 2 * 2;
    let (across, down) = (n % ACROSS, n / ACROSS);
    Rect::new(r.x + across * (w + GAP), top + down * (h + GAP), w, h)
}

/// The page's inside `region` under its tabs.
fn inside(region: &Region) -> PxRect {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    parts.get(1).copied().unwrap_or(*region).px()
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &GroveView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    let r = inside(region);
    paint_strip(skin, view, r, look, buf);
    for (n, place) in view.places.iter().enumerate() {
        paint_place(skin, place, n, bed(n, r), look, buf);
    }
    if let Some(woods) = &view.woods {
        paint_woods(&mut Kit::new(skin, look, buf), woods, r, look);
    }
}

/// The button and what there is to do, at the top of `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_strip(skin: &dyn Skin, view: &GroveView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let w = kit.button_width(&view.button.label).max(176) / 2 * 2;
    let at = Rect::new(r.x, r.y + (STRIP - BUTTON) / 2, w, BUTTON);
    let press = match (view.button.enabled, view.running) {
        (false, _) => Press::Off,
        (true, true) => Press::Quiet,
        (true, false) => Press::Main,
    };
    kit.button(&view.button.label, at, press, (widget::GROVE, item::ROUND));
    let x = at.x + at.w + S3;
    let right = r.x + r.w;
    let line = kit.fitted(Face::Action, &view.line, right - x);
    kit.text(Face::Action, &line, x, r.y + 6, Ink::Parchment);
    let more = kit.fitted(Face::Note, &view.more, right - x);
    let mut end = kit.text(Face::Note, &more, x, r.y + 28, Ink::Tan);
    if let Some(then) = &view.then {
        let then = kit.fitted(Face::Note, then, right - end - S2);
        end = kit.text(Face::Note, &then, end + S2, r.y + 28, Ink::Ochre);
    }
    if let Some((done, of)) = view.progress {
        let bar = Rect::new(end + S3, r.y + 28, right - end - S3, BAR);
        if bar.w > 40 {
            kit.bar(bar, done.into(), of.into(), Tone::Work);
            if let Some(tip) = tip(bar, done, of) {
                live::embers(skin, tip, look, buf);
            }
        }
    }
}

/// Place `n`, `place`, over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_place(
    skin: &dyn Skin,
    place: &PlaceView,
    n: usize,
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let hit = u32::try_from(n).unwrap_or(u32::MAX);
    let mut kit = Kit::new(skin, look, buf);
    let patch = match (place.locked, place.due) {
        (true, _) => Patch::Locked,
        (false, true) => Patch::Running,
        (false, false) => Patch::Rest,
    };
    kit.patch(r, patch);
    let window = Rect::new(r.x + S2, r.y + (r.h - WINDOW.1) / 2, WINDOW.0, WINDOW.1);
    let picture = match &place.picture {
        Some(picture) => format!("grove.{picture}"),
        None => "grove.bed".to_owned(),
    };
    let hour = match (place.locked, place.due || place.ready()) {
        (true, _) => Hour::Night,
        (false, true) => Hour::Lit,
        (false, false) => Hour::Dusk,
    };
    if let Some(wood) = picture.strip_suffix(".4") {
        // An ancient tree is the old one, too large for its window.
        let old = format!("{wood}.3");
        live::near(skin, (&old, WOODS_BAND), window, look, buf);
    } else {
        live::place(skin, (&picture, WOODS_BAND, 0), window, hour, look, buf);
    }
    let mut kit = Kit::new(skin, look, buf);
    let x = window.x + window.w + 10;
    let right = r.x + r.w - S2;
    if place.locked {
        kit.padlock(window.x + S1, window.y + S1, 2);
        let lines = Rect::new(x, r.y + r.h / 2 - 20, right - x, 44);
        kit.text_wrapped(Face::Note, &place.name, lines, Ink::Dim);
        return;
    }
    let y = r.y + S2;
    let name = kit.fitted(Face::Action, &place.name, right - x);
    kit.text(Face::Action, &name, x, y, Ink::Parchment);
    let ink = match (place.ready(), place.picture.is_some() || place.due) {
        (true, _) => Ink::Moss,
        (false, true) => Ink::Tan,
        (false, false) => Ink::Dim,
    };
    if place.fell.is_none() {
        let lines = Rect::new(x, y + 24, right - x, 60);
        kit.text_wrapped(Face::Note, &place.note, lines, ink);
        kit.buf.hit(r, widget::GROVE, hit);
        return;
    }
    // In two lines where no bar stands under it.
    let lines = 1 + i32::from(place.progress.is_none());
    let note = Rect::new(x, y + 22, right - x, lines * kit.line_height(Face::Note));
    if place.lack.is_none() {
        kit.text_wrapped(Face::Note, &place.note, note, ink);
    }
    kit.buf.hit(r, widget::GROVE, hit);
    kit.book(place.book, window);
    if let Some(lack) = &place.lack {
        // Over the place's own hit.
        let ink = (Face::Note, Ink::Danger);
        kit.need_wrapped(Some(lack), &place.note, ink, note);
    }
    // Its care and how far it is stand in the window: the words need the rest.
    if let Some(care) = place.care {
        // A fourth leaf is a little closer, clear of the bar.
        let step = if place.care_of > 3 { 16 } else { 18 };
        for leaf in 0..place.care_of {
            let down = window.y + 6 + i32::from(leaf) * step;
            let at = Rect::new(window.x + window.w - 20, down, 16, 16);
            kit.icon("grove.leaf", leaf >= care, at);
        }
    }
    if let Some(done) = place.progress {
        let bar = Rect::new(window.x + 4, window.y + window.h - 10, window.w - 8, METER);
        kit.bar(bar, done.into(), 1_000, Tone::Kept);
    }
    let wide = right - x + S1;
    // Three lines stand closer, and the words under them lower.
    let close = place.ancient.is_some() && heart_lines(&kit, place, wide) > 1;
    let (top, step, under) = if close {
        (y + 39, CLOSE, 6)
    } else {
        (y + 42, kit.line_height(Face::Small), 0)
    };
    let end = paint_hearts(&mut kit, place, (x, top), wide, step);
    if let Some(ancient) = &place.ancient {
        // The second line is its own, also where nothing stands over it.
        paint_ancient(&mut kit, ancient, (x, end.max(top + step)), right, step);
    }
    if let Some(fell) = &place.fell {
        let fell = kit.fitted(Face::Note, fell, right - x - S3);
        // Over the card's stitches.
        let foot = r.y + r.h - S2 - 26 + under;
        let end = kit.link(Face::Note, &fell, (x, foot), Ink::Parchment);
        let at = Rect::new(x - S1, foot - 2, end - x + 2 * S1, 22);
        kit.buf.hit(at, widget::GROVE, item::OLD + hit);
    }
}

/// How many lines `place` needs for its words about heartwood, no wider than `width`.
fn heart_lines(kit: &Kit<'_>, place: &PlaceView, width: i32) -> usize {
    let width = width - kit.link_width(Face::Small, "");
    let lines = |heart: &HeartLine| kit.lines(Face::Small, &heart.text, width).len();
    place.hearts.iter().map(lines).sum()
}

/// The lines of `place` about heartwood from `(x, y)`, no wider than `width` and `step`
/// apart: each a link to its page. Says where they end.
// check-text: not a data name, the view's words in the player's language
fn paint_hearts(
    kit: &mut Kit<'_>,
    place: &PlaceView,
    (x, mut y): (i32, i32),
    width: i32,
    step: i32,
) -> i32 {
    let face = Face::Small;
    // There is room for two lines in all.
    let most = if place.hearts.len() > 1 { 1 } else { 2 };
    for heart in &place.hearts {
        let top = y;
        let lines = kit.some_lines(face, &heart.text, width - kit.link_width(face, ""), most);
        let mut wide = 0;
        for (n, line) in (1..).zip(&lines) {
            let end = if n == lines.len() {
                kit.link(face, line, (x, y), Ink::Ochre)
            } else {
                kit.text(face, line, x, y, Ink::Ochre)
            };
            wide = wide.max(end - x);
            y += step;
        }
        kit.book_link(heart.book, Rect::new(x - S1, top, wide + 2 * S1, y - top));
    }
    y
}

/// The level `ancient` trees wait for, with a padlock, from `(x, y)` to `right` and `tall`:
/// a link to the page of what they bring.
// check-text: not a data name, the view's words in the player's language
fn paint_ancient(
    kit: &mut Kit<'_>,
    ancient: &HeartLine,
    (x, y): (i32, i32),
    right: i32,
    tall: i32,
) {
    let face = Face::Small;
    kit.padlock(x, y + (kit.line_height(face) - 18) / 2, 1);
    let from = x + 14 + S1;
    let words = kit.fitted(
        face,
        &ancient.text,
        right + S1 - from - kit.link_width(face, ""),
    );
    let end = kit.link(face, &words, (from, y), Ink::Dim);
    let at = Rect::new(x - S1, y, end - x + 2 * S1, tall);
    kit.book_link(ancient.book, at);
}

/// The list of woods over the grove in `r`, two to a row.
// check-text: not a data name, the view's words in the player's language
fn paint_woods(kit: &mut Kit<'_>, woods: &WoodsView, r: PxRect, look: &Look) {
    let rows = i32::try_from(woods.rows.len().div_ceil(2)).unwrap_or(0);
    let tall = (rows * WOODS.1 + 64 + 2 * GAP + 15) / 16 * 16;
    let w = WOODS.0.min(r.w);
    let at = Rect::new(
        (r.x + (r.w - w) / 2) / 8 * 8,
        (r.y + (r.h - tall).max(0) / 2) / 16 * 16,
        w,
        tall,
    );
    // A click past the list closes it.
    kit.buf.hit(r, widget::GROVE, item::CLOSE);
    kit.clear(at);
    kit.patch(at, Patch::Plain);
    let (x, right) = (at.x + S4 / 2, at.x + at.w - S4 / 2);
    kit.text(Face::Name, &woods.title, x, at.y + GAP, Ink::Parchment);
    kit.text(Face::Note, &woods.note, x, at.y + GAP + 28, Ink::Tan);
    let close = Rect::new(right - 28, at.y + GAP, 28, 28);
    kit.text_center(Face::Name, &woods.close, close, close.y, Ink::Tan);
    let half = (right - x - GAP) / 2;
    let per = usize::try_from(rows).unwrap_or(1).max(1);
    for (n, row) in woods.rows.iter().enumerate() {
        let (col, line) = (n / per, n % per);
        let line = Rect::new(
            x + i32::try_from(col).unwrap_or(0) * (half + GAP),
            at.y + 64 + i32::try_from(line).unwrap_or(0) * WOODS.1,
            half,
            WOODS.1 - 2,
        );
        let hit = item::WOOD + u32::try_from(n).unwrap_or(0);
        let over = row.enabled && look.touch(widget::GROVE, hit) != Touch::Rest;
        paint_wood(kit, row, line, (hit, over));
    }
}

/// The room of how long a wood takes, at the right of its row.
const TIME: i32 = 72;

/// A wood of the list over `r`: the hit it is, and whether the pointer is on it.
// check-text: not a data name, the view's words in the player's language
fn paint_wood(kit: &mut Kit<'_>, row: &WoodRow, r: PxRect, (hit, over): (u32, bool)) {
    if row.lit || over {
        kit.tag(r, row.lit);
    }
    let tray = Rect::new(r.x + S1, r.y + 3, 32, 32);
    if !row.icon.id.is_empty() {
        let rim = if row.enabled { Rim::Common } else { Rim::Empty };
        kit.item(&row.icon.id, !row.enabled, tray, rim);
    }
    let x = tray.x + tray.w + S2;
    let right = r.x + r.w - S2;
    let (ink, quiet) = if row.enabled {
        (Ink::Parchment, Ink::Tan)
    } else {
        (Ink::Dim, Ink::Dim)
    };
    let y = kit.middle(Face::Note, r);
    let end = right - kit.width(Face::Note, &row.time);
    kit.text(Face::Note, &row.time, end, y, quiet);
    let name = kit.text(Face::Action, &row.name, x, kit.middle(Face::Action, r), ink) + S2;
    kit.buf.hit(r, widget::GROVE, hit);
    kit.book(row.icon.book, tray);
    // The cuttings lead to where they are had. They stand at the right, so that a
    // click on the name or the middle of the row picks it, as in any list.
    let wide = match row.need {
        Some(_) => kit.link_width(Face::Note, &row.note),
        None => kit.width(Face::Note, &row.note),
    };
    let room = (right - TIME - name).max(0);
    let at = (right - TIME - wide.min(room), y);
    let ink = (Face::Note, quiet);
    let Some(need) = &row.need else {
        kit.need_line(None, &row.note, ink, at, room);
        return;
    };
    kit.need_words(need, &row.note, ink, at, room);
    let from = (at.0 - S1).max(r.x + r.w / 2 + S2);
    kit.need_hit(need, Rect::new(from, r.y, right - TIME + S1 - from, r.h));
}
