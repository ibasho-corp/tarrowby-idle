//! The homestead's painter (ticket 0335): the stations down the left, each a
//! `RECIPE` hit; the one picked on a sheet of vellum, what it gives now; under
//! it a patch of leather with its fire (a tag a fuel) or its loads (a bar a
//! room); and at the foot its next grade: what the rest takes in trays, how
//! far it is, and the button. Every button is a `HOMESTEAD` hit
//! ([`item`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::tip;
use super::live;
use super::scroll::height;
use crate::pages::homestead::{
    FireView, FuelView, HomesteadView, LoadsView, NeedView, NextView, RoomView, StationView,
    TrayRow, item,
};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, GAP, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};
use crate::view::ScrollView;

/// The list's width in cells, a workbench's.
const LIST_COLS: i32 = super::workbench::LIST_COLS;
/// The rows of cells a station takes in the list.
const ROW: i32 = 3;
/// A station's tray in the list.
const SMALL: i32 = 40;
/// The tray of the one picked.
const LARGE: i32 = 104;
/// The sheet's height.
const SHEET: i32 = LARGE + 2 * PAD - 4;
/// The foot's height, where the next grade is.
const FOOT: i32 = 176;
/// The button.
const PRESS: (i32, i32) = (124, 44);
/// A room's button.
const TAKE: (i32, i32) = (104, 30);
/// A fuel's height.
const FUEL: i32 = 32;

/// The list's part of the page's inside `region`, and the detail's.
fn halves(region: &Region) -> Option<(Region, Region)> {
    let halves = region.split_cols(&[Size::Cells(LIST_COLS), Size::Cells(1), Size::Fill]);
    Some((*halves.first()?, *halves.get(2)?))
}

/// How many stations the page's inside `region` lists at once, and how many
/// there are.
pub fn rows(view: &HomesteadView, region: &Region) -> (usize, usize) {
    let each = usize::try_from(ROW).unwrap_or(1);
    (height(region) / each, view.trays.len())
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &HomesteadView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let Some((left, right)) = halves(region) else {
        return;
    };
    let list = super::scroll::paint(skin, Bar::Page, scroll, &left, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let first = usize::from(scroll.first);
    let shown = view.trays.iter().enumerate().skip(first);
    // cut: it scrolls.
    for (at, (n, row)) in (0..).zip(shown.take(usize::from(scroll.shown))) {
        let c = list.cells;
        let r = Region::new(Rect::new(c.x, c.y + at * ROW, c.w, ROW), list.cell).px();
        let r = Rect::new(r.x, r.y + 2, r.w - S2, r.h - 2);
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        station(&mut kit, row, item, r, look);
        kit.buf.hit(r, widget::RECIPE, item);
    }
    let Some(d) = &view.detail else {
        return;
    };
    let r = right.px();
    let sheet = Rect::new(r.x, r.y + 2, r.w, SHEET);
    let foot = if d.next.is_some() { FOOT } else { 0 };
    let top = sheet.y + sheet.h + GAP;
    let middle = Rect::new(r.x, top, r.w, r.y + r.h - foot - GAP - top);
    if d.fire.is_some() || d.loads.is_some() {
        let mut kit = Kit::new(skin, look, buf);
        let burns = d.fire.as_ref().is_some_and(|f| f.burning.is_some());
        kit.patch(middle, if burns { Patch::Running } else { Patch::Plain });
        let inside = Rect::new(
            middle.x + PAD,
            middle.y + GAP,
            middle.w - 2 * PAD,
            middle.h - 2 * GAP,
        );
        if let Some(fire) = &d.fire {
            paint_fire(&mut kit, fire, inside);
        } else if let Some(loads) = &d.loads {
            paint_loads(&mut kit, loads, inside);
        }
    }
    if let Some(next) = &d.next {
        let at = Rect::new(r.x, r.y + r.h - FOOT, r.w, FOOT);
        paint_next(skin, next, at, look, buf);
    }
    paint_sheet(&mut Kit::new(skin, look, buf), view, d, sheet);
}

/// The station `row` over `r`, the list's `item`: what isn't built is dim.
// check-text: not a data name, the view's words in the player's language
fn station(kit: &mut Kit<'_>, row: &TrayRow, item: u32, r: PxRect, look: &Look) {
    if row.selected {
        kit.tag(r, true);
    }
    let down = !row.selected && look.touch(widget::RECIPE, item) == Touch::Down;
    let y = r.y + if down { 2 } else { 0 };
    let tray = Rect::new(r.x + S2, y + (r.h - SMALL) / 2, SMALL, SMALL);
    let rim = match (row.absent, row.progress.is_some()) {
        (_, true) => Rim::Picked,
        (true, false) => Rim::Empty,
        (false, false) => Rim::Common,
    };
    kit.item(&row.icon.id, row.absent, tray, rim);
    let x = tray.x + SMALL + S2;
    let right = r.x + r.w - S3;
    let ink = match (row.selected, row.absent) {
        (true, _) => Ink::Parchment,
        (false, true) => Ink::Dim,
        (false, false) => Ink::Text,
    };
    let name = kit.fitted(Face::Body, &row.name, right - x);
    kit.text(Face::Body, &name, x, y + S1, ink);
    let ink = match (row.waits, row.absent) {
        (true, _) => Ink::Heat2,
        (false, true) => Ink::Dim,
        (false, false) => Ink::Tan,
    };
    let note = kit.fitted(Face::Note, &row.note, right - x);
    kit.text(Face::Note, &note, x, y + 22, ink);
    if let Some((done, of)) = row.progress {
        kit.line(x, r.y + r.h - 4, right - x, done.into(), of.into());
    }
}

/// The one picked, `d`, over the sheet `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(kit: &mut Kit<'_>, view: &HomesteadView, d: &StationView, r: PxRect) {
    kit.vellum(r, false);
    let tray = Rect::new(r.x + PAD, r.y + PAD - 2, LARGE, LARGE);
    let rim = if d.stands { Rim::Common } else { Rim::Empty };
    kit.item(&d.icon.id, !d.stands, tray, rim);
    let x = tray.x + LARGE + S3 + 2;
    let right = r.x + r.w - PAD;
    let mut end = right;
    if let Some((ql, band)) = &d.ql {
        end -= kit.width(Face::Name, ql) + 22;
        kit.quality_in(Face::Name, *band, ql, (end, r.y + 20), Ink::Script);
        end -= kit.width(Face::Note, &view.quality) + S2;
        kit.text(Face::Note, &view.quality, end, r.y + 25, Ink::ScriptDim);
    }
    let name = kit.fitted(Face::Head, &d.name, end - S3 - x);
    kit.text(Face::Head, &name, x, r.y + 12, Ink::Script);
    let about = Rect::new(x, r.y + 48, right - x, 40);
    kit.text_wrapped(Face::Note, &d.about, about, Ink::ScriptDim);
    // Two lines of them at most, parted by dots.
    let gives = d.gives.join(" · ");
    let gives_at = Rect::new(x, r.y + 88, right - x, 44);
    kit.text_wrapped(Face::Body, &gives, gives_at, Ink::Script);
}

