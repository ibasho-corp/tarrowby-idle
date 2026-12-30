//! The painter of goblin camps (`pages/camps.rs`, tickets 0332 and 0312): on
//! the Places tab the defenders in the creatures' place ([`within`]) or one
//! line over them ([`strip`]), and the Camps tab ([`paint`]): the camp at the
//! left, the chests and what the last ones held at the right.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row};
use super::combat::threat_ink;
use super::treasure;
use crate::pages::camps::{CampCard, CampView, CampsView, DefenderView, MARK, StripView, item};
use crate::pages::combat::HourView;
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BUTTON, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, widget};
use crate::view::{ButtonView, IconRef};

/// The line over the creatures.
const STRIP: i32 = 44;
/// The least and the most from one defender to the next.
const ROWS: (i32, i32) = (22, 46);
/// A defender's face on the Camps tab, and from one to the next.
const FACE: i32 = 48;
/// The mark of a switch.
const SWITCH: (i32, i32) = (18, 18);

/// `n` as a place in a row.
fn nth(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(0)
}

/// The line of camps over the creatures at the top of `r`; says how high it
/// is.
// check-text: not a data name, the view's words in the player's language
pub fn strip(kit: &mut Kit<'_>, view: &StripView, r: PxRect) -> i32 {
    let r = Rect::new(r.x, r.y, r.w, STRIP);
    kit.tag(r, true);
    let icon = Rect::new(r.x + S2 + 2, r.y + (r.h - 24) / 2, 24, 24);
    kit.icon(&view.icon.id, false, icon);
    let w = kit.button_width(&view.button.label);
    let button = Rect::new(r.x + r.w - w - S2, r.y + (r.h - BUTTON) / 2, w, BUTTON);
    press(kit, &view.button, button, view.item);
    let x = icon.x + icon.w + S2;
    let room = button.x - S2 - x;
    if view.note.is_empty() {
        let (face, words) = kit.fitted_in(&[Face::Name, Face::Body], &view.words, room);
        let y = kit.middle(face, r) - 1;
        kit.text(face, &words, x, y, Ink::Parchment);
        return STRIP + S1;
    }
    let words = kit.fitted(Face::Body, &view.words, room);
    kit.text(Face::Body, &words, x, r.y + 3, Ink::Parchment);
    let mut at = x;
    if let Some(threat) = &view.threat {
        at = kit.text(
            Face::Note,
            &threat.word,
            x,
            r.y + 23,
            threat_ink(threat.level),
        ) + S2;
    }
    let note = kit.fitted(Face::Note, &view.note, x + room - at);
    let end = kit.text(Face::Note, &note, at, r.y + 23, Ink::Tan) + S2;
    hour(kit, view.hour.as_ref(), (end, r.y + 23), x + room);
    STRIP + S1
}

/// The skill an hour a camp brings from `at` to `right`, where there is room; its
/// label goes first.
// check-text: not a data name, the view's words in the player's language
fn hour(kit: &mut Kit<'_>, view: Option<&HourView>, (x, y): (i32, i32), right: i32) {
    let Some(hour) = view else {
        return;
    };
    let label = kit.width(Face::Note, &hour.label) + S1;
    let gain = kit.width(Face::Note, &hour.gain);
    let mut at = x;
    if at + label + gain <= right {
        at = kit.text(Face::Note, &hour.label, at, y, Ink::Dim) + S1;
    }
    if at + gain <= right {
        kit.text(Face::Note, &hour.gain, at, y, Ink::Tan);
    }
}

/// `button` over `r`, a `BUTTON` hit.
fn press(kit: &mut Kit<'_>, button: &ButtonView, r: PxRect, item: u32) {
    let press = if button.enabled {
        Press::Main
    } else {
        Press::Off
    };
    kit.button(&button.label, r, press, (widget::BUTTON, item));
}

/// The camp the character is in down `r`, in the creatures' place.
// check-text: not a data name, the view's words in the player's language
pub fn within(kit: &mut Kit<'_>, view: &CampView, r: PxRect) {
    // What the one in front does, else where this is.
    let now = view.defenders.iter().find(|foe| foe.now);
    let does = now.map_or("", |foe| foe.does.as_str());
    let line = if does.is_empty() { &view.place } else { does };
    let right = kit.text_right(Face::Note, &view.chests, r.x + r.w, r.y + 4, Ink::Tan);
    let mut top = head(kit, &view.picture, (&view.title, line), right - S2, r);
    if !view.after.is_empty() {
        let after = Rect::new(r.x, top, r.w, 2 * kit.line_height(Face::Note));
        top += kit.text_wrapped(Face::Note, &view.after, after, Ink::Parchment) + S1;
    }
    let count = nth(view.defenders.len()).max(1);
    let step = ((r.y + r.h - top) / count).clamp(ROWS.0, ROWS.1);
    for (n, foe) in (0..).zip(&view.defenders) {
        defender(kit, foe, Rect::new(r.x, top + n * step, r.w, step - 2));
    }
}

