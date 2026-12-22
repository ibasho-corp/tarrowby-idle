//! The bank page (architecture §13.6, ticket 0406): every stack and
//! instance as a slot of a grid, a search box, tabs by kind of item, and
//! the picked slot's detail with its sale buttons.
//!
//! A slot is 10 × 5 cells: a tray whose rim is the item's rarity, with its
//! icon, its count, its quality and a line of its damage. Past what is
//! held come the free slots, then the ones still to buy, boarded over.
//! The engine has no slot grid yet (engine 2354, proposal P10), so the
//! grid is the game's own; the shell scrolls it by its rows
//! ([`crate::shell::scroll`]).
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

use std::collections::BTreeSet;

use rules::bank_cmd::{BankCmd, in_use, sale_value};
use rules::body::BodyCmd;
use rules::content::Content;
use rules::content::kinds::item::ItemDef;
use rules::state::{Rarity, StackKey};
use rules::units::Ql;
use rules::{Command, Holding, ItemId, Sim};
use serde::Serialize;
use shuyi::prelude::{Ctx, FrameInput, Rect};
use shuyi::ui::frame::PxRect;
use shuyi::ui::input::PointerInput;
use shuyi::ui::widgets::name_entry::{NameBox, NameEvent, NameRules};

use crate::Data;
use crate::fmt::Fmt;
use crate::shell::intent::{Intent, ModalOpen};
use crate::shell::layout::Region;
use crate::shell::modal::ConfirmOpen;
use crate::shell::state::UiState;
use crate::skin::space::{GAP, MARGIN, S1, S2, S3, TAB};
use crate::skin::{ql_band, widget};
use crate::stages::Action;
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// A slot's width in cells.
pub const SLOT_W: i32 = 10;
/// A slot's height in cells.
pub const SLOT_H: i32 = 5;
/// The width of the sheet beside the grid, in pixels.
pub const SHEET_W: i32 = 332;
/// The search box's width in pixels.
const SEARCH_W: i32 = 200;
/// The longest search.
const SEARCH_MAX: usize = 24;

/// The tabs' ids, in order: everything, then by the kind of item.
// check-text: not player text, the tabs' ids (text keys `bank.tab.<id>`)
pub const TABS: [&str; 5] = ["all", "materials", "tools", "gear", "food"];

/// The `BUTTON` hit of the search box; the detail pane's buttons are
/// `1 + ` their place ([`Do`]).
pub const SEARCH_BOX: u32 = 0;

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
}

impl Do {
    /// Every one, in order; the last two only for food.
    pub const ALL: [Do; 6] = [
        Do::SellOne,
        Do::SellAll,
        Do::SellBelow,
        Do::Lock,
        Do::Eat,
        Do::AutoEat,
    ];
}

/// The bank page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BankUi {
    /// The search typed.
    pub query: String,
    /// The search box, while it takes typing.
    pub typing: Option<NameBox>,
    /// The slot picked.
    pub picked: Option<Holding>,
    /// The slot whose item menu is open.
    pub menu: Option<Holding>,
    /// What the player has seen; anything else is marked new. `None`
    /// until the shell first fills it, which marks nothing new.
    pub seen: Option<BTreeSet<Holding>>,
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
    /// What it holds, for commands.
    pub holding: Holding,
    /// The item's id.
    pub item: String,
    /// The item, for commands.
    pub item_id: ItemId,
    /// Its icon.
    pub icon: IconRef,
    /// How many, short (an instance shows none).
    pub count: String,
    /// Its quality (the average of a stack), two decimals.
    pub ql: String,
    /// Its quality, raw, for the band's bar.
    pub ql_raw: u32,
    /// Its quality band (0 grey ... 5 gold).
    pub ql_band: u8,
    /// Its rarity: 0 common ... 3 fantastic.
    pub rarity: u8,
    /// A damaged instance's damage, in whole points.
    pub damage: Option<u8>,
    /// Its marks, in [`SlotMark`]'s order.
    pub marks: Vec<SlotMark>,
    /// What is asked before the whole of it is sold: a rare thing, or the
    /// last tool of its kind; and what one
    /// and all of it sell for.
    pub ask: Option<(String, [u64; 2])>,
    /// Whether the character eats it by itself, for food.
    pub auto_eat: Option<bool>,
    /// What is asked before it is eaten: another meal isn't over yet.
    pub eat_ask: Option<String>,
}

