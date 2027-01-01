//! The bank page (architecture §13.6, ticket 0406): every stack and
//! instance as a slot of a grid, a search box, tabs by kind of item, and
//! the picked slot's detail with its sale buttons.
//!
//! The pantry's page (ticket 0217) is this page too, showing the food and
//! ingredients the rules keep there ([`Content::in_pantry`]): its own tabs
//! and words, and no limit of slots. Each keeps its own search and pick
//! ([`UiState::room`]).
//!
//! A slot is 10 × 5 cells: a tray whose rim is the item's rarity, with its
//! icon, its count and its name, or its quality in place of the name, as the
//! player likes ([`SHOW`]). Past what is
//! held come the free slots, then the ones still to buy, boarded over.
//! The engine has no slot grid yet (engine 2354, proposal P10), so the
//! grid is the game's own; the shell scrolls it by its rows
//! ([`crate::shell::scroll`]).
//!
//! At the drawer's foot is what the slots are ordered by ([`bank_sort`]).
//!
//! The sheet beside the grid tells of the picked item, or, with none
//! picked, of the whole bank.
//!
//! A click picks a slot, whose detail has the sale buttons; a right-click
//! opens its item menu (Sell one, Sell all, Sell all of lower quality,
//! Lock), closed by its close mark or a click anywhere else. A click on the
//! search box types into it, until Enter or a click elsewhere.
//!
//! The item menu and the search box are drawn by the page itself, over the
//! grid: the shell's modal layer (ticket 0405) wasn't on this page's base.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use rules::bank_cmd::{self, BankCmd};
use rules::body::BodyCmd;
use rules::content::Content;
use rules::draughts::DraughtCmd;
use rules::gear::{GearCmd, Work};
use rules::in_use::InUse;
use rules::mods;
use rules::rarity::RareCmd;
use rules::state::singles::address;
use rules::state::{Lot, Pick, Rarity, StackKey, Way};
use rules::trade::{self, Goods, Sale};
use rules::units::{Band, Mult, Ql, Worth};
use rules::{Coins, Command, Holding, InstanceId, ItemId, Sim, bundle, wardrobe};
use serde::Serialize;
use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;
use shuyi::ui::input::PointerInput;

use super::alike::{self, Alike, Sums};
use super::bank_from::Sources;
use super::bank_hold::{self, HoldUi, HoldView};
use super::bank_select::{self, Choosing, SelectView};
use super::bank_sort::{self, Laid, Order, Rank, Sort, SortView};
use super::bundles::{self, Deal};
use super::draughts::{self, Sure};
use super::follow::{self, Follow, Now};
use super::in_use::{self, UseView};
use super::kept::{self, Kept};
use super::search::{CLEAR_SEARCH, SearchBox};
use super::{Place, gear_facts, rough, tool_pick};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::asks::{self, Loss};
use crate::shell::intent::{Intent, ModalOpen, PageRef};
use crate::shell::layout::Region;
use crate::shell::modal::{ConfirmOpen, QuantityFor, QuantityOpen};
use crate::shell::state::UiState;
use crate::skin::space::{GAP, MARGIN, S1, S2, S3, TAB};
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, ScrollView};

/// A slot's width in cells.
pub const SLOT_W: i32 = 10;
/// A slot's height in cells.
pub const SLOT_H: i32 = 5;
/// The width of the sheet beside the grid, in pixels.
pub const SHEET_W: i32 = 332;

/// How wide the search is, beside five tabs.
const SEARCH: i32 = 128;
/// How wide the button beside it is, which begins to select.
const SELECT_W: i32 = 64;
/// How wide the one before that is, which says what the trays show.
const SHOW_W: i32 = 110;
/// The button of the hold's width.
const HOLD_W: i32 = 84;
/// Where on the drawer's foot the order's button is, and how wide it and the way
/// round are.
const SORT_X: i32 = 168;
const SORT_W: (i32, i32) = (120, 88);

/// The bank's tabs' ids, in order: everything, then by the kind of item.
// check-text: not player text, the tabs' ids (text keys `bank.tab.<id>`)
pub const TABS: [&str; 4] = ["all", "materials", "tools", "gear"];
/// The pantry's; `dish` and `drink` are the tags of what is in them too.
// check-text: not player text, the tabs' ids (text keys `bank.tab.<id>`)
pub const PANTRY_TABS: [&str; 5] = ["all", "dish", "drink", "ingredients", "corpse"];

/// The tabs of the bank, or of the pantry.
const fn tabs(pantry: bool) -> &'static [&'static str] {
    if pantry { &PANTRY_TABS } else { &TABS }
}

/// The `BUTTON` hit of the search box; the detail pane's buttons are
/// `1 + ` their place ([`Do`]).
pub const SEARCH_BOX: u32 = 0;
/// That of the button that turns the names on the trays into qualities and back.
pub const SHOW: u32 = 62;

/// What a tray says at its foot, beside its count, its rarity and its marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Says {
    /// The name of what is in it.
    #[default]
    Name,
    /// Its quality.
    Quality,
}

impl Says {
    /// What a click turns it into.
    pub(super) fn other(self) -> Says {
        match self {
            Says::Name => Says::Quality,
            Says::Quality => Says::Name,
        }
    }

    /// The button that says it, lit when it isn't what a new game has.
    pub(super) fn button(self, text: &Text<'_>) -> ButtonView {
        // check-text: not player text, text keys
        let (key, lit) = match self {
            Says::Name => ("bank.show.name", false),
            Says::Quality => ("bank.show.quality", true),
        };
        ButtonView {
            label: text.get(key),
            enabled: true,
            lit,
        }
    }
}

/// What a detail button or a menu row does, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Do {
    /// Sells one unit (the instance).
    SellOne,
    /// Sells the whole slot.
    SellAll,
    /// Sells every unit of the item of lower quality than this.
    SellBelow,
    /// Locks it, or unlocks it.
    Lock,
    /// Eats one, for food.
    Eat,
    /// Lets the character eat it by itself, or stops it, for food.
    AutoEat,
    /// Shows it on the Upgrade tab, for what a trade upgrades.
    Upgrade,
    /// Shows the recipe of a better one, for a free tool, which gets no better.
    Better,
    /// Puts it on, or in hand, for what is worn and is no tool.
    Wear,
    /// Shows the recipes it goes in, for a rare thing.
    Use,
    /// Goes to where more of it comes from, for a sure material.
    Source,
    /// Drinks one, for a blood draught.
    Drink,
    /// Uses a wishbone on it, for a single thing one can make rarer.
    Raise,
    /// Uses this tool for all work, where another is used.
    Pick,
    /// Asks how many bundles to make of it.
    Bundle,
    /// Asks how many of the bundles to sell.
    SellSome,
    /// Breaks the bundles up, or asks how many of them.
    BreakUp,
}

/// Which slot it is: what it holds, loose or in bundles. Of single things in bundles,
/// and of a tray of plain copies, the holding is their item and rarity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotId {
    /// What it holds.
    pub holding: Holding,
    /// Whether it is the bundles of it.
    pub packed: bool,
}

impl From<Holding> for SlotId {
    fn from(holding: Holding) -> SlotId {
        SlotId {
            holding,
            packed: false,
        }
    }
}

impl Do {
    /// What every item has, in order.
    const EVERY: [Do; 4] = [Do::SellOne, Do::SellAll, Do::SellBelow, Do::Lock];

    /// What the holding `h` has, in order.
    fn of((sim, own): (&Sim, &Kept), h: &Held) -> Vec<Do> {
        let content = &sim.content;
        if h.bundles.is_some() {
            return vec![Do::SellOne, Do::SellAll, Do::SellSome, Do::BreakUp];
        }
        let tray = h.copies.is_some() && h.count > 1;
        let mut all = Do::EVERY.to_vec();
        let (only, some) = own.bundles(sim, h);
        if only {
            all.splice(..2, [Do::Bundle]);
        } else if some {
            all.push(Do::Bundle);
        }
        if content.items.get(h.item).food.is_some() {
            all.push(Do::Eat);
            // A rare one is eaten only when the player says so.
            if h.rarity == Rarity::Common {
                all.push(Do::AutoEat);
            }
        }
        match rough::Offer::of(sim, h.item) {
            Some(rough::Offer::Make(_)) => all.push(Do::Better),
            Some(rough::Offer::Upgrade) => all.push(Do::Upgrade),
            None => {}
        }
        let def = sim.content.items.get(h.item);
        if def.equip.is_some() && def.tool.is_none() {
            all.push(Do::Wear);
        }
        if h.rarity != Rarity::Common && super::rares::goes_in(sim, h.holding) {
            all.push(Do::Use);
        }
        if sure_source(sim, h.item).is_some() {
            all.push(Do::Source);
        }
        if def.draught.is_some() {
            all.push(Do::Drink);
        }
        if draughts::can_be_raised(sim, h.holding) {
            // A single thing: all of it is one. The sheet has room for six.
            all.retain(|what| tray || *what != Do::SellAll);
            all.push(Do::Raise);
        }
        // A tray has no room for both.
        let raised = tray && all.contains(&Do::Raise);
        if !raised && own.other(sim, h.holding).is_some() {
            all.retain(|what| tray || *what != Do::SellAll);
            all.push(Do::Pick);
        }
        // Its button takes a row of the sheet, two places, so it begins one.
        if let Some(at) = all.iter().position(|what| *what == Do::Bundle)
            && at % 2 == 1
        {
            all.swap(at - 1, at);
        }
        all
    }

    /// Whether `all` are so many that the one for bundles gets no row of its own on
    /// the sheet: a fifth row would leave the facts no room.
    const fn crowd(all: &[Do]) -> bool {
        all.len() > 7
    }
}

/// The bank page's own state in the shell; the pantry's has another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BankUi {
    /// The search box.
    pub search: SearchBox,
    /// The slot picked.
    pub picked: Option<Holding>,
    /// Whether the slot picked is the bundles of it.
    pub packed: bool,
    /// The quality band of the picked stack that is told of and sold by
    /// itself.
    pub band: Option<Band>,
    /// Where the thing picked goes as its number changes.
    pub follow: Follow,
    /// The slot whose item menu is open.
    pub menu: Option<SlotId>,
    /// What the slots are ordered by; kept over a restart.
    pub sort: Sort,
    /// Whether the menu of orders is open.
    pub sorting: bool,
    /// The order the slots lie in while the page is open.
    pub laid: Laid,
    /// What the player has seen; anything else is marked new. `None`
    /// until the shell first fills it, which marks nothing new.
    pub seen: Option<Seen>,
    /// What is chosen to be sold or bundled together, while the player selects.
    pub choosing: Option<Choosing>,
    /// The hold; the pantry has none.
    pub hold: HoldUi,
}

/// What of the bank the player has seen: each stack, and of single things, by item and
/// rarity as if they stacked, the quality of the best one.
pub type Seen = BTreeMap<Holding, Ql>;

impl BankUi {
    /// The slot picked.
    fn slot(&self) -> Option<SlotId> {
        let packed = self.packed;
        self.picked.map(|holding| SlotId { holding, packed })
    }
}

/// A tab of the bank.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BankTab {
    /// Its id.
    pub id: String,
    /// Its words.
    pub label: String,
}

