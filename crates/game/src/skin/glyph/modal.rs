//! The modals' painter: over the page (one `MODAL` hit, the outside, whose
//! click closes it; [`super::shell`] darkened it by [`DIM`]), a sheet of
//! vellum for a report, which is read, or a patch of leather for a
//! question, which is answered; its title and its close mark at the top,
//! its body, and its buttons along its foot, each a `MODAL` hit of its
//! index.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::{number, number_width, press};
use super::combat::{PORTRAIT, portrait};
use super::shell::cols;
use crate::pages::bank::Fact;
use crate::shell::layout::Region;
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::measure::Label;
use crate::skin::pets::{Pose, is_face};
use crate::skin::space::{BAR, BUTTON, GAP, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, motion, target, widget};
use crate::view::overlay::{
    AllowView, AutoSellRow, AutoSellView, AwayLine, AwayRow, AwayView, FindView, ModalBody,
    ModalView, PetCardView, QuantityView, UsesView, WonView,
};
use crate::view::{ButtonView, ScrollView};

/// How much the page under a modal keeps of its brightness.
pub const DIM: f32 = 0.45;
/// A modal's title and the space under it.
pub const TITLE: i32 = 64;
/// A small modal's width in cells.
const SMALL: i32 = 66;
/// The width of the list of what may be used, whose rows say more.
const LIST: i32 = 82;
/// The picture beside a small modal's words.
const PICTURE: i32 = 72;
/// What a modal's buttons take at its foot.
const FOOT: i32 = BUTTON + PAD + S2;
/// A line of the away report's summary.
const LINE: i32 = 22;
/// A row of its lists: a tray, a name and what of it.
const ROW: i32 = 48;
/// A row's tray.
const TRAY: i32 = 40;
/// The rows of the other list a large haul's tray takes.
const HAUL: usize = 2;
/// What its headline takes, and its lamp's room at the left.
const HEADLINE: i32 = 32;
/// The lamp's width and height, and the space after it.
const LAMP: (i32, i32) = (48 + S3, 88);
/// What the columns' heads take.
const HEADS: i32 = 28;
/// The rows of its lists that show at least, however much there is to say over them.
const LEAST: usize = 2;
/// The lines of a long summary that take a row under the lists.
const LINES: usize = 2;

/// Paints `view` over `under`, in the box `modal` holds at most.
pub fn paint(
    skin: &dyn Skin,
    view: &ModalView,
    under: &Region,
    modal: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    target(buf, under, widget::MODAL, hit::OUTSIDE);
    let report = matches!(
        view.body,
        ModalBody::Away(_) | ModalBody::Find(_) | ModalBody::Pet(_) | ModalBody::Won(_)
    );
    let boxed = if let ModalBody::Away(away) = &view.body {
        away_box(away, modal)
    } else {
        let kit = Kit::new(skin, look, buf);
        let ch = modal.cell.1.max(1);
        let wide = width(&view.body);
        let tall = TITLE + small_height(&kit, &view.body, wide * modal.cell.0) + FOOT;
        let tall = if view.buttons.is_empty() {
            tall - BUTTON
        } else {
            tall
        };
        modal.centered(wide, (tall + ch - 1) / ch)
    };
    let r = boxed.px();
    if r.w < 8 * S3 || r.h < TITLE + FOOT {
        return;
    }
    target(buf, &boxed, widget::MODAL, hit::BOX);
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    if report {
        kit.vellum(r, false);
        heading(&mut kit, &view.title, r, Ink::Script);
    } else {
        kit.patch(r, Patch::Rest);
        heading(&mut kit, &view.title, r, Ink::Copper);
    }
    if let Some(mark) = &view.close {
        close_mark(&mut kit, mark, r);
    }
    let body = Rect::new(
        r.x + PAD + S2,
        r.y + TITLE,
        r.w - 2 * (PAD + S2),
        r.h - TITLE - FOOT,
    );
    match &view.body {
        ModalBody::CatchingUp(bar) => {
            // The lamp kept burning: that is what is being caught up.
            kit.lamp(body.x, body.y - S2, true, r);
            let x = body.x + LAMP.0;
            let w = body.x + body.w - x;
            let words = Rect::new(x, body.y + S2, w, body.h);
            let h = kit.text_wrapped(Face::Body, &bar.note, words, Ink::Parchment);
            let at = Rect::new(x, words.y + h + S2, w, BAR);
            kit.bar(at, bar.done, bar.total, Tone::Work);
        }
        ModalBody::Away(away) => {
            let over = over_lists(away, modal);
            let list = away_summary(&mut kit, away, over, body, r);
            let large = large(away, modal);
            away_lists(skin, away, (large, over), view.scroll, &list, look, buf);
        }
        ModalBody::Find(find) => {
            find_body(&mut kit, find, body, look);
        }
        ModalBody::Uses(uses) => {
            kit.text(Face::Body, &uses.about, body.x, body.y - S2, Ink::Tan);
            use_list(skin, uses, view.scroll, body, look, buf);
        }
        ModalBody::Allow(allow) => {
            let corner = Rect::new(r.x + S4, r.y + S4, TITLE, TITLE);
            kit.book(allow.book, corner);
            allow_words(&mut kit, allow, body);
            allow_list(skin, allow, view.scroll, body, look, buf);
        }
        ModalBody::AutoSell(sells) => auto_sell(&mut kit, sells, body),
        ModalBody::Confirm(confirm) => {
            let mut y = fact_rows(&mut kit, &confirm.facts, body, body.y);
            if !confirm.facts.is_empty() {
                y += S1;
            }
            for line in asked(&kit, &confirm.question, body.w) {
                kit.text_center(Face::Body, &line, body, y, Ink::Parchment);
                y += kit.line_height(Face::Body);
            }
            if let Some(copper) = confirm.copper {
                let x = body.x + (body.w - kit.coins_width(Face::Name, copper)) / 2;
                kit.coins(Face::Name, copper, (x, y + S1), Ink::Ochre);
            }
        }
        ModalBody::Quantity(quantity) => quantity_body(&mut kit, quantity, body),
        ModalBody::Pet(card) => pet_card(&mut kit, card, body, look.now()),
        ModalBody::Won(won) => won_body(&mut kit, won, body),
        ModalBody::StorageFull(lines) => full_body(&mut kit, lines, body),
    }
    let gone = matches!(view.body, ModalBody::Confirm(_));
    buttons(&mut Kit::new(skin, look, buf), &view.buttons, gone, r);
}