impl SlotView {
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
}

/// A line of a sheet: what it says and its value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Fact {
    /// What it says.
    pub label: String,
    /// Its value.
    pub value: String,
    /// The price it is, in iron coins, if it is one.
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

    /// A price of `iron` coins.
    pub fn price(label: String, value: String, iron: u64) -> Fact {
        Fact {
            label,
            value,
            coins: Some(iron),
        }
    }
}

/// The whole bank in a few lines: the sheet while nothing is picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LedgerView {
    /// Its name.
    pub name: String,
    /// What to do to see an item instead.
    pub about: String,
    /// Slots used by kind of item, those free, and what it all sells for.
    pub facts: Vec<Fact>,
    /// What the quality marks' key is called.
    pub marks_name: String,
    /// The least quality of each mark, lowest first.
    pub marks: Vec<String>,
    /// What the rarity rims' key is called.
    pub rims_name: String,
    /// The name of each rarity, commonest first.
    pub rims: Vec<String>,
}

/// The picked slot's detail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ItemDetailView {
    /// The item's name.
    pub name: String,
    /// Its words about it.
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
    /// Why it can't be sold, if it can't.
    pub kept: Option<String>,
    /// Sell one, Sell all, Sell lower quality, Lock or Unlock.
    pub buttons: Vec<ButtonView>,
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
    /// The tabs.
    pub tabs: Vec<BankTab>,
    /// The tab shown.
    pub tab: u8,
    /// The slots the tab and the search keep, in order.
    pub slots: Vec<SlotView>,
    /// Slots in a row of the grid.
    pub cols: u8,
    /// Rows of the grid shown.
    pub rows: u8,
    /// Slots used and how many there are.
    pub used: (u16, u16),
    /// The slots, as text.
    pub used_text: String,
    /// What everything sellable would sell for, as text.
    pub value: String,
    /// The same, in iron coins.
    pub worth: u64,
    /// Whether the grid shows the whole bank: no tab, no search.
    pub whole: bool,
    /// What the grid says when the tab and the search keep nothing.
    pub empty: Option<String>,
    /// The whole bank in a few lines, for the sheet with nothing picked.
    pub ledger: LedgerView,
    /// The picked slot's detail.
    pub detail: Option<ItemDetailView>,
    /// An open item menu.
    pub menu: Option<BankMenuView>,
    /// The words round the question before a sale.
    pub ask: SaleWords,
}

/// The words round the question before a sale ([`SlotView::ask`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SaleWords {
    /// Its title.
    pub title: String,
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
}

impl BankView {
    /// The slot at `index`, if there is one.
    pub fn slot(&self, index: u16) -> Option<&SlotView> {
        self.slots.get(usize::from(index))
    }

