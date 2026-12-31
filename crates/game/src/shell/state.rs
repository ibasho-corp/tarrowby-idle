//! The shell's own state (architecture §13.6): what the player is looking
//! at, never what the world holds. It is not saved: a load opens on the
//! first page.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rules::ItemId;
use rules::away::AwayReport;
use rules::event::StopReason;
use rules::ids::SkillId;
use shuyi::ui::frame::WidgetKey;

use crate::pages::almanac::book::{self, BookUi};
use crate::pages::bank::SlotId;
use crate::pages::bank::{BankUi, Says};
use crate::pages::bench_list::{BenchMenu, BenchUi};
use crate::pages::combat::LootLine;
use crate::pages::ends::EndsUi;
use crate::pages::grove::GroveUi;
use crate::pages::homestead::HomesteadUi;
use crate::pages::kitchen::KitchenUi;
use crate::pages::plots::FarmUi;
use crate::pages::ranch::{Mode, RanchUi};
use crate::pages::settings::Notice;
use crate::pages::shop::ShopUi;
use crate::pages::upgrade::UpgradeUi;
use crate::skin::widget;
use crate::view::HoverRef;

use super::finds::{Card, Finds};
use super::guide::GuideUi;
use super::intent::{ModalOpen, PageRef};
use super::news::News;
use super::scroll::Grab;
use super::toasts::Toasts;

/// What the full hold threw away of an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lost {
    /// The units not told of yet.
    pub untold: u64,
    /// The step from which they are told of.
    pub next: u64,
}

/// What the shell shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiState {
    /// The page shown.
    pub page: PageRef,
    /// The tab shown on each page that has been visited.
    pub tabs: BTreeMap<PageRef, u8>,
    /// What the pointer is over.
    pub hover: Option<HoverRef>,
    /// Whether the pointer holds it down.
    pub held: bool,
    /// The scroll bar's thumb the pointer holds.
    pub grab: Option<Grab>,
    /// The rows the sidebar is scrolled by.
    pub sidebar_scroll: u16,
    /// Whether the player wants less movement.
    pub still: bool,
    /// What the trays of the bank and of the pantry say.
    pub says: Says,
    /// The sidebar groups folded shut, by id.
    pub folded: BTreeSet<String>,
    /// Those opened by the player though all their pages have a padlock, by
    /// id: such a group is shut until then.
    pub unfolded: BTreeSet<String>,
    /// What the player came to the page shown for, by its id (an action's, an
    /// item's), and whether it was brought in sight: it is lit until the next
    /// click.
    pub aim: Option<(String, bool)>,
    /// The guide's goal whose row the sidebar was last scrolled to.
    pub led: Option<usize>,
    /// Each page's list scrolled by rows.
    pub scrolls: BTreeMap<PageRef, u16>,
    /// The row or item picked on each sheet of skills.
    pub selection: BTreeMap<PageRef, u16>,
    /// The modal open over the page.
    pub modal: Option<ModalOpen>,
    /// The last report of a time away long enough for one.
    pub last_away: Option<Box<AwayReport>>,
    /// The rows the modal's lists are scrolled by.
    pub modal_scroll: u16,
    /// The rows the list of the page's sheet is scrolled by.
    pub side_scroll: u16,
    /// The number being typed.
    pub amount: Option<super::amount::Typing>,
    /// How long the modal has been open, in ticks.
    pub modal_age: u32,
    /// How many modals were opened: each is another window.
    pub windows: u32,
    /// The toasts showing, the gains rising and the log.
    pub toasts: Toasts,
    /// What was found rare and not looked at yet.
    pub finds: Finds,
    /// What opened, and what of it was not looked at yet.
    pub news: News,
    /// The first steps' guide.
    pub guide: GuideUi,
    /// The bank's search, picked slot, item menu and grid (ticket 0406).
    pub bank: BankUi,
    /// The pantry's (ticket 0217).
    pub pantry: BankUi,
    /// When the work under way and that on the sheet stop (ticket 0708).
    pub ends: EndsUi,
    /// The workbenches' picked recipes and long lists' filters (ticket 0412).
    pub bench: BenchUi,
    /// The Upgrade tabs' pick and how far to go (ticket 0221).
    pub upgrade: UpgradeUi,
    /// What is put together on the Discover tab (ticket 0413).
    pub kitchen: KitchenUi,
    /// The plot picked on the farm's page (ticket 0351).
    pub farm: FarmUi,
    /// The grove's list of woods (ticket 0326).
    pub grove: GroveUi,
    /// What is picked on the ranch (ticket 0355).
    pub ranch: RanchUi,
    /// The shop's quantity picker (ticket 0406).
    pub shop: ShopUi,
    /// The station picked on the homestead page (ticket 0335).
    pub homestead: HomesteadUi,
    /// Where the Almanac is open, and the way there (ticket 0731).
    pub almanac: BookUi,
    /// The last kill and its drops, for the combat page.
    pub loot: LootLine,
    /// The place picked on the combat page's path; none follows the fight.
    pub place: Option<u16>,
    /// What the settings page said last.
    pub notice: Option<Notice>,
    /// Why the work stopped by itself, until something runs again.
    pub stopped: Option<StopReason>,
    /// The pets that came and whose card is still to open, in order.
    pub pets: VecDeque<SkillId>,
    /// What the full hold threw away of each item, until it has room again.
    pub thrown: BTreeMap<ItemId, Lost>,
    /// What is said in a box once nothing else is open.
    pub later: Option<String>,
    /// Another window has the game: this one holds still.
    pub elsewhere: bool,
    /// The casket opened last, and what came of it.
    pub opened: Option<(rules::CasketId, Vec<rules::Event>)>,
    /// What came of the camps' chests opened last.
    pub chests_opened: Option<Vec<rules::Event>>,
}

