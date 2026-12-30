//! The shop's painter (ticket 0508): under the trader's painted cart, the
//! shops as tabs (`TAB`; one shop is its name alone) and its words; then the
//! offers as patches of leather on the bench, three to a row (`OFFER`, whose
//! item is the offer's place), each its tray, its words, its price and a
//! button; and an open quantity picker in the page's middle, a patch with
//! the counts as tags and the price against the purse (`MODAL`, one per
//! button) and its close mark, the page dimmed under it.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::{number, number_width, press, price};
use super::modal::{DIM, close_mark};
use crate::pages::shop::{BUY, OfferView, QuantityPick, ShopView};
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::space::{BUTTON, GAP, LINE, MARGIN, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Touch, kit, widget};
use crate::view::ScrollView;

/// Offers in a row.
pub const COLS: usize = 3;
/// The least an offer's card is tall.
const CARD_H: i32 = 204;
/// An offer's tray, its icon at five times its size in it.
const TRAY: i32 = 96;
/// Between a hundred of a coin and one of the next.
const IS: &str = "=";
/// The picker's size.
const PICK: (i32, i32) = (520, 288);

/// The offers' part of the page `body` is the inside of: under the line
/// with the shop's name, in whole cells for the scroll bar.
fn list_of(body: &Region) -> Region {
    let (cw, ch) = body.cell;
    let r = body.cells;
    // The page's frame is a row and two columns; the cards need none.
    let page = Rect::new(r.x - 2, r.y - 1, r.w + 4, r.h + 2);
    let side = MARGIN / cw;
    let top = (S2 + TAB + ch - 1) / ch;
    Region::new(
        Rect::new(
            page.x + side,
            page.y + top,
            (page.w - 2 * side).max(0),
            (page.h - top - 1).max(0),
        ),
        body.cell,
    )
}

/// How many rows of offers `body` (the page's inside) shows, and how many
/// there are.
pub fn rows(view: &ShopView, body: &Region) -> (usize, usize) {
    let shown = (list_of(body).px().h + GAP) / (CARD_H + GAP);
    (
        usize::try_from(shown.max(1)).unwrap_or(1),
        view.offers.len().div_ceil(COLS),
    )
}

/// Paints `view` in the page's region `page`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &ShopView,
    scroll: ScrollView,
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let px = page.px();
    let mut kit = Kit::new(skin, look, buf);
    // The cards lie on the bench, not on the page's leather.
    kit.bench(px);
    let (x, right) = (px.x + MARGIN, px.x + px.w - MARGIN);
    let line = Rect::new(x, px.y + S1, right - x, TAB);
    let end = if let [only] = view.tabs.as_slice() {
        let y = kit.middle(Face::Name, line);
        kit.text(Face::Name, &only.label, x, y, Ink::Copper) + S3
    } else {
        let named = (0..).zip(&view.tabs);
        let named = named.map(|(i, tab)| kit::Tab {
            label: &tab.label,
            current: view.tab == i,
            locked: tab.closed.is_some(),
            mark: &tab.mark,
        });
        kit.tabs(named, (x, line.y), right) + S2
    };
    let mut free = right - S4 - S1;
    // What a silver is worth, at the line's end: most prices are in the two.
    let y = kit.middle(Face::Note, line) + 2;
    let one = crate::fmt::COIN_STEP;
    let (count, is) = (one.to_string(), kit.width(Face::Body, IS));
    let w = kit.width(Face::Body, &count) + is + kit.coins_width(Face::Body, one);
    let rate = free - w;
    // Many shops' names and the road's tag leave no room for it.
    let road = view.road.as_ref().map(|r| super::roads::tag_width(&kit, r));
    if road.is_none_or(|road| end + road + S3 <= rate) {
        let at = kit.text(Face::Body, &count, rate, y - 1, Ink::Tan) + 3;
        let at = kit.copper_coin(Face::Body, at, y - 1) + S1;
        let at = kit.text(Face::Body, IS, at, y - 1, Ink::Dim) + S1;
        kit.coins(Face::Body, one, (at, y - 1), Ink::Tan);
        free = rate - S3;
    }
    if let Some(road) = &view.road {
        free = super::roads::tag(&mut kit, road, free, line.y) - S3;
    }
    // Beside several shops' names or the road's tag there may be no room for it: whole or not.
    if kit.width(Face::Note, &view.about) <= free - end {
        kit.text(Face::Note, &view.about, end, y, Ink::Tan);
    }

    let list = super::scroll::paint(skin, Bar::Page, scroll, &list_of(&page.framed()), look, buf);
    let at = list.px();
    let shown = i32::from(scroll.shown).max(1);
    let cols = i32::try_from(COLS).unwrap_or(1);
    // The scroll bar's room is a gap too.
    let w = (at.w - (cols - 1) * GAP) / cols / 2 * 2;
    let h = ((at.h + GAP) / shown - GAP).clamp(CARD_H, CARD_H + S3) / 2 * 2;
    let mut kit = Kit::new(skin, look, buf);
    let first = usize::from(scroll.first) * COLS;
    let most = usize::try_from(shown).unwrap_or(1) * COLS;
    // cut: it scrolls.
    for (n, (i, offer)) in (0..).zip(view.offers.iter().enumerate().skip(first).take(most)) {
        let card = Rect::new(
            at.x + n % cols * (w + GAP),
            at.y + n / cols * (h + GAP),
            w,
            h,
        );
        offer_card(
            &mut kit,
            offer,
            &view.quality,
            card,
            u32::try_from(i).unwrap_or(0),
        );
    }
    if let Some(pick) = &view.pick {
        // The shell paints what stays lit (the sidebar, the header) after.
        kit.buf.fade(DIM);
        let offer = view.offers.iter().find(|o| o.place == pick.offer);
        let at = Rect::new(
            px.x + (px.w - PICK.0) / 2,
            px.y + (px.h - PICK.1) / 2,
            PICK.0,
            PICK.1,
        );
        picker(look, &mut kit, pick, offer, at);
    }
}

