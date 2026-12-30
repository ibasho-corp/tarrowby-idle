//! The sheet painter: the groups' names, each with a rule, over their
//! skills: a few as tiles, each a large picture beside its name, where it
//! rises, its level and the quality of what is held for it; many, as lines
//! in columns. Beside them the picked skill's sheet of vellum
//! ([`skill_sheet`], the skill tree's too), and under them, dim, the first
//! of those that haven't begun ([`to_come`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::press;
use super::cards::{TAB_ROWS, tab_row};
use crate::pages::SkillRow;
use crate::pages::sheet::{HeldView, SheetView, SkillDetail, UPGRADE, UPKEEP, UpkeepView};
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BUTTON, GAP, LINE, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, Tone, widget};
use crate::view::Level;

/// The line heights tried, the tallest that shows every skill taken.
const STEPS: [i32; 5] = [44, 36, 32, 30, 26];
/// How far a child is set in under its parent.
const INDENT: i32 = 14;

/// From one row of tiles to the next.
pub const TILE_H: i32 = 96;
/// A tile's height, and its tray: its icon at four times.
const TILE: (i32, i32) = (88, 72);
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

/// How a sheet's skills are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// Tiles, two to a row, beside the picked skill's sheet.
    Tiles,
    /// Lines this tall in two columns, beside it.
    Beside(i32),
    /// Lines this tall in three columns: too many to leave it room.
    Whole(i32),
}

/// What the names of the skills still to begin take under the others.
fn named(view: &SheetView) -> i32 {
    match rows(view.next.len(), 3) {
        0 => 0,
        rows => NAME_H + 2 * S1 + rows * DIM_H,
    }
}

/// The plan of `view` in a list `h` tall: the largest that shows every
/// skill and, while there is one that does, names those still to begin.
fn plan(view: &SheetView, h: i32) -> Plan {
    match plan_in(view, h - named(view)) {
        Plan::Whole(_) => plan_in(view, h),
        plan => plan,
    }
}

/// The largest plan that shows every skill of `view` in `h`.
fn plan_in(view: &SheetView, h: i32) -> Plan {
    if as_tiles(view) <= h {
        return Plan::Tiles;
    }
    let fits = |step: i32, columns_: usize| {
        let lines = usize::try_from((h / step).max(1)).unwrap_or(1);
        columns(view, lines).len() <= columns_
    };
    // One column while its lines stay tall: it keeps a group whole.
    let one = STEPS[..3].iter().copied().find(|&step| fits(step, 1));
    let two = || STEPS.into_iter().find(|&step| fits(step, 2));
    if let Some(step) = one.or_else(two) {
        return Plan::Beside(step);
    }
    let least = STEPS[STEPS.len() - 1];
    Plan::Whole(
        STEPS
            .into_iter()
            .find(|&step| fits(step, 3))
            .unwrap_or(least),
    )
}