/// The fire over `r`: what it does, and a tag for each fuel in two columns.
// check-text: not a data name, the view's words in the player's language
fn paint_fire(kit: &mut Kit<'_>, fire: &FireView, r: PxRect) {
    let end = kit.text(Face::Body, &fire.title, r.x, r.y, Ink::Parchment) + GAP;
    let mut right = r.x + r.w;
    if let Some(bar) = &fire.burning {
        let left = kit.text_right(Face::Note, &bar.left, right, r.y + 1, Ink::Tan) - S2;
        let at = Rect::new(left - 120, r.y + 6, 120, METER);
        kit.bar(at, bar.done.into(), bar.total.into(), Tone::Work);
        right = at.x - GAP;
    }
    let state = kit.fitted(Face::Note, &fire.state, right - end);
    kit.text(Face::Note, &state, end, r.y + 1, Ink::Tan);
    let top = r.y + S4 + 2;
    let wide = (r.w - GAP) / 2;
    let fit = ((r.h - S4 - 2) / FUEL).max(1);
    for ((n, hit), fuel) in (0..).zip(item::FUEL..).zip(&fire.fuels) {
        if n >= 2 * fit {
            // cut: the test of what is laid fails if some are left out.
            break;
        }
        let (col, row) = (n % 2, n / 2);
        let at = Rect::new(r.x + col * (wide + GAP), top + row * FUEL, wide, FUEL - S1);
        paint_fuel(kit, fuel, at);
        kit.buf.hit(at, widget::HOMESTEAD, hit);
    }
}

