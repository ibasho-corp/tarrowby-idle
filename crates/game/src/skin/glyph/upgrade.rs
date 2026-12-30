//! The Upgrade tab's painter (ticket 0221), a workbench's halves: the
//! things down the left, each a `RECIPE` hit; and the one picked on a sheet
//! of vellum: its quality (and its best while it is worn), the player's limit, the quality on a rule with
//! the goal and the limit marked, how far to go (`BUTTON` hits from
//! [`item::AIM`] on), and the five steps of a pass in a row of trays, one
//! that lacks something a `BUTTON` hit from [`item::STEP`] on. Under it the
//! leather it is worked on: what it will take, or the bar of work, and the
//! button (`BUTTON`, item 0); a second line that leads somewhere is one too
//! ([`item::SOURCE`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row, tip};
use super::work::{self, Work};
use super::workbench::halves;
use super::{live, picks};
use crate::pages::upgrade::{
    Aim, FootView, ROW_CELLS, StepState, StepView, ThingRow, UpgradeDetail, UpgradeView, item,
    rows_in,
};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, GAP, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};
use crate::view::ScrollView;

/// The rows of cells a thing takes in the list.
const ROW: i32 = ROW_CELLS;
/// A thing's tray in the list.
const SMALL: i32 = 40;
/// The tray of the one picked.
const LARGE: i32 = 104;
/// A step's tray.
const STEP: i32 = 52;
/// The sheet's height.
const SHEET: i32 = 312;
/// The button.
const PRESS: (i32, i32) = (148, 44);
/// How wide the button of `aim` is.
const fn wide(aim: Aim) -> i32 {
    match aim {
        Aim::Five | Aim::Ten => 64,
        Aim::Limit | Aim::Best => 104,
        Aim::On => 124,
    }
}

