//! The bank page (architecture §13.6, ticket 0406): every stack and
//! instance as a slot of a grid, a search box, tabs by kind of item, and
//! the picked slot's detail with its sale buttons.
//!
//! A slot is 6 × 3 cells: the item's icon and count, its quality, and a
//! bar of its quality band under them (a thin damage bar for a damaged
//! tool, a frame in its rarity's ink). The engine has no slot grid or 2D
//! focus yet (engine 2354, proposal P10), so the grid is the game's own: a
//! `ListCursor` over its rows and a column beside it.
//!
//! The mouse: a click picks a slot, a right-click opens its item menu (Sell
//! one, Sell all, Sell all of lower quality, Lock), a shift-click (the
//! click's `held` has `Bulk`) sells the whole slot. The keys reach the
//! same: the arrows move over the grid, `Confirm` picks, `ItemMenu` opens
//! the menu, the detail pane's buttons are a region of their own, `Search`
//! types into the search box, and `NextTab`/`PrevTab` change the tab.
//!
//! The item menu and the search box are drawn by the page itself, over the
//! grid: the shell's modal layer (ticket 0405) wasn't on this page's base.

use std::collections::BTreeSet;

use rules::bank_cmd::{BankCmd, in_use, sale_value};
use rules::content::kinds::item::ItemDef;
use rules::state::Rarity;
use rules::units::Ql;
use rules::{Command, Holding, ItemId, Sim};
use serde::Serialize;
use shuyi::prelude::{Ctx, FrameInput};
use shuyi::ui::input::PointerInput;
use shuyi::ui::widgets::list::ListCursor;
use shuyi::ui::widgets::name_entry::{NameBox, NameEvent, NameRules};

use crate::Data;
use crate::fmt::Fmt;
use crate::shell::focus::Focus;
use crate::shell::intent::Intent;
use crate::shell::layout::{Region, Size};
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::stages::Action;
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// A slot's width in cells.
pub const SLOT_W: i32 = 6;
/// A slot's height in cells.
pub const SLOT_H: i32 = 3;
/// The detail pane's width in cells.
pub const DETAIL_COLS: i32 = 40;
/// The search box's width in cells.
pub const SEARCH_COLS: i32 = 30;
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
}

impl Do {
    /// Every one, in order.
    pub const ALL: [Do; 4] = [Do::SellOne, Do::SellAll, Do::SellBelow, Do::Lock];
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
    /// The slot whose item menu is open, and the menu's focused row.
    pub menu: Option<(Holding, u8)>,
    /// The grid's rows: the focused row and the window shown.
    pub rows: ListCursor,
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
    /// The slot the keys are on.
    Focused,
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
    /// How many are held.
    pub count: String,
    /// Its quality, always as a number (colour is never the only cue).
    pub ql: String,
    /// Its rarity's name.
    pub rarity: String,
    /// Its damage, for an instance.
    pub damage: Option<String>,
    /// What one sells for.
    pub each: String,
    /// What the whole slot sells for.
    pub all: String,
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
    /// The first row shown.
    pub scroll: u16,
    /// Slots used and how many there are.
    pub used: (u16, u16),
    /// The slots, as text.
    pub used_text: String,
    /// What everything sellable would sell for, as text.
    pub value: String,
    /// The picked slot's detail.
    pub detail: Option<ItemDetailView>,
    /// An open item menu.
    pub menu: Option<BankMenuView>,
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

/// Where the bank's parts go in the page's region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BankLayout {
    /// The search box.
    pub search: Region,
    /// The tabs, right of it.
    pub tabs: Region,
    /// The line of slots used and the value.
    pub info: Region,
    /// The grid.
    pub grid: Region,
    /// The detail pane.
    pub detail: Region,
}

