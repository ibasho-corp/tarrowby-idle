//! The homestead's painter (ticket 0335), under the yard at the page's head
//! ([`super::yard`]): the stations down the left, each a `RECIPE` hit; the one
//! picked on a sheet of vellum, what it gives now; under it a patch of leather
//! with its fire (a tag a fuel) or its loads (a bar a room); and beside that its
//! next grade: what the rest takes in trays, how far it is, and the button. One
//! with neither fire nor loads has the whole width for what is built of it.
//! Every button is a `HOMESTEAD` hit ([`item`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::tip;
use super::live;
use super::scroll::height;
use crate::pages::homestead::{
    FireView, FuelView, HomesteadView, LoadsView, NextView, RoomView, StationView, TrayRow, item,
};
use crate::pages::need::NeedView;
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::need::On;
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
const LARGE: i32 = 60;
/// The sheet's height.
const SHEET: i32 = 84;
/// From a patch's top and foot to what is on it: past the stitches.
const EDGE: i32 = 10;
/// The button.
const PRESS: (i32, i32) = (96, 38);
/// A room's button.
const TAKE: (i32, i32) = (88, 30);
/// A fuel's height.
const FUEL: i32 = 28;
/// The least and the most height of a line of the list of what a grade takes.
const LINE: (i32, i32) = (17, 22);
/// The least height and width of one thing a grade takes.
const NEED: (i32, i32) = (30, 150);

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
    let top = sheet.y + sheet.h + GAP;
    let under = Rect::new(r.x, top, r.w, r.y + r.h - top);
    let burns = d.fire.is_some() || d.loads.is_some();
    let wide = match (burns, d.next.is_some()) {
        (true, true) => under.w * 26 / 100 * 2,
        (true, false) => under.w,
        (false, _) => -GAP,
    };
    if burns {
        let mut kit = Kit::new(skin, look, buf);
        let glows = d.fire.as_ref().is_some_and(|f| f.burning.is_some());
        let at = Rect::new(under.x, under.y, wide, under.h);
        kit.patch(at, if glows { Patch::Running } else { Patch::Plain });
        let inside = Rect::new(at.x + PAD, at.y + EDGE, at.w - 2 * PAD, at.h - 2 * EDGE);
        if let Some(fire) = &d.fire {
            paint_fire(&mut kit, fire, inside);
        } else if let Some(loads) = &d.loads {
            paint_loads(&mut kit, loads, inside);
        }
    }
    if let Some(next) = &d.next {
        let x = under.x + wide + GAP;
        let at = Rect::new(x, under.y, under.x + under.w - x, under.h);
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
    let tray = Rect::new(r.x + PAD, r.y + (r.h - LARGE) / 2, LARGE, LARGE);
    let rim = if d.stands { Rim::Common } else { Rim::Empty };
    kit.item(&d.icon.id, !d.stands, tray, rim);
    kit.book(d.icon.book, tray);
    let x = tray.x + LARGE + S3 + 2;
    let right = r.x + r.w - PAD;
    let mut end = right;
    // Beside the name, so that the lines under it have the whole width.
    if let Some((label, _)) = &d.upgrade {
        let w = kit.width(Face::Body, label) + 2 * PAD;
        let button = Rect::new(right - w, r.y + S2, w, S4);
        let hit = (widget::HOMESTEAD, item::UPGRADE);
        kit.button(label, button, Press::Quiet, hit);
        end = button.x - S3;
    }
    if let Some((ql, band)) = &d.ql {
        end -= kit.width(Face::Name, ql) + 22;
        kit.quality_in(Face::Name, *band, ql, (end, r.y + 12), Ink::Script);
        end -= kit.width(Face::Note, &view.quality) + S2;
        kit.text(Face::Note, &view.quality, end, r.y + 17, Ink::ScriptDim);
    }
    let name = kit.fitted(Face::Head, &d.name, end - S3 - x);
    kit.text(Face::Head, &name, x, r.y + 6, Ink::Script);
    let about = kit.fitted(Face::Note, &d.about, right - x);
    kit.text(Face::Note, &about, x, r.y + 39, Ink::ScriptDim);
    // Parted by dots, on one line.
    let gives = d.gives.join(" · ");
    let (face, gives) = kit.fitted_in(&[Face::Body, Face::Note], &gives, right - x);
    kit.text(face, &gives, x, r.y + 57, Ink::Script);
}

