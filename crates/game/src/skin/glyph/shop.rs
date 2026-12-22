//! The glyph skin's shop painter (ticket 0406): the shops as tabs
//! (`TAB`), the purse, the offers as rows (`OFFER`, whose item is the
//! offer's place) with their price, growth and stock, and an open quantity
//! picker in the page's middle (`MODAL`, one per button) with its close
//! mark, the page dimmed under it.

use shuyi::prelude::{Cell, GlyphBuffer, Rect};

use super::modal::{DIM, close_mark};
use super::shell::{button, cols, print_to};
use crate::pages::shop::{OfferView, ShopView};
use crate::shell::layout::{Region, Size};
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::{FrameKind, Ink, Look, Skin, icon_over, target, widget};
use crate::view::ScrollView;

/// The price column's width.
const PRICE_COLS: i32 = 16;
/// The growth column's width.
const GROWTH_COLS: i32 = 14;
/// The stock column's width.
const STOCK_COLS: i32 = 10;
/// An offer's rows: its own, and why it can't be bought.
const OFFER_ROWS: i32 = 2;
/// An offer's icon, in cells: 32 pixels square, over both its rows.
const ICON: (i32, i32) = (4, 2);
/// The picker's size in cells.
const PICK: (i32, i32) = (64, 9);

/// How many offers `body` (the page's inside) shows, and how many there
/// are.
pub fn rows(view: &ShopView, body: &Region) -> (usize, usize) {
    let list = (body.cells.h - 2) / OFFER_ROWS;
    (usize::try_from(list.max(0)).unwrap_or(0), view.offers.len())
}

/// Paints `view` in the page's region `page` (its frame included).
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &ShopView,
    scroll: ScrollView,
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let inner = page.framed();
    let parts = inner.split_rows(&[Size::Cells(1), Size::Cells(1), Size::Fill]);
    let top = parts[0].cells;
    let mut x = top.x;
    for (i, tab) in view.tabs.iter().enumerate() {
        let w = cols(&tab.label) + 2;
        let cells = Region::new(Rect::new(x, top.y, w, 1), inner.cell);
        let shown = usize::from(view.tab) == i;
        let ink = if shown {
            buf.fill_rect(
                cells.cells,
                Cell::new(' ', look.ink(Ink::Ground), look.ink(Ink::Ochre)),
            );
            Ink::Ground
        } else {
            Ink::Text
        };
        buf.print_fg(x + 1, top.y, &tab.label, look.ink(ink));
        target(buf, &cells, widget::TAB, u32::try_from(i).unwrap_or(0));
        x += w + 1;
    }
    let coins_x = (top.x + top.w - cols(&view.coins)).max(x);
    buf.print_fg(coins_x, top.y, &view.coins, look.ink(Ink::Ochre));
    let list = super::scroll::paint(Bar::Page, scroll, &parts[2], look, buf);
    let first = usize::from(scroll.first);
    let shown = usize::from(scroll.shown);
    for (i, offer) in view.offers.iter().enumerate().skip(first).take(shown) {
        let y = list.cells.y + i32::try_from(i - first).unwrap_or(0) * OFFER_ROWS;
        let row = Region::new(
            Rect::new(list.cells.x, y, list.cells.w, OFFER_ROWS),
            list.cell,
        );
        offer_row(skin, offer, &row, look, buf);
        target(buf, &row, widget::OFFER, u32::try_from(i).unwrap_or(0));
    }
    if let Some(pick) = &view.pick {
        // The shell paints what stays lit (the sidebar, the header) after.
        buf.fade(DIM);
        let r = page.centered(PICK.0, PICK.1);
        skin.frame(FrameKind::Modal, &r, look, buf);
        target(buf, &r, widget::MODAL, hit::BOX);
        close_mark(&pick.close, &r, look, buf);
        let inner = r.inset(1);
        let (x, end) = (inner.cells.x + 1, inner.right());
        print_to(buf, x, inner.cells.y, end, &pick.name, look.ink(Ink::Ochre));
        print_to(
            buf,
            x,
            inner.cells.y + 2,
            end,
            &pick.total,
            look.ink(Ink::Text),
        );
        let mut bx = x;
        let y = inner.bottom() - 2;
        for (i, b) in pick.buttons.iter().enumerate() {
            let item = u32::try_from(i).unwrap_or(hit::BOX);
            bx = button(b, (bx, y, end), (widget::MODAL, item), look, buf) + 1;
        }
    }
}

/// One offer in its rows `r`: icon, name, then price, growth and stock
/// right-aligned in their columns; why it can't be bought under it.
// check-text: not a data name, the view's words in the player's language
fn offer_row(skin: &dyn Skin, offer: &OfferView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, y, end) = (r.cells.x, r.cells.y, r.right());
    let spent = (!offer.enabled).then_some(Ink::Ash);
    let icon = Rect::new(x + 1, y, ICON.0, ICON.1);
    icon_over(skin, &offer.icon.id, spent, icon, look, buf);
    let tx = x + ICON.0 + 2;
    let cols_start = end - PRICE_COLS - GROWTH_COLS - STOCK_COLS;
    let name_ink = if offer.enabled { Ink::Text } else { Ink::Ash };
    print_to(buf, tx, y, cols_start - 1, &offer.name, look.ink(name_ink));
    let right = |buf: &mut GlyphBuffer, at: i32, w: i32, text: &str, ink: Ink| {
        let tx = (at + w - cols(text) - 1).max(at);
        print_to(buf, tx, y, at + w, text, look.ink(ink));
    };
    right(buf, cols_start, PRICE_COLS, &offer.price, Ink::Ochre);
    if let Some(growth) = &offer.growth {
        right(buf, cols_start + PRICE_COLS, GROWTH_COLS, growth, Ink::Dim);
    }
    if let Some(stock) = &offer.stock {
        right(buf, end - STOCK_COLS, STOCK_COLS, stock, Ink::Dim);
    }
    if let Some(why) = &offer.why {
        print_to(buf, tx, y + 1, cols_start - 1, why, look.ink(Ink::Danger));
    }
}
