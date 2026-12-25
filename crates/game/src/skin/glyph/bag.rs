//! The medicine bag's painter (ticket 0342): a column a kind of cure, each a
//! sheet of vellum with the one used now over its list of choices on
//! leather; and at the foot the wounds a dressing is used at. Everything to
//! press is a `CLOTH` hit (`pages::bag::item`).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row};
use crate::pages::bag::{BagView, ChoiceView, KindView, item};
use crate::shell::layout::Region;
use crate::skin::space::{BAR, BUTTON, GAP, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, Touch, widget};

/// The sheet of the one used now.
const SHEET: i32 = 176;
/// Its tray.
const TRAY: i32 = 64;
/// A choice's row.
const ROW: i32 = 30;
/// A choice's tray, when there are too many for a row each.
const SMALL: i32 = 40;
/// The foot's height.
const FOOT: i32 = 44;

/// Paints `view` in the page's inside `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(skin: &dyn Skin, view: &BagView, region: &Region, look: &Look, buf: &mut GlyphBuffer) {
    tab_row(skin, &view.tabs, region, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let whole = region.px();
    let top = whole.y + TAB_ROWS * region.cell.1 + 2;
    let foot = Rect::new(whole.x, whole.y + whole.h - FOOT, whole.w, FOOT);
    let count = i32::try_from(view.kinds.len()).unwrap_or(1).max(1);
    let w = (whole.w - (count - 1) * GAP) / count / 2 * 2;
    for ((n, at), kind) in (0..).zip(0u32..).zip(&view.kinds) {
        let r = Rect::new(whole.x + n * (w + GAP), top, w, foot.y - S2 - top);
        column(&mut kit, kind, at, r, look);
    }
    let line = Rect::new(foot.x, foot.y + S2, foot.w, BUTTON);
    let y = kit.middle(Face::Body, line);
    let mut x = kit.text(Face::Body, &view.line_title, line.x + S1, y, Ink::Tan) + S3;
    for (hit, at) in (item::LINE..).zip(&view.lines) {
        let w = kit.button_width(&at.label);
        let press = if at.lit { Press::Main } else { Press::Quiet };
        let r = Rect::new(x, line.y, w, BUTTON);
        kit.button(&at.label, r, press, (widget::CLOTH, hit));
        x += w + S2;
    }
    kit.text_right(
        Face::Note,
        &view.wounds,
        line.x + line.w - S1,
        y + 1,
        Ink::Dim,
    );
}

/// The column of `kind`, the `n`th, over `r`.
// check-text: not a data name, the view's words in the player's language
fn column(kit: &mut Kit<'_>, kind: &KindView, n: u32, r: PxRect, look: &Look) {
    let sheet = Rect::new(r.x, r.y, r.w, SHEET);
    kit.vellum(sheet, false);
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    let end = kit.text(Face::Name, &kind.name, x, r.y + 10, Ink::Script);
    kit.text_right(Face::Note, &kind.left, right, r.y + 14, Ink::ScriptDim);
    debug_assert!(end < right, "a kind's name is short");
    let tray = Rect::new(x, r.y + 38, TRAY, TRAY);
    match &kind.icon {
        Some(icon) => kit.item(&icon.id, false, tray, Rim::Common),
        // None at all, as anything lacking; else none is picked.
        None if kind.need.short => kit.need_tray(&kind.need, tray),
        None => kit.tray(tray, Rim::Empty),
    }
    let left = tray.x + TRAY + GAP;
    let ink = (Face::Body, Ink::Script);
    let end = kit.need_words(&kind.need, &kind.title, ink, (left, r.y + 36), right - left);
    kit.need_hit(
        &kind.need,
        Rect::new(tray.x, tray.y - 2, end - tray.x + S1, TRAY + 2),
    );
    if let Some((ql, band)) = &kind.ql {
        kit.quality_in(Face::Note, *band, ql, (left - 2, r.y + 57), Ink::Script);
    }
    let does = Rect::new(left, r.y + 74, right - left, 44);
    kit.text_wrapped(Face::Note, &kind.does, does, Ink::ScriptDim);
    let foot = Rect::new(x, sheet.y + SHEET - PAD - BUTTON + S2, right - x, BUTTON);
    let wide = kit.button_width(&kind.button.label);
    let button = Rect::new(right - wide, foot.y, wide, BUTTON);
    let press = if kind.button.enabled {
        Press::Quiet
    } else {
        Press::Off
    };
    kit.button(
        &kind.button.label,
        button,
        press,
        (widget::CLOTH, item::USE + n),
    );
    let room = button.x - S3 - x;
    if let Some((what, bar)) = &kind.on {
        let what = kit.fitted(Face::Note, what, room);
        kit.text(Face::Note, &what, x, foot.y - S1, Ink::ScriptDim);
        let at = Rect::new(x, foot.y + 16, room, BAR);
        let left = bar.total.saturating_sub(bar.done);
        kit.bar(at, left.into(), bar.total.into(), Tone::Kept);
        let y = kit.middle(Face::Note, at) - 1;
        kit.text_center(Face::Note, &bar.left, at, y, Ink::Parchment);
    }

    let list = Rect::new(r.x, r.y + SHEET + S2, r.w, r.h - SHEET - S2);
    kit.patch(list, Patch::Rest);
    let mut y = list.y + GAP;
    for line in kit.some_lines(Face::Note, &kind.about, list.w - 2 * GAP, 2) {
        kit.text(Face::Note, &line, list.x + GAP, y, Ink::Dim);
        y += 18;
    }
    y += S1;
    let r = Rect::new(list.x + S2, y, list.w - 2 * S2, list.y + list.h - S2 - y);
    choices(kit, &kind.choices, item::PICK + n * item::EACH, r, look);
}

