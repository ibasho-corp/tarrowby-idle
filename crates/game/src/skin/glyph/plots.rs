//! The farm's painter (ticket 0351, `docs/design/look.md`): the plots as
//! tiles on the leather, four to a row, each a `SLOT` hit with its picture as
//! the crop stands now; beside them the one picked on a sheet of vellum with
//! its buttons, and under it what is due and what does it. The list of crops
//! takes the tiles' place, a `RECIPE` hit a row.
//!
//! A tile's picture is the crops' sheet's (`Art::crop`); without one, the
//! icon of what it gives.

use rules::farm::Season;
use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row, tip};
use super::live;
use super::scroll::BAR_COLS;
use crate::pages::plots::{
    ChooseView, CropRow, FarmFoot, Picture, PlotDetail, PlotsView, SeasonView, Stand, TileView,
    item,
};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::kit::BOOK;
use crate::skin::measure::Label;
use crate::skin::need::On;
use crate::skin::space::{BAR, BUTTON, METER, PAD, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};
use crate::view::{ButtonView, ScrollView};

/// Tiles in a row, and the most rows of them.
const TILES: (i32, i32) = (4, 3);
/// A tile's width.
const TILE_W: i32 = 148;
/// Between two tiles.
const BETWEEN: i32 = 8;
/// A crop's picture on the console: 68 by 40 pixels of art, twice their size.
const PICTURE: (i32, i32) = (136, 80);
/// The plots' part of the page, in cells: the tiles are as wide as it.
const LIST_COLS: i32 = 77;
/// The rows of cells of a crop in the list, and of the words over it.
const ROW: i32 = 2;
/// The rows over the list.
const HEAD_ROWS: i32 = 3;
/// How tall what is done on the farm is.
const FOOT: i32 = 138;
/// The columns of the list, from its right edge: soil, seasons, dishes, held,
/// grows.
const COLUMNS: [i32; 5] = [8, 68, 150, 212, 288];
/// A season's icon in the list.
const PIP: i32 = 16;
/// A step of a rotation: a tray as wide as it is high.
const STEP: i32 = 32;

/// The tiles' part of the page's inside `region`, and the rest beside it.
fn halves(region: &Region) -> Option<(Region, Region)> {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let halves = parts
        .get(1)?
        .split_cols(&[Size::Cells(LIST_COLS), Size::Cells(2), Size::Fill]);
    Some((*halves.first()?, *halves.get(2)?))
}

/// The list's part of the tiles' `left`.
fn list_of(left: &Region) -> Region {
    let c = left.cells;
    let tall = (c.h - HEAD_ROWS).max(0);
    Region::new(Rect::new(c.x, c.y + HEAD_ROWS, c.w, tall), left.cell)
}

/// How many crops the page's inside `region` lists at once, and how many
/// there are; the tiles all show.
pub fn rows(view: &PlotsView, region: &Region) -> (usize, usize) {
    let (Some(choose), Some((left, _))) = (&view.choose, halves(region)) else {
        return (0, 0);
    };
    let shown = usize::try_from(list_of(&left).cells.h / ROW).unwrap_or(0);
    (shown, choose.rows.len())
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &PlotsView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    paint_season(&mut Kit::new(skin, look, buf), &view.season, region.px());
    let Some((left, right)) = halves(region) else {
        return;
    };
    match &view.choose {
        Some(choose) => paint_choose(skin, choose, scroll, &left, look, buf),
        None => paint_tiles(skin, view, left.px(), look, buf),
    }
    let r = right.px();
    let top = r.y - S1;
    let sheet = Rect::new(r.x, top, r.w, (r.h - FOOT - S2 + S1) & !1);
    paint_detail(&mut Kit::new(skin, look, buf), &view.detail, sheet);
    let foot = Rect::new(r.x, sheet.y + sheet.h + S2, r.w, FOOT);
    paint_foot(skin, &view.foot, foot, look, buf);
}

