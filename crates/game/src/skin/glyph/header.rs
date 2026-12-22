//! The header painter: the page's icon over both lines, the title line (the
//! page's title, its lead skill with the decimals dimmed, the coins and the
//! bank's slots on the right), the active strip (what runs, a pixel bar,
//! the time left, the spark mark, and the meters on the right), and a rule
//! under them, with the Menu button at the title line's end. The whole
//! header is one hit, `HEADER`, and the button another (item [`MENU`]).

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::{button, cols, print_to};
use crate::shell::layout::Region;
use crate::skin::{Ink, Look, Skin, icon_over, target, widget};
use crate::view::header::MENU;
use crate::view::{ButtonView, HeaderView};

/// The running mark.
const RUNNING: &str = "►";
/// Between the parts of a line.
const DOT: &str = " · ";
/// The spark mark's icon id.
// check-text: not player text, an icon id
const SPARK: &str = "spark";
/// The coins' icon id.
// check-text: not player text, an icon id
const COINS: &str = "coins";
/// The active strip's bar, in cells.
const BAR_COLS: i32 = 16;
/// A meter's bar, in cells.
const METER_COLS: i32 = 6;
/// The page's icon, in cells: over the title line and the strip.
const ICON: (i32, i32) = (4, 2);
/// The rule under the header.
const RULE: char = '─';

/// Paints `view` in `region` (three rows; fewer show less).
pub fn paint(
    skin: &dyn Skin,
    view: &HeaderView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.cells;
    if r.is_empty() {
        return;
    }
    let (left, end) = (r.x + 1, r.x + r.w - 1);
    let x = left + ICON.0 + 1;
    let menu_at = (end - cols(&view.menu) - 2).max(x);
    let icon = Rect::new(left, r.y, ICON.0, ICON.1.min(r.h));
    icon_over(skin, &view.icon.id, None, icon, look, buf);
    title_line(skin, view, x, r.y, menu_at - 2, look, buf);
    if r.h > 1 {
        strip(skin, view, region, r.y + 1, look, buf);
    }
    if r.h > 2 {
        let line: String = std::iter::repeat_n(RULE, usize::try_from(r.w).unwrap_or(0)).collect();
        buf.print_fg(r.x, r.y + 2, &line, look.ink(Ink::Edge));
    }
    target(buf, region, widget::HEADER, 0);
    let menu = ButtonView {
        label: view.menu.clone(),
        enabled: true,
        lit: false,
    };
    button(
        &menu,
        (menu_at, r.y, end),
        (widget::HEADER, MENU),
        look,
        buf,
    );
}

/// Row 0: the page, its skill, the coins and the bank.
// check-text: not a data name, the view's words in the player's language
fn title_line(
    skin: &dyn Skin,
    view: &HeaderView,
    x: i32,
    y: i32,
    end: i32,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let bank = view.bank_text.as_str();
    let right = cols(&view.coins) + cols(DOT) + cols(bank) + 3;
    let left_end = (end - right).max(x);
    let mut at = print_to(buf, x, y, left_end, &view.title, look.ink(Ink::Parchment));
    if let Some(skill) = &view.skill {
        at = print_to(buf, at, y, left_end, DOT, look.ink(Ink::Dim));
        if skill.name != view.title {
            at = print_to(buf, at, y, left_end, &skill.name, look.ink(Ink::Text));
            at = print_to(buf, at, y, left_end, " ", look.ink(Ink::Text));
        }
        at = print_to(buf, at, y, left_end, &skill.whole, look.ink(Ink::Parchment));
        print_to(buf, at, y, left_end, &skill.decimals, look.ink(Ink::Dim));
    }
    let start = (end - right).max(x);
    skin.icon(COINS, None, start, y, look, buf);
    let at = print_to(buf, start + 3, y, end, &view.coins, look.ink(Ink::Ochre));
    let at = print_to(buf, at, y, end, DOT, look.ink(Ink::Dim));
    print_to(buf, at, y, end, bank, look.ink(Ink::Text));
}

/// Row 1: the active strip.
// check-text: not a data name, the view's words in the player's language
fn strip(
    skin: &dyn Skin,
    view: &HeaderView,
    region: &Region,
    y: i32,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.cells;
    let (x, end) = (r.x + ICON.0 + 2, r.x + r.w - 1);
    let meters_cols: i32 = view
        .meters
        .iter()
        .map(|m| cols(&m.label) + 1 + METER_COLS + 2)
        .sum();
    let meters_at = (end - meters_cols).max(x);
    let cell = region.cell;
    let bar_px = |col: i32, cells: i32| {
        Rect::new(
            col * cell.0,
            y * cell.1 + cell.1 / 4,
            cells * cell.0,
            (cell.1 / 2).max(1),
        )
    };
    match &view.active {
        Some(active) => {
            buf.print_fg(x, y, RUNNING, look.ink(Ink::Ochre));
            let at = print_to(buf, x + 2, y, meters_at, &active.name, look.ink(Ink::Text)) + 1;
            if at + BAR_COLS < meters_at {
                skin.bar(
                    bar_px(at, BAR_COLS),
                    active.done,
                    active.total,
                    Ink::Ochre,
                    look,
                    buf,
                );
                let at = print_to(
                    buf,
                    at + BAR_COLS + 1,
                    y,
                    meters_at,
                    &active.left,
                    look.ink(Ink::Parchment),
                );
                if active.spark {
                    skin.icon(SPARK, None, at + 1, y, look, buf);
                }
            }
        }
        None => {
            print_to(buf, x, y, meters_at, &view.idle, look.ink(Ink::Dim));
        }
    }
    let mut at = meters_at;
    for meter in &view.meters {
        at = print_to(buf, at, y, end, &meter.label, look.ink(Ink::Dim)) + 1;
        if at + METER_COLS <= end {
            skin.bar(
                bar_px(at, METER_COLS),
                meter.value,
                meter.of,
                Ink::Moss,
                look,
                buf,
            );
        }
        at += METER_COLS + 2;
    }
}
