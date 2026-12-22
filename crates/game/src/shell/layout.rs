//! Where things go on the console, in whole cells (architecture §13.5).
//!
//! A [`Region`] is a rectangle of cells that knows its cells' size in
//! pixels, so a painter asks it for pixels ([`Region::px`]) for its bars and
//! hits. Regions split into rows and columns of fixed sizes or shares of
//! what is left ([`Size`]), and shrink ([`Region::inset`]). The shell's
//! regions ([`ShellLayout::of`]) come from the buffer's size, never from
//! constants of the console: a console of another size lays itself out.
//!
//! A game-side stand-in for the engine's layout (engine ticket 2329): its
//! names are the ones a page would use there, so moving to it is a swap.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

/// The sidebar's width in cells, on a console wide enough (a quarter of
/// the width on a narrower one).
pub const SIDEBAR_COLS: i32 = 28;
/// The header's rows: the page's title line, the active strip, a rule.
pub const HEADER_ROWS: i32 = 3;
/// The hint row's height.
pub const HINT_ROWS: i32 = 1;
/// The toasts' box: five toasts and its frame.
pub const TOAST_COLS: i32 = 46;
/// The toasts' box's height.
pub const TOAST_ROWS: i32 = 7;
/// The largest modal, in cells; a smaller page gets a smaller one.
pub const MODAL_COLS: i32 = 84;
/// The largest modal's height.
pub const MODAL_ROWS: i32 = 26;

/// One part of a split: a fixed number of cells, or a share of what the
/// fixed parts leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// This many cells (fewer if the region runs out).
    Cells(i32),
    /// An equal share of the cells the fixed parts leave; the first fills
    /// take one more each when they don't divide evenly.
    Fill,
}

/// A rectangle of cells, with its cells' size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// Its cells.
    pub cells: Rect,
    /// A cell's width and height in pixels.
    pub cell: (i32, i32),
}

impl Region {
    /// `cells`, of cells `cell` pixels wide and high.
    pub const fn new(cells: Rect, cell: (i32, i32)) -> Self {
        Self { cells, cell }
    }

    /// The whole of `buf`.
    pub fn whole(buf: &GlyphBuffer) -> Self {
        Self::new(buf.bounds(), buf.spec().cell_px())
    }

    /// Its pixels.
    pub fn px(&self) -> PxRect {
        let (cw, ch) = self.cell;
        Rect::new(
            self.cells.x.saturating_mul(cw),
            self.cells.y.saturating_mul(ch),
            self.cells.w.max(0).saturating_mul(cw),
            self.cells.h.max(0).saturating_mul(ch),
        )
    }

    /// Whether it has no cells.
    pub const fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The column just past its right edge.
    pub const fn right(&self) -> i32 {
        self.cells.x.saturating_add(self.cells.w)
    }

    /// The row just below its bottom edge.
    pub const fn bottom(&self) -> i32 {
        self.cells.y.saturating_add(self.cells.h)
    }

    /// The same cells' size, at `cells`.
    const fn at(&self, cells: Rect) -> Self {
        Self::new(cells, self.cell)
    }

    /// Its rows, top to bottom, sized by `sizes`.
    pub fn split_rows(&self, sizes: &[Size]) -> Vec<Region> {
        let r = self.cells;
        spans(r.h, sizes)
            .into_iter()
            .map(|(at, len)| self.at(Rect::new(r.x, r.y + at, r.w, len)))
            .collect()
    }

    /// Its columns, left to right, sized by `sizes`.
    pub fn split_cols(&self, sizes: &[Size]) -> Vec<Region> {
        let r = self.cells;
        spans(r.w, sizes)
            .into_iter()
            .map(|(at, len)| self.at(Rect::new(r.x + at, r.y, len, r.h)))
            .collect()
    }

    /// It, `n` cells smaller on every side (empty, at its middle, when it
    /// is too small).
    #[must_use]
    pub fn inset(&self, n: i32) -> Region {
        let cells = self.cells;
        let width = cells.w.saturating_sub(n.saturating_mul(2)).max(0);
        let height = cells.h.saturating_sub(n.saturating_mul(2)).max(0);
        let left = cells.x.saturating_add(cells.w.saturating_sub(width) / 2);
        let top = cells.y.saturating_add(cells.h.saturating_sub(height) / 2);
        self.at(Rect::new(left, top, width, height))
    }

    /// What a frame drawn round it leaves free: a row at its top and foot,
    /// and two columns at each side, so its text never touches the frame.
    #[must_use]
    pub fn framed(&self) -> Region {
        let r = self.inset(1).cells;
        let w = r.w.saturating_sub(2).max(0);
        self.at(Rect::new(r.x + (r.w - w) / 2, r.y, w, r.h))
    }

