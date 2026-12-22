//! What the pointer is over, lit (ADR-0011: hover takes the place of a
//! keyboard's focus): a card or a slot by a line round it, a row, a tab
//! or a button by a wash of light. Painted last, from the hits the
//! painters recorded, so everything a click reaches lights up without its
//! painter knowing.

use shuyi::prelude::{GlyphBuffer, Rect};

use crate::shell::modal::hit;
use crate::skin::{Ink, Kit, Look, Skin, motion, widget};
use crate::view::HoverRef;
use crate::view::header::COINS;

/// How strong the wash is.
const WASH: u8 = 44;
/// How strong it is inside a line.
const FAINT: u8 = 18;

/// The ticks from one breath of the guide's light to the next.
const BREATH: u64 = 96;

/// Lights `aim`, what the guide says to click next: a copper line round it
/// that comes and goes.
pub fn aim(skin: &dyn Skin, aim: HoverRef, look: &Look, buf: &mut GlyphBuffer) {
    let Some(at) = buf.hits().iter().rev().find(|h| aim.is(h)).map(|h| h.rect) else {
        return;
    };
    let lit = 40 + motion::pulse(look.now(), BREATH, 150);
    let mut kit = Kit::new(skin, look, buf).over();
    kit.sheen(at, u8::try_from(lit / 4).unwrap_or(0));
    let ink = if lit > 120 { Ink::Lit } else { Ink::Copper };
    let round = Rect::new(at.x - 2, at.y - 2, at.w + 4, at.h + 4);
    kit.edge(round, ink);
    kit.glow(
        at.x,
        at.y + at.h / 2,
        72,
        u8::try_from(lit).unwrap_or(u8::MAX),
    );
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
    let mut kit = Kit::new(skin, look, buf);
    match found.widget {
        widget::CARD | widget::SLOT => {
            kit.sheen(found.rect, FAINT);
            kit.outline(found.rect);
        }
        widget::HEADER if found.item == 0 || found.item == COINS => {}
        widget::MODAL if matches!(found.item, hit::BOX | hit::OUTSIDE) => {}
        _ => kit.sheen(found.rect, WASH),
    }
}
