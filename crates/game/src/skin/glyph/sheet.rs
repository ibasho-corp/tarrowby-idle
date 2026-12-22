//! The sheet painter: the groups' names, each with a rule, over their
//! skills. A sheet of a few has them as tiles, three to a row, each a
//! large picture beside its name and level; one of many, as lines in
//! columns. A skill's level has two decimals and its way to the next one
//! under it; one never used is quiet. A sheet has nothing to click.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::SkillRow;
use crate::pages::sheet::SheetView;
use crate::shell::layout::Region;
use crate::skin::space::{GAP, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Rim, Skin};
use crate::view::Level;

/// The columns.
const COLUMNS: i32 = 3;
/// The line heights tried, the tallest that shows every skill taken.
const STEPS: [i32; 4] = [44, 36, 32, 30];
/// How far a child is set in under its parent.
const INDENT: i32 = 14;

/// From one row of tiles to the next.
pub const TILE_H: i32 = 82;
/// A tile's tray: its icon at four times.
const TILE: i32 = 72;
/// The height of a group's name over its tiles.
const NAME_H: i32 = 36;

/// One line of a column: a heading or a skill.
enum Line<'a> {
    /// A group's name.
    Heading(&'a str),
    /// A skill.
    Skill(&'a SkillRow),
}

/// The groups of `view` laid in columns of `height` lines: a group that
/// doesn't fit in what is left of a column starts the next one (a group
/// taller than a column runs on into it).
// check-text: not a data name, the view's words in the player's language
fn columns(view: &SheetView, height: usize) -> Vec<Vec<Line<'_>>> {
    let mut out: Vec<Vec<Line<'_>>> = vec![Vec::new()];
    for group in &view.groups {
        let mut lines: Vec<Line<'_>> = Vec::new();
        if !group.name.is_empty() {
            lines.push(Line::Heading(&group.name));
        }
        lines.extend(group.skills.iter().map(Line::Skill));
        let used = out.last().map_or(0, Vec::len);
        if used > 0 && used + lines.len() > height {
            out.push(Vec::new());
        }
        for line in lines {
            if out.last().map_or(0, Vec::len) >= height {
                out.push(Vec::new());
            }
            if let Some(column) = out.last_mut() {
                column.push(line);
            }
        }
    }
    out
}

/// Paints `view` in `body` (the page's inside).
// check-text: not a data name, the view's words in the player's language
pub fn paint(skin: &dyn Skin, view: &SheetView, body: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let r = body.px();
    let r = Rect::new(r.x, r.y, r.w - S1, r.h);
    if as_tiles(view) <= r.h {
        let mut kit = Kit::new(skin, look, buf);
        let mut y = r.y;
        for group in &view.groups {
            if !group.name.is_empty() {
                heading(&mut kit, &group.name, Rect::new(r.x, y, r.w, NAME_H));
                y += NAME_H;
            }
            y = tiles(&mut kit, &group.skills, (r.x, y + S1), r.w);
        }
        return;
    }
    let lines = |step: i32| usize::try_from((r.h / step).max(1)).unwrap_or(1);
    let most = usize::try_from(COLUMNS).unwrap_or(1);
    let fits = |step: &i32| columns(view, lines(*step)).len() <= most;
    let least = STEPS[STEPS.len() - 1];
    let step = STEPS.into_iter().find(fits).unwrap_or(least);
    let w = (r.w - (COLUMNS - 1) * S4) / COLUMNS;
    let mut kit = Kit::new(skin, look, buf);
    let laid = columns(view, lines(step));
    for (n, column) in laid.iter().take(most).enumerate() {
        let x = r.x + i32::try_from(n).unwrap_or(0) * (w + S4);
        for (i, line) in column.iter().enumerate() {
            let y = r.y + i32::try_from(i).unwrap_or(0) * step;
            match line {
                Line::Heading(name) => heading(&mut kit, name, Rect::new(x, y, w, step)),
                Line::Skill(skill) => skill_line(&mut kit, skill, Rect::new(x, y, w, step)),
            }
        }
    }
}

/// How tall `view` is laid out in tiles.
// check-text: not a data name, the view's words in the player's language
fn as_tiles(view: &SheetView) -> i32 {
    let tall = |g: &crate::pages::sheet::SheetGroup| {
        let name = if g.name.is_empty() { 0 } else { NAME_H };
        name + S1 + rows(g.skills.len()) * TILE_H
    };
    view.groups.iter().map(tall).sum()
}

/// How many rows `n` tiles take.
fn rows(n: usize) -> i32 {
    let columns = usize::try_from(COLUMNS).unwrap_or(1);
    i32::try_from(n.div_ceil(columns)).unwrap_or(i32::MAX / 1_024)
}

