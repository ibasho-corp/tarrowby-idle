//! The settings page's painter: two columns on the page's leather. At the
//! left the sound, a row for each volume (its switch, its words, its bar
//! between two buttons), then the picture and the way to the credits; at
//! the right the save and the toasts, a switch to a row. Every control is
//! a `BUTTON` hit; a switch's whole row is its hit.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::settings::{
    CREDITS, EXPORT, FILL, FIRST_TOAST, FULLSCREEN, GUIDE, IMPORT, NOTCHES, OPEN_FOLDER, STILL,
    SettingsView, VolumePart, VolumeRow, part_item,
};
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Skin, Tone, widget};
use crate::view::ButtonView;

/// Between the two columns.
const GUTTER: i32 = 48;
/// From a volume's top to the next's.
const VOLUME: i32 = 34;
/// From a switch's top to the next's, and its height.
const SWITCH: (i32, i32) = (32, 28);
/// A switch's mark.
const MARK: i32 = 68;
/// The first volume that is a part of the effects (`files/audio.ron`'s
/// groups): they and the ones after it.
const FIRST_UNDER: usize = 3;
/// A volume's words.
const NAME: i32 = 112;
/// How far in a volume's words are that is a part of the one over it.
const UNDER: i32 = 14;
/// A volume's number.
const NUMBER: i32 = 36;
/// A volume's bar's height.
const BAR: i32 = 18;
/// A small square button's side.
const SMALL: i32 = 28;
/// A volume's buttons: quieter and louder.
const LESS: &str = "-";
/// Louder.
const MORE: &str = "+";

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &SettingsView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = body.px();
    let mut kit = Kit::new(skin, look, buf);
    let wide = (r.w - GUTTER) * 11 / 20 / 2 * 2;
    left(&mut kit, view, Rect::new(r.x + S2, r.y + S1, wide, r.h));
    let x = r.x + S2 + wide + GUTTER;
    let rest = r.x + r.w - S2 - x;
    right(&mut kit, view, Rect::new(x, r.y + S1, rest, r.h));
}

/// The sound, the picture and the credits, down `r`.
fn left(kit: &mut Kit<'_>, view: &SettingsView, r: PxRect) {
    let mut y = part(kit, &view.sound_title, r, r.y);
    for (n, row) in view.volumes.iter().enumerate() {
        volume(kit, row, n, Rect::new(r.x, y, r.w, VOLUME));
        y += VOLUME;
    }
    if let Some(playing) = &view.playing {
        let words = kit.fitted(Face::Note, playing, r.w);
        kit.text(Face::Note, &words, r.x, y, Ink::Tan);
    }
    y += S4 + S1;
    y = part(kit, &view.display_title, r, y);
    let full = view.fullscreen.iter().map(|full| (full, FULLSCREEN));
    for (it, item) in full.chain([
        (&view.fill, FILL),
        (&view.still, STILL),
        (&view.guide, GUIDE),
    ]) {
        let words = (it.label.as_str(), it.state.as_str());
        switch(kit, words, it.on, item, (r, y));
        y += SWITCH.0;
    }
    y += S2;
    y = part(kit, &view.credits_title, r, y);
    let end = push(kit, &view.credits, CREDITS, (r.x, y));
    // The version at the far end of the line.
    let version = kit.width(Face::Note, &view.version);
    let room = r.x + r.w - version - S3 - end - S3;
    let note = Rect::new(end + S3, y, room, BUTTON);
    let top = kit.middle(Face::Note, note);
    let words = kit.fitted(Face::Note, &view.credits_note, note.w);
    kit.text(Face::Note, &words, note.x, top, Ink::Dim);
    kit.text_right(Face::Note, &view.version, r.x + r.w, top, Ink::Dim);
}

/// The save and the toasts, down `r`.
fn right(kit: &mut Kit<'_>, view: &SettingsView, r: PxRect) {
    let mut y = part(kit, &view.save_title, r, r.y);
    let mut end = push(kit, &view.export, EXPORT, (r.x, y));
    for (button, item) in [(&view.import, IMPORT), (&view.folder, OPEN_FOLDER)] {
        if let Some(button) = button {
            end = push(kit, button, item, (end + S2, y));
        }
    }
    y += BUTTON + S2;
    for (line, ink) in [
        (&view.drop_hint, Ink::Dim),
        (&view.web_note, Ink::Tan),
        (&view.notice, Ink::Moss),
    ] {
        if let Some(line) = line {
            let room = Rect::new(r.x, y, r.w, r.y + r.h - y);
            y += kit.text_wrapped(Face::Note, line, room, ink) + S1;
        }
    }
    y = part(kit, &view.toasts_title, r, y + S3 - S1);
    for (item, kind) in (FIRST_TOAST..).zip(&view.toasts) {
        if y + SWITCH.1 > r.y + r.h {
            return;
        }
        let words = (kind.label.as_str(), kind.state.as_str());
        switch(kit, words, kind.on, item, (r, y));
        y += SWITCH.0;
    }
}

