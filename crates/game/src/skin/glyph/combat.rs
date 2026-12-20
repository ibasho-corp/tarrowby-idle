//! The glyph skin's combat painter: the areas down the left, each area a
//! row and each of its creatures a row under it (every one a `CREATURE`
//! hit, `pages::combat::target`), and the fight panel on the right: the
//! character's wounds (the flee line a mark on the bar), weapon and swing,
//! the foe's name, wounds and swing, the wait for the next foe or the
//! time left while dead, the last kill's loot, the kills, and Flee (a
//! `BUTTON` hit).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay};

use super::cell_bar;
use super::shell::{cols, print_to};
use crate::pages::BarView;
use crate::pages::combat::{self, AreaRow, CombatView, FightView, YouView};
use crate::shell::layout::{Region, Size};
use crate::skin::{Ink, Look, Skin, target, widget};

/// The areas' column, in cells.
const AREAS_COLS: i32 = 46;
/// A bar's width, in cells.
const BAR_COLS: i32 = 24;
/// The mark of what is being fought.
const ACTIVE: &str = "►";
/// Between the parts of a line.
const DOT: &str = " · ";
/// Flee's brackets.
const OPEN: &str = "[ ";
/// Flee's closing bracket.
const CLOSE: &str = " ]";

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &CombatView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = body.split_cols(&[Size::Cells(AREAS_COLS), Size::Cells(2), Size::Fill]);
    let (Some(left), Some(right)) = (parts.first(), parts.get(2)) else {
        return;
    };
    areas(skin, view, left, look, buf);
    panel(skin, view, right, look, buf);
}

/// A one-row region of `r`'s cells at row `y`.
fn row(r: &Region, y: i32) -> Region {
    Region::new(Rect::new(r.cells.x, y, r.cells.w, 1), r.cell)
}

/// The areas and their creatures.
// check-text: not a data name, the view's words in the player's language
fn areas(skin: &dyn Skin, view: &CombatView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, end) = (r.cells.x, r.right());
    print_to(
        buf,
        x,
        r.cells.y,
        end,
        &view.areas_title,
        look.ink(Ink::Parchment),
    );
    let mut y = r.cells.y + 2;
    for (i, area) in view.areas.iter().enumerate() {
        if y >= r.bottom() {
            return;
        }
        area_row(skin, area, x, y, end, look, buf);
        target(buf, &row(r, y), widget::CREATURE, combat::target(i, 0));
        y += 1;
        for (n, foe) in area.foes.iter().enumerate() {
            if y >= r.bottom() {
                return;
            }
            if foe.active {
                buf.print_fg(x + 2, y, ACTIVE, look.ink(Ink::Ochre));
            }
            skin.icon(&foe.icon.id, None, x + 4, y, look, buf);
            let share_at = end - cols(&foe.share);
            let ink = if area.locked.is_some() {
                Ink::Dim
            } else {
                Ink::Text
            };
            print_to(buf, x + 6, y, share_at - 1, &foe.name, look.ink(ink));
            buf.print_fg(share_at, y, &foe.share, look.ink(Ink::Dim));
            target(buf, &row(r, y), widget::CREATURE, combat::target(i, n + 1));
            y += 1;
        }
        y += 1;
    }
}

/// An area's own row: the mark, its icon, its name and why it is locked.
// check-text: not a data name, the view's words in the player's language
fn area_row(
    skin: &dyn Skin,
    area: &AreaRow,
    x: i32,
    y: i32,
    end: i32,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if area.active {
        buf.print_fg(x, y, ACTIVE, look.ink(Ink::Ochre));
    }
    skin.icon(&area.icon.id, None, x + 2, y, look, buf);
    let ink = match (area.locked.is_some(), area.active) {
        (true, _) => Ink::Dim,
        (false, true) => Ink::Ochre,
        (false, false) => Ink::Parchment,
    };
    let at = print_to(buf, x + 4, y, end, &area.name, look.ink(ink));
    if let Some(why) = &area.locked {
        let at = print_to(buf, at, y, end, DOT, look.ink(Ink::Dim));
        print_to(buf, at, y, end, why, look.ink(Ink::Danger));
    }
}

/// A bar of `bar` at column `x` of row `y`, its time left after it.
fn timed_bar(
    skin: &dyn Skin,
    bar: &BarView,
    ink: Ink,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    skin.bar(
        cell_bar(cell, x, y, BAR_COLS),
        bar.done,
        bar.total,
        ink,
        look,
        buf,
    );
    print_to(
        buf,
        x + BAR_COLS + 1,
        y,
        end,
        &bar.left,
        look.ink(Ink::Parchment),
    );
}