/// The fire over `r`: what it does, and a tag for each fuel, one under the
/// other.
// check-text: not a data name, the view's words in the player's language
fn paint_fire(kit: &mut Kit<'_>, fire: &FireView, r: PxRect) {
    let end = kit.text(Face::Body, &fire.title, r.x, r.y, Ink::Parchment) + GAP;
    let mut right = r.x + r.w;
    if let Some(bar) = &fire.burning {
        let left = kit.text_right(Face::Note, &bar.left, right, r.y + 1, Ink::Tan) - S2;
        let at = Rect::new(left - 56, r.y + 6, 56, METER);
        kit.bar(at, bar.done.into(), bar.total.into(), Tone::Work);
        right = at.x - GAP;
    }
    let ink = (Face::Note, Ink::Tan);
    let room = right - end;
    kit.need_line(fire.lack.as_ref(), &fire.state, ink, (end, r.y + 1), room);
    let top = r.y + S4;
    let fit = ((r.h - S4) / FUEL).max(1);
    for ((n, hit), fuel) in (0..fit).zip(item::FUEL..).zip(&fire.fuels) {
        let at = Rect::new(r.x, top + n * FUEL, r.w, FUEL - 2);
        paint_fuel(kit, fuel, at);
        kit.buf.hit(at, widget::HOMESTEAD, hit);
    }
    if let Some(more) = &fire.more {
        let n = i32::try_from(fire.fuels.len()).unwrap_or(0).min(fit - 1);
        let at = Rect::new(r.x, top + n * FUEL, r.w, FUEL - 2);
        kit.tag(at, false);
        let y = kit.middle(Face::Note, at) - 1;
        kit.link(Face::Note, more, (at.x + S2, y), Ink::Text);
        kit.buf.hit(at, widget::HOMESTEAD, item::MORE);
    }
}