    /// How many rows the grid has.
    pub fn grid_rows(&self) -> u16 {
        let cols = u16::from(self.cols.max(1));
        u16::try_from(self.slots.len())
            .unwrap_or(u16::MAX)
            .div_ceil(cols)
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
        let search_w = SEARCH_W.min(w);
        // The trays start on a cell, inside the drawer's frame.
        let left = (drawer.x + S3) / cw;
        let first = (drawer.y + GAP) / ch;
        let right = (drawer.x + drawer.w - S2) / cw;
        let last = (drawer.y + drawer.h - S3) / ch;
        let grid = Rect::new(left, first, (right - left).max(0), (last - first).max(0));
        BankLayout {
            page: p,
            tabs: Rect::new(x, top, w - search_w, TAB),
            search: Rect::new(x + w - search_w, top, search_w, TAB),
            drawer,
            foot: Rect::new(x + S3, foot - 36, (w - 2 * S3).max(0), 24),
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

/// Which tab item `def` goes in besides All.
fn tab_of(def: &ItemDef) -> u8 {
    if def.food.is_some() {
        4
    } else if def.tool.is_some() {
        2
    } else if def.equip.is_some() {
        3
    } else {
        1
    }
}

/// One thing the bank holds: its item, quality, damage, rarity, count and
/// lock.
struct Held {
    holding: Holding,
    item: ItemId,
    ql: Ql,
    damage: Ql,
    rarity: Rarity,
    count: u64,
    locked: bool,
}

/// Everything `sim`'s bank holds, by item then stacks before instances.
fn held(sim: &Sim) -> Vec<Held> {
    let bank = &sim.world.bank;
    let mut all: Vec<Held> = bank
        .stacks
        .iter()
        .map(|(key, s)| Held {
            holding: Holding::Stack(*key),
            item: key.item,
            ql: s.ql(),
            damage: Ql::ZERO,
            rarity: key.rarity,
            count: s.count,
            locked: s.locked,
        })
        .chain(bank.instances.iter().map(|(id, i)| Held {
            holding: Holding::Instance(*id),
            item: i.item,
            ql: i.ql,
            damage: i.damage,
            rarity: i.rarity,
            count: 1,
            locked: i.locked,
        }))
        .collect();
    all.sort_by_key(|h| (h.item, h.holding));
    all
}

/// Every holding of `sim`'s bank: what a new shell has seen.
pub fn holdings(sim: &Sim) -> BTreeSet<Holding> {
    held(sim).into_iter().map(|h| h.holding).collect()
}

/// Whether `h` may be sold.
fn sellable(sim: &Sim, h: &Held) -> bool {
    !h.locked
        && match h.holding {
            Holding::Instance(id) => !in_use(&sim.world, id),
            Holding::Stack(_) => true,
        }
}

/// Every rarity, commonest first.
const RARITIES: [Rarity; 4] = [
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

/// The tabs the bank shows, by their places in [`TABS`]: a kind the game
/// has no item of yet gets none.
fn shown_tabs(content: &Content) -> Vec<u8> {
    let has = |tab| tab == 0 || content.items.iter().any(|(_, def)| tab_of(def) == tab);
    (0u8..)
        .zip(TABS)
        .map(|(tab, _)| tab)
        .filter(|&tab| has(tab))
        .collect()
}

/// The text key of a kind of item, by its tab ([`tab_of`]).
// check-text: not player text, text keys
fn kind_key(def: &ItemDef) -> &'static str {
    match tab_of(def) {
        2 => "bank.kind.tool",
        3 => "bank.kind.gear",
        4 => "bank.kind.food",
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
    }
}

/// The command `what` asks for of `slot`.
pub fn command(what: Do, slot: &SlotView) -> Command {
    let holding = slot.holding;
    let bank = match what {
        Do::Eat => {
            let food = match holding {
                Holding::Stack(key) => key,
                // Food stacks: the rules refuse a stack that isn't there.
                Holding::Instance(_) => StackKey::common(slot.item_id),
            };
            return Command::Body(BodyCmd::Eat { food });
        }
        Do::AutoEat => {
            return Command::Body(BodyCmd::AutoEat {
                item: slot.item_id,
                on: slot.auto_eat == Some(false),
            });
        }
        Do::SellOne => BankCmd::Sell {
            what: holding,
            count: 1,
        },
        Do::SellAll => BankCmd::Sell {
            what: holding,
            count: u64::MAX,
        },
        Do::SellBelow => BankCmd::SellBelow {
            item: Some(slot.item_id),
            below: Ql(slot.ql_raw),
        },
        Do::Lock => BankCmd::Lock {
            what: holding,
            on: !slot.has(SlotMark::Locked),
        },
    };
    Command::Bank(bank)
}

/// The bank of `sim`'s world as the player looks at it, laid out by
/// `layout`.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt, layout: &BankLayout) -> BankView {
    let content = &sim.content;
    let bank_ui = &ui.bank;
    let tabs = shown_tabs(content);
    // The tab picked is a place among those shown; its kind is in `TABS`.
    let tab = ui.tab().min(u8::try_from(tabs.len() - 1).unwrap_or(0));
    let kind = tabs[usize::from(tab)];
    let query = bank_ui.query.to_lowercase();
    let name_of = |item: ItemId| text.get(&format!("item.{}", content.items.get(item).id));
    let all = held(sim);
    let total: u64 = all
        .iter()
        .filter(|h| sellable(sim, h))
        .map(|h| sale_value(content, h.item, h.ql, h.damage, h.count).0)
        .fold(0, u64::saturating_add);
    let kept: Vec<&Held> = all
        .iter()
        .filter(|h| {
            let def = content.items.get(h.item);
            (kind == 0 || tab_of(def) == kind)
                && (query.is_empty() || name_of(h.item).to_lowercase().contains(&query))
        })
        .collect();
    let mut slots: Vec<SlotView> = kept
        .iter()
        .map(|h| SlotView {
            ask: ask(sim, h, text, fmt),
            auto_eat: auto_eat(sim, h.item),
            eat_ask: eat_ask(sim, h, text, fmt),
            ..slot_view(sim, ui, h, fmt)
        })
        .collect();
    // A mark on everything marks nothing.
    let new = slots.iter().filter(|s| s.has(SlotMark::New)).count();
    if new * 2 > all.len() {
        for slot in &mut slots {
            slot.marks.retain(|&mark| mark != SlotMark::New);
        }
    }
    let (detail, menu) = detail_and_menu(sim, ui, &all, &slots, text, fmt);
    let used = (sim.world.bank.used(), sim.world.bank.slots);
    let ctx = text.ctx();
    let cols = layout.cols();
    let searching = bank_ui.typing.is_some();
    let search = match &bank_ui.typing {
        Some(typing) => typing.name().to_owned(),
        None if bank_ui.query.is_empty() => text.get("bank.search_hint"),
        None => bank_ui.query.clone(),
    };
    let whole = tab == 0 && query.is_empty();
    let empty = slots.is_empty().then(|| {
        text.get(if query.is_empty() {
            "bank.empty"
        } else {
            "bank.no_match"
        })
    });
    BankView {
        search,
        searching,
        tabs: tabs
            .iter()
            .map(|&tab| TABS[usize::from(tab)])
            .map(|id| BankTab {
                id: id.to_owned(),
                label: text.get(&format!("bank.tab.{id}")),
            })
            .collect(),
        tab,
        slots,
        cols,
        rows: layout.rows(),
        used,
        used_text: ctx.text_with("bank.used", &[("used", &used.0), ("slots", &used.1)]),
        value: ctx.text_with("bank.value", &[("coins", &fmt.coins(total))]),
        worth: total,
        whole,
        empty,
        ledger: ledger(sim, &all, total, text, fmt),
        detail,
        menu,
        ask: SaleWords {
            title: text.get("bank.sell_title"),
            yes: text.get("bank.sell_yes"),
            no: text.get("bank.sell_no"),
            eat: text.get("bank.eat_title"),
            eat_yes: text.get("bank.eat"),
            eat_no: text.get("bank.eat_no"),
        },
    }
}

/// The whole bank, `all` of it, worth `total`, in a few lines.
fn ledger(sim: &Sim, all: &[Held], total: u64, text: &Text<'_>, fmt: &Fmt) -> LedgerView {
    let tabs = shown_tabs(&sim.content);
    let kinds = tabs.iter().filter(|&&tab| tab != 0).map(|&tab| {
        let id = TABS[usize::from(tab)];
        let of = all
            .iter()
            .filter(|h| tab_of(sim.content.items.get(h.item)) == tab);
        Fact::new(text.get(&format!("bank.tab.{id}")), of.count().to_string())
    });
    let mut facts: Vec<Fact> = kinds.collect();
    let bank = &sim.world.bank;
    let free = bank.slots.saturating_sub(bank.used());
    facts.push(Fact::new(text.get("bank.fact.free"), free.to_string()));
    let worth = text.get("bank.fact.worth");
    facts.push(Fact::price(worth, fmt.coins(total), total));
    LedgerView {
        name: text.get("bank.ledger"),
        about: text.get("bank.ledger.about"),
        facts,
        marks_name: text.get("bank.key.quality"),
        marks: BANDS_FROM.iter().map(ToString::to_string).collect(),
        rims_name: text.get("bank.key.rarity"),
        rims: rarity_names(text).to_vec(),
    }
}

/// The slot of `h`.
fn slot_view(sim: &Sim, ui: &UiState, h: &Held, fmt: &Fmt) -> SlotView {
    let content = &sim.content;
    let bank_ui = &ui.bank;
    let def = content.items.get(h.item);
    SlotView {
        holding: h.holding,
        item: def.id.clone(),
        item_id: h.item,
        icon: IconRef::new(def.icon.clone()),
        count: match h.holding {
            Holding::Stack(_) => fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX)),
            Holding::Instance(_) => String::new(),
        },
        ql: fmt.ql(h.ql.0),
        ql_raw: h.ql.0,
        ql_band: ql_band(h.ql.0),
        rarity: rarity_rank(h.rarity),
        damage: matches!(h.holding, Holding::Instance(_))
            .then(|| u8::try_from(h.damage.0 / Ql::SCALE).unwrap_or(100))
            .filter(|_| h.damage > Ql::ZERO),
        marks: [
            (SlotMark::Locked, h.locked),
            (
                SlotMark::New,
                bank_ui
                    .seen
                    .as_ref()
                    .is_some_and(|seen| !seen.contains(&h.holding)),
            ),
            (SlotMark::Selected, bank_ui.picked == Some(h.holding)),
        ]
        .into_iter()
        .filter_map(|(mark, on)| on.then_some(mark))
        .collect(),
        ask: None,
        auto_eat: None,
        eat_ask: None,
    }
}