/// Which screen the shell shows: its page and tab, the window over it, and the
/// menu or list open on the page. Another of any of them is another screen to
/// the pointer ([`crate::pointing`]): a page's new menu, or a list that takes
/// the place of what was there, goes in here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    page: PageRef,
    tab: u8,
    /// The window over the page.
    window: Option<Window>,
    /// The bank's item menu and its menu of orders, the shop's picker and the workbench's menu.
    menus: (Option<SlotId>, bool, Option<u16>, Option<BenchMenu>),
    /// The farm's list of crops, the grove's of woods, what is being done with
    /// an animal.
    lists: (bool, Option<u8>, Mode),
    /// How often the Almanac was turned to another page.
    turns: u32,
}

/// Which window lies over the page: two of them are shown over any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    /// The game is played in another one.
    Elsewhere,
    /// The bar of a time away worked through.
    Away,
    /// One that was opened, by how many were.
    Opened(u32),
}

impl Shown {
    /// What of `on`, under the pointer, is still what it was once this gave way
    /// to `next`: the menu and the header beside every page, and the tabs of
    /// the same page.
    pub fn kept(&self, next: &Shown, on: HoverRef) -> bool {
        self.window == next.window
            && match WidgetKey(on.widget) {
                widget::SIDEBAR | widget::HEADER => true,
                widget::TAB => self.page == next.page,
                widget::BUTTON => {
                    (&self.page, &next.page) == (&PageRef::Almanac, &PageRef::Almanac)
                        && book::stays(on.item)
                }
                _ => false,
            }
    }
}

impl Default for UiState {
    fn default() -> Self {
        UiState::on(PageRef::Bank)
    }
}

