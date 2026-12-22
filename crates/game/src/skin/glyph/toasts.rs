//! The painters of the toasts, the floaters and the log page: the toasts
//! leather tags stacked up from the bottom of their corner, each its own
//! `TOAST` hit, their ink by kind and quiet as they end; the floaters, a
//! gain each, rising over the page's place; and the log's lines down the
//! log page.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::scroll::height;
use super::shell::print_to;
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{PAD, S2};
use crate::skin::{Face, Ink, Kit, Look, Skin, motion, widget};
use crate::view::ScrollView;
use crate::view::overlay::{FloaterView, LogView, ToastKind, ToastView};

/// The ticks before its end that a toast dims.
const FADE_TICKS: u32 = 30;
/// How far a floater rises over its life, in pixels.
const RISE: i32 = 32;
/// Where the floaters rise, from the head's left: past its skill's bar.
const GAIN_X: i32 = 456;
/// From one toast to the next, in pixels: two rows.
const STEP: i32 = 32;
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
        ToastKind::Broke | ToastKind::Stopped | ToastKind::Refused => Ink::Danger,
        ToastKind::Away => Ink::Moss,
    }
}

/// Paints `toasts` up from the foot of `region`, the newest lowest: each
/// a tag as wide as its words against the region's right edge.
pub fn paint(
    skin: &dyn Skin,
    toasts: &[ToastView],
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    let shown = usize::try_from(r.h / STEP).unwrap_or(0).min(toasts.len());
    let first = toasts.len() - shown;
    let mut kit = Kit::new(skin, look, buf).over();
    let mut y = r.y + r.h - STEP * i32::try_from(shown).unwrap_or(0);
    for (i, toast) in toasts.iter().enumerate().skip(first) {
        let words = kit.fitted(Face::Body, &toast.text, r.w - 2 * PAD);
        let w = kit.width(Face::Body, &words) / 2 * 2 + 2 * PAD;
        // It comes in from the right, and goes quiet as it ends.
        let slid = SLIDE - motion::ease_out(toast.age, SLIDE_TICKS, SLIDE);
        let at = Rect::new(r.x + r.w - w + slid, y, w, STEP - 2);
        kit.tag(at, true);
        if toast.kind == ToastKind::Rare {
            kit.spark(at.x + S2, at.y + at.h / 2);
        }
        let ending = toast.age.saturating_add(FADE_TICKS) >= toast.life;
        let ink = if ending { Ink::Tan } else { ink(toast.kind) };
        let top = kit.middle(Face::Body, at);
        kit.text(Face::Body, &words, at.x + PAD, top, ink);
        let item = u32::try_from(i).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::TOAST, item);
        y += STEP;
    }
}

/// Paints `floaters` rising through the head `head`, over the page's
/// place: those of one moment one over the other, three at most.
pub fn floaters(
    skin: &dyn Skin,
    floaters: &[FloaterView],
    head: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = head.px();
    let mut kit = Kit::new(skin, look, buf).over();
    let mut stacked = 0;
    let mut last = None;
    for floater in floaters {
        stacked = if last == Some(floater.age) {
            stacked + 1
        } else {
            0
        };
        last = Some(floater.age);
        if stacked > 2 {
            continue;
        }
        let risen = motion::rise(floater.age, floater.life, RISE);
        let y = r.y + r.h - 56 - risen - stacked * 24;
        kit.text_on_scene(Face::Name, &floater.text, r.x + GAIN_X, y, Ink::Moss);
    }
}

/// The rows over the log's lines: its heading and a gap.
const LOG_TOP: i32 = 2;

/// How many of the log's lines the page's inside `body` shows, and how
/// many there are.
pub fn log_rows(view: &LogView, body: &Region) -> (usize, usize) {
    let top = usize::try_from(LOG_TOP).unwrap_or(0);
    (height(body).saturating_sub(top), view.lines.len())
}

/// Paints the log page's `view` inside `region` (the page's frame), its
/// lines scrolled by `scroll`.
pub fn log(
    skin: &dyn Skin,
    view: &LogView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let inner = region.framed();
    let r = inner.cells;
    if r.h <= LOG_TOP {
        return;
    }
    let right = r.x + r.w;
    print_to(
        buf,
        r.x + 1,
        r.y,
        right,
        &view.title,
        look.ink(Ink::Parchment),
    );
    if view.lines.is_empty() {
        print_to(
            buf,
            r.x + 1,
            r.y + 2,
            right,
            &view.empty,
            look.ink(Ink::Dim),
        );
        return;
    }
    let list = Rect::new(r.x, r.y + LOG_TOP, r.w, r.h - LOG_TOP);
    let list = Region::new(list, inner.cell);
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list, look, buf);
    let lines = view.lines.iter().skip(usize::from(scroll.first));
    for (line, y) in lines.zip(list.cells.y..list.bottom()) {
        print_to(buf, r.x + 1, y, list.right(), line, look.ink(Ink::Text));
    }
}
