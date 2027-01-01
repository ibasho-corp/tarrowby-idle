//! The ranch's painter (ticket 0355): under the tabs a strip with what is
//! ready and its two buttons; at the left a patch for each pen, its trough
//! and its animals standing in the yard; at the right, on vellum, the sheet
//! of what is picked. The herd book takes all of it ([`super::coats`]).
//! Everything pressed is a `RANCH` hit
//! (`pages::ranch::item`), the animals' over their pen's.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::scroll::BAR_COLS;
use crate::pages::need::NeedView;
use crate::pages::ranch::{
    AnimalChip, GeneView, HomeView, PenSheet, PensView, RowView, Sex, SheetButton, item,
};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::measure::{Label, Measure, Way};
use crate::skin::need::On;
use crate::skin::space::{BAR, BUTTON, GAP, MARGIN, METER, S1, S2, S3, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, Tone, widget};
use crate::view::{ButtonView, ScrollView};

/// The page whose place the pens lie in.
// check-text: not player text, a page's id
const YARD: &str = "ranch";
/// The sheet's width.
const SHEET_W: i32 = 320;
/// A pen's height, and from one to the next.
const PEN_H: i32 = 94;
const PEN_STEP: i32 = 98;
/// A pen's words, at its left.
const WORDS_W: i32 = 122;
/// The most places a pen has, and how wide each is.
const PLACES: i32 = 6;
/// From the page's top to the strip, and to the pens.
const STRIP: i32 = 42;
const PENS: i32 = 96;
/// A line of the sheet.
const ROW: i32 = 20;

/// The pens' part of the page, in whole cells for the scroll bar.
fn list_of(page: &Region) -> Region {
    let (cw, ch) = page.cell;
    let r = page.cells;
    let side = MARGIN / cw;
    let sheet = (SHEET_W + GAP) / cw;
    let top = PENS / ch;
    Region::new(
        Rect::new(
            r.x + side,
            r.y + top,
            (r.w - 2 * side - sheet).max(0),
            (r.h - top).max(0),
        ),
        page.cell,
    )
}

/// The herd book's part of the page.
fn book_of(page: &Region) -> PxRect {
    let r = page.px();
    let top = STRIP + S1;
    Rect::new(r.x + MARGIN, r.y + top, r.w - 2 * MARGIN, r.h - top)
}

/// How many pens the page `page` shows, and how many there are; of the herd
/// book, its kinds.
pub fn rows(view: &PensView, page: &Region) -> (usize, usize) {
    if let Some(book) = &view.open {
        return (super::coats::shown(book_of(page), page), book.kinds.len());
    }
    let shown = list_of(page).px().h / PEN_STEP;
    (usize::try_from(shown.max(1)).unwrap_or(1), view.homes.len())
}

/// How `button` is pressed.
const fn press(button: &ButtonView) -> Press {
    match (button.enabled, button.lit) {
        (false, _) => Press::Off,
        (true, true) => Press::Main,
        (true, false) => Press::Quiet,
    }
}

/// Paints `view` in the page's region `page`.
pub fn paint(
    skin: &dyn Skin,
    view: &PensView,
    (scroll, side): (ScrollView, ScrollView),
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let px = page.px();
    let (x, right) = (px.x + MARGIN, px.x + px.w - MARGIN);
    let mut kit = Kit::new(skin, look, buf);
    kit.bench(px);
    let named = view.tabs.iter().map(|t| (t.label.as_str(), t.current));
    let tabs_end = kit.tabs(named, (x, px.y + S1), right);
    let w = kit.button_width(&view.book.label);
    let book = Rect::new(right - w, px.y + S1, w, TAB);
    let hit = (widget::RANCH, item::BOOK);
    kit.button(&view.book.label, book, Press::Quiet, hit);
    if let Some(open) = &view.open {
        let at = (book_of(page), page);
        super::coats::paint(skin, open, scroll, at, look, buf);
        return;
    }
    let left = right - SHEET_W - GAP;
    if let Some(then) = &view.then {
        // What goes on after the rounds, over their button: the line under it is
        // the products'.
        let line = Rect::new(tabs_end + S3, px.y + S1, left - tabs_end - S3, TAB);
        let y = kit.middle(Face::Note, line);
        let then = kit.fitted(Face::Note, then, line.w);
        kit.text_right(Face::Note, &then, left, y, Ink::Ochre);
    }
    strip(&mut kit, view, Rect::new(x, px.y + STRIP, left - x, 48));
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list_of(page), look, buf);
    let at = list.px();
    let shown = view.homes.iter().skip(scroll.first.into());
    let mut kit = Kit::new(skin, look, buf);
    for (n, home) in (0..i32::from(scroll.shown)).zip(shown) {
        let r = Rect::new(at.x, at.y + n * PEN_STEP, at.w, PEN_H);
        pen(&mut kit, home, r);
    }
    paint_sheet(skin, &view.sheet, side, page, look, buf);
}

