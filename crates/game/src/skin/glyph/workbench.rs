//! The Workbench painter (`docs/design/look.md`): the tab row, the recipes
//! down the left, and the picked one on a sheet of vellum, its pattern:
//! what it makes in a tray, the chance and the quality large, what it
//! takes and what sets its quality. Under the sheet a patch of leather to
//! do it on: the bar of work, or why it can't be done, and the button (a
//! `BUTTON` hit, item 0). Each recipe is a `RECIPE` hit: its icon, its
//! name, its chance or why it can't start, and the best quality it makes;
//! the picked one on a tag, the running one with its bar.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row, tip};
use super::live;
use super::scroll::height;
use crate::pages::workbench::{InputLine, RecipeDetail, RecipeRow, USES, WorkbenchView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, GAP, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, ql_band, widget};
use crate::view::{Level, ScrollView};

/// The recipe list's width in cells.
pub const LIST_COLS: i32 = 44;
/// A recipe's rows of cells in a list of `count`: taller while they all fit.
const fn recipe_rows(count: usize) -> i32 {
    if count <= 6 { 4 } else { 3 }
}
/// The picked recipe's tray.
const LARGE: i32 = 104;
/// A recipe's tray, and an input's when there are many.
const SMALL: i32 = 40;
/// An input's tray when there are few.
const ROOMY: i32 = 52;
/// The button.
const PRESS: (i32, i32) = (148, 44);
/// Where the sheet's lower half starts, from its top.
const LOWER: i32 = PAD - 2 + LARGE + S3;
/// A line of what sets the quality.
const BOUND: i32 = 22;

/// An input's tray and the space under it, for `count` of them.
const fn input_size(count: usize) -> (i32, i32) {
    if count > 2 { (SMALL, 5) } else { (ROOMY, 12) }
}

/// How many trays recipe `d`'s sheet has: its inputs and its tool.
fn trays(d: &RecipeDetail) -> usize {
    d.inputs.len() + usize::from(d.plan.tool.is_some())
}

/// How tall recipe `d`'s sheet is: it ends at its content.
fn sheet_height(d: &RecipeDetail) -> i32 {
    let count = |n: usize| i32::try_from(n).unwrap_or(0);
    let (side, gap) = input_size(trays(d));
    let takes = count(trays(d)) * (side + gap) - gap;
    let rule = if d.plan.ql.is_some() {
        S3 + METER + S1
    } else {
        0
    };
    let bounds = count(d.bounds.len()) * BOUND + rule;
    LOWER + S4 + 1 + takes.max(bounds) + PAD - S1
}

/// The page's inside `region` under its tabs: the list's part and the
/// detail's.
fn halves(region: &Region) -> Option<(Region, Region)> {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let halves = parts
        .get(1)?
        .split_cols(&[Size::Cells(LIST_COLS), Size::Cells(1), Size::Fill]);
    Some((*halves.first()?, *halves.get(2)?))
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &WorkbenchView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    let Some((list, detail)) = halves(region) else {
        return;
    };
    paint_list(skin, &view.recipes, scroll, &list, look, buf);
    if let Some(d) = &view.detail {
        let tall = recipe_rows(view.recipes.len()) * list.cell.1;
        let used = tall * i32::try_from(view.recipes.len()).unwrap_or(0);
        let l = list.px();
        let rest = Rect::new(l.x, l.y + used + S3, l.w - S2, l.h - used - S4);
        paint_uses(&mut Kit::new(skin, look, buf), &view.uses, d, rest);
        let r = detail.px();
        let sheet = Rect::new(r.x, r.y + 2, r.w, sheet_height(d) / 2 * 2);
        let top = sheet.y + sheet.h + GAP;
        paint_foot(
            skin,
            d,
            Rect::new(r.x, top, r.w, r.y + r.h - top),
            look,
            buf,
        );
        // After it: the work's light falls on the leather, not on the sheet.
        paint_sheet(skin, view, d, sheet, look, buf);
    }
}

/// What the thing recipe `d` makes goes into, under a short list in what
/// `r` has left of it: a line each, a `BUTTON` hit from [`USES`] on.
fn paint_uses(kit: &mut Kit<'_>, title: &str, d: &RecipeDetail, r: PxRect) {
    const ROW: i32 = 40;
    let fit = (r.h - S4) / ROW;
    if d.uses.is_empty() || fit <= 0 {
        return;
    }
    kit.section(title, r.x + S2, r.y, r.x + r.w);
    for ((n, item), (icon, name, _)) in (0..fit).zip(USES..).zip(&d.uses) {
        let at = Rect::new(r.x, r.y + S4 + n * ROW, r.w, ROW);
        kit.icon(&icon.id, false, Rect::new(at.x + S3, at.y + S1, 32, 32));
        let name = kit.fitted(Face::Body, name, at.w - 80);
        let y = kit.middle(Face::Body, at);
        kit.text(Face::Body, &name, at.x + 68, y, Ink::Tan);
        kit.buf.hit(at, widget::BUTTON, item);
    }
}

