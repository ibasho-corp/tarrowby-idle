//! The Discover tab's painter (ticket 0413, `docs/design/look.md`): down the
//! left the ingredients held in trays (`SLOT` hits), those in a slot lit,
//! what the hint asks for with a line of light round it, what leads nowhere
//! dim; at the right a sheet of vellum with what to cook in, the six slots,
//! the dish they come to and that in words; under it a patch of leather to
//! cook it on. All but the trays are `BUTTON` hits
//! ([`crate::pages::kitchen::item`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row_by_search, tip};
use super::live;
use super::scroll::height;
use super::workbench::LIST_COLS;
use crate::pages::kitchen::{COLS, IngredientView, KitchenView, Outcome, VesselView, item};
use crate::pages::search::SEARCH_W;
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, GAP, LINE, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};
use crate::view::ScrollView;

/// The rows of cells over the trays, for their heading.
const HEAD_ROWS: i32 = 2;
/// The rows of cells a row of trays takes.
const TRAY_ROWS: i32 = 4;
/// A tray, and from one to the next.
const TRAY: (i32, i32) = (60, 64);
/// A slot, and from one to the next: room for the longest word of an ingredient's name.
const SLOT: (i32, i32) = (60, 96);
/// The dish's tray, its foot level with the slots', over the last one's name.
const DISH: i32 = 72;
/// Something to cook in.
const VESSEL_H: i32 = 44;
/// The sheet's height.
const SHEET: i32 = 304;
/// A line of a slot's name.
const NAME: i32 = 15;
/// The buttons.
const PRESS: (i32, i32) = (148, 44);
/// The one beside the first.
const OTHER_W: i32 = 124;
/// What a dish not known looks like.
// check-text: not player text, a mark
const UNKNOWN: &str = "?";

/// How many rows of trays the page's inside `region` shows at once, and how
/// many there are.
pub fn rows(view: &KitchenView, region: &Region) -> (usize, usize) {
    let over = usize::try_from(TAB_ROWS + HEAD_ROWS).unwrap_or(0);
    let each = usize::try_from(TRAY_ROWS).unwrap_or(1);
    (height(region).saturating_sub(over) / each, view.rows())
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &KitchenView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row_by_search(skin, &view.tabs, region, look, buf);
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let halves = parts
        .get(1)
        .map(|under| under.split_cols(&[Size::Cells(LIST_COLS), Size::Cells(1), Size::Fill]));
    let Some([left, _, right]) = halves.as_deref() else {
        return;
    };
    let mut kit = Kit::new(skin, look, buf);
    let r = region.px();
    let words = (
        view.search.as_str(),
        view.searching,
        view.search_clear.as_deref(),
    );
    let at = Rect::new(r.x + r.w - SEARCH_W, r.y - 6, SEARCH_W, TAB);
    super::bank::search(&mut kit, words, at, item::SEARCH);
    paint_trays(skin, view, scroll, left, look, buf);
    let r = right.px();
    let sheet = Rect::new(r.x, r.y + 2, r.w, SHEET);
    let top = sheet.y + sheet.h + GAP;
    let foot = Rect::new(r.x, top, r.w, r.y + r.h - top);
    paint_foot(skin, view, foot, look, buf);
    paint_sheet(&mut Kit::new(skin, look, buf), view, sheet, look);
}

/// The ingredients in `list`, scrolled by `scroll`, under their heading.
fn paint_trays(
    skin: &dyn Skin,
    view: &KitchenView,
    scroll: ScrollView,
    list: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = list.px();
    let mut kit = Kit::new(skin, look, buf);
    kit.section(&view.have, r.x + S2, r.y + S1, r.x + r.w - S2);
    if let Some(empty) = &view.empty {
        let at = Rect::new(r.x, r.y + 160, r.w, S4);
        kit.text_center(Face::Action, empty, at, at.y, Ink::Tan);
        return;
    }
    let c = list.cells;
    let grid = Rect::new(c.x, c.y + HEAD_ROWS, c.w, c.h - HEAD_ROWS);
    let grid = Region::new(grid, list.cell);
    super::scroll::paint(skin, Bar::Page, scroll, &grid, look, buf);
    let g = grid.px();
    let mut kit = Kit::new(skin, look, buf);
    let first = usize::from(scroll.first) * COLS;
    let shown = usize::from(scroll.shown) * COLS;
    // cut: it scrolls.
    let trays = view.trays.iter().enumerate().skip(first).take(shown);
    for (n, tray) in trays {
        let place = |n: usize| i32::try_from(n).unwrap_or(0) * TRAY.1;
        let (col, row) = ((n - first) % COLS, (n - first) / COLS);
        let at = Rect::new(g.x + S1 + place(col), g.y + place(row), TRAY.0, TRAY.0);
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        paint_tray(&mut kit, tray, at);
        kit.buf.hit(at, widget::SLOT, item);
    }
}