/// The strip over `r`: what is ready and what the troughs take, and the two
/// buttons of a visit; the rounds' bar while they go on.
fn strip(kit: &mut Kit<'_>, view: &PensView, r: PxRect) {
    let mut right = r.x + r.w;
    for (button, id) in [(&view.fill, item::FILL), (&view.rounds, item::ROUNDS)] {
        let w = kit.button_width(&button.label);
        let at = Rect::new(right - w, r.y + (r.h - BUTTON) / 2, w, BUTTON);
        kit.button(&button.label, at, press(button), (widget::RANCH, id));
        right -= w + S2;
    }
    let ink = if view.ready.is_empty() {
        Ink::Dim
    } else {
        Ink::Parchment
    };
    let mut x = kit.text(Face::Body, &view.ready_text, r.x, r.y, ink) + S2;
    for thing in &view.ready {
        let w = kit.width(Face::Body, &thing.count);
        if x + 24 + w + S1 > right {
            // cut: the words before it count them all.
            break;
        }
        kit.icon(&thing.icon.id, false, Rect::new(x, r.y - 2, 24, 24));
        x = kit.text(Face::Body, &thing.count, x + 26, r.y, Ink::Tan) + S2;
    }
    if let Some((done, of)) = view.progress {
        let bar = Rect::new(r.x, r.y + r.h - BAR - 4, right - r.x, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
    } else {
        let ink = (Face::Note, Ink::Tan);
        let at = (r.x, r.y + 24);
        kit.need_line(view.hay.as_ref(), &view.fill_text, ink, at, right - r.x);
    }
}

/// A pen over `r`: its words, then its animals standing in the yard.
fn pen(kit: &mut Kit<'_>, home: &HomeView, r: PxRect) {
    kit.patch(r, Patch::Plain);
    if home.picked {
        kit.edge(r, Ink::Lit);
    }
    let x = r.x + S2 + S1;
    let w = WORDS_W - S2 - S2;
    let title = kit.fitted(Face::Action, &home.title, w);
    kit.text(Face::Action, &title, x, r.y + S2, Ink::Parchment);
    if let Some((goods, build)) = &home.build {
        next_pen(kit, home, (goods, build), r);
        return;
    }
    let count = kit.lines(Face::Note, &home.count, w);
    for (n, line) in (0..).zip(&count) {
        kit.text(Face::Note, line, x, r.y + 32 + n * 18, Ink::Tan);
    }
    if let Some(full) = home.trough {
        let bar = Rect::new(x, r.y + 54, w, METER);
        kit.bar(bar, full.into(), 1_000, Tone::Kept);
        let ink = if full == 0 { Ink::Dim } else { Ink::Tan };
        let fed = kit.fitted(Face::Note, &home.fed, w);
        kit.text(Face::Note, &fed, x, r.y + 68, ink);
    }
    kit.buf.hit(r, widget::RANCH, home.hit);
    let yard = Rect::new(r.x + WORDS_W, r.y + 4, r.w - WORDS_W - 4, r.h - 8);
    let hay = home.trough.is_some_and(|full| full > 0);
    ground(kit, yard, i32::try_from(home.hit).unwrap_or(0), hay);
    if home.locked {
        kit.padlock(yard.x + yard.w / 2 - 14, yard.y + yard.h / 2 - 18, 2);
    }
    let each = (yard.w - 8) / PLACES / 2 * 2;
    for ((n, hit), animal) in (0..).zip(home.first..).zip(&home.animals) {
        let place = Rect::new(yard.x + 4 + n * each, yard.y + 4, each, yard.h - 8);
        stand(kit, animal, place);
        kit.buf.hit(place, widget::RANCH, hit);
    }
}

/// Where the scene's first trough begins and ends, in its own pixels.
const TROUGH: (i32, i32) = (298, 340);

/// The yard's ground over `r`, a stretch of its own for the `n`th pen: one
/// with a trough where there is `hay`, else one without.
fn ground(kit: &mut Kit<'_>, r: PxRect, n: i32, hay: bool) {
    kit.fill(r, Ink::Hide);
    if let Some(scene) = kit.scene_of(YARD) {
        let all = PxRect::from(scene.rect);
        let (w, h) = ((r.w / 2).min(all.w), (r.h / 2).min(all.h));
        let (from, to) = if hay {
            (TROUGH.1 - w, TROUGH.0)
        } else {
            (0, TROUGH.0 - w)
        };
        let from = from.max(0);
        let spare = (to.min(all.w - w) - from).max(1);
        let at = all.x + from + (n * 67) % spare;
        let from = Rect::new(at, all.y + all.h - h, w, h);
        kit.picture(scene, from, Rect::new(r.x, r.y, w * 2, h * 2), r, false);
    }
    kit.window(r);
}

/// How large the sign of a sex is, on its plate.
const SIGN: (i32, i32) = (18, 20);

/// The sign of `sex` from `(x, y)`: a ring with a cross under it, or with an
/// arrow. With `hit` the pointer over it says it in words.
fn sign(kit: &mut Kit<'_>, sex: Sex, (x, y): (i32, i32), hit: bool) {
    let (ink, shape) = match sex {
        Sex::Female => (
            Ink::QlOrange,
            [
                ".xxx.", "x...x", "x...x", ".xxx.", "..x..", ".xxx.", "..x..",
            ],
        ),
        Sex::Male => (
            Ink::QlBlue,
            [
                "..xxx", "...xx", "..x.x", ".xx..", "x..x.", "x..x.", ".xx..",
            ],
        ),
    };
    let r = Rect::new(x, y, SIGN.0, SIGN.1);
    kit.sign(r, &shape, ink);
    if hit {
        kit.buf.hit(r, widget::RANCH, sex.item());
    }
}

/// An animal in its place `r`: itself, its name, how full its store is, and
/// the marks of what else is with it.
// check-text: not player text, icon ids
// check-text: not a data name, the view's words in the player's language
fn stand(kit: &mut Kit<'_>, animal: &AnimalChip, r: PxRect) {
    kit.animal(&animal.picture, &animal.icon.id, r);
    if let Some(sex) = animal.sex {
        // By its feet, clear of its head.
        sign(kit, sex, (r.x + 2, r.y + r.h - SIGN.1 - 2), false);
    }
    if animal.picked {
        // The others say theirs under the pointer: over all, names hide heads.
        let name = kit.fitted(Face::Note, &animal.name, r.w - 4);
        kit.text_on_scene(Face::Note, &name, r.x + 4, r.y - 2, Ink::Lit);
    }
    if animal.full > 0 {
        let h = (r.h - S3) / 2 * 2;
        let well = Rect::new(r.x + r.w - 6, r.y + r.h - h, 4, h);
        kit.fill(well, Ink::Shade);
        let full = h * i32::try_from(animal.full.min(1_000)).unwrap_or(0) / 1_000;
        let ink = if animal.full >= 1_000 {
            Ink::Ochre
        } else {
            Ink::Grow2
        };
        kit.fill(Rect::new(well.x, well.y + h - full, 4, full), ink);
    }
    let marks = [
        (animal.carrying, "ranch.carrying"),
        (animal.young, "ranch.young"),
        (animal.at_work, "ranch.harness"),
    ];
    let mut x = r.x + 2;
    if animal.kept {
        // As a locked thing in the bank.
        kit.padlock(x + 1, r.y + 2 + 16 * i32::from(animal.picked), 1);
        x += 18;
    }
    for (_, icon) in marks.iter().filter(|(on, _)| *on) {
        kit.icon(
            icon,
            false,
            Rect::new(x, r.y + 2 + 16 * i32::from(animal.picked), 16, 16),
        );
        x += 18;
    }
    if animal.picked {
        kit.edge(r, Ink::Lit);
    }
}

/// The next pen over `r`: what it takes of what there is, and its button.
// check-text: not a data name, the view's words in the player's language
fn next_pen(
    kit: &mut Kit<'_>,
    home: &HomeView,
    (goods, build): (&[NeedView], &ButtonView),
    r: PxRect,
) {
    let count = kit.lines(Face::Note, &home.count, WORDS_W - S3);
    for (n, line) in (0..).zip(&count) {
        kit.text(Face::Note, line, r.x + 12, r.y + 32 + n * 18, Ink::Danger);
    }
    let w = kit.button_width(&build.label);
    let at = Rect::new(r.x + r.w - w - S3, r.y + (r.h - BUTTON) / 2, w, BUTTON);
    let x = r.x + WORDS_W + S1;
    let count = i32::try_from(goods.len()).unwrap_or(1).max(1);
    let wide = (at.x - S2 - x) / count;
    for (n, need) in (0..).zip(goods) {
        let at = Rect::new(x + n * wide, r.y + 21, wide, 52);
        kit.need(need, 40, at, On::Leather);
    }
    kit.button(&build.label, at, press(build), (widget::RANCH, home.hit));
}

/// The label of a button of the sheet.
fn label(button: &SheetButton) -> Label<'_> {
    Label {
        words: &button.button.label,
        price: button.price,
        way: None,
    }
}

