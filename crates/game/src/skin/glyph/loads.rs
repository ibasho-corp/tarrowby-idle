//! The painter of the pits and the jars (ticket 0341), a workbench's halves:
//! what can go in down the left, each a `RECIPE` hit; the one picked on a
//! sheet of vellum with what it takes and the ways to fill; and under it the
//! station's rooms side by side on leather, each with its button (all the
//! others `CLOTH` hits, `pages::loads::item`).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::tab_row;
use super::workbench::halves;
use crate::pages::loads::{LoadDetail, LoadRow, LoadsView, RoomState, RoomView, item};
use crate::pages::ware::WareView;
use crate::shell::layout::Region;
use crate::skin::space::{BAR, BUTTON, GAP, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};

/// A row of the list.
const ROW: i32 = 50;
/// A row's tray.
const SMALL: i32 = 40;
/// The tray of the one picked.
const LARGE: i32 = 88;
/// The sheet's height.
const SHEET: i32 = 226;
/// A room's tray.
const TRAY: i32 = 52;

/// Paints `view` in the page's inside `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &LoadsView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    let Some((left, right)) = halves(region) else {
        return;
    };
    let mut kit = Kit::new(skin, look, buf);
    let list = left.px();
    let shown = usize::try_from(list.h / ROW).unwrap_or(0);
    kit.left_out(view.rows.len().saturating_sub(shown), list);
    // cut: the test of what is laid fails if some are left out.
    for ((n, at), row) in (0..).zip(0u32..).zip(view.rows.iter().take(shown)) {
        let r = Rect::new(list.x, list.y + 2 + n * ROW, list.w - S2, ROW - 2);
        load_row(&mut kit, row, at, r, look);
        kit.buf.hit(r, widget::RECIPE, at);
    }
    let r = right.px();
    let sheet = Rect::new(r.x, r.y + 2, r.w, SHEET);
    if let Some(detail) = &view.detail {
        paint_sheet(&mut kit, &view.takes, detail, sheet);
    }
    let y = sheet.y + sheet.h + S2;
    // The switch at the line's end, what the player does here before it.
    let wide = kit.button_width(&view.again.label);
    let switch = Rect::new(r.x + r.w - wide, y, wide, BUTTON);
    let press = if view.again.lit {
        Press::Main
    } else {
        Press::Quiet
    };
    kit.button(
        &view.again.label,
        switch,
        press,
        (widget::CLOTH, item::AGAIN),
    );
    let about = kit.fitted(Face::Note, &view.about, switch.x - S3 - r.x);
    let line = Rect::new(r.x, y, 0, BUTTON);
    kit.text(
        Face::Note,
        &about,
        r.x + S1,
        kit.middle(Face::Note, line),
        Ink::Tan,
    );
    let top = y + BUTTON + S2;
    let count = i32::try_from(view.rooms.len()).unwrap_or(1).max(1);
    let w = (r.w - (count - 1) * S2) / count / 2 * 2;
    for ((n, hit), room) in (0..).zip(item::ROOM..).zip(&view.rooms) {
        let at = Rect::new(r.x + n * (w + S2), top, w, r.y + r.h - top);
        paint_room(&mut kit, room, at, hit);
    }
}