    /// A region `w × h` in its middle, no larger than it.
    #[must_use]
    pub fn centered(&self, w: i32, h: i32) -> Region {
        let w = w.clamp(0, self.cells.w.max(0));
        let h = h.clamp(0, self.cells.h.max(0));
        self.at(Rect::centered_in(self.cells, w, h))
    }
}

/// Where each of `sizes` starts in `0..len`, and its length.
fn spans(len: i32, sizes: &[Size]) -> Vec<(i32, i32)> {
    let len = len.max(0);
    let mut left = len;
    let mut fixed = Vec::with_capacity(sizes.len());
    for size in sizes {
        fixed.push(match *size {
            Size::Cells(n) => {
                let take = n.clamp(0, left);
                left -= take;
                Some(take)
            }
            Size::Fill => None,
        });
    }
    let fills = i32::try_from(fixed.iter().filter(|f| f.is_none()).count()).unwrap_or(i32::MAX);
    let (share, extra) = if fills == 0 {
        (0, 0)
    } else {
        (left / fills, left % fills)
    };
    let mut fill_index = 0;
    let mut at = 0;
    fixed
        .into_iter()
        .map(|f| {
            let length = f.unwrap_or_else(|| {
                fill_index += 1;
                share + i32::from(fill_index <= extra)
            });
            let span = (at, length);
            at += length;
            span
        })
        .collect()
}

/// The shell's regions (the diagram of architecture §13.5): the sidebar
/// down the left, the header across the top of the rest, the page under
/// it, the hint row at the bottom; the toasts in the page's bottom-right
/// corner and a modal in its middle, over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellLayout {
    /// The page's title line, the active strip and a rule under them.
    pub header: Region,
    /// Down the left, the whole height: the pages by group, and the
    /// characteristics at its foot.
    pub sidebar: Region,
    /// The page being shown.
    pub page: Region,
    /// What a click does on what the pointer is over.
    pub hint: Region,
    /// The toasts, over the page's bottom-right corner.
    pub toasts: Region,
    /// A modal, over the page's middle.
    pub modal: Region,
}

impl ShellLayout {
    /// The regions of a frame the size of `buf`.
    pub fn of(buf: &GlyphBuffer) -> ShellLayout {
        Self::in_region(Region::whole(buf))
    }

    /// The regions of `whole`.
    pub fn in_region(whole: Region) -> ShellLayout {
        let sidebar_cols = SIDEBAR_COLS.min(whole.cells.w.max(0) / 4);
        let [sidebar, rest] = two(whole.split_cols(&[Size::Cells(sidebar_cols), Size::Fill]));
        let rows = rest.split_rows(&[Size::Cells(HEADER_ROWS), Size::Fill, Size::Cells(HINT_ROWS)]);
        let [header, page, hint] = three(rows);
        let w = TOAST_COLS.min(page.cells.w.saturating_sub(2).max(0));
        let h = TOAST_ROWS.min(page.cells.h);
        let toasts = page.at(Rect::new(
            (page.right() - w - 2).max(page.cells.x),
            (page.bottom() - h - 1).max(page.cells.y),
            w,
            h,
        ));
        let modal = page.inset(2).centered(MODAL_COLS, MODAL_ROWS);
        ShellLayout {
            header,
            sidebar,
            page,
            hint,
            toasts,
            modal,
        }
    }
}

/// The two regions of a split into two.
fn two(parts: Vec<Region>) -> [Region; 2] {
    let mut it = parts.into_iter();
    let empty = Region::new(Rect::new(0, 0, 0, 0), (1, 1));
    [it.next().unwrap_or(empty), it.next().unwrap_or(empty)]
}