/// What a fight's list begins with, at the top of `r`: the `picture` of its place,
/// its title up to `right` and a line under it; says where it ends.
pub fn head(
    kit: &mut Kit<'_>,
    (id, icon): &(String, IconRef),
    (title, line): (&str, &str),
    right: i32,
    r: PxRect,
) -> i32 {
    let picture = Rect::new(r.x, r.y, 40, 40);
    kit.face(id, &icon.id, false, picture, Rim::Common);
    let x = r.x + 40 + S2;
    let title = kit.fitted(Face::Name, title, right - x);
    kit.text(Face::Name, &title, x, r.y - 2, Ink::Ochre);
    let line = kit.fitted(Face::Note, line, r.x + r.w - x);
    kit.text(Face::Note, &line, x, r.y + 24, Ink::Tan);
    r.y + 40 + S2
}

/// One defender's line over `r`: crossed out once it has fallen.
// check-text: not a data name, the view's words in the player's language
fn defender(kit: &mut Kit<'_>, foe: &DefenderView, r: PxRect) {
    let r = Rect::new(r.x, r.y, r.w, r.h / 2 * 2);
    if foe.now {
        kit.tag(r, true);
    }
    let side = (r.h - 4).min(32) / 2 * 2;
    let tray = Rect::new(r.x + S1, r.y + (r.h - side) / 2, side, side);
    kit.face(&foe.id, &foe.icon.id, foe.fallen, tray, Rim::Common);
    // Clear of the stitches round the one in front.
    let mut right = r.x + r.w - S3;
    if let Some(threat) = &foe.threat {
        let y = kit.middle(Face::Note, r);
        right = kit.text_right(Face::Note, &threat.word, right, y, threat_ink(threat.level)) - S2;
    }
    let mut x = tray.x + side + S2;
    if let Some(role) = foe.role.as_ref().filter(|_| !foe.fallen) {
        kit.icon(&role.id, false, Rect::new(x, r.y + (r.h - 16) / 2, 16, 16));
        x += 16 + S1;
    }
    let ink = match (foe.fallen, foe.now) {
        (true, _) => Ink::Ash,
        (false, true) => Ink::Ochre,
        (false, false) => Ink::Parchment,
    };
    let (face, name) = kit.fitted_in(&[Face::Body, Face::Note], &foe.name, right - x);
    let y = kit.middle(face, r) - 1;
    let end = kit.text(face, &name, x, y, ink);
    if foe.fallen {
        cross(kit, tray);
        kit.fill(Rect::new(x, r.y + r.h / 2, end - x, 2), Ink::Ash);
    }
}

/// A cross over `r`: fallen.
fn cross(kit: &mut Kit<'_>, r: PxRect) {
    let side = r.w.min(r.h) - 8;
    for n in (0..side).step_by(2) {
        let at = |x: i32| Rect::new(r.x + 4 + x, r.y + 4 + n, 2, 2);
        kit.fill(at(n), Ink::Danger);
        kit.fill(at(side - 2 - n), Ink::Danger);
    }
}

/// The mark of a camp on its place's picture `at` on the path.
pub fn on_path(kit: &mut Kit<'_>, at: PxRect) {
    let r = Rect::new(at.x + at.w - 18, at.y + 2, 16, 16);
    kit.icon(MARK, false, r);
}

/// Paints the Camps tab `view` in the page's inside `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &CampsView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let r = parts.get(1).copied().unwrap_or(*region).px();
    let half = (r.w - S4) / 2;
    let mut kit = Kit::new(skin, look, buf);
    let left = Rect::new(r.x, r.y + S2, half, r.h - S2);
    let mut y = treasure::title(&mut kit, &view.heads[0], left);
    if let Some(camp) = &view.camp {
        y = card(&mut kit, camp, Rect::new(left.x, y, half, r.h)) + S3;
        let about = Rect::new(left.x, y, half, 60);
        y += kit.text_wrapped(Face::Note, &view.about, about, Ink::Dim) + S2;
    } else {
        // Nothing but when one is found.
        let about = Rect::new(left.x, y, half, 80);
        y += kit.text_wrapped(Face::Body, &view.about, about, Ink::Parchment) + S3;
    }
    switch(&mut kit, &view.by_itself, (left.x, y));
    let right = Rect::new(r.x + half + S4, r.y + S2, half, r.h - S2);
    chests(&mut kit, view, right);
    tab_row(skin, &view.tabs, region, look, buf);
}

