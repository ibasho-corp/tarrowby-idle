//! The trap slot's painter (ticket 0737): two straps under the character's bars, which
//! trap and for which foes, their menus, and the strap across the foe that is in one.

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::bank;
use super::workbench::paint_menu;
use crate::pages::step_back::{LINE, RestMenu, StepBackView};
use crate::pages::traps::{CaughtView, KindMenu, KindRow, TrapsView, item};
use crate::shell::modal::hit;
use crate::skin::space::{GAP, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Patch, widget};

/// How tall the straps are.
pub const TALL: i32 = 24;
/// The room of the strap that says for which foes.
const FROM: i32 = 110;
/// The menu of kinds: its width, and a row of it.
const MENU: (i32, i32) = (640, 28);
/// The room of a row's number of traps, and of its quality before that.
const ENDS: [i32; 2] = [44, 76];
/// The room of what a row's trap does.
const DOES: i32 = 272;

/// The slot along `r`: which trap, and for which foes.
// check-text: not a data name, the view's words in the player's language
pub fn slot(kit: &mut Kit<'_>, view: &TrapsView, r: PxRect) {
    let kind = Rect::new(r.x, r.y, r.w - FROM - S1, r.h);
    kit.tag(kind, false);
    let y = kit.middle(Face::Note, kind) - 1;
    let mut x = kind.x + S2;
    if let Some(need) = &view.lack {
        let ink = (Face::Note, Ink::Tan);
        kit.need_words(need, &view.name, ink, (x, y), kind.w - 2 * S2);
        kit.need_hit(need, kind);
    } else {
        let mut right = kind.x + kind.w - S4;
        // The whole name is worth more than the icon.
        let left = view.left.as_ref();
        let left = left.map_or(0, |left| kit.width(Face::Note, left) + S1);
        let room = right - x - left - kit.width(Face::Note, &view.name);
        if let Some(icon) = view.icon.as_ref().filter(|_| room >= S3 + S1) {
            let up = kind.y + (kind.h - S3) / 4 * 2;
            kit.icon(&icon.id, false, Rect::new(x, up, S3, S3));
            x += S3 + S1;
        }
        let ink = if view.out {
            Ink::Danger
        } else {
            Ink::Parchment
        };
        kit.arrow(Rect::new(right, kind.y, S3 + S1, kind.h), true, true);
        if let Some(left) = &view.left {
            right = kit.text_right(Face::Note, left, right, y, ink) - S1;
        }
        let ink = if view.icon.is_none() { Ink::Tan } else { ink };
        let name = kit.fitted(Face::Note, &view.name, right - x);
        kit.text(Face::Note, &name, x, y, ink);
        kit.buf.hit(kind, widget::BUTTON, item::KIND);
    }
    let from = Rect::new(r.x + r.w - FROM, r.y, FROM, r.h);
    kit.tag(from, false);
    let right = from.x + from.w - S4;
    kit.arrow(Rect::new(right, from.y, S3 + S1, from.h), true, true);
    let room = right - from.x - S2;
    let (face, words) = kit.fitted_in(&[Face::Note, Face::Small], &view.from, room);
    let y = kit.middle(face, from) - 1;
    kit.text(face, &words, from.x + S2, y, Ink::Tan);
    kit.buf.hit(from, widget::BUTTON, item::FROM);
}

/// The strap that says at how many wounds the character steps back, across the foot of
/// its portrait `r`.
// check-text: not a data name, the view's words in the player's language
pub fn step_back(kit: &mut Kit<'_>, view: &StepBackView, r: PxRect) {
    let at = Rect::new(r.x, r.y + r.h - TALL, r.w, TALL);
    kit.tag(at, false);
    let right = at.x + at.w - S4;
    if view.open {
        kit.arrow(Rect::new(right, at.y, S3 + S1, at.h), true, true);
        kit.buf.hit(at, widget::BUTTON, LINE);
    }
    let faces = [Face::Note, Face::Small];
    let (face, words) = kit.fitted_in(&faces, &view.words, right - at.x - S2);
    let y = kit.middle(face, at) - 1;
    kit.text(face, &words, at.x + S2, y, Ink::Parchment);
}