fn put(kit: &mut Kit<'_>, button: &SheetButton, at: PxRect) {
    put_as(kit, button, None, at);
}

/// `button` over `at`, written `way` if the others of its list are.
fn put_as(kit: &mut Kit<'_>, button: &SheetButton, way: Option<Way>, at: PxRect) {
    let how = if button.danger && button.button.enabled {
        Press::Danger
    } else {
        press(&button.button)
    };
    let label = Label {
        way,
        ..label(button)
    };
    kit.button(label, at, how, (widget::RANCH, button.hit));
}

/// The sheet's place in the page's region `page`.
fn sheet_of(page: &Region) -> PxRect {
    let px = page.px();
    let right = px.x + px.w - MARGIN;
    Rect::new(right - SHEET_W, px.y + STRIP, SHEET_W, px.h - STRIP - S2)
}

/// Where the parts of a sheet go, from its words' lengths.
struct Spots {
    /// The sheet's inside.
    inside: PxRect,
    /// The top of its numbers, its facts, its traits, its sentences and what it
    /// needs.
    tops: [i32; 5],
    /// Its buttons.
    buttons: Vec<PxRect>,
    /// What is left for its list, on whole cells for the scroll bar.
    list: Region,
}

/// How far the words under a picture's side go in from the sheet's left.
const BESIDE: i32 = 114;

