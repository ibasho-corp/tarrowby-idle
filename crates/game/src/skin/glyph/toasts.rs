//! The painters of the toasts, the floaters and the log page: the toasts
//! leather tags down the right of the page's head, each its own
//! `TOAST` hit, their ink by kind and quiet as they end; the floaters, a
//! gain each, rising over the page's place; and the log page, its lines
//! beside what the visit came to.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{BUTTON, GAP, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, motion, widget};
use crate::view::ScrollView;
use crate::view::overlay::{FloaterView, LogRow, LogView, ToastKind, ToastView};

/// The ticks before its end that a toast dims.
const FADE_TICKS: u32 = 30;
/// How far a floater rises over its life, in pixels.
const RISE: i32 = 32;
/// A floater's line, in pixels.
const LINE: i32 = 24;
/// Where the floaters rise, from the head's left: past its skill's bar.
const GAIN_X: i32 = super::header::SKILL_END + S4;
/// From one toast to the next, in pixels.
const STEP: i32 = 40;
/// What each line under a toast's words adds, in pixels.
const MORE: i32 = 16;
/// A toast's picture.
const ICON: i32 = 32;
/// How far a toast slides in from, and the ticks it takes.
const SLIDE: i32 = 32;
/// The ticks a toast slides for.
const SLIDE_TICKS: u32 = 12;

/// The ink of a toast of `kind`.
fn ink(kind: ToastKind) -> Ink {
    match kind {
        ToastKind::Got => Ink::Parchment,
        ToastKind::Level | ToastKind::Coins => Ink::Ochre,
        ToastKind::Rare => Ink::QlGold,
        ToastKind::Stopped | ToastKind::Refused => Ink::Danger,
        ToastKind::Away | ToastKind::Homestead => Ink::Moss,
    }
}

/// `+` or `-`, by which way `copper` coins went.
const fn sign(copper: i64) -> &'static str {
    if copper < 0 { "-" } else { "+" }
}

/// How wide [`coins`] is.
fn coins_width(kit: &Kit<'_>, copper: i64) -> i32 {
    kit.width(Face::Body, sign(copper)) + kit.coins_width(Face::Body, copper.unsigned_abs())
}

/// `copper` coins gained or spent, from `(x, y)`.
fn coins(kit: &mut Kit<'_>, copper: i64, (x, y): (i32, i32), ink: Ink) {
    let end = kit.text(Face::Body, sign(copper), x, y, ink);
    kit.coins(Face::Body, copper.unsigned_abs(), (end, y), ink);
}

/// How far a long toast comes out of its column, over the page's band.
const OUT: i32 = 96;

/// A toast's place at rest, and its words in the room there is for them.
struct Placed<'a> {
    toast: &'a ToastView,
    at: PxRect,
    face: Face,
    words: String,
    /// The room its lines have.
    long: i32,
}

/// Where the newest of `toasts` that fit lie at rest, as [`paint`] says.
pub fn places(
    kit: &Kit<'_>,
    toasts: &[ToastView],
    card: Option<PxRect>,
    region: &Region,
) -> Vec<PxRect> {
    placed(kit, toasts, card, region)
        .iter()
        .map(|one| one.at)
        .collect()
}

/// Lays out the newest of `toasts` that fit.
fn placed<'a>(
    kit: &Kit<'_>,
    toasts: &'a [ToastView],
    card: Option<PxRect>,
    region: &Region,
) -> Vec<Placed<'a>> {
    let r = region.px();
    // The newest that fit, a toast with more lines being taller.
    let mut room = r.h;
    let fit = toasts.iter().rev().take_while(|toast| {
        room -= tall(toast);
        room >= 0
    });
    let first = toasts.len() - fit.count();
    let before = ICON + S2;
    let mut y = r.y + S1;
    let lay = |toast: &'a ToastView| {
        // Its name gives way, never the number after it.
        let tail = match toast.tail.as_str() {
            "" => 0,
            tail => S1 + kit.width(Face::Body, tail),
        };
        let faces = [Face::Body, Face::Note];
        // A long one comes out of its column.
        let room = r.w + OUT - before - 2 * S3 - tail;
        let (face, words) = kit.fitted_in(&faces, &toast.text, room);
        let long = match toast.copper {
            Some(copper) => coins_width(kit, copper),
            None => kit.width(face, &words) + tail,
        };
        let most = r.w - before - 2 * S3;
        let under = toast.lines.iter().map(|l| kit.link_width(Face::Note, l));
        let long = long.max(under.max().unwrap_or(0).min(most));
        let w = (long + before + 2 * S3) / 2 * 2;
        let from = r.x + r.w - w;
        if let Some(card) = card.filter(|c| c.x + c.w + S1 > from && c.y + c.h + S2 > y) {
            y = card.y + card.h + S2;
        }
        let at = Rect::new(from, y, w, tall(toast) - S1);
        y += tall(toast);
        Placed {
            toast,
            at,
            face,
            words,
            long,
        }
    };
    toasts.iter().skip(first).map(lay).collect()
}