/// The season at the right end of the tabs' line, over the page's inside `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_season(kit: &mut Kit<'_>, season: &SeasonView, r: PxRect) {
    let (right, h) = (r.x + r.w - S2, 32);
    let line = Rect::new(r.x, r.y - S1, r.w, h);
    let left = kit.width(Face::Body, &season.left);
    let y = kit.middle(Face::Body, line);
    kit.text_right(Face::Body, &season.left, right, y, Ink::Tan);
    let name = kit.width(Face::Name, &season.name);
    let x = right - left - S2 - name;
    let top = kit.middle(Face::Name, line);
    kit.text(Face::Name, &season.name, x, top, Ink::Parchment);
    let icon = Rect::new(x - S1 - h, line.y, h, h);
    kit.icon(&season.icon.id, false, icon);
}

/// The tiles in `r`.
fn paint_tiles(skin: &dyn Skin, view: &PlotsView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let (across, down) = TILES;
    let h = (r.h + S1 - (down - 1) * BETWEEN) / down / 2 * 2;
    for (n, tile) in (0..).zip(&view.tiles) {
        let at = Rect::new(
            r.x + n % across * (TILE_W + BETWEEN),
            r.y - S1 + n / across * (h + BETWEEN),
            TILE_W,
            h,
        );
        let item = u32::try_from(n).unwrap_or(0);
        paint_tile(&mut Kit::new(skin, look, buf), tile, at);
        buf.hit(at, widget::SLOT, item);
    }
}

/// The ink of a plot's few words.
const fn ink_of(stand: Stand) -> Ink {
    match stand {
        Stand::Ripe => Ink::Ochre,
        Stand::Care | Stand::ToSow => Ink::Moss,
        Stand::Blocked => Ink::Danger,
        Stand::Growing => Ink::Tan,
        Stand::Empty | Stand::New => Ink::Dim,
    }
}

/// The ground or the crop of `picture` in a window over `r`; its icon where
/// the skin has no such picture. `new` is a plot not made yet.
// check-text: not player text, the pictures' names
fn paint_picture(kit: &mut Kit<'_>, picture: &Picture, new: bool, r: PxRect) {
    let kind = if picture.garden { "bed" } else { "field" };
    let name = match &picture.crop {
        Some(crop) => format!("{crop}.{}", picture.stage),
        None if new => format!("new.{kind}"),
        None => format!("bare.{kind}"),
    };
    if kit.plot(&name, r) {
        kit.plot(&format!("season.{}", picture.season), r);
        return;
    }
    kit.tray(r, if new { Rim::Empty } else { Rim::Common });
    let side = r.h.min(64);
    let at = Rect::new(r.x + (r.w - side) / 2, r.y + (r.h - side) / 2, side, side);
    if !picture.icon.id.is_empty() {
        kit.icon(&picture.icon.id, picture.crop.is_none(), at);
    }
}

/// One plot over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_tile(kit: &mut Kit<'_>, tile: &TileView, r: PxRect) {
    let patch = match (tile.worked, tile.stand) {
        (true, _) => Patch::Running,
        (_, Stand::New) => Patch::Locked,
        _ => Patch::Plain,
    };
    kit.patch(r, patch);
    let x = r.x + (r.w - PICTURE.0) / 2;
    let window = Rect::new(x, r.y + 6, PICTURE.0, PICTURE.1);
    paint_picture(kit, &tile.picture, tile.stand == Stand::New, window);
    // How often it was looked after: a square a time, those due lit.
    let (cared, due, of) = tile.care;
    for n in 0..of {
        let ink = match n {
            n if n < cared => Ink::Grow1,
            n if n < cared + due => Ink::Lit,
            _ => Ink::Ash,
        };
        let left = window.x + window.w - 10 * i32::from(of - n);
        kit.fill(Rect::new(left - 2, window.y + 4, 10, 10), Ink::Shade);
        kit.fill(Rect::new(left, window.y + 6, 6, 6), ink);
    }
    let y = window.y + window.h + 2;
    if let Some(growth) = tile.growth {
        kit.line(window.x, y, window.w, growth.into(), 1_000);
    }
    // Two lines close together, clear of the seam under them.
    let line = kit.line_height(Face::Note) - 2;
    let y = y + S1;
    let name = kit.fitted(Face::Note, &tile.name, window.w);
    kit.text(Face::Note, &name, window.x, y, Ink::Parchment);
    if let Some(copper) = tile.coins {
        kit.coins(Face::Note, copper, (window.x, y + line), Ink::Tan);
    } else {
        let status = kit.fitted(Face::Note, &tile.status, window.w);
        kit.text(Face::Note, &status, window.x, y + line, ink_of(tile.stand));
    }
    if tile.picked {
        kit.edge(r, Ink::Lit);
    }
}