/// One fuel over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_fuel(kit: &mut Kit<'_>, fuel: &FuelView, r: PxRect) {
    kit.tag(r, fuel.lit);
    let mut x = r.x + S2;
    if fuel.item.is_some() {
        kit.icon(&fuel.icon.id, false, Rect::new(x, r.y + 2, 24, 24));
        x += 28;
    }
    let mut right = r.x + r.w - S2;
    let y = kit.middle(Face::Note, r) - 1;
    if !fuel.note.is_empty() {
        right = kit.text_right(Face::Note, &fuel.note, right, y, Ink::Tan) - S2;
    }
    let ink = if fuel.lit { Ink::Parchment } else { Ink::Text };
    let held = if fuel.held.is_empty() {
        0
    } else {
        kit.width(Face::Note, &fuel.held) + S2
    };
    let name = kit.fitted(Face::Note, &fuel.name, right - held - x);
    let end = kit.text(Face::Note, &name, x, y, ink) + S2;
    kit.text(Face::Note, &fuel.held, end, y, Ink::Dim);
}

/// The loads over `r`: a line a room, whether they go in again, and the way
/// to the recipes.
// check-text: not a data name, the view's words in the player's language
fn paint_loads(kit: &mut Kit<'_>, loads: &LoadsView, r: PxRect) {
    let y = kit.middle(Face::Body, Rect::new(r.x, r.y, 0, TAKE.1));
    let end = kit.text(Face::Body, &loads.title, r.x, y, Ink::Parchment) + GAP;
    let mut right = r.x + r.w;
    if let Some((choose, _)) = &loads.choose {
        let w = kit.button_width(&choose.label);
        let at = Rect::new(right - w, r.y, w, TAKE.1);
        let press = Press::Main;
        kit.button(&choose.label, at, press, (widget::HOMESTEAD, item::CHOOSE));
        right = at.x - GAP;
    }
    let label = kit.fitted(Face::Note, &loads.again.label, right - end - S3);
    let w = kit.width(Face::Note, &label) + S3;
    let at = Rect::new(right - w, r.y + 1, w, TAKE.1 - 2);
    kit.tag(at, loads.again.lit);
    let ink = if loads.again.lit {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let y = kit.middle(Face::Note, at) - 1;
    kit.text_center(Face::Note, &label, at, y, ink);
    kit.buf.hit(at, widget::HOMESTEAD, item::AGAIN);
    let top = r.y + TAKE.1 + GAP;
    let rooms = i32::try_from(loads.rooms.len()).unwrap_or(1).max(1);
    let each = ((r.y + r.h - top) / rooms).min(SMALL + S2);
    for ((n, hit), room) in (0..).zip(item::ROOM..).zip(&loads.rooms) {
        let line = Rect::new(r.x, top + n * each, r.w, each);
        paint_room(kit, room, line, hit);
    }
}

/// One room over `r`, its button the hit `hit`.
// check-text: not a data name, the view's words in the player's language
fn paint_room(kit: &mut Kit<'_>, room: &RoomView, r: PxRect, hit: u32) {
    let side = (r.h - S1).min(SMALL) / 2 * 2;
    let tray = Rect::new(r.x, r.y + (r.h - side) / 2, side, side);
    match &room.icon {
        Some(icon) => {
            let rim = if room.bar.is_some() {
                Rim::Picked
            } else {
                Rim::Common
            };
            kit.item(&icon.id, false, tray, rim);
        }
        None => kit.tray(tray, Rim::Empty),
    }
    let x = tray.x + side + GAP;
    let mut right = r.x + r.w;
    if let Some(button) = &room.button {
        let at = Rect::new(right - TAKE.0, r.y + (r.h - TAKE.1) / 2, TAKE.0, TAKE.1);
        let press = if room.bar.is_some() {
            Press::Quiet
        } else {
            Press::Main
        };
        kit.button(&button.label, at, press, (widget::HOMESTEAD, hit));
        right = at.x - S3;
    }
    let ink = if room.icon.is_some() {
        Ink::Parchment
    } else {
        Ink::Dim
    };
    let Some(bar) = &room.bar else {
        let name = kit.fitted(Face::Body, &room.name, right - x);
        kit.text(Face::Body, &name, x, kit.middle(Face::Body, r), ink);
        return;
    };
    let y = r.y + r.h / 2 - 20;
    let left = kit.text_right(Face::Note, &bar.left, right, y + 1, Ink::Tan) - S2;
    let name = kit.fitted(Face::Body, &room.name, left - x);
    kit.text(Face::Body, &name, x, y, ink);
    let at = Rect::new(x, r.y + r.h / 2 + 4, right - x, METER);
    kit.bar(at, bar.done.into(), bar.total.into(), Tone::Work);
}

/// What is built next over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_next(skin: &dyn Skin, next: &NextView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let patch = match (next.progress.is_some(), next.locked.is_some()) {
        (true, _) => Patch::Running,
        (false, false) => Patch::Rest,
        (false, true) => Patch::Locked,
    };
    kit.patch(r, patch);
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    let tray = Rect::new(x, r.y + GAP, SMALL, SMALL);
    kit.item(&next.icon.id, false, tray, Rim::Common);
    let left = tray.x + SMALL + GAP;
    kit.text(Face::Note, &next.title, left, r.y + GAP - 4, Ink::Dim);
    let low = r.y + GAP + 14;
    let name = kit.fitted(Face::Name, &next.name, (right - left) / 2);
    let end = kit.text(Face::Name, &name, left, low, Ink::Parchment) + GAP;
    let gives = kit.fitted(Face::Note, &next.gives, right - end);
    kit.text(Face::Note, &gives, end, low + 5, Ink::Moss);

    let button = Rect::new(right - PRESS.0, r.y + r.h - GAP - PRESS.1, PRESS.0, PRESS.1);
    let count = i32::try_from(next.needs.len()).unwrap_or(1).max(1);
    let wide = (right - x) / count.max(2);
    let top = r.y + GAP + SMALL + S2;
    for ((n, hit), need) in (0..).zip(item::NEED..).zip(&next.needs) {
        paint_need(
            &mut kit,
            need,
            Rect::new(x + n * wide, top, wide, SMALL),
            hit,
        );
    }

    let press = match (next.button.enabled, next.progress.is_some()) {
        (false, _) => Press::Off,
        (true, true) => Press::Quiet,
        (true, false) => Press::Main,
    };
    let hit = (widget::HOMESTEAD, item::BUILD);
    kit.button(&next.button.label, button, press, hit);
    let stop = button.x - S4;
    let foot = r.y + r.h - GAP;
    let (done, of) = next.built;
    let bar = Rect::new(x, foot - BAR, stop - x, BAR);
    let line = foot - BAR - S1 - kit.line_height(Face::Note);
    if let Some(why) = &next.locked {
        let why = kit.fitted(Face::Body, why, stop - x);
        kit.text(Face::Body, &why, x, line - 2, Ink::Danger);
    } else {
        let left = kit.text_right(Face::Note, &next.quality, stop, line, Ink::Tan) - S2;
        let words = kit.fitted(Face::Note, &next.words, left - x);
        kit.text(Face::Note, &words, x, line, Ink::Tan);
    }
    // The courses laid, and the one being laid after them.
    let tone = if next.progress.is_some() {
        Tone::Work
    } else {
        Tone::Kept
    };
    let (part, whole) = next.progress.unwrap_or((0, 1));
    let whole = u64::from(whole.max(1));
    let far = u64::from(done) * whole + u64::from(part);
    let all = u64::from(of.max(1)) * whole;
    kit.bar(bar, far, all, tone);
    if next.progress.is_some() {
        let far = u32::try_from(far * 10_000 / all).unwrap_or(0);
        if let Some(tip) = tip(bar, far, 10_000) {
            live::embers(skin, tip, look, buf);
        }
    }
}

