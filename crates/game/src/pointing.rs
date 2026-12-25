//! What the pointer may do right after something else came on screen: one
//! rule for every change of screen, window, page and tab (ticket 0641).
//!
//! The engine looks a press up in the frame last shown, so a click never lands
//! on a thing before it is drawn. Two things still went through a change: the
//! still pointer was taken to point at what came up under it, and the second
//! press of a hasty double click landed there. So each screen keeps a [`Gate`],
//! reads the pointer through [`Gate::pass`] alone, and tells it of each change
//! ([`Gate::change`]). A screen opened over another begins with the gate of the
//! one before ([`Gate::next`]).
//!
//! After a change:
//! - nothing is pointed at until the pointer moves or its wheel turns;
//! - a press begun before it is no click after it;
//! - a press on the same spot counts only [`WAIT`] ticks later, or on the same
//!   thing as before (a sidebar row, a tab);
//! - a press that counts points at what it is on, though the pointer rests.
//!
//! What a click changes within a page needs no telling: a sheet that shows
//! another recipe, a button that goes and lets the next one up. While the
//! pointer stays where it pressed, what lies there now and is not what it
//! pressed came up under it, and the same holds for it.

use shuyi::prelude::Ctx;
use shuyi::ui::frame::Hit;
use shuyi::ui::input::{CursorShape, PointerInput};

use crate::Data;
use crate::view::HoverRef;

/// How long a press on the same spot is taken for the second of a double
/// click, in ticks: half a second.
pub const WAIT: u32 = 30;
/// How far from the spot a press is a new one, in console pixels each way.
const NEAR: u32 = 4;
/// A first frame that brings this many ticks took long to make: what was
/// pressed meanwhile was pressed on the picture before.
const SLOW: u32 = 4;

/// Whose press is held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Press {
    /// Nobody's: no button is down.
    #[default]
    None,
    /// One that counts.
    Ours,
    /// One that was begun before the change, or came too soon after it.
    Stale,
}

/// The last press that counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Last {
    /// Where it was.
    at: (i32, i32),
    /// What it was on.
    on: Option<HoverRef>,
    /// Ticks since it was let go.
    since: u32,
    /// Whether the pointer moved since it was let go.
    moved: bool,
}

/// Whether `a` and `b` are the same spot to a hand that shakes.
fn near(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0.abs_diff(b.0) <= NEAR && a.1.abs_diff(b.1) <= NEAR
}

/// What the pointer may do since the last change of what is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    /// Where the pointer was seen last.
    at: Option<(i32, i32)>,
    /// Where it was at the change.
    from: Option<(i32, i32)>,
    /// What it was over then, if that is still shown.
    kept: Option<HoverRef>,
    /// Ticks since the first frame after the change; none before it.
    age: Option<u32>,
    /// Whether it moved since.
    moved: bool,
    /// Whether it left the spot since.
    away: bool,
    press: Press,
    /// The last press since, until the pointer leaves its spot or its wheel
    /// turns.
    last: Option<Last>,
}

impl Gate {
    /// The gate of the game's first screen.
    pub const NEW: Gate = Gate {
        at: None,
        from: None,
        kept: None,
        age: None,
        moved: false,
        away: false,
        press: Press::None,
        last: None,
    };

    /// The gate of a screen that opens over this one's, or that this one's
    /// uncovers.
    #[must_use]
    pub fn next(mut self) -> Gate {
        self.change(None);
        self
    }

    /// Something else is shown from the next frame on, `kept` being what the
    /// pointer is over if that stays as it is.
    pub fn change(&mut self, kept: Option<HoverRef>) {
        let press = match self.press {
            Press::None => Press::None,
            _ => Press::Stale,
        };
        *self = Gate {
            at: self.at,
            from: self.at,
            kept,
            press,
            ..Gate::default()
        };
    }

