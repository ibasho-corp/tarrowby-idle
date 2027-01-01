//! What the player asked for, as data (architecture §13.6): input becomes
//! [`Intent`]s, and the shell turns each into a command for the world, a
//! page change, a modal, or the pause menu. Pages never touch the session.
//!
//! The page routing table lives here too: which body each page shows
//! ([`page_view`]) and which input reaches it ([`page_input`]). It is one
//! of the shared files (architecture §3): each page ticket changes its own
//! line, so the lines merge in ticket order.

use rules::allow::Taker;
use rules::choice::Chosen;
use rules::content::kinds::page::PageLayout;
use rules::ids::PetId;
use rules::state::StackKey;
use rules::{ActionId, Command, Holding, InstanceId, ProjectId, SkillId, SpeciesId, TagId};
use shuyi::ui::frame::Hit;
use shuyi::ui::input::PointerInput;

use crate::fmt::Fmt;
use crate::pages::almanac::{Entry, book};
use crate::pages::tool_pick::ToolOpen;
use crate::pages::{
    Place, bag, bank, camps, cards, character, closed, collection, combat, gear, grove, homestead,
    hunt, kit_list, kitchen, loads, plots, ranch, roads, settings, sheet, shop, treasure, upgrade,
    workbench,
};
use crate::text::Text;
use crate::view::overlay::ToastKind;
use crate::view::{MeditationView, PageView, ShrineView, sidebar};

use super::finds::Found;
use super::layout::Head;
use super::modal::{ConfirmOpen, QuantityOpen};
use super::pause::PauseChoice;
use super::state::UiState;

/// A page of the shell: one of the content's (by id), or a fixed one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageRef {
    /// A content page, by its id.
    Page(String),
    /// The bank.
    Bank,
    /// The pantry: the bank's food and ingredients.
    Pantry,
    /// The shop.
    Shop,
    /// The homestead: every station, its fire and its loads.
    Homestead,
    /// What is gathered for good: the pets.
    Collection,
    /// A page for everything there is.
    Almanac,
    /// The log.
    Log,
    /// The settings.
    Settings,
}

impl PageRef {
    /// The fixed pages, in the sidebar's order.
    pub const FIXED: [PageRef; 8] = [
        PageRef::Bank,
        PageRef::Pantry,
        PageRef::Shop,
        PageRef::Homestead,
        PageRef::Collection,
        PageRef::Almanac,
        PageRef::Log,
        PageRef::Settings,
    ];