/// What can go in, `row`, over `r`, the list's `item`.
// check-text: not a data name, the view's words in the player's language
fn load_row(kit: &mut Kit<'_>, row: &LoadRow, item: u32, r: PxRect, look: &Look) {
    if row.selected {
        kit.tag(r, true);
    }
    let down = !row.selected && look.touch(widget::RECIPE, item) == Touch::Down;
    let y = r.y + if down { 2 } else { 0 };
    let tray = Rect::new(r.x + S2, y + (r.h - SMALL) / 2, SMALL, SMALL);
    let rim = if row.locked { Rim::Empty } else { Rim::Common };
    kit.item(&row.icon.id, false, tray, rim);
    let (x, right) = (tray.x + SMALL + S2, r.x + r.w - S2);
    let ink = match (row.locked, row.selected) {
        (_, true) => Ink::Parchment,
        (true, false) => Ink::Dim,
        (false, false) => Ink::Text,
    };
    let name = kit.fitted(Face::Body, &row.name, right - x);
    kit.text(Face::Body, &name, x, y + 3, ink);
    let ink = if row.locked { Ink::Dim } else { Ink::Tan };
    let note = kit.fitted(Face::Note, &row.note, right - x);
    let end = kit.text(Face::Note, &note, x, y + 25, ink) + S2;
    if let Some((done, of)) = row.toward
        && end + S3 < right
    {
        kit.line(end, y + 35, right - end, done.into(), of.into());
    }
}

/// The one picked, `d`, over the sheet `r`; what it takes is headed `takes`.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(kit: &mut Kit<'_>, takes: &str, d: &LoadDetail, r: PxRect) {
    kit.vellum(r, false);
    let tray = Rect::new(r.x + PAD, r.y + PAD - 2, LARGE, LARGE);
    kit.item(&d.icon.id, false, tray, Rim::Common);
    kit.book(d.icon.book, tray);
    let x = tray.x + LARGE + S3;
    let right = r.x + r.w - PAD;
    let half = x + (right - x) * 11 / 20;
    let name = kit.fitted(Face::Head, &d.name, right - x);
    kit.text(Face::Head, &name, x, r.y + 10, Ink::Script);
    let top = r.y + 48;
    kit.text(Face::Note, takes, x, top, Ink::ScriptDim);
    for (n, input) in (0..).zip(&d.inputs) {
        let y = top + 20 + n * 40;
        let words = format!("{} × {}", input.item.count, input.item.name);
        let mark = if input.need.chosen { 18 + S2 } else { 0 };
        let words = kit.fitted(Face::Body, &words, half - S3 - mark - x);
        let end = kit.text(Face::Body, &words, x, y, Ink::Script);
        if input.need.chosen {
            kit.sieve(end + S2, y + 3);
        }
        let ink = if input.missing {
            Ink::ScriptDanger
        } else {
            Ink::ScriptDim
        };
        let ink = (Face::Note, ink);
        let room = half - S3 - x;
        kit.need_words(&input.need, &input.held_text, ink, (x, y + 19), room);
        kit.need_hit(&input.need, Rect::new(x - S1, y, room + S1, 38));
    }
    if let Some(ware) = &d.ware {
        let above = i32::try_from(d.inputs.len()).unwrap_or(0);
        let y = top + 20 + above * 40;
        // Under two inputs, clear of the line over the buttons.
        let (y, tall) = if above > 1 { (y - 2, 18) } else { (y, 38) };
        paint_ware(kit, ware, Rect::new(x, y, half - S3 - x, tall));
    }
    for (n, (label, value)) in (0..).zip(&d.facts) {
        let line = Rect::new(half, top + n * 22, right - half, 22);
        kit.fact(label, value, line, Ink::Script);
    }
    let facts = i32::try_from(d.facts.len()).unwrap_or(0);
    if let Some(does) = &d.does {
        let at = Rect::new(half, top + facts * 22 + S1, right - half, 44);
        kit.text_wrapped(Face::Note, does, at, Ink::ScriptDim);
    }
    let foot = r.y + r.h - PAD - BUTTON + S1;
    kit.fill(
        Rect::new(tray.x, foot - S2, right - tray.x, 2),
        Ink::ScriptRule,
    );
    let mut at = tray.x;
    for (hit, view) in (item::FILL..).zip(&d.fill) {
        let w = kit.button_width(&view.label) + S2;
        let press = match (view.enabled, view.lit) {
            (false, _) => Press::Off,
            (true, true) => Press::Main,
            (true, false) => Press::Quiet,
        };
        let button = Rect::new(at, foot, w, BUTTON);
        kit.button(&view.label, button, press, (widget::CLOTH, hit));
        at += w + S2;
    }
    if let Some(why) = &d.why {
        let line = Rect::new(at, foot, 0, BUTTON);
        let y = kit.middle(Face::Note, line);
        let ink = (Face::Note, Ink::ScriptDanger);
        kit.need_line(d.lack.as_ref(), why, ink, (at + S1, y), right - at - S1);
    }
}