/// How many things the page's inside `region` lists at once, and how many
/// there are.
pub fn rows(view: &UpgradeView, region: &Region) -> (usize, usize) {
    (rows_in(region.cells.h - TAB_ROWS), view.things.len())
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &UpgradeView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    let Some((left, right)) = halves(region) else {
        return;
    };
    let list = super::scroll::paint(skin, Bar::Page, scroll, &left, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let first = usize::from(scroll.first);
    let shown = view.things.iter().enumerate().skip(first);
    // cut: it scrolls.
    for (at, (n, row)) in (0..).zip(shown.take(usize::from(scroll.shown))) {
        let c = list.cells;
        let r = Region::new(Rect::new(c.x, c.y + at * ROW, c.w, ROW), list.cell).px();
        let r = Rect::new(r.x, r.y + 2, r.w - S2, r.h - 2);
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        thing(&mut kit, row, item, r, look);
        kit.buf.hit(r, widget::RECIPE, item);
    }
    if let Some(empty) = &view.empty {
        let r = region.px();
        kit.text_center(Face::Name, empty, r, r.y + r.h / 2, Ink::Tan);
    }
    let Some(d) = &view.detail else {
        return;
    };
    let r = right.px();
    let sheet = Rect::new(r.x, r.y + 2, r.w, SHEET);
    let top = sheet.y + sheet.h + GAP;
    let leather = Rect::new(r.x, top, r.w, r.y + r.h - top);
    foot(skin, d, leather, look, buf);
    // After it: the work's light falls on the leather, not on the sheet.
    paint_sheet(skin, view, d, sheet, look, buf);
    if let Some(pick) = &d.pick {
        picks::menu(&mut Kit::new(skin, look, buf), pick, r);
    }
}

/// The thing `row` over `r`, the list's `item`.
// check-text: not a data name, the view's words in the player's language
fn thing(kit: &mut Kit<'_>, row: &ThingRow, item: u32, r: PxRect, look: &Look) {
    if row.selected {
        kit.tag(r, true);
    }
    let down = !row.selected && look.touch(widget::RECIPE, item) == Touch::Down;
    let y = r.y + if down { 2 } else { 0 };
    let tray = Rect::new(r.x + S2, y + (r.h - SMALL) / 2, SMALL, SMALL);
    let rim = if row.progress.is_some() {
        Rim::Picked
    } else {
        Rim::of_rarity(row.rarity)
    };
    kit.item(&row.icon.id, false, tray, rim);
    if !row.count.is_empty() {
        kit.count(&row.count, tray.x + SMALL - 4, tray.y + 2);
    }
    if row.used {
        let at = (tray.x + SMALL - 20, tray.y + SMALL - 20);
        kit.in_use(Rect::new(at.0, at.1, 16, 16));
    }
    let x = tray.x + SMALL + S2;
    let right = r.x + r.w - S3;
    let left = right - kit.width(Face::Body, &row.ql) - 22;
    let line = Rect::new(left, y, right - left, r.h);
    let at = kit.middle(Face::Body, line);
    kit.quality(Face::Body, row.band, &row.ql, left, at);
    let ink = if row.selected {
        Ink::Parchment
    } else {
        Ink::Text
    };
    let faces = [Face::Body, Face::Note];
    let (face, name) = kit.fitted_in(&faces, &row.name, left - S2 - x);
    kit.text(face, &name, x, y + S1, ink);
    if let Some((done, of)) = row.progress {
        let bar = Rect::new(x, y + 28, (left - S3 - x).min(150), METER);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        return;
    }
    kit.text(Face::Note, &row.note, x, y + 24, Ink::Tan);
}

/// The one picked, `d`, over the sheet `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(
    skin: &dyn Skin,
    view: &UpgradeView,
    d: &UpgradeDetail,
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    kit.vellum(r, false);
    let tray = Rect::new(r.x + PAD, r.y + PAD - 2, LARGE, LARGE);
    if let Some(motion) = d.motion {
        kit.tray(tray, Rim::Picked);
        let (tool, stuff) = &d.using;
        let id = |icon: &'_ Option<crate::view::IconRef>| icon.as_ref().map(|i| i.id.clone());
        let (tool, stuff) = (id(tool), id(stuff));
        let work = Work::on(motion, tool.as_deref(), stuff.as_deref(), &d.icon.id);
        work::paint(skin, &work, tray, look, buf);
    } else {
        kit.item(&d.icon.id, false, tray, Rim::of_rarity(d.rarity));
    }
    let mut kit = Kit::new(skin, look, buf);
    kit.book(d.icon.book, tray);
    let x = tray.x + LARGE + S3 + 2;
    let right = r.x + r.w - PAD;
    let facts = right - 196;
    let sizes = [Face::Head, Face::Name];
    let (face, name) = kit.fitted_in(&sizes, &d.name, facts - S3 - x);
    let lower = (kit.line_height(Face::Head) - kit.line_height(face)) / 2;
    kit.text(face, &name, x, r.y + 12 + lower, Ink::Script);
    let y = r.y + 50;
    let end = kit.text(Face::Note, &view.quality, x, y + 5, Ink::ScriptDim);
    kit.quality_in(Face::Name, d.band, &d.ql, (end + S2, y), Ink::Script);
    if let Some(best) = &d.best {
        let after = end + S2 + 22 + kit.width(Face::Name, &d.ql) + S2;
        kit.text(Face::Note, best, after, y + 5, Ink::ScriptCoin);
    }
    for (n, (label, value)) in (0..).zip(&d.facts) {
        let line = Rect::new(facts, r.y + 18 + n * 20, right - facts, 20);
        kit.fact(label, value, line, Ink::Script);
    }
    // One line or two over the rule.
    let lines = [
        Some(&d.effect).filter(|words| !words.is_empty()),
        d.metal.as_ref(),
    ];
    let lines: Vec<&String> = lines.into_iter().flatten().collect();
    let top = if lines.len() > 1 { 72 } else { 82 };
    for (n, words) in (0..).zip(lines) {
        let words = kit.fitted(Face::Note, words, right - x);
        kit.text(Face::Note, &words, x, r.y + top + n * 15, Ink::ScriptDim);
    }
    rule(&mut kit, d, Rect::new(x, r.y + 110, right - x, METER));
    let mut at = x;
    for (n, (aim, view)) in (item::AIM..).zip(&d.aims) {
        let across = wide(*aim);
        let press = match (view.enabled, view.lit) {
            (false, _) => Press::Off,
            (true, true) => Press::Main,
            (true, false) => Press::Quiet,
        };
        let button = Rect::new(at, r.y + 134, across, 28);
        kit.button(&view.label, button, press, (widget::BUTTON, n));
        at += across + S2;
    }
    let y = r.y + 174;
    kit.fill(Rect::new(tray.x, y, right - tray.x, 2), Ink::ScriptRule);
    if d.steps.is_empty() {
        // Nothing raises it: only what it can get back to.
        kit.text(Face::Note, &d.pass, tray.x, y + S3, Ink::ScriptDim);
        if let Some(better) = &d.better {
            let line = y + S3 + kit.line_height(Face::Note) + S2;
            let how = (Face::Body, Ink::Script);
            let at = (tray.x, line);
            kit.need_line(Some(&better.need), &better.label, how, at, right - tray.x);
            if let Some(why) = &better.locked {
                let low = line + kit.line_height(Face::Body) + S1;
                kit.padlock(tray.x, low - 1, 1);
                kit.text(Face::Note, why, tray.x + S4 + S1, low, Ink::ScriptDim);
            }
        }
        return;
    }
    let wide = (right - tray.x) / 5 / 2 * 2;
    for (n, view) in (0..).zip(&d.steps) {
        let at = Rect::new(tray.x + n * wide, y + S2, wide, 0);
        step(&mut kit, view, d.restoring, at);
    }
    let mut wide = right - tray.x;
    if let Some(pick) = &d.pick {
        picks::button(&mut kit, pick, (right, r.y + r.h - 36));
        wide -= 170;
    }
    let pass = kit.fitted(Face::Note, &d.pass, wide);
    kit.text(Face::Note, &pass, tray.x, r.y + r.h - 32, Ink::ScriptDim);
}

