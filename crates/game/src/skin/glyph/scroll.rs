//! The skin's scroll bar and the pages' windows on their lists: a bar is
//! two cells wide down its list's right edge, an arrow at each end and a
//! thumb on a track between them, each a `SCROLL` hit
//! ([`crate::shell::scroll::item`]). A list that fits has no bar.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay};

use crate::shell::layout::{Region, ShellLayout};
use crate::shell::scroll::{Bar, Part, item};
use crate::skin::{Ink, Look, target, widget};
use crate::view::PageView;
use crate::view::scroll::ScrollView;

/// A bar's width in cells.
pub const BAR_COLS: i32 = 2;
/// The track's width in pixels.
const TRACK_PX: i32 = 4;
/// The thumb's width in pixels.
const THUMB_PX: i32 = 8;
/// An arrow's height in pixels: its foot is twice as wide.
const ARROW_PX: i32 = 5;

/// The window on `page`'s list or grid from row `at`, the page laid out by
/// `layout`; a page with no list is all shown.
pub fn window(page: &PageView, at: u16, layout: &ShellLayout) -> ScrollView {
    let body = layout.page.inset(1);
    let (shown, of) = match page {
        PageView::Cards(view) => super::cards::rows(view, &body),
        PageView::Workbench(view) => super::workbench::rows(view, &body),
        PageView::Bank(view) => (usize::from(view.rows), usize::from(view.grid_rows())),
        PageView::Shop(view) => super::shop::rows(view, &body),
        PageView::Combat(view) => super::combat::rows(view, &body),
        PageView::Log(view) => super::toasts::log_rows(view, &body),
        _ => (0, 0),
    };
    ScrollView::new(at, shown, of)
}

/// How many cells tall `region` is.
pub fn height(region: &Region) -> usize {
    usize::try_from(region.cells.h.max(0)).unwrap_or(0)
}

/// Paints `bar` of `view` down the right edge of `list` when its rows
/// overflow it, and says what is left of `list` for them.
pub fn paint(
    bar: Bar,
    view: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) -> Region {
    let r = list.cells;
    if !view.overflows() || r.w <= BAR_COLS || r.h < 3 {
        return *list;
    }
    let x = r.x + r.w - BAR_COLS;
    let part = |y, h| Region::new(Rect::new(x, y, BAR_COLS, h), list.cell);
    let (up, down) = (part(r.y, 1), part(r.y + r.h - 1, 1));
    let track = part(r.y + 1, r.h - 2);
    let arrow_ink = |more: bool| look.ink(if more { Ink::Ochre } else { Ink::Ash });
    let px = up.px();
    for i in 0..ARROW_PX {
        // Each row two pixels wider than the one above it, up; the
        // reverse, down.
        let mid = px.x + px.w / 2;
        let top = (px.h - ARROW_PX) / 2;
        let row = |i: i32, y: i32| Rect::new(mid - i - 1, y, 2 * (i + 1), 1);
        let above = Overlay::new(
            row(i, px.y + top + i),
            arrow_ink(view.first > 0),
            Layer::Under,
        );
        let foot = down.px().y + top + i;
        let below = Overlay::new(
            row(ARROW_PX - 1 - i, foot),
            arrow_ink(view.first < view.last_first()),
            Layer::Under,
        );
        buf.add_overlay(above);
        buf.add_overlay(below);
    }
    let t = track.px();
    let (top, size) = view.thumb(t.h);
    let strip = |w: i32, y: i32, h: i32| Rect::new(t.x + (t.w - w) / 2, y, w, h);
    buf.add_overlay(Overlay::new(
        strip(TRACK_PX, t.y, t.h),
        look.ink(Ink::Well),
        Layer::Under,
    ));
    buf.add_overlay(Overlay::new(
        strip(THUMB_PX, t.y + top, size),
        look.ink(Ink::Edge),
        Layer::Under,
    ));
    target(buf, &up, widget::SCROLL, item(bar, Part::Up));
    target(buf, &down, widget::SCROLL, item(bar, Part::Down));
    target(buf, &track, widget::SCROLL, item(bar, Part::Track));
    Region::new(Rect::new(r.x, r.y, r.w - BAR_COLS, r.h), list.cell)
}
