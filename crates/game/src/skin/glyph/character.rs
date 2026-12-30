//! The character painter: the page's tabs, then the tab's body: the
//! character so far on a hung sheet of vellum, beside the
//! characteristics, a patch of leather to a set, over its best skills; or
//! the skill tree in columns, each child set in under its parent; or why
//! the tab is empty.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row};
use super::combat::YOU_ICON;
use super::sheet::{TILE_H, dim_line, halves, heading, skill_line, skill_sheet, tiles};
use crate::pages::SkillRow;
use crate::pages::character::{CharGroup, CharRow, CharacterBody, CharacterView, ProfileView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{GAP, LINE, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Portrait, Rim, Skin, Tone, widget};
use crate::view::{Level, ScrollView};

/// The tree's columns, beside the picked skill's sheet.
const TREE: usize = 2;
/// The best skills in a row.
const BEST: usize = 3;
/// A line of the tree.
const STEP: i32 = 34;
/// The sheet of the character so far, its width.
const SHEET_W: i32 = 304;
/// Its portrait's tray.
const PORTRAIT: i32 = 168;
/// A set's patch's height: its name and three characteristics.
const SET_H: i32 = 256;
/// A characteristic's height in its set.
const CHAR_H: i32 = 60;
/// The place the character is at home in.
// check-text: not player text, a portrait's id
pub const HOME: &str = "place.home";
/// The tray of a thing in hand.
const HAND: i32 = 40;
/// A line of what the character has done: closer than a page's, to leave
/// room for both hands.
const DONE: i32 = 19;
/// A characteristic's icon.
const CHAR_ICON: i32 = 32;

/// `n` as a place in a list.
fn place(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX / 1_024)
}

/// The page's inside `body` under its tabs.
fn under_tabs(body: &Region) -> Option<Region> {
    let parts = body.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    parts.get(1).copied()
}

/// How many lines of the tree the page's inside `body` shows, and how many
/// its columns take; the other tabs are all shown.
pub fn rows(view: &CharacterView, body: &Region) -> (usize, usize) {
    match &view.body {
        CharacterBody::Tree(rows) => {
            let h = under_tabs(body).map_or(0, |r| r.px().h);
            let shown = usize::try_from(h / STEP).unwrap_or(0);
            (shown, rows.len().div_ceil(TREE) + next_lines(&view.next))
        }
        _ => (0, 0),
    }
}

/// Paints `view` in `body` (the page's inside), its tree scrolled by
/// `scroll`.
pub fn paint(
    skin: &dyn Skin,
    view: &CharacterView,
    scroll: ScrollView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, body, look, buf);
    let Some(rest) = under_tabs(body) else {
        return;
    };
    match &view.body {
        CharacterBody::Characteristics(sets) => {
            let mut kit = Kit::new(skin, look, buf);
            overview(&mut kit, view.profile.as_ref(), sets, rest.px());
        }
        CharacterBody::Tree(rows) => {
            let (cw, _) = rest.cell;
            let part = Region::new(
                Rect::new(
                    rest.cells.x,
                    rest.cells.y,
                    halves(rest.px()).0.w / cw,
                    rest.cells.h,
                ),
                rest.cell,
            );
            let list = super::scroll::paint(skin, Bar::Page, scroll, &part, look, buf);
            let mut kit = Kit::new(skin, look, buf);
            let r = rest.px();
            let (_, sheet) = halves(Rect::new(r.x, r.y - S2, r.w - S2, r.h + S2));
            if let Some((detail, at)) = view.detail.as_ref().zip(sheet) {
                skill_sheet(&mut kit, detail, at);
            }
            let picked = view.detail.as_ref().map(|d| d.skill.id.as_str());
            let r = list.px();
            tree(&mut kit, rows, picked, scroll, r);
            let after = rows.len().div_ceil(TREE);
            to_come(&mut kit, &view.next_title, &view.next, after, scroll, r);
        }
        CharacterBody::Empty(why) => {
            let mut kit = Kit::new(skin, look, buf);
            let r = rest.px();
            let y = r.y + r.h / 3;
            kit.text_center(Face::Name, why, r, y, Ink::Tan);
        }
    }
}