impl UiState {
    /// The state of a shell showing `page`.
    pub fn on(page: PageRef) -> Self {
        UiState {
            page,
            tabs: BTreeMap::new(),
            hover: None,
            held: false,
            grab: None,
            sidebar_scroll: 0,
            still: false,
            says: Says::Name,
            folded: BTreeSet::new(),
            unfolded: BTreeSet::new(),
            led: None,
            aim: None,
            scrolls: BTreeMap::new(),
            selection: BTreeMap::new(),
            modal: None,
            last_away: None,
            modal_scroll: 0,
            side_scroll: 0,
            amount: None,
            modal_age: 0,
            windows: 0,
            toasts: Toasts::default(),
            finds: Finds::default(),
            news: News::default(),
            guide: GuideUi::default(),
            bank: BankUi::default(),
            pantry: BankUi::default(),
            ends: EndsUi::default(),
            bench: BenchUi::default(),
            upgrade: UpgradeUi::default(),
            kitchen: KitchenUi::default(),
            farm: FarmUi::default(),
            grove: GroveUi::default(),
            ranch: RanchUi::default(),
            shop: ShopUi::default(),
            homestead: HomesteadUi::default(),
            almanac: BookUi::default(),
            loot: LootLine::default(),
            place: None,
            notice: None,
            stopped: None,
            pets: VecDeque::new(),
            thrown: BTreeMap::new(),
            later: None,
            elsewhere: false,
            opened: None,
            chests_opened: None,
        }
    }

    /// The state of the pantry on its page, else of the bank.
    pub fn room(&self) -> &BankUi {
        match self.page {
            PageRef::Pantry => &self.pantry,
            _ => &self.bank,
        }
    }

    /// The same, to change.
    pub fn room_mut(&mut self) -> &mut BankUi {
        match self.page {
            PageRef::Pantry => &mut self.pantry,
            _ => &mut self.bank,
        }
    }

    /// The tab shown on the page shown.
    pub fn tab(&self) -> u8 {
        self.tabs.get(&self.page).copied().unwrap_or(0)
    }

    /// Folds group `id`, or opens it if it is `shut`.
    pub fn fold(&mut self, id: &str, shut: bool) {
        if shut {
            self.folded.remove(id);
            self.unfolded.insert(id.to_owned());
        } else {
            self.unfolded.remove(id);
            self.folded.insert(id.to_owned());
        }
    }

    /// Opens `modal` over the page, its lists at their top. A find's box it takes
    /// the place of comes back after it, unless it is what that box led to.
    pub fn open(&mut self, modal: ModalOpen) {
        let uses = matches!(modal, ModalOpen::Uses(_));
        let again = match self.modal.replace(modal) {
            Some(ModalOpen::Find(found)) if !uses => Some(Card::Find(found)),
            Some(ModalOpen::Won(won)) => Some(Card::Won(won)),
            _ => None,
        };
        if let Some(again) = again {
            self.finds.waiting.push_front(again);
            self.finds.left = None;
        }
        self.modal_scroll = 0;
        self.modal_age = 0;
        self.windows = self.windows.wrapping_add(1);
    }

    /// Which screen this is, `window` being whether one is over the page and
    /// `away` whether a time away is worked through.
    pub fn shown(&self, window: bool, away: bool) -> Shown {
        let over = match (self.elsewhere, away) {
            (true, _) => Window::Elsewhere,
            (false, true) => Window::Away,
            (false, false) => Window::Opened(self.windows),
        };
        Shown {
            page: self.page.clone(),
            tab: self.tab(),
            window: window.then_some(over),
            menus: (
                self.room().menu,
                self.room().sorting
                    || self
                        .room()
                        .choosing
                        .as_ref()
                        .is_some_and(|c| c.menu.is_some()),
                self.shop.pick.map(|(offer, _)| offer),
                self.bench.menu,
            ),
            lists: (self.farm.choosing, self.grove.picking, self.ranch.mode),
            turns: self.almanac.turns,
        }
    }

    /// The rows the page shown is scrolled by.
    pub fn scroll(&self) -> u16 {
        self.scrolls.get(&self.page).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_twice_opens_again() {
        let mut ui = UiState::default();
        ui.fold("gathering", false);
        assert!(ui.folded.contains("gathering"));
        ui.fold("gathering", true);
        assert!(ui.folded.is_empty());
    }

    #[test]
    fn tabs_and_scrolls_are_per_page() {
        let mut ui = UiState::on(PageRef::Page("mining".to_owned()));
        ui.tabs.insert(ui.page.clone(), 1);
        ui.scrolls.insert(ui.page.clone(), 3);
        assert_eq!((ui.tab(), ui.scroll()), (1, 3));
        ui.page = PageRef::Shop;
        assert_eq!((ui.tab(), ui.scroll()), (0, 0));
    }
}