/// How many recipes the page's inside `region` lists at once, and how
/// many there are.
pub fn rows(view: &WorkbenchView, region: &Region) -> (usize, usize) {
    let tabs = usize::try_from(TAB_ROWS).unwrap_or(0);
    let each = usize::try_from(recipe_rows(view.recipes.len())).unwrap_or(1);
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
    let tall = recipe_rows(rows.len());
    for (i, row) in rows.iter().enumerate().skip(first).take(shown) {
        let y = list.cells.y + i32::try_from(i - first).unwrap_or(0) * tall;
        let cells = Rect::new(list.cells.x, y, list.cells.w, tall);
        let r = Region::new(cells, list.cell).px();
        let r = Rect::new(r.x, r.y + 2, r.w - S2, r.h - 2);
        let item = u32::try_from(i).unwrap_or(u32::MAX);
        paint_row(skin, row, item, r, look, buf);
        buf.hit(r, widget::RECIPE, item);
    }
}

/// One recipe over `r`, the list's `item`.
// check-text: not a data name, the view's words in the player's language
fn paint_row(
    skin: &dyn Skin,
    row: &RecipeRow,
    item: u32,
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    if row.selected {
        kit.tag(r, true);
    }
    let down = !row.selected && look.touch(widget::RECIPE, item) == Touch::Down;
    let y = r.y + if down { 2 } else { 0 };
    let side = (r.h - 6).min(ROOMY) / 2 * 2;
    let tray = Rect::new(r.x + S2, y + (r.h - side) / 2, side, side);
    // Its two lines in the row's middle.
    let y = y + (r.h - SMALL - 6) / 2;
    let rim = match (row.active, row.locked) {
        (true, _) => Rim::Picked,
        (false, true) => Rim::Empty,
        (false, false) => Rim::Common,
    };
    kit.item(&row.icon.id, false, tray, rim);
    let x = tray.x + tray.w + 10;
    let mut right = r.x + r.w - S3;
    if let Some((best, band)) = &row.best
        && !row.locked
    {
        let left = right - kit.width(Face::Body, best) - 22;
        let line = Rect::new(left, r.y, right - left, r.h);
        kit.quality(Face::Body, *band, best, left, kit.middle(Face::Body, line));
        right = left - S2;
    }
    let ink = match (row.locked, row.selected) {
        (_, true) => Ink::Parchment,
        (true, false) => Ink::Dim,
        (false, false) => Ink::Text,
    };
    let name = kit.fitted(Face::Action, &row.name, right - x);
    kit.text(Face::Action, &name, x, y + 2, ink);
    let low = y + 24;
    if let Some((done, of)) = row.progress {
        let bar = Rect::new(x, low + 4, (right - x).min(150), METER);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        return;
    }
    // Only the picked one's want is a warning: a list of them reads as one.
    let ink = match (row.locked, row.selected) {
        (true, true) => Ink::Danger,
        (true, false) => Ink::Dim,
        (false, _) => Ink::Tan,
    };
    let note = kit.fitted(Face::Note, &row.note, right - x);
    let end = kit.text(Face::Note, &note, x, low, ink);
    if let Some((done, of)) = row.toward {
        let left = end + S2;
        kit.line(left, low + 10, right - left, done.into(), of.into());
    }
}