/// A wounds bar of `wounds` of `of` at column `x` of row `y`, `text`
/// after it.
#[expect(
    clippy::too_many_arguments,
    reason = "a bar's place and parts, each plain"
)]
fn wounds_bar(
    skin: &dyn Skin,
    (wounds, of): (u32, u32),
    text: &str,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    flee_at: Option<u32>,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let at = cell_bar(cell, x, y, BAR_COLS);
    skin.bar(at, wounds, of, Ink::Danger, look, buf);
    if let Some(line) = flee_at.filter(|_| of > 0) {
        let dx = i64::from(at.w) * i64::from(line.min(of)) / i64::from(of);
        let mark = Rect::new(at.x + i32::try_from(dx).unwrap_or(0), at.y, 1, at.h);
        buf.add_overlay(Overlay::new(mark, look.ink(Ink::Ochre), Layer::Under));
    }
    print_to(buf, x + BAR_COLS + 1, y, end, text, look.ink(Ink::Text));
}

/// The fight panel.
// check-text: not a data name, the view's words in the player's language
fn panel(skin: &dyn Skin, view: &CombatView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, end, cell) = (r.cells.x, r.right(), r.cell);
    let mut y = r.cells.y;
    y = you(skin, &view.you, (x, y, end), cell, look, buf) + 1;
    match (&view.fight, &view.dead) {
        (_, Some(dead)) => {
            print_to(buf, x, y, end, &view.dead_text, look.ink(Ink::Danger));
            timed_bar(skin, dead, Ink::Danger, (x, y + 1, end), cell, look, buf);
            y += 3;
        }
        (Some(fight), None) => y = foe(skin, fight, (x, y, end), cell, look, buf) + 1,
        (None, None) => {
            print_to(buf, x, y, end, &view.idle, look.ink(Ink::Dim));
            y += 2;
        }
    }
    if let Some(loot) = &view.loot {
        print_to(buf, x, y, end, loot, look.ink(Ink::Moss));
    }
    print_to(buf, x, y + 1, end, &view.kills, look.ink(Ink::Dim));
    let label = format!("{OPEN}{}{CLOSE}", view.flee.label);
    let ink = if view.flee.enabled {
        Ink::Ochre
    } else {
        Ink::Ash
    };
    let fy = y + 3;
    if fy < r.bottom() {
        let right = print_to(buf, x, fy, end, &label, look.ink(ink));
        let hit = Region::new(Rect::new(x, fy, right - x, 1), cell);
        target(buf, &hit, widget::BUTTON, combat::FLEE);
    }
}

/// The character's lines from row `y`; says the row after them.
// check-text: not a data name, the view's words in the player's language
fn you(
    skin: &dyn Skin,
    you: &YouView,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    print_to(buf, x, y, end, &you.title, look.ink(Ink::Parchment));
    let wounds = (you.wounds, you.of);
    let flee = Some(you.flee_at);
    wounds_bar(
        skin,
        wounds,
        &you.wounds_text,
        (x, y + 1, end),
        cell,
        flee,
        look,
        buf,
    );
    print_to(buf, x, y + 2, end, &you.weapon, look.ink(Ink::Text));
    match &you.swing {
        Some(swing) => {
            timed_bar(skin, swing, Ink::Ochre, (x, y + 3, end), cell, look, buf);
            y + 4
        }
        None => y + 3,
    }
}

/// The foe's lines, or the wait for the next, from row `y`; says the row
/// after them.
// check-text: not a data name, the view's words in the player's language
fn foe(
    skin: &dyn Skin,
    fight: &FightView,
    (x, y, end): (i32, i32, i32),
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    print_to(buf, x, y, end, &fight.area, look.ink(Ink::Dim));
    let y = y + 1;
    match (&fight.foe, &fight.next) {
        (Some(foe), _) => {
            skin.icon(&foe.icon.id, None, x, y, look, buf);
            print_to(buf, x + 2, y, end, &foe.name, look.ink(Ink::Parchment));
            let wounds = (foe.wounds, foe.of);
            wounds_bar(
                skin,
                wounds,
                &foe.wounds_text,
                (x, y + 1, end),
                cell,
                None,
                look,
                buf,
            );
            timed_bar(
                skin,
                &foe.swing,
                Ink::Iron,
                (x, y + 2, end),
                cell,
                look,
                buf,
            );
            y + 3
        }
        (None, Some(next)) => {
            print_to(buf, x, y, end, &fight.next_text, look.ink(Ink::Text));
            timed_bar(skin, next, Ink::Iron, (x, y + 1, end), cell, look, buf);
            y + 2
        }
        (None, None) => y,
    }
}
