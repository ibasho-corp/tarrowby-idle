//! The painter of what a fighter comes back for: the path of places at the
//! head of the combat page's list ([`path`]), and the page's Great beasts
//! tab ([`paint`]): the one that is here, large, with all there is to know and
//! Fight (a `CREATURE` hit), then the others in two columns.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::camps;
use super::cards::tab_row;
use super::combat::{FACT, PORTRAIT, beside, fact_line, panels, portrait, threat_word};
use super::traps;
use crate::pages::hunt::{BeastView, BeastsView, HereView, PlaceView};
use crate::pages::need::NeedView;
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, GAP, METER, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, widget};

/// A place's picture on the path.
pub const PLACE: i32 = 44;
/// The strap of the great beast that is here, and of none.
const HERE: i32 = PORTRAIT + 2 * GAP;
const NONE: i32 = 48;
/// The most a strap of the others is high.
const STRAP: i32 = 64;
/// The width of the trap slot.
const SLOT: i32 = 304;
/// The button of the one that is here.
const FIGHT: i32 = 128;
/// A great beast's face on a place of the path.
const ON_PATH: i32 = 24;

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
        if let Some((id, icon)) = &place.beast {
            // At the top right: the fight's mark is below it.
            let r = Rect::new(at.x + PLACE - ON_PATH + 4, at.y - 4, ON_PATH, ON_PATH);
            kit.face(id, &icon.id, false, r, Rim::Picked);
        }
        kit.buf
            .hit(at, widget::PLACE, u32::try_from(n).unwrap_or(u32::MAX));
    }
}

/// Paints the Great beasts tab `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &BeastsView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if let Some(fight) = &view.fight {
        let mut kit = Kit::new(skin, look, buf);
        if let Some((left, right)) = beside(&mut kit, &view.tabs, body) {
            if let Some(here) = &view.here {
                fought(&mut kit, view, here, left);
            }
            panels(&mut kit, fight, right);
        }
        return;
    }
    tab_row(skin, &view.tabs, body, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let r = body.px();
    let r = Rect::new(r.x, r.y + TAB + S2, r.w - S2, r.h - TAB - S2);
    let mut y = r.y;
    if !view.about.is_empty() {
        // Beside the tabs: the beasts need all the height.
        let tabs = Rect::new(r.x, body.px().y - 6, r.w, TAB);
        let line = kit.middle(Face::Note, tabs);
        kit.text_right(Face::Note, &view.about, r.x + r.w, line, Ink::Tan);
    }
    if let Some(here) = &view.here {
        let at = Rect::new(r.x, y, r.w, HERE);
        this_one(&mut kit, view, here, at);
        y += HERE + S2;
    } else if !view.none.is_empty() {
        let words = r.w - 2 * PAD;
        let more = nth(kit.lines(Face::Body, &view.none, words).len()) - 1;
        let more = more.max(0) * kit.line_height(Face::Body);
        let at = Rect::new(r.x, y, r.w, NONE + more);
        kit.patch(at, Patch::Rest);
        let line = kit.middle(Face::Body, at) - more / 2;
        let words = Rect::new(r.x + PAD, line, words, at.h);
        kit.text_wrapped(Face::Body, &view.none, words, Ink::Parchment);
        y += at.h + S2;
    }
    let rows = nth(view.beasts.len().max(1).div_ceil(2));
    let step = ((r.y + r.h - y) / rows).min(STRAP + S1);
    let w = (r.w - S2) / 2;
    for (n, beast) in view.beasts.iter().enumerate() {
        let n = nth(n);
        let at = Rect::new(r.x + n % 2 * (w + S2), y + n / 2 * step, w, step - S1);
        strap(&mut kit, beast, at);
    }
    if let Some(slot) = &view.traps {
        traps::menus(&mut kit, slot, r);
    }
}

/// The great beast that is here, over `r`: its picture, its name, its health on
/// a bar and what there is to know, then what it pays and Fight.
// check-text: not a data name, the view's words in the player's language
fn this_one(kit: &mut Kit<'_>, view: &BeastsView, beast: &HereView, r: PxRect) {
    kit.patch(r, Patch::Rest);
    let place = format!("place.{}", beast.place_id);
    let who = (beast.id.as_str(), beast.icon.id.as_str());
    portrait(kit, &place, who, false, (r.x + GAP, r.y + GAP), 0, None);
    let at = Rect::new(r.x + GAP, r.y + GAP, PORTRAIT, PORTRAIT);
    kit.book(beast.icon.book, at);
    let button = Rect::new(
        r.x + r.w - PAD - FIGHT,
        r.y + r.h - PAD - BUTTON,
        FIGHT,
        BUTTON,
    );
    let press = if beast.fight.enabled {
        Press::Main
    } else {
        Press::Off
    };
    kit.button(&beast.fight.label, button, press, (widget::CREATURE, 0));
    // What it pays: its label over the coins.
    let top = r.y + PAD;
    kit.text(Face::Note, &view.pays_label, button.x, top, Ink::Dim);
    let coins = (button.x, top + S3);
    kit.coins(Face::Body, beast.prize, coins, Ink::Parchment);
    let (x, right) = (r.x + GAP + PORTRAIT + S3, button.x - S3);
    let mut y = r.y + GAP;
    let name = kit.fitted(Face::Name, &beast.name, right - x);
    let end = kit.text(Face::Name, &name, x, y, Ink::Parchment) + GAP;
    if let Some(threat) = &beast.threat {
        threat_word(kit, Face::Note, threat, (end, y + S1));
    }
    kit.text_right(Face::Note, &beast.place, right, y + S1, Ink::Tan);
    y += kit.line_height(Face::Name) + S1;
    let bar = Rect::new(x, y, right - x, METER);
    let (wounds, of) = beast.wounds;
    kit.bar(bar, wounds.into(), of.into(), Tone::Wound);
    y += METER + 2;
    if let Some(slot) = &view.traps {
        // At the end of the line of its health, which is short.
        traps::slot(kit, slot, Rect::new(right - SLOT, y, SLOT, traps::TALL));
        y += (traps::TALL - FACT) / 2;
    }
    kit.text(Face::Note, &beast.health, x, y, Ink::Tan);
    y += FACT;
    // In two columns, the first two facts side by side; closer where there are many, so
    // that what would help ends over the edge.
    let w = (right - x - S4) / 2;
    let links = help_places(kit, beast, x, right);
    let deep = links.last().map_or(0, |&(_, line)| line + 1);
    let room = r.y + r.h - S1 - y - deep * kit.line_height(Face::Note);
    let step = (room / nth(beast.facts.len().div_ceil(2).max(1))).min(FACT);
    for pair in beast.facts.chunks(2) {
        for (n, line) in pair.iter().enumerate() {
            let at = Rect::new(x + nth(n) * (w + S4), y, w, step);
            fact_line(kit, line, at);
        }
        y += step;
    }
    helps(kit, beast, &links, (x, y), right);
}