/// The picked recipe `d`'s pattern over the sheet `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(
    skin: &dyn Skin,
    view: &WorkbenchView,
    d: &RecipeDetail,
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let plan = &d.plan;
    let mut kit = Kit::new(skin, look, buf);
    kit.vellum(r, false);
    let tray = Rect::new(r.x + PAD, r.y + PAD - 2, LARGE, LARGE);
    let rim = if d.active { Rim::Picked } else { Rim::Common };
    kit.item(&d.icon.id, false, tray, rim);
    if d.active && d.progress.is_some() {
        let tool = plan.tool.as_ref().map(|t| t.icon.id.as_str());
        let mark = (tray.x + tray.w / 2, tray.y + tray.h / 2);
        let how = live::Swing {
            chip: Ink::Heat1,
            from_right: false,
        };
        live::strike(skin, tool, mark, tray, how, look, buf);
    }
    let mut kit = Kit::new(skin, look, buf);
    let x = tray.x + tray.w + S3 + 2;
    let right = r.x + r.w - PAD;
    let name = kit.fitted(Face::Head, &d.name, right - x);
    kit.text(Face::Head, &name, x, r.y + 12, Ink::Script);
    let makes: Vec<&str> = d.makes.iter().map(String::as_str).collect();
    let makes = makes.into_iter().chain(d.station.as_deref());
    let makes = makes.collect::<Vec<_>>().join(" · ");
    let makes = kit.fitted(Face::Body, &makes, right - x);
    kit.text(Face::Body, &makes, x, r.y + 46, Ink::ScriptDim);

    // At a glance: whether it works, how good it comes out; its facts.
    let labels = &view.labels;
    let y = r.y + 76;
    kit.text(Face::Note, &labels.chance, x, y, Ink::ScriptDim);
    kit.text(Face::Head, &plan.chance, x, y + 14, Ink::Script);
    if let Some((_, best)) = plan.ql {
        let x = x + 92;
        kit.text(Face::Note, &labels.quality, x, y, Ink::ScriptDim);
        let y = y + 14 + (kit.line_height(Face::Head) - kit.line_height(Face::Name)) / 2;
        kit.quality_in(
            Face::Name,
            ql_band(best),
            &plan.ql_span,
            (x, y),
            Ink::Script,
        );
    }
    let x = right - 196;
    // Their foot on the large figures'.
    let line = |n: i32| Rect::new(x, r.y + 62 + n * 20, right - x, 20);
    kit.fact(&labels.time, &plan.time, line(0), Ink::Script);
    kit.fact(&labels.made, &plan.made, line(1), Ink::Script);
    kit.fact(&labels.gain, &plan.gain, line(2), Ink::Script);

    let y = r.y + LOWER;
    kit.fill(
        Rect::new(tray.x, y - S1, right - tray.x, 2),
        Ink::ScriptRule,
    );
    let half = tray.x + 318;
    paint_takes(&mut kit, view, d, Rect::new(tray.x, y, half - tray.x, 0));
    paint_bounds(
        &mut kit,
        view,
        d,
        Rect::new(half + S4, y, right - half - S4, 0),
    );
}

/// Whether an input is there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// The bank has enough.
    Held,
    /// It has too few, and nothing makes it yet.
    Missing,
    /// It has too few: the `BUTTON` item that goes where it is made.
    From(u32),
}

/// What the recipe takes and the tool it uses, from the top of `r`: each
/// in its tray, what is missing in an empty one.
// check-text: not a data name, the view's words in the player's language
fn paint_takes(kit: &mut Kit<'_>, view: &WorkbenchView, d: &RecipeDetail, r: PxRect) {
    kit.text(Face::Note, &view.takes, r.x, r.y + 2, Ink::ScriptDim);
    let mut y = r.y + S4 + 1;
    let (side, gap) = input_size(trays(d));
    let x = r.x + side + 10;
    let words = (side - SMALL) / 2;
    let right = r.x + r.w;
    let mut line = |icon: &str, name: &str, ql: Option<(&str, u8)>, low: &str, from: Want| {
        let missing = from != Want::Held;
        let rim = if missing { Rim::Empty } else { Rim::Common };
        kit.item(icon, missing, Rect::new(r.x, y, side, side), rim);
        let mut end = right;
        if let Some((ql, band)) = ql {
            end -= kit.width(Face::Body, ql) + 22;
            kit.quality_in(Face::Body, band, ql, (end, y + words + S2), Ink::Script);
        }
        let ink = if missing {
            Ink::ScriptDanger
        } else {
            Ink::Script
        };
        let name = kit.fitted(Face::Body, name, end - x - S2);
        kit.text(Face::Body, &name, x, y + words, ink);
        let quiet = if missing { ink } else { Ink::ScriptDim };
        let under = y + words + 19;
        let end = kit.text(Face::Note, low, x, under, quiet);
        if let Want::From(n) = from {
            // Underlined: a click goes where it is made.
            kit.fill(Rect::new(x, under + 18, end - x, 1), ink);
            let at = Rect::new(r.x, y, end.max(x + 60) - r.x, side);
            kit.buf.hit(at, widget::BUTTON, n);
        }
        y += side + gap;
    };
    for (n, input) in (1..).zip(&d.inputs) {
        let InputLine { item, band, .. } = input;
        let name = format!("{} × {}", item.count, item.name);
        let ql = (!input.missing).then_some((item.ql.as_str(), *band));
        let want = match (input.missing, &input.source) {
            (false, _) => Want::Held,
            (true, None) => Want::Missing,
            (true, Some(_)) => Want::From(n),
        };
        line(&item.icon.id, &name, ql, &input.held_text, want);
    }
    if let (Some(tool), Some(damage)) = (&d.plan.tool, &d.tool_damage) {
        let ql = Some((tool.ql.as_str(), d.plan.tool_band));
        line(&tool.icon.id, &tool.name, ql, damage, Want::Held);
    }
}