/// One slot of the grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SlotView {
    /// What it holds, for commands: of a tray of plain copies the best of them, or of
    /// the band picked.
    pub holding: Holding,
    /// The item and rarity of a tray of plain copies, by which they are sold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copies: Option<StackKey>,
    /// The item's id.
    pub item: String,
    /// Its name.
    pub name: String,
    /// The item, for commands.
    pub item_id: ItemId,
    /// Its icon.
    pub icon: IconRef,
    /// How many, short (a single thing shows none); of bundles how many there are and
    /// what is in each (`3 × 125`).
    pub count: String,
    /// How many bundles it holds, if it is a slot of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundles: Option<u32>,
    /// Its quality (the average of a stack), two decimals.
    pub ql: String,
    /// Its quality, raw, for the band's bar.
    pub ql_raw: u32,
    /// What "Sell lower" goes by, raw: the best it has been, the average of a
    /// stack or of the band picked.
    pub best_raw: u32,
    /// The quality of its best single thing, the same way: what is seen with it.
    #[serde(skip)]
    pub top_raw: u32,
    /// The quality band picked of it, which a sale is of.
    #[serde(skip)]
    pub band: Option<Band>,
    /// Its quality band (0 grey ... 5 gold).
    pub ql_band: u8,
    /// Its rarity: 0 common ... 3 fantastic.
    pub rarity: u8,
    /// Its marks, in [`SlotMark`]'s order.
    pub marks: Vec<SlotMark>,
    /// What is asked before one or all of it is sold: a rare thing, or the
    /// last tool of its kind.
    pub ask: Option<SaleAsk>,
    /// Whether the character eats it by itself, for food.
    pub auto_eat: Option<bool>,
    /// What is asked before it is eaten: another meal isn't over yet.
    pub eat_ask: Option<String>,
    /// What is asked before one is drunk while another is at work, or before a
    /// wishbone is used on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sure: Option<Sure>,
    /// What "Use for all work" does, for a tool another is used in place of.
    #[serde(skip)]
    pub pick: Option<Intent>,
    /// Where "Better one" goes, for a free tool.
    #[serde(skip)]
    pub better: Option<Intent>,
    /// Where more of it comes from, for a sure material.
    #[serde(skip)]
    pub source: Option<Intent>,
    /// The most bundles that can be made of it.
    #[serde(skip)]
    pub to_bundle: u32,
    /// What its buttons and its menu's rows do, in order.
    pub does: Vec<Do>,
}

impl SlotView {
    /// Which slot it is.
    pub fn id(&self) -> SlotId {
        SlotId {
            holding: self.sells(),
            packed: self.bundles.is_some(),
        }
    }

    /// Whether a click chooses it or lets go of it, while the player selects.
    pub fn can_be_chosen(&self) -> bool {
        let marks = [SlotMark::Open, SlotMark::Ticked, SlotMark::Partly];
        marks.into_iter().any(|mark| self.has(mark))
    }

    /// What a sale or a bundle is made of.
    pub fn sells(&self) -> Holding {
        self.copies.map_or(self.holding, Holding::Stack)
    }

    /// What it is seen as: single things by their item and rarity, as their numbers
    /// change.
    pub(super) fn seen(&self) -> (Holding, Ql) {
        let rarity = RARITIES[usize::from(self.rarity).min(3)];
        let what = seen_as(self.holding, (self.item_id, rarity));
        (what, Ql(self.top_raw))
    }

    /// Whether it has `mark`.
    pub fn has(&self, mark: SlotMark) -> bool {
        self.marks.contains(&mark)
    }
}

/// A mark on a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum SlotMark {
    /// Never sold.
    Locked,
    /// Came in since the player last looked.
    New,
    /// The slot picked.
    Selected,
    /// What the game uses now.
    InUse,
    /// It can be chosen, while the player selects.
    Open,
    /// It is chosen, all that is shown of it.
    Ticked,
    /// Some of what is shown of it is chosen.
    Partly,
}

/// A line of a sheet: what it says and its value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Fact {
    /// What it says.
    pub label: String,
    /// Its value.
    pub value: String,
    /// The price it is, in copper coins, if it is one.
    pub coins: Option<u64>,
}

impl Fact {
    /// A fact, not a price.
    pub fn new(label: String, value: String) -> Fact {
        Fact {
            label,
            value,
            coins: None,
        }
    }

    /// A price of `copper` coins.
    pub fn price(label: String, value: String, copper: u64) -> Fact {
        Fact {
            label,
            value,
            coins: Some(copper),
        }
    }
}

/// The whole bank in a few lines: the sheet while nothing is picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LedgerView {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// What to do to see an item instead.
    pub about: String,
    /// How many of each kind of item, the room left, and what it all sells
    /// for.
    pub facts: Vec<Fact>,
    /// What the quality marks' key is called.
    pub marks_name: String,
    /// The least quality of each mark, lowest first.
    pub marks: Vec<String>,
    /// What the sign of what is in use says.
    pub used_name: String,
    /// What the rarity rims' key is called.
    pub rims_name: String,
    /// The name of each rarity, commonest first.
    pub rims: Vec<String>,
}

/// The units of a stack in one quality band.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BandView {
    /// The band.
    pub band: u8,
    /// Its points (`40-59`).
    pub points: String,
    /// How many there are, short.
    pub count: String,
    /// Whether it is the one picked.
    pub lit: bool,
}

/// The `BUTTON` hits of a stack's quality bands: this and the band.
pub const BAND: u32 = 200;

/// The `BUTTON` hit of the line that names what is used in the place of a spare.
pub const OTHER: u32 = 300;

/// The picked slot's detail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ItemDetailView {
    /// The item's name.
    pub name: String,
    /// Its words about it; of a rare one, what its tier does.
    pub about: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its rarity: 0 common ... 3 fantastic.
    pub rarity: u8,
    /// Its rarity and its kind, in words.
    pub kind: String,
    /// What its quality is called.
    pub ql_label: String,
    /// Its quality, always as a number (colour is never the only cue).
    pub ql: String,
    /// Its quality band (0 grey ... 5 gold).
    pub ql_band: u8,
    /// How many are held, its damage, what it is of and good for, and
    /// what it sells for.
    pub facts: Vec<Fact>,
    /// Its units by quality band, the worst first; none when they are all in
    /// one.
    pub bands: Vec<BandView>,
    /// What it is used for, or what is used in its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<UseView>,
    /// Why it can't be sold, if it can't.
    pub kept: Option<String>,
    /// Sell one, Sell all, Sell lower quality, Lock or Unlock.
    pub buttons: Vec<ButtonView>,
    /// Whether it is of bundles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub packed: bool,
    /// Which button takes a row of its own: the one with the size of a bundle, but
    /// where there are too many for that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wide: Option<u8>,
}

/// A slot's item menu, by its slot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BankMenuView {
    /// The slot's place among the slots.
    pub slot: u16,
    /// Its item's name.
    pub name: String,
    /// Its close mark.
    pub close: String,
    /// Its rows: as the detail's buttons.
    pub rows: Vec<ButtonView>,
}

/// The bank's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct BankView {
    /// The search box's words: the search, or its hint.
    pub search: String,
    /// Whether the search box takes typing.
    pub searching: bool,
    /// The mark that clears the search, while there is one.
    pub search_clear: Option<String>,
    /// What the slots are ordered by.
    pub sort: SortView,
    /// What the trays show (`Show: Name`), lit when it is the quality: a click turns it.
    pub show: ButtonView,
    /// The same, for the painter.
    pub says: Says,
    /// The tabs.
    pub tabs: Vec<BankTab>,
    /// The tab shown.
    pub tab: u8,
    /// The slots in sight of those the tab and the search keep, in order: a
    /// pantry holds hundreds, and only these are worked out.
    pub slots: Vec<SlotView>,
    /// The place of the first of them among all that are kept.
    pub first: u16,
    /// How many are kept.
    pub count: u16,
    /// The slot picked, in sight or not.
    pub picked: Option<SlotView>,
    /// The slot whose item menu is open, in sight or not.
    pub open: Option<SlotView>,
    /// Slots in a row of the grid.
    pub cols: u8,
    /// Rows of the grid shown.
    pub rows: u8,
    /// Whether it is the pantry.
    pub pantry: bool,
    /// Slots used and how many there are; none for the pantry, which has
    /// no limit.
    pub used: Option<(u16, u16)>,
    /// The place from which the slots are still to buy. Bundles lie beside the loose
    /// ones whose slot they share.
    #[serde(skip)]
    pub shut: u16,
    /// The slots, or how much the pantry holds, as text.
    pub used_text: String,
    /// What everything sellable would sell for, as text.
    pub value: String,
    /// The same, in copper coins.
    pub worth: u64,
    /// Whether the grid shows all there is: no tab, no search.
    pub whole: bool,
    /// What the grid says when the tab and the search keep nothing.
    pub empty: Option<String>,
    /// The whole bank in a few lines, for the sheet with nothing picked.
    pub ledger: LedgerView,
    /// The button that begins to select, or ends it.
    pub select_button: ButtonView,
    /// What is chosen, while the player selects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<SelectView>,
    /// The button that opens the hold or closes it, while something is in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_button: Option<ButtonView>,
    /// The hold, while the page shows it in place of the bank.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<HoldView>,
    /// The picked slot's detail.
    pub detail: Option<ItemDetailView>,
    /// An open item menu.
    pub menu: Option<BankMenuView>,
    /// The words round the question before a sale.
    pub ask: SaleWords,
}

/// What is asked before one or all of a slot is sold.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SaleAsk {
    /// Whether it is asked before one, and before all of it.
    #[serde(skip)]
    pub asks: [bool; 2],
    /// The question's title, for one and for all of it.
    pub titles: [String; 2],
    /// The question.
    pub question: String,
    /// What one and all of it sell for, in copper coins.
    pub copper: [u64; 2],
}

/// The words round the question before a sale ([`SlotView::ask`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SaleWords {
    /// The answer that sells.
    pub yes: String,
    /// The answer that keeps.
    pub no: String,
    /// The title before a meal is replaced ([`SlotView::eat_ask`]).
    pub eat: String,
    /// The answer that eats.
    pub eat_yes: String,
    /// The answer that doesn't.
    pub eat_no: String,
    /// The title before bundles are made, sold and broken up.
    pub bundles: [String; 3],
}

impl BankView {
    /// Whether a click on the button `item` does nothing now, while the page shows the
    /// hold or the player selects.
    pub fn off(&self, item: u32) -> Option<bool> {
        let hold = self.hold.as_ref().map(|hold| hold.off(item));
        hold.or_else(|| Some(self.select.as_ref()?.off(item)))
    }

    /// The slot at place `index` of those kept, if it is in sight.
    pub fn slot(&self, index: u16) -> Option<&SlotView> {
        self.slots.get(usize::from(index.checked_sub(self.first)?))
    }

    /// How many rows the grid has.
    pub fn grid_rows(&self) -> u16 {
        let cols = u16::from(self.cols.max(1));
        self.count.div_ceil(cols)
    }
}

/// Where the bank's parts go in the page's region, in pixels but for the
/// grid, whose slots and scroll bar are whole cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankLayout {
    /// The whole page.
    pub page: PxRect,
    /// The tabs.
    pub tabs: PxRect,
    /// The search box, right of them, over the drawer's end.
    pub search: PxRect,
    /// The drawer the trays lie in.
    pub drawer: PxRect,
    /// The line at the drawer's foot: the slots used and the value.
    pub foot: PxRect,
    /// Between them what the slots are ordered by, and which way round.
    pub sort: [PxRect; 2],
    /// The button of the hold, over the end of the tabs' room.
    pub hold: PxRect,
    /// The button that says what the trays show.
    pub show: PxRect,
    /// The button that begins to select, or ends it.
    pub select: PxRect,
    /// The grid, in the drawer.
    pub grid: Region,
    /// The sheet beside it: the picked item, or the whole bank.
    pub sheet: PxRect,
}

impl BankLayout {
    /// The bank in `page`, on the bench.
    pub fn of(page: &Region) -> Self {
        let (cw, ch) = page.cell;
        let p = page.px();
        let top = p.y + S1;
        let foot = p.y + p.h - S1;
        let sheet_w = SHEET_W.min(p.w / 2);
        let sheet = Rect::new(p.x + p.w - MARGIN - sheet_w, top, sheet_w, foot - top);
        let x = p.x + MARGIN;
        let w = (sheet.x - GAP - x).max(0);
        let drawer = Rect::new(x, top + TAB + 2, w, foot - top - TAB - 2);
        let search_w = SEARCH.min(w);
        // The trays start on a cell, inside the drawer's frame.
        let left = (drawer.x + S3) / cw;
        let first = (drawer.y + GAP) / ch;
        let right = (drawer.x + drawer.w - S2) / cw;
        let last = (drawer.y + drawer.h - S3) / ch;
        let line = Rect::new(x + S3, foot - 36, (w - 2 * S3).max(0), 24);
        let by = Rect::new(line.x + SORT_X, line.y - 1, SORT_W.0, 26);
        let way = Rect::new(by.x + by.w + S1, by.y, SORT_W.1, by.h);
        let select = Rect::new(x + w - search_w - S2 - SELECT_W, top, SELECT_W, TAB);
        let show = Rect::new(select.x - S2 - SHOW_W, top, SHOW_W, TAB);
        let grid = Rect::new(left, first, (right - left).max(0), (last - first).max(0));
        BankLayout {
            page: p,
            tabs: Rect::new(x, top, show.x - S2 - x, TAB),
            search: Rect::new(x + w - search_w, top, search_w, TAB),
            drawer,
            foot: line,
            sort: [by, way],
            hold: Rect::new(show.x - S2 - HOLD_W, top, HOLD_W, TAB),
            show,
            select,
            grid: Region::new(grid, page.cell),
            sheet,
        }
    }

