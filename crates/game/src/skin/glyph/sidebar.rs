//! The glyph skin's sidebar painter: its frame, the game's name, the rows
//! of its window (each a hit, `SIDEBAR`, whose item is the row's index),
//! marks where more rows are above or below, and the characteristics
//! under a rule.
//!
//! A group row is its fold mark and its name in capitals; a page row its
//! icon, name and lead skill's whole points, with the skill's fraction as
//! a one-pixel bar along the row's foot. The page shown is in ochre, the
//! running page has a mark, and the focused row is drawn reversed.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::{cols, print_to};
use crate::shell::layout::Region;
use crate::skin::{FrameKind, Ink, Look, Skin, target, widget};
use crate::view::Level;
use crate::view::sidebar::{RowKind, SidebarParts, SidebarRow, SidebarView};

/// The fold marks: open and folded.
const OPEN: &str = "▼";
/// A folded group's mark.
const FOLDED: &str = "►";
/// The mark of the page that is running.
const RUNNING: &str = "►";
/// The marks of rows above and below the window.
const MORE_ABOVE: &str = "▲";
/// Rows below the window.
const MORE_BELOW: &str = "▼";
/// The rule over the footer.
const RULE: char = '─';

/// Paints `view` in `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &SidebarView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    skin.frame(FrameKind::Panel, region, look, buf);
    let parts = SidebarParts::of(region, view.chars.len());
    let title = parts.title.cells;
    print_to(
        buf,
        title.x,
        title.y,
        title.x + title.w,
        &view.title,
        look.ink(Ink::Ochre),
    );
    let list = parts.list;
    let first = usize::from(view.first);
    let shown = parts.list_rows();
    for (n, row) in view.rows.iter().enumerate().skip(first).take(shown) {
        let offset = i32::try_from(n - first).unwrap_or(0);
        let r = Region::new(
            Rect::new(list.cells.x, list.cells.y + offset, list.cells.w, 1),
            list.cell,
        );
        paint_row(skin, row, &r, look, buf);
        target(
            buf,
            &r,
            widget::SIDEBAR,
            u32::try_from(n).unwrap_or(u32::MAX),
        );
    }
    let right = list.right() - 1;
    if first > 0 {
        buf.print_fg(right, list.cells.y, MORE_ABOVE, look.ink(Ink::Dim));
    }
    if first + shown < view.rows.len() {
        buf.print_fg(right, list.bottom() - 1, MORE_BELOW, look.ink(Ink::Dim));
    }
    let rule = parts.rule.cells;
    let line: String =
        std::iter::repeat_n(RULE, usize::try_from(rule.w.max(0)).unwrap_or(0)).collect();
    buf.print_fg(rule.x, rule.y, &line, look.ink(Ink::Edge));
    let footer = parts.footer.cells;
    for (i, line) in view.chars.iter().enumerate() {
        let y = footer.y + i32::try_from(i).unwrap_or(0);
        let end = footer.x + footer.w;
        print_to(buf, footer.x, y, end, &line.name, look.ink(Ink::Parchment));
        let x = (end - cols(&line.text)).max(footer.x);
        buf.print_fg(x, y, &line.text, look.ink(Ink::Text));
    }
}

/// Paints `row` in its one-row region `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_row(skin: &dyn Skin, row: &SidebarRow, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, y, end) = (r.cells.x, r.cells.y, r.right());
    if row.focused {
        buf.fill_rect(
            r.cells,
            shuyi::prelude::Cell::new(' ', look.ink(Ink::Ground), look.ink(Ink::Focus)),
        );
    }
    let ink = |normal: Ink| look.ink(if row.focused { Ink::Ground } else { normal });
    match row.kind {
        RowKind::Group => {
            let mark = if row.open == Some(false) {
                FOLDED
            } else {
                OPEN
            };
            buf.print_fg(x, y, mark, ink(Ink::Dim));
            print_to(buf, x + 2, y, end, &row.name.to_uppercase(), ink(Ink::Dim));
        }
        RowKind::Page | RowKind::Fixed => {
            if row.active {
                buf.print_fg(x, y, RUNNING, ink(Ink::Ochre));
            }
            let icon_ink = row.focused.then_some(Ink::Ground);
            skin.icon(&row.icon.id, icon_ink, x + 1, y, look, buf);
            let level = row.level.map_or_else(String::new, |l| l.whole.to_string());
            let name_end = end - cols(&level) - 1;
            let name_ink = if row.current { Ink::Ochre } else { Ink::Text };
            print_to(buf, x + 3, y, name_end, &row.name, ink(name_ink));
            if let Some(level) = row.level {
                buf.print_fg(
                    end - cols(&level.whole.to_string()),
                    y,
                    &level.whole.to_string(),
                    ink(Ink::Parchment),
                );
                fraction(skin, level, r, look, buf);
            }
        }
    }
}

/// The fraction of `level` as a one-pixel bar along the foot of `r`, from
/// the name's column.
fn fraction(skin: &dyn Skin, level: Level, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let px = r.px();
    let indent = 3 * r.cell.0;
    let at = Rect::new(px.x + indent, px.y + px.h - 1, (px.w - indent).max(0), 1);
    skin.bar(at, level.micro, Level::SCALE, Ink::Moss, look, buf);
}