/// Whether the character eats `item` by itself; none for what is no food.
fn auto_eat(sim: &Sim, item: ItemId) -> Option<bool> {
    let food = sim.content.items.get(item).food.is_some();
    food.then(|| sim.world.body.auto_eat.contains(&item))
}

/// The time a meal has left from which eating another asks first.
const MUCH_LEFT: u32 = 3 * 60 * 60;

/// What to ask before `h` is eaten, if it should be: a new meal takes the
/// place of the one there is.
fn eat_ask(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    sim.content.items.get(h.item).food.as_ref()?;
    let meal = sim.world.body.meal.as_ref()?;
    let left = meal.left.remaining();
    (left > MUCH_LEFT).then(|| {
        let now = &sim.content.items.get(meal.item).id;
        let now = text.get(&format!("item.{now}"));
        let left = fmt.duration_steps(u64::from(left));
        let words = text.ctx();
        words.text_with("bank.eat_question", &[("item", &now), ("left", &left)])
    })
}

/// What to ask before `h` is sold, if it should be: selling can't be
/// undone, and a rare find or the only tool of its kind is a real loss.
fn ask(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Option<(String, [u64; 2])> {
    let content = &sim.content;
    let def = content.items.get(h.item);
    let kind = |item: ItemId| content.items.get(item).tool.as_ref().map(|t| t.kind);
    let last = def.tool.is_some() && {
        let same = sim.world.bank.instances.values();
        same.filter(|i| kind(i.item) == kind(h.item)).count() <= 1
    };
    if h.rarity == Rarity::Common && !last {
        return None;
    }
    let item = text.get(&format!("item.{}", def.id));
    let iron = [1, h.count].map(|n| sale_value(content, h.item, h.ql, h.damage, n).0);
    let ctx = text.ctx();
    if h.rarity == Rarity::Common {
        return Some((ctx.text_with("bank.sell_last", &[("item", &item)]), iron));
    }
    let rarity = text.get(rarity_key(h.rarity)).to_lowercase();
    let ql = fmt.ql(h.ql.0);
    let question = ctx.text_with(
        "bank.sell_question",
        &[("item", &item), ("rarity", &rarity), ("ql", &ql)],
    );
    Some((question, iron))
}

/// The picked slot's detail and the open item menu.
fn detail_and_menu(
    sim: &Sim,
    ui: &UiState,
    all: &[Held],
    slots: &[SlotView],
    text: &Text<'_>,
    fmt: &Fmt,
) -> (Option<ItemDetailView>, Option<BankMenuView>) {
    let bank_ui = &ui.bank;
    let detail = bank_ui
        .picked
        .and_then(|p| all.iter().find(|h| h.holding == p))
        .map(|h| detail(sim, h, all, text, fmt));
    let menu = bank_ui.menu.and_then(|holding| {
        let at = slots.iter().position(|s| s.holding == holding)?;
        let h = all.iter().find(|h| h.holding == holding)?;
        Some(BankMenuView {
            slot: u16::try_from(at).unwrap_or(u16::MAX),
            name: text.get(&format!("item.{}", sim.content.items.get(h.item).id)),
            close: text.get("modal.close"),
            rows: buttons(sim, h, all, text),
        })
    });
    (detail, menu)
}

/// Whether one of `h` rounds down to no coin at all.
fn worthless_alone(sim: &Sim, h: &Held) -> bool {
    h.count > 1 && sale_value(&sim.content, h.item, h.ql, h.damage, 1).0 == 0
}

/// The buttons of `h`: Sell one, Sell all, Sell lower quality, Lock; for
/// food Eat and Auto-eat.
fn buttons(sim: &Sim, h: &Held, all: &[Held], text: &Text<'_>) -> Vec<ButtonView> {
    let can_sell = sellable(sim, h);
    let lower = all
        .iter()
        .any(|o| o.item == h.item && o.ql < h.ql && sellable(sim, o));
    let food = auto_eat(sim, h.item);
    Do::ALL
        .iter()
        .filter(|what| food.is_some() || !matches!(what, Do::Eat | Do::AutoEat))
        .map(|&what| ButtonView {
            label: text.get(do_key(what, h.locked, food == Some(true))),
            enabled: match what {
                Do::SellOne => can_sell && !worthless_alone(sim, h),
                Do::SellAll => can_sell,
                Do::SellBelow => lower,
                Do::Lock | Do::Eat | Do::AutoEat => true,
            },
            // No sale is the one to press: it can't be undone.
            lit: what == Do::Eat,
        })
        .collect()
}

/// The detail of `h`.
fn detail(sim: &Sim, h: &Held, all: &[Held], text: &Text<'_>, fmt: &Fmt) -> ItemDetailView {
    let content = &sim.content;
    let def = content.items.get(h.item);
    let ctx = text.ctx();
    let kept = if h.locked {
        Some(text.get("bank.kept_locked"))
    } else if !sellable(sim, h) {
        Some(text.get("bank.kept_in_use"))
    } else {
        None
    };
    ItemDetailView {
        name: text.get(&format!("item.{}", def.id)),
        about: text.get(&format!("item.{}.about", def.id)),
        icon: IconRef::new(def.icon.clone()),
        rarity: rarity_rank(h.rarity),
        kind: ctx.text_with(
            "bank.kind_line",
            &[
                ("rarity", &text.get(rarity_key(h.rarity))),
                ("kind", &text.get(kind_key(def))),
            ],
        ),
        ql_label: text.get("bank.fact.quality"),
        ql: fmt.ql(h.ql.0),
        ql_band: ql_band(h.ql.0),
        facts: facts(sim, h, text, fmt),
        kept,
        buttons: buttons(sim, h, all, text),
    }
}

/// What the sheet says of `h` under its quality: how many or how worn,
/// what it is of and good for, what it sells for.
fn facts(sim: &Sim, h: &Held, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    let content = &sim.content;
    let def = content.items.get(h.item);
    let many = fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX));
    let price = |key: &str, n: u64| {
        let iron = sale_value(content, h.item, h.ql, h.damage, n).0;
        let label = text.ctx().text_with(key, &[("count", &many)]);
        Fact::price(label, fmt.coins(iron), iron)
    };
    let skill = |s| text.get(&format!("skill.{}", content.skills.get(s).id));
    let mut out = Vec::new();
    let mut say = |key: &str, value: String| out.push(Fact::new(text.get(key), value));
    match h.holding {
        // A food's sheet is full: its price for all says how many.
        Holding::Stack(_) if def.food.is_some() && h.count > 1 => {}
        Holding::Stack(_) => {
            let count = i64::try_from(h.count).unwrap_or(i64::MAX);
            say("bank.fact.held", fmt.count(count));
        }
        Holding::Instance(_) => say("bank.fact.damage", fmt.ql(h.damage.0)),
    }
    if let Some(material) = def.material {
        let id = &content.materials.get(material).id;
        say("bank.fact.material", text.get(&format!("material.{id}")));
    }
    if let Some(trains) = def.tool.as_ref().and_then(|t| t.skill) {
        say("bank.fact.trains", skill(trains));
    }
    if let Some((_, by)) = &def.improve {
        say("bank.fact.improve", skill(*by));
    }
    if let Some(food) = &def.food {
        say("food.lasts", super::food::lasts(content, food, text));
        out.extend(super::food::facts(content, food, h.ql, text, fmt));
    }
    out.push(if worthless_alone(sim, h) {
        let label = text.get("bank.fact.alone");
        Fact::new(label, text.get("bank.nothing_alone"))
    } else if h.count > 1 {
        price("bank.fact.alone", 1)
    } else {
        price("bank.fact.each", 1)
    });
    if h.count > 1 {
        out.push(price("bank.fact.all", h.count));
    }
    out
}

