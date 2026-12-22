//! The glyph skin's settings painter: the save part (Export and Import,
//! the drop line, the browser's note, what the page said last), the
//! picture and the sound (the fullscreen switch, each volume's bar between
//! its two buttons), and the toasts part (one switch per kind). Every button and switch is a `BUTTON` hit.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::cell_bar;
use super::shell::{button, print_to};
use crate::pages::settings::{
    EXPORT, FIRST_TOAST, FIRST_VOLUME, FULLSCREEN, IMPORT, SettingsView, VolumeRow,
};
use crate::shell::layout::Region;
use crate::skin::{Ink, Look, Skin, target, widget};
use crate::view::ButtonView;

/// Between two buttons.
const GAP: i32 = 2;
/// A switch's label column, in cells.
const LABEL_COLS: i32 = 30;
/// A volume's bar, in cells.
const BAR_COLS: i32 = 20;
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
    let (x, end, cell) = (body.cells.x + 1, body.right(), body.cell);
    let mut y = body.cells.y;
    print_to(buf, x, y, end, &view.save_title, look.ink(Ink::Parchment));
    y += 2;
    let hit = |item| (widget::BUTTON, item);
    let after = button(skin, &view.export, (x, y, end), hit(EXPORT), look, buf);
    if let Some(import) = &view.import {
        button(skin, import, (after + GAP, y, end), hit(IMPORT), look, buf);
    }
    y += 1;
    for (line, ink) in [
        (&view.drop_hint, Ink::Dim),
        (&view.web_note, Ink::Ochre),
        (&view.notice, Ink::Moss),
    ] {
        if let Some(line) = line {
            y += 1;
            print_to(buf, x, y, end, line, look.ink(ink));
        }
    }
    y += 3;
    print_to(
        buf,
        x,
        y,
        end,
        &view.display_title,
        look.ink(Ink::Parchment),
    );
    y += 1;
    if let Some(full) = &view.fullscreen {
        y += 1;
        let words = (full.label.as_str(), full.state.as_str());
        switch(words, full.on, FULLSCREEN, (x, y, end), cell, look, buf);
    }
    for (item, row) in (FIRST_VOLUME..).step_by(2).zip(&view.volumes) {
        y += 1;
        volume(skin, row, item, (x, y, end), look, buf);
    }
    y += 3;
    print_to(buf, x, y, end, &view.toasts_title, look.ink(Ink::Parchment));
    y += 1;
    for (i, kind) in view.toasts.iter().enumerate() {
        y += 1;
        if y >= body.bottom() {
            return;
        }
        let item = FIRST_TOAST + u32::try_from(i).unwrap_or(0);
        let words = (kind.label.as_str(), kind.state.as_str());
        switch(words, kind.on, item, (x, y, end), cell, look, buf);
    }
}

/// A switch's row, its words then its state (lit when `on`): the whole of
/// it the `BUTTON` hit `item`.
fn switch(
    (label, state): (&str, &str),
    on: bool,
    item: u32,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    print_to(buf, x, y, x + LABEL_COLS, label, look.ink(Ink::Text));
    let ink = if on { Ink::Moss } else { Ink::Ash };
    let right = print_to(buf, x + LABEL_COLS, y, end, state, look.ink(ink));
    let hit = Region::new(Rect::new(x, y, right - x + 1, 1), cell);
    target(buf, &hit, widget::BUTTON, item);
}

/// A volume's row: its words, its quieter button (`BUTTON` hit `item`),
/// its bar, its louder button (the next item) and how loud it is.
fn volume(
    skin: &dyn Skin,
    row: &VolumeRow,
    item: u32,
    (x, y, end): (i32, i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    print_to(buf, x, y, x + LABEL_COLS, &row.label, look.ink(Ink::Text));
    let mark = |label: &str, enabled| ButtonView {
        label: label.to_owned(),
        enabled,
        lit: false,
    };
    let less = mark(LESS, row.value > 0);
    let at = x + LABEL_COLS;
    let at = button(skin, &less, (at, y, end), (widget::BUTTON, item), look, buf) + 1;
    let bar = cell_bar(buf.spec().cell_px(), at, y, BAR_COLS);
    let (value, of) = (u32::from(row.value), u32::from(row.of));
    skin.bar(bar, value, of, Ink::Moss, look, buf);
    let more = mark(MORE, row.value < row.of);
    let at = at + BAR_COLS + 1;
    let at = button(
        skin,
        &more,
        (at, y, end),
        (widget::BUTTON, item + 1),
        look,
        buf,
    );
    print_to(buf, at + 1, y, end, &row.text, look.ink(Ink::Parchment));
}