    /// This frame's `pointer` as the screen may read it, `ticks` after the
    /// frame before.
    pub fn pass(&mut self, pointer: Option<&PointerInput>, ticks: u32) -> Option<PointerInput> {
        let slow = self.age.is_none() && ticks >= SLOW;
        let age = self.age.map_or(0, |age| age.saturating_add(ticks));
        self.age = Some(age);
        let mut p = *pointer?;
        self.at = Some(p.at);
        self.moved |= p.moved || p.wheel != 0;
        self.away |= self.from.is_none_or(|from| !near(from, p.at));
        let same = p
            .over
            .is_some_and(|on| self.kept.is_some_and(|k| k.is(&on)));
        let on = p.over.map(HoverRef::of);
        let (mut still, hasty) = self.under(&p, on, ticks);
        let verdict = if !slow && !hasty && (self.away || same || age >= WAIT) {
            Press::Ours
        } else {
            Press::Stale
        };
        if p.pressed && verdict == Press::Ours {
            (self.moved, still) = (true, false);
        }
        if (!self.moved && !same) || still {
            p.over = None;
        }
        // Both in one frame are the end of the press before and a new one, or
        // one whole click.
        let whole = p.pressed && p.released && self.press == Press::None;
        let ended = if whole { verdict } else { self.press };
        // Read before what doesn't count is taken out.
        if p.pressed && !whole {
            self.press = verdict;
        } else if p.released {
            self.press = Press::None;
        }
        if p.pressed && verdict == Press::Ours {
            self.last = Some(Last {
                at: p.at,
                on,
                since: 0,
                moved: false,
            });
        }
        if p.pressed && verdict == Press::Stale {
            p.pressed = false;
            p.double_clicked = None;
        }
        if self.press == Press::Stale {
            p.down_at = None;
            p.repeats = 0;
        }
        if p.released && ended == Press::Stale {
            // An open menu closes when a press anywhere else is let go.
            p.released = false;
            p.clicked = None;
            p.down_at = None;
            p.repeats = 0;
        }
        Some(p)
    }

    /// Another of the mouse's buttons went down, which no press of the pointer
    /// tells of: it means what lies under it, unless that has only just come up.
    pub fn other(&mut self) {
        self.moved |= self.age.is_some_and(|age| age >= WAIT);
        if let Some(last) = &mut self.last {
            last.moved |= last.since >= WAIT;
        }
    }

    /// Whether what the pointer `p` is `on` came up under it since its last
    /// press: while it hasn't moved since, and while a press there is the second
    /// of a double click.
    fn under(&mut self, p: &PointerInput, on: Option<HoverRef>, ticks: u32) -> (bool, bool) {
        self.last = (self.last).filter(|last| near(last.at, p.at) && p.wheel == 0);
        let held = self.press != Press::None;
        let Some(last) = &mut self.last else {
            return (false, false);
        };
        if held {
            return (false, false);
        }
        last.since = last.since.saturating_add(ticks);
        last.moved |= p.moved;
        let other = last.on != on;
        (other && !last.moved, other && last.since < WAIT)
    }
}