/// Marks all of `sim`'s bank seen: the player has been there and left.
pub fn seen_all(ui: &mut UiState, sim: &Sim) {
    ui.bank.seen = Some(holdings(sim));
}

/// Marks `holding` seen.
fn see(ui: &mut UiState, holding: Holding) {
    if let Some(seen) = &mut ui.bank.seen {
        seen.insert(holding);
    }
}

/// Opens the search box on the search typed.
fn open_search(ui: &mut UiState) {
    ui.bank.typing = Some(NameBox::new(
        &ui.bank.query,
        NameRules::new(SEARCH_MAX).with_digits(true),
    ));
}

/// What `what` asks of slot `n`, as intents.
fn act(view: &BankView, n: u16, what: Do) -> Vec<Intent> {
    let Some(slot) = view.slot(n) else {
        return Vec::new();
    };
    let command = command(what, slot);
    if let (Do::Eat, Some(question)) = (what, &slot.eat_ask) {
        return vec![Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: view.ask.eat.clone(),
            question: question.clone(),
            iron: None,
            yes: view.ask.eat_yes.clone(),
            no: view.ask.eat_no.clone(),
            then: command,
        })))];
    }
    let asked = slot
        .ask
        .as_ref()
        .filter(|_| matches!(what, Do::SellOne | Do::SellAll));
    vec![match asked {
        Some((question, iron)) => Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: view.ask.title.clone(),
            question: question.clone(),
            iron: Some(iron[usize::from(what == Do::SellAll)]),
            yes: view.ask.yes.clone(),
            no: view.ask.no.clone(),
            then: command,
        }))),
        None => Intent::Run(command),
    }]
}

