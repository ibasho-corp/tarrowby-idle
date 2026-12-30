//! The painter of the rock face (`docs/design/look.md`): the card of what is
//! worked now, and beside it a patch of leather with the chance of a vein in
//! large figures, or what is left of the vein being mined, the switch that mines
//! veins as they are found, and a row for every ore. A vein just uncovered
//! breaks open in the card's picture: chips fly and the ore rises out of a
//! light.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::pages::cards::CardsView;
use crate::pages::veins::{OreRow, RockView, item};
use crate::skin::space::{BAR, METER, PAD, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Skin, Tone, widget};

/// The card's width beside the ores.
const CARD: i32 = 320;
/// An ore's row, lower when there are many.
const ROW: i32 = 26;
/// The figures over the rows.
const HEAD: i32 = 88;
/// A switch's mark.
const MARK: (i32, i32) = (44, 20);
/// How long a vein takes to break open, in steps.
const BURST: i32 = 90;

/// Paints the rock face over `r`, `card` painting the card at its place.
pub fn paint(
    skin: &dyn Skin,
    (view, rock): (&CardsView, &RockView),
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
    card: impl FnOnce(usize, PxRect, &mut GlyphBuffer),
) {
    let at = Rect::new(r.x + 4, r.y + 4, CARD, (r.h - 8) / 2 * 2);
    card(rock.shown, at, buf);
    if let (Some(age), Some(shown)) = (rock.fresh, view.cards.get(rock.shown)) {
        // The picture's place on a tall card.
        let picture = Rect::new(at.x + 12, at.y + 12, at.w - 24, 172);
        burst(
            &mut Kit::new(skin, look, buf).over(),
            &shown.icon.id,
            age,
            picture,
        );
    }
    let x = at.x + at.w + 12;
    let list = Rect::new(x, at.y, r.x + r.w - 4 - x, at.h);
    let mut kit = Kit::new(skin, look, buf);
    kit.patch(list, Patch::Plain);
    let inside = Rect::new(list.x + PAD, list.y + S3, list.w - 2 * PAD, list.h - 2 * S3);
    head(
        &mut kit,
        rock,
        Rect::new(inside.x, inside.y, inside.w, HEAD),
    );
    let mut y = inside.y + HEAD;
    let cols = Cols::of(inside);
    let lines = i32::try_from(rock.ores.len()).unwrap_or(1);
    let tall = ((inside.h - HEAD) / lines.max(1)).min(ROW);
    for (n, ore) in (0u32..).zip(&rock.ores) {
        row(&mut kit, ore, n, &cols, (y, tall));
        y += tall;
    }
}

/// Where the parts of a row stand.
struct Cols {
    /// The row's left edge and its width.
    x: i32,
    w: i32,
    /// The ore's vein: its bar or its words, and their width.
    vein: (i32, i32),
    /// How many were found, ending here.
    found: i32,
    /// The Mine button.
    button: i32,
    /// The switch.
    look: i32,
}

impl Cols {
    fn of(r: PxRect) -> Cols {
        let look = r.x + r.w - MARK.0;
        let button = look - S3 - 72;
        let found = button - S2;
        let vein = r.x + 190;
        Cols {
            x: r.x,
            w: r.w,
            vein: (vein, found - 76 - vein),
            found,
            button,
            look,
        }
    }
}

/// The chance or the vein's bar, the switch, and the columns' heads, over `r`.
// check-text: not a data name, the view's words in the player's language
fn head(kit: &mut Kit<'_>, rock: &RockView, r: PxRect) {
    let end = kit.text(Face::Head, &rock.chance, r.x, r.y - 4, Ink::Parchment) + S3;
    let (words, state, on) = &rock.mine;
    let wide = kit.width(Face::Body, words) + S2 + MARK.0;
    let switch = Rect::new(r.x + r.w - wide, r.y + 2, wide, 24);
    let middle = kit.middle(Face::Body, switch);
    let ink = if *on { Ink::Parchment } else { Ink::Dim };
    kit.text(Face::Body, words, switch.x, middle, ink);
    let mark = Rect::new(r.x + r.w - MARK.0, switch.y + 2, MARK.0, MARK.1);
    tag(kit, mark, *on, state);
    kit.buf.hit(switch, widget::BUTTON, item::MINE);

    let room = switch.x - S3 - end;
    let title = kit.fitted(Face::Name, &rock.title, room);
    kit.text(Face::Name, &title, end, r.y + 4, Ink::Tan);
    let mut y = r.y + 30;
    if let Some((left, size)) = rock.left {
        kit.bar(
            Rect::new(r.x, y, r.w, BAR),
            left.into(),
            size.into(),
            Tone::Kept,
        );
        y += BAR - 1;
        kit.text(Face::Note, &rock.note, r.x, y, Ink::Dim);
    } else {
        let lines = Rect::new(r.x, y, r.w, 40);
        kit.text_wrapped(Face::Note, &rock.note, lines, Ink::Dim);
    }
    let cols = Cols::of(r);
    let y = r.y + r.h - 24;
    let [ore, vein, look] = &rock.heads;
    kit.text(Face::Note, ore, r.x, y, Ink::Tan);
    kit.text(Face::Note, vein, cols.vein.0, y, Ink::Tan);
    kit.text_right(Face::Note, look, r.x + r.w, y, Ink::Tan);
    kit.rule(r.x, r.y + r.h - 5, r.w);
}

