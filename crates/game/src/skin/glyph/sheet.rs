//! The glyph skin's sheet painter: the groups in columns, left to right,
//! each its heading and its skills under it. A skill row is its icon, its
//! name and its level (the decimals dimmed), with its fraction as a
//! one-pixel bar along the row's foot. A sheet has nothing to click.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::{cols, print_to};
use crate::pages::SkillRow;
use crate::pages::sheet::SheetView;
use crate::shell::layout::Region;
use crate::skin::{Ink, Look, Skin};
use crate::view::Level;

/// A column's width, in cells, with its gap.
const COLUMN: i32 = 42;
/// The gap after a column.
const GAP: i32 = 2;

/// Where a skill's name starts: past its icon's two cells and a gap.
const NAME_AT: i32 = 3;

/// One line of a column: a heading or a skill.
enum Line<'a> {
    /// A group's name.
    Heading(&'a str),
    /// A skill.
    Skill(&'a SkillRow),
}

/// The groups of `view` laid in columns of `height` lines: a group that
/// doesn't fit in what is left of a column starts the next one (a group
/// taller than a column runs on into it), a blank line between groups.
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
        let gap = usize::from(used > 0);
        if used > 0 && used + gap + lines.len() > height {
            out.push(Vec::new());
        } else if gap > 0
            && let Some(column) = out.last_mut()
        {
            // A blank line between two groups.
            column.push(Line::Heading(""));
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
    let height = usize::try_from(body.cells.h.max(1)).unwrap_or(1);
    for (n, column) in columns(view, height).iter().enumerate() {
        let x = body.cells.x + i32::try_from(n).unwrap_or(i32::MAX / 2) * COLUMN;
        if x >= body.right() {
            return;
        }
        let end = (x + COLUMN - GAP).min(body.right());
        for (i, line) in column.iter().enumerate() {
            let y = body.cells.y + i32::try_from(i).unwrap_or(0);
            match line {
                Line::Heading(name) => {
                    print_to(buf, x, y, end, &name.to_uppercase(), look.ink(Ink::Dim));
                }
                Line::Skill(skill) => {
                    let r = Region::new(Rect::new(x, y, end - x, 1), body.cell);
                    skill_line(skin, skill, &r, look, buf);
                }
            }
        }
    }
}

/// Paints `skill` in its one-row region `r`, indented by its depth: its
/// icon, name and level, and its fraction along the row's foot.
// check-text: not a data name, the view's words in the player's language
pub fn skill_line(
    skin: &dyn Skin,
    skill: &SkillRow,
    r: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let indent = i32::from(skill.depth);
    let (x, y, end) = (r.cells.x + indent, r.cells.y, r.right());
    if x + NAME_AT >= end {
        return;
    }
    skin.icon(&skill.icon.id, None, x, y, look, buf);
    let level_at = end - cols(&skill.whole) - cols(&skill.decimals);
    print_to(
        buf,
        x + NAME_AT,
        y,
        level_at - 1,
        &skill.name,
        look.ink(Ink::Text),
    );
    let at = print_to(
        buf,
        level_at,
        y,
        end,
        &skill.whole,
        look.ink(Ink::Parchment),
    );
    print_to(buf, at, y, end, &skill.decimals, look.ink(Ink::Dim));
    let px = r.px();
    let from = (x + NAME_AT - r.cells.x) * r.cell.0;
    let foot = Rect::new(px.x + from, px.y + px.h - 1, (px.w - from).max(0), 1);
    skin.bar(foot, skill.level.micro, Level::SCALE, Ink::Moss, look, buf);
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
        let heights: Vec<usize> = columns(&view, 8).iter().map(Vec::len).collect();
        // a (3 lines), a blank, b (4 lines) = 8; c (10 lines) runs on.
        assert_eq!(heights, [8, 8, 2]);
    }
}
