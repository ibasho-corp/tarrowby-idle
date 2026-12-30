//! What the pointer is over, lit (ADR-0011: hover takes the place of a
//! keyboard's focus): a card or a slot by a line round it, a row, a tab
//! or a button by a wash of light. Painted last, from the hits the
//! painters recorded, so everything a click reaches lights up without its
//! painter knowing.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::combat::CONDITION;
use crate::shell::modal::hit;
use crate::skin::{Ink, Kit, Look, Skin, motion, widget};
use crate::view::HoverRef;
use crate::view::header::{COINS, LINK, MEAL, PRICE, SKILL};

/// How strong the wash is.
const WASH: u8 = 44;
/// How strong it is inside a line.
const FAINT: u8 = 18;

/// The ticks from one breath of the guide's light to the next.
const BREATH: u64 = 96;

/// Lights `aim`, what the guide says to click next: a copper line round it
/// that comes and goes, or in a row of the sidebar an arrow. A book has the line
/// alone, and one out of sight leaves it to the first that is seen.
pub fn aim(skin: &dyn Skin, aim: HoverRef, look: &Look, buf: &mut GlyphBuffer) {
    let book = aim.widget == widget::ALMANAC.0;
    let hits = buf.hits().iter();
    let found = hits.clone().rev().find(|h| aim.is(h));
    let found = found.or_else(|| hits.clone().find(|h| book && h.widget == widget::ALMANAC));
    let Some(at) = found.map(|h| h.rect) else {
        return;
    };
    let lit = 40 + motion::pulse(look.now(), BREATH, 150);
    let mut kit = Kit::new(skin, look, buf).over();
    if aim.widget == widget::SIDEBAR.0 {
        // A row has no room for a line round it, which would read as a
        // second page picked: light in the row, and an arrow that nudges it.
        kit.sheen(at, u8::try_from(lit / 3).unwrap_or(0));
        let nudge = motion::pulse(look.now(), BREATH / 2, 2) * 2;
        let (x, mid) = (at.x + 4 + nudge, at.y + at.h / 2);
        kit.glow(x + 4, mid, 48, u8::try_from(lit).unwrap_or(u8::MAX));
        // Each step of it, first with a dark rim on every side, then lit.
        for (rim, ink) in [(2, Ink::Shade), (0, Ink::Lit)] {
            for step in 0..4 {
                let half = 7 - 2 * step;
                let bar = Rect::new(x + 2 * step, mid - half, 2, 2 * half);
                kit.fill(grown(bar, rim), ink);
            }
        }
        return;
    }
    let ink = if lit > 120 { Ink::Lit } else { Ink::Copper };
    if book {
        // Clear of the mark, which stays as it is.
        kit.edge(grown(at, 4), ink);
        return;
    }
    kit.sheen(at, u8::try_from(lit / 4).unwrap_or(0));
    kit.edge(grown(at, 2), ink);
    kit.glow(
        at.x,
        at.y + at.h / 2,
        72,
        u8::try_from(lit).unwrap_or(u8::MAX),
    );
}

/// `r`, `by` pixels larger on every side.
fn grown(r: PxRect, by: i32) -> PxRect {
    Rect::new(r.x - by, r.y - by, r.w + 2 * by, r.h + 2 * by)
}

/// Lights what `look`'s pointer is over in the frame painted in `buf`.
pub fn paint(skin: &dyn Skin, look: &Look, buf: &mut GlyphBuffer) {
    let Some(over) = look.over() else {
        return;
    };
    let found = buf.hits().iter().rev().find(|h| over.is(h)).copied();
    let Some(found) = found else {
        return;
    };
    // A link's row lights less than a button.
    let quiet = buf
        .hits()
        .iter()
        .any(|h| (h.widget, h.item) == (widget::HEADER, LINK) && h.rect == found.rect);
    let mut kit = Kit::new(skin, look, buf);
    match found.widget {
        widget::CARD | widget::SLOT => {
            kit.sheen(found.rect, FAINT);
            kit.outline(found.rect);
        }
        widget::HEADER if matches!(found.item, 0 | COINS | MEAL | SKILL | PRICE..) => {}
        // It only tells of itself.
        widget::BUTTON if found.item == CONDITION => {}
        // Its own painter lights it, by its shape.
        widget::YARD => {}
        // Beside the grove's open list: a click there only closes it.
        widget::GROVE if found.item == crate::pages::grove::item::CLOSE => {}
        widget::MODAL if matches!(found.item, hit::BOX | hit::OUTSIDE) => {}
        _ if quiet => kit.sheen(found.rect, FAINT),
        _ => kit.sheen(found.rect, WASH),
    }
}