/// The lines of `question` in `w`: each of its own begins a new one.
fn asked(kit: &Kit<'_>, question: &str, w: i32) -> Vec<String> {
    let own = question.lines();
    own.flat_map(|line| kit.lines(Face::Body, line, w))
        .collect()
}

/// The count picked of the most it can be, and what that many come to.
fn quantity_body(kit: &mut Kit<'_>, quantity: &QuantityView, body: PxRect) {
    let most = format!("/ {}", quantity.max);
    let own = number_width(kit, Face::Display, quantity.max);
    let wide = own + S2 + kit.width(Face::Body, &most);
    let x = body.x + (body.w - wide) / 2;
    let tall = kit.line_height(Face::Display);
    let field = (widget::MODAL, hit::NUMBER);
    let look = (Face::Display, Ink::Ochre);
    let r = Rect::new(x, body.y, own, tall);
    number(kit, (&quantity.number, None), look, r, field);
    kit.text(Face::Body, &most, x + own + S2, body.y + 24, Ink::Dim);
    let y = body.y + kit.line_height(Face::Display) + S2;
    fact_rows(kit, &quantity.facts, body, y);
}

/// `facts` over `body` from `y`, a line for each: what it says at the left, its number at
/// the right. The y under them.
fn fact_rows(kit: &mut Kit<'_>, facts: &[Fact], body: PxRect, mut y: i32) -> i32 {
    for fact in facts {
        let at = Rect::new(body.x, y, body.w, LINE);
        match fact.coins {
            Some(copper) => {
                kit.price(&fact.label, copper, at, Ink::Ochre);
            }
            None => kit.fact(&fact.label, &fact.value, at, Ink::Parchment),
        }
        y += LINE;
    }
    y
}

/// A line of what a recipe sells, its buttons in it.
const SETTING: i32 = BUTTON + S2;
/// The box of the quality that can be typed.
const QUALITY: i32 = 96;

/// What a recipe sells as it is made, a line for each thing said of it: what it is, how
/// it stands, and at its end its buttons, each a `MODAL` hit from [`hit::SCOPE`] on.
fn auto_sell(kit: &mut Kit<'_>, view: &AutoSellView, body: PxRect) {
    let wide = |row: &AutoSellRow| kit.width(Face::Body, &row.label);
    let labels = view.rows.iter().map(wide).max().unwrap_or(0);
    let (mut item, mut y) = (hit::SCOPE, body.y);
    for row in &view.rows {
        let line = Rect::new(body.x, y, body.w, BUTTON);
        let all: i32 = row
            .buttons
            .iter()
            .map(|b| kit.button_width(&b.label) + S1)
            .sum();
        let mut x = body.x + body.w - all + S1;
        let left = x - S2;
        for button in &row.buttons {
            let at = Rect::new(x, y, kit.button_width(&button.label), BUTTON);
            kit.button(&button.label, at, press(button), (widget::MODAL, item));
            x += at.w + S1;
            item += 1;
        }
        let middle = kit.middle(Face::Body, line);
        kit.text(Face::Body, &row.label, body.x, middle, Ink::Tan);
        let x = body.x + labels + S3;
        if let Some(own) = &row.number {
            let r = Rect::new(x - S2, y, QUALITY, BUTTON);
            let look = (Face::Body, Ink::Parchment);
            let field = (widget::MODAL, hit::NUMBER);
            number(kit, (own, row.ql_band), look, r, field);
            y += SETTING;
            continue;
        }
        let x = match row.ql_band {
            Some(band) => kit.quality(Face::Body, band, &row.value, x, middle),
            None => kit.text(Face::Body, &row.value, x, middle, Ink::Parchment),
        } + S3;
        if let Some(why) = &row.why {
            let why = kit.fitted(Face::Note, why, left - x);
            let middle = kit.middle(Face::Note, line);
            kit.text(Face::Note, &why, x, middle, Ink::Danger);
        }
        y += SETTING;
    }
}

