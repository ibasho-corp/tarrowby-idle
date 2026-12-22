//! The combat painter: the areas down the left, each area and each of its
//! creatures under it with its picture (every one a `CREATURE` hit,
//! `pages::combat::target`), and the fight panel on the right: the
//! character and the foe side by side, each a large picture over its
//! wounds (the character's flee line a mark on the bar) and its swing; in
//! the foe's place the wait for the next one, or the time left while dead;
//! then the last kill's loot, the kills, and Flee (a `BUTTON` hit).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay};

use super::cell_bar;
use super::modal::wrap;
use super::scroll::height;
use super::shell::{button, cols, print_to};
use crate::pages::BarView;
use crate::pages::combat::{self, AreaRow, CombatView, FoeRow, YouView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::{FrameKind, Ink, Look, Skin, icon_over, target, widget};
use crate::view::ScrollView;

/// The areas' column, in cells.
const AREAS_COLS: i32 = 46;
/// A bar's width, in cells.
const BAR_COLS: i32 = 28;
/// An area's rows, its icon as tall as them.
const AREA_ROWS: i32 = 2;
/// A creature's rows, its icon as tall as them.
const FOE_ROWS: i32 = 3;
/// A fighter's picture, in cells: 160 pixels square.
const PORTRAIT: (i32, i32) = (20, 10);
/// A fighter's panel's rows: its frame, its name, its picture, a gap, its
/// four lines and a gap.
const FIGHTER_ROWS: i32 = 19;
/// The character's picture.
// check-text: not player text, an icon id
const YOU: &str = "page.character";
/// The mark of what is being fought.
const ACTIVE: &str = "►";

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &CombatView,
    scroll: ScrollView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = body.split_cols(&[Size::Cells(AREAS_COLS), Size::Cells(2), Size::Fill]);
    let (Some(left), Some(right)) = (parts.first(), parts.get(2)) else {
        return;
    };
    areas(skin, view, scroll, left, look, buf);
    panel(skin, view, right, look, buf);
}

/// The `h` rows of `r`'s cells from row `y`.
fn rows_at(r: &Region, y: i32, h: i32) -> Region {
    Region::new(Rect::new(r.cells.x, y, r.cells.w, h), r.cell)
}