/// The places of `sheet`'s parts on the page `page`.
// check-text: not a data name, the view's words in the player's language
fn spots(m: Measure<'_>, sheet: &PenSheet, page: &Region) -> Spots {
    let r = sheet_of(page);
    let inside = Rect::new(r.x + S3, r.y + 12, r.w - 2 * S3, r.h - 22);
    let (w, count) = (inside.w, |n: usize| i32::try_from(n).unwrap_or(0));
    let mut y = inside.y;
    y += if sheet.picture.is_empty() {
        36 + m.tall(Face::Note, &sheet.sub, w).min(SUB)
    } else {
        88
    };
    let genes = y;
    if !sheet.genes.is_empty() {
        y += count(sheet.genes.len()) * (ROW + 2) + S1;
    }
    let facts = y;
    y += count(sheet.facts.len()) * ROW + S1;
    let traits = y;
    for one in &sheet.traits {
        let name = m.width(Face::Note, &one.name) + S2;
        y += m.tall(Face::Note, &one.about, w - name);
    }
    let lines = y;
    for line in &sheet.lines {
        y += m.tall(Face::Note, line, w) + S1;
    }
    let needs = y;
    if !sheet.needs.is_empty() {
        y += count(sheet.needs.len()) * NEED + S1;
    }
    let labels: Vec<Label<'_>> = sheet.buttons.iter().map(label).collect();
    let (row, tall) = m.row(&labels, (w, BUTTON));
    let top = inside.y + inside.h - tall;
    let place = |at: PxRect| Rect::new(inside.x + at.x, top + at.y, at.w, at.h);
    let (cw, ch) = page.cell;
    let (from, to) = ((y + ch - 1) / ch, (top - S1) / ch);
    let cells = Rect::new(inside.x / cw, from, w / cw, (to - from).max(0));
    Spots {
        inside,
        tops: [genes, facts, traits, lines, needs],
        buttons: row.into_iter().map(place).collect(),
        list: Region::new(cells, page.cell),
    }
}

/// A row of what a sheet needs, with what parts it from the next.
const NEED: i32 = 20;

/// The tallest a sheet's words under its name are.
const SUB: i32 = 72;