/// One fuel over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_fuel(kit: &mut Kit<'_>, fuel: &FuelView, r: PxRect) {
    kit.tag(r, fuel.lit);
    let mut x = r.x + S2;
    if !fuel.icon.id.is_empty() {
        kit.icon(
            &fuel.icon.id,
            false,
            Rect::new(x, r.y + (r.h - 24) / 2, 24, 24),
        );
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

/// The loads over `r`: the way to the recipes, whether they go in again, and a
/// line a room.
// check-text: not a data name, the view's words in the player's language
fn paint_loads(kit: &mut Kit<'_>, loads: &LoadsView, r: PxRect) {
    let y = kit.middle(Face::Body, Rect::new(r.x, r.y, 0, TAKE.1));
    kit.text(Face::Body, &loads.title, r.x, y, Ink::Parchment);
    if let Some((choose, _)) = &loads.choose {
        let w = kit.button_width(&choose.label);
        let at = Rect::new(r.x + r.w - w, r.y, w, TAKE.1);
        let press = Press::Main;
        kit.button(&choose.label, at, press, (widget::HOMESTEAD, item::CHOOSE));
    }
    let at = Rect::new(r.x, r.y + TAKE.1 + S1, r.w, TAKE.1 - 2);
    kit.tag(at, loads.again.lit);
    let ink = if loads.again.lit {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let label = kit.fitted(Face::Note, &loads.again.label, r.w - S3);
    let y = kit.middle(Face::Note, at) - 1;
    kit.text_center(Face::Note, &label, at, y, ink);
    kit.buf.hit(at, widget::HOMESTEAD, item::AGAIN);
    let top = at.y + at.h + S2;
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
        let at = (x, kit.middle(Face::Body, r));
        kit.need_line(
            room.lack.as_ref(),
            &room.name,
            (Face::Body, ink),
            at,
            right - x,
        );
        return;
    };
    let y = r.y + r.h / 2 - 20;
    let name = kit.fitted_in(&[Face::Body, Face::Note], &room.name, right - x);
    kit.text(name.0, &name.1, x, y, ink);
    let y = r.y + r.h / 2 + 3;
    let left = kit.text_right(Face::Note, &bar.left, right, y - 3, Ink::Tan) - S2;
    let at = Rect::new(x, y, left - x, METER);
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
    let (x, right, foot) = (r.x + PAD, r.x + r.w - PAD, r.y + r.h - EDGE);
    let tray = Rect::new(x, r.y + EDGE, SMALL, SMALL);
    kit.item(&next.icon.id, false, tray, Rim::Common);
    kit.book(next.icon.book, tray);
    let left = tray.x + SMALL + GAP;
    let title = kit.fitted(Face::Note, &next.title, right - left);
    kit.text(Face::Note, &title, left, r.y + EDGE - 3, Ink::Dim);
    let name = kit.fitted_in(&[Face::Name, Face::Body], &next.name, right - left);
    kit.text(name.0, &name.1, left, r.y + EDGE + 14, Ink::Parchment);
    let gives = Rect::new(
        x,
        tray.y + SMALL + S1,
        right - x,
        2 * kit.line_height(Face::Note),
    );
    let tall = kit.text_wrapped(Face::Note, &next.gives, gives, Ink::Moss);

    // At the foot the button, beside it how far it is, and over both what goes
    // on.
    let button = Rect::new(right - PRESS.0, foot - PRESS.1, PRESS.0, PRESS.1);
    let press = match (next.button.enabled, next.progress.is_some()) {
        (false, _) => Press::Off,
        (true, true) => Press::Quiet,
        (true, false) => Press::Main,
    };
    let hit = (widget::HOMESTEAD, item::BUILD);
    kit.button(&next.button.label, button, press, hit);
    let stop = button.x - GAP;
    let (done, of) = next.built;
    let bar = Rect::new(x, foot - BAR, stop - x, BAR);
    let note = kit.line_height(Face::Note);
    let quality = kit.fitted(Face::Note, &next.quality, stop - x);
    kit.text(Face::Note, &quality, x, bar.y - note, Ink::Tan);
    let line = button.y - note - S1;
    let (words, ink) = match &next.locked {
        Some(why) => (why, Ink::Danger),
        None => (&next.words, Ink::Tan),
    };
    let lack = next.lack.as_ref().filter(|_| next.locked.is_some());
    // Under it what goes on after.
    let line = if let Some(then) = &next.then {
        let (face, then) = kit.fitted_in(&[Face::Note, Face::Small], then, right - x);
        kit.text(face, &then, x, line, Ink::Ochre);
        line - note
    } else {
        line
    };
    kit.need_line(lack, words, (Face::Note, ink), (x, line), right - x);
    let top = gives.y + tall + S1;
    paint_needs(
        &mut kit,
        &next.needs,
        Rect::new(x, top, right - x, line - S1 - top),
    );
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

/// `n` parted by `by`, rounded up.
const fn up(n: i32, by: i32) -> i32 {
    (n + by - 1) / by
}

/// The columns and rows of `count` things in `w` by `h`: as few columns as leave
/// each its height ([`NEED`]).
fn grid(count: usize, (w, h): (i32, i32)) -> (i32, i32) {
    let count = i32::try_from(count).unwrap_or(1).max(1);
    let most = (w / NEED.1).clamp(1, count);
    let room = (h / NEED.0).max(1);
    // Wide, two side by side are easier to read than one under the other.
    let least = if w >= 3 * NEED.1 { 2.min(count) } else { 1 };
    let cols = up(count, room).clamp(least, most.max(least));
    (cols, up(count, cols))
}

/// How tall a line is of `count` things as a list of two columns in `h`.
fn line(count: usize, h: i32) -> i32 {
    let rows = up(i32::try_from(count).unwrap_or(1).max(1), 2);
    (h / rows).min(LINE.1)
}

/// What the rest takes over `r` ([`grid`]). So many things that they would stand
/// in three columns or more, too narrow for their words, are a list instead, and so
/// are those with too little height for two lines each.
fn paint_needs(kit: &mut Kit<'_>, needs: &[NeedView], r: PxRect) {
    let (cols, rows) = grid(needs.len(), (r.w, r.h));
    if cols > 2 {
        let (wide, tall) = (r.w / 2, line(needs.len(), r.h));
        for (n, need) in (0..).zip(needs) {
            let (x, y) = (r.x + n % 2 * wide, r.y + n / 2 * tall);
            kit.need_row(need, Rect::new(x, y, wide - S4, tall), On::Leather);
        }
        return;
    }
    if r.h / rows < NEED.0 && cols == 1 {
        let tall = (r.h / rows).min(LINE.1);
        for (n, need) in (0..).zip(needs) {
            let at = Rect::new(r.x, r.y + n * tall, r.w, tall);
            kit.need_row(need, at, On::Leather);
        }
        return;
    }
    let (wide, tall) = (r.w / cols, (r.h / rows).min(SMALL));
    let tray = (tall - 2).min(36) / 2 * 2;
    for (n, need) in (0..).zip(needs) {
        let at = Rect::new(r.x + n % cols * wide, r.y + n / cols * tall, wide, tall);
        kit.need(need, tray, at, On::Leather);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use rules::content::kinds::action::Input;

    /// What a station's materials have beside its fire, and a project's over
    /// the whole width.
    const ROOM: [(i32, i32); 2] = [(280, 104), (616, 122)];

    #[test]
    fn every_material_of_every_project_has_room_for_its_name() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        for (_, def) in data.own.projects.iter() {
            let all = def.parts.iter().flat_map(|part| &part.inputs);
            let kinds: BTreeSet<_> = all
                .map(|input| match input {
                    Input::Item { item, .. } => (0, item.0),
                    Input::Tag { tag, .. } => (1, tag.0),
                })
                .collect();
            let burns =
                |s: &rules::content::kinds::project::StationDef| s.heat.0 > 0 || s.rooms > 0;
            let (w, h) = ROOM[usize::from(!def.station.as_ref().is_some_and(burns))];
            let (cols, rows) = grid(kinds.len(), (w, h));
            let each = (w / cols, h / rows);
            assert!(each.0 >= NEED.1 && each.1 >= NEED.0, "{}: {each:?}", def.id);
            let line = line(kinds.len(), h);
            assert!(cols < 3 || line >= LINE.0, "{}: {line}", def.id);
        }
    }

    #[test]
    fn things_go_in_few_columns_and_none_is_left_out() {
        assert_eq!(grid(3, ROOM[0]), (1, 3));
        assert_eq!(grid(2, ROOM[1]), (2, 1));
        assert_eq!(grid(12, ROOM[1]), (3, 4));
        for count in 1..40 {
            let (cols, rows) = grid(count, ROOM[1]);
            assert!(usize::try_from(cols * rows).is_ok_and(|n| n >= count));
        }
    }
}