/// The camp there is from the top of `r`; says where it ends.
// check-text: not a data name, the view's words in the player's language
fn card(kit: &mut Kit<'_>, camp: &CampCard, r: PxRect) -> i32 {
    let (id, icon) = &camp.picture;
    let side = 64;
    let at = Rect::new(r.x, r.y, side, side);
    kit.face(id, &icon.id, false, at, Rim::Common);
    kit.book(icon.book, at);
    let x = r.x + side + S3;
    let w = kit.button_width(&camp.clear.label);
    let button = Rect::new(r.x + r.w - w, r.y + (side - BUTTON) / 2, w, BUTTON);
    press(kit, &camp.clear, button, camp.item);
    let room = button.x - S2 - x;
    let title = kit.fitted(Face::Name, &camp.title, room);
    let end = kit.text(Face::Name, &title, x, r.y - 2, Ink::Parchment) + S2;
    if let Some(threat) = &camp.threat {
        kit.text(
            Face::Note,
            &threat.word,
            end,
            r.y + 4,
            threat_ink(threat.level),
        );
    }
    let end = kit.text(Face::Note, &camp.place, x, r.y + 24, Ink::Tan) + S2;
    hour(kit, camp.hour.as_ref(), (end, r.y + 24), button.x - S2);
    let left = kit.fitted(Face::Note, &camp.left, room);
    kit.text(Face::Note, &left, x, r.y + 44, Ink::Tan);
    let mut y = r.y + side + S2;
    let per_row = ((r.w + S1) / (FACE + S1)).max(1);
    for (n, foe) in view_rows(&camp.defenders) {
        let at = Rect::new(
            r.x + n % per_row * (FACE + S1),
            y + n / per_row * (FACE + S1),
            FACE,
            FACE,
        );
        let rim = if foe.now { Rim::Picked } else { Rim::Common };
        kit.face(&foe.id, &foe.icon.id, foe.fallen, at, rim);
        if foe.fallen {
            cross(kit, at);
        }
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::CREATURE, item);
        kit.book(foe.icon.book, at);
    }
    let rows = (nth(camp.defenders.len()) + per_row - 1) / per_row;
    if rows > 0 {
        y += rows * (FACE + S1) + S1;
    }
    let note = Rect::new(r.x, y, r.w, 48);
    y + kit.text_wrapped(Face::Body, &camp.note, note, Ink::Parchment)
}

/// The defenders with their places in the row.
fn view_rows(all: &[DefenderView]) -> impl Iterator<Item = (i32, &DefenderView)> {
    (0..).zip(all)
}

/// The switch `view` from `at`: a stud and its words.
// check-text: not a data name, the view's words in the player's language
fn switch(kit: &mut Kit<'_>, view: &ButtonView, (x, y): (i32, i32)) {
    let mark = Rect::new(x, y, SWITCH.0, SWITCH.1);
    kit.tag(mark, view.lit);
    if view.lit {
        kit.fill(Rect::new(x + 6, y + 6, 6, 6), Ink::Moss);
    }
    let line = Rect::new(x + SWITCH.0 + S2, y, 0, SWITCH.1);
    let top = kit.middle(Face::Body, line) - 1;
    let ink = if view.lit { Ink::Parchment } else { Ink::Tan };
    let end = kit.text(Face::Body, &view.label, line.x, top, ink);
    let hit = Rect::new(x, y - 2, end - x, SWITCH.1 + 4);
    kit.buf.hit(hit, widget::BUTTON, item::BY_ITSELF);
}

/// The chests and what the last ones held, down `r`.
// check-text: not a data name, the view's words in the player's language
fn chests(kit: &mut Kit<'_>, view: &CampsView, r: PxRect) {
    let mut y = treasure::title(kit, &view.heads[1], r);
    if view.chests.is_empty() {
        let none = Rect::new(r.x, y, r.w, 48);
        y += kit.text_wrapped(Face::Note, &view.none, none, Ink::Dim) + S3;
    }
    if let Some(all) = &view.open_all {
        let w = kit.button_width(&all.label);
        let button = Rect::new(r.x + r.w - w, y, w, BUTTON);
        press(kit, all, button, item::OPEN_ALL);
        y += BUTTON + S2;
    }
    // Room for what the last ones held.
    let most = if view.opened.is_some() { 3 } else { 6 };
    kit.left_out(view.chests.len().saturating_sub(most), r);
    // cut: the test of what is laid fails if some are left out.
    let rows = view.chests.iter().take(most);
    for (item, chest) in (item::OPEN..).zip(rows) {
        y += treasure::row(kit, chest, item, Rect::new(r.x, y, r.w, 0));
    }
    let left = Rect::new(r.x, y, r.w, r.y + r.h - y);
    if let Some((name, things)) = &view.opened {
        treasure::held(kit, name, things, view.prizes, left);
    }
}