/// Paints `toasts` down from the top of `region`, the newest lowest: each
/// as wide as its words against the region's right edge, its picture before
/// them, a copper line round it so it stands off what it lies on. None lies on
/// the `card` of a find, which has buttons: one too wide for the room beside it
/// goes under it.
pub fn paint(
    skin: &dyn Skin,
    toasts: &[ToastView],
    card: Option<PxRect>,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    let all = placed(&kit, toasts, card, region);
    let first = toasts.len() - all.len();
    let before = ICON + S2;
    for (i, one) in (first..).zip(all) {
        let Placed {
            toast,
            at: rest,
            face,
            words,
            long,
        } = one;
        // It comes in from the right, and goes quiet as it ends.
        let slid = if look.is_still() {
            0
        } else {
            SLIDE - motion::ease_out(toast.age, SLIDE_TICKS, SLIDE)
        };
        let at = Rect::new(rest.x + slid, rest.y, rest.w, rest.h);
        let ending = toast.age.saturating_add(FADE_TICKS) >= toast.life;
        kit.plate(at, if ending { Ink::Edge } else { Ink::Copper });
        let picture = Rect::new(at.x + S2, at.y + (at.h - ICON) / 2, ICON, ICON);
        kit.icon(&toast.icon.id, false, picture);
        if toast.kind == ToastKind::Rare {
            kit.spark(picture.x + ICON, picture.y + S1);
        }
        let ink = if ending { Ink::Tan } else { ink(toast.kind) };
        let line = Rect::new(at.x, at.y, at.w, STEP - S1);
        let top = kit.middle(Face::Body, line) - if toast.lines.is_empty() { 0 } else { 4 };
        let x = picture.x + before;
        if let Some(copper) = toast.copper {
            coins(&mut kit, copper, (x, top), ink);
        } else {
            let end = kit.text(face, &words, x, top, ink);
            kit.text(Face::Body, &toast.tail, end + S1, top, ink);
        }
        let mut under = at.y + STEP - S1 - 8;
        for (n, line) in toast.lines.iter().enumerate() {
            // The link's arrow is a part of it.
            let arrow = kit.link_width(Face::Note, "");
            let room = long - if n == 0 { arrow } else { 0 };
            let line = kit.fitted(Face::Note, line, room);
            if n == 0 {
                kit.link(Face::Note, &line, (x, under), Ink::Parchment);
            } else {
                kit.text(Face::Note, &line, x, under, Ink::Tan);
            }
            under += MORE;
        }
        let item = u32::try_from(i).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::TOAST, item);
    }
}

/// How much room `toast` takes down the column.
fn tall(toast: &ToastView) -> i32 {
    let more = i32::try_from(toast.lines.len()).unwrap_or(0);
    STEP + more * MORE
}

/// Which of `floaters` (oldest first) are shown, and how far up each is.
/// Gains of a fight come fast: one that would lie over a newer one is gone
/// before its time.
fn lines(floaters: &[FloaterView]) -> Vec<(usize, i32)> {
    let (mut stacked, mut last) = (0, None);
    let mut all = Vec::new();
    for (n, floater) in floaters.iter().enumerate() {
        stacked = if last == Some(floater.age) {
            stacked + 1
        } else {
            0
        };
        last = Some(floater.age);
        if stacked <= 2 {
            let risen = motion::rise(floater.age, floater.life, RISE);
            all.push((floater.age, n, risen + stacked * LINE));
        }
    }
    all.sort_by_key(|&(age, n, _)| (age, n));
    let mut shown: Vec<(usize, i32)> = Vec::new();
    for (_, n, up) in all {
        if shown.iter().all(|(_, other)| (up - other).abs() >= LINE) {
            shown.push((n, up));
        }
    }
    shown
}