    /// Its id: the content page's, or the fixed page's own.
    // check-text: not player text, the fixed pages' ids
    pub fn id(&self) -> &str {
        match self {
            PageRef::Page(id) => id,
            PageRef::Bank => "bank",
            PageRef::Pantry => "pantry",
            PageRef::Shop => "shop",
            PageRef::Homestead => "homestead",
            PageRef::Collection => "collection",
            PageRef::Almanac => "almanac",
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
    /// The pet of this skill has come.
    Pet(SkillId),
    /// Something to read, in words.
    Notice(String),
    /// Something found, better than Rare.
    Find(Found),
    /// The recipes a rare thing goes in.
    Uses(Holding),
    /// What may be used of a kind, by who takes any of it.
    Allow(Taker, TagId),
    /// Which work of an entry its sheet shows, by the one it shows now.
    OneOf(ActionId),
    /// What a station that needs a fire burns.
    Fuel(ProjectId),
    /// What a recipe sells as it is made.
    AutoSell(ActionId),
    /// A great beast that was beaten.
    Won(hunt::Won),
    /// Which tool is used.
    Tool(ToolOpen),
}

/// What the player asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// A command for the world.
    Run(Command),
    /// Commands for the world that belong together, one in each frame from the next one on:
    /// a whole bank is too much for one.
    RunAll(Vec<Command>),
    /// Show a page.
    Open(PageRef),
    /// Show where the guide's goal is done.
    Guide,
    /// Show where a piece of work is done, its recipe picked.
    Go(Place),
    /// Show a thing on the Upgrade tab of its trade.
    Upgrade(InstanceId),
    /// Open the Almanac at the page of this.
    Almanac(Entry),
    /// Show the pet of this skill on the Collection page.
    Pet(SkillId),
    /// Show this one of a skill that is no more.
    OldPet(PetId),
    /// Show the coats of this kind of animal in the herd book.
    Coats(SpeciesId),
    /// Show a thing in the bank or the pantry, picked.
    See(Holding),
    /// Show the bundles of an item in the bank or the pantry, picked.
    Bundles(StackKey),
    /// Show the bank's hold.
    Hold,
    /// Show where a thing in use is told of, else the thing in the bank.
    Thing(Holding),
    /// Show the row of the Tools page that tells of a tool in use.
    Kit(InstanceId),
    /// Show an action's recipe with one of a rare thing chosen for it.
    UseIn(ActionId, Holding),
    /// Put the guide away for this world, by its close mark.
    PutGuideAway,
    /// Show the guide again, or put it away, by its switch.
    ShowGuide(bool),
    /// Show a tab of the page.
    Tab(u8),
    /// Pick a row or item of the page.
    Select(SelectRef),
    /// Open a modal.
    Modal(ModalOpen),
    /// Ask before all that was chosen in the bank is sold, or else turned into bundles.
    AskMany(Vec<Chosen>, bool),
    /// Close the modal.
    Close,
    /// Save, and open the game's menu ([`super::pause`]).
    Pause,
    /// Fold or unfold a sidebar group, by its id.
    Fold(String),
    /// Hand the player the save as a file.
    Export,
    /// Ask the player for a save file to import.
    Import,
    /// Import this save's text in place of the open world.
    Replace(String),
    /// Open the folder exported saves are in.
    OpenFolder,
    /// Leave though the game couldn't be saved: to the title, or for good.
    Leave(PauseChoice),
    /// Play on here what another window has saved.
    PlayHere,
    /// Turn a toast kind off, or on again.
    SwitchToast(ToastKind),
    /// Fill the screen, or go back to a window.
    Fullscreen(bool),
    /// Fill the window with the picture, or draw every pixel as large as the
    /// next.
    Fill(bool),
    /// Less movement, or all of it.
    Still(bool),
    /// How loud a sound group plays: its place in
    /// [`settings::VOLUMES`], and the volume.
    Volume(usize, u8),
    /// Silence a sound group (its place in [`settings::VOLUMES`]), or
    /// bring it back as loud as it was.
    Mute(usize),
    /// Open the credits ([`crate::credits`]).
    Credits,
    /// Show a road on the map, by its place among them ([`roads::go`]).
    Road(u16),
}

impl Intent {
    /// Whether the player leaves the page, the screen or the game by it, or saves the game to
    /// take it elsewhere: what still goes on is done first.
    pub fn leaves(&self) -> bool {
        matches!(
            self,
            Intent::Open(_)
                | Intent::Guide
                | Intent::Go(_)
                | Intent::Upgrade(_)
                | Intent::See(_)
                | Intent::Bundles(_)
                | Intent::Hold
                | Intent::Thing(_)
                | Intent::Kit(_)
                | Intent::Road(_)
                | Intent::Almanac(_)
                | Intent::Pet(_)
                | Intent::OldPet(_)
                | Intent::Coats(_)
                | Intent::UseIn(..)
                | Intent::Pause
                | Intent::Credits
                | Intent::Export
                | Intent::Replace(_)
                | Intent::PlayHere
                | Intent::Leave(_)
        )
    }
}

/// The body page `page` shows, by the layout of its tab (a fixed page by its
/// kind).
/// Each page ticket swaps its line's empty view for its `build`.
pub fn page_view(page: &PageRef, text: &Text<'_>, sim: &rules::Sim, ui: &UiState) -> PageView {
    let fmt = Fmt::of(text.ctx());
    if sidebar::standing(sim, page) == sidebar::Standing::Locked {
        return PageView::Closed(Box::new(closed::build(sim, page, text, &fmt)));
    }
    match page {
        PageRef::Bank | PageRef::Pantry => {
            let layout = bank::BankLayout::of(&super::Shell::layout(text.ctx(), Head::Plain).page);
            PageView::Bank(Box::new(bank::build(sim, ui, text, &fmt, &layout)))
        }
        PageRef::Shop => PageView::Shop(shop::build(sim, ui, text, &fmt)),
        PageRef::Homestead => PageView::Homestead(homestead::build(sim, ui, text, &fmt)),
        PageRef::Collection => PageView::Collection(collection::build(sim, ui, text, &fmt)),
        PageRef::Almanac => PageView::Almanac(Box::new(book::build(ui, text))),
        PageRef::Log => PageView::Log(super::toasts::log_view(ui, text)),
        PageRef::Settings => {
            PageView::Settings(Box::new(settings::build(ui, text, &text.ctx().platform)))
        }
        PageRef::Page(id) => {
            let Some((page, _)) = sim.content.pages.find(id) else {
                return PageView::Cards(cards::build(sim, ui, text));
            };
            match crate::pages::layout(sim, ui).unwrap_or_default() {
                PageLayout::Cards | PageLayout::Rock => {
                    PageView::Cards(cards::build(sim, ui, text))
                }
                PageLayout::Workbench => match upgrade::shown(sim, ui) {
                    Some(action) => {
                        PageView::Upgrade(Box::new(upgrade::build(sim, ui, action, text)))
                    }
                    None => PageView::Workbench(workbench::build(sim, ui, text)),
                },
                PageLayout::Sheet => PageView::Sheet(sheet::build(sim, page, ui, text, &fmt)),
                PageLayout::Combat => {
                    PageView::Combat(Box::new(combat::build(sim, ui, text, &fmt)))
                }
                PageLayout::Beasts => PageView::Beasts(Box::new(hunt::build(sim, ui, text, &fmt))),
                PageLayout::Kit => PageView::Kit(Box::new(kit_list::build(sim, ui, text, &fmt))),
                PageLayout::Camps => PageView::Camps(Box::new(camps::page(sim, ui, text, &fmt))),
                PageLayout::Plots => PageView::Plots(Box::new(plots::build(sim, ui, text))),
                PageLayout::Pens => PageView::Pens(Box::new(ranch::build(sim, ui, text))),
                PageLayout::Shrine => PageView::Shrine(ShrineView::default()),
                PageLayout::Meditation => PageView::Meditation(MeditationView::default()),
                PageLayout::Kitchen => kitchen::page(sim, ui, text),
                PageLayout::Roads => PageView::Roads(Box::new(roads::build(sim, ui, text))),
                PageLayout::Treasure => {
                    PageView::Treasure(Box::new(treasure::build(sim, ui, text)))
                }
                PageLayout::Gear => PageView::Gear(gear::build(sim, ui, text, &fmt)),
                PageLayout::Loads => PageView::Loads(Box::new(loads::build(sim, ui, text))),
                PageLayout::Bag => PageView::Bag(Box::new(bag::build(sim, ui, text))),
                PageLayout::Grove => PageView::Grove(Box::new(grove::build(sim, ui, text))),
                PageLayout::Character => {
                    PageView::Character(character::build(sim, id, ui, text, &fmt))
                }
            }
        }
    }
}

/// Opens the item menu of what the pointer is `over` on `page` (a
/// right-click); says whether it did. Each page with item menus routes its own line.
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
        PageView::Cards(view) => cards::input(view, pointer),
        PageView::Grove(view) => grove::input(view, ui, pointer),
        PageView::Workbench(view) => workbench::input(view, ui, pointer),
        PageView::Upgrade(view) => upgrade::input(view, ui, pointer),
        PageView::Loads(view) => loads::input(view, ui, pointer),
        PageView::Bag(view) => bag::input(view, pointer),
        PageView::Kitchen(view) => kitchen::input(view, ui, pointer),
        PageView::Roads(view) => roads::input(view, ui, pointer),
        PageView::Bank(view) => bank::pointer(view, ui, pointer),
        PageView::Pens(view) => ranch::input(view, ui, pointer),
        PageView::Shop(view) => shop::pointer(view, ui, pointer),
        PageView::Homestead(view) => homestead::input(view, ui, pointer),
        PageView::Combat(view) => combat::input(view, ui, pointer),
        PageView::Beasts(view) => hunt::input(view, ui, pointer),
        PageView::Camps(view) => camps::page_input(view, pointer),
        PageView::Treasure(view) => treasure::input(view, pointer),
        PageView::Kit(view) => kit_list::input(view, pointer),
        PageView::Sheet(view) => sheet::pointer(view, pointer),
        PageView::Plots(view) => plots::input(view, ui, pointer),
        PageView::Character(view) => character::input(view, pointer),
        PageView::Log(view) => super::toasts::log_input(view, ui, pointer),
        PageView::Collection(view) => collection::input(view, pointer),
        PageView::Almanac(view) => book::input(view, ui, pointer),
        PageView::Gear(view) => gear::input(view, ui, pointer),
        PageView::Closed(view) => closed::input(view, pointer),
        PageView::Settings(view) => settings::input(view, pointer),
        _ => Vec::new(),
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
}