/// The picked plot on its sheet `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_detail(kit: &mut Kit<'_>, d: &PlotDetail, r: PxRect) {
    kit.vellum(r, false);
    let (left, right) = (r.x + S3 + 2, r.x + r.w - S3 - 2);
    let mut y = r.y + S2;
    let room = right - left - if d.book.is_some() { BOOK } else { 0 };
    let name = kit.fitted(Face::Head, &d.name, room);
    let end = kit.text(Face::Head, &name, left, y, Ink::Script);
    kit.book_after(d.book, (end, y), Face::Head);
    y += kit.line_height(Face::Head);
    if !d.about.is_empty() {
        let about = kit.fitted(Face::Body, &d.about, right - left);
        kit.text(Face::Body, &about, left, y, Ink::ScriptDim);
        y += kit.line_height(Face::Body) + 2;
    }
    if let Some(growth) = d.growth {
        let bar = Rect::new(left, y, right - left, METER);
        kit.bar(bar, growth.into(), 1_000, Tone::Kept);
        y += METER + 2;
    }
    kit.fill(Rect::new(left, y, right - left, 2), Ink::ScriptRule);
    y += S1;
    let mut labels: Vec<Label<'_>> = Vec::with_capacity(d.buttons.len());
    for (item, button) in &d.buttons {
        labels.push(Label {
            price: d.seed.filter(|_| *item == item::BUY),
            ..(&button.label).into()
        });
    }
    let (row_of, tall) = kit.measure().row(&labels, (right - left, BUTTON));
    let buttons = r.y + r.h - S2 - tall;
    // What stands between the facts and the buttons.
    let row = d.auto.is_some() || !d.steps.is_empty();
    let row = if row { STEP + S1 } else { 0 };
    let next = 20 * i32::from(d.next.is_some());
    let count = i32::try_from(d.facts.len()).unwrap_or(1).max(1);
    let needs = 42 * i32::try_from(d.needs.len()).unwrap_or(0);
    let spare = buttons - S1 - next - row - needs - y - LEAST * count;
    let trouble = said(kit, d, right - left, spare);
    let trouble_tall = trouble.as_ref().map_or(0, |t| t.2);
    let low = next + trouble_tall + row;
    let each = LEAST + ((spare - trouble_tall) / count).clamp(0, 22 - LEAST);
    for fact in &d.facts {
        let line = Rect::new(left, y, right - left, each);
        match fact.coins {
            Some(copper) => {
                kit.price(&fact.label, copper, line, Ink::Script);
            }
            None => kit.fact(&fact.label, &fact.value, line, Ink::Script),
        }
        y += each;
    }
    for need in &d.needs {
        kit.need(
            need,
            32,
            Rect::new(left, y + S1, right - left, 40),
            On::Vellum,
        );
        y += 42;
    }
    let mut y = buttons - S1 - low;
    if let Some((icon, words)) = &d.next {
        kit.icon(&icon.id, false, Rect::new(left, y + 1, 16, 16));
        let words = kit.fitted(Face::Body, words, right - left - S4);
        kit.text(Face::Body, &words, left + S4, y, Ink::Script);
        y += 20;
    }
    if let Some((trouble, face, _)) = trouble {
        let ink = (face, Ink::ScriptDanger);
        let at = Rect::new(left, y, right - left, trouble_tall);
        kit.need_wrapped(d.lack.as_ref(), trouble, ink, at);
    }
    paint_steps(kit, d, (left, buttons - S1 - STEP), right);
    for (((item, button), at), label) in d.buttons.iter().zip(row_of).zip(labels) {
        let at = Rect::new(left + at.x, buttons + at.y, at.w, at.h);
        kit.button(label, at, press(button), (widget::BUTTON, *item));
    }
}

/// The least a fact takes.
const LEAST: i32 = 16;

