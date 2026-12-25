//! The painter of the sidebar, a strap of dark hide down the left
//! (`docs/design/look.md`, *The shell*): the game's name, the rows of its
//! window (each a hit, `SIDEBAR`, whose item is the row's index), its
//! scroll bar when it has more, the guide's note ([`super::guide`]) while
//! there is one, and the characteristics side by side at its foot.
//!
//! A group row is its fold mark, its name and a rule; a page row its icon,
//! its name and its lead skill's whole points, the skill's fraction in a
//! line under the name. A page that can't be used yet is dim, a padlock in its
//! level's place; a shut group of such pages has a padlock and their count. The page shown is on a stitched tag; the page
//! where something runs has a glowing stud before its icon.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::space::{S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Skin, widget};
use crate::view::sidebar::{RowKind, SidebarParts, SidebarRow, SidebarView};
use crate::view::{GuideView, Level};

/// The strap's cut edge at its right, stitches and all, and what a row
/// leaves free at its left.
const EDGE: i32 = 14;
/// What a page's row keeps at its left for the light of what runs there.
const LAMP: i32 = 18;
/// A padlock's width.
const LOCK: i32 = 14;
/// A row from this tall has its icon twice as large.
const TALL: i32 = 32;

/// Paints `view` in `region`.
// check-text: not a data name, the view's words in the player's language
pub fn paint(
    skin: &dyn Skin,
    view: &SidebarView,
    guide: Option<&GuideView>,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    let parts = SidebarParts::of(region, guide.is_some());
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    kit.strap(r);
    // The strap's edge: a lit cut, then its stitches.
    kit.fill(Rect::new(r.x + r.w - 6, r.y, 2, r.h), Ink::Edge);
    kit.fill(Rect::new(r.x + r.w - 4, r.y, 4, r.h), Ink::Shade);
    for y in (r.y + 6..r.y + r.h - 6).step_by(12) {
        kit.fill(Rect::new(r.x + r.w - EDGE, y, 2, 8), Ink::Tag);
    }
    let inside = Rect::new(r.x + S2, r.y, (r.w - S2 - EDGE - S1).max(0), r.h);

    let top = parts.title.px();
    let name = Rect::new(inside.x, top.y + S1, inside.w, top.h);
    let face = if kit.width(Face::Head, &view.title) <= inside.w {
        Face::Head
    } else {
        Face::Name
    };
    let title = kit.fitted(face, &view.title, inside.w);
    kit.text_center(face, &title, name, kit.middle(face, name), Ink::Copper);
    kit.rule(inside.x + S1, top.y + top.h + S1, inside.w - S2);

    let list = super::scroll::paint(skin, Bar::Sidebar, view.scroll, &parts.list, look, buf).px();
    let mut kit = Kit::new(skin, look, buf);
    // With a scroll bar the rows end before it, on the strap's inside.
    let right = (list.x + list.w).min(inside.x + inside.w);
    let step = parts.row_px(view.rows.len());
    let first = usize::from(view.scroll.first);
    let shown = usize::from(view.scroll.shown);
    let mut y = list.y;
    // cut: it scrolls.
    for (n, row) in view.rows.iter().enumerate().skip(first).take(shown) {
        let at = Rect::new(inside.x, y, right - inside.x, step);
        match row.kind {
            RowKind::Group => group(&mut kit, row, at),
            RowKind::Page | RowKind::Fixed => page(&mut kit, row, at),
        }
        let item = u32::try_from(n).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::SIDEBAR, item);
        y += step;
    }

    if let Some(guide) = guide {
        let r = parts.guide.px();
        let r = Rect::new(inside.x, r.y, inside.w, r.h);
        super::guide::paint(skin, guide, r, look, buf);
    }
    let mut kit = Kit::new(skin, look, buf);
    let foot = parts.footer.px();
    kit.rule(inside.x + S1, foot.y - S2, inside.w - S2);
    let sets = i32::try_from(view.chars.len()).unwrap_or(1).max(1);
    let w = inside.w / sets;
    for (n, set) in (0..).zip(&view.chars) {
        let at = Rect::new(inside.x + n * w, foot.y, w, foot.h);
        kit.text_center(Face::Note, &set.name, at, foot.y, Ink::Dim);
        kit.text_center(Face::Body, &set.text, at, foot.y + 19, Ink::Parchment);
    }
}