/// The tray of something found.
const FIND: i32 = 104;
/// The most recipes a list of uses shows at once.
const USES: usize = 7;

/// How many of the recipes of `view` show at once in the box `modal` holds.
pub fn use_rows(view: &UsesView, modal: &Region) -> usize {
    let room = (modal.px().h - TITLE - FOOT - LINE - S3) / ROW;
    let room = usize::try_from(room).unwrap_or(0);
    view.rows.len().min(USES).min(room.max(1))
}

/// The full bank's chest, with `lines` beside it.
fn full_body(kit: &mut Kit<'_>, lines: &[String], body: Rect) {
    let tray = Rect::new(body.x, body.y, PICTURE, PICTURE);
    kit.item(CHEST, false, tray, Rim::Common);
    let left = PICTURE + S3;
    let mut at = Rect::new(body.x + left, body.y + S2, body.w - left, body.h);
    for line in lines {
        let h = kit.text_wrapped(Face::Body, line, at, Ink::Parchment);
        at = Rect::new(at.x, at.y + h, at.w, at.h - h);
    }
}

/// What is over the list of what may be used, at the top of `body`: the buttons of
/// what the choice holds for, each a `MODAL` hit from [`hit::SCOPE`] on, and a line.
fn allow_words(kit: &mut Kit<'_>, view: &AllowView, body: Rect) {
    let (mut x, top) = (body.x, body.y - S2);
    if !view.head.is_empty() {
        let line = Rect::new(x, top, body.w, BUTTON);
        kit.text(
            Face::Body,
            &view.head,
            x,
            kit.middle(Face::Body, line),
            Ink::Tan,
        );
        x += kit.width(Face::Body, &view.head) + S3;
    }
    for (item, scope) in (hit::SCOPE..).zip(&view.scopes) {
        let w = kit.button_width(&scope.label).min(body.x + body.w - x);
        let at = Rect::new(x, top, w, BUTTON);
        kit.button(&scope.label, at, press(scope), (widget::MODAL, item));
        x += w + S2;
    }
    let (words, ink) = match &view.warn {
        Some(warn) => (warn, Ink::Danger),
        None => (&view.about, Ink::Tan),
    };
    let words = kit.fitted(Face::Body, words, body.w);
    let y = top + allow_head(view) - LINE;
    kit.text(Face::Body, &words, body.x, y, ink);
}

/// What the buttons and the line over the list of what may be used take.
fn allow_head(view: &AllowView) -> i32 {
    let line = view.scopes.is_empty() || view.warn.is_some() || !view.about.is_empty();
    let buttons = if view.scopes.is_empty() {
        0
    } else {
        BUTTON + S2
    };
    buttons + if line { LINE } else { 0 }
}

/// The most things the list of what may be used shows at once.
const ALLOWS: usize = 9;
/// A row's switch.
const SWITCH: i32 = 56;
/// What a padlock and the gap after it take.
const LOCK: i32 = 20;
/// How tall a row's switch and its "Only this" are.
const SMALL_BUTTON: i32 = 24;

/// How wide a small modal with `body` is, in cells.
const fn width(body: &ModalBody) -> i32 {
    match body {
        ModalBody::Allow(_) | ModalBody::AutoSell(_) => LIST,
        _ => SMALL,
    }
}

/// How many of the things of `view` show at once in the box `modal` holds.
pub fn allow_rows(view: &AllowView, modal: &Region) -> usize {
    let room = (modal.px().h - TITLE - FOOT - allow_head(view) - S3) / ROW;
    let room = usize::try_from(room).unwrap_or(0);
    view.rows.len().min(ALLOWS).min(room.max(1))
}

/// The cells of `body` a list takes under the `head` over it.
fn list_of(body: PxRect, head: i32, (cw, ch): (i32, i32)) -> Region {
    let top = (body.y + head + ch - 1) / ch;
    let tall = ((body.y + body.h) / ch - top).max(0);
    Region::new(Rect::new(body.x / cw, top, body.w / cw, tall), (cw, ch))
}