/// What keeps the plot `d` from its next job, as it goes in `w` by `h`, with its
/// letters and how tall it is: in one line, else in two of smaller letters, else
/// in fewer words.
fn said<'d>(kit: &Kit<'_>, d: &'d PlotDetail, w: i32, h: i32) -> Option<(&'d str, Face, i32)> {
    let whole = d.trouble.as_deref()?;
    let w = kit.need_room(d.lack.as_ref(), w);
    let short = d.trouble_short.as_deref().unwrap_or(whole);
    let tall = |face, lines: i32| lines * kit.line_height(face);
    let ways = [
        (whole, Face::Body, 1),
        (whole, Face::Note, 1),
        (whole, Face::Note, 2),
        (short, Face::Note, 1),
    ];
    let fits = |&(words, face, lines): &(&str, Face, i32)| {
        let own = i32::try_from(kit.lines(face, words, w).len()).unwrap_or(i32::MAX);
        own <= lines && tall(face, lines) <= h
    };
    let way = ways.into_iter().find(fits);
    let (words, face, lines) = way.unwrap_or((short, Face::Note, 1));
    Some((words, face, tall(face, lines)))
}

/// The rotation of `d` from `(x, y)`: a tray a crop, the next one marked, and
/// the button that plans it at `right`.
fn paint_steps(kit: &mut Kit<'_>, d: &PlotDetail, (mut x, y): (i32, i32), right: i32) {
    for (n, step) in (0..).zip(&d.steps) {
        let at = Rect::new(x, y, STEP, STEP);
        if step.icon.id.is_empty() {
            kit.tray(at, Rim::Empty);
            let (cx, cy) = (at.x + STEP / 2, at.y + STEP / 2);
            kit.fill(Rect::new(cx - 6, cy - 1, 12, 2), Ink::Tan);
            kit.fill(Rect::new(cx - 1, cy - 6, 2, 12), Ink::Tan);
        } else {
            kit.item(&step.icon.id, step.off, at, Rim::Common);
        }
        if step.lacks.is_some() {
            kit.lack(at);
        }
        if step.open {
            kit.edge(at, Ink::Lit);
        } else if step.next {
            kit.fill(
                Rect::new(at.x + 2, at.y + STEP - 4, STEP - 4, 2),
                Ink::Ochre,
            );
        }
        kit.buf.hit(at, widget::BUTTON, item::STEP + n);
        x += STEP + S1;
    }
    if let Some(auto) = &d.auto {
        let w = kit.button_width(&auto.label).min(right - x);
        // With no crop yet, it is all there is.
        let left = if d.steps.is_empty() { x } else { right - w };
        let at = Rect::new(left, y, w, BUTTON);
        kit.button(&auto.label, at, press(auto), (widget::BUTTON, item::AUTO));
    }
}

/// How `button` is pressed.
const fn press(button: &ButtonView) -> Press {
    match (button.enabled, button.lit) {
        (false, _) => Press::Off,
        (true, true) => Press::Main,
        (true, false) => Press::Quiet,
    }
}

