//! The glyph skin's Workbench painter: the tab row, the recipe list down
//! the left (each row a `RECIPE` hit: its icon, its name, its chance or
//! why it can't start; the picked row reversed, the running one marked)
//! and the picked recipe's detail in a card frame on the right, the
//! quality story first, and at its foot the attempt's bar over the
//! Start / Stop button (a `BUTTON` hit, item 0).

use shuyi::prelude::{Cell, GlyphBuffer, Rect};

use super::cards::{TAB_ROWS, dotted, first_row, level_bar, pips_at, tab_row};
use super::shell::{cols, print_to};
use crate::pages::workbench::{RecipeDetail, RecipeRow, WorkbenchView};
use crate::shell::layout::{Region, Size};
use crate::skin::{FrameKind, Ink, Look, Skin, ql_band, target, widget};

/// The recipe list's width in cells.
pub const LIST_COLS: i32 = 44;
/// The mark of the recipe running.
const RUNNING: &str = "►";
/// The marks of rows above and below the list's window.
const MORE_ABOVE: &str = "▲";
/// Rows below the window.
const MORE_BELOW: &str = "▼";

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &WorkbenchView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let (Some(tabs), Some(body)) = (parts.first(), parts.get(1)) else {
        return;
    };
    tab_row(skin, &view.tabs, tabs, look, buf);
    let halves = body.split_cols(&[Size::Cells(LIST_COLS), Size::Cells(1), Size::Fill]);
    let (Some(list), Some(detail)) = (halves.first(), halves.get(2)) else {
        return;
    };
    paint_list(skin, &view.recipes, view.scroll, list, look, buf);
    if let Some(d) = &view.detail {
        paint_detail(skin, d, detail, look, buf);
    }
}

/// The recipe rows in `list`, scrolled by `scroll`.
fn paint_list(
    skin: &dyn Skin,
    rows: &[RecipeRow],
    scroll: u16,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let shown = usize::try_from(list.cells.h.max(0)).unwrap_or(0);
    let first = first_row(scroll, rows.len(), shown);
    for (i, row) in rows.iter().enumerate().skip(first).take(shown) {
        let y = list.cells.y + i32::try_from(i - first).unwrap_or(0);
        let r = Region::new(Rect::new(list.cells.x, y, list.cells.w, 1), list.cell);
        paint_row(skin, row, &r, look, buf);
        target(
            buf,
            &r,
            widget::RECIPE,
            u32::try_from(i).unwrap_or(u32::MAX),
        );
    }
    let right = list.right() - 1;
    if first > 0 {
        buf.print_fg(right, list.cells.y, MORE_ABOVE, look.ink(Ink::Dim));
    }
    if first + shown < rows.len() {
        buf.print_fg(right, list.bottom() - 1, MORE_BELOW, look.ink(Ink::Dim));
    }
}

/// One recipe row in its one-row region `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_row(skin: &dyn Skin, row: &RecipeRow, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, y, end) = (r.cells.x, r.cells.y, r.right() - 1);
    if row.selected {
        buf.fill_rect(
            r.cells,
            Cell::new(' ', look.ink(Ink::Ground), look.ink(Ink::Focus)),
        );
    }
    let ink = |normal: Ink| look.ink(if row.selected { Ink::Ground } else { normal });
    if row.active {
        buf.print_fg(x, y, RUNNING, ink(Ink::Ochre));
    }
    skin.icon(
        &row.icon.id,
        row.selected.then_some(Ink::Ground),
        x + 1,
        y,
        look,
        buf,
    );
    let note_x = (end - cols(&row.note)).max(x + 3);
    let name = if row.locked { Ink::Ash } else { Ink::Text };
    print_to(buf, x + 3, y, note_x - 1, &row.name, ink(name));
    let note = if row.locked { Ink::Danger } else { Ink::Moss };
    print_to(buf, note_x, y, end, &row.note, ink(note));
}

/// The detail of the picked recipe in `region`.
// check-text: not a data name, the view's words in the player's language
fn paint_detail(
    skin: &dyn Skin,
    d: &RecipeDetail,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let kind = if d.active {
        FrameKind::Focus
    } else {
        FrameKind::Card
    };
    skin.frame(kind, region, look, buf);
    let inner = region.inset(1);
    let (x, end) = (inner.cells.x + 1, inner.right() - 1);
    let mut y = inner.cells.y;
    let line = |buf: &mut GlyphBuffer, y: &mut i32, text: &str, ink: Ink| {
        print_to(buf, x, *y, end, text, look.ink(ink));
        *y += 1;
    };
    skin.icon(&d.icon.id, None, x, y, look, buf);
    print_to(buf, x + 2, y, end, &d.name, look.ink(Ink::Parchment));
    y += 2;
    let band = d
        .plan
        .ql
        .map_or(Ink::Text, |(_, hi)| Ink::QL_BANDS[usize::from(ql_band(hi))]);
    line(buf, &mut y, &d.ql_story, band);
    line(buf, &mut y, &d.ql_why, Ink::Dim);
    y += 1;
    let plan = &d.plan;
    let after = print_to(buf, x, y, end, &plan.chance, look.ink(Ink::Moss));
    let (cw, ch) = inner.cell;
    let rest_x = pips_at(skin, plan.stars, after + 1, y, inner.cell, look, buf) + 1;
    let rest = dotted(&[&plan.time, &plan.familiarity.text]);
    let fam_end = print_to(buf, rest_x, y, end, &rest, look.ink(Ink::Text));
    let cells = Rect::new(fam_end + 1, y, 8.min(end - fam_end - 1), 1);
    level_bar(skin, plan.familiarity.level, cells, &inner, look, buf);
    y += 1;
    line(
        buf,
        &mut y,
        &dotted(&[&plan.gain_per_hour, &plan.made_per_hour]),
        Ink::Dim,
    );
    y += 1;
    for input in &d.inputs {
        let ink = if input.missing {
            Ink::Danger
        } else {
            Ink::Text
        };
        skin.icon(&input.item.icon.id, None, x, y, look, buf);
        print_to(buf, x + 2, y, end, &input.text, look.ink(ink));
        y += 1;
    }
    if let (Some(tool), Some(words)) = (&plan.tool, &d.tool) {
        skin.icon(&tool.icon.id, None, x, y, look, buf);
        print_to(buf, x + 2, y, end, words, look.ink(Ink::Iron));
        y += 1;
    }
    if let Some(station) = &d.station {
        line(buf, &mut y, station, Ink::Bark);
    }
    for makes in &d.makes {
        line(buf, &mut y, makes, Ink::Parchment);
    }
    if let Some(why) = &d.locked {
        line(buf, &mut y, why, Ink::Danger);
    }
    let foot = inner.bottom() - 1;
    if let Some((done, of)) = d.progress {
        let at = Rect::new(
            x * cw,
            (foot - 1) * ch + ch / 4,
            (end - x).max(0) * cw,
            ch / 2,
        );
        skin.bar(at, done, of, Ink::Ochre, look, buf);
    }
    let label = format!("[ {} ]", d.button.label);
    let ink = if d.button.enabled {
        Ink::Ochre
    } else {
        Ink::Ash
    };
    print_to(buf, x, foot, end, &label, look.ink(ink));
    let button = Region::new(Rect::new(x, foot, cols(&label).min(end - x), 1), inner.cell);
    target(buf, &button, widget::BUTTON, 0);
}