/// One thing the rest takes, over `r`: with the mark of what lacks while it is
/// short, and a link, the hit `hit`, to where it is had.
// check-text: not a data name, the view's words in the player's language
fn paint_need(kit: &mut Kit<'_>, need: &NeedView, r: PxRect, hit: u32) {
    let side = 36;
    let tray = Rect::new(r.x, r.y + (r.h - side) / 2, side, side);
    let rim = if need.short { Rim::Empty } else { Rim::Common };
    kit.item(&need.icon.id, need.short, tray, rim);
    let x = tray.x + side + S2;
    let room = r.x + r.w - S1 - x;
    let name = kit.fitted(Face::Note, &need.name, room);
    kit.text(Face::Note, &name, x, r.y + 1, Ink::Text);
    if need.short {
        kit.lack(tray);
    }
    if need.source.is_none() {
        let ink = if need.short { Ink::Text } else { Ink::Tan };
        kit.text(Face::Note, &need.count, x, r.y + 20, ink);
        return;
    }
    // A click goes where it is had.
    let words = if kit.link_width(Face::Note, &need.from) <= room {
        &need.from
    } else {
        &need.count
    };
    kit.link(Face::Note, words, (x, r.y + 20), Ink::Text);
    kit.link_to(Rect::new(r.x, r.y, r.w - S2, r.h), (widget::HOMESTEAD, hit));
}
