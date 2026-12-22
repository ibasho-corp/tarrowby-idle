//! The glyph skin's Workbench painter: the tab row, the recipe list down
//! the left (each row a `RECIPE` hit two cells high: its icon, its name,
//! and under it its chance or why it can't start; the picked row on a
//! ground of its own, the running one marked)
//! and the picked recipe's detail in a card frame on the right, the
//! quality story first, and at its foot the attempt's bar over the
//! Start / Stop button (a `BUTTON` hit, item 0).

use shuyi::prelude::{Cell, GlyphBuffer, Rect};

use super::cards::{TAB_ROWS, dotted, level_bar, pips_at, tab_row};
use super::scroll::height;
use super::shell::{button, print_to};
use crate::pages::workbench::{RecipeDetail, RecipeRow, WorkbenchView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::{FrameKind, Ink, Look, Skin, icon_over, ql_band, target, widget};
use crate::view::ScrollView;

/// The recipe list's width in cells.
pub const LIST_COLS: i32 = 44;
/// A recipe's rows in the list.
const RECIPE_ROWS: i32 = 2;
/// An icon two rows high, in cells: 32 pixels square.
const SMALL: (i32, i32) = (4, 2);
/// The picked recipe's icon, in cells: 96 pixels square.
const LARGE: (i32, i32) = (12, 6);
/// The mark of the recipe running.
const RUNNING: &str = "►";

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &WorkbenchView,
    scroll: ScrollView,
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
    paint_list(skin, &view.recipes, scroll, list, look, buf);
    if let Some(d) = &view.detail {
        paint_detail(skin, d, detail, look, buf);
    }
}

/// How many recipes the page's inside `region` lists at once, and how
/// many there are.
pub fn rows(view: &WorkbenchView, region: &Region) -> (usize, usize) {
    let tabs = usize::try_from(TAB_ROWS).unwrap_or(0);
    let each = usize::try_from(RECIPE_ROWS).unwrap_or(1);
    (
        height(region).saturating_sub(tabs) / each,
        view.recipes.len(),
    )
}

/// The recipe rows in `list`, scrolled by `scroll`.
fn paint_list(
    skin: &dyn Skin,
    rows: &[RecipeRow],
    scroll: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let list = super::scroll::paint(skin, Bar::Page, scroll, list, look, buf);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    for (i, row) in rows.iter().enumerate().skip(first).take(shown) {
        let y = list.cells.y + i32::try_from(i - first).unwrap_or(0) * RECIPE_ROWS;
        let cells = Rect::new(list.cells.x, y, list.cells.w, RECIPE_ROWS);
        let r = Region::new(cells, list.cell);
        paint_row(skin, row, &r, look, buf);
        target(
            buf,
            &r,
            widget::RECIPE,
            u32::try_from(i).unwrap_or(u32::MAX),
        );
    }
}

/// One recipe in its region `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_row(skin: &dyn Skin, row: &RecipeRow, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, y, end) = (r.cells.x, r.cells.y, r.right() - 1);
    if row.selected {
        buf.fill_rect(
            r.cells,
            Cell::new(' ', look.ink(Ink::Text), look.ink(Ink::Well)),
        );
    }
    let ink = |ink: Ink| look.ink(ink);
    if row.active {
        buf.print_fg(x, y, RUNNING, ink(Ink::Ochre));
    }
    let spent = row.locked.then_some(Ink::Ash);
    let icon = Rect::new(x + 1, y, SMALL.0, SMALL.1);
    icon_over(skin, &row.icon.id, spent, icon, look, buf);
    let tx = x + SMALL.0 + 2;
    let name = match (row.locked, row.selected) {
        (true, _) => Ink::Ash,
        (false, true) => Ink::Ochre,
        (false, false) => Ink::Text,
    };
    print_to(buf, tx, y, end, &row.name, ink(name));
    let note = if row.locked { Ink::Danger } else { Ink::Moss };
    print_to(buf, tx, y + 1, end, &row.note, ink(note));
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
        FrameKind::Active
    } else {
        FrameKind::Card
    };
    skin.frame(kind, region, look, buf);
    let inner = region.inset(1);
    let (left, end) = (inner.cells.x + 1, inner.right() - 1);
    let top = inner.cells.y;
    // The large icon, and the quality story beside it.
    let x = left + LARGE.0 + 2;
    let mut y = top;
    let line = |buf: &mut GlyphBuffer, y: &mut i32, text: &str, ink: Ink| {
        print_to(buf, x, *y, end, text, look.ink(ink));
        *y += 1;
    };
    let spent = d.locked.is_some().then_some(Ink::Ash);
    let icon = Rect::new(left, top, LARGE.0, LARGE.1);
    icon_over(skin, &d.icon.id, spent, icon, look, buf);
    print_to(buf, x, y, end, &d.name, look.ink(Ink::Parchment));
    y += 2;
    let band = d
        .plan
        .ql
        .map_or(Ink::Text, |(_, hi)| Ink::QL_BANDS[usize::from(ql_band(hi))]);
    line(buf, &mut y, &d.ql_story, band);
    line(buf, &mut y, &d.ql_why, Ink::Dim);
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
    // What it takes, uses and makes, under the icon.
    let x = left;
    let tx = x + SMALL.0 + 1;
    y = top + LARGE.1 + 1;
    for input in &d.inputs {
        let ink = if input.missing {
            Ink::Danger
        } else {
            Ink::Text
        };
        let icon = Rect::new(x, y, SMALL.0, SMALL.1);
        let spent = input.missing.then_some(Ink::Ash);
        icon_over(skin, &input.item.icon.id, spent, icon, look, buf);
        print_to(buf, tx, y, end, &input.text, look.ink(ink));
        y += SMALL.1;
    }
    if let (Some(tool), Some(words)) = (&plan.tool, &d.tool) {
        let icon = Rect::new(x, y, SMALL.0, SMALL.1);
        icon_over(skin, &tool.icon.id, None, icon, look, buf);
        print_to(buf, tx, y, end, words, look.ink(Ink::Iron));
        y += SMALL.1;
    }
    y += 1;
    let line = |buf: &mut GlyphBuffer, y: &mut i32, text: &str, ink: Ink| {
        print_to(buf, x, *y, end, text, look.ink(ink));
        *y += 1;
    };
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
    button(
        skin,
        &d.button,
        (x, foot, end),
        (widget::BUTTON, 0),
        look,
        buf,
    );
}
