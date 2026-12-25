//! What a scroll bar shows (architecture §13.6): the window of a list or
//! grid ([`ScrollView`]) and the pixels of its thumb, in one place so the
//! painter draws the thumb where the pointer grabs it. The engine has no
//! scroll bar (`docs/ROADMAP.md`), so this is the game's own.

use serde::Serialize;

/// The shortest a thumb is, in pixels: tall enough to grab.
const LEAST_THUMB: i32 = 16;

/// A window on a list: its first row shown, how many it shows and how many
/// there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ScrollView {
    /// The first row shown.
    pub first: u16,
    /// Rows shown at once.
    pub shown: u16,
    /// Rows there are.
    pub of: u16,
}

impl ScrollView {
    /// The window of `shown` of `of` rows from row `at`, moved up so the
    /// last row is never above its foot.
    pub fn new(at: u16, shown: usize, of: usize) -> ScrollView {
        let small = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let mut view = ScrollView {
            first: 0,
            shown: small(shown),
            of: small(of),
        };
        view.first = at.min(view.last_first());
        view
    }

    /// The first row shown when it is scrolled to its end.
    pub fn last_first(self) -> u16 {
        self.of.saturating_sub(self.shown)
    }

    /// The first row shown once row `row` is in sight: moved no more than that
    /// takes.
    pub fn to_show(self, row: usize) -> u16 {
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        let last = row.saturating_add(1).saturating_sub(self.shown);
        self.first.min(row).max(last).min(self.last_first())
    }

    /// Whether some rows aren't shown: only then is there a bar.
    pub fn overflows(self) -> bool {
        self.of > self.shown
    }

    /// The first row shown after scrolling `rows` on (back, below 0).
    pub fn moved(self, rows: i32) -> u16 {
        let to = i32::from(self.first).saturating_add(rows);
        u16::try_from(to.clamp(0, i32::from(self.last_first()))).unwrap_or(0)
    }

    /// The thumb on a track `len` pixels long: where it starts, and its
    /// length.
    pub fn thumb(self, len: i32) -> (i32, i32) {
        if !self.overflows() || len <= 0 {
            return (0, len.max(0));
        }
        let share = i64::from(len) * i64::from(self.shown) / i64::from(self.of);
        let size = i32::try_from(share)
            .unwrap_or(len)
            .max(LEAST_THUMB)
            .min(len);
        let room = i64::from(len - size);
        let at = room * i64::from(self.first) / i64::from(self.last_first().max(1));
        (i32::try_from(at).unwrap_or(0), size)
    }

    /// The first row shown with the thumb's top dragged to `top` on a
    /// track `len` pixels long: the nearest row.
    pub fn first_at(self, len: i32, top: i32) -> u16 {
        let room = i64::from(len - self.thumb(len).1);
        if room <= 0 {
            return 0;
        }
        let last = i64::from(self.last_first());
        let at = (i64::from(top).clamp(0, room) * last + room / 2) / room;
        u16::try_from(at).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_never_goes_past_its_last_row() {
        assert_eq!(ScrollView::new(0, 5, 9).first, 0);
        assert_eq!(ScrollView::new(3, 5, 9).first, 3);
        assert_eq!(ScrollView::new(9, 5, 9).first, 4);
        assert_eq!(ScrollView::new(2, 5, 3).first, 0);
        assert!(!ScrollView::new(0, 5, 5).overflows());
        let view = ScrollView::new(3, 5, 9);
        assert_eq!(view.moved(-9), 0);
        assert_eq!(view.moved(9), 4);
        assert_eq!(view.moved(1), 4);
    }

    #[test]
    fn dragging_the_thumb_to_where_it_is_drawn_keeps_the_row() {
        for (shown, of) in [(5, 9), (37, 41), (3, 400), (1, 2)] {
            for len in [40, 97, 480] {
                let last = ScrollView::new(u16::MAX, shown, of).first;
                // A track shorter than its rows can't tell each apart.
                for first in (0..=last).filter(|_| len > 2 * i32::from(last) + 16) {
                    let view = ScrollView::new(first, shown, of);
                    let (top, size) = view.thumb(len);
                    assert!(top >= 0 && top + size <= len, "{view:?} {len}");
                    assert_eq!(view.first_at(len, top), first, "{view:?} {len}");
                }
                let view = ScrollView::new(0, shown, of);
                assert_eq!(view.first_at(len, -50), 0);
                assert_eq!(view.first_at(len, len + 50), last);
            }
        }
    }
}
