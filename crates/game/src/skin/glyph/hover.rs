//! What the pointer is over, lit (ADR-0011: hover takes the place of a
//! keyboard's focus): a card or a slot by a line round it, a row, a tab
//! or a button by a wash of light. Painted last, from the hits the
//! painters recorded, so everything a click reaches lights up without its
//! painter knowing.

use shuyi::prelude::GlyphBuffer;

use crate::shell::modal::hit;
use crate::skin::{Kit, Look, Skin, widget};
use crate::view::header::MENU;

/// How strong the wash is.
const WASH: u8 = 44;
/// How strong it is inside a line.
const FAINT: u8 = 18;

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
        widget::HEADER if found.item != MENU => {}
        widget::MODAL if matches!(found.item, hit::BOX | hit::OUTSIDE) => {}
        _ => kit.sheen(found.rect, WASH),
    }
}