/// Paints `view` in `body` (the page's inside): its skills, each a `RECIPE`
/// hit of its place, and beside them the sheet of the one picked.
// check-text: not a data name, the view's words in the player's language
pub fn paint(skin: &dyn Skin, view: &SheetView, body: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let mut r = body.px();
    if !view.tabs.is_empty() {
        let parts = body.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
        r = parts.get(1).copied().unwrap_or(*body).px();
        tab_row(skin, &view.tabs, body, look, buf);
    }
    // Clear of the page's stitches.
    let r = Rect::new(r.x + S2, r.y, r.w - S3, r.h);
    let mut kit = Kit::new(skin, look, buf);
    // Keeping gear up takes the foot of the list, not of the sheet beside it.
    let under = FOOT;
    let line = kit.line_height(Face::Note);
    let plan = plan(view, r.h - under - line - S1);
    let whole = matches!(plan, Plan::Whole(_));
    let (list, sheet) = if whole { (r, None) } else { halves(r) };
    if let Some((detail, at)) = view.detail.as_ref().zip(sheet) {
        skill_sheet(&mut kit, detail, at);
    }
    let picked = view.detail.as_ref().filter(|_| !whole);
    let picked = picked.map(|d| d.skill.id.as_str());
    let end = kit.text(Face::Note, &view.about, list.x, list.y, Ink::Tan);
    if !whole {
        kit.text(Face::Note, &view.pick, end + S1, list.y, Ink::Tan);
    }
    let at = Rect::new(list.x, list.y + list.h - under, list.w, under - S2);
    upkeep(&mut kit, &view.upkeep, at);
    let r = Rect::new(list.x, list.y + line, list.w, list.h - under - line - S1);
    let mut item = 0;
    let step = match plan {
        Plan::Tiles => {
            let mut y = r.y;
            for group in &view.groups {
                if !group.name.is_empty() {
                    heading(&mut kit, &group.name, Rect::new(r.x, y, r.w, NAME_H));
                    y += NAME_H;
                }
                for (n, skill) in (0..).zip(&group.skills) {
                    let at = cell(n, 2, TILE_H, (r.x, y + S1), r.w);
                    let notes = Notes {
                        held: view.held.get(&skill.id),
                        rises: view.rises.get(&skill.id).map_or(&[][..], Vec::as_slice),
                        picked: picked == Some(skill.id.as_str()),
                    };
                    tile(&mut kit, skill, notes, Rect::new(at.x, at.y, at.w, TILE.0));
                    kit.buf.hit(at, widget::RECIPE, item);
                    item += 1;
                }
                y += S1 + rows(group.skills.len(), 2) * TILE_H;
            }
            let rest = Rect::new(r.x, y, r.w, r.y + r.h - y);
            to_come(&mut kit, &view.next_title, &view.next, rest);
            return;
        }
        Plan::Beside(step) | Plan::Whole(step) => step,
    };
    let across = if whole { 3 } else { 2 };
    let w = (r.w - (across - 1) * S4) / across;
    let laid = |h: i32| columns(view, usize::try_from((h / step).max(1)).unwrap_or(1));
    let short = laid(r.h - named(view));
    let laid = if short.len() <= 2 { short } else { laid(r.h) };
    let mut tallest = 0;
    for (n, column) in (0..across).zip(laid) {
        let x = r.x + n * (w + S4);
        tallest = tallest.max(i32::try_from(column.len()).unwrap_or(0));
        for (i, line) in (0..).zip(&column) {
            let at = Rect::new(x, r.y + i * step, w, step);
            match line {
                Line::Heading(name) => heading(&mut kit, name, at),
                Line::Skill(skill) => {
                    if picked == Some(skill.id.as_str()) {
                        kit.tag(Rect::new(at.x - S1, at.y, at.w + S3, at.h), true);
                    }
                    skill_line(&mut kit, skill, at);
                    if !whole {
                        kit.buf.hit(at, widget::RECIPE, item);
                    }
                    item += 1;
                }
            }
        }
    }
    if !whole {
        let y = r.y + tallest * step + S1;
        let rest = Rect::new(r.x, y, r.w, r.y + r.h - y);
        to_come(&mut kit, &view.next_title, &view.next, rest);
    }
}

/// What keeping gear up takes at the list's foot.
const FOOT: i32 = 56;

/// Keeping gear up, over `r`: its switch, and beside it what that does.
fn upkeep(kit: &mut Kit<'_>, view: &UpkeepView, r: PxRect) {
    kit.rule(r.x, r.y, r.w);
    let w = kit.button_width(&view.switch.label);
    let at = Rect::new(r.x, r.y + GAP, w, BUTTON);
    let look = press(&view.switch);
    kit.button(&view.switch.label, at, look, (widget::BUTTON, UPKEEP));
    let x = at.x + at.w + S3;
    let y = kit.middle(Face::Note, at);
    let note = kit.fitted(Face::Note, &view.note, r.x + r.w - x);
    kit.text(Face::Note, &note, x, y, Ink::Tan);
}

/// The width of a picked skill's sheet.
pub const SHEET_W: i32 = 332;

/// The list's part of `r`, and the sheet's beside it.
pub fn halves(r: PxRect) -> (PxRect, Option<PxRect>) {
    let sheet = Rect::new(r.x + r.w - SHEET_W, r.y + S1, SHEET_W, r.h - S2);
    (Rect::new(r.x, r.y, r.w - SHEET_W - S3, r.h), Some(sheet))
}