/// The skill tree's `rows` in columns in `r`, from the line `scroll` starts
/// at, the one `picked` on a tag, each a `RECIPE` hit of its place.
fn tree(kit: &mut Kit<'_>, rows: &[SkillRow], picked: Option<&str>, scroll: ScrollView, r: PxRect) {
    let (r, w) = tree_columns(r);
    let tall = rows.len().div_ceil(TREE).max(1);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    for (n, column) in rows.chunks(tall).enumerate() {
        let x = r.x + place(n) * (w + S4);
        // cut: it scrolls.
        for (i, skill) in column.iter().skip(first).take(shown).enumerate() {
            let line = Rect::new(x, r.y + place(i) * STEP, w, STEP);
            if picked == Some(skill.id.as_str()) {
                kit.tag(Rect::new(line.x - S1, line.y, line.w + S3, line.h), true);
            }
            skill_line(kit, skill, line);
            let item = u32::try_from(n * tall + first + i).unwrap_or(u32::MAX);
            kit.buf.hit(line, widget::RECIPE, item);
        }
    }
}

/// The tree's part of `r`, clear of the page's stitches, and a column's width.
fn tree_columns(r: PxRect) -> (PxRect, i32) {
    let columns = place(TREE);
    let r = Rect::new(r.x + S2, r.y, r.w - S2, r.h);
    (r, (r.w - columns * S4) / columns)
}

/// How many lines the skills still to begin take under the tree: their
/// heading, one for each that says what it will be, and the rest by columns.
fn next_lines(next: &[SkillRow]) -> usize {
    let told = next.iter().filter(|skill| skill.about.is_some()).count();
    let heading = usize::from(!next.is_empty());
    heading + told + (next.len() - told).div_ceil(TREE)
}

/// What is still to begin, `next` under `title`, in `r` from its line
/// `after`, `scroll` starting at one of its own.
fn to_come(
    kit: &mut Kit<'_>,
    title: &str,
    next: &[SkillRow],
    after: usize,
    scroll: ScrollView,
    r: PxRect,
) {
    if next.is_empty() {
        return;
    }
    let (r, w) = tree_columns(r);
    let wide = w * place(TREE) + S4;
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    // The place of `line` of these, if it is one of those shown.
    let top = |line: usize| {
        let at = (after + line).checked_sub(first)?;
        (at < shown).then(|| r.y + place(at) * STEP)
    };
    if let Some(y) = top(0) {
        heading(kit, title, Rect::new(r.x, y, wide, STEP));
    }
    let (told, rest): (Vec<_>, Vec<_>) = next.iter().partition(|skill| skill.about.is_some());
    for (n, skill) in told.iter().enumerate() {
        if let Some(y) = top(1 + n) {
            dim_line(kit, skill, Rect::new(r.x, y, wide, STEP));
        }
    }
    for (n, skill) in rest.iter().enumerate() {
        if let Some(y) = top(1 + told.len() + n / TREE) {
            let x = r.x + place(n % TREE) * (w + S4);
            dim_line(kit, skill, Rect::new(x, y, w, STEP));
        }
    }
}

/// The first tab in `r`: the character so far on its sheet, the sets and
/// the best skills beside it.
fn overview(kit: &mut Kit<'_>, profile: Option<&ProfileView>, sets: &[CharGroup], r: PxRect) {
    let side = Rect::new(r.x, r.y + S1, SHEET_W, r.h - S2);
    let x = r.x + SHEET_W + S3;
    // Clear of the page's stitches.
    let w = r.x + r.w - S2 - x;
    let count = place(sets.len()).max(1);
    let set_w = (w - (count - 1) * GAP) / count / 2 * 2;
    for (n, group) in sets.iter().enumerate() {
        let left = x + place(n) * (set_w + GAP);
        set(kit, group, Rect::new(left, side.y, set_w, SET_H));
    }
    let Some(profile) = profile else { return };
    so_far(kit, profile, side);
    let y = side.y + SET_H + S3;
    let low = Rect::new(x, y, w, side.y + side.h - y);
    best(kit, profile, low);
}