impl BankLayout {
    /// The bank in `page` (its frame included).
    pub fn of(page: &Region) -> Self {
        let inner = page.inset(1);
        let rows = inner.split_rows(&[Size::Cells(1), Size::Cells(1), Size::Fill]);
        let top = rows[0].split_cols(&[Size::Cells(SEARCH_COLS), Size::Cells(2), Size::Fill]);
        let body = rows[2].split_cols(&[Size::Fill, Size::Cells(1), Size::Cells(DETAIL_COLS)]);
        BankLayout {
            search: top[0],
            tabs: top[2],
            info: rows[1],
            grid: body[0],
            detail: body[2],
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
        let cells = shuyi::prelude::Rect::new(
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

/// The rarity's place, 0 common to 3 fantastic.
fn rarity_rank(r: Rarity) -> u8 {
    match r {
        Rarity::Common => 0,
        Rarity::Rare => 1,
        Rarity::Supreme => 2,
        Rarity::Fantastic => 3,
    }
}

/// The rarity's text key.
// check-text: not player text, text keys
fn rarity_key(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "bank.rarity.common",
        Rarity::Rare => "bank.rarity.rare",
        Rarity::Supreme => "bank.rarity.supreme",
        Rarity::Fantastic => "bank.rarity.fantastic",
    }
}

/// The text key of a detail button or menu row; Lock's says which way.
// check-text: not player text, text keys
fn do_key(what: Do, locked: bool) -> &'static str {
    match what {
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
    Command::Bank(match what {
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
    })
}

/// The bank of `sim`'s world as the player looks at it, laid out by
/// `layout`.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt, layout: &BankLayout) -> BankView {
    let content = &sim.content;
    let bank_ui = &ui.bank;
    let tab = ui.tab().min(u8::try_from(TABS.len() - 1).unwrap_or(0));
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
            (tab == 0 || tab_of(def) == tab)
                && (query.is_empty() || name_of(h.item).to_lowercase().contains(&query))
        })
        .collect();
    let slots: Vec<SlotView> = kept
        .iter()
        .enumerate()
        .map(|(n, h)| slot_view(sim, ui, h, u16::try_from(n).unwrap_or(u16::MAX), fmt))
        .collect();
    let (detail, menu) = detail_and_menu(sim, ui, &all, &slots, text, fmt);
    let used = (sim.world.bank.used(), sim.world.bank.slots);
    let ctx = text.ctx();
    let cols = layout.cols();
    let shown = u16::from(layout.rows());
    let grid_rows = u16::try_from(slots.len())
        .unwrap_or(u16::MAX)
        .div_ceil(u16::from(cols));
    let scroll = u16::try_from(bank_ui.rows.first_shown())
        .unwrap_or(0)
        .min(grid_rows.saturating_sub(shown));
    let searching = bank_ui.typing.is_some();
    let search = match &bank_ui.typing {
        Some(typing) => typing.name().to_owned(),
        None if bank_ui.query.is_empty() => text.get("bank.search_hint"),
        None => bank_ui.query.clone(),
    };
    BankView {
        search,
        searching,
        tabs: TABS
            .iter()
            .map(|id| BankTab {
                id: (*id).to_owned(),
                label: text.get(&format!("bank.tab.{id}")),
            })
            .collect(),
        tab,
        slots,
        cols,
        rows: layout.rows(),
        scroll,
        used,
        used_text: ctx.text_with("bank.used", &[("used", &used.0), ("slots", &used.1)]),
        value: ctx.text_with("bank.value", &[("coins", &fmt.coins(total))]),
        detail,
        menu,
    }
}

/// The slot of `h`, place `n` among the slots shown.
fn slot_view(sim: &Sim, ui: &UiState, h: &Held, n: u16, fmt: &Fmt) -> SlotView {
    let content = &sim.content;
    let bank_ui = &ui.bank;
    let focus = match ui.focus {
        Focus::Body(i) => Some(i),
        _ => None,
    };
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
            (SlotMark::Focused, focus == Some(n)),
        ]
        .into_iter()
        .filter_map(|(mark, on)| on.then_some(mark))
        .collect(),
    }
}

/// The picked slot's detail (its buttons lit where the keys are) and the
/// open item menu.
fn detail_and_menu(
    sim: &Sim,
    ui: &UiState,
    all: &[Held],
    slots: &[SlotView],
    text: &Text<'_>,
    fmt: &Fmt,
) -> (Option<ItemDetailView>, Option<BankMenuView>) {
    let bank_ui = &ui.bank;
    let mut detail = bank_ui
        .picked
        .and_then(|p| all.iter().find(|h| h.holding == p))
        .map(|h| detail(sim, h, all, text, fmt));
    if let (Some(d), Focus::Detail(i)) = (&mut detail, ui.focus)
        && let Some(b) = d.buttons.get_mut(usize::from(i))
    {
        b.focused = true;
    }
    let menu = bank_ui.menu.and_then(|(holding, row)| {
        let at = slots.iter().position(|s| s.holding == holding)?;
        let h = all.iter().find(|h| h.holding == holding)?;
        let mut rows = buttons(sim, h, all, text);
        if let Some(b) = rows.get_mut(usize::from(row)) {
            b.focused = true;
        }
        Some(BankMenuView {
            slot: u16::try_from(at).unwrap_or(u16::MAX),
            rows,
        })
    });
    (detail, menu)
}

