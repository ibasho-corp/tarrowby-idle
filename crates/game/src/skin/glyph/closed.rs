//! The painter of a page the player can't use yet ([`crate::pages::closed`]):
//! at the left a padlock beside what opens it and what the page is for, then
//! each way there with its bar and its button; at the right what waits on it,
//! dim, a padlock at the end of each line.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::closed::{ClosedView, WaitsView, WayView};
use crate::shell::layout::Region;
use crate::skin::space::{BUTTON, LINE, METER, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, Tone, widget};

/// The padlock's place: its width and its height, at twice its size.
const LOCK: (i32, i32) = (28, 36);
/// A way's icon.
const ICON: i32 = 48;
/// A line of what waits.
const ROW: i32 = 34;

/// Paints `view` in the page's inside `body`.
pub fn paint(
    skin: &dyn Skin,
    view: &ClosedView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    let r = body.px();
    let r = Rect::new(r.x + S2, r.y + S2, r.w - 2 * S2, r.h - S3);
    let half = if view.works.is_empty() {
        r.w
    } else {
        (r.w - S4) / 2
    };
    let left = Rect::new(r.x, r.y, half, r.h);
    ways(&mut kit, view, left);
    if !view.works.is_empty() {
        let x = r.x + half + S4;
        works(&mut kit, view, Rect::new(x, r.y, r.x + r.w - x, r.h));
    }
}

/// What opens the page, down `r`.
// check-text: not a data name, the view's words in the player's language
fn ways(kit: &mut Kit<'_>, view: &ClosedView, r: PxRect) {
    kit.padlock(r.x, r.y, 2);
    let x = r.x + LOCK.0 + S3;
    let w = r.x + r.w - x;
    let mut y = r.y;
    for line in kit.lines(Face::Name, &view.opens, w) {
        kit.text(Face::Name, &line, x, y, Ink::Copper);
        y += kit.line_height(Face::Name);
    }
    for line in kit.lines(Face::Body, &view.about, w) {
        kit.text(Face::Body, &line, x, y, Ink::Parchment);
        y += LINE;
    }
    y = y.max(r.y + LOCK.1) + S2;
    kit.rule(r.x, y, r.w);
    y += S3;
    for (item, way) in (0..).zip(&view.ways) {
        y = way_row(kit, way, item, Rect::new(r.x, y, r.w, ICON)) + S3;
    }
    kit.text_wrapped(
        Face::Note,
        &view.note,
        Rect::new(r.x, y, r.w, 2 * LINE),
        Ink::Tan,
    );
}

/// The way `item` over `r`: its icon, its words over its bar, and its button.
/// Says where it ends.
fn way_row(kit: &mut Kit<'_>, way: &WayView, item: u32, r: PxRect) -> i32 {
    let tray = Rect::new(r.x, r.y, ICON, ICON);
    kit.item(&way.icon.id, false, tray, Rim::Common);
    let x = tray.x + ICON + GAP_X;
    let right = r.x + r.w;
    let words = kit.fitted(Face::Body, &way.words, right - x);
    kit.text(Face::Body, &words, x, r.y, Ink::Parchment);
    let bar = Rect::new(x, r.y + LINE + S1, right - x, METER);
    kit.bar(bar, way.done.0, way.done.1, Tone::Kept);
    let y = r.y + ICON + S1;
    let press = if way.button.enabled {
        Press::Main
    } else {
        Press::Off
    };
    let w = kit.button_width(&way.button.label);
    let at = Rect::new(x, y, w, BUTTON);
    kit.button(&way.button.label, at, press, (widget::BUTTON, item));
    y + BUTTON
}

/// From a way's icon to its words.
const GAP_X: i32 = 12;

/// What waits on the page, down `r`.
// check-text: not a data name, the view's words in the player's language
fn works(kit: &mut Kit<'_>, view: &ClosedView, r: PxRect) {
    let top = kit
        .section(&view.title, r.x, r.y, r.x + r.w)
        .max(r.y + LINE)
        + S1;
    let foot = r.y + r.h - LINE;
    let mut y = top;
    for (n, work) in view.works.iter().enumerate() {
        if y + ROW > foot {
            kit.left_out(view.works.len() - n, r);
            // cut: the test of what is laid fails if some are left out.
            break;
        }
        work_row(kit, work, Rect::new(r.x, y, r.w, ROW));
        y += ROW;
    }
    kit.text(Face::Note, &view.more, r.x + 32, y + S1, Ink::Tan);
}

/// `work` over `r`, dim: its icon, its name, what it asks for and a padlock.
// check-text: not a data name, the view's words in the player's language
fn work_row(kit: &mut Kit<'_>, work: &WaitsView, r: PxRect) {
    let icon = Rect::new(r.x, r.y + (r.h - 24) / 2, 24, 24);
    kit.icon(&work.icon.id, true, icon);
    let lock = r.x + r.w - 14;
    kit.padlock(lock, r.y + (r.h - 18) / 2, 1);
    let y = kit.middle(Face::Body, r);
    let needs = kit.width(Face::Note, &work.needs);
    let at = lock - S2 - needs;
    kit.text(Face::Note, &work.needs, at, y + 2, Ink::Tan);
    let x = icon.x + 32;
    let name = kit.fitted(Face::Body, &work.name, at - S2 - x);
    kit.text(Face::Body, &name, x, y, Ink::Dim);
}