/// `n` as a count.
fn count(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// The rows over the areas' list: its heading and a gap.
const AREAS_TOP: i32 = 2;

/// How many rows of areas and creatures the page's inside `body` shows,
/// and how many there are, a gap after each area.
pub fn rows(view: &CombatView, body: &Region) -> (usize, usize) {
    let top = count(AREAS_TOP);
    let rows = |a: &AreaRow| count(AREA_ROWS) + a.foes.len() * count(FOE_ROWS) + 1;
    let all: usize = view.areas.iter().map(rows).sum();
    (height(body).saturating_sub(top), all.saturating_sub(1))
}

/// The areas and their creatures, scrolled by `scroll`.
// check-text: not a data name, the view's words in the player's language
fn areas(
    skin: &dyn Skin,
    view: &CombatView,
    scroll: ScrollView,
    r: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let (x, end) = (r.cells.x, r.right());
    print_to(
        buf,
        x,
        r.cells.y,
        end,
        &view.areas_title,
        look.ink(Ink::Parchment),
    );
    let top = r.cells.y + AREAS_TOP;
    let list = Rect::new(r.cells.x, top, r.cells.w, (r.bottom() - top).max(0));
    let list = Region::new(list, r.cell);
    let r = &super::scroll::paint(skin, Bar::Page, scroll, &list, look, buf);
    let end = r.right();
    let shown = |y: i32, h: i32| y >= top && y + h <= r.bottom();
    let mut y = top - i32::from(scroll.first);
    for (i, area) in view.areas.iter().enumerate() {
        if shown(y, AREA_ROWS) {
            area_row(skin, area, x, y, end, look, buf);
            let hit = rows_at(r, y, AREA_ROWS);
            target(buf, &hit, widget::CREATURE, combat::target(i, 0));
        }
        y += AREA_ROWS;
        for (n, foe) in area.foes.iter().enumerate() {
            if shown(y, FOE_ROWS) {
                let open = area.locked.is_none();
                foe_row(skin, foe, open, (x, y, end), look, buf);
                let hit = rows_at(r, y, FOE_ROWS);
                target(buf, &hit, widget::CREATURE, combat::target(i, n + 1));
            }
            y += FOE_ROWS;
        }
        y += 1;
    }
}

/// A creature's row under its area, spent when the area isn't `open`.
// check-text: not a data name, the view's words in the player's language
fn foe_row(
    skin: &dyn Skin,
    foe: &FoeRow,
    open: bool,
    (x, y, end): (i32, i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if foe.active {
        buf.print_fg(x + 2, y + 1, ACTIVE, look.ink(Ink::Ochre));
    }
    let spent = (!open).then_some(Ink::Ash);
    let icon = Rect::new(x + 4, y, 2 * FOE_ROWS, FOE_ROWS);
    icon_over(skin, &foe.icon.id, spent, icon, look, buf);
    let (tx, y) = (x + 5 + 2 * FOE_ROWS, y + 1);
    let share_at = end - cols(&foe.share);
    let ink = if open { Ink::Text } else { Ink::Dim };
    print_to(buf, tx, y, share_at - 1, &foe.name, look.ink(ink));
    buf.print_fg(share_at, y, &foe.share, look.ink(Ink::Dim));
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
    let spent = area.locked.is_some().then_some(Ink::Ash);
    let icon = Rect::new(x + 2, y, 2 * AREA_ROWS, AREA_ROWS);
    icon_over(skin, &area.icon.id, spent, icon, look, buf);
    let tx = x + 3 + 2 * AREA_ROWS;
    let ink = match (area.locked.is_some(), area.active) {
        (true, _) => Ink::Dim,
        (false, true) => Ink::Ochre,
        (false, false) => Ink::Parchment,
    };
    print_to(buf, tx, y, end, &area.name, look.ink(ink));
    if let Some(why) = &area.locked {
        print_to(buf, tx, y + 1, end, why, look.ink(Ink::Danger));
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

/// A wounds bar of `wounds` of `of` over row `y`, `text` under it.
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
    let at = cell_bar(cell, x, y, end - x);
    skin.bar(at, wounds, of, Ink::Danger, look, buf);
    if let Some(line) = flee_at.filter(|_| of > 0) {
        let dx = i64::from(at.w) * i64::from(line.min(of)) / i64::from(of);
        let mark = Rect::new(at.x + i32::try_from(dx).unwrap_or(0), at.y, 1, at.h);
        buf.add_overlay(Overlay::new(mark, look.ink(Ink::Ochre), Layer::Under));
    }
    print_to(buf, x, y + 1, end, text, look.ink(Ink::Text));
}

/// The fight panel: the character and the foe side by side, each a frame
/// with its picture, and under them the last kill's loot, the kills and
/// Flee.
// check-text: not a data name, the view's words in the player's language
fn panel(skin: &dyn Skin, view: &CombatView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, end) = (r.cells.x, r.right());
    let parts = r.split_rows(&[Size::Cells(FIGHTER_ROWS), Size::Cells(1), Size::Fill]);
    let (Some(ring), Some(under)) = (parts.first(), parts.get(2)) else {
        return;
    };
    let sides = ring.split_cols(&[Size::Fill, Size::Cells(2), Size::Fill]);
    if let (Some(left), Some(right)) = (sides.first(), sides.get(2)) {
        you(skin, &view.you, view.dead.is_some(), left, look, buf);
        foe(skin, view, right, look, buf);
    }
    let y = under.cells.y;
    if let Some(loot) = &view.loot {
        print_to(buf, x, y, end, loot, look.ink(Ink::Moss));
    }
    print_to(buf, x, y + 1, end, &view.kills, look.ink(Ink::Dim));
    if y + 3 < r.bottom() {
        let hit = (widget::BUTTON, combat::FLEE);
        button(skin, &view.flee, (x, y + 3, end), hit, look, buf);
    }
}

/// A fighter's frame in `r`, `name` over its picture `icon`, dimmed when
/// `spent`; says where its lines go: their column, first row and end.
fn fighter(
    skin: &dyn Skin,
    (name, icon): (&str, &str),
    spent: bool,
    r: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) -> (i32, i32, i32) {
    skin.frame(FrameKind::Card, r, look, buf);
    let (x, y, end) = (r.cells.x + 2, r.cells.y + 1, r.right() - 2);
    print_to(buf, x, y, end, name, look.ink(Ink::Parchment));
    let at = r.cells.x + (r.cells.w - PORTRAIT.0) / 2;
    let picture = Rect::new(at, y + 1, PORTRAIT.0, PORTRAIT.1);
    icon_over(skin, icon, spent.then_some(Ink::Ash), picture, look, buf);
    (x, y + PORTRAIT.1 + 2, end)
}

/// The character's side in `r`: its wounds, its weapon and its swing.
// check-text: not a data name, the view's words in the player's language
fn you(skin: &dyn Skin, you: &YouView, dead: bool, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let (x, y, end) = fighter(skin, (&you.title, YOU), dead, r, look, buf);
    let wounds = (you.wounds, you.of);
    let flee = Some(you.flee_at);
    let text = &you.wounds_text;
    wounds_bar(skin, wounds, text, (x, y, end), r.cell, flee, look, buf);
    print_to(buf, x, y + 2, end, &you.weapon, look.ink(Ink::Text));
    if let Some(swing) = &you.swing {
        timed_bar(skin, swing, Ink::Ochre, (x, y + 3, end), r.cell, look, buf);
    }
}

/// The foe's side in `r`: the foe standing, the wait for the next, the
/// time left while dead, or what to do when nothing is fought.
// check-text: not a data name, the view's words in the player's language
fn foe(skin: &dyn Skin, view: &CombatView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let fight = view.fight.as_ref().filter(|_| view.dead.is_none());
    if let Some((fight, foe)) = fight.and_then(|f| Some((f, f.foe.as_ref()?))) {
        let head = (foe.name.as_str(), foe.icon.id.as_str());
        let (x, y, end) = fighter(skin, head, false, r, look, buf);
        let wounds = (foe.wounds, foe.of);
        let text = &foe.wounds_text;
        wounds_bar(skin, wounds, text, (x, y, end), r.cell, None, look, buf);
        print_to(buf, x, y + 2, end, &fight.area, look.ink(Ink::Dim));
        let at = (x, y + 3, end);
        timed_bar(skin, &foe.swing, Ink::Iron, at, r.cell, look, buf);
        return;
    }
    skin.frame(FrameKind::Card, r, look, buf);
    let (words, ink, bar) = match (&view.dead, fight) {
        (Some(dead), _) => (&view.dead_text, Ink::Danger, Some(dead)),
        (None, Some(fight)) => (&fight.next_text, Ink::Text, fight.next.as_ref()),
        (None, None) => (&view.idle, Ink::Dim, None),
    };
    let (x, end) = (r.cells.x + 2, r.right() - 2);
    let mut y = r.cells.y + r.cells.h / 2 - 1;
    for line in wrap(words, end - x) {
        print_to(buf, x, y, end, &line, look.ink(ink));
        y += 1;
    }
    if let Some(bar) = bar {
        timed_bar(skin, bar, Ink::Iron, (x, y, end), r.cell, look, buf);
    }
}
