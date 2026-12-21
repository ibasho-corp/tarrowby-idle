//! The shell's own state (architecture §13.6): what the player is looking
//! at, never what the world holds. It is not saved: a load opens on the
//! first page.

use std::collections::{BTreeMap, BTreeSet};

use shuyi::ui::widgets::list::ListCursor;

use crate::pages::bank::BankUi;
use crate::pages::combat::LootLine;
use crate::pages::settings::Notice;
use crate::pages::shop::ShopUi;

use super::focus::Focus;
use super::intent::{ModalOpen, PageRef};
use super::toasts::Toasts;

/// What the shell shows and where the keys are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiState {
    /// The page shown.
    pub page: PageRef,
    /// The tab shown on each page that has been visited.
    pub tabs: BTreeMap<PageRef, u8>,
    /// Where the keys' focus is.
    pub focus: Focus,
    /// The sidebar's focused row and its window of rows.
    pub sidebar: ListCursor,
    /// The sidebar groups folded shut, by id.
    pub folded: BTreeSet<String>,
    /// Each page's list scrolled by rows.
    pub scrolls: BTreeMap<PageRef, u16>,
    /// The row or item picked on each page.
    pub selection: BTreeMap<PageRef, u16>,
    /// The modal open over the page.
    pub modal: Option<ModalOpen>,
    /// The rows the modal's lists are scrolled by.
    pub modal_scroll: u16,
    /// The toasts showing, the gains rising and the log.
    pub toasts: Toasts,
    /// The bank's search, picked slot, item menu and grid (ticket 0406).
    pub bank: BankUi,
    /// The shop's quantity picker (ticket 0406).
    pub shop: ShopUi,
    /// The last kill and its drops, for the combat page.
    pub loot: LootLine,
    /// What the settings page said last.
    pub notice: Option<Notice>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState::on(PageRef::Bank)
    }
}

impl UiState {
    /// The state of a shell showing `page`, the keys on its body.
    pub fn on(page: PageRef) -> Self {
        UiState {
            page,
            tabs: BTreeMap::new(),
            focus: Focus::default(),
            sidebar: ListCursor::default(),
            folded: BTreeSet::new(),
            scrolls: BTreeMap::new(),
            selection: BTreeMap::new(),
            modal: None,
            modal_scroll: 0,
            toasts: Toasts::default(),
            bank: BankUi::default(),
            shop: ShopUi::default(),
            loot: LootLine::default(),
            notice: None,
        }
    }

    /// The tab shown on the page shown.
    pub fn tab(&self) -> u8 {
        self.tabs.get(&self.page).copied().unwrap_or(0)
    }

    /// Folds group `id` shut, or opens it if it is folded.
    pub fn fold(&mut self, id: &str) {
        if !self.folded.remove(id) {
            self.folded.insert(id.to_owned());
        }
    }

    /// Opens `modal` over the page, its lists at their top.
    pub fn open(&mut self, modal: ModalOpen) {
        self.modal = Some(modal);
        self.modal_scroll = 0;
    }

    /// Scrolls the page shown by `rows` (positive: later rows), never
    /// above its top.
    pub fn scroll(&mut self, rows: i16) {
        let at = self.scrolls.entry(self.page.clone()).or_insert(0);
        *at = at.saturating_add_signed(rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_twice_opens_again() {
        let mut ui = UiState::default();
        ui.fold("gathering");
        assert!(ui.folded.contains("gathering"));
        ui.fold("gathering");
        assert!(ui.folded.is_empty());
    }

    #[test]
    fn tabs_and_scrolls_are_per_page() {
        let mut ui = UiState::on(PageRef::Page("mining".to_owned()));
        ui.tabs.insert(ui.page.clone(), 1);
        ui.scroll(3);
        ui.scroll(-5);
        assert_eq!(ui.tab(), 1);
        assert_eq!(ui.scrolls[&ui.page], 0);
        ui.page = PageRef::Shop;
        assert_eq!(ui.tab(), 0);
    }
}