    /// Slots in a row.
    pub fn cols(&self) -> u8 {
        u8::try_from((self.grid.cells.w / SLOT_W).max(1)).unwrap_or(u8::MAX)
    }

    /// Rows of slots shown.
    pub fn rows(&self) -> u8 {
        u8::try_from((self.grid.cells.h / SLOT_H).max(1)).unwrap_or(u8::MAX)
    }

    /// The cells of the slot in place `n` of the window shown.
    pub fn slot(&self, n: i32) -> Region {
        let cols = i32::from(self.cols());
        let g = self.grid.cells;
        let cells = Rect::new(
            g.x + (n % cols) * SLOT_W,
            g.y + (n / cols) * SLOT_H,
            SLOT_W,
            SLOT_H,
        );
        Region::new(cells, self.grid.cell)
    }
}

/// Which tab of its page `item` goes in besides All.
fn tab_of(content: &Content, item: ItemId) -> u8 {
    let def = content.items.get(item);
    if content.in_pantry(item) {
        let tagged = |id: &&str| def.tags.iter().any(|&t| content.tags.name(t) == *id);
        let named = PANTRY_TABS.iter().position(tagged);
        return named.and_then(|n| u8::try_from(n).ok()).unwrap_or(3);
    }
    // Work clothes are used at work, as tools are.
    if def.tool.is_some() || wardrobe::is_for_work(content, item) {
        2
    } else if def.equip.is_some() {
        3
    } else {
        1
    }
}

/// What an answer about a [`Held`] is kept under: its slot, and which of its units.
pub(super) type What = (SlotId, Holding, Pick, Option<Way>);

/// One thing the bank holds: its item, quality, best quality, rarity, count and
/// lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Held {
    /// Of a tray of plain copies the best of them, which a command for one takes.
    pub(super) holding: Holding,
    /// The item and rarity of a tray of plain copies.
    pub(super) copies: Option<StackKey>,
    /// Whether one more of the best of them is in use, in a slot of its own.
    pub(super) apart: bool,
    /// What of a stack it is: all of it, or one quality band.
    pub(super) pick: Pick,
    /// Which of its units are meant instead, while the player selects by quality.
    pub(super) cut: Option<Way>,
    pub(super) item: ItemId,
    pub(super) ql: Ql,
    pub(super) best: Ql,
    /// The best quality a single thing of it had, 0 of a stack: one better than those
    /// the player has seen is new.
    pub(super) top: Ql,
    pub(super) rarity: Rarity,
    pub(super) count: u64,
    pub(super) locked: bool,
    /// How many bundles its units are in, if it is a slot of bundles.
    pub(super) bundles: Option<u64>,
}

impl Held {
    /// Which slot it is.
    pub(super) fn id(&self) -> SlotId {
        SlotId {
            holding: self.sells(),
            packed: self.bundles.is_some(),
        }
    }

    /// What an answer about it is kept under.
    pub(super) fn what(&self) -> What {
        (self.id(), self.holding, self.pick, self.cut)
    }

    /// Which of its units it is of.
    fn way(&self) -> Way {
        self.cut.unwrap_or_else(|| self.pick.into())
    }

    /// Its units of the qualities `way` takes, if there are any. A thing by itself
    /// goes by the best it had, for it can be mended, and bundles by the quality they show.
    pub(super) fn cut(self, sim: &Sim, way: Way) -> Option<Held> {
        let lot = match self.sells() {
            Holding::Stack(key) if self.bundles.is_none() => match sim.world.bank.stack(key) {
                Some(stack) => {
                    let mut all = Lot::default();
                    for lot in stack.lots_of(way) {
                        all.put(*lot);
                    }
                    all
                }
                None => self.alike(sim)?.lot(sim, (key, self.apart), way),
            },
            Holding::Stack(_) => return way.holds(self.ql).then_some(self),
            Holding::Instance(_) => return way.holds(self.best).then_some(self),
        };
        (lot.count > 0).then(|| Held {
            cut: Some(way),
            ql: lot.ql(),
            best: lot.ql(),
            count: lot.count,
            ..self
        })
    }

    /// What a sale or a bundle is made of.
    pub(super) fn sells(&self) -> Holding {
        self.copies.map_or(self.holding, Holding::Stack)
    }

    /// Whether it is used now. Of plain copies the one in use has a slot of its own: one
    /// as good in the tray is not it.
    pub(super) fn used(&self, in_use: &InUse<'_>) -> bool {
        self.used_by(|what| in_use.uses(what))
    }

    /// [`Held::used`] by one who knows what `uses` a thing.
    fn used_by(&self, uses: impl FnOnce(Holding) -> bool) -> bool {
        self.bundles.is_none() && self.copies.is_none() && uses(self.holding)
    }

    /// What it comes to, if it is a tray of plain copies.
    fn alike(&self, sim: &Sim) -> Option<Rc<Alike>> {
        alike::of(sim, self.copies?, self.apart)
    }

    /// What those shown of it bring, if it is a tray of plain copies.
    fn sums(&self, sim: &Sim) -> Option<Rc<Sums>> {
        let alike = self.alike(sim)?;
        Some(alike.sums(sim, self.copies?, self.way()))
    }

    /// Its units by quality group, the worst first; of one thing itself.
    fn lots(&self, sim: &Sim) -> Vec<(Band, Lot)> {
        if self.copies.is_some() {
            let alike = self.alike(sim);
            let groups = alike.iter().flat_map(|alike| &alike.groups);
            return groups.map(|group| (group.band, group.lot)).collect();
        }
        match self.holding {
            Holding::Stack(key) => {
                let stack = sim.world.bank.stack(key).into_iter();
                stack.flat_map(rules::state::Stack::bands).collect()
            }
            Holding::Instance(_) => vec![(self.ql.band(), Lot::of(1, self.ql))],
        }
    }

    /// Its units of `band`.
    fn band(&self, sim: &Sim, band: Band) -> Lot {
        let mut all = Lot::default();
        for (_, lot) in self.lots(sim).into_iter().filter(|(own, _)| *own == band) {
            all.put(lot);
        }
        all
    }

    /// The bundles it is.
    fn packed(&self) -> Option<StackKey> {
        match self.holding {
            Holding::Stack(key) => self.bundles.map(|_| key),
            Holding::Instance(_) => None,
        }
    }

    /// Whether some of it, or all, sells only in bundles.
    pub(super) fn some_bundles(&self, sim: &Sim) -> bool {
        if let Some(sums) = self.sums(sim) {
            return bank_cmd::sold(&sim.content, self.item) && sums.loose > 0;
        }
        bank_cmd::sold(&sim.content, self.item)
            && match self.sells() {
                Holding::Stack(key) => {
                    self.bundles.is_none() && bank_cmd::loose_of(sim, key, self.way()) > 0
                }
                Holding::Instance(_) => self.only_bundles(sim),
            }
    }

    /// What bundles can be made of it.
    fn offer(&self, sim: &Sim) -> Option<Rc<bundle::Offer>> {
        if let Some(sums) = self.sums(sim) {
            return sums.offer.clone();
        }
        bundle::offer_of(sim, self.sells(), self.way()).map(Rc::new)
    }

    /// The sale of all of it: of a single thing with those that go with it.
    pub(super) fn sale_of_all(&self, sim: &Sim) -> Sale {
        let Holding::Instance(id) = self.sells() else {
            return self.sale(sim, u64::MAX);
        };
        alike::sale_with(sim, id)
    }

    /// The sale of up to `n` of it, those that go first: only of what sells one by
    /// one, not of what sells only in bundles. Of bundles, `n` of those.
    pub(super) fn sale(&self, sim: &Sim, n: u64) -> Sale {
        if let Some(key) = self.packed() {
            let [one, all] = alike::packed_sales(sim, key, mods::prices(&sim.content, &sim.world));
            return match n {
                1 => one,
                n if n >= alike::packed(sim, key).bundles => all,
                n => bundle::sale(sim, key, n),
            };
        }
        if let Some(sums) = self.sums(sim).filter(|_| n == 1 || n >= self.count) {
            return if n == 1 { sums.one } else { sums.all };
        }
        let kind = (self.item, self.rarity);
        match self.sells() {
            Holding::Stack(key) => bank_cmd::sale_of(sim, key, self.way(), n),
            Holding::Instance(_) if trade::cheap(&sim.content, kind, self.ql) => Sale::default(),
            Holding::Instance(id) => Sale {
                count: 1,
                pays: bank_cmd::sale_of_singles(sim, &[(id, 1)]),
            },
        }
    }

    /// Whether it sells only in bundles, all of it.
    pub(super) fn only_bundles(&self, sim: &Sim) -> bool {
        bank_cmd::sold(&sim.content, self.item) && self.count > 0 && self.sale(sim, 1).count == 0
    }

    /// What all of it is worth at `better` times the price, in bundles or not.
    pub(super) fn worth(&self, sim: &Sim, better: Mult) -> Worth {
        if let Some(key) = self.packed() {
            return Worth::of(alike::packed_sales(sim, key, better)[1].pays);
        }
        if let Some((alike, key)) = self.alike(sim).zip(self.copies) {
            return alike.worth(sim, (key, self.apart), better);
        }
        let lots = self.lots(sim).into_iter().map(|(_, lot)| lot);
        Goods::new(&sim.content, (self.item, self.rarity), better, lots).worth()
    }

    /// Its units of `band` by themselves, if it is a stack or a tray of copies that
    /// has some and others besides.
    fn only(self, sim: &Sim, band: Band) -> Option<Held> {
        let Holding::Stack(_) = self.sells() else {
            return None;
        };
        let lot = self.band(sim, band);
        let alike = self.alike(sim);
        let mut groups = alike.iter().flat_map(|alike| &alike.groups);
        let own = groups.find(|group| group.band == band);
        let own = own.map(|group| Holding::Instance(group.best));
        let some = lot.count > 0 && lot.count < self.count;
        some.then(|| Held {
            holding: own.unwrap_or(self.holding),
            pick: Pick::Only(band),
            ql: lot.ql(),
            best: lot.ql(),
            count: lot.count,
            ..self
        })
    }

    /// What it lies by in the order of quality: its best unit and then its average, or
    /// with the worst first its worst.
    fn rank(&self, sim: &Sim, worst: bool) -> Rank {
        let ends = match (self.sells(), self.bundles) {
            (Holding::Stack(key), None) => match sim.world.bank.stack(key) {
                Some(stack) => stack.lots().first().map(|low| (low.ql(), stack.best())),
                None => self.alike(sim).and_then(|alike| {
                    let (low, top) = (alike.groups.first()?, alike.groups.last()?);
                    Some((low.least, top.most))
                }),
            },
            _ => None,
        };
        let (low, top) = ends.unwrap_or((self.ql, self.ql));
        let first = if worst { low } else { top };
        Rank::Much(u64::from(first.0) << 32 | u64::from(self.ql.0))
    }

    /// The quality of the best unit shown.
    fn best_unit(&self, sim: &Sim) -> Ql {
        if self.bundles.is_some() {
            return self.best;
        }
        let held = &sim.world.bank;
        match (self.holding, self.pick) {
            (Holding::Stack(key), Pick::Only(band)) => {
                held.stack(key).map_or(self.ql, |s| s.best_of(band))
            }
            (Holding::Stack(key), _) => held.peek(key, 1, Pick::Best),
            (Holding::Instance(id), _) => held.instances.get(&id).map_or(self.ql, |i| i.ql),
        }
    }

    /// It, or of the slot picked the band the player picked.
    fn shown(self, sim: &Sim, ui: &BankUi) -> Held {
        let band = ui
            .band
            .filter(|_| ui.slot() == Some(self.id()) && self.bundles.is_none());
        band.and_then(|b| self.only(sim, b)).unwrap_or(self)
    }
}

