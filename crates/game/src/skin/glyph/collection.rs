//! The Collection page's painter: its tabs once there are two, then the
//! pets as tiles, each in a tray with its name under it, one to come as its
//! shape alone; and beside them the picked one on a sheet of vellum, large.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::press;
use super::sheet::halves;
use crate::pages::bank::Fact;
use crate::pages::collection::{ACROSS, CollectionBody, CollectionView, FindTile, item};
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::pets::Pose;
use crate::skin::space::{BUTTON, LINE, PAD, S1, S2, S3, TAB};
use crate::skin::{Face, Ink, Kit, Look, Rim, Skin, widget};
use crate::view::{ButtonView, ScrollView};

/// A tile's height, and from one row of them to the next.
const TILE: (i32, i32) = (128, 140);
/// A tile's tray: the pet at twice its size.
const TRAY: i32 = 72;
/// The picked pet's: four times.
const LARGE: i32 = 136;
/// What the lines over the tiles take.
const TOP: i32 = 48;

/// The page's inside clear of its stitches, under its tabs.
fn inside(view: &CollectionView, body: &Region) -> PxRect {
    let r = body.px();
    let tabs = if view.tabs.len() > 1 { TAB + S2 } else { 0 };
    Rect::new(r.x + S2, r.y + tabs, r.w - S3, r.h - tabs)
}

/// The tiles' part of the page, in whole cells for the scroll bar.
fn list_of(view: &CollectionView, body: &Region) -> Region {
    let (list, _) = halves(inside(view, body));
    let (cw, ch) = body.cell;
    let top = (list.y + TOP + ch - 1) / ch;
    let cells = Rect::new(list.x / cw, top, list.w / cw, (body.bottom() - top).max(0));
    Region::new(cells, body.cell)
}

/// How many rows of tiles `body` (the page's inside) shows, and how many
/// there are.
pub fn rows(view: &CollectionView, body: &Region) -> (usize, usize) {
    if let CollectionBody::Coats(coats) = &view.body {
        let shown = super::coats::shown(inside(view, body), body);
        return (shown, coats.kinds.len());
    }
    let shown = (list_of(view, body).px().h + TILE.1 - TILE.0) / TILE.1;
    (
        usize::try_from(shown.max(1)).unwrap_or(1),
        view.body.tiles().div_ceil(ACROSS),
    )
}

/// What stands in a tray.
#[derive(Clone, Copy)]
enum Inside<'a> {
    /// The pet of this skill, or its shape alone.
    Pet { id: &'a str, found: bool },
    /// This icon, on a rim of its rarity.
    Item { icon: &'a str, rarity: u8 },
}

/// A tile, of a pet or a thing.
struct Tile<'a> {
    inside: Inside<'a>,
    name: &'a str,
    note: &'a str,
    /// Whether it is the pet beside the work.
    shown: bool,
    picked: bool,
}

/// What the sheet tells of the tile picked.
struct Told<'a> {
    inside: Inside<'a>,
    title: &'a str,
    /// What it is; empty for no line.
    kind: &'a str,
    about: &'a str,
    facts: &'a [Fact],
    button: Option<&'a ButtonView>,
}

/// A find's icon on its rim.
fn of_find(find: &FindTile) -> Inside<'_> {
    Inside::Item {
        icon: &find.icon.id,
        rarity: find.rarity,
    }
}