/// One ingredient over `at`.
fn paint_tray(kit: &mut Kit<'_>, tray: &IngredientView, at: PxRect) {
    let rim = match (tray.used, tray.dead) {
        (true, _) => Rim::Picked,
        (false, true) => Rim::Empty,
        (false, false) => Rim::Common,
    };
    kit.item(&tray.icon.id, tray.dead, at, rim);
    if tray.hinted {
        kit.edge(Rect::new(at.x - 2, at.y - 2, at.w + 4, at.h + 4), Ink::Lit);
    }
    if !tray.dead {
        kit.count(&tray.count, at.x + at.w - 2, at.y + 2);
    }
}

/// The sheet over `r`: what to cook in, the slots, the dish, and in words
/// what they come to.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(kit: &mut Kit<'_>, view: &KitchenView, r: PxRect, look: &Look) {
    kit.vellum(r, false);
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    kit.text(Face::Head, &view.title, x, r.y + 12, Ink::Script);
    kit.text_right(Face::Note, &view.found, right, r.y + 24, Ink::ScriptDim);
    let count = i32::try_from(view.vessels.len()).unwrap_or(1).max(1);
    let w = (right - x - (count - 1) * S2) / count / 2 * 2;
    for (n, vessel) in (0..).zip(&view.vessels) {
        let at = Rect::new(x + n * (w + S2), r.y + 54, w, VESSEL_H);
        let item = item::VESSEL + u32::try_from(n).unwrap_or(0);
        let down = look.touch(widget::BUTTON, item) == Touch::Down;
        paint_vessel(kit, vessel, at, down);
        kit.buf.hit(at, widget::BUTTON, item);
        if let Some(lack) = &vessel.lack {
            kit.need_hit(lack, at);
        }
    }

    let y = r.y + 120;
    for n in 0..rules::kitchen::SLOTS {
        let place = i32::try_from(n).unwrap_or(0);
        let at = Rect::new(x + place * SLOT.1, y, SLOT.0, SLOT.0);
        let hit = item::SLOT + u32::try_from(n).unwrap_or(0);
        if let Some(tray) = view.slots.get(n) {
            kit.item(&tray.icon.id, false, at, Rim::Common);
            let under = Rect::new(at.x - (SLOT.1 - at.w) / 2, at.y + at.h, SLOT.1, NAME);
            let mut lines = kit.lines(Face::Note, &tray.name, under.w);
            if lines.len() > 2 {
                // Its cut shows.
                let rest = lines.split_off(1).join(" ");
                lines.push(rest);
            }
            for (n, line) in (0..2).zip(&lines) {
                let line = kit.fitted(Face::Note, line, under.w);
                kit.text_center(Face::Note, &line, under, under.y + n * NAME, Ink::Script);
            }
            kit.buf.hit(at, widget::BUTTON, hit);
        } else if let Some(ghost) = view.ghost.as_ref().filter(|_| n == view.slots.len()) {
            kit.item(&ghost.icon.id, true, at, Rim::Empty);
            if ghost.item.is_some() {
                kit.edge(Rect::new(at.x - 2, at.y - 2, at.w + 4, at.h + 4), Ink::Lit);
                kit.buf.hit(at, widget::BUTTON, hit);
            }
        } else {
            kit.tray(at, Rim::Empty);
        }
    }
    paint_dish(
        kit,
        view,
        Rect::new(right - DISH, y + SLOT.0 - DISH, DISH, DISH),
    );

    let y = y + SLOT.0 + 2 * NAME + GAP;
    kit.fill(Rect::new(x, y, right - x, 2), Ink::ScriptRule);
    let ink = match view.outcome {
        Outcome::Nothing => Ink::ScriptDim,
        Outcome::Learned => Ink::ScriptCoin,
        _ => Ink::Script,
    };
    let says = kit.fitted(Face::Name, &view.says, right - x);
    kit.text(Face::Name, &says, x, y + S2, ink);
    let y = y + S2 + 30;
    let more = kit.fitted(Face::Body, &view.more, right - x - S3);
    if view.go.is_some() {
        // A click on its row goes there.
        kit.link(Face::Body, &more, (x, y), Ink::Script);
        let at = Rect::new(x - S1, y - 2, right - x + S2, LINE);
        kit.link_hit(at, item::GO);
    } else {
        kit.text(Face::Body, &more, x, y, Ink::ScriptDim);
    }
}

