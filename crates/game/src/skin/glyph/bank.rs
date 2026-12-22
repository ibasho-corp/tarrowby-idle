//! The glyph skin's bank painter (ticket 0406): the search box (a
//! `BUTTON` hit, item 0), the tabs (`TAB`), the slots used and the value,
//! the grid's slots in the window shown (`SLOT`, whose item is the slot's
//! place among the view's slots), the detail pane and its buttons
//! (`BUTTON`, items 1 on), and an open item menu beside its slot (`MODAL`,
//! one per row).
//!
//! A slot is a tray: its rim is the item's rarity or, lit, the pick; in it
//! the icon, the count at its top right and the quality at its foot, a red
//! line under it for damage; a stud at its top left for what is new, a
//! small plate for a lock.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::modal::close_mark;
use super::shell::{cols, print_to};
use crate::pages::bank::{BankLayout, BankView, SEARCH_BOX, SlotMark, SlotView};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::space::{S2, S3, TAB};
use crate::skin::{Face, FrameKind, Ink, Kit, Look, Rim, Skin, icon_over, target, widget};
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
    let mut kit = Kit::new(skin, look, buf);
    search(&mut kit, view, &layout.search);
    let tabs = layout.tabs.px();
    let named = (0..).zip(&view.tabs);
    let named = named.map(|(i, tab)| (tab.label.as_str(), view.tab == i));
    kit.tabs(named, (tabs.x, tabs.y - 2), tabs.x + tabs.w);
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
        let mut kit = Kit::new(skin, look, buf);
        paint_slot(&mut kit, slot, &r, !under);
        let px = r.px();
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        buf.hit(Rect::new(px.x, px.y, 72, 72), widget::SLOT, item);
    }
    super::scroll::paint(skin, Bar::Page, scroll, &layout.grid, look, buf);
    detail(skin, view, &layout.detail, look, buf);
    if let (Some(menu), Some(r)) = (&view.menu, menu) {
        skin.frame(FrameKind::Modal, &r, look, buf);
        target(buf, &r, widget::MODAL, hit::BOX);
        close_mark(&mut Kit::new(skin, look, buf), &menu.close, r.px());
        let i = r.inset(1).cells;
        let under = Region::new(Rect::new(i.x, i.y + 1, i.w, i.h - 1), r.cell);
        rows(&menu.rows, &under, widget::MODAL, 0, look, buf);
    }
}

/// The search box: its words, a caret while it takes typing.
fn search(kit: &mut Kit<'_>, view: &BankView, r: &Region) {
    let px = r.px();
    let at = Rect::new(px.x, px.y - 2, px.w, TAB);
    let (rim, ink) = if view.searching {
        (Rim::Picked, Ink::Parchment)
    } else {
        (Rim::Empty, Ink::Dim)
    };
    kit.tray(at, rim);
    let caret = if view.searching { CARET } else { "" };
    let words = format!("{}{caret}", view.search);
    let words = kit.fitted(Face::Note, &words, at.w - 2 * S3);
    let y = kit.middle(Face::Note, at);
    kit.text(Face::Note, &words, at.x + S3, y, ink);
    kit.buf.hit(at, widget::BUTTON, SEARCH_BOX);
}

/// One slot in `r`: its tray, its rim the item's rarity, the icon, the
/// count over its top and the quality along its foot; its marks only when
/// `marks` (not under a menu).
fn paint_slot(kit: &mut Kit<'_>, slot: &SlotView, r: &Region, marks: bool) {
    let px = r.px();
    let at = Rect::new(px.x, px.y, 72, 72);
    let rim = if slot.has(SlotMark::Selected) {
        Rim::Picked
    } else {
        Rim::of_rarity(slot.rarity)
    };
    kit.tray(at, rim);
    kit.icon(&slot.icon.id, false, Rect::new(at.x + 12, at.y + 2, 48, 48));
    let band = slot.ql_band;
    kit.quality(Face::Note, band, &slot.ql, at.x + 4, at.y + 50);
    if !slot.count.is_empty() {
        let x = at.x + 66 - kit.width(Face::Body, &slot.count);
        kit.text_on_scene(Face::Body, &slot.count, x, at.y + 2, Ink::Parchment);
    }
    if !marks {
        return;
    }
    if let Some(damage) = slot.damage {
        let w = (at.w - S3) * i32::from(damage).min(100) / 100;
        kit.fill(Rect::new(at.x + S2, at.y + 68, w, 2), Ink::Danger);
    }
    if slot.has(SlotMark::Locked) {
        kit.fill(Rect::new(at.x + 6, at.y + 34, 8, 8), Ink::Shade);
        kit.fill(Rect::new(at.x + 7, at.y + 35, 6, 6), Ink::Iron);
    }
    if slot.has(SlotMark::New) {
        kit.new_mark(at.x + 6, at.y + 6);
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