/// The trays of the plain copies of `item` and `rarity`: what is in use of them, then
/// the others together.
fn trays(sim: &Sim, in_use: &InUse<'_>, key: StackKey) -> [Option<Held>; 2] {
    let one = |id, ql, count| Held {
        holding: Holding::Instance(id),
        copies: None,
        apart: false,
        pick: Pick::Worst,
        cut: None,
        item: key.item,
        ql,
        best: ql,
        top: ql,
        rarity: key.rarity,
        count,
        locked: false,
        bundles: None,
    };
    let copies = sim.world.bank.instances.copies_of(key.item, key.rarity);
    let best = copies.and_then(|all| all.last_key_value());
    // The game uses the best.
    let used = best.filter(|&(&id, _)| in_use.uses(Holding::Instance(id)));
    let alike = alike::of(sim, key, used.is_some());
    let all = alike.as_ref().map_or_default(|alike| alike.all());
    let best = alike.and_then(|alike| alike.groups.last().map(|group| (group.best, group.most)));
    let others = best.map(|(id, top)| Held {
        copies: Some(key),
        apart: used.is_some(),
        top,
        ..one(id, all.ql(), all.count)
    });
    [used.map(|(&id, own)| one(id, own.thing.ql, 1)), others]
}

/// What `holding`, of an item and rarity, is seen as: single things go by those, as
/// stacks do, since their numbers change.
fn seen_as(holding: Holding, (item, rarity): (ItemId, Rarity)) -> Holding {
    match holding {
        Holding::Stack(_) => holding,
        Holding::Instance(_) => Holding::Stack(StackKey {
            rarity,
            ..StackKey::common(item)
        }),
    }
}

/// Everything `sim`'s bank or `pantry` holds, by item: stacks, then a tray of the plain
/// copies of each rarity, then what lies by itself.
pub(super) fn held(sim: &Sim, pantry: bool, in_use: &InUse<'_>) -> Vec<Held> {
    let bank = &sim.world.bank;
    let kinds = bank.instances.copies();
    // What is in use is slow to find: not for what isn't shown.
    let kinds = kinds.filter(|((item, _), _)| sim.content.in_pantry(*item) == pantry);
    let mut all: Vec<Held> = bank
        .stacks
        .iter()
        .map(|(key, s)| Held {
            holding: Holding::Stack(*key),
            copies: None,
            apart: false,
            pick: Pick::Worst,
            cut: None,
            item: key.item,
            ql: s.ql(),
            best: s.ql(),
            top: Ql(0),
            rarity: key.rarity,
            count: s.count,
            locked: s.locked,
            bundles: None,
        })
        .chain(kinds.flat_map(|((item, rarity), _)| {
            let key = StackKey {
                rarity,
                ..StackKey::common(item)
            };
            trays(sim, in_use, key).into_iter().flatten()
        }))
        .chain(bank.instances.own().iter().map(|(id, i)| Held {
            holding: Holding::Instance(*id),
            copies: None,
            apart: false,
            pick: Pick::Worst,
            cut: None,
            item: i.item,
            ql: i.ql,
            best: i.best,
            top: i.best.max(i.ql),
            rarity: i.rarity,
            count: 1,
            locked: i.locked,
            bundles: None,
        }))
        .chain(bank.bundles.keys().map(|key| {
            let packed = alike::packed(sim, *key);
            let all = packed.units;
            Held {
                holding: Holding::Stack(*key),
                copies: None,
                apart: false,
                pick: Pick::Worst,
                cut: None,
                item: key.item,
                ql: all.ql(),
                best: all.ql(),
                top: Ql(0),
                rarity: key.rarity,
                count: all.count,
                // The lock is the stack's.
                locked: bank.stack(*key).is_some_and(|s| s.locked),
                bundles: Some(packed.bundles),
            }
        }))
        .filter(|h| sim.content.in_pantry(h.item) == pantry)
        .collect();
    all.sort_by_key(|h| (h.item, h.id()));
    all
}

/// The places in `all`, the bank or the pantry as the rules keep it, of the slots
/// as they lie; none where they lie so.
fn lie<'a>(ui: &'a BankUi, all: &[Held]) -> Option<&'a [usize]> {
    let sorted = ui.sort.by != Order::Own;
    let order = || ui.laid.order(ui.sort, all.iter().map(Held::id));
    sorted.then(order).flatten()
}

/// Keeps what is picked of `room` picked, whose number may have changed.
fn follow(sim: &Sim, room: &mut BankUi) {
    let Some(slot) = room.slot().filter(|slot| !slot.packed) else {
        room.follow.let_go();
        return;
    };
    let now = match room.follow.look(sim, slot.holding, true) {
        Some(Now::One(id)) => Holding::Instance(id),
        Some(Now::Copies(key, _)) => Holding::Stack(key),
        None => return,
    };
    (room.picked, room.band) = (Some(now), None);
}

/// Before the page is built: lays its slots out in the player's order, if they
/// don't lie so yet. A page that isn't shown is laid out anew when it is.
pub fn settle(sim: &Sim, ui: &mut UiState, text: &Text<'_>) {
    follow(sim, &mut ui.bank);
    bank_hold::settle(sim, &mut ui.bank.hold);
    let shown = ui.page.clone();
    for (page, room) in [
        (PageRef::Bank, &mut ui.bank),
        (PageRef::Pantry, &mut ui.pantry),
    ] {
        if page != shown {
            room.choosing = None;
        } else if let Some(choosing) = &mut room.choosing {
            choosing.settle(sim, &InUse::of(sim), || {
                Sources::of(sim, &ui.almanac.of(&sim.content).index)
            });
        }
        if page != shown || room.sort.by == Order::Own {
            room.laid = Laid::default();
            room.sorting &= page == shown;
            continue;
        }
        let all = kept::of(sim).held(sim, page == PageRef::Pantry, &InUse::of(sim));
        if lie(room, &all).is_some() {
            continue;
        }
        let better = mods::prices(&sim.content, &sim.world);
        let slots: Vec<SlotId> = all.iter().map(Held::id).collect();
        room.laid.lay(room.sort, &slots, |at| {
            let h = &all[at];
            match room.sort.by {
                Order::Name => {
                    Rank::Name(super::item_name(&sim.content, h.item, text).to_lowercase())
                }
                Order::Quality => h.rank(sim, room.sort.back),
                Order::Value if !bank_cmd::sold(&sim.content, h.item) => Rank::Much(0),
                Order::Value => Rank::Much(h.worth(sim, better).0),
                Order::Amount | Order::Own => Rank::Much(h.count),
            }
        });
    }
}

/// Every holding of `sim`'s bank or `pantry`: what a new shell has seen.
pub fn holdings(sim: &Sim, pantry: bool) -> Seen {
    let mut all = Seen::new();
    for h in held(sim, pantry, &InUse::of(sim))
        .iter()
        .filter(|h| h.bundles.is_none())
    {
        saw(&mut all, (seen_as(h.holding, (h.item, h.rarity)), h.top));
    }
    all
}

/// Marks in `seen` that the player knows `what`, a single one up to the quality `top`.
fn saw(seen: &mut Seen, (what, top): (Holding, Ql)) {
    let best = seen.entry(what).or_insert(top);
    *best = top.max(*best);
}

/// What the player's own work made better is no news: `item`, which was the thing `id`, up
/// to `ql`.
pub fn worked(ui: &mut UiState, sim: &Sim, (id, item): (InstanceId, ItemId), ql: Ql) {
    let bank = &sim.world.bank.instances;
    let own = bank.get(&id).map(|held| held.rarity);
    // Counted among those alike by now.
    let copy = |&rarity: &Rarity| {
        let copy = address(item, rarity, ql);
        copy.is_some_and(|copy| bank.contains_key(&copy))
    };
    let rarity = own.or_else(|| RARITIES.into_iter().find(copy));
    if let (Some(rarity), Some(seen)) = (rarity, &mut ui.bank.seen) {
        saw(seen, (seen_as(Holding::Instance(id), (item, rarity)), ql));
    }
}

/// Whether `h` may be sold.
fn sellable(sim: &Sim, h: &Held) -> bool {
    !h.locked
        && bank_cmd::sold(&sim.content, h.item)
        && match h.holding {
            Holding::Instance(id) => !bank_cmd::in_use(&sim.world, id),
            Holding::Stack(_) => true,
        }
}

/// Every rarity, commonest first.
pub(super) const RARITIES: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Supreme,
    Rarity::Fantastic,
];

/// Where each quality band starts, in whole points ([`ql_band`]).
pub const BANDS_FROM: [u32; 6] = [0, 20, 40, 60, 80, 95];

/// The rarity's place, 0 common to 3 fantastic.
fn rarity_rank(r: Rarity) -> u8 {
    match r {
        Rarity::Common => 0,
        Rarity::Rare => 1,
        Rarity::Supreme => 2,
        Rarity::Fantastic => 3,
    }
}

/// The name of each rarity, commonest first.
pub fn rarity_names(text: &Text<'_>) -> [String; 4] {
    RARITIES.map(|r| text.get(rarity_key(r)))
}

/// The rarity's text key.
// check-text: not player text, text keys
fn rarity_key(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "bank.rarity.common",
        Rarity::Rare => "bank.rarity.rare",
        Rarity::Supreme => "bank.rarity.masterwork",
        Rarity::Fantastic => "bank.rarity.fabled",
    }
}

/// The tabs the bank or the `pantry` shows, by their places in [`tabs`]: a
/// kind the game has no item of yet gets none.
fn shown_tabs(content: &Content, pantry: bool) -> Vec<u8> {
    let mut shown: BTreeSet<u8> = BTreeSet::from([0]);
    for (item, _) in content.items.iter() {
        if shown.len() == tabs(pantry).len() {
            // cut: it ends once every tab is found.
            break;
        }
        if content.in_pantry(item) == pantry {
            shown.insert(tab_of(content, item));
        }
    }
    shown.into_iter().collect()
}

/// The text key of a kind of item, by its tab ([`tab_of`]).
// check-text: not player text, text keys
fn kind_key(content: &Content, item: ItemId) -> &'static str {
    match (content.in_pantry(item), tab_of(content, item)) {
        (false, 2) if wardrobe::is_for_work(content, item) => "bank.kind.clothes",
        (false, 2) => "bank.kind.tool",
        (false, 3) => "bank.kind.gear",
        (true, 1) => "bank.kind.dish",
        (true, 2) => "bank.kind.drink",
        (true, 4) => "bank.kind.corpse",
        (true, _) => "bank.kind.ingredient",
        _ => "bank.kind.material",
    }
}

/// The text key of a detail button or menu row; Lock's says which way.
// check-text: not player text, text keys
fn do_key(what: Do, locked: bool, auto_eat: bool) -> &'static str {
    match what {
        Do::Eat => "bank.eat",
        Do::AutoEat if auto_eat => "bank.auto_eat_off",
        Do::AutoEat => "bank.auto_eat_on",
        Do::SellOne => "bank.sell_one",
        Do::SellAll => "bank.sell_all",
        Do::SellBelow => "bank.sell_below",
        Do::Lock if locked => "bank.unlock",
        Do::Lock => "bank.lock",
        Do::Upgrade => "bank.upgrade",
        Do::Better => "bank.better",
        Do::Wear => "bank.wear",
        Do::Use => "find.use",
        Do::Source => "away.go",
        Do::Drink => "bank.drink",
        Do::Raise => "bank.raise",
        Do::Pick => "bank.use_tool",
        Do::Bundle => "bank.bundle",
        Do::SellSome => "bank.sell_some",
        Do::BreakUp => "bank.break_up",
    }
}

