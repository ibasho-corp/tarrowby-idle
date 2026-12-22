//! The settings painter: at the left the save's patch (Export and Import,
//! the drop line, the browser's note, what the page said last) and the
//! picture's and the sound's (the fullscreen switch, each volume's bar
//! between its two buttons); at the right the toasts', a switch to a kind.
//! Every button and switch is a `BUTTON` hit.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::settings::{
    EXPORT, FIRST_TOAST, FIRST_VOLUME, FULLSCREEN, IMPORT, SettingsView, VolumeRow,
};
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, GAP, METER, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, Tone, widget};

/// From one switch or volume to the next.
const STEP: i32 = 38;
/// A patch's name and the gap under it.
const NAME_H: i32 = 40;
/// A switch's tag: On or Off.
const SWITCH_W: i32 = 64;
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
    let mut kit = Kit::new(skin, look, buf);
    // Clear of the page's stitches.
    let r = body.px();
    let r = Rect::new(r.x + S2, r.y, r.w - S3, r.h);
    let w = (r.w - S3) / 2 / 2 * 2;
    let y = r.y + S2;
    let save_h = save_tall(&kit, view, w - 2 * PAD);
    save(&mut kit, view, Rect::new(r.x, y, w, save_h));
    let rows = view.volumes.len() + usize::from(view.fullscreen.is_some());
    let low = y + save_h + S3;
    display(&mut kit, view, Rect::new(r.x, low, w, tall(rows)));
    let right = Rect::new(r.x + r.w - w, y, w, tall(view.toasts.len()));
    toasts(&mut kit, view, right);
}

/// `n` as a place in a list.
fn place(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX / 1_024)
}

/// The height of a patch of `rows` switches or volumes.
fn tall(rows: usize) -> i32 {
    NAME_H + place(rows) * STEP + 2 * PAD - S2
}

/// A patch over `r` named `name`; says what is inside it, under its name.
fn part(kit: &mut Kit<'_>, name: &str, r: PxRect) -> PxRect {
    kit.patch(r, Patch::Rest);
    let x = r.x + PAD;
    kit.text(Face::Name, name, x, r.y + PAD - S1, Ink::Copper);
    let top = r.y + PAD + NAME_H - S1;
    Rect::new(x, top, r.w - 2 * PAD, r.y + r.h - PAD - top)
}

/// The lines under the save's buttons, each with its ink.
fn notes(view: &SettingsView) -> impl Iterator<Item = (&str, Ink)> {
    let all = [
        (&view.notice, Ink::Parchment),
        (&view.drop_hint, Ink::Tan),
        (&view.web_note, Ink::Tan),
    ];
    all.into_iter()
        .filter_map(|(line, ink)| Some((line.as_deref()?, ink)))
}

/// The save's patch's height, its lines `w` wide.
fn save_tall(kit: &Kit<'_>, view: &SettingsView, w: i32) -> i32 {
    let step = kit.line_height(Face::Body);
    let lines: i32 = notes(view)
        .map(|(line, _)| place(kit.lines(Face::Body, line, w).len()) * step + 2)
        .sum();
    NAME_H + BUTTON + S2 + lines + 2 * PAD
}

/// The save's part over `r`.
// check-text: not a data name, the view's words in the player's language
fn save(kit: &mut Kit<'_>, view: &SettingsView, r: PxRect) {
    let inside = part(kit, &view.save_title, r);
    let mut x = inside.x;
    let buttons = [
        (Some(&view.export), EXPORT, Press::Main),
        (view.import.as_ref(), IMPORT, Press::Quiet),
    ];
    for (button, item, press) in buttons {
        let Some(button) = button else { continue };
        let w = kit.button_width(&button.label);
        let at = Rect::new(x, inside.y, w, BUTTON);
        kit.button(&button.label, at, press, (widget::BUTTON, item));
        x += w + GAP;
    }
    let mut y = inside.y + BUTTON + S2;
    for (line, ink) in notes(view) {
        let room = Rect::new(inside.x, y, inside.w, inside.y + inside.h - y);
        y += kit.text_wrapped(Face::Body, line, room, ink) + 2;
    }
}

/// The picture's and the sound's part over `r`.
// check-text: not a data name, the view's words in the player's language
fn display(kit: &mut Kit<'_>, view: &SettingsView, r: PxRect) {
    let inside = part(kit, &view.display_title, r);
    let mut line = Rect::new(inside.x, inside.y, inside.w, STEP);
    if let Some(full) = &view.fullscreen {
        switch(kit, (&full.label, &full.state), full.on, FULLSCREEN, line);
        line.y += STEP;
    }
    for (item, row) in (FIRST_VOLUME..).step_by(2).zip(&view.volumes) {
        volume(kit, row, item, line);
        line.y += STEP;
    }
}

/// The toasts' part over `r`.
// check-text: not a data name, the view's words in the player's language
fn toasts(kit: &mut Kit<'_>, view: &SettingsView, r: PxRect) {
    let inside = part(kit, &view.toasts_title, r);
    for (n, kind) in view.toasts.iter().enumerate() {
        let line = Rect::new(inside.x, inside.y + place(n) * STEP, inside.w, STEP);
        let item = FIRST_TOAST + u32::try_from(n).unwrap_or(0);
        switch(kit, (&kind.label, &kind.state), kind.on, item, line);
    }
}

/// A switch over `r`: its words, and its state on a tag at the right, lit
/// when `on`; the whole of it the `BUTTON` hit `item`.
fn switch(kit: &mut Kit<'_>, (label, state): (&str, &str), on: bool, item: u32, r: PxRect) {
    let tag = Rect::new(r.x + r.w - SWITCH_W, r.y + S1, SWITCH_W, r.h - S2);
    let y = kit.middle(Face::Body, r);
    let ink = if on { Ink::Parchment } else { Ink::Tan };
    let label = kit.fitted(Face::Body, label, tag.x - S2 - r.x);
    kit.text(Face::Body, &label, r.x, y, ink);
    kit.tag(tag, on);
    let y = kit.middle(Face::Action, tag) - 1;
    let ink = if on { Ink::Ochre } else { Ink::Ash };
    kit.text_center(Face::Action, state, tag, y, ink);
    let hit = Rect::new(r.x - S2, r.y + 2, r.w + S2, r.h - S1);
    kit.buf.hit(hit, widget::BUTTON, item);
}

/// A volume over `r`: its words, its quieter button (`BUTTON` hit `item`),
/// its bar, its louder button (the next item) and how loud it is.
fn volume(kit: &mut Kit<'_>, row: &VolumeRow, item: u32, r: PxRect) {
    let y = kit.middle(Face::Body, r);
    kit.text(Face::Body, &row.label, r.x, y, Ink::Parchment);
    let right = r.x + r.w;
    kit.text_right(Face::Body, &row.text, right, y, Ink::Parchment);
    let press = |can: bool| if can { Press::Quiet } else { Press::Off };
    let side = BUTTON - 2;
    let top = r.y + (r.h - side) / 2;
    let more = Rect::new(right - 52 - side, top, side, side);
    let less = Rect::new(r.x + 96, top, side, side);
    let (value, of) = (row.value, row.of);
    let hit = (widget::BUTTON, item);
    kit.button(LESS, less, press(value > 0), hit);
    let hit = (widget::BUTTON, item + 1);
    kit.button(MORE, more, press(value < of), hit);
    let from = less.x + side + S2;
    let w = (more.x - S2 - from) / 2 * 2;
    let bar = Rect::new(from, r.y + (r.h - METER) / 2, w, METER);
    kit.bar(bar, u64::from(value), u64::from(of), Tone::Kept);
}