/// The buttons of `h`: Sell one, Sell all, Sell lower quality, Lock.
fn buttons(sim: &Sim, h: &Held, all: &[Held], text: &Text<'_>) -> Vec<ButtonView> {
    let can_sell = sellable(sim, h);
    let lower = all
        .iter()
        .any(|o| o.item == h.item && o.ql < h.ql && sellable(sim, o));
    Do::ALL
        .iter()
        .map(|&what| ButtonView {
            label: text.get(do_key(what, h.locked)),
            enabled: match what {
                Do::SellOne | Do::SellAll => can_sell,
                Do::SellBelow => lower,
                Do::Lock => true,
            },
            focused: false,
        })
        .collect()
}

/// The detail of `h`.
fn detail(sim: &Sim, h: &Held, all: &[Held], text: &Text<'_>, fmt: &Fmt) -> ItemDetailView {
    let content = &sim.content;
    let def = content.items.get(h.item);
    let ctx = text.ctx();
    let coins = |n: u64| fmt.coins(sale_value(content, h.item, h.ql, h.damage, n).0);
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
        count: ctx.text_with(
            "bank.count",
            &[(
                "count",
                &fmt.count(i64::try_from(h.count).unwrap_or(i64::MAX)),
            )],
        ),
        ql: ctx.text_with("bank.ql", &[("ql", &fmt.ql(h.ql.0))]),
        rarity: text.get(rarity_key(h.rarity)),
        damage: matches!(h.holding, Holding::Instance(_))
            .then(|| ctx.text_with("bank.damage", &[("damage", &fmt.ql(h.damage.0))])),
        each: ctx.text_with("bank.each", &[("coins", &coins(1))]),
        all: ctx.text_with("bank.all", &[("coins", &coins(h.count))]),
        kept,
        buttons: buttons(sim, h, all, text),
    }
}

/// Marks `holding` seen.
fn see(ui: &mut UiState, holding: Holding) {
    if let Some(seen) = &mut ui.bank.seen {
        seen.insert(holding);
    }
}