/// The command `what` asks for of `slot`, if it is one.
pub fn command(what: Do, slot: &SlotView) -> Option<Command> {
    let holding = slot.holding;
    let packed = slot.bundles.is_some();
    let sell = |count| match (slot.sells(), slot.band) {
        (Holding::Stack(key), _) if packed => BankCmd::SellBundles { key, count },
        (Holding::Stack(key), Some(band)) => BankCmd::SellOf {
            key,
            pick: Pick::Only(band),
            count,
        },
        (what, _) => BankCmd::Sell { what, count },
    };
    let bank = match what {
        Do::Eat => {
            let food = match holding {
                Holding::Stack(key) => key,
                // Food stacks: the rules refuse a stack that isn't there.
                Holding::Instance(_) => StackKey::common(slot.item_id),
            };
            return Some(Command::Body(match slot.band {
                Some(band) => BodyCmd::EatOf {
                    food,
                    pick: Pick::Only(band),
                },
                None => BodyCmd::Eat { food },
            }));
        }
        Do::AutoEat => {
            return Some(Command::Body(BodyCmd::AutoEat {
                item: slot.item_id,
                on: slot.auto_eat == Some(false),
            }));
        }
        Do::BreakUp if slot.bundles == Some(1) => {
            let Holding::Stack(key) = holding else {
                return None;
            };
            BankCmd::BreakUp { key, count: 1 }
        }
        // The last three ask how many.
        Do::Upgrade
        | Do::Better
        | Do::Use
        | Do::Source
        | Do::Pick
        | Do::Bundle
        | Do::SellSome
        | Do::BreakUp => return None,
        Do::Drink => {
            let Holding::Stack(key) = holding else {
                return None;
            };
            return Some(Command::Draught(DraughtCmd::Drink(key)));
        }
        Do::Raise => {
            let Holding::Instance(id) = holding else {
                return None;
            };
            return Some(Command::Rare(RareCmd::Raise(id)));
        }
        Do::Wear => {
            let Holding::Instance(id) = holding else {
                return None;
            };
            return Some(Command::Gear(GearCmd::Wear(id)));
        }
        Do::SellOne => sell(1),
        Do::SellAll => sell(u64::MAX),
        Do::SellBelow => BankCmd::SellBelow {
            item: Some(slot.item_id),
            below: Ql(slot.best_raw),
        },
        Do::Lock => BankCmd::Lock {
            what: holding,
            on: !slot.has(SlotMark::Locked),
        },
    };
    Some(Command::Bank(bank))
}

/// The bank of `sim`'s world as the player looks at it, or on its page the
/// pantry, laid out by `layout`.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt, layout: &BankLayout) -> BankView {
    if ui.page != PageRef::Pantry && ui.bank.hold.open {
        bank_hold::build(sim, ui, text, fmt, layout)
    } else {
        kept_view(sim, ui, text, fmt, layout)
    }
}

/// [`build`] of what the bank or the pantry itself keeps.
fn kept_view(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt, layout: &BankLayout) -> BankView {
    let content = &sim.content;
    let bank_ui = ui.room();
    let pantry = ui.page == PageRef::Pantry;
    let tabs = shown_tabs(content, pantry);
    // The tab picked is a place among those shown; its kind is in `tabs`.
    let tab = ui.tab().min(u8::try_from(tabs.len() - 1).unwrap_or(0));
    let kind = tabs[usize::from(tab)];
    let query = bank_ui.search.query.to_lowercase();
    let name_of = |item: ItemId| text.get(&format!("item.{}", content.items.get(item).id));
    let in_use = InUse::of(sim);
    let own = kept::of(sim);
    let all = &*own.held(sim, pantry, &in_use);
    let total = value(sim, (&own, pantry), all);
    let lie = lie(bank_ui, all);
    let choosing = bank_ui.choosing.as_ref();
    // What of each is shown, while the player selects and cuts it down.
    let parts = choosing.map(|choosing| choosing.parts(sim, all));
    let part = |n: usize| match &parts {
        Some(parts) => parts[n],
        None => Some(all[n]),
    };
    let in_tab = |item| kind == 0 || tab_of(content, item) == kind;
    let kept: Vec<Held> = (0..all.len())
        .filter_map(|n| part(lie.map_or(n, |lie| lie[n])))
        .filter(|h| {
            in_tab(h.item) && (query.is_empty() || name_of(h.item).to_lowercase().contains(&query))
        })
        .collect();
    // A mark on everything marks nothing, whatever the tab and search keep.
    let seen = bank_ui.seen.as_ref();
    let new = all.iter().filter(|h| is_new(seen, h)).count();
    let marks_new = new * 2 <= all.len();
    let whole_slot = |h: &Held| {
        let mut slot = if choosing.is_some() {
            // Its sheet and its menu are put away.
            slot_view(sim, ui, h, text, fmt)
        } else {
            full_slot((sim, &own), ui, h, text, fmt)
        };
        if h.used_by(|what| own.uses(&in_use, what)) {
            slot.marks.push(SlotMark::InUse);
        }
        slot.marks
            .retain(|&mark| marks_new || mark != SlotMark::New);
        if let Some(choosing) = choosing {
            slot.marks.retain(|&mark| mark != SlotMark::New);
            slot.marks.extend(choosing.mark(sim, &in_use, h));
        }
        slot
    };
    // Only what is in sight, as the shell's scroll bar will have it.
    let (cols, rows) = (usize::from(layout.cols()), usize::from(layout.rows()));
    let window = ScrollView::new(ui.scroll(), rows, kept.len().div_ceil(cols));
    let first = usize::from(window.first) * cols;
    // cut: the grid scrolls.
    let sight = kept.iter().skip(first).take(rows * cols);
    let slots: Vec<SlotView> = sight.map(&whole_slot).collect();
    let find = |slot: Option<SlotId>| all.iter().find(|h| Some(h.id()) == slot);
    let (picked, open) = (
        find(bank_ui.slot()).map(&whole_slot),
        find(bank_ui.menu).map(&whole_slot),
    );
    let parts = parts.as_deref().unwrap_or_default();
    let some = (all.as_slice(), parts, &kept[..]);
    let of = (sim, ui, &in_use);
    let select = choosing.map(|own| SelectView::build(of, own, some, (in_tab, pantry), text));
    let (detail, menu) = detail_and_menu((sim, &own, &in_use), ui, all, &kept, text, fmt);
    let ctx = text.ctx();
    let used = (!pantry).then(|| (sim.world.bank.used(content), sim.world.bank.room(content)));
    // The free slots come after all that lies there.
    let free = u16::try_from(all.len()).unwrap_or(u16::MAX);
    let shut = free.saturating_add(sim.world.bank.free(content));
    let filters = choosing.is_some_and(Choosing::filters);
    let empty = empty_key(pantry && all.is_empty(), query.is_empty(), filters);
    BankView {
        search: search_words(bank_ui, pantry, text),
        searching: bank_ui.search.typing.is_some(),
        search_clear: bank_ui.search.mark(|| text.get("modal.close")),
        sort: SortView::build(bank_ui.sort, bank_ui.sorting, text),
        show: ui.says.button(text),
        says: ui.says,
        tabs: tab_views(&tabs, pantry, text),
        tab,
        slots,
        first: u16::try_from(first).unwrap_or(u16::MAX),
        count: u16::try_from(kept.len()).unwrap_or(u16::MAX),
        picked,
        open,
        cols: layout.cols(),
        rows: layout.rows(),
        pantry,
        used,
        shut,
        used_text: used_text(used, all.len(), text),
        value: ctx.text_with("bank.value", &[("coins", &fmt.coins(total))]),
        worth: total,
        whole: tab == 0 && query.is_empty(),
        empty: kept.is_empty().then(|| text.get(empty)),
        select_button: bank_select::button(choosing.is_some(), text),
        select,
        hold_button: bank_hold::button(sim, text).filter(|_| !pantry && choosing.is_none()),
        hold: None,
        ledger: ledger(sim, (pantry, &tabs), (all, total), text, fmt),
        detail,
        menu,
        ask: SaleWords::new(text),
    }
}

/// What all of `all`, the bank or the pantry, that may be sold would bring, in copper
/// coins.
fn value(sim: &Sim, (own, pantry): (&Kept, bool), all: &[Held]) -> u64 {
    let worths = own.worths(sim, pantry);
    let sells = all.iter().zip(worths.iter());
    let worth = sells.filter(|(h, _)| sellable(sim, h)).map(|(_, w)| w.0);
    Worth(worth.fold(0, u64::saturating_add)).copper().0
}

/// The words in the search box.
fn search_words(ui: &BankUi, pantry: bool, text: &Text<'_>) -> String {
    let hint = ["bank.search_hint", "pantry.search_hint"][usize::from(pantry)];
    ui.search.words(|| text.get(hint))
}

/// The tabs `shown`, by their places among all.
fn tab_views(shown: &[u8], pantry: bool, text: &Text<'_>) -> Vec<BankTab> {
    let ids = shown.iter().map(|&tab| tabs(pantry)[usize::from(tab)]);
    let views = ids.map(|id| BankTab {
        id: id.to_owned(),
        label: text.get(&format!("bank.tab.{id}")),
    });
    views.collect()
}

/// How many slots are `used` and there are, or how much a pantry with `all` holds.
fn used_text(used: Option<(u16, u16)>, all: usize, text: &Text<'_>) -> String {
    let ctx = text.ctx();
    match used {
        Some((used, slots)) => ctx.text_with("bank.used", &[("used", &used), ("slots", &slots)]),
        None => ctx.text_with("pantry.used", &[("count", &all)]),
    }
}

impl SaleWords {
    /// The words in the player's language.
    fn new(text: &Text<'_>) -> SaleWords {
        SaleWords {
            yes: text.get("bank.sell_yes"),
            no: text.get("bank.sell_no"),
            eat: text.get("bank.eat_title"),
            eat_yes: text.get("bank.eat"),
            eat_no: text.get("bank.eat_no"),
            bundles: ["bundle.make", "bundle.sell", "bundle.break_up"].map(|key| text.get(key)),
        }
    }
}

/// What stands where no slot is: a pantry with `nothing` in it, a tab with
/// nothing on it, a search (`all` when there is none) that finds nothing, or `filters`
/// that keep nothing.
fn empty_key(nothing: bool, all: bool, filters: bool) -> &'static str {
    match (nothing, all) {
        (true, _) => "pantry.empty",
        _ if filters => "bank.select.none",
        (_, true) => "bank.empty",
        _ => "bank.no_match",
    }
}

/// The whole bank or `pantry`, whose tabs are `shown`, `all` of it, worth
/// `total`, in a few lines.
fn ledger(
    sim: &Sim,
    (pantry, shown): (bool, &[u8]),
    (all, total): (&[Held], u64),
    text: &Text<'_>,
    fmt: &Fmt,
) -> LedgerView {
    let mut counts = vec![0_usize; tabs(pantry).len()];
    for h in all {
        counts[usize::from(tab_of(&sim.content, h.item))] += 1;
    }
    let kinds = shown.iter().filter(|&&tab| tab != 0).map(|&tab| {
        let id = tabs(pantry)[usize::from(tab)];
        let count = counts[usize::from(tab)];
        Fact::new(text.get(&format!("bank.tab.{id}")), count.to_string())
    });
    let mut facts: Vec<Fact> = kinds.collect();
    facts.push(if pantry {
        Fact::new(text.get("pantry.space"), text.get("pantry.no_limit"))
    } else {
        let free = sim.world.bank.free(&sim.content);
        Fact::new(text.get("bank.fact.free"), free.to_string())
    });
    let worth = text.get("bank.fact.worth");
    facts.push(Fact::price(worth, fmt.coins(total), total));
    // check-text: not a data name, text keys and an icon's id
    let (icon, name, about) = if pantry {
        ("page.pantry", "pantry.ledger", "pantry.ledger.about")
    } else {
        ("page.bank", "bank.ledger", "bank.ledger.about")
    };
    LedgerView {
        icon: IconRef::new(icon.to_owned()),
        name: text.get(name),
        about: text.get(about),
        facts,
        marks_name: text.get("bank.key.quality"),
        marks: BANDS_FROM.iter().map(ToString::to_string).collect(),
        used_name: text.get("bank.key.used"),
        rims_name: text.get("bank.key.rarity"),
        rims: rarity_names(text).to_vec(),
    }
}

/// Whether `h` came in since what the player has `seen`: of a single thing its kind, its
/// rarity, or one better than all before. No bundles, which the player made.
fn is_new(seen: Option<&Seen>, h: &Held) -> bool {
    let own = seen_as(h.holding, (h.item, h.rarity));
    let news = |seen: &Seen| seen.get(&own).is_none_or(|&best| best < h.top);
    h.bundles.is_none() && seen.is_some_and(news)
}