/// A step's column from the top of `r`: its tray, its name, what it uses
/// and its chance; done, a green line under the tray; without what it uses,
/// an empty tray and its mark. It leads to where that is had.
// check-text: not a data name, the view's words in the player's language
fn step(kit: &mut Kit<'_>, step: &StepView, idle: bool, r: PxRect) {
    let tray = Rect::new(r.x, r.y, STEP, STEP);
    let now = step.state == StepState::Now && !idle;
    let rim = match (step.missing, now) {
        (true, _) => Rim::Empty,
        (false, true) => Rim::Picked,
        (false, false) => Rim::Common,
    };
    kit.item(&step.icon.id, step.missing, tray, rim);
    if step.missing {
        kit.lack(tray);
    }
    let x = tray.x + STEP + 6;
    let w = r.w - STEP - 6;
    if step.state == StepState::Done {
        kit.fill(Rect::new(tray.x, tray.y + STEP + 2, STEP, 4), Ink::Moss);
    }
    let name = kit.fitted(Face::Note, &step.name, w);
    kit.text(Face::Note, &name, x, r.y + 6, Ink::Script);
    kit.text(Face::Note, &step.chance, x, r.y + 28, Ink::ScriptDim);
    let y = r.y + STEP + S1;
    let ink = if step.missing {
        Ink::Script
    } else {
        Ink::ScriptDim
    };
    // A tool of a metal has a long name: on two lines, the pass's line is under them.
    let uses = Rect::new(r.x, y, r.w - S2, 2 * kit.line_height(Face::Note));
    kit.need_wrapped(Some(&step.need), &step.uses, (Face::Note, ink), uses);
    let at = Rect::new(r.x, r.y, r.w - S1, STEP + S1 + uses.h);
    kit.need_hit(&step.need, at);
}

/// The quality of `d` on a rule over `r`: each band in its own ink, dark
/// past the limit, a copper mark where it is and one outlined at the goal.
fn rule(kit: &mut Kit<'_>, d: &UpgradeDetail, r: PxRect) {
    const BANDS: [i32; 7] = [0, 20, 40, 60, 80, 95, 100];
    let at = |hundredths: i32| r.x + r.w * hundredths / 10_000;
    let of = |raw: u32| at(i32::try_from(raw / 100).unwrap_or(0));
    kit.fill(r, Ink::Shade);
    let limit = of(d.limit);
    for (n, ink) in Ink::QL_BANDS.into_iter().enumerate() {
        let (from, to) = (at(BANDS[n] * 100), at(BANDS[n + 1] * 100).min(limit));
        if to > from + 2 {
            kit.fill(Rect::new(from + 2, r.y + 2, to - from - 2, r.h - 4), ink);
        }
    }
    let mut mark = |raw: u32, inside: Ink| {
        let x = (of(raw) - S1).clamp(r.x, r.x + r.w - S2);
        let mark = Rect::new(x, r.y - S1, S2, r.h + 2 * S1);
        kit.fill(mark, Ink::Script);
        kit.fill(Rect::new(mark.x + 2, mark.y + 2, 4, mark.h - 4), inside);
    };
    if d.goal > d.ql_raw {
        mark(d.goal, Ink::Parchment);
    }
    mark(d.ql_raw, Ink::Heat2);
}

