//! The Workbench painter (`docs/design/look.md`): the tab row, the recipes
//! down the left, and the picked one on a sheet of vellum, its pattern:
//! what it makes in a tray, the chance and the quality large, what it
//! takes and what sets its quality. Under the sheet a patch of leather to
//! do it on: the bar of work, or why it can't be done, and the button (a
//! `BUTTON` hit, item 0). Each recipe is a `RECIPE` hit: its icon, its
//! name, its chance or why it can't start, and the best quality it makes;
//! the picked one on a tag, the running one with its bar.
//!
//! A long list (ticket 0412) has a search box beside the tabs, its filters
//! over it and its count under it, each a `BUTTON` hit
//! ([`crate::pages::workbench::item`]), and low rows of one line; an open
//! menu hangs over it, a `MODAL` hit a row.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank_select::tick;
use super::cards::{TAB_ROWS, tab_row, tab_row_by_search, tip};
use super::scroll::height;
use super::work::{self, Work};
use super::{live, picks};
use crate::pages::auto_sell::AutoSellButton;
use crate::pages::bench_list::{COUNT_ROWS, FILTER_ROWS, LONG_ROW, row_cells};
use crate::pages::ends::EndsView;
use crate::pages::need::NeedView;
use crate::pages::rares::StrapView;
use crate::pages::search::SEARCH_W;
use crate::pages::workbench::{
    ButcherView, FiltersView, InputLine, LoadView, MenuView, ProjectView, RecipeDetail, RecipeRow,
    USES, WorkbenchView, item,
};
use crate::shell::finds;
use crate::shell::layout::{Region, Size};
use crate::shell::modal::hit;
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, BUTTON, GAP, METER, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, ql_band, widget};
use crate::view::{ButtonView, IconRef, Level, ScrollView};

/// The recipe list's width in cells.
pub const LIST_COLS: i32 = 44;
/// The filters' buttons over a long list, as wide as the list together:
/// what can be made, the order, the kinds of ingredient.
const FILTERS: [i32; 3] = [84, 120, 136];
/// Between two of them.
const BETWEEN: i32 = 6;
/// An open menu's width, and a row of it.
const MENU: (i32, i32) = (224, 28);
/// A recipe's tray in a long list.
const TINY: i32 = 28;

/// The rows of cells a recipe of `view`'s list takes.
fn recipe_rows(view: &WorkbenchView) -> i32 {
    match view.filters {
        Some(_) => LONG_ROW,
        None => row_cells(view.recipes.len()),
    }
}