/// Paints `floaters` rising through the head `head`, over the page's
/// place: those of one moment one over the other, three at most, and none
/// over another, the newest first ([`lines`]).
pub fn floaters(
    skin: &dyn Skin,
    floaters: &[FloaterView],
    head: &Region,
    pet: Option<i32>,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = head.px();
    let mut kit = Kit::new(skin, look, buf).over();
    for (n, up) in lines(floaters) {
        let floater = &floaters[n];
        let w = kit.width(Face::Name, &floater.text);
        let y = r.y + r.h - 56 - up;
        let x = r.x + GAIN_X;
        // Beside the pet, never over it.
        let x = pet
            .filter(|&pet| x + w + PAD > pet && x < pet + super::pet::SIDE)
            .map_or(x, |pet| pet - PAD - w);
        kit.scrim((x + w / 2, y + 14), w + 2 * PAD, 40);
        let ink = if floater.failed { Ink::Tan } else { Ink::Moss };
        kit.text_on_scene(Face::Name, &floater.text, x, y, ink);
    }
}

/// A line of the log, its picture's tray, and the sheet beside the list.
const ROW: (i32, i32, i32) = (46, 40, 284);

/// The log's parts in the page `page`: its tabs' line, its list (whole
/// cells, for its scroll bar) and the tally's sheet.
fn log_parts(page: &Region) -> (PxRect, Region, PxRect) {
    let r = page.px();
    let inside = Rect::new(r.x + S4, r.y + S3, r.w - 2 * S4, r.h - 2 * S3);
    let (cw, ch) = page.cell;
    let sheet = Rect::new(inside.x + inside.w - ROW.2, inside.y, ROW.2, inside.h - S1);
    let tabs = Rect::new(inside.x, inside.y, sheet.x - S3 - inside.x, TAB);
    let top = (inside.y + TAB + S2 + ch - 1) / ch;
    let left = inside.x / cw;
    let cells = Rect::new(
        left,
        top,
        ((sheet.x - S3) / cw - left).max(0),
        ((inside.y + inside.h) / ch - top).max(0),
    );
    (tabs, Region::new(cells, page.cell), sheet)
}

/// How many of the log's lines the page `page` shows, and how many there
/// are.
pub fn log_rows(view: &LogView, page: &Region) -> (usize, usize) {
    let (_, list, _) = log_parts(page);
    let shown = usize::try_from(list.px().h / ROW.0).unwrap_or(0);
    (shown, view.rows.len())
}

