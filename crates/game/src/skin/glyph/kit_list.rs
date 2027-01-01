//! The painter of the Tools page's list of tools (`pages/kit_list.rs`, ticket
//! 0667): the kinds in two columns, each with the one in use, and the kind
//! picked on a sheet of vellum beside them.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::press;
use super::cards::TAB_ROWS;
use super::sheet::halves;
use crate::pages::kit_list::{KitDetail, KitRow, KitView, KitWork};
use crate::pages::sheet::{UPGRADE, UPKEEP};
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BUTTON, GAP, LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, widget};

/// The least and the most from one row to the next.
const ROWS: (i32, i32) = (38, 52);
/// What is free under each, of that.
const ROW_GAP: i32 = 2;
/// The picture of the tool told of.
const LARGE: i32 = 88;
/// The least and the most from one line of works to the next.
const WORKS: (i32, i32) = (24, 30);

/// Paints `view` in `body` (the page's inside): its kinds, each a `RECIPE` hit of
/// its place, and beside them the one picked.
pub fn paint(skin: &dyn Skin, view: &KitView, body: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let parts = body.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let r = parts.get(1).copied().unwrap_or(*body).px();
    let r = Rect::new(r.x + S2, r.y + S1, r.w - S3, r.h - S1);
    let mut kit = Kit::new(skin, look, buf);
    let (list, sheet) = halves(r);
    if let Some((detail, at)) = view.detail.as_ref().zip(sheet) {
        told(&mut kit, detail, at);
    }
    let count = i32::try_from(view.rows.len()).unwrap_or(0);
    let rows = (count + 1) / 2;
    // Nothing needs the gap under the last row.
    let tall = list.h + ROW_GAP;
    let step = (tall / rows.max(1)).clamp(ROWS.0, ROWS.1);
    let fit = usize::try_from(2 * (tall / step)).unwrap_or(0);
    kit.left_out(view.rows.len().saturating_sub(fit), list);
    let wide = (list.w - GAP) / 4 * 2;
    // Down the first column, then down the second.
    for (n, (item, own)) in (0..).zip((0..).zip(&view.rows)) {
        let (col, at) = (n / rows, n % rows);
        let at = Rect::new(
            list.x + col * (wide + GAP),
            list.y + at * step,
            wide,
            step - ROW_GAP,
        );
        let picked = usize::try_from(n).is_ok_and(|n| n == view.selected);
        row(&mut kit, own, picked, at);
        kit.buf.hit(at, widget::RECIPE, item);
    }
    // Keeping gear up stands at the right end of the line over the lists, how
    // the game picks between.
    let line = body.px();
    let switch = &view.upkeep.switch;
    let w = kit.button_width(&switch.label);
    let at = Rect::new(line.x + line.w - w - S3, line.y - S1, w, BUTTON);
    kit.button(&switch.label, at, press(switch), (widget::BUTTON, UPKEEP));
    let w = kit.width(Face::Note, &view.rule);
    let y = kit.middle(Face::Note, at);
    kit.text(Face::Note, &view.rule, at.x - S3 - w, y, Ink::Tan);
}

/// A kind over `r`: its tool, its quality, and under its name what its metal
/// gives, that none is held, or by a padlock what opens it.
// check-text: not a data name, the view's words in the player's language
fn row(kit: &mut Kit<'_>, view: &KitRow, picked: bool, r: PxRect) {
    kit.tag(r, picked);
    let icon = Rect::new(r.x + S1, r.y + (r.h - 32) / 2, 32, 32);
    let none = view.ql.is_none();
    kit.icon(&view.icon.id, none, icon);
    let x = icon.x + icon.w + S2;
    let mut right = r.x + r.w - S2;
    if view.locked {
        right -= 14;
        kit.padlock(right, r.y + (r.h - 18) / 2, 1);
        right -= S1;
    }
    if let Some((ql, band)) = &view.ql {
        right -= kit.width(Face::Note, ql) + 22;
        let y = if view.line.is_empty() {
            kit.middle(Face::Note, r)
        } else {
            r.y + S1
        };
        kit.quality(Face::Note, *band, ql, right, y);
        right -= S1;
    }
    // Two lines to a row take the small letters where the large ones don't fit.
    let under = kit.line_height(Face::Note);
    let tall = kit.line_height(Face::Body) + under <= r.h;
    let small = [Face::Body, Face::Note];
    let faces = if view.line.is_empty() || tall {
        &small[..]
    } else {
        &small[1..]
    };
    let (face, name) = kit.fitted_in(faces, &view.name, right - x);
    let ink = if none { Ink::Dim } else { Ink::Parchment };
    let over = kit.line_height(face);
    if view.line.is_empty() {
        kit.text(face, &name, x, kit.middle(face, r) - 1, ink);
        return;
    }
    // Letters stand low in their line: where two lines fill the row, both go up a little.
    let room = r.h - over - under;
    let top = r.y + if room < 4 { room / 2 - 2 } else { room / 2 };
    kit.text(face, &name, x, top, ink);
    // Under the quality too, not under a padlock.
    let end = if view.locked { right } else { r.x + r.w - S2 };
    let line = kit.fitted(Face::Note, &view.line, end - x);
    let ink = if none { Ink::Dim } else { Ink::Tan };
    kit.text(Face::Note, &line, x, top + over, ink);
}

