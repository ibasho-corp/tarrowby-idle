//! Scrolling by the pointer (architecture §13.6): the wheel over a list,
//! and its scroll bar, whose arrows step a row, whose thumb drags and
//! whose track takes the thumb to the pointer. A drag goes on while the
//! button is held, wherever the pointer goes.

use shuyi::ui::frame::PxRect;
use shuyi::ui::input::PointerInput;

use crate::skin::widget;
use crate::view::ShellView;
use crate::view::scroll::ScrollView;

use super::layout::ShellLayout;
use super::state::UiState;

/// The rows a notch of the wheel scrolls a list of one-cell rows.
const NOTCH: i32 = 3;

/// The lists that scroll, one bar each at most in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// The sidebar's rows.
    Sidebar,
    /// The page's list or grid.
    Page,
    /// The modal's lists.
    Modal,
    /// The list of the sheet beside a page's own.
    Side,
}

/// A part of a scroll bar the pointer lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The arrow to earlier rows.
    Up,
    /// The arrow to later rows.
    Down,
    /// The track, its thumb included.
    Track,
}

/// The `SCROLL` item of `part` of `bar`.
pub fn item(bar: Bar, part: Part) -> u32 {
    let bar = match bar {
        Bar::Sidebar => 0,
        Bar::Page => 1,
        Bar::Modal => 2,
        Bar::Side => 3,
    };
    let part = match part {
        Part::Up => 0,
        Part::Down => 1,
        Part::Track => 2,
    };
    bar * 3 + part
}

/// The bar and the part of a `SCROLL` item.
fn unitem(item: u32) -> Option<(Bar, Part)> {
    let bar = match item / 3 {
        0 => Bar::Sidebar,
        1 => Bar::Page,
        2 => Bar::Modal,
        3 => Bar::Side,
        _ => return None,
    };
    let part = match item % 3 {
        0 => Part::Up,
        1 => Part::Down,
        _ => Part::Track,
    };
    Some((bar, part))
}

/// A thumb held by the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grab {
    /// Its bar.
    pub bar: Bar,
    /// The track's pixels.
    track: PxRect,
    /// How far under the thumb's top the pointer holds it.
    hold: i32,
}

/// The window of `bar` in `view`.
pub fn window(view: &ShellView, bar: Bar) -> ScrollView {
    match bar {
        Bar::Sidebar => view.sidebar.scroll,
        Bar::Page => view.scroll,
        Bar::Modal => view.modal.as_ref().map_or_default(|m| m.scroll),
        Bar::Side => view.side.0,
    }
}

/// Scrolls `bar` so `first` is its first row.
fn set(ui: &mut UiState, bar: Bar, first: u16) {
    match bar {
        Bar::Sidebar => ui.sidebar_scroll = first,
        Bar::Page => {
            ui.scrolls.insert(ui.page.clone(), first);
        }
        Bar::Modal => ui.modal_scroll = first,
        Bar::Side => ui.side_scroll = first,
    }
}

/// The list the wheel turns with the pointer where `p` has it: the
/// modal's over the modal, the sidebar's over the sidebar, else the
/// page's, or that of its sheet (none under a modal).
fn wheeled(view: &ShellView, layout: &ShellLayout, p: &PointerInput) -> Option<Bar> {
    let (x, y) = p.at;
    if layout.sidebar.px().contains(x, y) {
        Some(Bar::Sidebar)
    } else if view.modal.is_some() {
        Some(Bar::Modal)
    } else if view.side.0.overflows() && view.side.1.is_some_and(|r| r.contains(x, y)) {
        Some(Bar::Side)
    } else if layout.page.px().contains(x, y) {
        Some(Bar::Page)
    } else {
        None
    }
}

/// Scrolls what the pointer asks for this frame. Says whether the pointer
/// is the bar's (on one, or holding a thumb): then nothing else takes its
/// click.
pub fn pointer(view: &ShellView, layout: &ShellLayout, ui: &mut UiState, p: &PointerInput) -> bool {
    if p.wheel != 0
        && let Some(bar) = wheeled(view, layout, p)
    {
        let step = if view.rows_are_tall() && bar == Bar::Page || bar == Bar::Side {
            1
        } else {
            NOTCH
        };
        let rows = p.wheel.saturating_neg().saturating_mul(step);
        set(ui, bar, window(view, bar).moved(rows));
    }
    let on = |hit: Option<shuyi::ui::frame::Hit>| {
        hit.filter(|h| h.widget == widget::SCROLL)
            .and_then(|h| unitem(h.item).map(|at| (at, h.rect)))
    };
    if let Some(((bar, part), _)) = on(p.clicked) {
        match part {
            Part::Up => set(ui, bar, window(view, bar).moved(-1)),
            Part::Down => set(ui, bar, window(view, bar).moved(1)),
            Part::Track => {}
        }
    }
    if p.pressed
        && let Some(((bar, Part::Track), track)) = on(p.over)
    {
        let (top, size) = window(view, bar).thumb(track.h);
        let at = p.at.1 - track.y;
        // On the thumb it is held where it was taken; on the track its
        // middle comes to the pointer.
        let hold = if (top..top + size).contains(&at) {
            at - top
        } else {
            size / 2
        };
        ui.grab = Some(Grab { bar, track, hold });
    }
    let held = ui.grab.filter(|_| p.down_at.is_some());
    if let Some(Grab { bar, track, hold }) = held {
        let top = p.at.1 - track.y - hold;
        set(ui, bar, window(view, bar).first_at(track.h, top));
    }
    if p.released || p.down_at.is_none() {
        ui.grab = None;
    }
    held.is_some() || on(p.over).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scroll_item_round_trips_its_bar_and_part() {
        for bar in [Bar::Sidebar, Bar::Page, Bar::Modal, Bar::Side] {
            for part in [Part::Up, Part::Down, Part::Track] {
                assert_eq!(unitem(item(bar, part)), Some((bar, part)));
            }
        }
        assert_eq!(unitem(12), None);
    }
}