/// What is due, or the job being done, and the buttons, over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_foot(skin: &dyn Skin, foot: &FarmFoot, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let patch = match (foot.progress.is_some(), foot.locked.is_some()) {
        (true, _) => Patch::Running,
        (false, true) => Patch::Locked,
        (false, false) => Patch::Rest,
    };
    kit.patch(r, patch);
    let (left, right) = (r.x + PAD - S1, r.x + r.w - PAD + S1);
    let mut y = r.y + S2 + 2;
    let ink = if foot.locked.is_some() {
        Ink::Danger
    } else {
        Ink::Parchment
    };
    // What goes on after the job under way has the line's end, where both fit it.
    let then = foot.then.as_ref().filter(|_| foot.progress.is_some());
    let beside = then.map_or(0, |then| kit.width(Face::Note, then) + S2);
    let fits = kit.width(Face::Note, &foot.words) + beside <= right - left;
    let room = right - left - if fits { beside } else { 0 };
    if let Some(then) = then.filter(|_| fits) {
        let line = Rect::new(left, y, 0, kit.line_height(Face::Action));
        let at = kit.middle(Face::Note, line);
        kit.text_right(Face::Note, then, right, at, Ink::Ochre);
    }
    // A long job's words are written smaller, not cut.
    let face = if kit.width(Face::Action, &foot.words) <= room {
        Face::Action
    } else {
        Face::Note
    };
    let words = kit.fitted(face, &foot.words, room);
    kit.text(face, &words, left, y, ink);
    y += kit.line_height(Face::Action) + 1;
    let mut ember = None;
    if let Some((done, of)) = foot.progress {
        let w = kit.width(Face::Body, &foot.note).max(44);
        let bar = Rect::new(left, y, right - left - w - S2, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        let line = kit.middle(Face::Body, bar);
        kit.text_right(Face::Body, &foot.note, right, line, Ink::Tan);
        ember = tip(bar, done, of);
    } else {
        let note = kit.fitted(Face::Note, &foot.note, right - left);
        let end = kit.text(Face::Note, &note, left, y, Ink::Tan);
        if let Some(then) = &foot.then {
            let then = kit.fitted(Face::Note, then, right - end - S2);
            kit.text(Face::Note, &then, end + S2, y, Ink::Ochre);
        }
        if let Some((done, of)) = foot.toward {
            let at = Rect::new(end + S2, y + S1, right - end - S2, METER);
            kit.bar(at, done.into(), of.into(), Tone::Kept);
        }
    }
    let y = r.y + 56;
    let half = (right - left - S2) / 2 / 2 * 2;
    let round = Rect::new(left, y, half, BUTTON + S1);
    let work = Rect::new(right - half, y, half, BUTTON + S1);
    kit.button(
        &foot.round.label,
        round,
        press(&foot.round),
        (widget::BUTTON, item::ROUND),
    );
    kit.button(
        &foot.work.label,
        work,
        press(&foot.work),
        (widget::BUTTON, item::WORK),
    );
    let w = kit.button_width(&foot.compost.label);
    let at = Rect::new(left, r.y + r.h - S2 - 30, w, 28);
    kit.tag(at, foot.compost.lit);
    let ink = if foot.compost.lit {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let top = kit.middle(Face::Note, at) - 1;
    kit.text_center(Face::Note, &foot.compost.label, at, top, ink);
    kit.buf.hit(at, widget::BUTTON, item::COMPOST);
    let (x, ink) = (at.x + at.w + S2, (Face::Note, Ink::Dim));
    let need = foot.compost_need.as_ref();
    kit.need_line(need, &foot.compost_held, ink, (x, top), right - x);
    if let Some(tip) = ember {
        live::embers(skin, tip, look, buf);
    }
}

/// The list of crops in the tiles' part `left`.
fn paint_choose(
    skin: &dyn Skin,
    view: &ChooseView,
    scroll: ScrollView,
    left: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = left.px();
    let mut kit = Kit::new(skin, look, buf);
    kit.text(Face::Name, &view.title, r.x + S2, r.y - S1, Ink::Copper);
    // The scroll bar's room is kept free, so the columns never move.
    let right = r.x + r.w - BAR_COLS * left.cell.0;
    // The families in the order they go best, the one that is next lit.
    let mut end = right;
    for (n, (family, next)) in view.wheel.iter().enumerate().rev() {
        let ink = if *next { Ink::Lit } else { Ink::Tan };
        end -= kit.width(Face::Body, family);
        kit.text(Face::Body, family, end, r.y - 2, ink);
        if n > 0 {
            end -= S4;
            // A small arrow to the right.
            for step in 0..4 {
                let tall = 8 - step * 2;
                kit.fill(
                    Rect::new(end + 5 + step * 2, r.y + 5 + step, 2, tall),
                    Ink::Dim,
                );
            }
        }
    }
    let head = r.y + S4 - 2;
    let first = view.heads.first().map_or(0, |h| kit.width(Face::Note, h));
    let room = right - COLUMNS[4] - first - S2 - (r.x + S2);
    let tip = kit.fitted(Face::Note, &view.tip, room);
    kit.text(Face::Note, &tip, r.x + S2, head, Ink::Tan);
    for (head, from) in view.heads.iter().zip(COLUMNS.iter().rev()) {
        kit.text_right(Face::Note, head, right - from, r.y + S4 - 2, Ink::Dim);
    }
    kit.rule(r.x + S2, r.y + 44, right - r.x - S2);
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list_of(left), look, buf);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    let mut kit = Kit::new(skin, look, buf);
    // cut: it scrolls.
    for (n, (i, row)) in (0..).zip(view.rows.iter().enumerate().skip(first).take(shown)) {
        let l = list.px();
        let tall = ROW * list.cell.1;
        let at = Rect::new(l.x, l.y + n * tall, right - l.x, tall);
        let item = u32::try_from(i).unwrap_or(u32::MAX);
        paint_crop(&mut kit, row, (item, view.season), at, look);
        kit.buf.hit(at, widget::RECIPE, item);
        kit.book(row.icon.book, crop_tray(at));
        // How many seeds are held leads to where they are had.
        if let Some(seed) = &row.seed {
            let seeds = Rect::new(right - COLUMNS[3] - 52, at.y, 64, at.h);
            kit.need_hit(seed, seeds);
        }
    }
}

