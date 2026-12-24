//! The ranch's painter (ticket 0355): under the tabs a strip with what is
//! ready and its two buttons; at the left a patch for each pen, its trough
//! and its animals standing in the yard; at the right, on vellum, the sheet
//! of what is picked. Everything pressed is a `RANCH` hit
//! (`pages::ranch::item`), the animals' over their pen's.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::ranch::{AnimalChip, HomeView, PenSheet, PensView, RowView, SheetButton, item};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, BUTTON, GAP, MARGIN, METER, S1, S2, S3, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, widget};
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

/// How many pens the page `page` shows, and how many there are.
pub fn rows(view: &PensView, page: &Region) -> (usize, usize) {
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
    scroll: ScrollView,
    page: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let px = page.px();
    let (x, right) = (px.x + MARGIN, px.x + px.w - MARGIN);
    let mut kit = Kit::new(skin, look, buf);
    kit.bench(px);
    let named = view.tabs.iter().map(|t| (t.label.as_str(), t.current));
    kit.tabs(named, (x, px.y + S1), right);
    let w = kit.button_width(&view.book.label);
    let book = Rect::new(right - w, px.y + S1, w, TAB);
    let hit = (widget::RANCH, item::BOOK);
    kit.button(&view.book.label, book, Press::Quiet, hit);
    let left = right - SHEET_W - GAP;
    strip(&mut kit, view, Rect::new(x, px.y + STRIP, left - x, 48));
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list_of(page), look, buf);
    let at = list.px();
    let shown = view.homes.iter().skip(scroll.first.into());
    let mut kit = Kit::new(skin, look, buf);
    for (n, home) in (0..i32::from(scroll.shown)).zip(shown) {
        let r = Rect::new(at.x, at.y + n * PEN_STEP, at.w, PEN_H);
        pen(&mut kit, home, r);
    }
    let top = px.y + STRIP;
    let sheet = Rect::new(right - SHEET_W, top, SHEET_W, px.h - STRIP - S2);
    paint_sheet(&mut kit, &view.sheet, sheet);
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
            break;
        }
        kit.icon(&thing.icon.id, false, Rect::new(x, r.y - 2, 24, 24));
        x = kit.text(Face::Body, &thing.count, x + 26, r.y, Ink::Tan) + S2;
    }
    if let Some((done, of)) = view.progress {
        let bar = Rect::new(r.x, r.y + r.h - BAR - 4, right - r.x, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
    } else {
        let words = kit.fitted(Face::Note, &view.fill_text, right - r.x);
        kit.text(Face::Note, &words, r.x, r.y + 24, Ink::Tan);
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

/// An animal in its place `r`: itself, its name, how full its store is, and
/// the marks of what else is with it.
// check-text: not player text, icon ids
// check-text: not a data name, the view's words in the player's language
fn stand(kit: &mut Kit<'_>, animal: &AnimalChip, r: PxRect) {
    kit.animal(&animal.picture, &animal.icon.id, r);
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
        (animal.kept, "ranch.keep"),
        (animal.at_work, "ranch.harness"),
    ];
    let mut x = r.x + 2;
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
    (goods, build): (&[crate::view::StackChip], &ButtonView),
    r: PxRect,
) {
    let count = kit.lines(Face::Note, &home.count, WORDS_W - S3);
    for (n, line) in (0..).zip(&count) {
        kit.text(Face::Note, line, r.x + 12, r.y + 32 + n * 18, Ink::Danger);
    }
    let mut x = r.x + WORDS_W + S1;
    for thing in goods {
        kit.item(
            &thing.icon.id,
            false,
            Rect::new(x, r.y + 27, 40, 40),
            Rim::Common,
        );
        let name = kit.text(Face::Note, &thing.name, x + 46, r.y + 28, Ink::Tan);
        let count = kit.text(Face::Body, &thing.count, x + 46, r.y + 46, Ink::Parchment);
        x = name.max(count) + S3;
    }
    let w = kit.button_width(&build.label);
    let at = Rect::new(r.x + r.w - w - S3, r.y + (r.h - BUTTON) / 2, w, BUTTON);
    kit.button(&build.label, at, press(build), (widget::RANCH, home.hit));
}

/// The rows of buttons at the foot of `r`: says where they begin.
fn foot(kit: &mut Kit<'_>, buttons: &[SheetButton], r: PxRect) -> i32 {
    let mut lines: Vec<Vec<(&SheetButton, i32)>> = Vec::new();
    let mut room = 0;
    for button in buttons {
        let w = (kit.button_width(&button.button.label) - S2).min(r.w);
        if lines.is_empty() || w > room {
            lines.push(Vec::new());
            room = r.w;
        }
        room -= w + S2;
        if let Some(line) = lines.last_mut() {
            line.push((button, w));
        }
    }
    let count = i32::try_from(lines.len()).unwrap_or(0);
    let top = r.y + r.h - count * (BUTTON + S1);
    for (n, line) in (0..).zip(&lines) {
        let mut x = r.x;
        for (button, w) in line {
            let at = Rect::new(x, top + n * (BUTTON + S1), *w, BUTTON);
            put(kit, button, at);
            x += w + S2;
        }
    }
    top
}

fn put(kit: &mut Kit<'_>, button: &SheetButton, at: PxRect) {
    let how = if button.danger && button.button.enabled {
        Press::Danger
    } else {
        press(&button.button)
    };
    let hit = (widget::RANCH, button.hit);
    let Some(price) = button.price else {
        kit.button(&button.button.label, at, how, hit);
        return;
    };
    kit.button("", at, how, hit);
    let face = Face::Action;
    let wide = kit.width(face, &button.button.label) + S2 + kit.coins_width(Face::Body, price);
    let ink = if button.button.enabled {
        Ink::Parchment
    } else {
        Ink::Dim
    };
    let (x, y) = (at.x + (at.w - wide) / 2, kit.middle(face, at) - 1);
    let end = kit.text(face, &button.button.label, x, y, ink);
    let y = kit.middle(Face::Body, at) - 1;
    kit.coins(Face::Body, price, (end + S2, y), ink);
}

/// The sheet over `r`: who or what it is, its numbers, what to know, a list
/// and its buttons.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(kit: &mut Kit<'_>, sheet: &PenSheet, r: PxRect) {
    kit.vellum(r, false);
    let inside = Rect::new(r.x + S3, r.y + 12, r.w - 2 * S3, r.h - 22);
    let (x, w) = (inside.x, inside.w);
    let mut y = inside.y;
    let mut words = (x, w);
    if !sheet.picture.is_empty() {
        let at = Rect::new(x, y, 104, 80);
        ground(kit, at, 3, false);
        let within = Rect::new(at.x + 4, at.y + 4, 96, 72);
        kit.animal(&sheet.picture, &sheet.icon.id, within);
        words = (x + 114, w - 114);
    }
    let title = kit.fitted(Face::Name, &sheet.title, words.1);
    kit.text(Face::Name, &title, words.0, y, Ink::Script);
    let sub = Rect::new(words.0, y + 30, words.1, 60);
    let tall = kit.text_wrapped(Face::Note, &sheet.sub, sub, Ink::ScriptDim);
    y += if sheet.picture.is_empty() {
        36 + tall
    } else {
        88
    };
    let end = foot(kit, &sheet.buttons, inside);
    for gene in &sheet.genes {
        let line = Rect::new(x, y, w, ROW + 2);
        let at = kit.middle(Face::Note, line);
        kit.text(Face::Note, &gene.label, x, at, Ink::ScriptDim);
        let bar = Rect::new(x + 74, y + 5, w - 74 - 34, METER);
        kit.bar(bar, gene.value.into(), 100, Tone::Kept);
        if gene.limit > 0 {
            let mark = bar.x + bar.w * i32::from(gene.limit) / 100 / 2 * 2;
            kit.fill(Rect::new(mark - 2, y + 2, 2, METER + 6), Ink::Script);
        }
        let at = kit.middle(Face::Body, line);
        kit.text_right(Face::Body, &gene.value.to_string(), x + w, at, Ink::Script);
        y += ROW + 2;
    }
    if !sheet.genes.is_empty() {
        y += S1;
    }
    for fact in &sheet.facts {
        kit.fact(
            &fact.label,
            &fact.value,
            Rect::new(x, y, w, ROW),
            Ink::Script,
        );
        y += ROW;
    }
    y += S1;
    for one in &sheet.traits {
        let ink = if one.fault {
            Ink::ScriptDanger
        } else {
            Ink::Script
        };
        let name = kit.text(Face::Note, &one.name, x, y, ink) + S2;
        let about = Rect::new(name, y, x + w - name, (end - y).max(0));
        y += kit.text_wrapped(Face::Note, &one.about, about, Ink::ScriptDim);
    }
    for line in &sheet.lines {
        let at = Rect::new(x, y, w, (end - y).max(0));
        y += kit.text_wrapped(Face::Note, line, at, Ink::Script) + S1;
    }
    list(kit, &sheet.rows, Rect::new(x, y, w, end - y));
}