/// The skill `view` tells of on a sheet of vellum over `r`: what is held
/// for it large, its level, and the pages it rises on, each a `BUTTON` hit
/// of its place.
// check-text: not a data name, the view's words in the player's language
pub fn skill_sheet(kit: &mut Kit<'_>, view: &SkillDetail, r: PxRect) {
    kit.vellum(r, true);
    let skill = &view.skill;
    // One that rises in many places needs the room for them.
    let side = if view.rises.len() > 5 { 72 } else { 112 };
    let tray = Rect::new(r.x + (r.w - side) / 2, r.y + 38, side, side);
    let icon = view.held.as_ref().map_or(&skill.icon, |held| &held.icon);
    let rarity = view.held.as_ref().map_or(0, |held| held.rarity);
    kit.item(&icon.id, false, tray, Rim::of_rarity(rarity));
    kit.book(icon.book, tray);
    let mut y = tray.y + side + S1;
    let inside = Rect::new(r.x + PAD, 0, r.w - 2 * PAD, LINE);
    let name = kit.fitted(Face::Head, &skill.name, inside.w);
    kit.text_center(Face::Head, &name, r, y, Ink::Script);
    y += kit.line_height(Face::Head) + S1;
    if let Some(opens) = &skill.opens {
        locked(kit, (opens, skill.about.as_deref()), r, y);
        return;
    }
    let level = format!("{}{}", skill.whole, two(skill));
    kit.text_center(Face::Name, &level, r, y, Ink::ScriptCoin);
    y += kit.line_height(Face::Name) + S1;
    let bar = Rect::new(inside.x, y, inside.w, METER);
    let done = u64::from(skill.level.micro);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
    y += METER + S3;
    let rule = |kit: &mut Kit<'_>, title: &str, y: i32| {
        kit.fill(Rect::new(inside.x, y, inside.w, 2), Ink::ScriptRule);
        kit.text(Face::Note, title, inside.x, y + S1, Ink::ScriptCoin);
        y + S1 + kit.line_height(Face::Note)
    };
    if let Some(title) = &view.held_title {
        y = rule(kit, title, y);
    }
    if let Some(held) = &view.held {
        let line = Rect::new(inside.x, y, inside.w, LINE);
        let from = line.x + line.w - kit.width(Face::Body, &held.ql) - 22;
        let mut x = line.x;
        if held.used {
            kit.in_use(Rect::new(x, line.y + (LINE - 16) / 2, 16, 16));
            x += 16 + S1;
        }
        y = name_line(
            kit,
            (&held.name, &held.ql, held.band),
            (x, from - S2 - x),
            line,
        );
        if let Some(best) = &held.best {
            let right = inside.x + inside.w;
            kit.text_right(Face::Note, best, right, y, Ink::ScriptDim);
            y += LINE;
        }
        // With a better one to put on there is no call, and no room, to upgrade this one.
        if held.upgrades && view.better.is_none() {
            y += S1;
            let at = Rect::new(inside.x, y, inside.w, BUTTON);
            let hit = (widget::BUTTON, UPGRADE);
            kit.button(&view.upgrade, at, Press::Quiet, hit);
            y += BUTTON + S1;
        }
        let [wear, worn] = &view.wear;
        match held.in_hand {
            Some(true) => {
                kit.text(Face::Body, worn, inside.x, y, Ink::ScriptCoin);
                y += LINE;
            }
            Some(false) => {
                let at = Rect::new(inside.x, y, inside.w, BUTTON);
                let hit = (widget::BUTTON, crate::pages::sheet::WEAR);
                kit.button(wear, at, Press::Main, hit);
                y += BUTTON + S1;
            }
            None => {}
        }
    }
    if let Some((title, better)) = &view.better {
        y = rule(kit, title, y);
        let line = Rect::new(inside.x, y, inside.w, LINE);
        let from = line.x + line.w - kit.width(Face::Body, &better.ql) - 22;
        let room = (line.x, from - S2 - line.x);
        y = name_line(kit, (&better.name, &better.ql, better.band), room, line);
        let at = Rect::new(inside.x, y, inside.w, BUTTON);
        let hit = (widget::BUTTON, crate::pages::sheet::WEAR);
        kit.button(&view.wear[0], at, Press::Main, hit);
        y += BUTTON + S1;
    }
    if view.rises.is_empty() {
        return;
    }
    y = rule(kit, &view.rises_title, y + S1) + S1;
    // A line each, or two side by side where they are many.
    let step = BUTTON + S1;
    let lines = ((r.y + r.h - S2 + S1 - y) / step).max(1);
    let lines = usize::try_from(lines).unwrap_or(1);
    let across = if view.rises.len() > lines { 2 } else { 1 };
    kit.left_out(view.rises.len().saturating_sub(2 * lines), r);
    let w = (inside.w - (across - 1) * S1) / across / 2 * 2;
    // cut: the test of what is laid fails if some are left out.
    for ((n, item), (icon, name, _)) in (0..).zip(0..).zip(view.rises.iter().take(2 * lines)) {
        let (col, row) = (n % across, n / across);
        let at = Rect::new(inside.x + col * (w + S1), y + row * step, w, BUTTON);
        kit.icon_button((&icon.id, name), at, Press::Quiet, (widget::BUTTON, item));
    }
}