/// A part's name and its rule across `r` from `y`; says where what is
/// under it starts.
fn part(kit: &mut Kit<'_>, name: &str, r: PxRect, y: i32) -> i32 {
    let end = kit.text(Face::Name, name, r.x, y, Ink::Copper) + S2;
    let line = kit.line_height(Face::Name);
    let rest = (r.x + r.w - end).max(0);
    kit.rule(end, y + line / 2 / 2 * 2, rest);
    y + line + S2
}

/// A button from `(x, y)`, the hit `item`; says where it ends.
fn push(kit: &mut Kit<'_>, button: &ButtonView, item: u32, (x, y): (i32, i32)) -> i32 {
    let w = kit.button_width(&button.label);
    let at = Rect::new(x, y, w, BUTTON);
    kit.button(&button.label, at, Press::Quiet, (widget::BUTTON, item));
    x + w
}

/// A switch's mark over `r`, a tag lit when `on`, saying `state`.
fn mark(kit: &mut Kit<'_>, r: PxRect, on: bool, state: &str) {
    kit.tag(r, on);
    let ink = if on { Ink::Moss } else { Ink::Ash };
    let top = kit.middle(Face::Note, r) - 1;
    kit.text_center(Face::Note, state, r, top, ink);
}

/// A switch across `r` at `y`: its words, and its mark at the right.
fn switch(
    kit: &mut Kit<'_>,
    (label, state): (&str, &str),
    on: bool,
    item: u32,
    (r, y): (PxRect, i32),
) {
    let row = Rect::new(r.x, y, r.w, SWITCH.1);
    let top = kit.middle(Face::Body, row);
    let words = kit.fitted(Face::Body, label, r.w - MARK - S2);
    let ink = if on { Ink::Parchment } else { Ink::Dim };
    kit.text(Face::Body, &words, r.x, top, ink);
    let at = Rect::new(r.x + r.w - MARK, y, MARK, SWITCH.1);
    mark(kit, at, on, state);
    kit.buf.hit(row, widget::BUTTON, item);
}

/// The volume at `n`, across `r`: its switch, its words, its bar between
/// its two buttons, a notch of it a hit, and how loud it is.
fn volume(kit: &mut Kit<'_>, row: &VolumeRow, n: usize, r: PxRect) {
    let heard = row.value > 0;
    let hit = |part| (widget::BUTTON, part_item(n, part));
    let tag = Rect::new(r.x, r.y, MARK, SWITCH.1);
    mark(kit, tag, heard, &row.state);
    let (on, item) = hit(VolumePart::Mute);
    kit.buf.hit(tag, on, item);

    let line = Rect::new(r.x + MARK + S3, r.y, NAME, SMALL);
    let ink = if heard { Ink::Parchment } else { Ink::Dim };
    let top = kit.middle(Face::Body, line);
    let under = if n >= FIRST_UNDER { UNDER } else { 0 };
    if under > 0 {
        // A bracket from the one it is a part of: under its words, or from
        // the bracket before.
        let mid = r.y + SMALL / 2;
        let up = if n == FIRST_UNDER {
            VOLUME - S3 + 2
        } else {
            VOLUME
        };
        kit.fill(Rect::new(line.x + 2, mid - up, 2, up + 2), Ink::Edge);
        kit.fill(Rect::new(line.x + 4, mid, UNDER - S2, 2), Ink::Edge);
    }
    kit.text(Face::Body, &row.label, line.x + under, top, ink);

    let x = line.x + NAME;
    let end = r.x + r.w - NUMBER;
    let press = |can| if can { Press::Quiet } else { Press::Off };
    let less = Rect::new(x, r.y, SMALL, SMALL);
    kit.button(LESS, less, press(heard), hit(VolumePart::Less));
    let more = Rect::new(end - SMALL, r.y, SMALL, SMALL);
    let can = row.value < row.of;
    kit.button(MORE, more, press(can), hit(VolumePart::More));

    // A bar whose inside is whole notches, so one ends where a click on it
    // was.
    let notches = i32::from(NOTCHES);
    let room = more.x - S2 - (less.x + SMALL + S2) - 6;
    let notch = room / notches / 2 * 2;
    let w = notch * notches + 6;
    let at = Rect::new(
        less.x + SMALL + S2 + (room + 6 - w) / 4 * 2,
        r.y + (SMALL - BAR) / 2,
        w,
        BAR,
    );
    kit.bar(at, u64::from(row.value), u64::from(row.of), Tone::Kept);
    for i in 1..NOTCHES {
        let tick = at.x + 4 + notch * i32::from(i);
        kit.fill(Rect::new(tick - 2, at.y + 4, 2, BAR - 6), Ink::Shade);
    }
    for i in 1..=NOTCHES {
        let from = at.x + 4 + notch * i32::from(i - 1);
        let (on, item) = hit(VolumePart::Notch(i));
        kit.buf.hit(Rect::new(from, r.y, notch, SMALL), on, item);
    }
    let top = kit.middle(Face::Body, line);
    kit.text_right(Face::Body, &row.text, r.x + r.w, top, ink);
}