/// A group's row over `r`: its fold mark, its name, a rule.
// check-text: not a data name, the view's words in the player's language
fn group(kit: &mut Kit<'_>, row: &SidebarRow, r: PxRect) {
    let mid = r.y + r.h / 2 + 2;
    // A triangle, pointing down when it is open and right when folded.
    for step in 0..4 {
        let long = 8 - 2 * step;
        let mark = if row.open == Some(false) {
            Rect::new(r.x + 4 + step * 2, mid - long / 2, 2, long)
        } else {
            Rect::new(r.x + 4 + step, mid - 3 + step * 2, long, 2)
        };
        kit.fill(mark, Ink::Dim);
    }
    let line = kit.line_height(Face::Note);
    let mut right = r.x + r.w - S1;
    if let Some(count) = row.shut {
        let at = r.x + r.w - S3 + 2 - LOCK;
        kit.padlock(at, mid - 9, 1);
        let y = kit.middle(Face::Body, r) + 1;
        right = kit.text_right(Face::Body, &count.to_string(), at - S1 - 2, y, Ink::Tan) - S2;
    }
    if !row.mark.is_empty() {
        right -= kit.mark_width(&row.mark);
        kit.mark(&row.mark, right + S1, Rect::new(r.x, mid - 9, r.w, 18));
    }
    if row.active {
        right -= S3;
        kit.glow(right + 9, mid, 40, 210);
        kit.stud(right + 3, mid - 6);
    } else if row.ready {
        right -= S3;
        kit.fill(Rect::new(right + 5, mid - 3, 6, 6), Ink::Ochre);
    }
    kit.section(&row.name, r.x + S3 + 2, mid - line / 2 - 1, right);
}

/// A page's row over `r`.
// check-text: not a data name, the view's words in the player's language
fn page(kit: &mut Kit<'_>, row: &SidebarRow, r: PxRect) {
    if row.current {
        kit.tag(Rect::new(r.x, r.y + 1, r.w, r.h - 2), true);
    }
    let tall = r.h >= TALL;
    let side = if tall { 32 } else { 16 };
    let icon = Rect::new(r.x + LAMP, r.y + (r.h - side) / 2, side, side);
    kit.icon(&row.icon.id, row.locked.is_some(), icon);
    let x = icon.x + side + 6;
    let mut end = r.x + r.w - S3 + 2;
    // The line under the name takes its foot.
    let line = row.level.is_some() && row.mark.is_empty() && row.locked.is_none();
    let lift = i32::from(line) * if tall { 3 } else { 1 };
    let y = kit.middle(Face::Body, r) - lift;
    if !row.mark.is_empty() {
        // In its level's place, which says little yet.
        end = r.x + r.w - kit.mark_width(&row.mark) - 2;
        kit.mark(&row.mark, end + S1, r);
    } else if row.locked.is_some() {
        kit.padlock(end - LOCK, r.y + (r.h - 18) / 2, 1);
        end -= LOCK + S2;
    } else if let Some(level) = row.level {
        let ink = if row.current {
            Ink::Ochre
        } else {
            Ink::Parchment
        };
        let whole = level.whole.to_string();
        end = kit.text_right(Face::Body, &whole, end, y, ink) - S2;
        if line {
            let done = u64::from(level.micro);
            let w = r.x + r.w - 46 - x;
            let low = if tall { 9 } else { 3 };
            kit.line(x, r.y + r.h - low, w, done, u64::from(Level::SCALE));
        }
    }
    let ink = match (row.current, &row.locked) {
        (true, _) => Ink::Parchment,
        (false, None) => Ink::Tan,
        (false, Some(_)) => Ink::Dim,
    };
    let name = kit.fitted(Face::Body, &row.name, end - x);
    kit.text(Face::Body, &name, x, y, ink);
    let mid = r.y + r.h / 2;
    if row.active {
        kit.glow(r.x + 11, mid, 56, 210);
        kit.stud(r.x + 5, mid - 6);
    } else if row.ready {
        // Something waits: a small square before its icon, unlit.
        kit.fill(Rect::new(r.x + 8, mid - 3, 6, 6), Ink::Ochre);
    }
}
