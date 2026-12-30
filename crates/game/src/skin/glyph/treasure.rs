//! The painter of the Treasure tab: the caskets held and what the last one
//! opened had in it, and beside them the trail of the map being followed, its
//! steps down a dotted line to the casket at its end.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row};
use crate::pages::treasure::{CasketRow, StepRow, TrailView, TreasureView, item};
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BUTTON, METER, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, Tone, widget};
use crate::view::IconRef;

/// A casket's row, and a step's.
const ROW: i32 = 60;
/// A line of what a casket held.
const LINE: i32 = 28;

/// Paints `view` in the page's inside `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &TreasureView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let r = parts.get(1).copied().unwrap_or(*region).px();
    let half = (r.w - S4) / 2;
    let mut kit = Kit::new(skin, look, buf);
    caskets(&mut kit, view, Rect::new(r.x, r.y + S2, half, r.h - S2));
    let x = r.x + half + S4;
    trail(&mut kit, view, Rect::new(x, r.y + S2, half, r.h - S2));
    tab_row(skin, &view.tabs, region, look, buf);
}

/// A side's name over `r`; says where what is under it starts.
pub fn title(kit: &mut Kit<'_>, name: &str, r: PxRect) -> i32 {
    let end = kit.text(Face::Name, name, r.x, r.y, Ink::Copper) + S2;
    let line = kit.line_height(Face::Name);
    kit.rule(end, r.y + line / 4 * 2, r.x + r.w - end);
    r.y + line + S2
}

/// The caskets and what the last one held, down `r`.
// check-text: not a data name, the view's words in the player's language
fn caskets(kit: &mut Kit<'_>, view: &TreasureView, r: PxRect) {
    let mut y = title(kit, &view.heads[0], r);
    for (item, casket) in (item::OPEN..).zip(&view.caskets) {
        y += row(kit, casket, item, Rect::new(r.x, y, r.w, 0));
    }
    let about = Rect::new(r.x, y, r.w, 48);
    y += kit.text_wrapped(Face::Note, &view.about, about, Ink::Dim) + S3;
    if let Some((name, things)) = &view.opened {
        held(kit, name, things, 0, Rect::new(r.x, y, r.w, r.y + r.h - y));
    }
}

/// The casket `casket` at the top of `r`, its button of `item`; says how high it
/// is.
// check-text: not a data name, the view's words in the player's language
pub fn row(kit: &mut Kit<'_>, casket: &CasketRow, item: u32, r: PxRect) -> i32 {
    let y = r.y;
    let tray = Rect::new(r.x, y, 48, 48);
    kit.item(&casket.icon.id, false, tray, Rim::Common);
    kit.book(casket.icon.book, tray);
    kit.count(&casket.count, tray.x + tray.w, tray.y + 30);
    let w = kit.button_width(&casket.button.label);
    let button = Rect::new(r.x + r.w - w, y + (48 - BUTTON) / 2, w, BUTTON);
    let room = button.x - S2 - tray.x - 60;
    let name = kit.fitted(Face::Name, &casket.name, room);
    let top = if casket.why.is_some() { y + 2 } else { y + 12 };
    kit.text(Face::Name, &name, tray.x + 60, top, Ink::Parchment);
    if let Some(why) = &casket.why {
        let why = kit.fitted(Face::Note, why, room);
        kit.text(Face::Note, &why, tray.x + 60, y + 26, Ink::Danger);
    }
    let press = if casket.button.enabled {
        Press::Main
    } else {
        Press::Off
    };
    let hit = (widget::BUTTON, item);
    kit.button(&casket.button.label, button, press, hit);
    ROW
}

/// What the last one opened held, under `name`, in `r`: the first `rare` lit.
// check-text: not a data name, the view's words in the player's language
pub fn held(kit: &mut Kit<'_>, name: &str, things: &[(IconRef, String)], rare: usize, r: PxRect) {
    let mut y = kit.section(name, r.x, r.y, r.x + r.w).max(r.y + 20) + S1;
    for (n, (icon, words)) in things.iter().enumerate() {
        if y + LINE > r.y + r.h {
            return;
        }
        kit.icon(&icon.id, false, Rect::new(r.x, y + 2, 24, 24));
        let line = Rect::new(r.x + 34, y, r.w - 34, LINE);
        let words = kit.fitted(Face::Body, words, line.w);
        let top = kit.middle(Face::Body, line);
        let ink = if n < rare {
            Ink::Copper
        } else {
            Ink::Parchment
        };
        kit.text(Face::Body, &words, line.x, top, ink);
        y += LINE;
    }
}

/// The trail down `r`.
// check-text: not a data name, the view's words in the player's language
fn trail(kit: &mut Kit<'_>, view: &TreasureView, r: PxRect) {
    let mut y = title(kit, &view.heads[1], r);
    if let Some(trail) = &view.trail {
        for row in &trail.steps {
            step(kit, trail, row, Rect::new(r.x, y, r.w, ROW));
            y += ROW;
        }
        let (icon, name) = &trail.end;
        kit.item(&icon.id, false, Rect::new(r.x, y, 48, 48), Rim::Rare);
        let line = Rect::new(r.x + 60, y, r.w - 60, 48);
        let top = kit.middle(Face::Name, line);
        kit.text(Face::Name, name, line.x, top, Ink::Parchment);
        y += ROW;
    }
    let note = Rect::new(r.x, y, r.w, 48);
    kit.text_wrapped(Face::Note, &view.note, note, Ink::Dim);
}

/// One step over `r`, with the line down to the next.
// check-text: not a data name, the view's words in the player's language
fn step(kit: &mut Kit<'_>, trail: &TrailView, row: &StepRow, r: PxRect) {
    let done = row.done.0 >= row.done.1;
    let tray = Rect::new(r.x, r.y, 48, 48);
    for n in 0..3 {
        let dot = Rect::new(tray.x + 23, tray.y + 48 + 4 * n, 2, 2);
        kit.fill(dot, Ink::Copper);
    }
    let rim = if row.now { Rim::Picked } else { Rim::Common };
    kit.item(&row.icon.id, done, tray, rim);
    let x = r.x + 60;
    let mut right = r.x + r.w;
    if row.now {
        let w = kit.button_width(&trail.go.label);
        let at = Rect::new(right - w, r.y + (48 - BUTTON) / 2, w, BUTTON);
        kit.button(&trail.go.label, at, Press::Main, (widget::BUTTON, item::GO));
        right = at.x - S3;
    }
    let ink = if row.now { Ink::Parchment } else { Ink::Dim };
    let name = kit.fitted(Face::Body, &row.name, right - x);
    kit.text(Face::Body, &name, x, r.y + 4, ink);
    let y = r.y + 28;
    let ink = if done { Ink::Moss } else { Ink::Dim };
    let end = kit.text(Face::Note, &row.count, x, y, ink) + S2;
    if row.now {
        let bar = Rect::new(end, y + 3, right - end, METER);
        kit.bar(bar, row.done.0.into(), row.done.1.into(), Tone::Work);
    }
}
