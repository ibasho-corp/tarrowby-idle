//! The painter of what a fighter comes back for: the path of places at the
//! head of the combat page's list ([`path`]), and the page's Bounties tab
//! ([`paint`]): three slips, each a face, what is asked, how far it is and
//! what it pays over Fight and Swap (`BUTTON` hits), and under them the great
//! beasts in a row (`CREATURE` hits), dark until they show themselves.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::tab_row;
use super::combat::threat_ink;
use crate::pages::hunt::{BeastView, BountiesView, BountyView, PlaceView, item};
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, GAP, LINE, METER, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, widget};
use crate::view::ButtonView;

/// A place's picture on the path.
pub const PLACE: i32 = 44;
/// A bounty's slip's height.
const SLIP: i32 = 210;
/// A bounty's face.
const FACE: i32 = 84;
/// A beast's face.
const BEAST: i32 = 84;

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
        kit.buf
            .hit(at, widget::PLACE, u32::try_from(n).unwrap_or(u32::MAX));
    }
}

/// Paints the Bounties tab `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &BountiesView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, body, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let r = body.px();
    let r = Rect::new(r.x, r.y + TAB + S1, r.w - S2, r.h - TAB - S1);
    let right = r.x + r.w;
    let y = r.y + kit.section(&view.title, r.x, r.y, right);
    if let Some(closed) = &view.closed {
        let sheet = Rect::new(r.x, y + S1, r.w, 96);
        kit.vellum(sheet, false);
        let words = sheet.y + S4;
        kit.text_center(Face::Name, closed, sheet, words, Ink::Script);
        kit.text_center(Face::Body, &view.about, sheet, words + 28, Ink::ScriptDim);
    } else {
        let w = (r.w - 2 * GAP) / 3 / 2 * 2;
        for (n, bounty) in view.bounties.iter().enumerate() {
            let at = Rect::new(r.x + nth(n) * (w + GAP), y + S1, w, SLIP);
            slip(&mut kit, view, bounty, n, at);
        }
        let under = y + S1 + SLIP + S1;
        kit.text(Face::Note, &view.about, r.x, under, Ink::Dim);
    }
    if view.beasts.is_empty() {
        return;
    }
    let y = r.y + 270;
    let y = y + kit.section(&view.beasts_title, r.x, y, right);
    let count = nth(view.beasts.len());
    let w = (r.w - (count - 1) * GAP) / count / 2 * 2;
    let h = r.y + r.h - S1 - y - 24;
    for (n, beast) in view.beasts.iter().enumerate() {
        let at = Rect::new(r.x + nth(n) * (w + GAP), y + S1, w, h);
        great(&mut kit, beast, at);
        if beast.open {
            let item = u32::try_from(n).unwrap_or(u32::MAX);
            kit.buf.hit(at, widget::CREATURE, item);
        }
    }
    let foot = r.y + r.h - 18;
    kit.text(Face::Note, &view.beasts_about, r.x, foot, Ink::Dim);
}

/// How `button` is pressed.
const fn press(button: &ButtonView) -> Press {
    match (button.enabled, button.lit) {
        (false, _) => Press::Off,
        (true, true) => Press::Main,
        (true, false) => Press::Quiet,
    }
}

/// The `n`th bounty over `r`.
// check-text: not a data name, the view's words in the player's language
fn slip(kit: &mut Kit<'_>, view: &BountiesView, bounty: &BountyView, n: usize, r: PxRect) {
    if let Some(next) = &bounty.next {
        kit.patch(r, Patch::Locked);
        let y = r.y + r.h / 2 - LINE;
        kit.text_center(Face::Name, &bounty.words, r, y - S2, Ink::Tan);
        kit.text_center(Face::Body, &next.left, r, y + LINE - S1, Ink::Parchment);
        let bar = Rect::new(r.x + PAD, y + 2 * LINE + S1, r.w - 2 * PAD, METER);
        let (done, of) = (u64::from(next.done), u64::from(next.total));
        kit.bar(bar, done, of, Tone::Kept);
        return;
    }
    kit.patch(r, Patch::Rest);
    let face = Rect::new(r.x + PAD - S1, r.y + PAD - S1, FACE, FACE);
    kit.face(&bounty.id, &bounty.icon.id, false, face, Rim::Common);
    let (x, right) = (face.x + FACE + GAP, r.x + r.w - PAD + S1);
    let name = kit.fitted(Face::Name, &bounty.words, right - x);
    kit.text(Face::Name, &name, x, face.y - S1, Ink::Parchment);
    let place = kit.fitted(Face::Note, &bounty.place, right - x);
    kit.text(Face::Note, &place, x, face.y + 22, Ink::Dim);
    if let Some(threat) = &bounty.threat {
        let ink = threat_ink(threat.level);
        kit.text(Face::Note, &threat.word, x, face.y + 40, ink);
    }
    // What it pays: its label, then the coins.
    let y = face.y + FACE - 20;
    let at = kit.text(Face::Note, &view.pays_label, x, y + 1, Ink::Dim) + S2;
    kit.coins(Face::Body, bounty.pays, (at, y), Ink::Parchment);
    let bar = Rect::new(face.x, face.y + FACE + S2, right - face.x, METER);
    let (done, of) = bounty.done;
    kit.bar(bar, u64::from(done), u64::from(of), Tone::Kept);
    let y = bar.y + METER + 2;
    kit.text(Face::Body, &bounty.done_text, face.x, y, Ink::Parchment);
    let first = u32::try_from(n).unwrap_or(0);
    let low = r.y + r.h - PAD + S2 - BUTTON;
    let half = (right - face.x - S2) / 2 / 2 * 2;
    let fight = Rect::new(face.x, low, half, BUTTON);
    let hit = (widget::BUTTON, item::FIGHT + first);
    kit.button(&bounty.fight.label, fight, press(&bounty.fight), hit);
    let swap = Rect::new(right - half, low, half, BUTTON);
    let hit = (widget::BUTTON, item::SWAP + first);
    kit.button(&bounty.swap.label, swap, press(&bounty.swap), hit);
}

/// A great beast over `r`: its face, its name and how it stands.
// check-text: not a data name, the view's words in the player's language
fn great(kit: &mut Kit<'_>, beast: &BeastView, r: PxRect) {
    let patch = if beast.open {
        Patch::Rest
    } else {
        Patch::Locked
    };
    kit.patch(r, patch);
    let side = BEAST.min(r.h - 2 * S3).max(0) / 2 * 2;
    let face = Rect::new(r.x + GAP, r.y + (r.h - side) / 2, side, side);
    kit.face(&beast.id, &beast.icon.id, !beast.known, face, Rim::Common);
    let (x, right) = (face.x + side + S2, r.x + r.w - S2);
    let ink = if beast.open { Ink::Parchment } else { Ink::Tan };
    let mut y = r.y + GAP - S1;
    for line in kit.lines(Face::Body, &beast.name, right - x) {
        kit.text(Face::Body, &line, x, y, ink);
        y += 18;
    }
    y += 2;
    for words in [Some(&beast.note), beast.beaten.as_ref()] {
        for line in words.map_or_else(Vec::new, |w| kit.lines(Face::Note, w, right - x)) {
            kit.text(Face::Note, &line, x, y, Ink::Dim);
            y += 16;
        }
    }
}