/// Paints the log page's `view` in `page`: its tabs, its lines from the one
/// `scroll` starts at, and what the visit came to on a sheet beside them.
pub fn log(
    skin: &dyn Skin,
    view: &LogView,
    scroll: ScrollView,
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let (tabs, list, sheet) = log_parts(page);
    let mut kit = Kit::new(skin, look, buf);
    let named = view.tabs.iter().map(|t| (t.label.as_str(), t.current));
    let end = kit.tabs(named, (tabs.x, tabs.y), tabs.x + tabs.w) + S2;
    let y = kit.middle(Face::Note, tabs);
    let right = tabs.x + tabs.w;
    let title = kit.fitted(Face::Note, &view.title, right - end);
    kit.text_right(Face::Note, &title, right, y, Ink::Dim);
    tally(&mut kit, view, sheet);
    if view.rows.is_empty() {
        nothing(&mut kit, view, list.px());
        return;
    }
    let r = super::scroll::paint(skin, Bar::Page, scroll, &list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let rows = view.rows.iter().skip(usize::from(scroll.first));
    // cut: it scrolls.
    for (n, row) in (0..).zip(rows.take(usize::from(scroll.shown))) {
        let at = Rect::new(r.x, r.y + n * ROW.0, r.w - S2, ROW.0);
        log_line(&mut kit, row, at);
    }
}

/// A line of the log over `r`.
fn log_line(kit: &mut Kit<'_>, row: &LogRow, r: PxRect) {
    let tray = Rect::new(r.x, r.y + (r.h - ROW.1) / 2, ROW.1, ROW.1);
    let rim = if row.kind == ToastKind::Rare {
        Rim::Masterwork
    } else {
        Rim::Common
    };
    kit.item(&row.icon.id, false, tray, rim);
    let x = tray.x + ROW.1 + GAP;
    let right = r.x + r.w;
    let y = kit.middle(Face::Note, r);
    kit.text_right(Face::Note, &row.ago, right, y, Ink::Dim);
    // The quality in a column of its own, so the eye runs down it.
    let struck = right - 190;
    let middle = |kit: &Kit<'_>, face| kit.middle(face, r);
    let y = middle(kit, Face::Body);
    if let Some((ql, band)) = &row.ql {
        kit.quality(Face::Body, *band, ql, struck, y);
    }
    let room = if row.ql.is_some() {
        struck
    } else {
        right - kit.width(Face::Note, &row.ago)
    } - S2
        - x;
    let coins_wide = |copper| kit.coins_width(Face::Body, copper) + S2;
    let room = room - row.paid.map_or(0, coins_wide);
    // A long line is written smaller before it is cut.
    let (face, words) = kit.fitted_in(&[Face::Body, Face::Note], &row.text, room);
    if let Some(copper) = row.copper {
        coins(kit, copper, (x, y), ink(row.kind));
    } else {
        let line = middle(kit, face);
        let end = kit.text(face, &words, x, line, ink(row.kind));
        if let Some(paid) = row.paid {
            kit.coins(Face::Body, paid, (end + S2, y), ink(row.kind));
        }
    }
    kit.fill(Rect::new(x, r.y + r.h - 1, right - x, 1), Ink::Edge);
}

/// The log with no line, in `r`: the lamp unlit, and how to light it.
fn nothing(kit: &mut Kit<'_>, view: &LogView, r: PxRect) {
    let y = r.y + r.h / 2 - 90;
    kit.lamp(r.x + r.w / 2 - 24, y, false, r);
    kit.text_center(Face::Head, &view.empty, r, y + 96, Ink::Tan);
    kit.text_center(Face::Body, &view.empty_how, r, y + 134, Ink::Dim);
}

/// What the visit came to, on the hung sheet `r`.
fn tally(kit: &mut Kit<'_>, view: &LogView, r: PxRect) {
    // check-text: not player text, an icon id
    const BOOK: &str = "page.log";
    kit.vellum(r, true);
    let tray = Rect::new(r.x + (r.w - 88) / 2, r.y + 38, 88, 88);
    kit.item(BOOK, false, tray, Rim::Common);
    let y = tray.y + tray.h + S2;
    kit.text_center(Face::Head, &view.tally_title, r, y, Ink::Script);
    let y = y + kit.line_height(Face::Head) + S1;
    kit.fill(Rect::new(r.x + PAD, y, r.w - 2 * PAD, 2), Ink::ScriptRule);
    let foot = r.y + r.h - PAD;
    let room = if view.last_away.is_some() {
        BUTTON + S2
    } else {
        0
    };
    super::bank::facts(kit, &view.tally, r, y + S2, foot - room);
    if let Some(button) = &view.last_away {
        let w = kit.button_width(&button.label);
        let at = Rect::new(r.x + (r.w - w) / 4 * 2, foot - BUTTON, w, BUTTON);
        kit.button(&button.label, at, Press::Quiet, (widget::BUTTON, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_gain_is_painted_over_another() {
        let at = |age| FloaterView {
            text: "+0.0100".to_owned(),
            failed: false,
            age,
            life: 60,
        };
        for between in 1..60 {
            let old = [at(between), at(between), at(between)];
            let all: Vec<FloaterView> = old.into_iter().chain([at(0), at(0), at(0)]).collect();
            let shown = lines(&all);
            for (i, (_, up)) in shown.iter().enumerate() {
                let apart = |(_, other): &(usize, i32)| (up - other).abs() >= LINE;
                assert!(shown[i + 1..].iter().all(apart), "{between}: {shown:?}");
            }
            for new in 3..6 {
                assert!(shown.iter().any(|(n, _)| *n == new), "the newest show");
            }
        }
    }
}