/// The rows of cells at the foot of a short list kept for what is still to
/// find; a long one has its count there.
fn foot_rows(view: &WorkbenchView) -> i32 {
    match (&view.filters, &view.to_find) {
        (None, Some(_)) => COUNT_ROWS,
        _ => 0,
    }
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
/// A part of a project: its words and its bar.
const PART: i32 = 20;

/// An input's tray and the space under it, for `count` of them: the sheet
/// leaves room for the foot under it.
const fn input_size(count: usize) -> (i32, i32) {
    match count {
        0..=2 => (ROOMY, 12),
        3 => (SMALL, 5),
        4 => (TWO_LINES, 2),
        5 => (28, 2),
        6 => (24, 1),
        _ => (20, 2),
    }
}
/// The least a tray is with two lines of words beside it.
const TWO_LINES: i32 = 36;
/// The least tall a foot is that keeps its lines well apart.
const FOOT: i32 = 92;

/// How many trays recipe `d`'s sheet has: its inputs, its fuel, its tool and its
/// ware.
fn trays(d: &RecipeDetail) -> usize {
    let tool = d.plan.tool.is_some() || d.plan.asks_tool.is_some();
    let more = [d.fuel.is_some(), tool, d.ware.is_some()];
    d.inputs.len() + more.map(usize::from).iter().sum::<usize>()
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
    let bounds = match &d.project {
        Some(project) => count(project.parts.len()) * PART,
        None => count(d.bounds.len()) * BOUND + rule,
    };
    LOWER + S4 + 1 + takes.max(bounds) + PAD - S1
}

/// The page's inside `region` under its tabs: the list's part and the
/// detail's.
pub fn halves(region: &Region) -> Option<(Region, Region)> {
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
    let long = view.filters.is_some();
    let row = if long { tab_row_by_search } else { tab_row };
    row(skin, &view.tabs, region, look, buf);
    if let Some(view) = &view.butcher {
        let mut r = region.px();
        if long {
            // Left of the search.
            r.w -= SEARCH_W + S2;
        }
        butcher(&mut Kit::new(skin, look, buf), view, r);
    }
    let Some((left, detail)) = halves(region) else {
        return;
    };
    let list = if let Some(filters) = &view.filters {
        let r = region.px();
        let at = Rect::new(r.x + r.w - SEARCH_W, r.y - 6, SEARCH_W, TAB);
        let mut kit = Kit::new(skin, look, buf);
        let words = (
            filters.search.as_str(),
            filters.searching,
            filters.search_clear.as_deref(),
        );
        super::bank::search(&mut kit, words, at, item::SEARCH);
        paint_filters(&mut kit, filters, view.to_find.as_deref(), left.px());
        let c = left.cells;
        let tall = c.h - FILTER_ROWS - COUNT_ROWS;
        Region::new(Rect::new(c.x, c.y + FILTER_ROWS, c.w, tall), left.cell)
    } else {
        let c = left.cells;
        let tall = c.h - foot_rows(view);
        Region::new(Rect::new(c.x, c.y, c.w, tall), left.cell)
    };
    paint_list(skin, view, scroll, &list, look, buf);
    if let Some(d) = &view.detail {
        if view.filters.is_none() {
            let tall = recipe_rows(view) * list.cell.1;
            let used = tall * i32::try_from(view.recipes.len()).unwrap_or(0);
            // Where more are listed than fit, it stands under them.
            let used = used.min(list.px().h);
            let l = left.px();
            let mut kit = Kit::new(skin, look, buf);
            let mut top = l.y + used + S3;
            if let Some(words) = &view.to_find {
                let y = (top - S2).min(l.y + l.h - 20);
                paint_to_find(&mut kit, words, Rect::new(l.x + S2, y, 0, 20));
                top += S4;
            }
            let rest = Rect::new(l.x, top, l.w - S2, l.y + l.h - S2 - top);
            paint_uses(&mut kit, view, d, rest);
        }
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
    if let Some(pick) = view.detail.as_ref().and_then(|d| d.pick.as_ref()) {
        picks::menu(&mut Kit::new(skin, look, buf), pick, detail.px());
    }
    if let Some(menu) = view.filters.as_ref().and_then(|f| f.menu.as_ref()) {
        paint_menu(&mut Kit::new(skin, look, buf), menu, left.px());
    }
}

/// Cutting every corpse and the switch beside it, at the right of the tabs
/// over `r`.
fn butcher(kit: &mut Kit<'_>, view: &ButcherView, r: PxRect) {
    let mut right = r.x + r.w - S2;
    for (button, item) in [
        (&view.all, item::BUTCHER_ALL),
        (&view.switch, item::BUTCHER),
    ] {
        let w = kit.button_width(&button.label);
        let at = Rect::new(right - w, r.y - 6, w, TAB);
        if item == item::BUTCHER {
            kit.tag(at, button.lit);
            let y = kit.middle(Face::Action, at) - 1;
            let ink = if button.lit { Ink::Parchment } else { Ink::Dim };
            kit.text_center(Face::Action, &button.label, at, y, ink);
            kit.buf.hit(at, widget::BUTTON, item);
        } else {
            let press = if button.enabled {
                Press::Main
            } else {
                Press::Off
            };
            kit.button(&button.label, at, press, (widget::BUTTON, item));
        }
        right -= w + S2;
    }
}

/// A list's `button` over `at`, the `BUTTON` hit `item`: lit once it is set, with
/// an arrow when it `opens` a menu ([`paint_menu`]). Before its words are as many of its
/// `icons` as there is room for.
pub fn strap(
    kit: &mut Kit<'_>,
    (button, icons): (&ButtonView, &[IconRef]),
    at: PxRect,
    item: u32,
    opens: bool,
) {
    kit.tag(at, button.lit);
    let ink = if button.lit { Ink::Parchment } else { Ink::Tan };
    let words = Rect::new(at.x, at.y, at.w - if opens { S3 + S1 } else { 0 }, at.h);
    let y = kit.middle(Face::Note, at) - 1;
    if icons.is_empty() {
        let label = kit.fitted(Face::Note, &button.label, words.w - S1);
        kit.text_center(Face::Note, &label, words, y, ink);
    } else {
        let label = kit.width(Face::Note, &button.label);
        let room = words.w - S2 - S1;
        let fit = ((room - label) / (S3 + S1)).max(1);
        // cut: the number beside them says how many there are.
        let icons = icons.iter().take(usize::try_from(fit).unwrap_or(1));
        let wide = i32::try_from(icons.len()).unwrap_or(1) * (S3 + S1);
        let mut x = words.x + ((words.w - wide - label) / 2).max(S2) / 2 * 2;
        for icon in icons {
            let up = at.y + (at.h - S3) / 4 * 2;
            kit.icon(&icon.id, false, Rect::new(x, up, S3, S3));
            x += S3 + S1;
        }
        let label = kit.fitted(Face::Note, &button.label, words.x + words.w - x);
        kit.text(Face::Note, &label, x, y, ink);
    }
    if opens {
        let end = Rect::new(at.x + at.w - S4, at.y, S3 + S1, at.h);
        kit.arrow(end, true, true);
    }
    kit.buf.hit(at, widget::BUTTON, item);
}

/// The filters over a long list in `r`, and its count under it; in its
/// middle what it says when it is empty.
fn paint_filters(kit: &mut Kit<'_>, filters: &FiltersView, to_find: Option<&str>, r: PxRect) {
    let mut strap = |button: &ButtonView, (x, w): (i32, i32), item: u32, opens: bool| {
        strap(
            kit,
            (button, &[]),
            Rect::new(r.x + x, r.y, w, MENU.1),
            item,
            opens,
        );
    };
    strap(&filters.can_make, (0, FILTERS[0]), item::CAN_MAKE, false);
    // Without an order the kinds come next to the first.
    let menus = [
        (&filters.order, item::ORDER),
        (&filters.metal, item::METAL),
        (&filters.uses, item::USES),
    ];
    let menus = menus
        .into_iter()
        .filter_map(|(b, i)| Some((b.as_ref()?, i)));
    let mut x = FILTERS[0] + BETWEEN;
    for (button, item) in menus {
        let w = FILTERS[if item == item::USES { 2 } else { 1 }];
        strap(button, (x, w), item, true);
        x += w + BETWEEN;
    }
    let foot = Rect::new(r.x + S2, r.y + r.h - 18, r.w - S2, 20);
    let y = kit.middle(Face::Note, foot);
    let end = kit.text(Face::Note, &filters.count, foot.x, y, Ink::Dim);
    // Left out where Clear filters has its room: Discover is a tab away.
    let clear = filters.clear.as_ref().filter(|_| filters.empty.is_none());
    let clear = clear.map_or(foot.x + foot.w, |clear| {
        foot.x + foot.w - kit.width(Face::Note, clear) - S2 - GAP
    });
    let to_find = to_find.filter(|words| end + GAP + kit.width(Face::Note, words) <= clear);
    if let Some(words) = to_find {
        paint_to_find(kit, words, Rect::new(end + GAP, foot.y, 0, foot.h));
    }
    let Some(clear) = &filters.clear else {
        return;
    };
    if let Some(empty) = &filters.empty {
        let at = Rect::new(r.x, r.y + 160, r.w, S4);
        kit.text_center(Face::Name, empty, at, at.y, Ink::Tan);
        let w = kit.button_width(clear);
        let at = Rect::new(r.x + (r.w - w) / 4 * 2, at.y + S4 + S3, w, BUTTON);
        kit.button(clear, at, Press::Quiet, (widget::BUTTON, item::CLEAR));
    } else {
        let w = kit.width(Face::Note, clear) + 2 * S2;
        let at = Rect::new(foot.x + foot.w - w - S2, foot.y - 2, w, foot.h + S1);
        kit.tag(at, false);
        kit.text(
            Face::Note,
            clear,
            at.x + S2,
            kit.middle(Face::Note, at),
            Ink::Tan,
        );
        kit.buf.hit(at, widget::BUTTON, item::CLEAR);
    }
}

/// How many recipes are still to find, from the left of `r`: a click goes to
/// where they are found.
fn paint_to_find(kit: &mut Kit<'_>, words: &str, r: PxRect) {
    let at = Rect::new(r.x, r.y, kit.link_width(Face::Note, words), r.h);
    let y = kit.middle(Face::Note, at);
    kit.link(Face::Note, words, (at.x, y), Ink::Parchment);
    kit.link_hit(at, item::TO_FIND);
}

/// The width of a padlock.
const LOCK: i32 = 14;
/// The room of a row's tick box and icon.
const TICKS: i32 = 2 * (S3 + S2);

/// The open `menu` over the list in `r`, under its button, or over a button that
/// has no room under it.
pub fn paint_menu(kit: &mut Kit<'_>, menu: &MenuView, r: PxRect) {
    let hits = kit.buf.hits().iter();
    let under = hits
        .rev()
        .find(|h| (h.widget, h.item) == (widget::BUTTON, menu.under));
    let Some(under) = under.map(|h| h.rect) else {
        return;
    };
    let rows = i32::try_from(menu.rows.len()).unwrap_or(0);
    let labels = menu.rows.iter().map(|row| row.label.as_str());
    let locks = menu.locks.iter().flatten();
    let locks = locks.map(|opens| kit.width(Face::Note, opens) + LOCK + S3);
    // A tick box and an icon, and after each a gap.
    let ticks = if menu.ticks.is_empty() { 0 } else { TICKS };
    let more = locks.max().unwrap_or(0) + ticks;
    // One that is longer than the list goes in two columns.
    let cols = if rows * MENU.1 + 2 * GAP > r.h { 2 } else { 1 };
    // One with tick boxes may be wider than the sheet it is on.
    let (beside, most) = if menu.ticks.is_empty() {
        (5 * GAP, r.w / cols)
    } else {
        (3 * GAP + S2, r.w)
    };
    let sides = (MENU.0 / cols, most);
    let wide = kit.measure().menu(labels, beside + more, sides) * cols;
    let rows = (rows + cols - 1) / cols;
    // Inside the list where it can be, so it hides none of the sheet.
    let x = under.x.min(r.x + r.w - wide);
    // On whole cells, which are what is cleared under it.
    let tall = (rows * MENU.1 + 2 * GAP + S3 - 1) / S3 * S3;
    let below = (under.y + under.h + S1 + S3 - 1) / S3 * S3;
    let mut at = Rect::new(x, below, wide, tall);
    let above = (under.y - S1 - tall) / S3 * S3;
    if at.y + tall > r.y + r.h && above >= r.y {
        at.y = above;
    }
    let each = (at.w - 2 * GAP) / cols;
    kit.clear(at);
    kit.patch(at, Patch::Plain);
    kit.buf.hit(at, widget::MODAL, hit::BOX);
    for (n, (item, row)) in (0..).zip((0..).zip(&menu.rows)) {
        let (x, y) = (at.x + GAP + n / rows * each, at.y + GAP + n % rows * MENU.1);
        let line = Rect::new(x, y, each, MENU.1);
        if row.lit {
            kit.tag(line, true);
        }
        let ink = if row.lit { Ink::Parchment } else { Ink::Text };
        let y = kit.middle(Face::Action, line) - 1;
        let mut room = line.w - 2 * GAP;
        let mut x = line.x + GAP;
        let nth = usize::try_from(n).unwrap_or(0);
        if let Some(Some(icon)) = menu.ticks.get(nth) {
            let up = line.y + (line.h - S3) / 4 * 2;
            tick(kit, row.lit.then_some(true), (x - S1, up), S3);
            x += S3 + S1;
            kit.icon(&icon.id, false, Rect::new(x, up, S3, S3));
            x += S3 + S2;
            room -= x - line.x - GAP;
        }
        if let Some(Some(opens)) = menu.locks.get(nth) {
            let right = line.x + line.w - GAP;
            kit.padlock(right - LOCK, line.y + (line.h - 18) / 2, 1);
            let top = kit.middle(Face::Note, line) - 1;
            let from = right - LOCK - S1;
            kit.text_right(Face::Note, opens, from, top, Ink::Dim);
            room -= kit.width(Face::Note, opens) + LOCK + S2;
        }
        let label = kit.fitted(Face::Action, &row.label, room);
        kit.text(Face::Action, &label, x, y, ink);
        kit.buf.hit(line, widget::MODAL, item);
    }
}

/// What the thing recipe `d` makes goes into, under a short list in what
/// `r` has left of it: a line each, a `BUTTON` hit from [`USES`] on.
fn paint_uses(kit: &mut Kit<'_>, view: &WorkbenchView, d: &RecipeDetail, r: PxRect) {
    const ROW: i32 = 40;
    let fit = (r.h - S4) / ROW;
    if d.uses.is_empty() || fit <= 0 {
        return;
    }
    let more = d
        .uses
        .len()
        .saturating_sub(usize::try_from(fit).unwrap_or(0));
    let mut right = r.x + r.w;
    if more > 0 {
        let more = view.more.replace("{n}", &more.to_string());
        right = kit.text_right(Face::Note, &more, right, r.y, Ink::Tan) - S2;
    }
    kit.section(&view.uses, r.x + S2, r.y, right);
    for ((n, item), (icon, name, _)) in (0..fit).zip(USES..).zip(&d.uses) {
        let at = Rect::new(r.x, r.y + S4 + n * ROW, r.w, ROW);
        kit.icon(&icon.id, false, Rect::new(at.x + S3, at.y + S1, 32, 32));
        let name = kit.fitted(Face::Body, name, at.w - 96);
        let y = kit.middle(Face::Body, at);
        kit.link(Face::Body, &name, (at.x + 68, y), Ink::Tan);
        kit.buf.hit(at, widget::BUTTON, item);
    }
}

/// How many recipes the page's inside `region` lists at once, and how
/// many there are.
pub fn rows(view: &WorkbenchView, region: &Region) -> (usize, usize) {
    let round = match view.filters {
        Some(_) => TAB_ROWS + FILTER_ROWS + COUNT_ROWS,
        None => TAB_ROWS + foot_rows(view),
    };
    let round = usize::try_from(round).unwrap_or(0);
    let each = usize::try_from(recipe_rows(view)).unwrap_or(1);
    let count = usize::from(view.count);
    (height(region).saturating_sub(round) / each, count)
}

/// The recipe rows in `list`, scrolled by `scroll`.
fn paint_list(
    skin: &dyn Skin,
    view: &WorkbenchView,
    scroll: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let list = super::scroll::paint(skin, Bar::Page, scroll, list, look, buf);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    let tall = recipe_rows(view);
    let rows = (first..first + shown).filter_map(|i| Some((i, view.recipe(i)?)));
    for (i, row) in rows {
        let y = list.cells.y + i32::try_from(i - first).unwrap_or(0) * tall;
        let cells = Rect::new(list.cells.x, y, list.cells.w, tall);
        let r = Region::new(cells, list.cell).px();
        let r = Rect::new(r.x, r.y + 2, r.w - S2, r.h - 2);
        let item = u32::try_from(i).unwrap_or(u32::MAX);
        if view.filters.is_some() {
            let r = Rect::new(r.x, r.y - 2, r.w, r.h + 2);
            paint_low_row(&mut Kit::new(skin, look, buf), row, item, r, look);
        } else {
            paint_row(skin, row, item, r, look, buf);
        }
        buf.hit(r, widget::RECIPE, item);
    }
}

/// One recipe of a long list over `r`, the list's `item`: its icon, its
/// name, and at the right how much it has of what the list is ordered by;
/// before that a padlock and the level it waits for, or how many of its
/// ingredients are held.
// check-text: not a data name, the view's words in the player's language
fn paint_low_row(kit: &mut Kit<'_>, row: &RecipeRow, item: u32, r: PxRect, look: &Look) {
    if row.selected {
        kit.tag(r, true);
    }
    let down = !row.selected && look.touch(widget::RECIPE, item) == Touch::Down;
    let r = Rect::new(r.x, r.y + if down { 2 } else { 0 }, r.w, r.h);
    let tray = Rect::new(r.x + S2, r.y + (r.h - TINY) / 2, TINY, TINY);
    let rim = match (row.active, row.locked) {
        (true, _) => Rim::Picked,
        (false, true) => Rim::Empty,
        (false, false) => Rim::Common,
    };
    kit.item(&row.icon.id, false, tray, rim);
    let ink = match (row.locked, row.selected) {
        (_, true) => Ink::Parchment,
        (true, false) => Ink::Dim,
        (false, false) => Ink::Text,
    };
    let x = tray.x + tray.w + S2;
    let mut right = r.x + r.w - GAP;
    let y = kit.middle(Face::Body, r);
    // Two columns: how much of what the list is ordered by, and left of it
    // what the recipe waits for.
    if let Some(much) = &row.much {
        kit.text_right(Face::Body, much, right, y, ink);
        right -= kit.width(Face::Body, much).max(kit.width(Face::Body, "00")) + GAP;
    }
    let level = row.level.as_ref();
    if let Some(level) = level.filter(|_| row.much != row.level) {
        // A skill's name and its level. Beside a long name the padlock says it
        // alone, as the recipe's sheet names the skill.
        let wide = kit.width(Face::Note, level) + S1;
        let name = kit.width(Face::Note, &row.name);
        if name + S2 + S3 + wide <= right - x {
            let y = kit.middle(Face::Note, r);
            kit.text_right(Face::Note, level, right, y, ink);
            right -= wide;
        }
    }
    if level.is_some() {
        right -= S3;
        kit.padlock(right, r.y + (r.h - 14) / 2, 1);
        right -= S2;
    } else if let Some(held) = &row.held {
        let y = kit.middle(Face::Note, r);
        kit.text_right(Face::Note, held, right, y, Ink::Tan);
        right -= kit.width(Face::Note, held) + S2;
    }
    // A long name takes the smaller face before it is cut.
    let face = if kit.width(Face::Body, &row.name) <= right - x {
        Face::Body
    } else {
        Face::Note
    };
    let name = kit.fitted(face, &row.name, right - x);
    kit.text(face, &name, x, kit.middle(face, r), ink);
    if let Some((done, of)) = row.progress {
        let whole = right - x;
        let part = i64::from(whole) * i64::from(done) / i64::from(of.max(1));
        let part = i32::try_from(part).unwrap_or(0).min(whole);
        for (w, ink) in [(whole, Ink::Shade), (part, Ink::Heat2)] {
            kit.fill(Rect::new(x, r.y + r.h - S1, w, 2), ink);
        }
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
    let faces = [Face::Action, Face::Body, Face::Note];
    let (face, name) = kit.fitted_in(&faces, &row.name, right - x);
    kit.text(face, &name, x, y + 2, ink);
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

/// The button that sets what is sold, up to `right`: while it sells, the quality is on it
/// with its gem. Says how wide it is.
fn sells_button(kit: &mut Kit<'_>, sells: &AutoSellButton, (right, y): (i32, i32)) -> i32 {
    let button = &sells.button;
    let press = if button.lit {
        Press::Main
    } else {
        Press::Quiet
    };
    let hit = (widget::BUTTON, item::AUTO_SELL);
    let words = kit.width(Face::Note, &button.label);
    let Some((ql, band)) = &sells.below else {
        let at = Rect::new(right - words - 2 * S2, y, words + 2 * S2, SELLS);
        kit.button(&button.label, at, press, hit);
        return at.w;
    };
    let w = words + S1 + GEM + kit.width(Face::Note, ql) + 2 * S2;
    let at = Rect::new(right - w, y, w, SELLS);
    kit.button("", at, press, hit);
    let y = kit.middle(Face::Note, at) - 1;
    let x = kit.text(Face::Note, &button.label, at.x + S2, y, Ink::Script) + S1;
    kit.quality_in(Face::Note, *band, ql, (x, y), Ink::Script);
    w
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
    if d.active && d.progress.is_some() {
        // The work itself, in the place of what it makes.
        kit.tray(tray, rim);
        let work = Work::of(plan, &d.icon.id);
        work::paint(skin, &work, tray, look, buf);
    } else {
        kit.item(&d.icon.id, false, tray, rim);
    }
    let mut kit = Kit::new(skin, look, buf);
    kit.book(d.icon.book, tray);
    let x = tray.x + tray.w + S3 + 2;
    let right = r.x + r.w - PAD;
    let mut room = right - x;
    if let Some(sells) = &d.auto_sell {
        room -= sells_button(&mut kit, sells, (right, r.y + 14)) + S2;
    }
    let (face, name) = kit.fitted_in(&[Face::Head, Face::Name], &d.name, room);
    let y = r.y + 12 + (kit.line_height(Face::Head) - kit.line_height(face)) / 2;
    kit.text(face, &name, x, y, Ink::Script);
    let makes: Vec<&str> = d.makes.iter().map(String::as_str).collect();
    let makes = makes.into_iter().chain(d.station.as_deref());
    let makes = makes.collect::<Vec<_>>().join(" · ");
    // A long line takes the smaller face, then a second line, before it is cut.
    if kit.width(Face::Body, &makes) <= right - x {
        kit.text(Face::Body, &makes, x, r.y + 46, Ink::ScriptDim);
    } else {
        // The second stands beside the facts.
        let lines = kit.lines(Face::Note, &makes, right - x);
        let (first, rest) = lines.split_first().map_or(("", &[][..]), |(l, r)| (l, r));
        let top = if rest.is_empty() { 49 } else { 42 };
        kit.text(Face::Note, first, x, r.y + top, Ink::ScriptDim);
        let rest = kit.fitted(Face::Note, &rest.join(" "), right - FACTS - S2 - x);
        kit.text(Face::Note, &rest, x, r.y + top + 16, Ink::ScriptDim);
    }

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
    let x = right - FACTS;
    // Under the line of what it makes, which may run over them.
    let line = |n: i32| Rect::new(x, r.y + 70 + n * 20, right - x, 20);
    kit.fact(&labels.time, &plan.time, line(0), Ink::Script);
    // A piece of a project is no thing of its own.
    if !plan.made.is_empty() {
        kit.fact(&labels.made, &plan.made, line(1), Ink::Script);
    }
    kit.fact(&labels.gain, &plan.gain, line(2), Ink::Script);

    let y = r.y + LOWER;
    kit.fill(
        Rect::new(tray.x, y - S1, right - tray.x, 2),
        Ink::ScriptRule,
    );
    // An input told of in one line is a longer one.
    let one_line = input_size(trays(d)).0 < TWO_LINES;
    let half = tray.x + if one_line { 410 } else { 318 };
    let takes = Rect::new(tray.x, y, half - tray.x, 0);
    paint_takes(&mut kit, view, d, takes);
    paint_ware(&mut kit, d, takes);
    let r = Rect::new(half + S4, y, right - half - S4, 0);
    match &d.project {
        Some(project) => paint_parts(&mut kit, project, r),
        None => paint_bounds(&mut kit, view, d, r),
    }
}

/// How tall the button of what it sells is, beside its name.
const SELLS: i32 = 26;
/// How far a quality's number stands from its gem's left side.
const GEM: i32 = 22;

/// How wide the recipe's time, count and gain are, at the sheet's right.
const FACTS: i32 = 196;

/// How `name` is written with `beside` left of its quality: a long one small, not
/// cut, and one longer yet over it, where it may have a line as wide as `own`.
/// The face, and whether it is over it. One that `links` has an arrow after it.
fn name_in(kit: &Kit<'_>, name: &str, links: bool, beside: i32, own: Option<i32>) -> (Face, bool) {
    let arrow = if links {
        kit.link_width(Face::Body, "")
    } else {
        0
    };
    let long = |face, room| kit.width(face, name) + arrow > room;
    let above = own.filter(|_| long(Face::Note, beside));
    let face = if long(Face::Body, above.unwrap_or(beside)) {
        Face::Note
    } else {
        Face::Body
    };
    (face, above.is_some())
}

/// `name` in `room`: one of a thing with a long name is said without the count.
// check-text: not a data name, the view's words in the player's language
fn one_of(kit: &Kit<'_>, name: &str, (face, room): (Face, i32)) -> String {
    let alone = name.strip_prefix("1 × ");
    let alone = alone.filter(|_| kit.width(face, name) > room);
    kit.fitted(face, alone.unwrap_or(name), room)
}

/// What `input` is called, with how many it takes, and its quality; a fuel has
/// neither number.
// check-text: not a data name, the view's words in the player's language
fn input_words(input: &InputLine) -> (String, Option<(&str, u8)>) {
    let InputLine { item, band, .. } = input;
    let name = if item.count.is_empty() {
        item.name.clone()
    } else {
        format!("{} × {}", item.count, item.name)
    };
    let ql = (item.ql.as_str(), *band);
    let there = !input.missing && !ql.0.is_empty();
    (name, there.then_some(ql))
}

/// What the recipe takes and the tool it uses, from the top of `r`: each
/// in its tray, what is missing in an empty one.
// check-text: not a data name, the view's words in the player's language
fn paint_takes(kit: &mut Kit<'_>, view: &WorkbenchView, d: &RecipeDetail, r: PxRect) {
    kit.text(Face::Note, &view.takes, r.x, r.y + 2, Ink::ScriptDim);
    if let Some(pick) = &d.pick {
        picks::button(kit, pick, (r.x + r.w, r.y));
    }
    let mut y = r.y + S4 + 1;
    let (side, gap) = input_size(trays(d));
    let x = r.x + side + 10;
    let one_line = side < TWO_LINES;
    let words = if one_line {
        (side - kit.line_height(Face::Body)) / 2
    } else {
        (side - SMALL) / 2
    };
    let right = r.x + r.w;
    let mut line = |icon: &str,
                    name: &str,
                    ql: Option<(&str, u8)>,
                    low: &str,
                    (missing, need): (bool, Option<&NeedView>)| {
        let rim = if missing { Rim::Empty } else { Rim::Common };
        let tray = Rect::new(r.x, y, side, side);
        kit.item(icon, missing, tray, rim);
        if missing {
            kit.lack(tray);
        }
        if need.is_some_and(|need| need.chosen) {
            kit.chosen(tray);
        }
        let ql_at = ql.map_or(right, |(ql, _)| right - kit.width(Face::Body, ql) - 22);
        let mut end = ql_at;
        // In one line only what lacks is told, and all where a fire's fuel took the
        // room of the second.
        let told = !one_line || missing || d.fuel.is_some();
        let beside = kit.link_width(Face::Note, low);
        let tight = kit.width(Face::Note, name) > end - beside - x - S2;
        // With no room for both the name is the link; the mark on its tray says that
        // it lacks, and the hint where it is had.
        let low = if one_line && told && need.is_some() && tight {
            ""
        } else {
            low
        };
        if one_line && told && !low.is_empty() {
            // It stands at its right, before its quality.
            end -= beside + if ql.is_some() { S2 } else { 0 };
        }
        let low_at = end;
        // With no line under it to be the link, the name is.
        let links = low.is_empty() && need.is_some_and(NeedView::leads);
        let (beside, whole) = (end - x - S2, right - x);
        let own_line = (!one_line && low.is_empty()).then_some(whole);
        let (face, above) = name_in(kit, name, links, beside, own_line);
        let (room, words) = if above {
            (whole, (side - SMALL) / 2)
        } else {
            (beside, words)
        };
        if let Some((ql, band)) = ql {
            let (from, under) = if above { (x, 19) } else { (ql_at, 0) };
            kit.quality_in(Face::Body, band, ql, (from, y + words + under), Ink::Script);
        }
        let at = (x, y + words + i32::from(face == Face::Note) * 2);
        if let Some(need) = need.filter(|_| low.is_empty()) {
            kit.need_words(need, name, (face, Ink::Script), at, room);
        } else {
            let name = one_of(kit, name, (face, room));
            kit.text(face, &name, at.0, at.1, Ink::Script);
        }
        let quiet = if missing { Ink::Script } else { Ink::ScriptDim };
        // Under its name; in one line, right of it.
        let (from_x, under) = if one_line {
            (low_at, y + words + 1)
        } else {
            (x, y + words + 19)
        };
        // A click on its row goes where it is had.
        match need {
            Some(need) if told && !low.is_empty() => {
                let words = (Face::Note, quiet);
                kit.need_words(need, low, words, (from_x, under), right - from_x);
            }
            None if told => {
                let low = kit.fitted(Face::Note, low, right - from_x);
                kit.text(Face::Note, &low, from_x, under, quiet);
            }
            _ => {}
        }
        if let Some(need) = need {
            let at = Rect::new(r.x - S1, y - 2, r.w + S1, side + S1);
            kit.need_hit(need, at);
        }
        y += side + gap;
    };
    for input in d.inputs.iter().chain(&d.fuel) {
        let (name, ql) = input_words(input);
        let need = (input.missing, Some(&input.need));
        line(&input.item.icon.id, &name, ql, &input.held_text, need);
    }
    if let Some(tool) = &d.plan.tool {
        let ql = Some((tool.ql.as_str(), d.plan.tool_band));
        let need = (false, d.plan.asks_tool.as_ref());
        line(&tool.icon.id, &tool.name, ql, &tool.best, need);
    } else if let Some(tool) = &d.plan.asks_tool {
        let (icon, name) = (&tool.icon.id, &tool.name);
        line(icon, name, None, &tool.full, (true, Some(tool)));
    }
}

/// What the recipe is better with, in the row after what it takes from the top of
/// `r`: dim with none, but not as what lacks is.
// check-text: not a data name, the view's words in the player's language
fn paint_ware(kit: &mut Kit<'_>, d: &RecipeDetail, r: PxRect) {
    let Some(ware) = &d.ware else { return };
    let (side, gap) = input_size(trays(d));
    let above = i32::try_from(trays(d)).unwrap_or(1) - 1;
    let r = Rect::new(r.x, r.y + S4 + 1 + above * (side + gap), r.w, side);
    let rim = if ware.used { Rim::Common } else { Rim::Empty };
    kit.item(
        &ware.icon.id,
        !ware.used,
        Rect::new(r.x, r.y, side, side),
        rim,
    );
    let (x, right) = (r.x + side + 10, r.x + r.w);
    let ink = if ware.used {
        Ink::Script
    } else {
        Ink::ScriptDim
    };
    let one_line = side < TWO_LINES;
    let top = if one_line {
        r.y + (side - kit.line_height(Face::Body)) / 2
    } else {
        r.y + (side - SMALL) / 2
    };
    let mut end = right;
    if ware.used {
        end -= kit.width(Face::Body, &ware.ql) + 22;
        kit.quality_in(Face::Body, ware.band, &ware.ql, (end, top), Ink::Script);
    }
    if one_line {
        // What it adds stands before its own quality.
        let low = kit.width(Face::Note, &ware.short);
        end -= low + S2;
        kit.text(Face::Note, &ware.short, end, top + 1, Ink::ScriptDim);
        let words = (Face::Body, ink);
        kit.need_words(&ware.need, &ware.name, words, (x, top), end - S2 - x);
    } else {
        let name = kit.fitted(Face::Body, &ware.name, end - S2 - x);
        kit.text(Face::Body, &name, x, top, ink);
        let words = (Face::Note, Ink::ScriptDim);
        kit.need_words(&ware.need, &ware.words, words, (x, top + 19), right - x);
    }
    let at = Rect::new(r.x - S1, r.y - 2, r.w + S1, side + S1);
    kit.need_hit(&ware.need, at);
}

/// How far each part of the project is, from the top of `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_parts(kit: &mut Kit<'_>, project: &ProjectView, r: PxRect) {
    kit.text(Face::Note, &project.title, r.x, r.y + 2, Ink::ScriptDim);
    let mut y = r.y + S4 + 1;
    for part in &project.parts {
        let (done, of) = part.done;
        let line = Rect::new(r.x, y, r.w, PART - 4);
        let ink = if part.now {
            Ink::Script
        } else {
            Ink::ScriptDim
        };
        kit.fact(&part.name, &part.text, line, ink);
        let bar = Rect::new(r.x, y + PART - 4, r.w, 2);
        kit.fill(bar, Ink::ScriptRule);
        let whole = i64::from(bar.w) * i64::from(done) / i64::from(of.max(1));
        let w = i32::try_from(whole).unwrap_or(0).min(bar.w);
        if w > 0 {
            let ink = if part.now { Ink::Heat2 } else { Ink::Script };
            kit.fill(Rect::new(bar.x, bar.y, w, 2), ink);
        }
        y += PART;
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

/// How the recipe is loaded, over the foot `r` between `x` and `right`: the
/// station and what is in it, how long that goes on, or what lacks; and the
/// smaller button for one.
// check-text: not a data name, the view's words in the player's language
fn paint_load(
    skin: &dyn Skin,
    d: &RecipeDetail,
    load: &LoadView,
    r: PxRect,
    (x, right): (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    let mut right = right;
    if let Some(one) = &load.one {
        let w = kit.button_width(&one.label).max(84);
        let at = Rect::new(right - w, r.y + (r.h - BUTTON) / 2, w, BUTTON);
        let press = if one.enabled {
            Press::Quiet
        } else {
            Press::Off
        };
        kit.button(&one.label, at, press, (widget::BUTTON, item::LOAD_ONE));
        right = at.x - S4;
    }
    let middle = r.y + r.h / 2;
    // What the thing made does, over the rest, which moves down for it.
    let (top, low) = match &d.food {
        Some(does) => {
            // Without room for both, what it does and not what the best there does.
            let long = kit.width(Face::Note, does) > right - x;
            let short = d.food_alone.as_ref().filter(|_| long);
            let does = kit.fitted(Face::Note, short.unwrap_or(does), right - x);
            kit.text(Face::Note, &does, x, middle - 40, Ink::Moss);
            (middle - 20, middle + 8)
        }
        None => (middle - 28, middle + 2),
    };
    let state = kit.fitted(Face::Body, &load.state, right - x);
    kit.text(Face::Body, &state, x, top, Ink::Tan);
    if let Some(bar) = &load.bar {
        let left = kit.text_right(Face::Note, &bar.left, right, low, Ink::Tan) - S2;
        let at = Rect::new(x, low + 5, left - x, METER);
        kit.bar(at, bar.done.into(), bar.total.into(), Tone::Work);
        if let Some(said) = ends_words(&kit, d, right - x) {
            kit.text(Face::Note, &said, x, low + 20, Ink::Ochre);
        }
    } else if let Some(why) = &d.locked {
        let ink = (Face::Body, Ink::Danger);
        let end = kit.need_line(d.lack.as_ref(), why, ink, (x, low), right - x);
        if let Some((done, of)) = d.toward {
            let end = end + S3;
            let at = Rect::new(end, low + 6, (right - end).max(0), METER);
            kit.bar(at, done.into(), of.into(), Tone::Kept);
        }
    } else {
        let fam = &d.plan.familiarity.text;
        let end = kit.text(Face::Note, fam, x, low, Ink::Dim) + S3;
        let miss = kit.fitted(Face::Note, &load.miss, right - end);
        kit.text(Face::Note, &miss, end, low, Ink::Dim);
    }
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
    let button = paint_buttons(&mut kit, d, r);
    let (x, right) = (r.x + PAD, button.x - S4);
    if let Some(load) = &d.load {
        paint_load(skin, d, load, r, (x, right), look, buf);
        return;
    }
    let (top, bar) = (
        r.y + r.h / 2 - 28,
        Rect::new(x, r.y + r.h / 2 + 6, right - x, BAR),
    );
    // What a meal of it is, over how it goes.
    let (top, bar) = match d.food.as_ref().filter(|_| d.rare.is_none()) {
        Some(food) => {
            let food = kit.some_lines(Face::Note, food, right - x, 2);
            // Closer together where the sheet leaves less room.
            let (up, down) = if r.h < FOOT { (3, 6) } else { (14, 10) };
            // Two lines closer to what is under them.
            let low = if food.len() > 1 { 6 } else { 0 };
            // The first of two starts under the seam: all of it moves down for that.
            let tall = kit.line_height(Face::Note);
            let more = i32::try_from(food.len()).unwrap_or(1) - 1;
            let push = (r.y + S3 - (top - up + low - more * tall)).clamp(0, S3);
            let (top, bar) = (top + push, Rect::new(bar.x, bar.y + push, bar.w, bar.h));
            let mut y = top - up + low;
            for line in food.iter().rev() {
                kit.text(Face::Note, line, x, y, Ink::Moss);
                y -= tall;
            }
            let top = if r.h < FOOT { top + 15 } else { top + 12 };
            (top, Rect::new(bar.x, bar.y + down, bar.w, bar.h))
        }
        None => (top, bar),
    };
    if let Some(rare) = &d.rare {
        paint_strap(&mut kit, d, rare, (x, top, right), bar);
        let under = Rect::new(x, bar.y + bar.h + S1, right - x, 0);
        let fits = under.y + kit.line_height(Face::Note) <= r.y + r.h - S2;
        if let Some(said) = ends_words(&kit, d, right - x).filter(|_| fits) {
            kit.text(Face::Note, &said, x, under.y, Ink::Ochre);
        }
        return;
    }
    let fam = &d.plan.familiarity;
    let meter = Rect::new(bar.x, bar.y + 2, bar.w, METER);
    // When it stops goes under the bar, and in the place of how familiar it is where
    // there is no room for that.
    let said = ends_words(&kit, d, right - x);
    let under = bar.y + bar.h + S1;
    let below = under + kit.line_height(Face::Note) <= r.y + r.h - S2;
    let instead = said.as_ref().filter(|_| !below);
    if let Some(said) = said.as_ref().filter(|_| below) {
        kit.text(Face::Note, said, x, under, Ink::Ochre);
    }
    if d.active {
        let room = right - x - kit.width(Face::Body, &d.plan.time) - S2;
        match instead {
            // Beside the time there is less room: what comes then may go.
            Some(_) => {
                let said = ends_words(&kit, d, room).unwrap_or_default();
                kit.text(Face::Note, &said, x, top + 2, Ink::Ochre)
            }
            None => kit.text(Face::Body, &fam.text, x, top, Ink::Dim),
        };
        kit.text_right(Face::Body, &d.plan.time, right, top, Ink::Tan);
        let (done, of) = d.progress.unwrap_or((0, 1));
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        if let Some(tip) = tip(bar, done, of) {
            live::embers(skin, tip, look, buf);
        }
    } else if let Some(why) = &d.locked {
        let y = match d.toward {
            Some(_) => top,
            None if d.food.is_some() => top,
            None => kit.middle(Face::Action, r),
        };
        let ink = (Face::Action, Ink::Danger);
        kit.need_line(d.lack.as_ref(), why, ink, (x, y), right - x);
        if let Some((done, of)) = d.toward {
            kit.bar(meter, done.into(), of.into(), Tone::Kept);
        }
    } else {
        if let Some(said) = instead {
            kit.text(Face::Note, said, x, top + 2, Ink::Ochre);
        } else {
            let end = kit.text(Face::Body, &fam.text, x, top, Ink::Tan) + GAP;
            // What it comes to, where there is room to say it.
            let gives = kit.fitted(Face::Note, &fam.gives, right - end);
            kit.text(Face::Note, &gives, end, top + 2, Ink::Dim);
        }
        kit.bar(
            meter,
            fam.level.micro.into(),
            Level::SCALE.into(),
            Tone::Kept,
        );
    }
}

/// When recipe `d` stops, and how many more it makes, or what comes after the one
/// being made: as much of it as `room` has place for.
fn ends_words(kit: &Kit<'_>, d: &RecipeDetail, room: i32) -> Option<String> {
    if let Some(after) = &d.after {
        return Some(kit.fitted(Face::Note, after, room));
    }
    ends_line(kit, (d.ends.as_ref(), d.then.as_deref()), room)
}

/// When work `ends`, how many more it makes and what comes `then`, in one line: what
/// there is no `room` for is left out, how many first.
pub fn ends_line(
    kit: &Kit<'_>,
    (ends, then): (Option<&EndsView>, Option<&str>),
    room: i32,
) -> Option<String> {
    let when = ends.map_or("", |ends| &ends.text);
    let more = ends.map_or("", |ends| &ends.more);
    let then = then.unwrap_or("");
    let line = |words: &[&str]| {
        let words = words.iter().copied().filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join(" · ")
    };
    let all = [
        line(&[when, more, then]),
        line(&[when, then]),
        line(&[when, more]),
    ];
    let mut all = all.into_iter();
    let said = all.find(|said| kit.width(Face::Note, said) <= room);
    let said = said.unwrap_or_else(|| kit.fitted(Face::Note, when, room));
    (!said.is_empty()).then_some(said)
}

/// The buttons of recipe `d` at the right of the foot `r`: Start, with the sign of a
/// loop where it goes on and on, and Make 1 under it. The room they take.
fn paint_buttons(kit: &mut Kit<'_>, d: &RecipeDetail, r: PxRect) -> PxRect {
    let x = r.x + r.w - PAD - PRESS.0;
    let runs = d.active && !d.one_runs;
    let press = |button: &ButtonView, runs: bool| match (button.enabled, runs, button.lit) {
        (false, _, _) => Press::Off,
        (true, false, true) => Press::Main,
        (true, _, _) => Press::Quiet,
    };
    let Some(one) = &d.one else {
        let at = Rect::new(x, r.y + (r.h - PRESS.1) / 2, PRESS.0, PRESS.1);
        let press = press(&d.button, runs);
        kit.button(&d.button.label, at, press, (widget::BUTTON, 0));
        return at;
    };
    // Both lower where the sheet leaves less room.
    let tall = (r.h - 2 * S2 - S1).min(PRESS.1 + BUTTON);
    let (first, second) = (tall * 3 / 5 / 2 * 2, tall * 2 / 5 / 2 * 2);
    let y = r.y + (r.h - first - S1 - second) / 2;
    let at = Rect::new(x, y, PRESS.0, first);
    let (label, way) = (&d.button.label, press(&d.button, runs));
    if runs {
        kit.button(label, at, way, (widget::BUTTON, 0));
    } else {
        kit.loop_button(label, at, way, (widget::BUTTON, 0));
    }
    let under = Rect::new(x, y + first + S1, PRESS.0, second);
    let way = press(one, d.one_runs);
    kit.button(&one.label, under, way, (widget::BUTTON, item::MAKE_ONE));
    at
}

/// The rare things that go in the recipe `d`, from `x` on, each a `FIND` hit
/// from [`finds::hit::PICK`] on; beside them what those chosen do, or how to
/// choose. While it runs, its `bar` goes under the words.
// check-text: not a data name, the view's words in the player's language
fn paint_strap(
    kit: &mut Kit<'_>,
    d: &RecipeDetail,
    rare: &StrapView,
    (x, top, right): (i32, i32, i32),
    bar: PxRect,
) {
    let mut x = x;
    let tall = SMALL + 20;
    let y = top - 4;
    for (item, tray) in (finds::hit::PICK..).zip(&rare.trays) {
        let at = Rect::new(x, y, SMALL + S2, tall);
        kit.tag(at, tray.chosen);
        let icon = Rect::new(x + S1, y + 2, SMALL, SMALL - 2);
        kit.item(&tray.icon.id, false, icon, Rim::of_rarity(tray.rarity));
        let ink = if tray.chosen {
            Ink::Parchment
        } else {
            Ink::Tan
        };
        kit.text_center(Face::Note, &tray.count, at, y + SMALL - 2, ink);
        if !rare.runs {
            kit.buf.hit(at, widget::FIND, item);
        }
        x += at.w + S1;
    }
    if !rare.more.is_empty() && !rare.runs {
        // The next ones, where there are more than the strap has room for.
        let at = Rect::new(x, y, SMALL, tall);
        kit.tag(at, false);
        let line = kit.middle(Face::Action, at) - 1;
        kit.words_in(&rare.more, at, line, Ink::Tan);
        kit.buf.hit(at, widget::FIND, finds::hit::MORE);
        x += at.w + S1;
    }
    x += S2;
    let why = d.locked.as_deref().filter(|_| !d.active);
    let faces = [Face::Body, Face::Note];
    if d.active {
        // The bar takes the lines under it: what a meal is goes beside it.
        let said = [rare.odds.as_str(), d.food.as_deref().unwrap_or("")];
        let said = said.iter().filter(|s| !s.is_empty()).copied();
        let mut said = said.collect::<Vec<_>>().join(" · ");
        // Without room for both, what a meal is.
        if let Some(food) = d.food.as_deref()
            && kit.width(Face::Note, &said) > right - x
        {
            food.clone_into(&mut said);
        }
        let (face, said) = kit.fitted_in(&faces, &said, right - x);
        kit.text(face, &said, x, y, Ink::Parchment);
        let (done, of) = d.progress.unwrap_or((0, 1));
        kit.bar(
            Rect::new(x, bar.y, right - x, bar.h),
            done.into(),
            of.into(),
            Tone::Work,
        );
        return;
    }
    let mut y = y;
    let step = kit.line_height(Face::Note) - 2;
    if kit.width(Face::Body, &rare.odds) <= right - x {
        kit.text(Face::Body, &rare.odds, x, y, Ink::Parchment);
        y += kit.line_height(Face::Body);
    } else {
        for line in kit.some_lines(Face::Note, &rare.odds, right - x, 2) {
            kit.text(Face::Note, &line, x, y, Ink::Parchment);
            y += step;
        }
    }
    let (low, ink) = why.map_or((rare.gains.as_str(), Ink::Tan), |why| (why, Ink::Danger));
    // What a meal is, until something is chosen: then what that does.
    let (low, ink) = match &d.food {
        Some(food) if low.is_empty() => (food.as_str(), Ink::Moss),
        _ => (low, ink),
    };
    // Beside many trays the longest take the smaller letters before they are cut.
    let whole = kit.lines(Face::Note, low, right - x).len() <= 2;
    let face = if whole { Face::Note } else { Face::Small };
    for line in kit.some_lines(face, low, right - x, 2) {
        kit.text(face, &line, x, y, ink);
        y += step;
    }
}