/// What a skill's sheet over `r` says from `y` down while nothing of it can be
/// done: what opens it, and what it will be.
fn locked(kit: &mut Kit<'_>, (opens, about): (&str, Option<&str>), r: PxRect, mut y: i32) {
    let wide = r.w - 2 * PAD;
    kit.padlock(r.x + r.w / 2 - 14, y + S1, 2);
    y += 36 + S2;
    for line in kit.lines(Face::Body, opens, wide) {
        kit.text_center(Face::Body, &line, r, y, Ink::ScriptCoin);
        y += LINE;
    }
    for line in kit.lines(Face::Note, about.unwrap_or_default(), wide) {
        kit.text_center(Face::Note, &line, r, y, Ink::Script);
        y += kit.line_height(Face::Note);
    }
}

/// What is still to begin, `skills` under `title`, in what `r` has left:
/// low tiles, dim, as many as fit: three or four to a row, their padlocks left
/// out, if two leave some out.
pub fn to_come(kit: &mut Kit<'_>, title: &str, skills: &[SkillRow], r: PxRect) {
    let fit = (r.h - NAME_H - S1) / DIM_H;
    if skills.is_empty() || fit <= 0 {
        return;
    }
    heading(kit, title, Rect::new(r.x, r.y, r.w, NAME_H));
    let top = r.y + NAME_H + S1;
    let fits = |&across: &usize| rows(skills.len(), across) <= fit;
    let across = i32::try_from([2, 3].into_iter().find(fits).unwrap_or(4)).unwrap_or(4);
    // Four to a row have a smaller picture, its icon at once its size.
    let (lock, side, gap) = match across {
        2 => (40, 40, GAP),
        3 => (S2, 40, GAP),
        _ => (S2, 24, S1),
    };
    for (n, skill) in (0..fit * across).zip(skills) {
        let at = cell(n, across, DIM_H, (r.x, top), r.w);
        let at = Rect::new(at.x, at.y, at.w, DIM_H - S2);
        kit.tag(at, false);
        let tray = Rect::new(at.x + S1, at.y + (at.h - side) / 2, side, side);
        kit.item(&skill.icon.id, true, tray, Rim::Empty);
        let x = tray.x + side + gap;
        // check-text: not a data name, the row's words
        let name = &skill.name;
        let room = at.x + at.w - lock - x;
        // A long name takes the smaller face before it is cut.
        let face = if kit.width(Face::Body, name) <= room {
            Face::Body
        } else {
            Face::Note
        };
        let name = kit.fitted(face, name, room);
        let y = kit.middle(face, at) - 1;
        kit.text(face, &name, x, y, Ink::Dim);
        if across == 2 {
            kit.padlock(at.x + at.w - 26, at.y + (at.h - 18) / 2, 1);
        }
    }
}

/// A skill still to begin over `r`, dim: its picture, its name and what it
/// will be, if it says so, and a padlock.
// check-text: not a data name, the view's words in the player's language
pub fn dim_line(kit: &mut Kit<'_>, skill: &SkillRow, r: PxRect) {
    let icon = Rect::new(r.x, r.y + (r.h - 32) / 2, 32, 32);
    kit.icon(&skill.icon.id, true, icon);
    let (x, lock) = (icon.x + icon.w + S2, r.x + r.w - 14);
    kit.padlock(lock, r.y + (r.h - 18) / 2, 1);
    let y = kit.middle(Face::Body, r) - 1;
    let name = kit.fitted(Face::Body, &skill.name, lock - S2 - x);
    let end = kit.text(Face::Body, &name, x, y, Ink::Tan) + S3;
    if let Some(about) = &skill.about {
        let about = kit.fitted(Face::Note, about, lock - S2 - end);
        kit.text(Face::Note, &about, end, y + 2, Ink::Dim);
    }
}