/// The lines over the tiles of `body`, its tiles and what its sheet tells.
// check-text: not a data name, the view's words in the player's language
fn parts(body: &CollectionBody) -> ([&str; 2], Vec<Tile<'_>>, Option<Told<'_>>) {
    match body {
        CollectionBody::Pets(view) => {
            let tiles = view.tiles.iter().map(|t| Tile {
                inside: Inside::Pet {
                    id: &t.id,
                    found: t.found,
                },
                name: &t.name,
                note: &t.note,
                shown: t.shown,
                picked: t.picked,
            });
            let told = view.detail.as_ref().map(|d| Told {
                inside: Inside::Pet {
                    id: &d.id,
                    found: d.found,
                },
                title: &d.title,
                kind: &d.kind,
                about: &d.about,
                facts: &d.facts,
                button: Some(&d.button),
            });
            ([&view.count, &view.about], tiles.collect(), told)
        }
        CollectionBody::Finds(view) => {
            let tiles = view.tiles.iter().map(|t| Tile {
                inside: of_find(t),
                name: &t.name,
                note: &t.note,
                shown: false,
                picked: t.picked,
            });
            let told = view.detail.as_ref().map(|d| Told {
                inside: of_find(&d.tile),
                title: &d.tile.name,
                kind: "",
                about: &d.about,
                facts: &d.facts,
                button: None,
            });
            ([&view.count, &view.about], tiles.collect(), told)
        }
        // Rows of their own (`super::coats`).
        CollectionBody::Coats(view) => ([&view.count, &view.about], Vec::new(), None),
    }
}

/// Paints `view` in `body` (the page's inside).
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &CollectionView,
    scroll: ScrollView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if view.tabs.len() > 1 {
        let r = body.px();
        let named = view.tabs.iter().map(|t| (t.label.as_str(), t.current));
        Kit::new(skin, look, buf).tabs(named, (r.x + S2, r.y), r.x + r.w);
    }
    if let CollectionBody::Coats(coats) = &view.body {
        let at = (inside(view, body), body);
        super::coats::paint(skin, coats, scroll, at, look, buf);
        return;
    }
    let (lines, all, detail) = parts(&view.body);
    let list = list_of(view, body);
    let list = super::scroll::paint(skin, Bar::Page, scroll, &list, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let (over, sheet) = halves(inside(view, body));
    let first = usize::from(scroll.first) * ACROSS;
    let shown = usize::from(scroll.shown.max(1)) * ACROSS;
    kit.text(Face::Name, lines[0], over.x, over.y - 2, Ink::Copper);
    let about = kit.fitted(Face::Note, lines[1], over.w);
    kit.text(Face::Note, &about, over.x, over.y + LINE, Ink::Tan);
    tiles(&mut kit, &all, (first, shown), list.px());
    if let Some((detail, r)) = detail.as_ref().zip(sheet) {
        told(&mut kit, detail, r, look.now());
    }
}

/// In `r` the `shown` of the tiles `all` from the `first`.
fn tiles(kit: &mut Kit<'_>, all: &[Tile<'_>], (first, shown): (usize, usize), r: PxRect) {
    let across = i32::try_from(ACROSS).unwrap_or(1);
    // Close together: the longest skill's name takes nearly all of one.
    let wide = (r.w - (across - 1) * S1) / across / 2 * 2;
    // cut: it scrolls.
    let some = (0..).zip(all).skip(first).take(shown);
    for (n, (at, one)) in (0..).zip(some) {
        let x = r.x + n % across * (wide + S1);
        let place = Rect::new(x, r.y + n / across * TILE.1, wide, TILE.0);
        tile(kit, one, place);
        kit.buf.hit(place, widget::PET, item::TILE + at);
    }
}

