//! The Gear page's painter (ticket 0322): the character between two columns
//! of slots, the things owned for the slot picked, best first, and a hung sheet
//! of what all that is worn comes to.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::character::HOME;
use super::combat::YOU_ICON;
use crate::pages::gear::{GearView, LEFT, OptionRow, SlotRow, TAKE_OFF};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::kit::Press;
use crate::skin::space::{BUTTON, GAP, LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Portrait, Rim, Skin, widget};
use crate::view::ScrollView;

/// A slot's tray, and from one to the next at most.
const TRAY: i32 = 64;
const STEP: i32 = 96;
/// The character's tray.
const FIGURE: i32 = 168;
/// The sheet's width.
const SHEET_W: i32 = 288;
/// A thing's row, and its tray.
const ROW: i32 = 88;
const ROW_TRAY: i32 = 56;

/// The page's parts: the slots with the character, the list, the sheet.
struct Parts {
    slots: PxRect,
    list: PxRect,
    sheet: PxRect,
}

impl Parts {
    fn of(r: PxRect) -> Parts {
        let slots_w = 2 * TRAY + FIGURE + 2 * GAP;
        let slots = Rect::new(r.x + S1, r.y, slots_w, r.h);
        let sheet = Rect::new(r.x + r.w - SHEET_W, r.y, SHEET_W, r.h - S2);
        let x = slots.x + slots_w + PAD;
        Parts {
            slots,
            list: Rect::new(x, r.y, sheet.x - GAP - x, r.h),
            sheet,
        }
    }

    /// The part of the list its rows take, under its heading.
    fn rows(&self) -> PxRect {
        let l = self.list;
        Rect::new(l.x, l.y + HEAD, l.w, l.h - HEAD)
    }
}

/// What the list's heading takes: the slot's name and Take off.
const HEAD: i32 = BUTTON + S3;

/// How many of `view`'s things the page's inside `body` shows, and how many
/// there are.
pub fn rows(view: &GearView, body: &Region) -> (usize, usize) {
    let h = Parts::of(body.px()).rows().h;
    (usize::try_from(h / ROW).unwrap_or(0), view.options.len())
}

/// Paints `view` in `body` (the page's inside), its things scrolled by
/// `scroll`.
pub fn paint(
    skin: &dyn Skin,
    view: &GearView,
    scroll: ScrollView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let parts = Parts::of(body.px());
    let (cw, ch) = body.cell;
    let r = parts.rows();
    // The bar goes by whole cells.
    let cells = Rect::new(r.x / cw, (r.y + ch - 1) / ch, r.w / cw, r.h / ch);
    let list = super::scroll::paint(
        skin,
        Bar::Page,
        scroll,
        &Region::new(cells, body.cell),
        look,
        buf,
    );
    let wide = list.px().w;
    let mut kit = Kit::new(skin, look, buf);
    doll(&mut kit, view, parts.slots);
    let head = Rect::new(parts.list.x, parts.list.y, parts.list.w, BUTTON);
    let y = kit.middle(Face::Head, head);
    kit.text(Face::Head, &view.title, head.x, y, Ink::Copper);
    if view.take_off.enabled {
        let w = kit.button_width(&view.take_off.label);
        let at = Rect::new(head.x + head.w - w, head.y, w, BUTTON);
        let on = (widget::BUTTON, TAKE_OFF);
        kit.button(&view.take_off.label, at, Press::Quiet, on);
    }
    if view.options.is_empty() {
        kit.text_wrapped(Face::Note, &view.empty, r, Ink::Dim);
    }
    let first = usize::from(scroll.first);
    let shown = view.options.iter().enumerate().skip(first);
    // cut: it scrolls.
    for (at, (n, option)) in (0..).zip(shown.take(usize::from(scroll.shown))) {
        let row = Rect::new(r.x, r.y + at * ROW, wide, ROW - S1);
        thing(&mut kit, option, row);
        if option.worn.is_none() {
            let item = u32::try_from(n).unwrap_or(u32::MAX);
            kit.buf.hit(row, widget::RECIPE, item);
        }
        kit.book(option.icon.book, thing_tray(row));
    }
    sums(&mut kit, view, parts.sheet);
}

