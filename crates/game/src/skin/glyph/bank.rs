//! The glyph skin's bank painter (ticket 0406): the search box (a
//! `BUTTON` hit, item 0), the tabs (`TAB`), the slots used and the value,
//! the grid's slots in the window shown (`SLOT`, whose item is the slot's
//! place among the view's slots), the detail pane and its buttons
//! (`BUTTON`, items 1 on), and an open item menu beside its slot (`MODAL`,
//! one per row).
//!
//! A slot is a card frame round its icon, its count over the icon's foot,
//! its quality under it, and a pixel bar of its quality band along its foot, a thinner red
//! one under it for damage; a rarity is a pixel frame in its ink, a lock a pip in the
//! top-right corner, a new slot a pip in the top-left, the picked slot a
//! lit ground.

use shuyi::prelude::{Cell, GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay};

use super::hover::outline;
use super::modal::close_mark;
use super::shell::{cols, print_to};
use crate::pages::bank::{BankLayout, BankView, SEARCH_BOX, SLOT_H, SLOT_W, SlotMark, SlotView};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::{FrameKind, Ink, Look, Skin, icon_over, target, widget};
use crate::view::{ButtonView, ScrollView};

/// The item menu's width in cells.
const MENU_COLS: i32 = 26;
/// The rows of the item menu that aren't its buttons: its edges, and the
/// close mark's.
const MENU_OTHER_ROWS: i32 = 3;
/// The picked item's icon, in cells: 96 pixels square.
const LARGE: (i32, i32) = (12, 6);
/// The search box's mark while it takes typing.
const CARET: &str = "_";

/// The ink of a rarity's frame, `None` for common.
fn rarity_ink(rarity: u8) -> Option<Ink> {
    match rarity {
        0 => None,
        1 => Some(Ink::QlBlue),
        2 => Some(Ink::QlPurple),
        _ => Some(Ink::QlGold),
    }
}

/// Where `view`'s open item menu goes, slot `first` the first shown:
/// beside its slot, inside the grid
/// and the detail pane.
pub fn menu_region(view: &BankView, first: usize, layout: &BankLayout) -> Option<Region> {
    let menu = view.menu.as_ref()?;
    let n = usize::from(menu.slot).checked_sub(first)?;
    let slot = layout.slot(i32::try_from(n).ok()?);
    let h = i32::try_from(menu.rows.len()).unwrap_or(0) + MENU_OTHER_ROWS;
    let x = if slot.right() + MENU_COLS <= layout.detail.right() {
        slot.right()
    } else {
        slot.cells.x - MENU_COLS
    };
    let y = slot.cells.y.min(layout.grid.bottom() - h);
    Some(Region::new(Rect::new(x, y, MENU_COLS, h), layout.grid.cell))
}

/// Whether `a` and `b` share a cell.
fn overlaps(a: &Region, b: &Region) -> bool {
    a.cells.x < b.right()
        && b.cells.x < a.right()
        && a.cells.y < b.bottom()
        && b.cells.y < a.bottom()
}

/// Paints `view` in the page's parts `layout`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &BankView,
    scroll: ScrollView,
    layout: &BankLayout,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    search(view, &layout.search, look, buf);
    tabs(view, &layout.tabs, look, buf);
    let info = layout.info.cells;
    print_to(
        buf,
        info.x,
        info.y,
        info.x + info.w,
        &view.used_text,
        look.ink(Ink::Dim),
    );
    let x = (info.x + info.w - cols(&view.value)).max(info.x);
    buf.print_fg(x, info.y, &view.value, look.ink(Ink::Ochre));
    let first = usize::from(scroll.first) * usize::from(view.cols);
    let menu = menu_region(view, first, layout);
    let shown = usize::from(view.rows) * usize::from(view.cols);
    for (n, slot) in view.slots.iter().enumerate().skip(first).take(shown) {
        let r = layout.slot(i32::try_from(n - first).unwrap_or(0));
        let under = menu.as_ref().is_some_and(|m| overlaps(m, &r));
        paint_slot(skin, slot, &r, !under, look, buf);
        target(buf, &r, widget::SLOT, u32::try_from(n).unwrap_or(u32::MAX));
    }
    super::scroll::paint(Bar::Page, scroll, &layout.grid, look, buf);
    detail(skin, view, &layout.detail, look, buf);
    if let (Some(menu), Some(r)) = (&view.menu, menu) {
        skin.frame(FrameKind::Modal, &r, look, buf);
        target(buf, &r, widget::MODAL, hit::BOX);
        close_mark(&menu.close, &r, look, buf);
        let i = r.inset(1).cells;
        let under = Region::new(Rect::new(i.x, i.y + 1, i.w, i.h - 1), r.cell);
        rows(&menu.rows, &under, widget::MODAL, 0, look, buf);
    }
}

/// The search box: its words, a caret while it takes typing.
fn search(view: &BankView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let ground = if view.searching { Ink::Lit } else { Ink::Well };
    buf.fill_rect(
        r.cells,
        Cell::new(' ', look.ink(Ink::Text), look.ink(ground)),
    );
    let ink = if view.searching {
        Ink::Ground
    } else {
        Ink::Dim
    };
    let end = print_to(
        buf,
        r.cells.x + 1,
        r.cells.y,
        r.right(),
        &view.search,
        look.ink(ink),
    );
    if view.searching {
        buf.print_fg(end, r.cells.y, CARET, look.ink(Ink::Ground));
    }
    target(buf, r, widget::BUTTON, SEARCH_BOX);
}