/// Focuses slot `n` of `view`, its row in the grid's cursor.
fn focus_slot(view: &BankView, ui: &mut UiState, n: u16) {
    let cols = u16::from(view.cols.max(1));
    ui.focus = Focus::Body(n);
    ui.bank.rows.set_len(usize::from(view.grid_rows()));
    ui.bank.rows = std::mem::take(&mut ui.bank.rows).at(usize::from(n / cols));
    ui.bank.rows.window(usize::from(view.rows));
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
    view.slot(n)
        .map(|slot| Intent::Run(command(what, slot)))
        .into_iter()
        .collect()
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
        if p.moved
            && let Some(row) = hit(p.over, widget::MODAL)
            && let Some((holding, _)) = ui.bank.menu
        {
            ui.bank.menu = Some((holding, u8::try_from(row).unwrap_or(0)));
        }
        return Vec::new();
    }
    let mut intents = Vec::new();
    if p.moved
        && let Some(n) = hit(p.over, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        focus_slot(view, ui, n);
        see(ui, slot.holding);
    }
    if let Some(n) = hit(p.clicked, widget::SLOT)
        && let Some(slot) = view.slot(n)
    {
        focus_slot(view, ui, n);
        see(ui, slot.holding);
        if p.held.contains(Action::Bulk) {
            intents.extend(act(view, n, Do::SellAll));
        } else {
            ui.bank.picked = Some(slot.holding);
        }
    }
    if let Some(tab) = hit(p.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(0)));
        ui.bank.rows = ListCursor::default();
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
    if p.wheel != 0 && hit(p.over, widget::SLOT).is_some() {
        let shown = usize::from(view.rows);
        ui.bank.rows.set_len(usize::from(view.grid_rows()));
        if ui.bank.rows.scroll_by(-p.wheel, shown, |_| true) {
            let cols = u16::from(view.cols.max(1));
            let row = u16::try_from(ui.bank.rows.focus()).unwrap_or(0);
            let col = match ui.focus {
                Focus::Body(i) => i % cols,
                _ => 0,
            };
            ui.focus = Focus::Body(row * cols + col);
        }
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

/// What `action` asks of the bank while the keys' focus is on it; `None`
/// for one it has no use for (Left at the grid's first column goes to the
/// sidebar).
pub fn action(view: &BankView, ui: &mut UiState, action: Action) -> Option<Vec<Intent>> {
    if let Some((holding, row)) = ui.bank.menu {
        let last = u8::try_from(Do::ALL.len() - 1).unwrap_or(0);
        match action {
            Action::UP => ui.bank.menu = Some((holding, row.saturating_sub(1))),
            Action::DOWN => ui.bank.menu = Some((holding, (row + 1).min(last))),
            Action::CONFIRM => {
                ui.bank.menu = None;
                let menu = view.menu.as_ref()?;
                let enabled = menu.rows.get(usize::from(row)).is_some_and(|b| b.enabled);
                let what = *Do::ALL.get(usize::from(row))?;
                return Some(if enabled {
                    act(view, menu.slot, what)
                } else {
                    Vec::new()
                });
            }
            _ => {}
        }
        return Some(Vec::new());
    }
    let tabs = u8::try_from(TABS.len()).unwrap_or(1);
    match action {
        Action::NextTab => return Some(vec![Intent::Tab((view.tab + 1) % tabs)]),
        Action::PrevTab => return Some(vec![Intent::Tab((view.tab + tabs - 1) % tabs)]),
        Action::Search => {
            open_search(ui);
            return Some(Vec::new());
        }
        _ => {}
    }
    match ui.focus {
        Focus::Detail(i) => detail_action(view, ui, i, action),
        _ => grid_action(view, ui, action),
    }
}

/// The keys on the grid: the arrows move, `Confirm` picks, `ItemMenu`
/// opens the menu.
fn grid_action(view: &BankView, ui: &mut UiState, action: Action) -> Option<Vec<Intent>> {
    let cols = u16::from(view.cols.max(1));
    let len = u16::try_from(view.slots.len()).unwrap_or(u16::MAX);
    let at = match ui.focus {
        Focus::Body(i) => i.min(len.saturating_sub(1)),
        _ => 0,
    };
    let to = match action {
        Action::LEFT if at % cols == 0 => return None,
        Action::LEFT => at - 1,
        Action::RIGHT => (at + 1).min(len.saturating_sub(1)),
        Action::UP => at.checked_sub(cols).unwrap_or(at),
        Action::DOWN if at + cols < len => at + cols,
        Action::DOWN => at,
        Action::CONFIRM => {
            if let Some(slot) = view.slot(at) {
                ui.bank.picked = Some(slot.holding);
                see(ui, slot.holding);
            }
            return Some(Vec::new());
        }
        Action::ItemMenu => {
            if let Some(slot) = view.slot(at) {
                ui.bank.menu = Some((slot.holding, 0));
            }
            return Some(Vec::new());
        }
        _ => return None,
    };
    focus_slot(view, ui, to);
    Some(Vec::new())
}

/// The keys on the detail pane: Up and Down over its buttons, `Confirm`
/// presses one.
fn detail_action(
    view: &BankView,
    ui: &mut UiState,
    at: u16,
    action: Action,
) -> Option<Vec<Intent>> {
    let last = u16::try_from(Do::ALL.len() - 1).unwrap_or(0);
    match action {
        Action::UP => ui.focus = Focus::Detail(at.saturating_sub(1)),
        Action::DOWN => ui.focus = Focus::Detail((at + 1).min(last)),
        Action::CONFIRM => return Some(press(view, ui, u32::from(at))),
        _ => return None,
    }
    Some(Vec::new())
}

/// Opens the item menu of the slot `n` the pointer is on (a right-click).
pub fn menu_at(view: &BankView, ui: &mut UiState, n: u16) {
    if let Some(slot) = view.slot(n) {
        focus_slot(view, ui, n);
        ui.bank.menu = Some((slot.holding, 0));
    }
}

/// Closes the menu or the search box, if one is open: what `Cancel` does
/// first on the bank. Says whether it did.
pub fn close(ui: &mut UiState) -> bool {
    ui.bank.menu.take().is_some() || ui.bank.typing.take().is_some()
}

/// Types into the search box, if it is open; says whether it is (then the
/// frame's actions are the box's). `Done` keeps the search, the box's
/// cancel clears it.
pub fn type_search(ui: &mut UiState, input: &FrameInput<Action>, ctx: &mut Ctx<Data>) -> bool {
    let Some(typing) = &mut ui.bank.typing else {
        return false;
    };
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
    ui.bank.rows = ListCursor::default();
    true
}