/// The kind `view` tells of on a sheet of vellum over `r`: the tool in use
/// large, what it does, and the works to pick one for, each a `BUTTON` hit of
/// its place.
// check-text: not a data name, the view's words in the player's language
fn told(kit: &mut Kit<'_>, view: &KitDetail, r: PxRect) {
    kit.vellum(r, true);
    let tray = Rect::new(r.x + (r.w - LARGE) / 2, r.y + 38, LARGE, LARGE);
    let rarity = view.held.as_ref().map_or(0, |held| held.rarity);
    let rim = match &view.held {
        Some(_) => Rim::of_rarity(rarity),
        None => Rim::Empty,
    };
    kit.item(&view.icon.id, view.held.is_none(), tray, rim);
    kit.book(view.icon.book, tray);
    let inside = Rect::new(r.x + PAD, 0, r.w - 2 * PAD, LINE);
    let mut y = tray.y + LARGE + S1;
    let faces = [Face::Head, Face::Name, Face::Body];
    let (face, name) = kit.fitted_in(&faces, &view.name, inside.w);
    kit.text_center(face, &name, r, y, Ink::Script);
    y += kit.line_height(face) + S1;
    if let Some(opens) = &view.locked {
        kit.padlock(r.x + r.w / 2 - 14, y, 2);
        y += 36 + S2;
        for line in kit.lines(Face::Body, opens, inside.w) {
            kit.text_center(Face::Body, &line, r, y, Ink::ScriptCoin);
            y += LINE;
        }
    }
    if let Some(held) = &view.held {
        let wide = kit.width(Face::Body, &held.ql) + 22;
        let best = held.best.as_deref().unwrap_or_default();
        let more = if best.is_empty() {
            0
        } else {
            kit.width(Face::Note, best) + S2
        };
        let x = r.x + (r.w - wide - more) / 2;
        let end = kit.quality_in(Face::Body, held.band, &held.ql, (x, y), Ink::Script);
        kit.text(Face::Note, best, end + S2, y + 2, Ink::ScriptCoin);
        y += LINE + S1;
    }
    for words in &view.says {
        for line in kit.lines(Face::Note, words, inside.w) {
            kit.text_center(Face::Note, &line, r, y, Ink::Script);
            y += kit.line_height(Face::Note);
        }
        y += S1;
    }
    y += S1;
    if let Some(lack) = &view.lack {
        let at = Rect::new(inside.x, y, inside.w, BUTTON);
        kit.need_line(
            Some(lack),
            &lack.full,
            (Face::Body, Ink::Script),
            (at.x, at.y),
            at.w,
        );
    }
    if view.held.as_ref().is_some_and(|held| held.upgrades) {
        let at = Rect::new(inside.x, y, inside.w, BUTTON);
        kit.button(&view.upgrade, at, Press::Quiet, (widget::BUTTON, UPGRADE));
        y += BUTTON + S2;
    }
    if view.works.is_empty() {
        return;
    }
    kit.fill(Rect::new(inside.x, y, inside.w, 2), Ink::ScriptRule);
    kit.text(
        Face::Note,
        &view.works_title,
        inside.x,
        y + S1,
        Ink::ScriptCoin,
    );
    y += S1 + kit.line_height(Face::Note) + S1;
    // All work has a line of its own, the skills two to a line, closer where
    // there are many.
    let count = i32::try_from(view.works.len()).unwrap_or(0);
    let lines = 1 + count / 2;
    let step = ((r.y + r.h - S2 - y) / lines).clamp(WORKS.0, WORKS.1);
    let fit = usize::try_from(2 * ((r.y + r.h - y) / step) - 1).unwrap_or(0);
    kit.left_out(view.works.len().saturating_sub(fit), r);
    let half = (inside.w - S1) / 2;
    for (n, (item, own)) in (0..).zip((0..).zip(&view.works)) {
        let at = if n == 0 {
            Rect::new(inside.x, y, inside.w, step - 2)
        } else {
            let x = inside.x + (n - 1) % 2 * (half + S1);
            Rect::new(x, y + (n + 1) / 2 * step, half, step - 2)
        };
        work(kit, own, at);
        kit.buf.hit(at, widget::BUTTON, item);
    }
}

/// A work over `r`: whose it is, and at its right the picture of another tool
/// than all work uses, or whether the game or the player picks for all.
// check-text: not a data name, the view's words in the player's language
fn work(kit: &mut Kit<'_>, view: &KitWork, r: PxRect) {
    kit.tag(r, view.picked);
    let at = kit.middle(Face::Note, r) - 1;
    let ink = if view.picked {
        Ink::Parchment
    } else {
        Ink::Text
    };
    let mut right = r.x + r.w - S2;
    if let Some(icon) = &view.icon {
        right -= 16;
        let tray = Rect::new(right, r.y + (r.h - 16) / 2, 16, 16);
        kit.icon(&icon.id, false, tray);
        right -= S1;
    }
    kit.text_right(Face::Note, &view.choice, right, at, Ink::Tan);
    let name = kit.fitted(Face::Note, &view.name, right - r.x - S2);
    kit.text(Face::Note, &name, r.x + S2, at, ink);
}