/// The menu of the wounds to rest at, under its strap in `r`: the suggestions with what
/// each suits, then the number to type.
// check-text: not a data name, the view's words in the player's language
pub fn rest_menu(kit: &mut Kit<'_>, menu: &RestMenu, r: PxRect) {
    let hits = kit.buf.hits().iter();
    let mut under = hits.filter(|h| (h.widget, h.item) == (widget::BUTTON, LINE));
    let Some(under) = under.next_back().map(|h| h.rect) else {
        return;
    };
    let tall = MENU.1;
    let wounds = menu
        .rows
        .iter()
        .map(|row| kit.width(Face::Action, &row.0.label));
    let wounds = wounds.max().unwrap_or(0) + GAP;
    let suits = menu.rows.iter().map(|row| kit.width(Face::Note, &row.1));
    let suits = suits.max().unwrap_or(0);
    let number = bank::number_width(kit, Face::Action, menu.number.most);
    let own = kit.width(Face::Note, &menu.own) + GAP + number;
    let wide = (wounds + suits).max(own) + 4 * GAP;
    // The title, the suggestions, the number.
    let rows = i32::try_from(menu.rows.len()).unwrap_or(0) + 2;
    // On whole cells, which are what is cleared under it.
    let high = (rows * tall + S1 + 2 * GAP + S3 - 1) / S3 * S3;
    let below = (under.y + under.h + S1 + S3 - 1) / S3 * S3;
    let at = Rect::new(under.x.min(r.x + r.w - wide), below, wide, high);
    kit.clear(at);
    kit.patch(at, Patch::Plain);
    kit.buf.hit(at, widget::MODAL, hit::BOX);
    let mut line = Rect::new(at.x + GAP, at.y + GAP, at.w - 2 * GAP, tall);
    let y = kit.middle(Face::Note, line) - 1;
    kit.text(Face::Note, &menu.title, line.x + GAP, y, Ink::Dim);
    for (item, (row, suits)) in (0..).zip(&menu.rows) {
        line.y += tall;
        if row.lit {
            kit.tag(line, true);
        }
        let ink = if row.lit { Ink::Parchment } else { Ink::Text };
        let y = kit.middle(Face::Action, line) - 1;
        kit.text(Face::Action, &row.label, line.x + GAP, y, ink);
        let y = kit.middle(Face::Note, line) - 1;
        kit.text(Face::Note, suits, line.x + GAP + wounds, y, Ink::Tan);
        kit.buf.hit(line, widget::MODAL, item);
    }
    line.y += tall + S1;
    let y = kit.middle(Face::Note, line) - 1;
    kit.text(Face::Note, &menu.own, line.x + GAP, y, Ink::Tan);
    let field = Rect::new(line.x + line.w - GAP - number, line.y, number, tall);
    let own = (widget::MODAL, hit::NUMBER);
    bank::number(
        kit,
        (&menu.number, None),
        (Face::Action, Ink::Parchment),
        field,
        own,
    );
}

/// The menu of `view` that is open, over the fight in `r`.
pub fn menus(kit: &mut Kit<'_>, view: &TrapsView, r: PxRect) {
    if let Some(menu) = &view.foes {
        paint_menu(kit, menu, r);
    }
    if let Some(menu) = &view.kinds {
        kinds(kit, menu, r);
    }
}

