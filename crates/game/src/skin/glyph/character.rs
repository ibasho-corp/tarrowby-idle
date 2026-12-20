//! The glyph skin's character painter: the page's tab row (shared with
//! the skill pages, [`tab_row`]), then the tab's body:
//! the characteristics' sets side by side, each its name and mean over
//! its characteristics; or the skill tree in columns, each child indented
//! under its parent; or why the tab is empty.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::cards::{TAB_ROWS, tab_row};
use super::sheet::skill_line;
use super::shell::{cols, print_to};
use crate::pages::character::{CharGroup, CharacterBody, CharacterView};
use crate::shell::layout::{Region, Size};
use crate::skin::{Ink, Look, Skin};

/// A set of characteristics' width, in cells.
const SET_COLS: i32 = 30;
/// A column of the tree, in cells, with its gap.
const TREE_COLS: i32 = 32;
/// The gap after a tree column.
const GAP: i32 = 2;

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &CharacterView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = body.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let (Some(tabs), Some(rest)) = (parts.first(), parts.get(1)) else {
        return;
    };
    tab_row(skin, &view.tabs, tabs, look, buf);
    match &view.body {
        CharacterBody::Characteristics(sets) => characteristics(sets, rest, look, buf),
        CharacterBody::Tree(rows) => {
            let height = usize::try_from(rest.cells.h.max(1)).unwrap_or(1);
            for (n, column) in rows.chunks(height).enumerate() {
                let x = rest.cells.x + i32::try_from(n).unwrap_or(i32::MAX / 2) * TREE_COLS;
                if x >= rest.right() {
                    return;
                }
                let w = (TREE_COLS - GAP).min(rest.right() - x);
                for (i, skill) in column.iter().enumerate() {
                    let y = rest.cells.y + i32::try_from(i).unwrap_or(0);
                    let r = Region::new(Rect::new(x, y, w, 1), rest.cell);
                    skill_line(skin, skill, &r, look, buf);
                }
            }
        }
        CharacterBody::Empty(why) => {
            let r = rest.cells;
            print_to(buf, r.x, r.y, rest.right(), why, look.ink(Ink::Dim));
        }
    }
}

/// The sets side by side in `r`.
// check-text: not a data name, the view's words in the player's language
fn characteristics(sets: &[CharGroup], r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    for (n, set) in sets.iter().enumerate() {
        let x = r.cells.x + i32::try_from(n).unwrap_or(i32::MAX / 2) * SET_COLS;
        if x >= r.right() {
            return;
        }
        let end = (x + SET_COLS - GAP).min(r.right());
        let y = r.cells.y;
        print_to(
            buf,
            x,
            y,
            end,
            &set.name.to_uppercase(),
            look.ink(Ink::Parchment),
        );
        buf.print_fg(
            end - cols(&set.mean),
            y,
            &set.mean,
            look.ink(Ink::Parchment),
        );
        for (i, ch) in set.chars.iter().enumerate() {
            let y = y + 2 + i32::try_from(i).unwrap_or(0);
            if y >= r.bottom() {
                break;
            }
            print_to(buf, x, y, end, &ch.name, look.ink(Ink::Text));
            buf.print_fg(end - cols(&ch.text), y, &ch.text, look.ink(Ink::Text));
        }
    }
}
