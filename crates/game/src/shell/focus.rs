//! Where the keys' focus is, and how the keys move it (architecture §13.7).
//!
//! The focus is in one region: the sidebar, the page's tabs, its body, its
//! detail pane, or a modal. `NextRegion` and `PrevRegion` step through the
//! regions the page has; with only the six required moves, `Right` leaves
//! the sidebar for the body and `Left` comes back (when the body has no
//! use for it). In the sidebar, Up and Down step its rows (round the ends)
//! and `Confirm` opens a row's page or folds its group. The pointer moves
//! the focus only on frames it moved (the engine's rule), so the mouse and
//! the keys never fight.

use crate::stages::Action;
use crate::view::sidebar::{RowKind, SidebarView};
use crate::view::{FocusRegion, FocusView};

use super::intent::{Intent, PageRef};
use super::state::UiState;

/// Where the keys' focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The sidebar's rows (the row is the sidebar's cursor's).
    Sidebar,
    /// The page's tabs.
    Tabs,
    /// A row or item of the page's body.
    Body(u16),
    /// A row of the page's detail pane.
    Detail(u16),
    /// A modal's row.
    Modal(u8),
}

impl Default for Focus {
    fn default() -> Self {
        Focus::Body(0)
    }
}

impl Focus {
    /// Its region.
    pub fn region(self) -> FocusRegion {
        match self {
            Focus::Sidebar => FocusRegion::Sidebar,
            Focus::Tabs => FocusRegion::Tabs,
            Focus::Body(_) => FocusRegion::Body,
            Focus::Detail(_) => FocusRegion::Detail,
            Focus::Modal(_) => FocusRegion::Modal,
        }
    }

    /// The focus at the start of `region`.
    pub fn enter(region: FocusRegion) -> Focus {
        match region {
            FocusRegion::Sidebar => Focus::Sidebar,
            FocusRegion::Tabs => Focus::Tabs,
            FocusRegion::Body => Focus::Body(0),
            FocusRegion::Detail => Focus::Detail(0),
            FocusRegion::Modal => Focus::Modal(0),
        }
    }

    /// As a view, the sidebar's row from `sidebar_row`.
    pub fn view(self, sidebar_row: usize) -> FocusView {
        let index = match self {
            Focus::Sidebar => u16::try_from(sidebar_row).unwrap_or(u16::MAX),
            Focus::Tabs => 0,
            Focus::Body(i) | Focus::Detail(i) => i,
            Focus::Modal(i) => u16::from(i),
        };
        FocusView {
            region: self.region(),
            index,
        }
    }
}

/// The regions the keys step through: the sidebar, then `page`'s.
pub fn regions(page: &[FocusRegion]) -> Vec<FocusRegion> {
    std::iter::once(FocusRegion::Sidebar)
        .chain(page.iter().copied())
        .collect()
}

/// The focus one region on from `focus` (back, unless `forward`), round
/// the ends of `regions`. A focus in no region of them starts at the first.
pub fn step_region(focus: Focus, regions: &[FocusRegion], forward: bool) -> Focus {
    let Some(first) = regions.first() else {
        return focus;
    };
    let Some(at) = regions.iter().position(|&r| r == focus.region()) else {
        return Focus::enter(*first);
    };
    let n = regions.len();
    let next = if forward {
        (at + 1) % n
    } else {
        (at + n - 1) % n
    };
    Focus::enter(regions[next])
}

/// What `action` does with the keys' focus in the sidebar: Up and Down
/// step its rows, `Confirm` acts on the focused row, `Right` goes to the
/// page. `None` for an action it has no use for.
pub fn sidebar_action(
    view: &SidebarView,
    ui: &mut UiState,
    action: Action,
    page: &[FocusRegion],
) -> Option<Vec<Intent>> {
    match action {
        Action::UP | Action::DOWN => {
            ui.sidebar.set_len(view.rows.len());
            ui.sidebar.step(action == Action::DOWN, true, |_| true);
            Some(Vec::new())
        }
        Action::CONFIRM => Some(row_intent(view, ui.sidebar.focus()).into_iter().collect()),
        Action::RIGHT => {
            if let Some(&region) = page.first() {
                ui.focus = Focus::enter(region);
            }
            Some(Vec::new())
        }
        _ => None,
    }
}

/// What choosing row `row` of the sidebar asks for: a page row opens its
/// page, a group row folds or opens its group.
pub fn row_intent(view: &SidebarView, row: usize) -> Option<Intent> {
    let row = view.rows.get(row)?;
    Some(match row.kind {
        RowKind::Group => Intent::Fold(row.id.clone()),
        RowKind::Page | RowKind::Fixed => Intent::Open(PageRef::from_id(&row.id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: [FocusRegion; 2] = [FocusRegion::Tabs, FocusRegion::Body];

    #[test]
    fn regions_step_round_the_ends() {
        let all = regions(&PAGE);
        assert_eq!(
            all,
            [FocusRegion::Sidebar, FocusRegion::Tabs, FocusRegion::Body]
        );
        assert_eq!(step_region(Focus::Sidebar, &all, true), Focus::Tabs);
        assert_eq!(step_region(Focus::Tabs, &all, true), Focus::Body(0));
        assert_eq!(step_region(Focus::Body(4), &all, true), Focus::Sidebar);
        assert_eq!(step_region(Focus::Sidebar, &all, false), Focus::Body(0));
        assert_eq!(step_region(Focus::Detail(2), &all, true), Focus::Sidebar);
    }

    #[test]
    fn the_view_names_the_region_and_row() {
        assert_eq!(
            Focus::Sidebar.view(7),
            FocusView {
                region: FocusRegion::Sidebar,
                index: 7
            }
        );
        assert_eq!(Focus::Body(3).view(7).index, 3);
        assert_eq!(Focus::default().region(), FocusRegion::Body);
    }
}