/// The sheet: who or what it is, its numbers, what to know, a list and its
/// buttons.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(
    skin: &dyn Skin,
    sheet: &PenSheet,
    scroll: ScrollView,
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    kit.vellum(sheet_of(page), false);
    let spots = spots(kit.measure(), sheet, page);
    let (x, w) = (spots.inside.x, spots.inside.w);
    let y = spots.inside.y;
    let mut words = (x, w);
    if !sheet.picture.is_empty() {
        let at = Rect::new(x, y, 104, 80);
        ground(&mut kit, at, 3, false);
        let within = Rect::new(at.x + 4, at.y + 4, 96, 72);
        kit.animal(&sheet.picture, &sheet.icon.id, within);
        kit.book(sheet.icon.book, at);
        words = (x + BESIDE, w - BESIDE);
    }
    let beside = sheet.sex.map_or(0, |_| SIGN.0 + S2);
    let title = kit.fitted(Face::Name, &sheet.title, words.1 - beside);
    let end = kit.text(Face::Name, &title, words.0, y, Ink::Script);
    if let Some(sex) = sheet.sex {
        let line = kit.line_height(Face::Name);
        sign(&mut kit, sex, (end + S2, y + (line - SIGN.1) / 2), true);
    }
    let sub = Rect::new(words.0, y + 30, words.1, SUB);
    kit.text_wrapped(Face::Note, &sheet.sub, sub, Ink::ScriptDim);
    for (button, at) in sheet.buttons.iter().zip(&spots.buttons) {
        put(&mut kit, button, *at);
    }
    let [mut y, facts, traits, lines, needs] = spots.tops;
    if !sheet.genes.is_empty() {
        let all = i32::try_from(sheet.genes.len()).unwrap_or(0) * (ROW + 2);
        kit.buf
            .hit(Rect::new(x, y, w, all), widget::RANCH, item::GENES);
    }
    for gene in &sheet.genes {
        gene_line(&mut kit, gene, Rect::new(x, y, w, ROW + 2));
        y += ROW + 2;
    }
    let mut y = facts;
    for fact in &sheet.facts {
        let line = Rect::new(x, y, w, ROW);
        kit.fact(&fact.label, &fact.value, line, Ink::Script);
        y += ROW;
    }
    let mut y = traits;
    let foot = spots.list.px().y + spots.list.px().h;
    for one in &sheet.traits {
        let ink = if one.fault {
            Ink::ScriptDanger
        } else {
            Ink::Script
        };
        let name = kit.text(Face::Note, &one.name, x, y, ink) + S2;
        let about = Rect::new(name, y, x + w - name, (foot - y).max(0));
        y += kit.text_wrapped(Face::Note, &one.about, about, Ink::ScriptDim);
    }
    let mut y = lines;
    for line in &sheet.lines {
        let at = Rect::new(x, y, w, (foot - y).max(0));
        y += kit.text_wrapped(Face::Note, line, at, Ink::Script) + S1;
    }
    let mut y = needs;
    for need in &sheet.needs {
        kit.need_row(need, Rect::new(x, y, w, NEED), On::Vellum);
        y += NEED;
    }
    list(skin, &sheet.rows, scroll, &spots.list, look, buf);
}

/// The room of a number's label, before its bar.
const GENE_LABEL: i32 = 102;

/// One of an animal's numbers over `line`, its limit marked on its bar.
fn gene_line(kit: &mut Kit<'_>, gene: &GeneView, line: PxRect) {
    let at = kit.middle(Face::Note, line);
    kit.text(Face::Note, &gene.label, line.x, at, Ink::ScriptDim);
    let bar = Rect::new(
        line.x + GENE_LABEL,
        line.y + 5,
        line.w - GENE_LABEL - 34,
        METER,
    );
    kit.bar(bar, gene.value.into(), 100, Tone::Kept);
    if gene.limit > 0 {
        let mark = bar.x + bar.w * i32::from(gene.limit) / 100 / 2 * 2;
        kit.fill(Rect::new(mark - 2, line.y + 2, 2, METER + 6), Ink::Script);
    }
    let at = kit.middle(Face::Body, line);
    let value = gene.value.to_string();
    kit.text_right(Face::Body, &value, line.x + line.w, at, Ink::Script);
}

/// How the rows of the sheet's list are laid out.
struct Rows {
    /// Whether their notes show: not where there is too little room for it all
    /// and the buttons say enough.
    notes: bool,
    /// How the buttons side by side are written, and how tall they are.
    way: Option<Way>,
    button: i32,
    /// How tall each row is, with what parts it from the next.
    heights: Vec<i32>,
}