/// The three regions of a split into three.
fn three(parts: Vec<Region>) -> [Region; 3] {
    let mut it = parts.into_iter();
    let empty = Region::new(Rect::new(0, 0, 0, 0), (1, 1));
    [
        it.next().unwrap_or(empty),
        it.next().unwrap_or(empty),
        it.next().unwrap_or(empty),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::prelude::{Cell, ConsoleSpec, Rgb};

    fn buffer(spec: ConsoleSpec) -> GlyphBuffer {
        let black = Rgb::new(0, 0, 0);
        GlyphBuffer::with_spec(spec, Cell::new(' ', black, black))
    }

    /// The architecture's console: 160 × 45 cells of 6 × 12.
    const SMALL_CELLS: ConsoleSpec = ConsoleSpec {
        cols: 160,
        rows: 45,
        cell_w: 6,
        cell_h: 12,
    };

    #[test]
    fn the_shell_on_160_by_45_is_the_diagrams() {
        for spec in [SMALL_CELLS, crate::CONSOLE] {
            let l = ShellLayout::of(&buffer(spec));
            assert_eq!(l.sidebar.cells, Rect::new(0, 0, 28, 45));
            assert_eq!(l.header.cells, Rect::new(28, 0, 132, 3));
            assert_eq!(l.page.cells, Rect::new(28, 3, 132, 41));
            assert_eq!(l.hint.cells, Rect::new(28, 44, 132, 1));
            assert_eq!(l.toasts.cells, Rect::new(112, 36, 46, 7));
            assert_eq!(l.modal.cells, Rect::new(52, 10, 84, 26));
        }
    }

    #[test]
    fn pixels_follow_the_cell_size() {
        let small = ShellLayout::of(&buffer(SMALL_CELLS));
        assert_eq!(small.sidebar.px(), Rect::new(0, 0, 168, 540));
        assert_eq!(small.page.px(), Rect::new(168, 36, 792, 492));
        let large = ShellLayout::of(&buffer(ConsoleSpec::text(160, 45)));
        assert_eq!(large.sidebar.px(), Rect::new(0, 0, 224, 720));
        assert_eq!(large.page.px(), Rect::new(224, 48, 1056, 656));
    }

    /// Whether `inner` lies inside `outer`.
    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.is_empty()
            || (inner.x >= outer.x
                && inner.y >= outer.y
                && inner.x + inner.w <= outer.x + outer.w
                && inner.y + inner.h <= outer.y + outer.h)
    }

    #[test]
    fn every_size_tiles_the_frame_and_keeps_the_overlays_in_the_page() {
        for cols in (4..=220).step_by(7) {
            for rows in (3..=90).step_by(5) {
                let buf = buffer(ConsoleSpec::text(cols, rows));
                let l = ShellLayout::of(&buf);
                let tiles = [l.sidebar, l.header, l.page, l.hint];
                let area: i32 = tiles.iter().map(|r| r.cells.w * r.cells.h).sum();
                assert_eq!(area, i32::from(cols) * i32::from(rows), "{cols}x{rows}");
                for (i, a) in tiles.iter().enumerate() {
                    assert!(inside(a.cells, buf.bounds()), "{cols}x{rows} {a:?}");
                    for b in &tiles[i + 1..] {
                        assert!(a.cells.intersect(&b.cells).is_none(), "{a:?} {b:?}");
                    }
                }
                assert!(inside(l.toasts.cells, l.page.cells), "{cols}x{rows}");
                assert!(inside(l.modal.cells, l.page.cells), "{cols}x{rows}");
            }
        }
    }

    #[test]
    fn splits_give_fixed_parts_first_and_share_the_rest() {
        let r = Region::new(Rect::new(2, 1, 10, 20), (6, 12));
        let parts = r.split_rows(&[Size::Cells(3), Size::Fill, Size::Fill, Size::Cells(2)]);
        let rows: Vec<(i32, i32)> = parts.iter().map(|p| (p.cells.y, p.cells.h)).collect();
        assert_eq!(rows, [(1, 3), (4, 8), (12, 7), (19, 2)]);
        assert!(parts.iter().all(|p| p.cells.x == 2 && p.cells.w == 10));
        let cols = r.split_cols(&[Size::Cells(4), Size::Cells(9)]);
        assert_eq!(cols[0].cells, Rect::new(2, 1, 4, 20));
        assert_eq!(
            cols[1].cells,
            Rect::new(6, 1, 6, 20),
            "clipped to what is left"
        );
        let none = r.split_cols(&[Size::Cells(-3), Size::Fill]);
        assert_eq!(none[0].cells.w, 0);
        assert_eq!(none[1].cells, r.cells);
    }

    #[test]
    fn inset_and_centered_stay_inside() {
        let r = Region::new(Rect::new(10, 5, 20, 7), (8, 16));
        assert_eq!(r.inset(1).cells, Rect::new(11, 6, 18, 5));
        assert_eq!(r.inset(3).cells, Rect::new(13, 8, 14, 1));
        assert!(r.inset(4).is_empty());
        assert!(r.inset(9).is_empty());
        assert!(inside(r.inset(9).cells, r.cells));
        assert_eq!(r.centered(10, 3).cells, Rect::new(15, 7, 10, 3));
        assert_eq!(r.centered(99, 99).cells, r.cells);
        assert_eq!(r.framed().cells, Rect::new(12, 6, 16, 5));
        let thin = Region::new(Rect::new(3, 3, 3, 1), (8, 16));
        assert!(thin.framed().is_empty());
        assert_eq!(r.right(), 30);
        assert_eq!(r.bottom(), 12);
    }
}