/// What the pointer asks of the bank this frame.
pub fn pointer(view: &BankView, ui: &mut UiState, p: &PointerInput) -> Vec<Intent> {
    let hit = |h: Option<shuyi::ui::frame::Hit>, w| {
        h.filter(|h| h.widget == w)
            .and_then(|h| u16::try_from(h.item).ok())
    };
    if let Some(menu) = &view.menu {
        if let Some(row) = hit(p.clicked, widget::MODAL) {
            ui.bank.menu = None;
            return Do::ALL
                .get(usize::from(row))
                .filter(|_| menu.rows.get(usize::from(row)).is_some_and(|b| b.enabled))
                .map_or_else(Vec::new, |&what| act(view, menu.slot, what));
        }
        if p.clicked.is_some() || p.released {
            ui.bank.menu = None;
            return Vec::new();
        }
        return Vec::new();
    }
    let mut intents = Vec::new();
    if p.moved
        && let Some(n) = hit(p.over, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        see(ui, slot.holding);
    }
    if let Some(n) = hit(p.clicked, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        see(ui, slot.holding);
        ui.bank.picked = Some(slot.holding);
    }
    if let Some(tab) = hit(p.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(0)));
    }
    // A click anywhere but on the search box ends its typing: what was
    // typed stays the search.
    if p.pressed
        && p.over
            .is_none_or(|h| (h.widget, h.item) != (widget::BUTTON, SEARCH_BOX))
    {
        ui.bank.typing = None;
    }
    match p
        .clicked
        .filter(|h| h.widget == widget::BUTTON)
        .map(|h| h.item)
    {
        Some(SEARCH_BOX) => open_search(ui),
        Some(n) => intents.extend(press(view, ui, n.saturating_sub(1))),
        None => {}
    }
    intents
}