/// A row's picture, and from it to its words.
const ICON: (i32, i32) = (32, 38);
/// How tall a row's button is with its label in one line.
const LOW: i32 = 28;
/// The most a row's one button takes.
const ONE: i32 = 120;
/// A line of a row's notes.
const NOTE: i32 = 18;

/// How `rows` go in the list's `room`, `w` wide and `h` tall.
fn rows_of(m: Measure<'_>, rows: &[RowView], (w, h): (i32, i32)) -> Rows {
    let layout = |notes: bool, w: i32| {
        // Two to a row, all written alike, or each on a line of its own.
        let pairs = rows.iter().filter(|r| r.buttons.len() > 1);
        let labels: Vec<Label<'_>> = pairs.flat_map(|r| &r.buttons).map(label).collect();
        let way = m.same_way(&labels, ((w - ICON.1 - S1) / 2, LOW));
        let button = way.map_or(LOW + S3, |way| way.tall(LOW));
        let high = |row: &RowView| {
            let lines = i32::try_from(row.notes.len()).unwrap_or(0) * NOTE;
            S1 + match row.buttons.len() {
                2.. => button.max(ICON.0) + if notes { lines } else { 0 },
                _ => (LOW + lines).max(ICON.0),
            }
        };
        Rows {
            notes,
            way,
            button,
            heights: rows.iter().map(high).collect(),
        }
    };
    let fits = |r: &Rows| r.heights.iter().sum::<i32>() <= h;
    let whole = layout(true, w);
    if fits(&whole) {
        return whole;
    }
    let short = layout(false, w);
    if fits(&short) {
        return short;
    }
    layout(true, w - BAR_COLS * 8)
}

/// The window on the sheet's list of the page `page` from row `at`, and the
/// sheet's place.
pub fn side(
    view: &PensView,
    at: u16,
    page: &Region,
    m: Measure<'_>,
) -> (ScrollView, Option<PxRect>) {
    if view.open.is_some() {
        return (ScrollView::default(), None);
    }
    let room = spots(m, &view.sheet, page).list.px();
    let rows = rows_of(m, &view.sheet.rows, (room.w, room.h));
    let window = super::scroll::uneven(at, &rows.heights, room.h);
    (window, Some(sheet_of(page)))
}

/// The sheet's list in `room`: as many rows as fit, with a scroll bar for the
/// others.
fn list(
    skin: &dyn Skin,
    rows: &[RowView],
    scroll: ScrollView,
    room: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if rows.is_empty() {
        return;
    }
    let whole = room.px();
    let r = super::scroll::paint(skin, Bar::Side, scroll, room, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    let how = rows_of(kit.measure(), rows, (whole.w, whole.h));
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    let mut y = r.y;
    // cut: it scrolls.
    let seen = rows.iter().zip(&how.heights).skip(first).take(shown);
    for (row, tall) in seen {
        let icon = Rect::new(r.x, y, ICON.0, ICON.0);
        kit.icon(&row.icon.id, false, icon);
        kit.book(row.icon.book, icon);
        let (x, w) = (r.x + ICON.1, r.w - ICON.1);
        let mut at = y;
        if let [one, two] = row.buttons.as_slice() {
            let half = (w - S1) / 2;
            for (n, button) in (0..).zip([one, two]) {
                let at = Rect::new(x + n * (half + S1), y, half, how.button);
                put_as(&mut kit, button, how.way, at);
            }
            at += how.button.max(ICON.0);
        } else {
            let mut room = w;
            for button in &row.buttons {
                let wide = (kit.button_width(label(button)) - S2).min(ONE);
                put(&mut kit, button, Rect::new(x + w - wide, y, wide, LOW));
                room -= wide + S2;
            }
            room -= row.sex.map_or(0, |_| SIGN.0 + S1);
            let title = kit.fitted(Face::Action, &row.title, room);
            let end = kit.text(Face::Action, &title, x, y, Ink::Script);
            if let Some(sex) = row.sex {
                let line = kit.line_height(Face::Action);
                sign(&mut kit, sex, (end + S1, y + (line - SIGN.1) / 2), true);
            }
            at += LOW;
        }
        if how.notes || row.buttons.len() < 2 {
            for note in &row.notes {
                let note = kit.fitted(Face::Note, note, w);
                kit.text(Face::Note, &note, x, at, Ink::ScriptDim);
                at += NOTE;
            }
        }
        y += tall;
    }
}