/// An item's tray over `r` with its icon.
fn tray(kit: &mut Kit<'_>, offer: &OfferView, r: PxRect) {
    kit.item(&offer.icon.id, !offer.enabled, r, Rim::Common);
}

/// Offer `item` on its card `r`: its tray, then its name, its quality and
/// its words beside it; under a rule its price, what limits it or why it
/// can't be bought, and the button that opens its picker.
// check-text: not a data name, the view's words in the player's language
fn offer_card(kit: &mut Kit<'_>, offer: &OfferView, quality: &str, r: PxRect, item: u32) {
    let kind = if offer.enabled {
        Patch::Rest
    } else {
        Patch::Locked
    };
    kit.patch(r, kind);
    let at = Rect::new(r.x + PAD, r.y + PAD, TRAY, TRAY);
    tray(kit, offer, at);
    if offer.locked && !offer.done {
        kit.padlock(at.x + TRAY - 14, at.y + TRAY - 18, 1);
    }
    let x = r.x + PAD + TRAY + S3;
    let w = r.x + r.w - S3 - x;
    let mut y = r.y + PAD - S1;
    let ink = if offer.enabled {
        Ink::Parchment
    } else {
        Ink::Ash
    };
    let name = kit.fitted(Face::Name, &offer.name, w);
    kit.text(Face::Name, &name, x, y, ink);
    y += kit.line_height(Face::Name);
    if let Some((ql, band)) = &offer.ql {
        let end = kit.quality(Face::Body, *band, ql, x - 2, y);
        kit.text(Face::Note, quality, end + S2 - 2, y + 1, Ink::Dim);
        y += kit.line_height(Face::Body) + 2;
    }
    if let Some(stock) = &offer.stock {
        kit.text(Face::Note, stock, x, y, Ink::Tan);
        y += kit.line_height(Face::Note) + S1;
    }
    let foot = r.y + r.h - PAD - BUTTON;
    let words = Rect::new(x, y, w, foot - S3 - y);
    kit.text_wrapped(Face::Note, &offer.about, words, Ink::Dim);

    kit.rule(r.x + PAD, foot - S3 - 2, r.w - 2 * PAD);
    let label = kit.button_width(&offer.buy) + S3;
    let button = Rect::new(r.x + r.w - PAD - label, foot, label, BUTTON);
    let face = if offer.enabled {
        Press::Main
    } else {
        Press::Off
    };
    kit.button(&offer.buy, button, face, (widget::OFFER, item));
    let left = r.x + PAD;
    let line = Rect::new(left, foot, 0, BUTTON);
    // In the body's face: the display one's figures are old ones, whose 0
    // reads as an o.
    let y = kit.middle(Face::Body, line);
    let price = if offer.enabled { Ink::Ochre } else { Ink::Ash };
    // Why it can't be bought, or how the price grows, beside it.
    let note = match (&offer.why, &offer.growth) {
        (Some(why), _) => Some((why, Ink::Danger)),
        (None, growth) => growth.as_ref().map(|g| (g, Ink::Dim)),
    };
    // Beside a long price there is no room for them: one that can't be paid is
    // red instead.
    let words = note.map_or(0, |(note, _)| kit.width(Face::Note, note));
    let pack = offer.pack.as_ref();
    let packed = pack.map_or(0, |pack| kit.width(Face::Note, pack) + S1);
    let cost = packed + kit.coins_width(Face::Body, offer.copper);
    let bare = offer.lack.is_none() && line.x + cost + S2 + words > button.x - S2;
    let (note, price) = match note {
        Some((_, ink)) if bare => (None, if offer.why.is_some() { ink } else { price }),
        note => (note, price),
    };
    // Of what waits for a level that level is said whole, before the price of many.
    let over = line.x + cost + S2 + words > button.x - S2;
    let end = if pack.is_some() && offer.lack.is_some() && over {
        line.x - S2
    } else if offer.copper == 0 {
        kit.text(Face::Body, &offer.price, line.x, y, price)
    } else {
        if let Some(pack) = pack {
            let y = kit.middle(Face::Note, line) + 1;
            kit.text(Face::Note, pack, line.x, y, price);
        }
        kit.coins(Face::Body, offer.copper, (line.x + packed, y), price)
    };
    // The card first: the pointer over any of it lights it whole.
    kit.buf.hit(r, widget::OFFER, item);
    kit.book(offer.icon.book, at);
    if let Some((note, ink)) = note {
        let room = button.x - S2 - end - S2;
        let y = kit.middle(Face::Note, line) + 1;
        let ink = (Face::Note, ink);
        kit.need_line(offer.lack.as_ref(), note, ink, (end + S2, y), room);
    }
}

