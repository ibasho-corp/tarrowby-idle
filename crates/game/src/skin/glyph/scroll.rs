//! The skin's scroll bar and the pages' windows on their lists: a bar is
//! two cells wide down its list's right edge, an arrow at each end and a
//! thumb on a track between them, each a `SCROLL` hit
//! ([`crate::shell::scroll::item`]). A list that fits has no bar.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::shell::layout::{Region, ShellLayout};
use crate::shell::scroll::{Bar, Part, item};
use crate::skin::measure::Measure;
use crate::skin::{Kit, Look, Skin, target, widget};
use crate::view::PageView;
use crate::view::scroll::ScrollView;

/// A bar's width in cells.
pub const BAR_COLS: i32 = 2;
/// The window on `page`'s list or grid from row `at`, the page laid out by
/// `layout`; a page with no list is all shown.
pub fn window(page: &PageView, at: u16, layout: &ShellLayout, measure: Measure<'_>) -> ScrollView {
    let body = layout.page.framed();
    let (shown, of) = match page {
        PageView::Cards(view) => super::cards::rows(view, &body),
        PageView::Workbench(view) => super::workbench::rows(view, &body),
        PageView::Upgrade(view) => super::upgrade::rows(view, &body),
        PageView::Kitchen(view) => super::kitchen::rows(view, &body),
        PageView::Plots(view) => super::plots::rows(view, &body),
        PageView::Bank(view) => (usize::from(view.rows), usize::from(view.grid_rows())),
        PageView::Shop(view) => super::shop::rows(view, &body),
        PageView::Homestead(view) => super::homestead::rows(view, &body),
        PageView::Pens(view) => super::ranch::rows(view, &layout.page),
        PageView::Character(view) => super::character::rows(view, &body),
        PageView::Gear(view) => super::gear::rows(view, &body),
        PageView::Collection(view) => super::collection::rows(view, &body),
        PageView::Almanac(view) => return super::almanac::window(view, at, &body, measure),
        PageView::Log(view) => super::toasts::log_rows(view, &layout.page),
        _ => (0, 0),
    };
    ScrollView::new(at, shown, of)
}

/// The window on the list of the sheet beside `page`'s own from row `at`, and
/// where on the screen the wheel turns it.
pub fn side(
    page: &PageView,
    at: u16,
    layout: &ShellLayout,
    measure: Measure<'_>,
) -> (ScrollView, Option<PxRect>) {
    match page {
        PageView::Pens(view) => super::ranch::side(view, at, &layout.page, measure),
        _ => (ScrollView::default(), None),
    }
}

/// The window from row `at` on rows of `heights` in a room `room` tall: as many
/// as always fit, wherever it is scrolled to, so that every row can be reached.
pub fn uneven(at: u16, heights: &[i32], room: i32) -> ScrollView {
    if heights.iter().sum::<i32>() <= room {
        return ScrollView::new(at, heights.len(), heights.len());
    }
    let from = |first: usize| {
        let mut left = room;
        let fit = heights[first..].iter().take_while(|&&tall| {
            left -= tall;
            left >= 0
        });
        let fit = fit.count();
        // The last ones need no more after them.
        (first + fit < heights.len()).then_some(fit)
    };
    let least = (0..heights.len()).filter_map(from).min().unwrap_or(1);
    ScrollView::new(at, least.max(1), heights.len())
}

/// The row of `page`'s grid its `n`th card or offer is in.
pub fn row_of(page: &PageView, n: usize, layout: &ShellLayout) -> usize {
    let across = match page {
        PageView::Cards(view) => super::cards::across(view, &layout.page.framed()),
        PageView::Shop(_) => super::shop::COLS,
        _ => 1,
    };
    n / across.max(1)
}

/// How many cells tall `region` is.
pub fn height(region: &Region) -> usize {
    usize::try_from(region.cells.h.max(0)).unwrap_or(0)
}

/// Paints `bar` of `view` down the right edge of `list` when its rows
/// overflow it, and says what is left of `list` for them.
pub fn paint(
    skin: &dyn Skin,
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
    let mut kit = Kit::new(skin, look, buf);
    kit.arrow(up.px(), false, view.first > 0);
    kit.arrow(down.px(), true, view.first < view.last_first());
    let t = track.px();
    let (top, size) = view.thumb(t.h);
    kit.scroller(t, top, size);
    target(buf, &up, widget::SCROLL, item(bar, Part::Up));
    target(buf, &down, widget::SCROLL, item(bar, Part::Down));
    target(buf, &track, widget::SCROLL, item(bar, Part::Track));
    Region::new(Rect::new(r.x, r.y, r.w - BAR_COLS, r.h), list.cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_uneven_row_is_whole_somewhere() {
        for (heights, room) in [
            (vec![40, 40, 40], 120),
            (vec![100, 20, 20, 20, 100], 130),
            (vec![20, 20, 20, 20, 90, 20], 100),
            (vec![60; 12], 200),
        ] {
            let last = uneven(u16::MAX, &heights, room);
            let mut seen = vec![false; heights.len()];
            for first in 0..=last.last_first() {
                let view = uneven(first, &heights, room);
                let (from, shown) = (usize::from(view.first), usize::from(view.shown));
                let rows = from..(from + shown).min(heights.len());
                assert!(
                    heights[rows.clone()].iter().sum::<i32>() <= room,
                    "{heights:?}"
                );
                for n in rows {
                    seen[n] = true;
                }
            }
            assert!(seen.iter().all(|s| *s), "{heights:?}: {seen:?}");
        }
    }
}