/// What sets the recipe's quality, from the top of `r`, and the quality on
/// a rule from nothing to a hundred.
fn paint_bounds(kit: &mut Kit<'_>, view: &WorkbenchView, d: &RecipeDetail, r: PxRect) {
    kit.text(Face::Note, &view.bounds, r.x, r.y + 2, Ink::ScriptDim);
    let mut y = r.y + S4 + 1;
    for bound in &d.bounds {
        let line = Rect::new(r.x, y, r.w, BOUND);
        kit.fact(&bound.label, &bound.ql, line, Ink::Script);
        y += BOUND;
    }
    if let Some((low, high)) = d.plan.ql {
        paint_rule(kit, (low, high), Rect::new(r.x, y + S3, r.w, METER));
    }
}

/// The quality `low` to `high` on a rule over `r`: each band a stretch in
/// its own ink, a copper mark over what a success makes.
fn paint_rule(kit: &mut Kit<'_>, (low, high): (u32, u32), r: PxRect) {
    const BANDS: [i32; 7] = [0, 20, 40, 60, 80, 95, 100];
    let at = |hundredths: i32| r.x + r.w * hundredths / 10_000;
    kit.fill(r, Ink::Shade);
    for (n, ink) in Ink::QL_BANDS.into_iter().enumerate() {
        let (from, to) = (at(BANDS[n] * 100), at(BANDS[n + 1] * 100));
        kit.fill(Rect::new(from + 2, r.y + 2, to - from - 2, r.h - 4), ink);
    }
    let of = |raw: u32| at(i32::try_from(raw / 100).unwrap_or(0));
    let (from, to) = (of(low), of(high).max(of(low) + S2));
    let mark = Rect::new(from, r.y - S1, to - from, r.h + 2 * S1);
    kit.fill(mark, Ink::Script);
    let inside = Rect::new(mark.x + 2, mark.y + 2, mark.w - 4, mark.h - 4);
    kit.fill(inside, Ink::Heat2);
}

/// Where the recipe is worked, over `r`: its bar while it runs, else how
/// familiar it is, or why it can't start; and the button.
// check-text: not a data name, the view's words in the player's language
fn paint_foot(skin: &dyn Skin, d: &RecipeDetail, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let patch = match (d.active, d.locked.is_some()) {
        (true, _) => Patch::Running,
        (false, false) => Patch::Rest,
        (false, true) => Patch::Locked,
    };
    kit.patch(r, patch);
    let button = Rect::new(
        r.x + r.w - PAD - PRESS.0,
        r.y + (r.h - PRESS.1) / 2,
        PRESS.0,
        PRESS.1,
    );
    let press = match (d.button.enabled, d.active) {
        (false, _) => Press::Off,
        (true, true) => Press::Quiet,
        (true, false) => Press::Main,
    };
    kit.button(&d.button.label, button, press, (widget::BUTTON, 0));
    let (x, right) = (r.x + PAD, button.x - S4);
    let (top, bar) = (
        r.y + r.h / 2 - 28,
        Rect::new(x, r.y + r.h / 2 + 6, right - x, BAR),
    );
    // What a meal of it is, over how it goes.
    let (top, bar) = match &d.food {
        Some(food) => {
            let food = kit.fitted(Face::Note, food, right - x);
            kit.text(Face::Note, &food, x, top - 14, Ink::Moss);
            (top + 12, Rect::new(bar.x, bar.y + 10, bar.w, bar.h))
        }
        None => (top, bar),
    };
    let fam = &d.plan.familiarity;
    let meter = Rect::new(bar.x, bar.y + 2, bar.w, METER);
    if d.active {
        kit.text(Face::Body, &fam.text, x, top, Ink::Dim);
        kit.text_right(Face::Body, &d.plan.time, right, top, Ink::Tan);
        let (done, of) = d.progress.unwrap_or((0, 1));
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        if let Some(tip) = tip(bar, done, of) {
            live::embers(skin, tip, look, buf);
        }
    } else if let Some(why) = &d.locked {
        let why = kit.fitted(Face::Action, why, right - x);
        let y = match d.toward {
            Some(_) => top,
            None if d.food.is_some() => top,
            None => kit.middle(Face::Action, r),
        };
        kit.text(Face::Action, &why, x, y, Ink::Danger);
        if let Some((done, of)) = d.toward {
            kit.bar(meter, done.into(), of.into(), Tone::Kept);
        }
    } else {
        let end = kit.text(Face::Body, &fam.text, x, top, Ink::Tan) + GAP;
        // What it comes to, where there is room to say it.
        let gives = kit.fitted(Face::Note, &fam.gives, right - end);
        kit.text(Face::Note, &gives, end, top + 2, Ink::Dim);
        kit.bar(
            meter,
            fam.level.micro.into(),
            Level::SCALE.into(),
            Tone::Kept,
        );
    }
}