/// From one row of what is still to begin to the next.
const DIM_H: i32 = 56;

/// The place of tile `n` of those `across` to a row, `step` from one row to
/// the next, from `(x, y)` in a width of `w`.
fn cell(n: i32, across: i32, step: i32, (x, y): (i32, i32), w: i32) -> PxRect {
    let wide = (w - (across - 1) * GAP) / across / 2 * 2;
    let left = x + n % across * (wide + GAP);
    Rect::new(left, y + n / across * step, wide, step)
}

/// How tall `view` is laid out in tiles.
// check-text: not a data name, the view's words in the player's language
fn as_tiles(view: &SheetView) -> i32 {
    let tall = |g: &crate::pages::sheet::SheetGroup| {
        let name = if g.name.is_empty() { 0 } else { NAME_H };
        name + S1 + rows(g.skills.len(), 2) * TILE_H
    };
    view.groups.iter().map(tall).sum()
}

/// How many rows `n` tiles take, `across` to a row.
fn rows(n: usize, across: usize) -> i32 {
    i32::try_from(n.div_ceil(across)).unwrap_or(i32::MAX / 1_024)
}

/// `skills` as tiles, three to a row `w` wide from `at`.
pub fn tiles(kit: &mut Kit<'_>, skills: &[SkillRow], at: (i32, i32), w: i32) {
    for (n, skill) in (0..).zip(skills) {
        let at = cell(n, 3, TILE_H, at, w);
        let at = Rect::new(at.x, at.y, at.w, TILE.0);
        tile(kit, skill, Notes::default(), at);
    }
}

/// What a tile says besides its skill.
#[derive(Clone, Copy, Default)]
struct Notes<'a> {
    /// What is held for it.
    held: Option<&'a HeldView>,
    /// The names of the pages it rises on.
    rises: &'a [String],
    /// It is the one the sheet tells of.
    picked: bool,
}

/// The inks of a skill's name and level: quiet when it was never used.
const fn inks(skill: &SkillRow) -> (Ink, Ink) {
    if skill.level.whole > 1 || skill.level.micro > 0 {
        (Ink::Parchment, Ink::Parchment)
    } else {
        (Ink::Tan, Ink::Tan)
    }
}

/// A skill's two decimals: all six are at the head of its page.
fn two(skill: &SkillRow) -> String {
    // cut: three digits of a number.
    skill.decimals.chars().take(3).collect()
}

/// A tile over `r`, a card of its own: `skill`'s picture large, its name
/// and where it rises, its level and the quality of what is held for it, and
/// its way to the next point.
// check-text: not a data name, the view's words in the player's language
fn tile(kit: &mut Kit<'_>, skill: &SkillRow, notes: Notes<'_>, r: PxRect) {
    kit.fill(Rect::new(r.x + 2, r.y + r.h, r.w - 2, 3), Ink::Shade);
    kit.tag(r, notes.picked);
    let side = TILE.1;
    let tray = Rect::new(r.x + S2, r.y + (r.h - side) / 2, side, side);
    kit.item(&skill.icon.id, false, tray, Rim::Common);
    let x = tray.x + side + S2;
    let right = r.x + r.w - S2;
    let (name_ink, level_ink) = inks(skill);
    // A long name takes the smaller face before it is cut.
    let face = if kit.width(Face::Body, &skill.name) <= right - x {
        Face::Body
    } else {
        Face::Note
    };
    let name = kit.fitted(face, &skill.name, right - x);
    let end = kit.text(face, &name, x, r.y + S2, name_ink);
    if let Some((first, more)) = notes.rises.split_first() {
        // Every page, or the first and how many more.
        let mut rises = notes.rises.join(" · ");
        if kit.width(Face::Note, &rises) > right - end - S3 {
            rises = format!("{first} +{}", more.len());
        }
        let rises = kit.fitted(Face::Note, &rises, right - end - S2);
        kit.text_right(Face::Note, &rises, right, r.y + S2 + 1, Ink::Dim);
    }
    let y = r.y + 28;
    let end = kit.text(Face::Head, &skill.whole, x, y, level_ink);
    let end = kit.text(Face::Body, &two(skill), end + 2, y + 13, Ink::Tan);
    if let Some(held) = notes.held {
        let from = right - kit.width(Face::Body, &held.ql) - 22;
        if from > end + S2 {
            kit.quality(Face::Body, held.band, &held.ql, from, y + 13);
            if held.used && from - 20 > end + S1 {
                kit.in_use(Rect::new(from - 20, y + 15, 16, 16));
            }
        }
    }
    let done = u64::from(skill.level.micro);
    let bar = Rect::new(x, r.y + r.h - S3 - 2, right - x, 10);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
}