/// Whether `h` is the slot picked, or the one whose menu is open.
fn picks(ui: &BankUi, h: &Held) -> bool {
    let slot = Some(h.id());
    h.bundles.is_none() && (ui.slot() == slot || ui.menu == slot)
}

/// The slot of `h` with what can be done with it; of the one picked, with the
/// band the player picked.
fn full_slot(
    (sim, own): (&Sim, &Kept),
    ui: &UiState,
    h: &Held,
    text: &Text<'_>,
    fmt: &Fmt,
) -> SlotView {
    let shown = h.shown(sim, ui.room());
    SlotView {
        holding: shown.holding,
        ask: ask((sim, own), &shown, text, fmt),
        best_raw: shown.best.0,
        band: match shown.pick {
            Pick::Only(band) => Some(band),
            _ => None,
        },
        auto_eat: auto_eat(sim, h.item),
        eat_ask: eat_ask(sim, h, text, fmt),
        sure: draughts::sure(sim, (h.item, h.holding), text, fmt),
        pick: own
            .other(sim, h.holding)
            .map(|(kind, item)| tool_pick::for_all(sim, kind, item)),
        better: rough::Offer::of(sim, h.item).and_then(|offer| offer.way(sim)),
        source: sure_source(sim, h.item).map(|place| super::workbench::visit(&place)),
        // Worked out for the slots that can be pressed, not for all in sight.
        to_bundle: if picks(ui.room(), h) {
            let most = shown.offer(sim).map_or(0, |offer| offer.most());
            u32::try_from(most).unwrap_or(u32::MAX)
        } else {
            0
        },
        // As its sheet's buttons, which are the band's too.
        does: Do::of((sim, own), &shown),
        ..slot_view(sim, ui, h, text, fmt)
    }
}

/// How many bundles of `key` there are and what is in each, if that is one number
/// and there is room for both (`3 × 125`).
fn packed_count(sim: &Sim, key: StackKey, fmt: &Fmt) -> String {
    let bank = &sim.world.bank;
    let (bundles, _) = bank.bundled(key);
    let count = bundles::many(fmt, bundles);
    let piles = bank.bundles.get(&key).map_or(&[][..], Vec::as_slice);
    match piles {
        [pile] if bundles < 100 => format!("{count}\u{d7}{}", bundles::many(fmt, pile.size)),
        _ => count,
    }
}

/// The slot of `h`.
pub(super) fn slot_view(sim: &Sim, ui: &UiState, h: &Held, text: &Text<'_>, fmt: &Fmt) -> SlotView {
    let content = &sim.content;
    let bank_ui = ui.room();
    let def = content.items.get(h.item);
    SlotView {
        holding: h.holding,
        copies: h.copies,
        item: def.id.clone(),
        name: super::item_name(content, h.item, text),
        item_id: h.item,
        pick: None,
        better: None,
        source: None,
        icon: IconRef::new(def.icon.clone()),
        bundles: h.bundles.map(|n| u32::try_from(n).unwrap_or(u32::MAX)),
        count: match h.holding {
            Holding::Stack(key) if h.bundles.is_some() => packed_count(sim, key, fmt),
            Holding::Instance(_) if h.count == 1 => String::new(),
            _ => fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX)),
        },
        ql: fmt.ql(h.ql.0),
        ql_raw: h.ql.0,
        best_raw: h.best.0,
        top_raw: h.top.0,
        band: None,
        ql_band: ql_band(h.ql.0),
        rarity: rarity_rank(h.rarity),
        marks: [
            (SlotMark::Locked, h.locked),
            (SlotMark::New, is_new(bank_ui.seen.as_ref(), h)),
            (SlotMark::Selected, bank_ui.slot() == Some(h.id())),
        ]
        .into_iter()
        .filter_map(|(mark, on)| on.then_some(mark))
        .collect(),
        ask: None,
        auto_eat: None,
        eat_ask: None,
        sure: None,
        to_bundle: 0,
        does: Vec::new(),
    }
}

/// Whether the character eats `item` by itself; none for what is no food.
fn auto_eat(sim: &Sim, item: ItemId) -> Option<bool> {
    let food = sim.content.items.get(item).food.is_some();
    food.then(|| sim.world.body.auto_eat.contains(&item))
}

/// What to ask before `h` is eaten, if it should be: a new meal takes the
/// place of the one there is.
fn eat_ask(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    sim.content.items.get(h.item).food.as_ref()?;
    let Holding::Stack(food) = h.holding else {
        return None;
    };
    asks::loss(sim, &Command::Body(BodyCmd::Eat { food }))?;
    let meal = sim.world.body.meal.as_ref()?;
    let now = &sim.content.items.get(meal.item).id;
    let now = text.get(&format!("item.{now}"));
    let left = fmt.duration_steps(u64::from(meal.left.remaining()));
    let words = text.ctx();
    Some(words.text_with("bank.eat_question", &[("item", &now), ("left", &left)]))
}

/// What selling one of `h`, and what selling all of it, loses.
pub(super) fn losses(sim: &Sim, h: &Held) -> [Option<Loss>; 2] {
    // The commands of "Sell one" and "Sell all", as [`command`] has them.
    [1, u64::MAX].map(|count| {
        let sell = match (h.sells(), h.pick) {
            (Holding::Stack(key), _) if h.bundles.is_some() => BankCmd::SellBundles { key, count },
            (Holding::Stack(key), pick @ Pick::Only(_)) => BankCmd::SellOf { key, pick, count },
            (what, _) => BankCmd::Sell { what, count },
        };
        asks::loss(sim, &Command::Bank(sell))
    })
}