/// The character in `r`, its slots down both sides of it.
fn doll(kit: &mut Kit<'_>, view: &GearView, r: PxRect) {
    let step = (r.h / 6).min(STEP);
    for slot in &view.slots {
        let place = usize::from(slot.place);
        let (x, row) = match place.checked_sub(LEFT) {
            None => (r.x, place),
            Some(row) => (r.x + r.w - TRAY, row),
        };
        let y = r.y + i32::try_from(row).unwrap_or(0) * step;
        slot_tray(kit, slot, Rect::new(x, y, TRAY, TRAY));
    }
    let tray = Rect::new(r.x + TRAY + GAP, r.y + S2, FIGURE, FIGURE);
    kit.tray(tray, Rim::Common);
    kit.portrait(
        Portrait {
            id: &view.figure,
            icon: YOU_ICON,
            place: HOME,
            ..Portrait::default()
        },
        tray,
    );
    // The thing in the picked slot, by name, under the character.
    let Some((slot, (name, ql, band))) = view
        .slots
        .iter()
        .find(|s| s.picked)
        .and_then(|s| Some((s, s.worn.as_ref()?)))
    else {
        return;
    };
    let mut y = tray.y + tray.h + S2;
    for line in kit.some_lines(Face::Name, name, FIGURE, 3) {
        kit.text_center(Face::Name, &line, tray, y, Ink::Parchment);
        y += kit.line_height(Face::Name);
    }
    let x = tray.x + (tray.w - kit.width(Face::Body, ql) - 22) / 2;
    kit.quality_in(Face::Body, *band, ql, (x, y), Ink::Tan);
    y += LINE + S1;
    if let Some(note) = view.note.as_ref().filter(|_| slot.unused) {
        let at = Rect::new(tray.x, y, tray.w, 4 * LINE);
        kit.text_wrapped(Face::Note, note, at, Ink::Tan);
    }
}

/// `slot` over `at`, its name under it.
// check-text: not a data name, the view's words in the player's language
fn slot_tray(kit: &mut Kit<'_>, slot: &SlotRow, at: PxRect) {
    let rim = match (slot.picked, &slot.worn) {
        (true, _) => Rim::Picked,
        (false, Some(_)) => Rim::Common,
        (false, None) => Rim::Empty,
    };
    kit.tray(at, rim);
    let inside = Rect::new(at.x + 8, at.y + 8, 48, 48);
    kit.icon(&slot.icon.id, slot.unused, inside);
    let ink = if slot.picked { Ink::Lit } else { Ink::Tan };
    let label = Rect::new(at.x - S2, at.y, at.w + 2 * S2, at.h);
    kit.text_center(Face::Note, &slot.name, label, at.y + at.h, ink);
    kit.buf.hit(at, widget::SLOT, slot.place.into());
    kit.book(slot.icon.book, at);
}

/// The tray of a thing owned for the slot in its row `r`.
const fn thing_tray(r: PxRect) -> PxRect {
    Rect::new(r.x + S2, r.y + (r.h - ROW_TRAY) / 2, ROW_TRAY, ROW_TRAY)
}

/// A thing owned for the slot, over `r`.
// check-text: not a data name, the view's words in the player's language
fn thing(kit: &mut Kit<'_>, option: &OptionRow, r: PxRect) {
    if option.worn.is_some() {
        kit.tag(r, true);
    } else {
        kit.patch(r, Patch::Rest);
    }
    let tray = thing_tray(r);
    kit.item(&option.icon.id, false, tray, Rim::Common);
    let (x, right) = (tray.x + tray.w + S3, r.x + r.w - S3);
    let y = r.y + S2;
    // A long name in the smaller letters.
    let faces = [Face::Name, Face::Body, Face::Note];
    let (face, name) = kit.fitted_in(&faces, &option.name, right - x);
    kit.text(face, &name, x, y, Ink::Parchment);
    let line = kit.line_height(Face::Name);
    let does = kit.fitted(Face::Note, &option.does, right - x);
    kit.text(Face::Note, &does, x, y + line, Ink::Tan);
    // Its quality at the end of the last line.
    let below = y + line + kit.line_height(Face::Note);
    let end = right - kit.width(Face::Body, &option.ql) - 22;
    kit.quality_in(
        Face::Body,
        option.band,
        &option.ql,
        (end, below - 2),
        Ink::Parchment,
    );
    let last = option.worn.as_ref().or(option.change.as_ref());
    if let Some(last) = last {
        let mut x = x;
        if option.worn.is_some() {
            kit.in_use(Rect::new(x, below + 1, 16, 16));
            x += 16 + S2;
        }
        let last = kit.fitted(Face::Note, last, end - S2 - x);
        kit.text(Face::Note, &last, x, below, Ink::Ochre);
    }
}

/// What all that is worn comes to, on its sheet over `r`.
fn sums(kit: &mut Kit<'_>, view: &GearView, r: PxRect) {
    kit.vellum(r, true);
    let (x, w) = (r.x + PAD, r.w - 2 * PAD);
    let mut y = r.y + PAD + S2;
    let lines: usize = view.sums.iter().map(|(_, facts)| facts.len()).sum();
    let heads = i32::try_from(view.sums.len()).unwrap_or(1) * (LINE + S2);
    let lines = i32::try_from(lines).unwrap_or(1).max(1);
    let step = ((r.h - 2 * PAD - S2 - heads) / lines).min(LINE);
    if view.sums.is_empty() {
        let at = Rect::new(x, y, w, r.h);
        kit.text_wrapped(Face::Note, &view.nothing, at, Ink::ScriptDim);
    }
    for (title, facts) in &view.sums {
        kit.text(Face::Note, title, x, y, Ink::ScriptCoin);
        y += LINE;
        for fact in facts {
            let at = Rect::new(x, y, w, step);
            kit.fact(&fact.label, &fact.value, at, Ink::Script);
            y += step;
        }
        y += S2;
    }
}