/// The quantity picker `pick` over `r`, `offer` what it buys.
// check-text: not a data name, the view's words in the player's language
fn picker(
    look: &Look,
    kit: &mut Kit<'_>,
    pick: &QuantityPick,
    offer: Option<&OfferView>,
    r: PxRect,
) {
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    kit.buf.hit(r, widget::MODAL, hit::BOX);
    close_mark(kit, &pick.close, r);
    if let Some(offer) = offer {
        tray(kit, offer, Rect::new(r.x + PAD, r.y + PAD, TRAY, TRAY));
    }
    let x = r.x + PAD + TRAY + S3;
    let mut y = r.y + PAD - S1;
    let room = r.x + r.w - MARGIN - 44 - x;
    let name = kit.fitted(Face::Head, &pick.name, room);
    kit.text(Face::Head, &name, x, y, Ink::Copper);
    y += kit.line_height(Face::Head);
    if let Some((ql, band)) = offer.and_then(|o| o.ql.as_ref()) {
        kit.quality(Face::Body, *band, ql, x - 2, y);
    }
    if !pick.about.is_empty() {
        let about = kit.fitted(Face::Note, &pick.about, r.x + r.w - PAD - x);
        kit.text(Face::Note, &about, x, y, Ink::Tan);
    }
    // The counts are a choice: tags, the one picked lit.
    let (counts, ends) = pick
        .buttons
        .split_at(usize::from(BUY).min(pick.buttons.len()));
    let y = r.y + PAD + TRAY - TAB;
    let mut at = x;
    for (item, b) in (0..).zip(counts).filter(|(_, b)| !b.label.is_empty()) {
        let w = kit.button_width(&b.label);
        let tag = Rect::new(at, y, w, TAB);
        kit.tag(tag, b.lit);
        let ink = match (b.enabled, b.lit) {
            (false, _) => Ink::Ash,
            (true, true) => Ink::Parchment,
            (true, false) => Ink::Tan,
        };
        let held = b.enabled && look.touch(widget::MODAL, item) == Touch::Down;
        let top = kit.middle(Face::Body, tag) - 1 + if held { 2 } else { 0 };
        kit.text_center(Face::Body, &b.label, tag, top, ink);
        kit.buf.hit(tag, widget::MODAL, item);
        at += w + S2;
    }
    let mut y = r.y + PAD + TRAY + S3;
    kit.rule(r.x + PAD, y, r.w - 2 * PAD);
    y += S2;
    for (n, fact) in pick.facts.iter().enumerate() {
        let line = Rect::new(r.x + PAD, y, r.w - 2 * PAD, LINE);
        let ink = if n == 0 { Ink::Ochre } else { Ink::Tan };
        match fact.coins {
            Some(copper) => price(kit, &fact.label, copper, line, ink),
            None => kit.fact(&fact.label, &fact.value, line, ink),
        }
        y += LINE;
    }
    // The number itself, across from Buy: it can be typed.
    let (own, most) = (&pick.number, pick.number.most);
    let wide = number_width(kit, Face::Body, most);
    let field = Rect::new(r.x + PAD, r.y + r.h - PAD - BUTTON, wide, BUTTON);
    let letters = (Face::Body, Ink::Parchment);
    let click = (widget::MODAL, hit::NUMBER);
    number(kit, (own, None), letters, field, click);
    let (end, at) = (field.x + wide + S2, kit.middle(Face::Body, field));
    kit.text(Face::Body, &format!("/ {most}"), end, at, Ink::Dim);
    let mut right = r.x + r.w - PAD;
    for (item, b) in (u32::from(BUY)..).zip(ends) {
        let w = kit.button_width(&b.label).max(TRAY);
        let button = Rect::new(right - w, r.y + r.h - PAD - BUTTON, w, BUTTON);
        kit.button(&b.label, button, press(b), (widget::MODAL, item));
        right -= w + S2;
    }
}