/// The tabs left to right, the shown one lit.
fn tabs(view: &BankView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let mut x = r.cells.x;
    for (i, tab) in view.tabs.iter().enumerate() {
        let w = cols(&tab.label) + 2;
        if x + w > r.right() {
            break;
        }
        let cells = Region::new(Rect::new(x, r.cells.y, w, 1), r.cell);
        let shown = usize::from(view.tab) == i;
        if shown {
            buf.fill_rect(
                cells.cells,
                Cell::new(' ', look.ink(Ink::Ground), look.ink(Ink::Ochre)),
            );
        }
        let ink = if shown { Ink::Ground } else { Ink::Text };
        buf.print_fg(x + 1, r.cells.y, &tab.label, look.ink(ink));
        target(buf, &cells, widget::TAB, u32::try_from(i).unwrap_or(0));
        x += w + 1;
    }
}

/// One slot in `r`; its pixel marks only when `marks` (not under a menu).
fn paint_slot(
    skin: &dyn Skin,
    slot: &SlotView,
    r: &Region,
    marks: bool,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let inner = Rect::new(r.cells.x, r.cells.y, SLOT_W - 1, SLOT_H);
    let cell = Region::new(inner, r.cell);
    let kind = if slot.has(SlotMark::Selected) {
        FrameKind::Active
    } else {
        FrameKind::Card
    };
    skin.frame(kind, &cell, look, buf);
    let (x, y, end) = (inner.x + 1, inner.y + 3, inner.x + inner.w - 1);
    let px = cell.px();
    let icon = Rect::new(px.x, px.y + 5, px.w, 3 * r.cell.1);
    skin.icon_in(&slot.icon.id, None, icon, look, buf);
    let count_x = (end - cols(&slot.count)).max(x);
    print_to(buf, x, y, end, &slot.ql, look.ink(Ink::of_ql(slot.ql_raw)));
    if !slot.count.is_empty() {
        // Over the icon's foot, on a plate of its own so it reads.
        let plate = Rect::new(count_x, y - 1, cols(&slot.count), 1);
        let plate = Region::new(plate, r.cell).px();
        buf.add_overlay(Overlay::new(plate, look.ink(Ink::Well), Layer::Under));
        buf.print_fg(count_x, y - 1, &slot.count, look.ink(Ink::Parchment));
    }
    if !marks {
        return;
    }
    let foot = px.y + px.h - r.cell.1;
    let bar = Rect::new(px.x + 8, foot + 1, px.w - 16, 3);
    // The band is the cue (the number is above it): a full bar in its ink.
    skin.bar(bar, 1, 1, Ink::of_ql(slot.ql_raw), look, buf);
    if let Some(damage) = slot.damage {
        let thin = Rect::new(px.x + 8, foot + 5, px.w - 16, 1);
        skin.bar(thin, u32::from(damage), 100, Ink::Danger, look, buf);
    }
    let (pip, edge) = (4, 8);
    if slot.has(SlotMark::Locked) {
        let at = Rect::new(px.x + px.w - pip - edge, px.y + edge, pip, pip);
        buf.add_overlay(Overlay::new(at, look.ink(Ink::Iron), Layer::Over));
    }
    if slot.has(SlotMark::New) {
        let at = Rect::new(px.x + edge, px.y + edge, pip, pip);
        buf.add_overlay(Overlay::new(at, look.ink(Ink::Moss), Layer::Over));
    }
    if let Some(ink) = rarity_ink(slot.rarity) {
        outline(cell.px(), look.ink(ink), buf);
    }
}

/// Buttons as rows of `r`, each a hit of `widget` from `first`, a
/// disabled one spent.
fn rows(
    buttons: &[ButtonView],
    r: &Region,
    widget: shuyi::ui::frame::WidgetKey,
    first: u32,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    for (i, b) in buttons.iter().enumerate() {
        let y = r.cells.y + i32::try_from(i).unwrap_or(0);
        if y >= r.bottom() {
            break;
        }
        let row = Region::new(Rect::new(r.cells.x, y, r.cells.w, 1), r.cell);
        let ink = if b.enabled { Ink::Text } else { Ink::Ash };
        print_to(
            buf,
            row.cells.x + 1,
            y,
            row.right(),
            &b.label,
            look.ink(ink),
        );
        let item = first + u32::try_from(i).unwrap_or(0);
        target(buf, &row, widget, item);
    }
}

/// The detail pane: the picked slot's item, its numbers and its buttons.
// check-text: not a data name, the view's words in the player's language
fn detail(skin: &dyn Skin, view: &BankView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    skin.frame(FrameKind::Panel, r, look, buf);
    let Some(d) = &view.detail else {
        return;
    };
    let inner = r.framed();
    let (x, end) = (inner.cells.x, inner.right());
    let mut y = inner.cells.y;
    let icon = Rect::new(x + (end - x - LARGE.0) / 2, y, LARGE.0, LARGE.1);
    icon_over(skin, &d.icon.id, None, icon, look, buf);
    y += LARGE.1 + 1;
    print_to(buf, x, y, end, &d.name, look.ink(Ink::Ochre));
    y += 1;
    print_to(buf, x, y, end, &d.about, look.ink(Ink::Dim));
    y += 2;
    let mut lines = vec![
        (&d.count, Ink::Text),
        (&d.ql, Ink::Text),
        (&d.rarity, Ink::Text),
    ];
    if let Some(damage) = &d.damage {
        lines.push((damage, Ink::Text));
    }
    lines.push((&d.each, Ink::Ochre));
    lines.push((&d.all, Ink::Ochre));
    if let Some(kept) = &d.kept {
        lines.push((kept, Ink::Iron));
    }
    for (line, ink) in lines {
        print_to(buf, x, y, end, line, look.ink(ink));
        y += 1;
    }
    y += 1;
    let at = Region::new(Rect::new(x, y, inner.cells.w, inner.bottom() - y), r.cell);
    rows(&d.buttons, &at, widget::BUTTON, 1, look, buf);
}