/// A group's `name` at the foot of `r`, a rule after it.
pub fn heading(kit: &mut Kit<'_>, name: &str, r: PxRect) {
    let y = r.y + r.h - kit.line_height(Face::Action) - S1;
    let end = kit.text(Face::Action, name, r.x, y, Ink::Copper) + S2;
    kit.rule(end, r.y + r.h - S3, (r.x + r.w - end).max(0));
}

/// Paints `skill` over `r`, set in by its depth: its picture, its name and
/// its level, and its way to the next one under them; or its name and a padlock.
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
        kit.icon(&skill.icon.id, skill.opens.is_some(), icon);
    }
    let (name_ink, level_ink) = inks(skill);
    let from = x + side.max(32) + S2;
    let right = r.x + r.w;
    let y = kit.middle(Face::Body, r) - 2;
    if skill.opens.is_some() {
        // As the menu has it: what opens it is on its sheet and in its hint.
        kit.padlock(right - 14, r.y + (r.h - 18) / 2, 1);
        let name = kit.fitted(Face::Body, &skill.name, right - 14 - S2 - from);
        kit.text(Face::Body, &name, from, y, Ink::Dim);
        return;
    }
    let at = kit.text_right(Face::Note, &two(skill), right, y + 2, Ink::Dim);
    let at = kit.text_right(Face::Body, &skill.whole, at, y, level_ink);
    let name = kit.fitted(Face::Body, &skill.name, at - S2 - from);
    kit.text(Face::Body, &name, from, y, name_ink);
    let done = u64::from(skill.level.micro);
    let line = r.y + r.h / 2 + 11;
    kit.line(from, line, right - from, done, u64::from(Level::SCALE));
}

/// The name of a thing at `x` with `room` before its quality at the end of `line`; a name
/// too long for that has the line for itself, over the quality. Says where the next goes.
// check-text: not a data name, the view's words in the player's language
fn name_line(
    kit: &mut Kit<'_>,
    (name, ql, band): (&str, &str, u8),
    (x, room): (i32, i32),
    line: PxRect,
) -> i32 {
    let long = kit.width(Face::Note, name) > room;
    let end = line.x + line.w;
    let room = if long { end - x } else { room };
    let (face, name) = kit.fitted_in(&[Face::Body, Face::Note], name, room);
    let at = kit.middle(Face::Body, line);
    kit.text(face, &name, x, at, Ink::Script);
    let at = if long { at + LINE - S1 } else { at };
    let from = end - kit.width(Face::Body, ql) - 22;
    kit.quality_in(Face::Body, band, ql, (from, at), Ink::Script);
    line.y + if long { 2 * LINE - S1 } else { LINE }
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
    fn a_sheet_of_every_length_shows_all_its_skills() {
        // The list's height on the game's console.
        let h = 460;
        for (groups, skills) in [(2, 2), (1, 4), (5, 2), (4, 5), (8, 4)] {
            let view = SheetView {
                groups: vec![group("g", skills); groups],
                ..SheetView::default()
            };
            let (step, across) = match plan(&view, h) {
                Plan::Tiles => continue,
                Plan::Beside(step) => (step, 2),
                Plan::Whole(step) => (step, 3),
            };
            let lines = usize::try_from(h / step).unwrap_or(1);
            let laid = columns(&view, lines).len();
            assert!(laid <= across, "{groups} of {skills}: {laid} columns");
        }
    }

    #[test]
    fn a_group_that_does_not_fit_starts_the_next_column() {
        let view = SheetView {
            groups: vec![group("a", 2), group("b", 3), group("c", 9)],
            ..SheetView::default()
        };
        let heights: Vec<usize> = columns(&view, 7).iter().map(Vec::len).collect();
        // a (3 lines) and b (4 lines) = 7; c (10 lines) runs on.
        assert_eq!(heights, [7, 7, 3]);
    }
}