/// A switch's mark over `r`.
fn tag(kit: &mut Kit<'_>, r: PxRect, on: bool, state: &str) {
    kit.tag(r, on);
    let ink = if on { Ink::Moss } else { Ink::Ash };
    let y = kit.middle(Face::Note, r) - 1;
    kit.text_center(Face::Note, state, r, y, ink);
}

/// The row of `ore`, the `n`th, from `y`.
// check-text: not a data name, the view's words in the player's language
fn row(kit: &mut Kit<'_>, ore: &OreRow, n: u32, cols: &Cols, (y, tall): (i32, i32)) {
    let line = Rect::new(cols.x, y, cols.w, tall);
    if ore.active {
        kit.fill(Rect::new(line.x - S2, y, line.w + 2 * S2, tall), Ink::Shade);
    }
    let shut = ore.locked.is_some() || (!ore.look.0 && ore.open.is_none());
    let ink = if shut { Ink::Dim } else { Ink::Parchment };
    kit.icon(
        &ore.icon.id,
        false,
        Rect::new(line.x, y + (tall - 24) / 2, 24, 24),
    );
    let middle = kit.middle(Face::Body, line);
    let room = cols.vein.0 - line.x - 32 - S1;
    let name = kit.fitted(Face::Body, &ore.name, room);
    kit.text(Face::Body, &name, line.x + 32, middle, ink);

    let (x, w) = cols.vein;
    let note = kit.middle(Face::Note, line);
    if let Some((left, size)) = ore.open {
        let bar = Rect::new(x, y + (tall - METER) / 2, w / 2, METER);
        kit.bar(bar, left.into(), size.into(), Tone::Kept);
        let words = kit.fitted(Face::Note, &ore.text, w / 2 - S2);
        kit.text(Face::Note, &words, x + w / 2 + S2, note, Ink::Parchment);
    } else {
        let words = kit.fitted(Face::Note, &ore.text, w);
        kit.text(
            Face::Note,
            &words,
            x,
            note,
            if shut { Ink::Dim } else { Ink::Tan },
        );
    }
    kit.text_right(Face::Note, &ore.found, cols.found, note, Ink::Dim);
    if ore.locked.is_none() {
        let mark = Rect::new(cols.look, y + (tall - MARK.1) / 2, MARK.0, MARK.1);
        tag(kit, mark, ore.look.0, &ore.look.1);
        kit.buf.hit(mark, widget::BUTTON, item::LOOK + n);
    } else {
        let at = cols.look + (MARK.0 - 14) / 2;
        kit.padlock(at, y + (tall - 18) / 2, 1);
    }
    if let Some(button) = &ore.button {
        // Too low for a button of full height.
        let at = Rect::new(cols.button, y + (tall - MARK.1) / 2, 72, MARK.1);
        kit.tag(at, button.enabled && button.lit);
        let ink = match (button.enabled, button.lit) {
            (false, _) => Ink::Ash,
            (true, true) => Ink::Ochre,
            (true, false) => Ink::Parchment,
        };
        let top = kit.middle(Face::Note, at) - 1;
        kit.text_center(Face::Note, &button.label, at, top, ink);
        let card = u32::try_from(ore.card).unwrap_or(u32::MAX);
        kit.buf.hit(at, widget::CARD, card);
    }
    let icon = Rect::new(line.x, y + (tall - 24) / 2, 24, 24);
    kit.book(ore.icon.book, icon);
}

/// A vein `age` steps after it was uncovered, in the picture over `r`: a light,
/// chips of rock flying from it, and the ore rising.
fn burst(kit: &mut Kit<'_>, icon: &str, age: u32, r: PxRect) {
    let age = i32::try_from(age).unwrap_or(BURST);
    if age >= BURST {
        return;
    }
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h * 3 / 5);
    let fade = u8::try_from((BURST - age) * 220 / BURST).unwrap_or(0);
    kit.glow(cx, cy, 60 + age, fade);
    // Eight chips, each its own way, falling as they fly.
    for (n, (dx, dy)) in (0i32..).zip([
        (-7, -5),
        (-5, -8),
        (-2, -9),
        (2, -10),
        (4, -8),
        (6, -6),
        (8, -4),
        (-9, -3),
    ]) {
        let x = cx + dx * age / 6;
        let y = cy + dy * age / 6 + age * age / 160;
        let side = 4 + 2 * (n % 3);
        let chip = Rect::new(x, y, side, side);
        let inside = x >= r.x && y >= r.y && x + side <= r.x + r.w && y + side <= r.y + r.h;
        if inside {
            kit.fill(chip, if n % 2 == 0 { Ink::Ash } else { Ink::Iron });
        }
    }
    let rise = age.min(30);
    let side = 32 + rise * 16 / 30;
    let ore = Rect::new(cx - side / 2, cy - side / 2 - rise, side, side);
    kit.icon(icon, false, ore);
}
