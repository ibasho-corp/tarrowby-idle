//! The painter of the hold's sheet (ticket 0756): the kind picked or all of them, why
//! nothing can be taken and the way to more slots, and what to do with it (`BUTTON`
//! hits, items from `bank_hold::TAKE` on).

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::bank::{facts, name_beside, press};
use crate::pages::bank::SlotView;
use crate::pages::bank_hold::{HoldView, SLOTS, TAKE};
use crate::skin::space::{BUTTON, LINE, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Rim, widget};

/// The picked kind's tray.
const PICKED: i32 = 72;

/// The sheet over `r`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(kit: &mut Kit<'_>, view: &HoldView, picked: Option<&SlotView>, r: PxRect) {
    kit.vellum(r, false);
    let (x, w) = (r.x + PAD, r.w - 2 * PAD);
    let mut y = r.y + S3;
    kit.text_center(Face::Head, &view.title, r, y, Ink::Script);
    y += kit.line_height(Face::Head) + S1;
    kit.fill(Rect::new(x, y, w, 2), Ink::ScriptRule);
    y += S3;
    if let Some(slot) = picked {
        let tray = Rect::new(x, y, PICKED, PICKED);
        kit.item(&slot.icon.id, false, tray, Rim::of_rarity(slot.rarity));
        kit.book(slot.icon.book, tray);
        let beside = x + PICKED + S3;
        let (face, names) = name_beside(kit, &slot.name, x + w - beside);
        for name in &names {
            kit.text(face, name, beside, y, Ink::Script);
            y += kit.line_height(face);
        }
        let at = (beside + 2, y + S1);
        kit.quality_in(Face::Body, slot.ql_band, &slot.ql, at, Ink::Script);
        y = tray.y + PICKED + S3;
    }
    // Two by two along the foot: what is picked, then all. The longer names have the
    // more room.
    let short = w * 2 / 5 / 2 * 2;
    let top = r.y + r.h - S3 - 2 * BUTTON - S2;
    for (n, button) in (0..).zip(&view.does) {
        let row = top + n / 2 * (BUTTON + S2);
        let at = if n % 2 == 0 {
            Rect::new(x, row, short, BUTTON)
        } else {
            Rect::new(x + short + S2, row, w - short - S2, BUTTON)
        };
        let item = TAKE + u32::try_from(n).unwrap_or(0);
        kit.button(&button.label, at, press(button), (widget::BUTTON, item));
    }
    let link = Rect::new(x, top - S2 - LINE, w, LINE);
    let at = kit.middle(Face::Body, link);
    let end = kit.link(Face::Body, &view.slots, (x, at), Ink::Script);
    kit.link_hit(Rect::new(x - 4, link.y, end - x + 8, LINE), SLOTS);
    let mut foot = link.y;
    if let Some(why) = &view.why {
        foot -= kit.line_height(Face::Note) + S1;
        kit.text(Face::Note, why, x, foot, Ink::ScriptDanger);
    }
    facts(kit, &view.facts, r, y, foot - S2);
}