/// Shows a hand over what a click does something on, and an arrow over all
/// else: the engine shows a hand over every hit, a window's own ground too.
pub fn cursor(ctx: &mut Ctx<Data>, over: Option<Hit>, does: impl FnOnce(Hit) -> bool) {
    ctx.set_cursor(match over {
        Some(on) if does(on) => CursorShape::Hand,
        _ => CursorShape::Arrow,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::prelude::Rect;
    use shuyi::ui::frame::WidgetKey;

    /// The thing `item` under the pointer.
    fn thing(item: u32) -> Hit {
        Hit::new(Rect::new(0, 0, 100, 100), WidgetKey(3), item)
    }

    /// A frame at `x` over the thing `item`, `change` made to it.
    fn frame(x: i32, item: u32, change: impl FnOnce(&mut PointerInput)) -> PointerInput {
        let mut p = PointerInput::at(x, 10);
        p.over = Some(thing(item));
        change(&mut p);
        p
    }

    /// Presses on `item` at `x`, then lets go: whether that is a click.
    fn click(gate: &mut Gate, x: i32, item: u32) -> bool {
        let moved = gate.at != Some((x, 10));
        let down = frame(x, item, |p| {
            (p.moved, p.pressed, p.down_at) = (moved, true, Some((x, 10)));
        });
        gate.pass(Some(&down), 1);
        let up = frame(x, item, |p| {
            (p.released, p.clicked, p.down_at) = (true, Some(thing(item)), Some((x, 10)));
        });
        let up = gate.pass(Some(&up), 1);
        up.is_some_and(|p| p.clicked.is_some())
    }

    /// Lets `ticks` pass, the pointer still over `item` at `x`.
    fn rest(gate: &mut Gate, x: i32, item: u32, ticks: u32) -> Option<Hit> {
        let mut over = None;
        for _ in 0..ticks {
            over = gate.pass(Some(&frame(x, item, |_| {})), 1)?.over;
        }
        over
    }

    #[test]
    fn a_still_pointer_points_at_nothing_that_came_up_under_it() {
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        gate.change(None);
        assert_eq!(rest(&mut gate, 50, 2, 200), None);
        let moved = gate.pass(Some(&frame(51, 2, |p| p.moved = true)), 1);
        assert_eq!(moved.and_then(|p| p.over), Some(thing(2)));
        assert_eq!(rest(&mut gate, 51, 2, 1), Some(thing(2)));
    }

    #[test]
    fn the_second_press_of_a_double_click_stays_with_the_first() {
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        gate.change(None);
        rest(&mut gate, 50, 2, 8);
        assert!(!click(&mut gate, 50, 2));
        assert!(!click(&mut gate, 52, 2), "a hand that shakes");
        rest(&mut gate, 52, 2, WAIT);
        assert!(click(&mut gate, 52, 2), "a click of its own, later");
        gate.change(None);
        assert!(click(&mut gate, 80, 3), "a click elsewhere, at once");
    }

    #[test]
    fn a_press_that_counts_points_at_what_it_is_on() {
        let press = |p: &mut PointerInput| (p.pressed, p.down_at) = (true, Some((50, 10)));
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        gate.change(None);
        rest(&mut gate, 50, 2, 8);
        let hasty = gate.pass(Some(&frame(50, 2, press)), 1);
        assert_eq!(hasty.and_then(|p| p.over), None);
        gate.other();
        assert_eq!(rest(&mut gate, 50, 2, 1), None, "too soon for any button");
        gate.pass(Some(&frame(50, 2, |p| p.released = true)), 1);
        assert_eq!(rest(&mut gate, 50, 2, WAIT), None);
        let meant = gate.pass(Some(&frame(50, 2, press)), 1);
        assert_eq!(meant.and_then(|p| p.over), Some(thing(2)));
        assert_eq!(rest(&mut gate, 50, 2, 1), Some(thing(2)), "held");
        // Another button, after a change, and within the page.
        gate.change(None);
        assert_eq!(rest(&mut gate, 50, 3, WAIT + 1), None);
        gate.other();
        assert_eq!(rest(&mut gate, 50, 3, 1), Some(thing(3)));
    }

    #[test]
    fn what_stays_as_it_is_takes_every_click() {
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        gate.change(Some(HoverRef::of(thing(1))));
        assert_eq!(rest(&mut gate, 50, 1, 1), Some(thing(1)));
        assert!(click(&mut gate, 50, 1));
    }

    #[test]
    fn a_press_begun_before_the_change_is_no_click_after_it() {
        let mut gate = Gate::default();
        let down = frame(50, 1, |p| (p.pressed, p.down_at) = (true, Some((50, 10))));
        gate.pass(Some(&down), 1);
        gate.change(None);
        rest(&mut gate, 50, 1, WAIT * 2);
        let up = frame(90, 1, |p| {
            (p.moved, p.released, p.clicked) = (true, true, Some(thing(1)));
        });
        let up = gate.pass(Some(&up), 1);
        assert_eq!(up.and_then(|p| p.clicked), None);
        assert!(click(&mut gate, 90, 1));
    }

    #[test]
    fn what_a_click_brings_up_within_the_page_takes_no_second_one() {
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        // Nobody told of it: another thing lies there now.
        assert_eq!(rest(&mut gate, 50, 2, 8), None);
        assert!(!click(&mut gate, 50, 2));
        assert!(!click(&mut gate, 52, 2), "a hand that shakes");
        assert_eq!(rest(&mut gate, 52, 2, WAIT), Some(thing(2)));
        assert!(click(&mut gate, 52, 2), "a click of its own, later");
        assert!(
            click(&mut gate, 52, 2),
            "the same thing, as often as one likes"
        );
        assert!(click(&mut gate, 80, 3), "a click elsewhere, at once");
        // Nor does a turn of the wheel ask for a wait.
        gate.pass(Some(&frame(80, 3, |p| p.wheel = -1)), 1);
        assert!(click(&mut gate, 80, 4));
    }

    #[test]
    fn what_was_pressed_while_the_next_picture_was_made_is_dropped() {
        let mut gate = Gate::default();
        assert!(click(&mut gate, 50, 1));
        gate.change(None);
        let whole = |p: &mut PointerInput| {
            (p.moved, p.pressed, p.released) = (true, true, true);
            p.clicked = Some(thing(2));
        };
        let p = gate.pass(Some(&frame(90, 2, whole)), SLOW);
        assert_eq!(p.and_then(|p| p.clicked), None);
        assert!(click(&mut gate, 90, 2));
    }
}