/// A pet or a thing over `r`: on a strap when picked, a stud by its name
/// when it is the pet beside the work.
// check-text: not a data name, the view's words in the player's language
fn tile(kit: &mut Kit<'_>, view: &Tile<'_>, r: PxRect) {
    if view.picked {
        kit.tag(r, true);
    }
    let tray = Rect::new(r.x + (r.w - TRAY) / 2 / 2 * 2, r.y + S2, TRAY, TRAY);
    let there = match view.inside {
        Inside::Pet { id, found } => {
            let rim = match (view.picked, found) {
                // Its shape alone doesn't show against the light of a picked one.
                (_, false) => Rim::Empty,
                (true, true) => Rim::Picked,
                (false, true) => Rim::Common,
            };
            kit.tray(tray, rim);
            kit.pet(id, Pose::Rest, !found, within(tray));
            found
        }
        Inside::Item { icon, rarity } => {
            kit.item(icon, false, tray, Rim::of_rarity(rarity));
            true
        }
    };
    if view.shown {
        kit.stud(tray.x + TRAY - S1, tray.y - S1);
    }
    let (ink, quiet) = if there {
        (Ink::Parchment, Ink::Tan)
    } else {
        (Ink::Dim, Ink::Dim)
    };
    let y = tray.y + TRAY + S1;
    // A long name is smaller rather than cut.
    let long = kit.width(Face::Body, view.name) > r.w - S2;
    let (face, down) = if long {
        (Face::Note, 2)
    } else {
        (Face::Body, 0)
    };
    // One too long even so takes the line under it as well: its rim says how
    // rare it is.
    let lines = kit.lines(face, view.name, r.w);
    if let ([one, two, ..], true) = (lines.as_slice(), long) {
        let two = kit.fitted(face, two, r.w);
        kit.text_center(face, one, r, y + 1, ink);
        kit.text_center(face, &two, r, y + 17, ink);
        return;
    }
    let name = kit.fitted(face, view.name, r.w);
    kit.text_center(face, &name, r, y + down, ink);
    let note = kit.fitted(Face::Note, view.note, r.w);
    kit.text_center(Face::Note, &note, r, y + 19, quiet);
}

/// Where a pet stands in `tray`.
pub const fn within(tray: PxRect) -> PxRect {
    Rect::new(tray.x + S1, tray.y + S1, tray.w - S2, tray.h - S2)
}

/// What is told of the tile picked, on a sheet of vellum over `r`: a pet
/// moves as it does beside the work.
// check-text: not a data name, the view's words in the player's language
fn told(kit: &mut Kit<'_>, view: &Told<'_>, r: PxRect, now: u64) {
    kit.vellum(r, true);
    let tray = Rect::new(r.x + (r.w - LARGE) / 2, r.y + 38, LARGE, LARGE);
    match view.inside {
        Inside::Pet { id, found } => {
            kit.tray(tray, Rim::Common);
            let pose = if found {
                kit.pose_of(id, now, true)
            } else {
                Pose::Rest
            };
            kit.pet(id, pose, !found, within(tray));
        }
        Inside::Item { icon, rarity } => {
            kit.item(icon, false, tray, Rim::of_rarity(rarity));
        }
    }
    let inner = Rect::new(r.x + PAD, 0, r.w - 2 * PAD, LINE);
    let mut y = tray.y + LARGE + S2;
    let title = kit.fitted(Face::Head, view.title, inner.w);
    kit.text_center(Face::Head, &title, r, y, Ink::Script);
    y += kit.line_height(Face::Head) + S1;
    if !view.kind.is_empty() {
        kit.text_center(Face::Body, view.kind, r, y, Ink::ScriptCoin);
        y += LINE;
    }
    y += S1;
    for line in kit.lines(Face::Body, view.about, inner.w) {
        kit.text_center(Face::Body, &line, r, y, Ink::ScriptDim);
        y += kit.line_height(Face::Body);
    }
    y += S2;
    kit.fill(Rect::new(inner.x, y, inner.w, 2), Ink::ScriptRule);
    y += S2;
    for fact in view.facts {
        kit.text(Face::Body, &fact.label, inner.x, y, Ink::ScriptDim);
        let right = inner.x + inner.w;
        kit.text_right(Face::Body, &fact.value, right, y, Ink::Script);
        y += LINE;
    }
    if let Some(button) = view.button {
        let at = Rect::new(inner.x, r.y + r.h - PAD - BUTTON, inner.w, BUTTON);
        let label = kit.fitted(Face::Action, &button.label, at.w - S3);
        kit.button(&label, at, press(button), (widget::BUTTON, 0));
    }
}