/// The menu of kinds over `r`: under the slot, or over it where there are too many.
// check-text: not a data name, the view's words in the player's language
fn kinds(kit: &mut Kit<'_>, menu: &KindMenu, r: PxRect) {
    let hits = kit.buf.hits().iter();
    let mut under = hits.filter(|h| (h.widget, h.item) == (widget::BUTTON, item::KIND));
    let Some(under) = under.next_back().map(|h| h.rect) else {
        return;
    };
    let rows = i32::try_from(menu.rows.len()).unwrap_or(0) + 1;
    // On whole cells, which are what is cleared under it.
    let tall = (rows * MENU.1 + 2 * GAP + S3 - 1) / S3 * S3;
    let below = (under.y + under.h + S1 + S3 - 1) / S3 * S3;
    let above = (under.y - S1 - tall) / S3 * S3;
    let y = if below + tall > r.y + r.h {
        above
    } else {
        below
    };
    // Whole: a slot near the edge has it to the left.
    let w = MENU.0.min(r.w);
    let x = under.x.min((r.x + r.w - w) / S2 * S2);
    let at = Rect::new(x, y, w, tall);
    kit.clear(at);
    kit.patch(at, Patch::Plain);
    kit.buf.hit(at, widget::MODAL, hit::BOX);
    let line = |n: i32| Rect::new(at.x + GAP, at.y + GAP + n * MENU.1, at.w - 2 * GAP, MENU.1);
    for ((n, item), row) in (0..).zip(0..).zip(&menu.rows) {
        kind_row(kit, row, line(n));
        kit.buf.hit(line(n), widget::MODAL, item);
    }
    let last = line(rows - 1);
    let y = kit.middle(Face::Action, last) - 1;
    kit.link(Face::Action, &menu.make, (last.x + GAP, y), Ink::Copper);
    let item = u32::try_from(menu.rows.len()).unwrap_or(u32::MAX);
    kit.buf.hit(last, widget::MODAL, item);
}

/// A row of the menu of kinds along `r`: what it is, what it does, its quality and how
/// many there are.
// check-text: not a data name, the view's words in the player's language
fn kind_row(kit: &mut Kit<'_>, row: &KindRow, r: PxRect) {
    if row.lit {
        kit.tag(r, true);
    }
    let ink = if row.lit { Ink::Parchment } else { Ink::Text };
    let (y, small) = (
        kit.middle(Face::Action, r) - 1,
        kit.middle(Face::Note, r) - 1,
    );
    let mut x = r.x + GAP;
    if let Some(icon) = &row.icon {
        kit.icon(
            &icon.id,
            false,
            Rect::new(x, r.y + (r.h - S3) / 4 * 2, S3, S3),
        );
        x += S3 + S2;
    }
    let right = r.x + r.w - GAP;
    kit.text_right(Face::Note, &row.count, right, small, Ink::Parchment);
    let ql = right - ENDS[0] - ENDS[1] + S3;
    if let Some((words, band)) = &row.ql {
        kit.quality(Face::Note, *band, words, ql, small);
    }
    let does = ql - DOES;
    let words = kit.fitted(Face::Note, &row.does, DOES - S2);
    kit.text(Face::Note, &words, does, small, Ink::Tan);
    let room = if row.does.is_empty() { right } else { does };
    let faces = [Face::Action, Face::Note];
    let (face, name) = kit.fitted_in(&faces, &row.name, room - S2 - x);
    let y = if face == Face::Note { small } else { y };
    kit.text(face, &name, x, y, ink);
}

/// The trap a foe is in, across the foot of its portrait `r`: it leads to its page of
/// the Almanac.
// check-text: not a data name, the view's words in the player's language
pub fn caught(kit: &mut Kit<'_>, view: &CaughtView, r: PxRect) {
    let at = Rect::new(r.x, r.y + r.h - TALL, r.w, TALL);
    kit.tag(at, true);
    let y = kit.middle(Face::Note, at) - 1;
    let words = kit.fitted(Face::Note, &view.words, at.w - S2);
    kit.text_center(Face::Note, &words, at, y, Ink::Parchment);
    kit.buf.hit(at, widget::ALMANAC, view.leads.hit(0));
}