/// What may be used, in `body` from the row it is scrolled to: each a `MODAL`
/// hit from [`hit::ROW`] on that switches it, with the way to where it is had
/// under its name.
// check-text: not a data name, the view's words in the player's language
fn allow_list(
    skin: &dyn Skin,
    view: &AllowView,
    scroll: ScrollView,
    body: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let list = list_of(body, allow_head(view), buf.spec().cell_px());
    let at = super::scroll::paint(skin, Bar::Modal, scroll, &list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let rows = (hit::ROW..).zip(&view.rows).skip(usize::from(scroll.first));
    let mut y = at.y;
    // cut: it scrolls.
    for (item, row) in rows.take(usize::from(scroll.shown)) {
        let on = row.switch.lit;
        let bright = on || row.bright;
        let r = Rect::new(at.x, y, at.w, ROW - S1);
        kit.tag(r, false);
        kit.buf.hit(r, widget::MODAL, item);
        let tray = Rect::new(r.x + S1, r.y + 2, TRAY, TRAY);
        kit.item(
            &row.icon.id,
            !bright,
            tray,
            if bright { Rim::Common } else { Rim::Empty },
        );
        if row.used {
            let at = (tray.x + TRAY - 20, tray.y + TRAY - 20);
            kit.in_use(Rect::new(at.0, at.1, 16, 16));
        }
        let mark = Rect::new(
            r.x + r.w - S2 - SWITCH,
            r.y + (r.h - SMALL_BUTTON) / 2,
            SWITCH,
            SMALL_BUTTON,
        );
        kit.tag(mark, on);
        let ink = if on { Ink::Moss } else { Ink::Ash };
        let top = kit.middle(Face::Note, mark) - 1;
        kit.text_center(Face::Note, &row.switch.label, mark, top, ink);
        let mut right = mark.x - GAP;
        if let Some(button) = &row.only {
            let wide = kit.width(Face::Note, &button.label) + 2 * S2;
            let only = Rect::new(mark.x - S1 - wide, mark.y, wide, SMALL_BUTTON);
            let press = if button.enabled {
                Press::Quiet
            } else {
                Press::Off
            };
            let own = (widget::MODAL, item - hit::ROW + hit::ONLY);
            kit.button(&button.label, only, press, own);
            right = only.x - GAP;
        }
        if let Some((ql, band)) = &row.ql {
            right -= kit.width(Face::Note, ql) + 22;
            let top = kit.middle(Face::Note, r);
            let ink = if bright { Ink::Text } else { Ink::Dim };
            kit.quality_in(Face::Note, *band, ql, (right, top), ink);
            right -= GAP;
        }
        // The level stands beside the name, and the line under both has all the room.
        let low = right;
        if let Some(level) = &row.level {
            right -= kit.width(Face::Note, &level.words);
            let ink = if level.shut { Ink::Tan } else { Ink::Dim };
            kit.text(Face::Note, &level.words, right, r.y + 4, ink);
            if level.shut {
                right -= LOCK;
                kit.padlock(right, r.y + 2, 1);
            }
            right -= GAP;
        }
        let x = tray.x + TRAY + GAP;
        let name = kit.fitted(Face::Body, &row.name, right - x);
        let ink = if bright { Ink::Parchment } else { Ink::Dim };
        kit.text(Face::Body, &name, x, r.y + 1, ink);
        let words = if row.need.full.is_empty() {
            &row.need.count
        } else {
            &row.need.full
        };
        let ink = (Face::Note, Ink::Tan);
        kit.need_line(Some(&row.need), words, ink, (x, r.y + 21), low - x);
        y += ROW;
    }
}

/// Something found, over `body`: large in its tray, its name and what it does.
// check-text: not a data name, the view's words in the player's language
fn find_body(kit: &mut Kit<'_>, find: &FindView, body: PxRect, look: &Look) {
    let rim = Rim::of_rarity(find.rarity);
    let tray = Rect::new(body.x + (body.w - FIND) / 4 * 2, body.y, FIND, FIND);
    if find.rarity > 2 {
        // A Fabled thing's light comes and goes.
        let glow = 40 + motion::pulse(look.now(), 180, 110);
        let glow = u8::try_from(glow).unwrap_or(u8::MAX);
        kit.glow_in(tray.x + FIND / 2, tray.y + FIND / 2, FIND * 2, glow, body);
    }
    kit.item(&find.icon.id, false, tray, rim);
    let mut y = tray.y + FIND + S2;
    let name = kit.fitted(Face::Head, &find.name, body.w);
    kit.text_center(Face::Head, &name, body, y, Ink::Script);
    y += kit.line_height(Face::Head);
    for line in kit.lines(Face::Body, &find.line, body.w) {
        kit.text_center(Face::Body, &line, body, y, Ink::ScriptDim);
        y += kit.line_height(Face::Body);
    }
}

/// The recipes a rare thing goes in, in `body` from the row it is scrolled
/// to: each a `MODAL` hit from [`hit::ROW`] on.
// check-text: not a data name, the view's words in the player's language
fn use_list(
    skin: &dyn Skin,
    view: &UsesView,
    scroll: ScrollView,
    body: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let list = list_of(body, LINE, buf.spec().cell_px());
    let at = super::scroll::paint(skin, Bar::Modal, scroll, &list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let rows = (hit::ROW..).zip(&view.rows).skip(usize::from(scroll.first));
    let mut y = at.y;
    // cut: it scrolls.
    for (item, row) in rows.take(usize::from(scroll.shown)) {
        let r = Rect::new(at.x, y, at.w, ROW - S1);
        kit.tag(r, false);
        let tray = Rect::new(r.x + S1, r.y + 2, TRAY, TRAY);
        let spent = row.lacks.is_some();
        kit.item(
            &row.icon.id,
            spent,
            tray,
            if spent { Rim::Empty } else { Rim::Common },
        );
        let x = tray.x + TRAY + GAP;
        let right = r.x + r.w - S3;
        let wide = kit.width(Face::Note, &row.note);
        let mid = kit.middle(Face::Note, r);
        kit.text_right(Face::Note, &row.note, right, mid, Ink::Ochre);
        let room = right - wide - GAP - x;
        let name = kit.fitted(Face::Body, &row.name, room);
        let ink = if spent { Ink::Dim } else { Ink::Parchment };
        match &row.lacks {
            None => {
                kit.text(Face::Body, &name, x, kit.middle(Face::Body, r), ink);
            }
            Some(why) => {
                kit.text(Face::Body, &name, x, r.y + 1, ink);
                let why = kit.fitted(Face::Note, why, room);
                kit.text(Face::Note, &why, x, r.y + 21, Ink::Danger);
            }
        }
        kit.buf.hit(r, widget::MODAL, item);
        y += ROW;
    }
}

/// The icon of a full bank.
// check-text: not player text, an icon id
const CHEST: &str = "page.bank";

/// What the body of a small modal `w` wide takes, so its box fits it.
fn small_height(kit: &Kit<'_>, body: &ModalBody, w: i32) -> i32 {
    let w = w - 2 * (PAD + S2);
    match body {
        ModalBody::CatchingUp(_) => LAMP.1,
        ModalBody::Away(_) => 0,
        ModalBody::Confirm(confirm) => {
            let lines = asked(kit, &confirm.question, w).len();
            let price = confirm
                .copper
                .map_or(0, |_| kit.line_height(Face::Name) + S2);
            let facts = nth(confirm.facts.len()) * LINE + nth(confirm.facts.len().min(1)) * S1;
            facts + nth(lines) * kit.line_height(Face::Body) + price
        }
        ModalBody::Find(find) => {
            let lines = kit.lines(Face::Body, &find.line, w).len();
            let lines = i32::try_from(lines).unwrap_or(1) * kit.line_height(Face::Body);
            FIND + S2 + kit.line_height(Face::Head) + lines
        }
        ModalBody::Uses(uses) => {
            let rows = i32::try_from(uses.rows.len().min(USES)).unwrap_or(1);
            LINE + S3 + rows * ROW
        }
        ModalBody::Allow(allow) => {
            let rows = i32::try_from(allow.rows.len().min(ALLOWS)).unwrap_or(1);
            allow_head(allow) + S3 + rows * ROW
        }
        ModalBody::Quantity(quantity) => {
            let facts = i32::try_from(quantity.facts.len()).unwrap_or(0);
            kit.line_height(Face::Display) + facts * LINE + facts.min(1) * S2
        }
        ModalBody::AutoSell(sells) => nth(sells.rows.len()) * SETTING - S2,
        ModalBody::StorageFull(_) => PICTURE,
        ModalBody::Won(won) => PORTRAIT.max(WON.0 + nth(won.goods.len()) * WON.1),
        ModalBody::Pet(card) => {
            let lines = |text: &str| {
                let lines = kit.lines(Face::Body, text, w - PET - S3).len();
                i32::try_from(lines).unwrap_or(1) * kit.line_height(Face::Body)
            };
            let head = kit.line_height(Face::Head) + LINE + S1;
            PET.max(head + lines(&card.about) + S1 + lines(&card.gives))
        }
    }
}

/// What the name, the coins and the line of a great beast beaten take, and each
/// thing it left.
const WON: (i32, i32) = (100, 44);

/// `n` as a place in a row.
fn nth(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(0)
}

/// A great beast beaten over `r`: its portrait, and beside it its name, what it
/// paid, what the win gives for good, and what it left.
// check-text: not a data name, the view's words in the player's language
fn won_body(kit: &mut Kit<'_>, won: &WonView, r: PxRect) {
    let place = format!("place.{}", won.place_id);
    let who = (won.id.as_str(), won.icon.id.as_str());
    portrait(kit, &place, who, false, (r.x, r.y), 0, None);
    let x = r.x + PORTRAIT + S3;
    let room = r.x + r.w - x;
    let name = kit.fitted(Face::Head, &won.name, room);
    kit.text(Face::Head, &name, x, r.y - S1, Ink::Script);
    let y = r.y + kit.line_height(Face::Head);
    kit.coins(Face::Name, won.coins, (x, y), Ink::ScriptCoin);
    let y = y + kit.line_height(Face::Name) + S1;
    let line = kit.fitted(Face::Body, &won.line, room);
    kit.text(Face::Body, &line, x, y, Ink::Script);
    for (n, (icon, count, name)) in won.goods.iter().enumerate() {
        let y = r.y + WON.0 + nth(n) * WON.1;
        let tray = Rect::new(x, y, TRAY, TRAY);
        kit.item(&icon.id, false, tray, Rim::Common);
        let line = Rect::new(x + TRAY + S2 + S1, y, 0, TRAY);
        let y = kit.middle(Face::Body, line);
        let end = kit.text(Face::Body, count, line.x, y, Ink::ScriptCoin) + S2;
        let name = kit.fitted(Face::Body, name, r.x + r.w - end);
        kit.text(Face::Body, &name, end, y, Ink::Script);
    }
}

/// The tray of a pet that came: the pet at four times its size.
const PET: i32 = 136;

/// A pet that came over `r`: large in its tray, and beside it its name, what
/// it is, its sentence and what it gives.
// check-text: not a data name, the view's words in the player's language
fn pet_card(kit: &mut Kit<'_>, card: &PetCardView, r: PxRect, now: u64) {
    let tray = Rect::new(r.x, r.y, PET, PET);
    kit.tray(tray, Rim::Common);
    let pose = kit.pose_of(&card.id, now, true);
    kit.pet(&card.id, pose, false, super::collection::within(tray));
    let x = r.x + PET + S3;
    let w = r.x + r.w - x;
    let mut y = r.y;
    kit.text(Face::Head, &card.name, x, y, Ink::Script);
    y += kit.line_height(Face::Head);
    kit.text(Face::Body, &card.kind, x, y, Ink::ScriptCoin);
    y += LINE + S1;
    let at = Rect::new(x, y, w, r.h);
    y += kit.text_wrapped(Face::Body, &card.about, at, Ink::ScriptDim) + S1;
    let at = Rect::new(x, y, w, r.h);
    kit.text_wrapped(Face::Body, &card.gives, at, Ink::Script);
}

/// `text` broken at spaces into lines of at most `width` characters.
pub fn wrap(text: &str, width: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && cols(&line) + 1 + cols(word) > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// `title` in the middle of the top of `r`, in `ink`.
pub fn heading(kit: &mut Kit<'_>, title: &str, r: PxRect, ink: Ink) {
    let title = kit.fitted(Face::Head, title, r.w - 2 * TITLE);
    kit.text_center(Face::Head, &title, r, r.y + PAD / 2 + 2, ink);
}

/// The close mark `mark` at the top right of `r`: a button, the `MODAL`
/// hit [`hit::CLOSE`].
pub fn close_mark(kit: &mut Kit<'_>, mark: &str, r: PxRect) {
    let at = Rect::new(r.x + r.w - S4 - 22, r.y + 14, 28, 28);
    kit.button(mark, at, Press::Quiet, (widget::MODAL, hit::CLOSE));
}

/// The buttons along the foot of `r`, centred; the first of a question
/// takes something away for good, and says so in rust (`gone`).
fn buttons(kit: &mut Kit<'_>, buttons: &[ButtonView], gone: bool, r: PxRect) {
    let labels: Vec<Label<'_>> = buttons.iter().map(|b| b.label.as_str().into()).collect();
    // Closer together where they would lie on the box's edge.
    let (places, _) = kit.measure().row(&labels, (r.w - 2 * PAD, BUTTON));
    let all = places.last().map_or(0, |last| last.x + last.w);
    let x = r.x + ((r.w - all) / 2).max(PAD) / 2 * 2;
    let y = r.y + r.h - PAD - BUTTON;
    for (item, (one, place)) in (0..).zip(buttons.iter().zip(places)) {
        let press = match (one.enabled, one.lit) {
            (false, _) => Press::Off,
            (true, true) => Press::Main,
            (true, false) if gone && item == 0 => Press::Danger,
            (true, false) => Press::Quiet,
        };
        let at = Rect::new(x + place.x, y + place.y, place.w, BUTTON);
        kit.button(&one.label, at, press, (widget::MODAL, item));
    }
}

/// How many lines of the away report's summary stand over its lists in the box
/// `modal` holds: all of them, or as many as leave [`LEAST`] rows. The others
/// come after the lists.
fn over_lists(view: &AwayView, modal: &Region) -> usize {
    let room = modal.px().h - TITLE - HEADLINE - S3 - HEADS - FOOT;
    let fits = |rows: usize| {
        let rows = i32::try_from(rows).unwrap_or(0);
        usize::try_from((room - rows * ROW) / LINE).unwrap_or(0)
    };
    let all = view.summary.len();
    if all <= fits(view.lines().min(LEAST)) {
        all
    } else {
        fits(LEAST)
    }
}

/// What the away report's summary takes: its headline and its first `lines`,
/// beside the lamp.
fn summary_height(lines: usize) -> i32 {
    let lines = i32::try_from(lines).unwrap_or(0);
    (HEADLINE + lines * LINE).max(LAMP.1)
}

/// What the report takes but for its rows.
fn around(view: &AwayView, modal: &Region) -> i32 {
    let heads = if away_total(view, modal) == 0 {
        0
    } else {
        HEADS
    };
    TITLE + summary_height(over_lists(view, modal)) + S3 + heads + FOOT
}

/// The rows the away report's lists show in the box `modal` holds: what
/// its summary leaves above the buttons.
pub fn away_rows(view: &AwayView, modal: &Region) -> usize {
    usize::try_from(((modal.px().h - around(view, modal)) / ROW).max(0)).unwrap_or(0)
}

/// The rows there are: those of the lists, then what of a long summary found no
/// room over them.
pub fn away_total(view: &AwayView, modal: &Region) -> usize {
    let after = view.summary.len() - over_lists(view, modal);
    view.lines() + after.div_ceil(LINES)
}

/// Whether its things stand large: they are a haul, and the box has room for
/// them all.
fn large(view: &AwayView, modal: &Region) -> bool {
    let things = view.columns()[0].len().saturating_sub(1);
    let whole = over_lists(view, modal) == view.summary.len();
    whole && view.haul() && things * HAUL <= away_rows(view, modal)
}

/// The report's box: as tall as its rows need, `modal` at most.
fn away_box(view: &AwayView, modal: &Region) -> Region {
    let things = view.columns()[0].len().saturating_sub(1);
    let lines = if large(view, modal) {
        view.lines().max(things * HAUL)
    } else {
        away_total(view, modal)
    };
    let rows = i32::try_from(lines).unwrap_or(i32::MAX / ROW).min(64);
    let ch = modal.cell.1.max(1);
    let tall = around(view, modal) + rows * ROW;
    modal.centered(modal.cells.w, (tall + ch - 1) / ch)
}

/// The away report's top in `body`: the lamp, lit if the work goes on, the
/// headline and the first `over` lines under it, and a rule, its light kept on
/// the `sheet`; says the cells left for its lists.
fn away_summary(
    kit: &mut Kit<'_>,
    view: &AwayView,
    over: usize,
    body: PxRect,
    sheet: PxRect,
) -> Region {
    let top = body.y - S2;
    let tall = summary_height(over);
    kit.lamp(body.x, top + (tall - LAMP.1) / 2, view.going, sheet);
    let x = body.x + LAMP.0;
    let room = body.w - LAMP.0;
    let lines = i32::try_from(over).unwrap_or(0);
    let mut y = top + (tall - HEADLINE - lines * LINE) / 2;
    let time = kit.width(Face::Body, &view.time);
    let line = kit.fitted(Face::Name, &view.headline, room - time - S3);
    let end = kit.text(Face::Name, &line, x, y, Ink::Script);
    let base = y + (kit.line_height(Face::Name) - kit.line_height(Face::Body)) / 2 + 2;
    kit.text(Face::Body, &view.time, end + GAP, base, Ink::ScriptCoin);
    y += HEADLINE;
    for line in &view.summary[..over] {
        let line = kit.fitted(Face::Body, line, room);
        kit.text(Face::Body, &line, x, y, Ink::ScriptDim);
        y += LINE;
    }
    let (cw, ch) = kit.buf.spec().cell_px();
    let left = body.x / cw;
    // On the nearest cell, and the rule over it, so its head never lies on it.
    let from = (top + tall + 2 * S2 + ch / 2) / ch * ch;
    if view.lines() > 0 || over < view.summary.len() {
        kit.fill(Rect::new(body.x, from - S2, body.w, 2), Ink::ScriptRule);
    }
    let foot = body.y + body.h;
    let cells = Rect::new(
        left,
        from / ch,
        (body.x + body.w) / cw - left,
        ((foot - from + ch - 1) / ch).max(0),
    );
    Region::new(cells, (cw, ch))
}

/// The away report's two columns in `list`, from the row they are scrolled
/// to: the things, and what was learned; one alone takes the whole width. Under
/// both come the summary's lines from `over` on, which found no room above.
fn away_lists(
    skin: &dyn Skin,
    view: &AwayView,
    (large, over): (bool, usize),
    scroll: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let at = super::scroll::paint(skin, Bar::Modal, scroll, list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    for (row, lines) in (view.lines()..).zip(view.summary[over..].chunks(LINES)) {
        if row < first || row >= first + shown {
            continue;
        }
        let mut y = at.y + HEADS + i32::try_from(row - first).unwrap_or(0) * ROW;
        for line in lines {
            let line = kit.fitted(Face::Body, line, at.w);
            kit.text(Face::Body, &line, at.x, y, Ink::ScriptDim);
            y += LINE;
        }
    }
    if first >= view.lines() && first > 0 {
        return;
    }
    let columns = view.columns();
    let filled = columns.iter().filter(|rows| !rows.is_empty()).count();
    let w = if filled > 1 { (at.w - S4) / 2 } else { at.w };
    let mut x = at.x;
    for (n, lines) in columns.iter().enumerate() {
        let Some((first, rows)) = lines.split_first() else {
            continue;
        };
        if n == 0 && large {
            head(&mut kit, *first, x, at.y);
            let mut y = at.y + HEADS;
            for line in rows {
                if let AwayLine::Row(row) = line {
                    haul(&mut kit, row, Rect::new(x, y, w, ROW * 2));
                    y += ROW * 2;
                }
            }
            x += w + S4;
            continue;
        }
        // What stands over the first row shown stays over the list.
        let from = usize::from(scroll.first).min(rows.len());
        let rest = &rows[from..];
        let own = matches!(rest.first(), Some(AwayLine::Head(_)));
        let mut over = lines[..=from].iter().rev();
        let over = over.find(|l| matches!(l, AwayLine::Head(_)));
        let over = if own { rest.first() } else { over };
        head(&mut kit, *over.unwrap_or(first), x, at.y);
        let mut y = at.y + HEADS;
        let shown = rest.iter().skip(usize::from(own));
        // cut: it scrolls.
        for line in shown.take(usize::from(scroll.shown)) {
            match line {
                AwayLine::Head(_) => head(&mut kit, *line, x, y + ROW - HEADS),
                AwayLine::Row(row) => away_row(&mut kit, row, Rect::new(x, y, w, ROW)),
            }
            y += ROW;
        }
        x += w + S4;
    }
}

/// A list's head at `x`, `y`; nothing for a row.
fn head(kit: &mut Kit<'_>, line: AwayLine<'_>, x: i32, y: i32) {
    if let AwayLine::Head(words) = line {
        kit.text(Face::Action, words, x, y, Ink::ScriptCoin);
    }
}

/// A thing of a short haul over `r`, large: its tray, its count on it, its
/// name and its quality beside it.
// check-text: not a data name, the view's words in the player's language
fn haul(kit: &mut Kit<'_>, row: &AwayRow, r: PxRect) {
    let side = r.h - S2;
    let tray = Rect::new(r.x, r.y, side, side);
    let pet = is_face(&row.icon.id);
    if pet {
        // All of it: a face is drawn for less room.
        kit.tray(tray, Rim::Common);
        kit.pet(&row.id, Pose::Rest, false, super::collection::within(tray));
    } else {
        kit.item(&row.icon.id, false, tray, Rim::Common);
    }
    let x = tray.x + side + S3;
    let room = r.x + r.w - x;
    let top = r.y + (side - 80) / 2;
    if pet {
        let name = kit.fitted(Face::Head, &row.name, room);
        kit.text(Face::Head, &name, x, top + S1, Ink::Script);
        let at = Rect::new(x, top + 38, room, side);
        kit.text_wrapped(Face::Note, &row.value, at, Ink::ScriptDim);
        return;
    }
    kit.text(Face::Display, &row.note, x, top - S2, Ink::Script);
    let name = kit.fitted(Face::Body, &row.name, room);
    kit.text(Face::Body, &name, x, top + 42, Ink::Script);
    told(kit, row, (x, top + 62), room);
}

/// A row of the report over `r`: its icon in a tray, its name and what of
/// it, and how much at its right.
// check-text: not a data name, the view's words in the player's language
fn away_row(kit: &mut Kit<'_>, row: &AwayRow, r: PxRect) {
    kit.item(
        &row.icon.id,
        false,
        Rect::new(r.x, r.y, TRAY, TRAY),
        Rim::of_rarity(row.rarity),
    );
    let right = r.x + r.w - S2;
    let much = kit.width(Face::Body, &row.note);
    let ink = if row.spent {
        Ink::ScriptDim
    } else {
        Ink::Script
    };
    kit.text(Face::Body, &row.note, right - much, r.y + S2, ink);
    let x = r.x + TRAY + S2 + S1;
    let room = right - much - S2 - x;
    let name = kit.fitted(Face::Body, &row.name, room);
    kit.text(Face::Body, &name, x, r.y, ink);
    let y = r.y + kit.line_height(Face::Body) - 2;
    told(kit, row, (x, y), room + S1);
}

/// What of `row`, small from `(x, y)` in `room`, and the coins it was sold for after it.
fn told(kit: &mut Kit<'_>, row: &AwayRow, (x, y): (i32, i32), room: i32) {
    let (face, ink) = (Face::Note, Ink::ScriptDim);
    if row.hold {
        let end = kit.link(face, &row.value, (x, y), ink);
        let tall = kit.line_height(face);
        let at = Rect::new(x - 4, y - 2, end - x + 8, tall + 4);
        return kit.link_to(at, (widget::MODAL, hit::HOLD));
    }
    let Some(paid) = row.paid else {
        kit.need_line(row.lack.as_ref(), &row.value, (face, ink), (x, y), room);
        return;
    };
    let words = kit.fitted(face, &row.value, room - S2 - kit.coins_width(face, paid));
    let end = kit.text(face, &words, x, y, ink);
    kit.coins(face, paid, (end + S2, y), Ink::ScriptCoin);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A report of `things` that came in and `learned` skills.
    fn report(things: usize, learned: usize) -> AwayView {
        let of = |id: &str, n| crate::view::overlay::AwaySection {
            id: id.to_owned(),
            title: String::new(),
            rows: vec![AwayRow::default(); n],
        };
        AwayView {
            summary: vec![String::new(); 3],
            // check-text: not player text, the lists' ids
            sections: vec![of("got", things), of("skills", learned)],
            ..AwayView::default()
        }
    }

    #[test]
    fn large_things_always_fit_over_the_buttons() {
        let modal = Region::new(Rect::new(0, 0, 84, 36), (8, 16));
        for things in 1..8 {
            for learned in 0..20 {
                let view = report(things, learned);
                let rows = away_rows(&view, &modal);
                assert!(
                    !large(&view, &modal) || things * HAUL <= rows,
                    "{things} {learned}"
                );
            }
        }
        assert!(large(&report(2, 8), &modal));
        assert!(!large(&report(4, 8), &modal));
    }

    #[test]
    fn a_long_summary_leaves_room_for_the_lists() {
        let modal = Region::new(Rect::new(0, 0, 84, 36), (8, 16));
        for lines in 0..40 {
            for things in 0..12 {
                let mut view = report(things, 0);
                view.summary = vec![String::new(); lines];
                let rows = away_rows(&view, &modal);
                assert!(rows >= view.lines().min(LEAST), "{lines} {things}");
                let over = over_lists(&view, &modal);
                assert_eq!(away_total(&view, &modal) == view.lines(), over == lines);
                let tall = around(&view, &modal);
                assert!(tall <= modal.px().h, "{lines} {things}: {tall}");
            }
        }
        assert_eq!(over_lists(&report(0, 0), &modal), 3);
    }

    #[test]
    fn words_wrap_at_spaces() {
        // check-text: not player text, test text
        assert_eq!(wrap("aa bb cc", 5), ["aa bb", "cc"]);
        assert_eq!(wrap("", 5), Vec::<String>::new());
        // check-text: not player text, test text
        assert_eq!(wrap("toolongword x", 4), ["toolongword", "x"]);
    }
}