/// Presses detail button `n` for the picked slot.
fn press(view: &BankView, ui: &UiState, n: u32) -> Vec<Intent> {
    let Some(detail) = &view.detail else {
        return Vec::new();
    };
    let enabled = usize::try_from(n)
        .ok()
        .and_then(|n| detail.buttons.get(n))
        .is_some_and(|b| b.enabled);
    let at = view
        .slots
        .iter()
        .position(|s| Some(s.holding) == ui.bank.picked);
    match (Do::ALL.get(usize::try_from(n).unwrap_or(usize::MAX)), at) {
        (Some(&what), Some(at)) if enabled => {
            act(view, u16::try_from(at).unwrap_or(u16::MAX), what)
        }
        _ => Vec::new(),
    }
}

/// Opens the item menu of the slot `n` the pointer is on (a right-click).
pub fn menu_at(view: &BankView, ui: &mut UiState, n: u16) {
    if let Some(slot) = view.slot(n) {
        see(ui, slot.holding);
        ui.bank.menu = Some(slot.holding);
    }
}

/// Types into the search box, if it is open: `Done` keeps the search, the
/// box's cancel clears it.
pub fn type_search(ui: &mut UiState, input: &FrameInput<Action>, ctx: &mut Ctx<Data>) {
    let Some(typing) = &mut ui.bank.typing else {
        return;
    };
    let before = ui.bank.query.clone();
    match typing.handle(input, ctx) {
        NameEvent::Open => ui.bank.query = typing.name().to_owned(),
        NameEvent::Done => {
            ui.bank.query = typing.name().to_owned();
            ui.bank.typing = None;
        }
        NameEvent::Cancel => {
            ui.bank.query.clear();
            ui.bank.typing = None;
        }
    }
    if ui.bank.query != before {
        ui.scrolls.remove(&ui.page);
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
        for part in [l.tabs, l.search, l.drawer, l.foot, l.sheet] {
            assert!(part.x >= p.x && part.x + part.w <= p.x + p.w, "{part:?}");
            assert!(part.y >= p.y && part.y + part.h <= p.y + p.h, "{part:?}");
        }
        assert!(l.drawer.x + l.drawer.w < l.sheet.x);
        assert!(l.tabs.x + l.tabs.w <= l.search.x);
        assert_eq!((l.cols(), l.rows()), (8, 6));
        // The last slot is in the drawer, over its foot.
        let last = l.slot(47).px();
        assert!(last.x + last.w <= l.drawer.x + l.drawer.w);
        assert!(last.y + 72 <= l.foot.y, "{last:?} {:?}", l.foot);
    }
}