/// The sheet's list over `r`: with too little room for it all, its notes are
/// left out where the buttons say enough.
fn list(kit: &mut Kit<'_>, rows: &[RowView], r: PxRect) {
    let high = |row: &RowView, notes: bool| {
        let lines = i32::try_from(row.notes.len()).unwrap_or(0);
        match row.buttons.len() {
            2.. => 32 + if notes { lines * 18 } else { 0 },
            _ => 24 + lines * 18,
        }
    };
    let all: i32 = rows.iter().map(|row| high(row, true) + S1).sum();
    let notes = all <= r.h;
    let mut y = r.y;
    for row in rows {
        let tall = high(row, notes);
        if y + tall > r.y + r.h {
            break;
        }
        kit.icon(&row.icon.id, false, Rect::new(r.x, y - 2, 32, 32));
        let x = r.x + 38;
        let w = r.w - 38;
        let mut at = y;
        if let [one, two] = row.buttons.as_slice() {
            let half = (w - S1) / 2;
            put(kit, one, Rect::new(x, y, half, 28));
            put(kit, two, Rect::new(x + half + S1, y, half, 28));
            at += 30;
        } else {
            let mut room = w;
            for button in &row.buttons {
                let wide = (kit.button_width(&button.button.label) - S2).min(120);
                put(kit, button, Rect::new(x + w - wide, y, wide, 28));
                room -= wide + S2;
            }
            let title = kit.fitted(Face::Action, &row.title, room);
            kit.text(Face::Action, &title, x, y, Ink::Script);
            at += 24;
        }
        if notes || row.buttons.len() < 2 {
            for note in &row.notes {
                let note = kit.fitted(Face::Note, note, w);
                kit.text(Face::Note, &note, x, at, Ink::ScriptDim);
                at += 18;
            }
        }
        y += tall + S1;
    }
}