/// The choices `all` over `r`, the first the hit `first`: a row each; with too
/// many for that, the cures as trays under the others side by side.
fn choices(kit: &mut Kit<'_>, all: &[ChoiceView], first: u32, r: PxRect, look: &Look) {
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let rows = count(all.len()) <= r.h / ROW;
    let plain = count(all.iter().filter(|c| c.icon.is_none()).count()).max(1);
    let (wide, across) = (r.w / plain, (r.w + S1) / (SMALL + S1));
    for ((n, hit), c) in (0..).zip(first..).zip(all) {
        let at = if rows {
            Rect::new(r.x, r.y + n * ROW, r.w, ROW)
        } else if c.icon.is_none() {
            Rect::new(r.x + n * wide, r.y, wide, ROW)
        } else {
            let (line, place) = ((n - plain) / across, (n - plain) % across);
            let (x, y) = (place * (SMALL + S1), ROW + S1 + line * (SMALL + S1));
            Rect::new(r.x + x, r.y + y, SMALL, SMALL)
        };
        match &c.icon {
            Some(icon) if !rows => {
                let down = !c.lit && look.touch(widget::CLOTH, hit) == Touch::Down;
                let tray = Rect::new(at.x, at.y + if down { 2 } else { 0 }, at.w, at.h);
                let rim = if c.lit { Rim::Picked } else { Rim::Common };
                kit.item(&icon.id, false, tray, rim);
            }
            _ => choice_row(kit, c, hit, at, look),
        }
        kit.buf.hit(at, widget::CLOTH, hit);
    }
}

/// The choice `c` over `r`, the hit `hit`.
// check-text: not a data name, the view's words in the player's language
fn choice_row(kit: &mut Kit<'_>, c: &ChoiceView, hit: u32, r: PxRect, look: &Look) {
    if c.lit {
        kit.tag(r, true);
    }
    let down = !c.lit && look.touch(widget::CLOTH, hit) == Touch::Down;
    let r = Rect::new(r.x, r.y + if down { 2 } else { 0 }, r.w, r.h);
    let mut x = r.x + S2;
    if let Some(icon) = &c.icon {
        kit.icon(&icon.id, false, Rect::new(x, r.y + 3, 24, 24));
        x += 24 + S2;
    }
    let right = r.x + r.w - GAP;
    let y = kit.middle(Face::Body, r);
    let ink = if c.lit { Ink::Parchment } else { Ink::Text };
    kit.text_right(Face::Body, &c.count, right, y, ink);
    let room = right - kit.width(Face::Body, &c.count) - S2 - x;
    let name = kit.fitted(Face::Body, &c.name, room);
    kit.text(Face::Body, &name, x, y, ink);
}