/// What it is better with, `ware`, over the row `r`: in one line where there is
/// no room for two.
// check-text: not a data name, the view's words in the player's language
fn paint_ware(kit: &mut Kit<'_>, ware: &WareView, r: PxRect) {
    let ink = if ware.used {
        Ink::Script
    } else {
        Ink::ScriptDim
    };
    let quiet = Ink::ScriptDim;
    if r.h < 38 {
        let room = r.w - kit.width(Face::Note, &ware.short) - S2;
        let taken = kit.link_width(Face::Body, &ware.name).min(room);
        kit.need_words(&ware.need, &ware.name, (Face::Body, ink), (r.x, r.y), room);
        kit.text(Face::Note, &ware.short, r.x + taken + S2, r.y + 3, quiet);
    } else {
        let name = kit.fitted(Face::Body, &ware.name, r.w);
        kit.text(Face::Body, &name, r.x, r.y, ink);
        let words = (Face::Note, quiet);
        kit.need_words(&ware.need, &ware.words, words, (r.x, r.y + 19), r.w);
    }
    kit.need_hit(&ware.need, Rect::new(r.x - S1, r.y, r.w + S1, r.h));
}

/// The room `room` over `r`; its button is the hit `hit`.
// check-text: not a data name, the view's words in the player's language
fn paint_room(kit: &mut Kit<'_>, room: &RoomView, r: PxRect, hit: u32) {
    kit.patch(
        r,
        match room.state {
            RoomState::Busy => Patch::Running,
            RoomState::Shut => Patch::Locked,
            RoomState::Empty | RoomState::Done => Patch::Rest,
        },
    );
    let side = GAP + 2;
    let (x, w) = (r.x + side, r.w - 2 * side);
    let tray = Rect::new(r.x + (r.w - TRAY) / 2, r.y + side - 2, TRAY, TRAY);
    match &room.icon {
        Some(icon) => {
            kit.item(&icon.id, false, tray, Rim::Common);
            kit.count(&room.count, tray.x + TRAY - S1, tray.y + TRAY - 20);
        }
        None => kit.tray(tray, Rim::Empty),
    }
    if room.state == RoomState::Shut {
        kit.padlock(tray.x + (TRAY - 16) / 2, tray.y + (TRAY - 28) / 2, 2);
    }
    let mut y = tray.y + TRAY + S1;
    let title = kit.fitted(Face::Note, &room.title, w);
    kit.text_center(Face::Note, &title, r, y, Ink::Parchment);
    y += 20;
    if let Some(bar) = &room.bar {
        let at = Rect::new(x, y + 1, w, BAR);
        kit.bar(at, bar.done.into(), bar.total.into(), Tone::Work);
        let line = kit.middle(Face::Note, at) - 1;
        kit.text_center(Face::Note, &bar.left, r, line, Ink::Parchment);
    } else {
        let ink = match room.state {
            RoomState::Done => Ink::Danger,
            _ => Ink::Tan,
        };
        for line in kit.some_lines(Face::Note, &room.note, w, 3) {
            kit.text_center(Face::Note, &line, r, y, ink);
            y += 18;
        }
    }
    if let Some(button) = &room.button {
        let at = Rect::new(x, r.y + r.h - side - BUTTON + 2, w, BUTTON);
        let press = if room.state == RoomState::Done {
            Press::Main
        } else {
            Press::Quiet
        };
        kit.button(&button.label, at, press, (widget::CLOTH, hit));
    }
}
