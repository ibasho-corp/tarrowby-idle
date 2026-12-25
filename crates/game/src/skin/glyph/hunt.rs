//! The painter of what a fighter comes back for: the path of places at the
//! head of the combat page's list ([`path`]), and the page's Great beasts
//! tab ([`paint`]): a strap each, one under another, its face dark until it
//! shows itself, how it stands, what it pays and Fight (`CREATURE` hits).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::camps;
use super::cards::tab_row;
use super::combat::threat_ink;
use crate::pages::hunt::{BeastView, BeastsView, PlaceView};
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, GAP, PAD, S1, S2, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, widget};
use crate::view::IconRef;

/// A place's picture on the path.
pub const PLACE: i32 = 44;
/// The most a beast's strap is high.
const STRAP: i32 = 108;
/// The button of a beast's strap.
const FIGHT: i32 = 128;

/// `n` as a place in a row.
fn nth(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(0)
}

/// The path of `places` along `r`: a picture each, joined by a line that is
/// lit up to the last one open; a `PLACE` hit each.
pub fn path(kit: &mut Kit<'_>, places: &[PlaceView], r: PxRect) {
    let count = nth(places.len());
    if count == 0 {
        return;
    }
    let step = if count > 1 {
        ((r.w - PLACE) / (count - 1)).min(2 * PLACE)
    } else {
        0
    };
    let line = |n: i32| Rect::new(r.x + n * step + PLACE, r.y + PLACE / 2 - 2, step - PLACE, 4);
    for (n, place) in places.iter().enumerate() {
        let at = Rect::new(r.x + nth(n) * step, r.y, PLACE, PLACE);
        if n > 0 {
            let ink = if place.open { Ink::Copper } else { Ink::Edge };
            kit.fill(line(nth(n) - 1), ink);
        }
        let rim = match (place.shown, place.open) {
            (true, _) => Rim::Picked,
            (false, true) => Rim::Common,
            (false, false) => Rim::Empty,
        };
        kit.face(&place.id, &place.icon.id, !place.open, at, rim);
        if !place.open {
            kit.padlock(at.x + (PLACE - 14) / 2, at.y + (PLACE - 18) / 2, 1);
        }
        if place.fought {
            kit.stud(at.x + PLACE - 14, at.y + PLACE - 14);
        } else if place.fresh {
            kit.fold(at.x + S1, at.y + S1);
        }
        if place.camp {
            camps::on_path(kit, at);
        }
        if let Some(beast) = &place.beast {
            on_path(kit, beast, at);
        }
        kit.buf
            .hit(at, widget::PLACE, u32::try_from(n).unwrap_or(u32::MAX));
    }
}

/// The face of the great beast that is in a place, on its picture `at` on the
/// path (ticket 0333).
fn on_path(_kit: &mut Kit<'_>, _beast: &IconRef, _at: PxRect) {}

/// Paints the Great beasts tab `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &BeastsView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, body, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let r = body.px();
    let r = Rect::new(r.x, r.y + TAB + S2, r.w - S2, r.h - TAB - S2);
    let mut y = r.y;
    for line in kit.lines(Face::Body, &view.about, r.w) {
        kit.text(Face::Body, &line, r.x, y, Ink::Tan);
        y += kit.line_height(Face::Body);
    }
    y += S1;
    let count = nth(view.beasts.len()).max(1);
    let step = ((r.y + r.h - y) / count).min(STRAP + S2);
    for (n, beast) in view.beasts.iter().enumerate() {
        let at = Rect::new(r.x, y + nth(n) * step, r.w, (step - S2) / 2 * 2);
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::CREATURE, item);
        strap(&mut kit, view, beast, item, at);
    }
}

/// A great beast over `r`: its face, its name over its place and how it stands,
/// then what it pays and Fight.
// check-text: not a data name, the view's words in the player's language
fn strap(kit: &mut Kit<'_>, view: &BeastsView, beast: &BeastView, item: u32, r: PxRect) {
    let open = beast.fight.enabled;
    kit.patch(
        r,
        if beast.known {
            Patch::Rest
        } else {
            Patch::Locked
        },
    );
    let side = (r.h - 2 * GAP).max(0) / 2 * 2;
    let face = Rect::new(r.x + GAP, r.y + GAP, side, side);
    kit.face(&beast.id, &beast.icon.id, !beast.known, face, Rim::Common);
    let button = Rect::new(
        r.x + r.w - PAD - FIGHT,
        r.y + (r.h - BUTTON) / 2,
        FIGHT,
        BUTTON,
    );
    // What it pays: its label over the coins.
    let pay = Rect::new(button.x - FIGHT, r.y, FIGHT, r.h);
    let middle = r.y + r.h / 2;
    kit.text(Face::Note, &view.pays_label, pay.x, middle - 22, Ink::Dim);
    kit.coins(Face::Body, beast.prize, (pay.x, middle - 3), Ink::Parchment);
    let press = if open { Press::Main } else { Press::Off };
    kit.button(&beast.fight.label, button, press, (widget::CREATURE, item));
    let (x, right) = (face.x + side + GAP, pay.x - S2);
    let ink = if beast.known {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let y = middle - 26;
    let name = kit.fitted(Face::Name, &beast.name, right - x);
    let end = kit.text(Face::Name, &name, x, y, ink) + GAP;
    if let Some(threat) = beast.threat.as_ref().filter(|_| beast.known) {
        let ink = threat_ink(threat.level);
        kit.text(Face::Note, &threat.word, end, y + S1, ink);
    }
    let y = middle;
    let end = kit.text(Face::Note, &beast.place, x, y + 1, Ink::Dim) + GAP;
    let end = kit.text(Face::Body, &beast.note, end, y, Ink::Parchment) + GAP;
    if let Some(beaten) = &beast.beaten {
        kit.text(Face::Note, beaten, end, y + 1, Ink::Dim);
    }
}
