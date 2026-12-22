//! The look's distances, in console pixels (`docs/design/look.md`,
//! *Space*). An art pixel is two of them, so every place a frame or a
//! picture goes is even.

/// A hair: between a mark and its words.
pub const S1: i32 = 4;
/// Between things of one group.
pub const S2: i32 = 8;
/// Between groups.
pub const S3: i32 = 16;
/// Between parts of a page.
pub const S4: i32 = 24;

/// From a page's edge to what is on it.
pub const MARGIN: i32 = 16;
/// Between two cards.
pub const GAP: i32 = 12;
/// From a patch's edge to its words, past the stitches.
pub const PAD: i32 = 22;

/// A button's height: the least a click target is, but a sidebar row.
pub const BUTTON: i32 = 32;
/// A tab's height.
pub const TAB: i32 = 30;
/// A line of facts.
pub const LINE: i32 = 24;
/// The height of a bar of work.
pub const BAR: i32 = 18;
/// The height of a meter of what is kept.
pub const METER: i32 = 12;
