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

use crate::view::PageView;

/// The sidebar's width in cells, on a console wide enough (a quarter of
/// the width on a narrower one).
pub const SIDEBAR_COLS: i32 = 28;
/// The header's rows: the strap with what is running, the meters and the
/// Menu button, and the copper rail under it.
pub const HEADER_ROWS: i32 = 4;
/// The hint row's height.
pub const HINT_ROWS: i32 = 1;
/// The toasts' column, at the right of the page's head: where a page has
/// a picture and nothing to read or press.
pub const TOAST_COLS: i32 = 56;
/// The largest modal, in cells; a smaller page gets a smaller one.
pub const MODAL_COLS: i32 = 84;
/// The largest modal's height.
pub const MODAL_ROWS: i32 = 36;

/// What stands over a page: its name, and the lamp that is lit while
/// something runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Head {
    /// The page's painted place behind its name, a rail under it: a page
    /// where something is done.
    #[default]
    Scene,
    /// The same, half as tall: a page of tables or slots, which needs the
    /// room.
    Plain,
    /// The homestead's yard, which is much of the page: everything built stands
    /// in it.
    Yard,
}

impl Head {
    /// The head of `page`.
    pub fn of(page: &PageView) -> Head {
        match page {
            PageView::Cards(_)
            | PageView::Workbench(_)
            | PageView::Upgrade(_)
            | PageView::Loads(_)
            | PageView::Bag(_)
            | PageView::Shop(_)
            | PageView::Combat(_)
            | PageView::Beasts(_)
            | PageView::Camps(_)
            | PageView::Plots(_)
            | PageView::Pens(_)
            | PageView::Shrine(_)
            | PageView::Meditation(_)
            | PageView::Treasure(_)
            | PageView::Grove(_)
            | PageView::Kitchen(_)
            | PageView::Roads(_) => Head::Scene,
            PageView::Homestead(_) => Head::Yard,
            PageView::Closed(view) if !view.plain => Head::Scene,
            PageView::Closed(_)
            | PageView::Sheet(_)
            | PageView::Kit(_)
            | PageView::Bank(_)
            | PageView::Character(_)
            | PageView::Gear(_)
            | PageView::Log(_)
            | PageView::Settings(_)
            | PageView::Almanac(_)
            | PageView::Collection(_) => Head::Plain,
        }
    }

    /// Its rows: a scene's are 128 pixels of picture and its rail, the yard's
    /// 224.
    pub const fn rows(self) -> i32 {
        match self {
            Head::Scene => 9,
            Head::Plain => 5,
            Head::Yard => 15,
        }
    }
}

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
/// down the left, the header across the top of the rest, the page's head
/// and the page under it, the hint row at the bottom; the toasts at
/// the right of the page's head and a modal in the middle of the page and
/// its head, over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellLayout {
    /// What is running, the meters, the coins, the Menu button and a rail.
    pub header: Region,
    /// The page's name, over its scene or on the bench.
    pub head: Region,
    /// Down the left, the whole height: the pages by group, and the
    /// characteristics at its foot.
    pub sidebar: Region,
    /// The page being shown, under its head.
    pub page: Region,
    /// What a click does on what the pointer is over.
    pub hint: Region,
    /// The toasts, over the right of the page's head.
    pub toasts: Region,
    /// A modal, over the middle of what is under the header.
    pub modal: Region,
    /// What a modal darkens and a click outside it lands on: the page and
    /// its head.
    pub under: Region,
}

impl ShellLayout {
    /// The regions of a frame the size of `buf`, the page under `head`.
    pub fn of(buf: &GlyphBuffer, head: Head) -> ShellLayout {
        Self::in_region(Region::whole(buf), head)
    }

    /// The regions of `whole`, the page under `head`.
    pub fn in_region(whole: Region, head: Head) -> ShellLayout {
        let sidebar_cols = SIDEBAR_COLS.min(whole.cells.w.max(0) / 4);
        let [sidebar, rest] = two(whole.split_cols(&[Size::Cells(sidebar_cols), Size::Fill]));
        let rows = rest.split_rows(&[Size::Cells(HEADER_ROWS), Size::Fill, Size::Cells(HINT_ROWS)]);
        let [header, under, hint] = three(rows);
        let [head, page] = two(under.split_rows(&[Size::Cells(head.rows()), Size::Fill]));
        let w = TOAST_COLS.min(head.cells.w.saturating_sub(1).max(0));
        let left = head.right() - w - 1;
        let toasts = head.at(Rect::new(left, head.cells.y, w, head.cells.h));
        let modal = under.inset(2).centered(MODAL_COLS, MODAL_ROWS);
        ShellLayout {
            header,
            head,
            sidebar,
            page,
            hint,
            toasts,
            modal,
            under,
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
            let l = ShellLayout::of(&buffer(spec), Head::Scene);
            assert_eq!(l.sidebar.cells, Rect::new(0, 0, 28, 45));
            assert_eq!(l.header.cells, Rect::new(28, 0, 132, 4));
            assert_eq!(l.head.cells, Rect::new(28, 4, 132, 9));
            assert_eq!(l.page.cells, Rect::new(28, 13, 132, 31));
            assert_eq!(l.hint.cells, Rect::new(28, 44, 132, 1));
            assert_eq!(l.toasts.cells, Rect::new(103, 4, 56, 9));
            assert_eq!(l.modal.cells, Rect::new(52, 6, 84, 36));
            let l = ShellLayout::of(&buffer(spec), Head::Plain);
            assert_eq!(l.head.cells, Rect::new(28, 4, 132, 5));
            assert_eq!(l.page.cells, Rect::new(28, 9, 132, 35));
        }
    }

    #[test]
    fn pixels_follow_the_cell_size() {
        let small = ShellLayout::of(&buffer(SMALL_CELLS), Head::Scene);
        assert_eq!(small.sidebar.px(), Rect::new(0, 0, 168, 540));
        assert_eq!(small.page.px(), Rect::new(168, 156, 792, 372));
        let large = ShellLayout::of(&buffer(ConsoleSpec::text(160, 45)), Head::Scene);
        assert_eq!(large.sidebar.px(), Rect::new(0, 0, 224, 720));
        assert_eq!(large.page.px(), Rect::new(224, 208, 1056, 496));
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
                let head = if rows % 2 == 0 {
                    Head::Scene
                } else {
                    Head::Plain
                };
                let l = ShellLayout::of(&buf, head);
                let tiles = [l.sidebar, l.header, l.head, l.page, l.hint];
                let area: i32 = tiles.iter().map(|r| r.cells.w * r.cells.h).sum();
                assert_eq!(area, i32::from(cols) * i32::from(rows), "{cols}x{rows}");
                for (i, a) in tiles.iter().enumerate() {
                    assert!(inside(a.cells, buf.bounds()), "{cols}x{rows} {a:?}");
                    for b in &tiles[i + 1..] {
                        assert!(a.cells.intersect(&b.cells).is_none(), "{a:?} {b:?}");
                    }
                }
                assert!(inside(l.toasts.cells, l.head.cells), "{cols}x{rows}");
                assert!(inside(l.modal.cells, l.under.cells), "{cols}x{rows}");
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
