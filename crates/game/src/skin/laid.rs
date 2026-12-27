//! What a frame's painters laid where: every line of letters, button, panel
//! and price the [`Kit`](super::Kit) drew, in the order it drew them. The test
//! that nothing leaves its box or covers its neighbor reads it
//! (`tests/it/fits.rs`), on every page and window of the game.
//!
//! The game itself never keeps it: [`watch`] turns it on for the thread that
//! draws, and until then [`note`] does nothing.

use std::cell::RefCell;

use shuyi::ui::frame::PxRect;

/// What was laid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// Letters: the pixels they cover.
    Words(String),
    /// Coins, or another mark that belongs to the words beside it.
    Mark,
    /// Something pressed: what is on it stays on it.
    Button,
    /// Something words are written on: a patch, a sheet, a strap.
    Panel,
    /// The seam at the page's sides and foot: nothing lies across it.
    Seam,
    /// Words that had no room at all, not even for a letter: nothing of them is
    /// drawn, so they have no place.
    Gone(String),
    /// A picture or a bar: words lie on it whole, or beside it.
    Picture,
    /// All under it is gone: a window, or a part of the screen drawn anew.
    Cleared,
    /// A list ended with this many of its rows not shown and nothing that says
    /// so.
    LeftOut(usize),
}

/// One thing laid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    /// What it is.
    pub what: What,
    /// Where.
    pub rect: PxRect,
    /// Whether it lies over the whole page, as a notice does.
    pub over: bool,
}

thread_local! {
    static KEPT: RefCell<Option<Vec<Laid>>> = const { RefCell::new(None) };
}

/// Keeps what is laid from now on, on this thread; what was kept before is
/// dropped.
pub fn watch() {
    KEPT.with(|kept| *kept.borrow_mut() = Some(Vec::new()));
}

/// A screen that fills the console begins to draw: what the frame before laid
/// is gone.
pub fn begin() {
    KEPT.with(|kept| {
        if let Some(all) = kept.borrow_mut().as_mut() {
            all.clear();
        }
    });
}

/// Ends [`watch`]; gives what the last frame laid.
pub fn taken() -> Vec<Laid> {
    KEPT.with(|kept| kept.borrow_mut().take().unwrap_or_default())
}

/// Whether what is laid is kept.
pub(super) fn is_watched() -> bool {
    KEPT.with(|kept| kept.borrow().is_some())
}

/// Keeps that `what` was laid at `rect`, if someone watches.
pub(super) fn note(what: impl FnOnce() -> What, rect: PxRect, over: bool) {
    KEPT.with(|kept| {
        if let Some(all) = kept.borrow_mut().as_mut() {
            let what = what();
            all.push(Laid { what, rect, over });
        }
    });
}