/// What to ask before `h` is sold, if it should be: selling can't be
/// undone, and a rare find or the only tool of its kind is a real loss.
fn ask((sim, own): (&Sim, &Kept), h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<SaleAsk> {
    let content = &sim.content;
    let def = content.items.get(h.item);
    let losses = own.losses(sim, h);
    let asks = losses.map(|loss| loss.is_some());
    let loss = losses.into_iter().flatten().next()?;
    let sales = own.sales(sim, h);
    let copper = sales.map(|sale| sale.pays.0);
    let ctx = text.ctx();
    let titles = if let Some(bundles) = h.bundles {
        let count = bundles::many(fmt, bundles);
        let all = ctx.text_with("bank.sell_title_bundles", &[("count", &count)]);
        let one = text.get("bank.sell_title_bundle");
        [one.clone(), if bundles > 1 { all } else { one }]
    } else if sales[1].count > 1 {
        let count = bundles::many(fmt, sales[1].count);
        let all = ctx.text_with("bank.sell_title_all", &[("count", &count)]);
        [text.get("bank.sell_title_one"), all]
    } else {
        ["bank.sell_title"; 2].map(|key| text.get(key))
    };
    let sale = |question| SaleAsk {
        asks,
        titles,
        question,
        copper,
    };
    if loss != Loss::Rare {
        let item = super::item_in_line(content, h.item, text);
        // Of a stack at home or of a ware its best unit is in use.
        let ql = fmt.ql(h.best_unit(sim).0);
        // check-text: not player text, text keys
        let key = if loss == Loss::LastTool {
            "bank.sell_last"
        } else {
            "bank.sell_best"
        };
        return Some(sale(ctx.text_with(key, &[("item", &item), ("ql", &ql)])));
    }
    let item = text.get(&format!("item.{}", def.id));
    let rarity = text.get(rarity_key(h.rarity)).to_lowercase();
    let ql = fmt.ql(h.ql.0);
    let question = ctx.text_with(
        "bank.sell_question",
        &[("item", &item), ("rarity", &rarity), ("ql", &ql)],
    );
    Some(sale(question))
}

/// The picked slot's detail and the open item menu.
fn detail_and_menu(
    (sim, own, in_use): (&Sim, &Kept, &InUse<'_>),
    ui: &UiState,
    all: &[Held],
    kept: &[Held],
    text: &Text<'_>,
    fmt: &Fmt,
) -> (Option<ItemDetailView>, Option<BankMenuView>) {
    let bank_ui = ui.room();
    let detail = bank_ui
        .slot()
        .and_then(|slot| all.iter().find(|h| h.id() == slot))
        .filter(|h| !sold_out(sim, h, bank_ui.band))
        .map(|h| detail((sim, own, in_use), h, all, bank_ui, text, fmt));
    let menu = bank_ui.menu.and_then(|slot| {
        let at = kept.iter().position(|h| h.id() == slot)?;
        let h = kept.get(at)?;
        Some(BankMenuView {
            slot: u16::try_from(at).unwrap_or(u16::MAX),
            name: text.get(&format!("item.{}", sim.content.items.get(h.item).id)),
            close: text.get("modal.close"),
            rows: buttons((sim, own, in_use), &h.shown(sim, bank_ui), all, text),
        })
    });
    (detail, menu)
}

/// Whether the `band` picked of `h` has no units left. Its sheet goes then, as
/// a sold slot's does: its buttons would be the whole stack's, under a pointer
/// that is still clicking.
fn sold_out(sim: &Sim, h: &Held, band: Option<Band>) -> bool {
    let (Holding::Stack(_), Some(band)) = (h.sells(), band) else {
        return false;
    };
    h.bundles.is_none() && h.count > 0 && h.band(sim, band).count == 0
}

/// Whether one of `h` rounds down to no coin at all.
fn worthless_alone(sim: &Sim, h: &Held) -> bool {
    h.bundles.is_none() && h.count > 1 && h.sale(sim, 1).pays == Coins(0)
}

/// The buttons of `h`: Sell one, Sell all, Sell lower quality, Lock; for
/// food Eat and Auto-eat.
fn buttons(
    (sim, own, used): (&Sim, &Kept, &InUse<'_>),
    h: &Held,
    all: &[Held],
    text: &Text<'_>,
) -> Vec<ButtonView> {
    let can_sell = sellable(sim, h);
    let by_itself = can_sell && !h.only_bundles(sim);
    // As the rules do: what sells only in bundles stays.
    let below = |o: &Held| match o.sells() {
        Holding::Stack(key) if o.copies.is_some() => {
            // The better one is, the dearer: the best of the lower ones says it.
            let all = sim.world.bank.instances.copies_of(key.item, key.rarity);
            let from = address(key.item, key.rarity, Ql(0));
            let to = address(key.item, key.rarity, h.best.to_hundredth());
            let lower = all.zip(from.zip(to)).and_then(|(all, (from, to))| {
                let best = all.last_key_value().map(|(id, _)| id);
                let there = |id, count| !(o.apart && Some(id) == best && count == 1);
                let mut lower = all.range(from..=to).rev();
                lower.find(|(id, own)| own.thing.ql < h.best && there(*id, own.count))
            });
            lower.is_some_and(|(_, own)| {
                !trade::cheap(&sim.content, (o.item, o.rarity), own.thing.ql)
            })
        }
        Holding::Stack(key) => {
            let stack = sim.world.bank.stack(key);
            let cheap = trade::cheap_ones(&sim.content, (o.item, o.rarity));
            stack.is_some_and(|s| s.count_if(|ql| ql < h.best && !cheap(ql)) > 0)
        }
        Holding::Instance(_) => o.best < h.best && !o.only_bundles(sim),
    };
    let lower = all.iter().any(|o| {
        let plain = o.rarity == Rarity::Common && o.bundles.is_none();
        // As the rules do: what is in use stays.
        let kept = matches!(o.holding, Holding::Instance(_)) && o.used(used);
        plain && o.item == h.item && below(o) && sellable(sim, o) && !kept
    });
    let food = auto_eat(sim, h.item);
    let does = Do::of((sim, own), h);
    let crowd = Do::crowd(&does);
    let offer = does.contains(&Do::Bundle);
    let offer = offer.then(|| h.offer(sim)).flatten();
    let fmt = Fmt::of(text.ctx());
    // What there is too little of says how much there is.
    let to_bundle = |offer: &bundle::Offer| {
        let (key, size) = if crowd {
            ("bank.bundle_short", offer.size)
        } else if offer.most() > 0 {
            ("bank.bundle_of", offer.size)
        } else {
            ("bank.bundle_few", offer.size)
        };
        let words = [
            ("count", &bundles::many(&fmt, size) as _),
            ("held", &bundles::many(&fmt, offer.loose) as _),
        ];
        text.ctx().text_with(key, &words)
    };
    let many = h.bundles.is_some_and(|n| n > 1);
    does.into_iter()
        .map(|what| ButtonView {
            label: match (&offer, what) {
                (Some(offer), Do::Bundle) => to_bundle(offer),
                (_, Do::SellOne) if h.bundles.is_some() => text.get("bank.sell_bundle"),
                (_, Do::Lock) if h.copies.is_some() && h.count > 1 => text.get("bank.lock_one"),
                (_, Do::Source) => {
                    let page = sure_source(sim, h.item);
                    let page = page.map_or_default(|place| super::need::place_name(&place, text));
                    text.ctx().text_with("away.go", &[("page", &page)])
                }
                _ => text.get(do_key(what, h.locked, food == Some(true))),
            },
            enabled: match what {
                Do::SellOne => by_itself && !worthless_alone(sim, h),
                Do::SellAll => by_itself,
                Do::SellSome => by_itself && many,
                Do::Bundle => can_sell && offer.as_ref().is_some_and(|o| o.most() > 0),
                Do::Use => can_sell,
                Do::SellBelow => lower,
                Do::Lock
                | Do::Eat
                | Do::AutoEat
                | Do::Upgrade
                | Do::Better
                | Do::Source
                | Do::Pick
                | Do::BreakUp => true,
                Do::Drink | Do::Raise => !h.locked,
                // Work clothes put themselves on.
                Do::Wear if wardrobe::is_for_work(&sim.content, h.item) => false,
                Do::Wear => {
                    !matches!(h.holding, Holding::Instance(id) if bank_cmd::in_use(&sim.world, id))
                }
            },
            // No sale is the one to press: it can't be undone.
            lit: matches!(
                what,
                Do::Eat | Do::Upgrade | Do::Better | Do::Use | Do::Drink | Do::Bundle
            ),
        })
        .collect()
}

/// Where more of `item` comes from, if it is a sure material.
fn sure_source(sim: &Sim, item: ItemId) -> Option<Place> {
    let sure = rules::rarity::sure::is_sure(&sim.content, item);
    sure.then(|| super::source(sim, &[item])).flatten()
}

/// The units of `h` by quality band, `picked` lit; none when they are all in
/// one.
fn bands(sim: &Sim, h: &Held, picked: Option<Band>, fmt: &Fmt) -> Vec<BandView> {
    let (Holding::Stack(_), None) = (h.sells(), h.bundles) else {
        return Vec::new();
    };
    let mut lots: BTreeMap<Band, Lot> = BTreeMap::new();
    for (band, lot) in h.lots(sim) {
        lots.entry(band).or_default().put(lot);
    }
    let all = lots.into_iter().map(|(band, lot)| BandView {
        band: band.0,
        points: super::picks::band_name(band),
        count: fmt.count(i64::try_from(lot.count).unwrap_or(i64::MAX)),
        lit: picked == Some(band),
    });
    let all: Vec<BandView> = all.collect();
    if all.len() > 1 { all } else { Vec::new() }
}

/// The detail of `whole`, or of the band of it the player picked.
fn detail(
    (sim, own, in_use): (&Sim, &Kept, &InUse<'_>),
    whole: &Held,
    all: &[Held],
    ui: &BankUi,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ItemDetailView {
    let h = &whole.shown(sim, ui);
    let content = &sim.content;
    let def = content.items.get(h.item);
    let ctx = text.ctx();
    let kept = if h.locked {
        Some(text.get("bank.kept_locked"))
    } else if !bank_cmd::sold(content, h.item) {
        Some(text.get("bank.never_sold"))
    } else if !sellable(sim, h) {
        Some(text.get("bank.kept_in_use"))
    } else if h.only_bundles(sim) {
        Some(too_few(sim, h, text, fmt).unwrap_or_else(|| text.get("bank.only_bundles")))
    } else {
        None
    };
    let does = Do::of((sim, own), h);
    let wide = does.iter().position(|what| *what == Do::Bundle);
    let wide = wide.filter(|_| !Do::crowd(&does));
    ItemDetailView {
        name: text.get(&format!("item.{}", def.id)),
        about: if h.bundles.is_some() {
            text.get("bundle.about")
        } else {
            super::rares::does(sim, h.item, h.rarity, text, fmt)
                .unwrap_or_else(|| text.get(&format!("item.{}.about", def.id)))
        },
        packed: h.bundles.is_some(),
        wide: wide.and_then(|n| u8::try_from(n).ok()),
        icon: links::item_icon(sim, h.item),
        rarity: rarity_rank(h.rarity),
        kind: ctx.text_with(
            "bank.kind_line",
            &[
                ("rarity", &text.get(rarity_key(h.rarity))),
                (
                    "kind",
                    &text.get(match h.bundles {
                        Some(1) => "bank.kind.bundle",
                        Some(_) => "bank.kind.bundles",
                        None => kind_key(content, h.item),
                    }),
                ),
            ],
        ),
        ql_label: text.get("bank.fact.quality"),
        ql: fmt.ql(h.ql.0),
        ql_band: ql_band(h.ql.0),
        facts: facts(sim, h, text, fmt),
        bands: bands(sim, whole, ui.band, fmt),
        used: match (h.bundles, h.copies) {
            (Some(_), _) => None,
            (None, Some(_)) => in_use::said_of_spares(sim, in_use, h.holding, text, fmt),
            (None, None) => in_use::said(sim, in_use, h.holding, text, fmt),
        },
        kept,
        buttons: buttons((sim, own, in_use), h, all, text),
    }
}

/// What the sheet says of `h` under its quality: how many or its best,
/// what it is of and good for, what it sells for.
fn facts(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    if let Some(key) = h.packed() {
        return bundles::facts(sim, key, text, fmt);
    }
    let content = &sim.content;
    let def = content.items.get(h.item);
    let many = fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX));
    let skill = |s| text.get(&format!("skill.{}", content.skills.get(s).id));
    let mut out = Vec::new();
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    match h.holding {
        // A food's sheet is full: its price for all says how many.
        Holding::Stack(_) if def.food.is_some() && h.sale(sim, h.count).count > 1 => {}
        Holding::Stack(_) => {
            say("bank.fact.held", many);
        }
        // Of alike copies: how many, and from what to what quality.
        Holding::Instance(_) if h.count > 1 => {
            say("bank.fact.held", how_many(sim, h, text, fmt));
        }
        Holding::Instance(id) => {
            let held = sim.world.bank.instances.get(&id);
            if let Some(held) = held.filter(|i| super::best(i, text, fmt).is_some()) {
                say("bank.fact.best", fmt.ql(held.best.0));
            }
        }
    }
    let free = rules::gear::rough(content, h.item);
    if free {
        let best = match h.holding {
            Holding::Instance(id) => sim.world.bank.instances.get(&id).map(|i| i.best),
            Holding::Stack(_) => None,
        };
        let says = rough::says(sim, h.item, best.unwrap_or(h.ql), text, fmt);
        out.extend(says.into_iter().map(|line| Fact::new(String::new(), line)));
    }
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    if let Some(material) = def.material.filter(|_| !free) {
        let id = &content.materials.get(material).id;
        let of = text.get(&format!("material.{id}"));
        // Most names say it.
        let name = super::item_name(content, h.item, text).to_lowercase();
        if !name.contains(&of.to_lowercase()) {
            say("bank.fact.material", of);
        }
    }
    if let Some(line) = gear_facts::metal_line(content, h.item, Work::All, text, fmt)
        && !free
    {
        // Two of them fill the row, and say what they are without its label.
        let two = line.contains(text.get("combat.drop_sep").as_str());
        if two {
            out.push(Fact::new(String::new(), line));
        } else {
            out.push(Fact::new(text.get("bank.fact.metal"), line));
        }
    }
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    let tool = def.tool.as_ref().and_then(|t| t.skill);
    if let Some(trains) = tool.or(def.fights_with()) {
        say("bank.fact.trains", skill(trains));
    }
    out.extend(super::wear_facts::facts(sim, h.item, h.ql, text, fmt));
    // At home and as a ware a stack counts by its best unit.
    let best = h.best_unit(sim);
    let stacks = matches!(h.holding, Holding::Stack(_));
    let helps = def.home.is_some() && stacks;
    let one = helps || content.wares.contains(&h.item);
    if one && fmt.ql(best.0) != fmt.ql(h.ql.0) {
        let label = text.get("bank.fact.best");
        out.push(Fact::new(label, fmt.ql(best.0)));
    }
    let best = (best, h.rarity);
    out.extend(super::goods::facts(content, def, h.ql, best, text, fmt));
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    if let Some((_, by)) = def.improve.as_ref().filter(|_| !free) {
        say("bank.fact.improve", skill(*by));
    }
    if let Some(food) = &def.food {
        say(
            "food.lasts",
            super::food::lasts(sim, h.item, h.rarity, text, fmt),
        );
        out.extend(super::food::facts(
            content,
            food,
            (h.ql, h.rarity),
            text,
            fmt,
        ));
    }
    if !bank_cmd::sold(content, h.item) {
        return out;
    }
    out.extend(sale_facts(sim, h, text, fmt));
    out
}

/// How many plain copies `h` is, and from what to what quality.
fn how_many(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> String {
    let many = fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX));
    let alike = h.alike(sim);
    let groups = alike.iter().flat_map(|alike| &alike.groups);
    let mut groups = groups.filter(|own| !matches!(h.pick, Pick::Only(band) if own.band != band));
    let first = groups.next();
    let top = groups.next_back().or(first);
    let least = first.map_or_default(|group| fmt.ql(group.least.0));
    let most = top.map(|group| fmt.ql(group.most.0));
    let most = most.filter(|most| *most != least);
    let held = most.map(|most| {
        let words = [
            ("count", &many as _),
            ("least", &least as _),
            ("most", &most as _),
        ];
        text.ctx().text_with("bank.span", &words)
    });
    held.unwrap_or(many)
}

/// What one of `h` and all of it sell for, and how many of it sell only in bundles.
fn sale_facts(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    let mut out = Vec::new();
    // Of the units that sell one by one; of a single thing with those like it.
    let all = h.sale_of_all(sim);
    let price = |key: &str, n: u64| {
        let sale = if n > 1 { all } else { h.sale(sim, n) };
        let copper = sale.pays.0;
        let count = fmt.count(i64::try_from(sale.count).unwrap_or(i64::MAX));
        let label = text.ctx().text_with(key, &[("count", &count)]);
        Fact::price(label, fmt.coins(copper), copper)
    };
    if all.count == 0 {
        out.extend(bundle_price(sim, h, text, fmt));
        return out;
    }
    // Some of a stack may be too poor to sell one by one.
    let loose = h.count.saturating_sub(all.count);
    // A tray of tools has more to say than room, and the worst goes first anyway.
    let tray = h.copies.is_some() && h.count > 1;
    if tray {
    } else if worthless_alone(sim, h) {
        let label = text.get("bank.fact.alone");
        out.push(Fact::new(label, text.get("bank.nothing_alone")));
    } else if h.count.max(all.count) == 1 {
        out.push(price("bank.fact.each", 1));
    } else if loose == 0 || sim.content.items.get(h.item).food.is_none() {
        out.push(price("bank.fact.alone", 1));
    }
    if h.count.max(all.count) > 1 {
        out.push(price("bank.fact.all", u64::MAX));
    }
    if loose > 0 {
        let count = fmt.count(i64::try_from(loose).unwrap_or(i64::MAX));
        out.push(Fact::new(text.get("bank.fact.loose"), count));
    }
    out
}

/// How many more of `h` make a bundle, if there are too few for one.
fn too_few(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let offer = h.offer(sim).filter(|offer| offer.most() == 0)?;
    let count = bundles::many(fmt, offer.size - offer.loose);
    let words = text.ctx();
    Some(words.text_with("bank.too_few", &[("count", &count)]))
}

/// What one bundle of `h` holds and pays, if there is enough of it for one.
fn bundle_price(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<Fact> {
    let offer = h.offer(sim).filter(|offer| offer.most() > 0)?;
    let size = fmt.count(i64::try_from(offer.size).unwrap_or(i64::MAX));
    let label = text
        .ctx()
        .text_with("bank.fact.bundle", &[("count", &size)]);
    let copper = match h.sums(sim) {
        Some(sums) => sums.bundle.0,
        None => offer.pays(sim, 1).0,
    };
    Some(Fact::price(label, fmt.coins(copper), copper))
}

/// Marks all of `sim`'s bank or pantry seen, if its page is the one shown:
/// the player leaves it.
pub fn seen_all(ui: &mut UiState, sim: &Sim) {
    if matches!(ui.page, PageRef::Bank | PageRef::Pantry) {
        let pantry = ui.page == PageRef::Pantry;
        ui.room_mut().seen = Some(holdings(sim, pantry));
    }
}

/// Shows `holding` on its page, picked, in a grid of `cols`.
pub fn show(ui: &mut UiState, sim: &Sim, slot: impl Into<SlotId>, cols: u8, text: &Text<'_>) {
    let slot = slot.into();
    let item = match slot.holding {
        Holding::Stack(key) if slot.packed => Some(key.item),
        holding => rules::rarity::pass::item_of(&sim.world.bank, holding),
    };
    let Some(item) = item else {
        return;
    };
    let pantry = sim.content.in_pantry(item);
    ui.page = if pantry {
        PageRef::Pantry
    } else {
        PageRef::Bank
    };
    ui.tabs.remove(&ui.page);
    // One of the plain copies lies in their tray, but for the one in use.
    let slot = match slot.holding {
        Holding::Instance(id) if follow::counted(id) && !InUse::of(sim).uses(slot.holding) => {
            let key = bundle::key_of(sim, slot.holding);
            key.map_or(slot, |key| Holding::Stack(key).into())
        }
        _ => slot,
    };
    let room = ui.room_mut();
    room.follow.let_go();
    room.choosing = None;
    room.hold = HoldUi::default();
    room.search = SearchBox::default();
    (room.picked, room.packed, room.band) = (Some(slot.holding), slot.packed, None);
    settle(sim, ui, text);
    let all = held(sim, pantry, &InUse::of(sim));
    let at = all.iter().position(|h| h.id() == slot);
    // Where it lies, in the player's order.
    let lie = lie(ui.room(), &all);
    let at = lie.map_or(at, |lie| lie.iter().position(|&n| Some(n) == at));
    let row = at.unwrap_or(0) / usize::from(cols.max(1));
    let row = u16::try_from(row).unwrap_or(u16::MAX);
    ui.scrolls.insert(ui.page.clone(), row);
}

/// Marks `what` seen.
pub(super) fn see(ui: &mut UiState, what: (Holding, Ql)) {
    if let Some(seen) = &mut ui.room_mut().seen {
        saw(seen, what);
    }
}

/// What `what` asks of `slot`, as intents.
fn act(view: &BankView, ui: &mut UiState, slot: &SlotView, what: Do) -> Vec<Intent> {
    let room = ui.room_mut();
    // One of the copies goes out of the tray, and stays the one told of.
    let takes = matches!(what, Do::Lock | Do::Wear | Do::Raise) && slot.copies.is_some();
    if takes && room.slot() == Some(slot.id()) {
        room.follow.take();
    }
    if let (Do::Upgrade, Holding::Instance(id)) = (what, slot.holding) {
        return vec![Intent::Upgrade(id)];
    }
    if what == Do::Use {
        return vec![Intent::Modal(ModalOpen::Uses(slot.holding))];
    }
    if what == Do::Better {
        return slot.better.clone().into_iter().collect();
    }
    if what == Do::Source {
        return slot.source.clone().into_iter().collect();
    }
    if what == Do::Pick {
        return slot.pick.clone().into_iter().collect();
    }
    let Some(command) = command(what, slot) else {
        let ask = ask_many(view, slot, what).map(ModalOpen::Quantity);
        return ask.map(Intent::Modal).into_iter().collect();
    };
    if let (Do::Eat, Some(question)) = (what, &slot.eat_ask) {
        return vec![Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: view.ask.eat.clone(),
            question: question.clone(),
            facts: Vec::new(),
            copper: None,
            yes: view.ask.eat_yes.clone(),
            no: view.ask.eat_no.clone(),
            then: Intent::Run(command),
        })))];
    }
    if let (Do::Drink | Do::Raise, Some(sure)) = (what, &slot.sure) {
        return vec![sure.clone().ask(command)];
    }
    let asked = slot.ask.as_ref().filter(|ask| match what {
        Do::SellOne => ask.asks[0],
        Do::SellAll => ask.asks[1],
        _ => false,
    });
    vec![match asked {
        Some(ask) => Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: ask.titles[usize::from(what == Do::SellAll)].clone(),
            question: ask.question.clone(),
            facts: Vec::new(),
            copper: Some(ask.copper[usize::from(what == Do::SellAll)]),
            yes: view.ask.yes.clone(),
            no: view.ask.no.clone(),
            then: Intent::Run(command),
        }))),
        None => Intent::Run(command),
    }]
}