/// `skills` as tiles, three to a row `w` wide from `(x, y)`; says where
/// they end.
pub fn tiles(kit: &mut Kit<'_>, skills: &[SkillRow], (x, y): (i32, i32), w: i32) -> i32 {
    let wide = (w - (COLUMNS - 1) * GAP) / COLUMNS;
    for (n, skill) in (0..).zip(skills) {
        let left = x + n % COLUMNS * (wide + GAP);
        let top = y + n / COLUMNS * TILE_H;
        tile(kit, skill, Rect::new(left, top, wide, TILE));
    }
    y + rows(skills.len()) * TILE_H
}

/// The inks of a skill's name and level: quiet when it was never used.
const fn inks(skill: &SkillRow) -> (Ink, Ink) {
    if skill.level.whole > 1 || skill.level.micro > 0 {
        (Ink::Parchment, Ink::Parchment)
    } else {
        (Ink::Dim, Ink::Tan)
    }
}

/// A skill's two decimals: all six are at the head of its page.
fn two(skill: &SkillRow) -> String {
    skill.decimals.chars().take(3).collect()
}

/// A tile over `r`: `skill`'s picture large, its name, its level, and its
/// way to the next one.
// check-text: not a data name, the view's words in the player's language
fn tile(kit: &mut Kit<'_>, skill: &SkillRow, r: PxRect) {
    let tray = Rect::new(r.x, r.y, r.h, r.h);
    kit.item(&skill.icon.id, false, tray, Rim::Common);
    let x = r.x + r.h + GAP;
    let room = r.x + r.w - x;
    let (name_ink, level_ink) = inks(skill);
    let name = kit.fitted(Face::Body, &skill.name, room);
    kit.text(Face::Body, &name, x, r.y + 2, name_ink);
    let end = kit.text(Face::Head, &skill.whole, x, r.y + 22, level_ink);
    kit.text(Face::Body, &two(skill), end + 2, r.y + 35, Ink::Dim);
    let done = u64::from(skill.level.micro);
    kit.line(x, r.y + r.h - S1, room, done, u64::from(Level::SCALE));
}

/// A group's `name` at the foot of `r`, a rule after it.
fn heading(kit: &mut Kit<'_>, name: &str, r: PxRect) {
    let y = r.y + r.h - kit.line_height(Face::Action) - S1;
    let end = kit.text(Face::Action, name, r.x, y, Ink::Copper) + S2;
    kit.rule(end, r.y + r.h - S3, (r.x + r.w - end).max(0));
}

/// Paints `skill` over `r`, set in by its depth: its picture, its name and
/// its level, and its way to the next one under them.
// check-text: not a data name, the view's words in the player's language
pub fn skill_line(kit: &mut Kit<'_>, skill: &SkillRow, r: PxRect) {
    let x = r.x + i32::from(skill.depth) * INDENT;
    // Two pixels at least between two trays.
    let side = if r.h >= 42 { 40 } else { r.h.min(32) - 2 };
    let picture = Rect::new(x, r.y + (r.h - side) / 2, side, side);
    if r.h >= 42 {
        kit.item(&skill.icon.id, false, picture, Rim::Common);
    } else {
        // Its icon at twice its size, or once where a line is lower.
        let icon = Rect::new(x, r.y + (r.h - 32) / 2, 32, 32);
        kit.icon(&skill.icon.id, false, icon);
    }
    let (name_ink, level_ink) = inks(skill);
    let from = x + side.max(32) + S2;
    let right = r.x + r.w;
    let y = kit.middle(Face::Body, r) - 2;
    let at = kit.text_right(Face::Note, &two(skill), right, y + 2, Ink::Dim);
    let at = kit.text_right(Face::Body, &skill.whole, at, y, level_ink);
    let name = kit.fitted(Face::Body, &skill.name, at - S2 - from);
    kit.text(Face::Body, &name, from, y, name_ink);
    let done = u64::from(skill.level.micro);
    let line = r.y + r.h / 2 + 11;
    kit.line(from, line, right - from, done, u64::from(Level::SCALE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::sheet::SheetGroup;

    fn group(name: &str, skills: usize) -> SheetGroup {
        SheetGroup {
            id: name.to_owned(),
            name: name.to_owned(),
            skills: vec![SkillRow::default(); skills],
        }
    }

    #[test]
    fn a_group_that_does_not_fit_starts_the_next_column() {
        let view = SheetView {
            groups: vec![group("a", 2), group("b", 3), group("c", 9)],
        };
        let heights: Vec<usize> = columns(&view, 7).iter().map(Vec::len).collect();
        // a (3 lines) and b (4 lines) = 7; c (10 lines) runs on.
        assert_eq!(heights, [7, 7, 3]);
    }
}