/// The tray of a crop in its row `r`.
const fn crop_tray(r: PxRect) -> PxRect {
    Rect::new(r.x + S2, r.y + 2, 28, 28)
}

/// One crop of the list over `r`, in `season`.
// check-text: not a data name, the view's words in the player's language
fn paint_crop(kit: &mut Kit<'_>, row: &CropRow, (item, season): (u32, u8), r: PxRect, look: &Look) {
    if row.picked {
        kit.tag(r, true);
    }
    let down = row.locked.is_none() && look.touch(widget::RECIPE, item) == Touch::Down;
    let r = Rect::new(r.x, r.y + if down { 2 } else { 0 }, r.w, r.h);
    let tray = crop_tray(r);
    let locked = row.locked.is_some();
    let rim = if locked { Rim::Empty } else { Rim::Common };
    kit.item(&row.icon.id, locked, tray, rim);
    let ink = match (locked, row.picked) {
        (true, _) => Ink::Dim,
        (false, true) => Ink::Parchment,
        (false, false) => Ink::Text,
    };
    let x = tray.x + tray.w + S2;
    let right = r.x + r.w;
    let y = kit.middle(Face::Body, r) - 1;
    let grows = right - COLUMNS[4];
    let slow = if row.in_season || locked {
        ink
    } else {
        Ink::Ochre
    };
    kit.text_right(Face::Body, &row.grows, grows, y, slow);
    let name = kit.fitted(Face::Body, &row.name, grows - 64 - x);
    let end = kit.text(Face::Body, &name, x, y, ink);
    let note = kit.middle(Face::Note, r);
    let family = kit.fitted(Face::Note, &row.family, grows - 64 - end - S1);
    kit.text(Face::Note, &family, end + S1, note, Ink::Dim);
    if let Some(why) = &row.locked {
        let from = grows + S3;
        kit.padlock(from, r.y + (r.h - 14) / 2, 1);
        let why = kit.fitted(Face::Note, why, right - from - S4);
        let y = kit.middle(Face::Note, r) - 1;
        kit.text(Face::Note, &why, from + S3 + S1, y, Ink::Dim);
        return;
    }
    let held = if row.enough { ink } else { Ink::Danger };
    let from = right - COLUMNS[3] - kit.width(Face::Body, &row.held);
    if let Some(seed) = &row.seed {
        kit.need_words(seed, &row.held, (Face::Body, held), (from, y), 80);
    }
    kit.text_right(Face::Body, &row.dishes, right - COLUMNS[2], y, ink);
    // The seasons it grows well in, this one underlined.
    let from = right - COLUMNS[1] - 4 * (PIP + 2);
    let all = Season::ALL.into_iter().zip(row.seasons);
    for (n, (id, on)) in (0..).zip(all) {
        let at = from + n * (PIP + 2);
        if on {
            let icon = format!("season.{}", id.id());
            kit.icon(&icon, false, Rect::new(at, r.y + 7, PIP, PIP));
        }
        if n == i32::from(season) {
            let ink = if on { Ink::Lit } else { Ink::Ash };
            kit.fill(Rect::new(at, r.y + 26, PIP, 2), ink);
        }
    }
    if let Some((soil, up)) = &row.soil {
        let ink = match up {
            Some(true) => Ink::Moss,
            Some(false) => Ink::Danger,
            None => Ink::Dim,
        };
        kit.text_right(Face::Body, soil, right - COLUMNS[0], y, ink);
    }
}