/// The question of how many bundles `what` is for: all there can be at first, but
/// one to sell.
fn ask_many(view: &BankView, slot: &SlotView, what: Do) -> Option<QuantityOpen> {
    let (title, deal) = match (what, slot.holding) {
        (Do::Bundle, holding) => {
            let pick = slot.band.map_or(Pick::Worst, Pick::Only);
            let of = slot.copies.map_or(holding, Holding::Stack);
            (0, Deal::Make(of, pick))
        }
        (Do::SellSome, Holding::Stack(key)) => (1, Deal::Sell(key)),
        (Do::BreakUp, Holding::Stack(key)) => (2, Deal::BreakUp(key)),
        _ => return None,
    };
    let max = slot.bundles.unwrap_or(slot.to_bundle);
    Some(QuantityOpen {
        title: view.ask.bundles[title].clone(),
        count: if what == Do::SellSome { 1 } else { max.max(1) },
        max: max.max(1),
        then: QuantityFor::Bundles(deal),
    })
}

/// What the pointer asks of the bank this frame.
pub fn pointer(view: &BankView, ui: &mut UiState, p: &PointerInput) -> Vec<Intent> {
    if let Some(hold) = &view.hold {
        return bank_hold::pointer(view, hold, ui, p);
    }
    if p.clicked.is_some() {
        ui.room_mut().follow.rest();
    }
    let hit = |h: Option<shuyi::ui::frame::Hit>, w| {
        h.filter(|h| h.widget == w)
            .and_then(|h| u16::try_from(h.item).ok())
    };
    if let Some(menu) = &view.menu {
        if let Some(row) = hit(p.clicked, widget::MODAL) {
            ui.room_mut().menu = None;
            let enabled = menu.rows.get(usize::from(row)).is_some_and(|b| b.enabled);
            let slot = view.open.as_ref().filter(|_| enabled);
            let what = slot.and_then(|slot| Some((slot, *slot.does.get(usize::from(row))?)));
            return what.map_or_else(Vec::new, |(slot, what)| act(view, ui, slot, what));
        }
        if p.clicked.is_some() || p.released {
            ui.room_mut().menu = None;
            return Vec::new();
        }
        return Vec::new();
    }
    if ui.room().sorting {
        sorted(view, ui, p);
        return Vec::new();
    }
    if let Some(done) = bank_select::pointer(view, ui, p) {
        return done;
    }
    let mut intents = Vec::new();
    if p.moved
        && let Some(n) = hit(p.over, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        see(ui, slot.seen());
    }
    if let Some(n) = hit(p.clicked, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        see(ui, slot.seen());
        let room = ui.room_mut();
        // All of it, whichever band was told of.
        room.band = None;
        (room.picked, room.packed) = (Some(slot.id().holding), slot.id().packed);
        room.follow.let_go();
    }
    if let Some(tab) = hit(p.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(0)));
    }
    if ui.room_mut().search.pointer(p, SEARCH_BOX) {
        ui.scrolls.remove(&ui.page);
    }
    match p
        .clicked
        .filter(|h| h.widget == widget::BUTTON)
        .map(|h| h.item)
    {
        Some(SEARCH_BOX | CLEAR_SEARCH) | None => {}
        Some(SHOW) => ui.says = ui.says.other(),
        Some(bank_hold::HOLD) => ui.bank.hold.open = view.hold_button.is_some(),
        Some(bank_sort::SORT) => ui.room_mut().sorting = true,
        Some(bank_sort::WAY) => {
            let Sort { by, back } = ui.room().sort;
            sort_by(ui, Sort { by, back: !back });
        }
        Some(OTHER) => {
            let used = view.detail.as_ref().and_then(|d| d.used.as_ref());
            intents.extend(used.and_then(|u| u.other).map(Intent::See));
        }
        Some(n) if n >= BAND => {
            let band = u8::try_from(n - BAND).ok().map(Band);
            let room = ui.room_mut();
            // A second click lets it go.
            room.band = band.filter(|_| room.band != band);
        }
        Some(n) => intents.extend(press(view, ui, n.saturating_sub(1))),
    }
    intents
}

/// Orders the slots of the page shown by `sort`, all of them anew and from the first.
fn sort_by(ui: &mut UiState, sort: Sort) {
    let room = ui.room_mut();
    (room.sort, room.laid) = (sort, Laid::default());
    ui.scrolls.remove(&ui.page);
}

/// What the pointer asks of the open menu of orders, which takes the click that
/// closes it.
fn sorted(view: &BankView, ui: &mut UiState, p: &PointerInput) {
    let row = p.clicked.filter(|h| h.widget == widget::MODAL);
    let row = row.and_then(|h| Order::ALL.get(usize::try_from(h.item).ok()?));
    if let Some(&by) = row.filter(|_| view.sort.menu.is_some()) {
        sort_by(ui, Sort { by, back: false });
    }
    if p.clicked.is_some() || p.released {
        ui.room_mut().sorting = false;
    }
}

/// Presses detail button `n` for the picked slot.
fn press(view: &BankView, ui: &mut UiState, n: u32) -> Vec<Intent> {
    let Some(detail) = &view.detail else {
        return Vec::new();
    };
    let Some(n) = usize::try_from(n).ok() else {
        return Vec::new();
    };
    let enabled = detail.buttons.get(n).is_some_and(|b| b.enabled);
    let picked = view.picked.as_ref().filter(|_| enabled);
    let what = picked.and_then(|slot| Some((slot, *slot.does.get(n)?)));
    what.map_or_else(Vec::new, |(slot, what)| act(view, ui, slot, what))
}

/// Opens the item menu of the slot `n` the pointer is on (a right-click).
pub fn menu_at(view: &BankView, ui: &mut UiState, n: u16) {
    if let Some(slot) = view
        .slot(n)
        .filter(|_| view.select.is_none() && view.hold.is_none())
    {
        see(ui, slot.seen());
        ui.room_mut().menu = Some(slot.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::layout::{Head, ShellLayout};

    #[test]
    fn the_key_names_where_each_band_and_rarity_starts() {
        for (band, from) in (0u8..).zip(BANDS_FROM) {
            assert_eq!(ql_band(from * Ql::SCALE), band);
            assert!(from == 0 || ql_band(from * Ql::SCALE - 1) < band);
        }
        for (rank, rarity) in (0u8..).zip(RARITIES) {
            assert_eq!(rarity_rank(rarity), rank);
        }
    }

    #[test]
    fn the_banks_parts_stay_in_the_page_and_apart() {
        let whole = Region::new(Rect::new(0, 0, 160, 45), (8, 16));
        let page = ShellLayout::in_region(whole, Head::Plain).page;
        let l = BankLayout::of(&page);
        let p = page.px();
        let [by, way] = l.sort;
        for part in [
            l.tabs, l.show, l.select, l.search, l.drawer, l.foot, l.sheet, by, way,
        ] {
            assert!(part.x >= p.x && part.x + part.w <= p.x + p.w, "{part:?}");
            assert!(part.y >= p.y && part.y + part.h <= p.y + p.h, "{part:?}");
        }
        assert!(l.drawer.x + l.drawer.w < l.sheet.x);
        for row in [l.tabs, l.show, l.select, l.search].windows(2) {
            assert!(row[0].x + row[0].w < row[1].x, "{row:?}");
        }
        assert_eq!((l.cols(), l.rows()), (8, 6));
        // The last slot is in the drawer, over its foot.
        let last = l.slot(47).px();
        assert!(last.x + last.w <= l.drawer.x + l.drawer.w);
        assert!(last.y + 72 <= l.foot.y, "{last:?} {:?}", l.foot);
    }
}
