//! What the player asked for, as data (architecture §13.6): input becomes
//! [`Intent`]s, and the shell turns each into a command for the world, a
//! page change, a modal, or the pause menu. Pages never touch the session.
//!
//! The page routing table lives here too: which body each page shows
//! ([`page_view`]) and which input reaches it ([`page_input`]). It is one
//! of the shared files (architecture §3): each page ticket changes its own
//! line, so the lines merge in ticket order.

use rules::Command;
use rules::content::kinds::page::PageLayout;
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

use crate::fmt::Fmt;
use crate::pages::{bank, cards, character, combat, settings, sheet, shop, workbench};
use crate::stages::Action;
use crate::text::Text;
use crate::view::overlay::ToastKind;
use crate::view::{
    AlmanacView, FocusRegion, HomesteadView, KitchenView, MeditationView, PageView, PensView,
    PlotsView, ShrineView,
};

use super::modal::{ConfirmOpen, QuantityOpen};
use super::state::UiState;

/// A page of the shell: one of the content's (by id), or a fixed one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageRef {
    /// A content page, by its id.
    Page(String),
    /// The bank.
    Bank,
    /// The shop.
    Shop,
    /// The log.
    Log,
    /// The settings.
    Settings,
}

impl PageRef {
    /// The fixed pages, in the sidebar's order.
    pub const FIXED: [PageRef; 4] = [
        PageRef::Bank,
        PageRef::Shop,
        PageRef::Log,
        PageRef::Settings,
    ];

    /// Its id: the content page's, or the fixed page's own.
    // check-text: not player text, the fixed pages' ids
    pub fn id(&self) -> &str {
        match self {
            PageRef::Page(id) => id,
            PageRef::Bank => "bank",
            PageRef::Shop => "shop",
            PageRef::Log => "log",
            PageRef::Settings => "settings",
        }
    }

    /// The page with id `id`: a fixed page's, else a content page's.
    pub fn from_id(id: &str) -> PageRef {
        PageRef::FIXED
            .iter()
            .find(|page| page.id() == id)
            .cloned()
            .unwrap_or_else(|| PageRef::Page(id.to_owned()))
    }
}

/// A row or item picked on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectRef {
    /// A row or item of the body.
    Body(u16),
    /// A row of the detail pane.
    Detail(u16),
}

/// A modal to open ([`super::modal`] builds its view and reads its
/// clicks). The catch-up bar is no modal to open: it shows while an away
/// run is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModalOpen {
    /// The bank is full.
    StorageFull,
    /// The report of an away run that closed.
    Away(Box<rules::away::AwayReport>),
    /// A yes or no question.
    Confirm(Box<ConfirmOpen>),
    /// How many.
    Quantity(QuantityOpen),
    /// What can be done with an item.
    ItemMenu(rules::command::Holding),
}

/// What the player asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// A command for the world.
    Run(Command),
    /// Show a page.
    Open(PageRef),
    /// Show a tab of the page.
    Tab(u8),
    /// Pick a row or item of the page.
    Select(SelectRef),
    /// Open a modal.
    Modal(ModalOpen),
    /// Close the modal.
    Close,
    /// Save, and open the engine's pause menu.
    Pause,
    /// Scroll the page's list by rows (positive: later ones).
    Scroll(i16),
    /// Fold or unfold a sidebar group, by its id.
    Fold(String),
    /// Hand the player the save as a file.
    Export,
    /// Ask the player for a save file to import.
    Import,
    /// Turn a toast kind off, or on again.
    ToggleToast(ToastKind),
}

/// The body page `page` shows, by its layout (a fixed page by its kind).
/// Each page ticket swaps its line's empty view for its `build`.
pub fn page_view(page: &PageRef, text: &Text<'_>, sim: &rules::Sim, ui: &UiState) -> PageView {
    let fmt = Fmt::of(text.ctx());
    match page {
        PageRef::Bank => {
            let layout = bank::BankLayout::of(&super::Shell::layout(text.ctx()).page);
            PageView::Bank(Box::new(bank::build(sim, ui, text, &fmt, &layout)))
        }
        PageRef::Shop => PageView::Shop(shop::build(sim, ui, text, &fmt)),
        PageRef::Log => PageView::Log(super::toasts::log_view(ui, text)),
        PageRef::Settings => PageView::Settings(settings::build(ui, text, &text.ctx().platform)),
        PageRef::Page(id) => {
            let Some((page, def)) = sim.content.pages.find(id) else {
                return PageView::Cards(cards::build(sim, ui, text));
            };
            match def.layout {
                PageLayout::Cards => PageView::Cards(cards::build(sim, ui, text)),
                PageLayout::Workbench => PageView::Workbench(workbench::build(sim, ui, text)),
                PageLayout::Sheet => PageView::Sheet(sheet::build(sim, page, text, &fmt)),
                PageLayout::Combat => {
                    PageView::Combat(Box::new(combat::build(sim, &ui.loot, text, &fmt)))
                }
                PageLayout::Plots => PageView::Plots(PlotsView::default()),
                PageLayout::Pens => PageView::Pens(PensView::default()),
                PageLayout::Shrine => PageView::Shrine(ShrineView::default()),
                PageLayout::Meditation => PageView::Meditation(MeditationView::default()),
                PageLayout::Kitchen => PageView::Kitchen(KitchenView::default()),
                PageLayout::Character => {
                    PageView::Character(character::build(sim, id, ui.tab(), text, &fmt))
                }
            }
        }
    }
}