/// Where `d` is worked on, over `r`: two lines, or the bar of work between
/// them, and the button.
// check-text: not a data name, the view's words in the player's language
fn foot(skin: &dyn Skin, d: &UpgradeDetail, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let FootView {
        first,
        second,
        then,
        warns,
        toward,
        progress,
        lack,
        uses,
        button,
        leads: _,
        endless: _,
    } = &d.foot;
    kit.patch(
        r,
        match (progress, button.enabled) {
            (Some(_), _) => Patch::Running,
            (None, true) => Patch::Rest,
            (None, false) => Patch::Locked,
        },
    );
    let at = Rect::new(
        r.x + r.w - PAD - PRESS.0,
        r.y + (r.h - PRESS.1) / 2,
        PRESS.0,
        PRESS.1,
    );
    let press = match (button.enabled, progress) {
        (false, _) => Press::Off,
        (true, Some(_)) => Press::Quiet,
        (true, None) => Press::Main,
    };
    kit.button(&button.label, at, press, (widget::BUTTON, 0));
    let (left, wide) = (r.x + PAD, at.x - S3 - r.x - PAD);
    let ink = |warn: bool, quiet: Ink| if warn { Ink::Danger } else { quiet };
    // What goes on after it has the last line, over which the others move up.
    let third = then.as_ref().map(|then| kit.fitted(Face::Note, then, wide));
    let over = match (&third, progress) {
        (None, _) => 0,
        (Some(_), Some(_)) => 1,
        (Some(_), None) => kit.some_lines(Face::Note, second, wide - S3, 2).len(),
    };
    let over = i32::try_from(over).unwrap_or(0);
    let middle = r.y + r.h / 2 - over * S2;
    if let &Some((done, of)) = progress {
        let words = kit.fitted(Face::Body, first, wide);
        // Clear of the foot's edge.
        let top = middle - 38 + 3 * over;
        kit.text(Face::Body, &words, left, top, Ink::Parchment);
        let bar = Rect::new(left, middle - 10, wide, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        let words = kit.fitted(Face::Note, second, wide);
        let ink = ink(warns[1], Ink::Tan);
        kit.text(Face::Note, &words, left, middle + 14, ink);
        if let Some(third) = third {
            let low = middle + 14 + kit.line_height(Face::Note);
            kit.text(Face::Note, &third, left, low, Ink::Tan);
        }
        if let Some(tip) = tip(bar, done, of) {
            live::embers(skin, tip, look, buf);
        }
        return;
    }
    let how = (Face::Body, ink(warns[0], Ink::Parchment));
    // With no second line it stands in the middle.
    let y = middle
        - if second.is_empty() && toward.is_none() {
            12
        } else {
            26
        };
    kit.need_line(lack.as_ref(), first, how, (left, y), wide);
    if let &Some((done, of)) = toward {
        let bar = Rect::new(left, middle + S2, wide, METER);
        kit.bar(bar, done.into(), of.into(), Tone::Kept);
        return;
    }
    let mut low = middle + 2;
    if let Some(third) = third {
        let y = middle + 2 + over * kit.line_height(Face::Note);
        kit.text(Face::Note, &third, left, y, Ink::Tan);
    }
    if uses.is_some() {
        let room = Rect::new(left, low, wide - S3, 2 * kit.line_height(Face::Note));
        let ink = ink(warns[1], Ink::Tan);
        kit.need_wrapped(uses.as_ref(), second, (Face::Note, ink), room);
        return;
    }
    for line in kit.some_lines(Face::Note, second, wide - S3, 2) {
        kit.text(Face::Note, &line, left, low, ink(warns[1], Ink::Tan));
        low += kit.line_height(Face::Note);
    }
}