/// The great beast that is fought, down `r` beside the fight: its name and its place,
/// what there is to know, what would help, and what comes after.
// check-text: not a data name, the view's words in the player's language
fn fought(kit: &mut Kit<'_>, view: &BeastsView, beast: &HereView, r: PxRect) {
    let picture = (beast.place_id.clone(), beast.place_icon.clone());
    let right = r.x + r.w;
    let words = (beast.name.as_str(), beast.place.as_str());
    let mut y = camps::head(kit, &picture, words, right, r);
    for fact in &beast.facts {
        let line = Rect::new(r.x, y, r.w, FACT);
        fact_line(kit, fact, line);
        y += FACT;
    }
    kit.text(Face::Note, &view.pays_label, r.x, y + 1, Ink::Dim);
    let coins = right - kit.coins_width(Face::Body, beast.prize);
    kit.coins(Face::Body, beast.prize, (coins, y), Ink::Parchment);
    y += FACT + S2;
    let line = kit.line_height(Face::Note) + S1;
    if !beast.helps.is_empty() {
        kit.section(&beast.helps_label, r.x, y, right);
        y += line;
    }
    for need in &beast.helps {
        let ink = (Face::Note, Ink::Copper);
        kit.need_line(Some(need), &need.name, ink, (r.x + S2, y), r.w - S2);
        y += line;
    }
    y += S2;
    for (words, ink) in [(&view.after, Ink::Parchment), (&view.about, Ink::Tan)] {
        let room = Rect::new(r.x, y, r.w, r.y + r.h - y);
        y += kit.text_wrapped(Face::Body, words, room, ink) + S2;
    }
}

/// Where each link of what would help against `beast` starts, from `left` to `right`:
/// across, and in which line.
// check-text: not a data name, the view's words in the player's language
fn help_places(kit: &Kit<'_>, beast: &HereView, left: i32, right: i32) -> Vec<(i32, i32)> {
    let from = left + kit.width(Face::Note, &beast.helps_label) + S2;
    let (mut x, mut line) = (from, 0);
    let place = |need: &NeedView| {
        let wide = kit.link_width(Face::Note, &need.name);
        if x > from && x + wide > right {
            (x, line) = (from, line + 1);
        }
        let at = (x, line);
        x += wide + S3;
        at
    };
    beast.helps.iter().map(place).collect()
}

/// What would help against `beast` from `(left, y)` to `right`: each a link at its place
/// of `links`.
// check-text: not a data name, the view's words in the player's language
fn helps(
    kit: &mut Kit<'_>,
    beast: &HereView,
    links: &[(i32, i32)],
    (left, y): (i32, i32),
    right: i32,
) {
    if beast.helps.is_empty() {
        return;
    }
    kit.text(Face::Note, &beast.helps_label, left, y, Ink::Tan);
    for (need, &(x, line)) in beast.helps.iter().zip(links) {
        let ink = (Face::Note, Ink::Copper);
        let y = y + line * kit.line_height(Face::Note);
        kit.need_line(Some(need), &need.name, ink, (x, y), right - x);
    }
}

/// A great beast that isn't here, over `r`: its face, dark until it may turn up,
/// its name, its place and how it stands, and what it pays.
// check-text: not a data name, the view's words in the player's language
fn strap(kit: &mut Kit<'_>, beast: &BeastView, r: PxRect) {
    kit.tag(r, false);
    let side = (r.h - S1).max(0) / 2 * 2;
    let face = Rect::new(r.x + 2, r.y + S1 / 2, side, side);
    kit.face(&beast.id, &beast.icon.id, !beast.known, face, Rim::Common);
    kit.book(beast.icon.book, face);
    let middle = r.y + r.h / 2;
    let right = r.x + r.w - S2;
    let coins = right - kit.coins_width(Face::Body, beast.prize);
    let y = kit.middle(Face::Body, r);
    kit.coins(Face::Body, beast.prize, (coins, y), Ink::Tan);
    let x = face.x + side + GAP;
    let right = coins - S2;
    let ink = if beast.known {
        Ink::Parchment
    } else {
        Ink::Tan
    };
    let name = kit.fitted(Face::Body, &beast.name, right - x);
    kit.text(Face::Body, &name, x, middle - 21, ink);
    let end = kit.text(Face::Note, &beast.place, x, middle, Ink::Dim) + GAP;
    let note = kit.fitted(Face::Note, &beast.note, right - end);
    kit.text(Face::Note, &note, end, middle, Ink::Tan);
}