/// Bodies no layout of content shows yet, named so the match above stays
/// complete when they arrive (Homestead, the Almanac).
pub fn later_views() -> [PageView; 2] {
    [
        PageView::Homestead(HomesteadView::default()),
        PageView::Almanac(AlmanacView::default()),
    ]
}

/// The regions of `page` the keys' focus visits, besides the sidebar, in
/// order. An empty body is still one region, so the keys can leave the
/// sidebar. Each page ticket adds a `match` arm for its own view.
pub fn page_regions(page: &PageView) -> &'static [FocusRegion] {
    match page {
        PageView::Bank(_) => &[FocusRegion::Body, FocusRegion::Detail],
        _ => &[FocusRegion::Body],
    }
}

/// What `action` asks of `page`'s body while the keys' focus is in it, or
/// `None` when the body has no use for it (the shell then uses it: Left
/// goes to the sidebar). Each page ticket routes its own line to its
/// `input`.
pub fn page_action(page: &PageView, ui: &mut UiState, action: Action) -> Option<Vec<Intent>> {
    match page {
        PageView::Bank(view) => bank::action(view, ui, action),
        PageView::Shop(view) => shop::action(view, ui, action),
        _ => None,
    }
}

/// Closes what `page`'s body has open over it (a menu, a picker, a search
/// box): what `Cancel` does before it pauses. Says whether it closed
/// anything. Each page ticket routes its own line.
pub fn page_close(page: &PageView, ui: &mut UiState) -> bool {
    match page {
        PageView::Bank(_) => bank::close(ui),
        PageView::Shop(_) => shop::close(ui),
        _ => false,
    }
}

/// Opens the item menu of what the pointer is `over` on `page` (a
/// right-click: `ItemMenu` bound to the mouse's right button); says
/// whether it did. Each page with item menus routes its own line.
pub fn page_item_menu(page: &PageView, ui: &mut UiState, over: Option<Hit>) -> bool {
    let slot = over
        .filter(|h| h.widget == crate::skin::widget::SLOT)
        .and_then(|h| u16::try_from(h.item).ok());
    match (page, slot) {
        (PageView::Bank(view), Some(n)) => {
            bank::menu_at(view, ui, n);
            true
        }
        _ => false,
    }
}

/// What the pointer asks of `page`'s body this frame (its hits: cards,
/// recipes, slots, buttons). Each page ticket routes its own line.
pub fn page_pointer(page: &PageView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    match page {
        PageView::Cards(view) => cards::input(view, ui, pointer),
        PageView::Workbench(view) => workbench::input(view, ui, pointer),
        PageView::Bank(view) => bank::pointer(view, ui, pointer),
        PageView::Shop(view) => shop::pointer(view, ui, pointer),
        PageView::Combat(view) => combat::input(view, pointer),
        PageView::Character(view) => character::input(view, pointer),
        PageView::Settings(view) => settings::input(view, pointer),
        _ => Vec::new(),
    }
}

/// The page a shortcut action opens: Bank, Shop and Log are fixed pages;
/// Character and Combat are the content's pages of those ids.
// check-text: not player text, the content's page ids
pub fn shortcut(action: Action) -> Option<PageRef> {
    match action {
        Action::GoBank => Some(PageRef::Bank),
        Action::GoShop => Some(PageRef::Shop),
        Action::GoLog => Some(PageRef::Log),
        Action::GoCharacter => Some(PageRef::Page("character".to_owned())),
        Action::GoCombat => Some(PageRef::Page("combat".to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_ref_round_trips_its_id() {
        for page in PageRef::FIXED {
            assert_eq!(PageRef::from_id(page.id()), page);
        }
        let mining = PageRef::from_id("mining");
        assert_eq!(mining, PageRef::Page("mining".to_owned()));
        assert_eq!(mining.id(), "mining");
    }

    #[test]
    fn every_body_is_a_region_until_its_page_lands() {
        for view in later_views() {
            assert_eq!(page_regions(&view), [FocusRegion::Body]);
            let mut ui = UiState::default();
            assert_eq!(page_action(&view, &mut ui, Action::LEFT), None);
        }
    }

    #[test]
    fn the_shortcuts_open_their_pages() {
        assert_eq!(shortcut(Action::GoBank), Some(PageRef::Bank));
        assert_eq!(shortcut(Action::GoLog), Some(PageRef::Log));
        assert_eq!(
            shortcut(Action::GoCombat).map(|p| p.id().to_owned()),
            Some("combat".to_owned())
        );
        assert_eq!(shortcut(Action::CONFIRM), None);
    }
}