/// The character so far, on a sheet of vellum over `r`.
// check-text: not a data name, the view's words in the player's language
fn so_far(kit: &mut Kit<'_>, view: &ProfileView, r: PxRect) {
    kit.vellum(r, true);
    let tray = Rect::new(r.x + (r.w - PORTRAIT) / 2, r.y + 34, PORTRAIT, PORTRAIT);
    kit.portrait(
        Portrait {
            id: &view.figure,
            place: HOME,
            icon: YOU_ICON,
            ..Portrait::default()
        },
        tray,
    );
    let y = tray.y + PORTRAIT + S1;
    kit.text_center(Face::Head, &view.title, r, y, Ink::Script);
    let y = y + kit.line_height(Face::Head) + S1;
    let inside = Rect::new(r.x + PAD, y, r.w - 2 * PAD, LINE);
    kit.fill(Rect::new(inside.x, y - S1, inside.w, 2), Ink::ScriptRule);
    for (n, fact) in view.facts.iter().enumerate() {
        let line = Rect::new(inside.x, y + S1 + place(n) * DONE, inside.w, DONE);
        kit.fact(&fact.label, &fact.value, line, Ink::Script);
    }
    if view.hands.is_empty() {
        return;
    }
    let y = y + S2 + place(view.facts.len()) * DONE;
    kit.fill(Rect::new(inside.x, y, inside.w, 2), Ink::ScriptRule);
    for (n, (title, held)) in view.hands.iter().enumerate() {
        let tray = Rect::new(inside.x, y + S1 + place(n) * (HAND + 2), HAND, HAND);
        kit.item(&held.icon.id, false, tray, Rim::of_rarity(held.rarity));
        let x = tray.x + HAND + GAP;
        let right = inside.x + inside.w;
        kit.text(Face::Note, title, x, tray.y - 1, Ink::ScriptDim);
        let from = right - kit.width(Face::Body, &held.ql) - 22;
        // Beside the title, so that the name has the whole line.
        let at = (from, tray.y - 2);
        kit.quality_in(Face::Body, held.band, &held.ql, at, Ink::Script);
        // A long name in the smaller letters.
        let faces = [Face::Body, Face::Note];
        let (face, name) = kit.fitted_in(&faces, &held.name, right - x);
        kit.text(face, &name, x, tray.y + 17, Ink::Script);
    }
}

/// A set of characteristics on a patch over `r`.
// check-text: not a data name, the view's words in the player's language
fn set(kit: &mut Kit<'_>, set: &CharGroup, r: PxRect) {
    kit.patch(r, Patch::Rest);
    let inside = Rect::new(r.x + PAD, r.y + PAD, r.w - 2 * PAD, r.h - 2 * PAD);
    let right = inside.x + inside.w;
    let y = inside.y - S1;
    let mean = kit.text_right(Face::Body, &set.mean, right, y + 6, Ink::Tan);
    let name = kit.fitted(Face::Name, &set.name, mean - S2 - inside.x);
    kit.text(Face::Name, &name, inside.x, y, Ink::Copper);
    for (n, ch) in set.chars.iter().enumerate() {
        let y = inside.y + 32 + place(n) * CHAR_H;
        characteristic(kit, ch, Rect::new(inside.x, y, inside.w, CHAR_H));
    }
}

/// A characteristic over `r`: its name and level, the way to its next
/// point, and what its points help with.
// check-text: not a data name, the view's words in the player's language
fn characteristic(kit: &mut Kit<'_>, ch: &CharRow, r: PxRect) {
    let right = r.x + r.w;
    let level = kit.text_right(Face::Note, &ch.text, right, r.y + 1, Ink::Tan);
    // check-text: not player text, an icon id
    let icon = format!("char.{}", ch.id);
    let at = Rect::new(r.x - S1, r.y + 2, CHAR_ICON, CHAR_ICON);
    kit.icon(&icon, false, at);
    kit.book(ch.book, at);
    let x = r.x + CHAR_ICON + 2;
    let room = level - S1 - x;
    let faces = [Face::Body, Face::Note].into_iter();
    let mut faces = faces.filter(|&face| kit.width(face, &ch.name) <= room);
    let face = faces.next().unwrap_or(Face::Note);
    let name = kit.fitted(face, &ch.name, room);
    kit.text(face, &name, x, r.y, Ink::Parchment);
    let bar = Rect::new(x, r.y + 22, right - x, METER);
    let done = u64::from(ch.level.micro);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
    let gives = kit.fitted(Face::Note, &ch.gives, right - x);
    kit.text(Face::Note, &gives, x, r.y + 34, Ink::Dim);
}

/// The best skills in `r`, three to a row.
// check-text: not a data name, the view's words in the player's language
fn best(kit: &mut Kit<'_>, view: &ProfileView, r: PxRect) {
    if view.best.is_empty() {
        return;
    }
    kit.section(&view.best_title, r.x, r.y, r.x + r.w);
    let top = r.y + S4;
    let rows = usize::try_from((r.y + r.h - top) / TILE_H).unwrap_or(0);
    let shown = view.best.len().min(rows * BEST);
    tiles(kit, &view.best[..shown], (r.x, top), r.w);
}