/// Something to cook in over `at`, and how many new dishes it could make.
// check-text: not a data name, the view's words in the player's language
fn paint_vessel(kit: &mut Kit<'_>, vessel: &VesselView, at: PxRect, down: bool) {
    let button = &vessel.button;
    kit.tag(at, button.lit);
    let y = at.y + if down && !button.lit { 2 } else { 0 };
    let (name, note) = match (button.enabled, button.lit, vessel.any) {
        (false, ..) => (Ink::Ash, Ink::Dim),
        (true, true, _) => (Ink::Parchment, Ink::Parchment),
        (true, false, true) => (Ink::Text, Ink::Tan),
        (true, false, false) => (Ink::Dim, Ink::Dim),
    };
    let label = kit.fitted(Face::Action, &button.label, at.w - S3);
    kit.text_center(Face::Action, &label, at, y + 2, name);
    let words = kit.fitted(Face::Note, &vessel.note, at.w - S3);
    kit.text_center(Face::Note, &words, at, y + 22, note);
}

/// The dish the ingredients come to over `at`: its icon, or a question mark
/// while it isn't known, brighter the nearer it is.
fn paint_dish(kit: &mut Kit<'_>, view: &KitchenView, at: PxRect) {
    let rim = match view.outcome {
        Outcome::New | Outcome::Cooking | Outcome::Learned => Rim::Picked,
        Outcome::Part | Outcome::Known => Rim::Common,
        Outcome::Nothing => Rim::Empty,
    };
    if let Some(dish) = &view.dish {
        kit.item(&dish.id, false, at, rim);
        kit.book(dish.book, at);
        if view.outcome == Outcome::Learned {
            kit.spark(at.x + at.w - S2, at.y + S2);
        }
        return;
    }
    kit.tray(at, rim);
    let ink = match view.outcome {
        Outcome::New | Outcome::Cooking => Ink::Lit,
        Outcome::Part => Ink::Tan,
        _ => Ink::Ash,
    };
    let y = kit.middle(Face::Display, at);
    kit.text_center(Face::Display, UNKNOWN, at, y, ink);
}

/// Where it is cooked, over `r`: what it takes and how likely it works, or
/// its bar; and the buttons.
// check-text: not a data name, the view's words in the player's language
fn paint_foot(skin: &dyn Skin, view: &KitchenView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let patch = match view.outcome {
        Outcome::Cooking => Patch::Running,
        _ => Patch::Rest,
    };
    kit.patch(r, patch);
    let y = r.y + (r.h - PRESS.1) / 2;
    let main = Rect::new(r.x + r.w - PAD - PRESS.0, y, PRESS.0, PRESS.1);
    let press = super::bank::press(&view.main);
    kit.button(&view.main.label, main, press, (widget::BUTTON, item::MAIN));
    let mut right = main.x - S3;
    if let Some(other) = &view.other {
        let at = Rect::new(right - OTHER_W, y, OTHER_W, PRESS.1);
        kit.button(
            &other.label,
            at,
            Press::Quiet,
            (widget::BUTTON, item::OTHER),
        );
        right = at.x - S3;
    }
    let x = r.x + PAD;
    if let Some((done, of)) = view.progress {
        let bar = Rect::new(x, r.y + (r.h - BAR) / 2, right - x, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        if let Some(tip) = tip(bar, done, of) {
            live::embers(skin, tip, look, buf);
        }
        return;
    }
    let ink = if view.lacking { Ink::Danger } else { Ink::Tan };
    let lines = kit.lines(Face::Body, &view.cost, right - x);
    let tall = kit.line_height(Face::Body);
    let count = i32::try_from(lines.len()).unwrap_or(0);
    let top = r.y + (r.h - count * tall) / 2;
    if let ([one], Some(_)) = (&lines[..], &view.lack) {
        let ink = (Face::Body, ink);
        kit.need_line(view.lack.as_ref(), one, ink, (x, top), right - x);
        return;
    }
    if let Some(lack) = &view.lack {
        kit.need_hit(lack, Rect::new(x, top, right - x, count * tall));
    }
    for (n, line) in (0..).zip(&lines) {
        kit.text(Face::Body, line, x, top + n * tall, ink);
    }
}
