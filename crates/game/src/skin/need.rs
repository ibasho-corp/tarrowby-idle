//! The one look of something needed (ticket 0615), on every page: its icon
//! in a tray, empty and marked while there is too little of it, its name, and
//! how many are held with the small arrow of a link. The whole of it is one
//! `NEED` hit, which leads to where the thing is had
//! (`pages::need`), whether it lacks or not.
//!
//! [`Kit::need`] paints it with its name and count, [`Kit::need_row`] the same in
//! one line, [`Kit::need_line`] a line
//! of words that leads there, [`Kit::need_tray`] the tray alone, and
//! [`Kit::need_hit`] makes any other painting of it the link.

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::space::S2;
use super::{Face, Ink, Kit, Rim, widget};
use crate::pages::need::NeedView;

/// The least height of something needed whose count takes two lines.
pub const THREE: i32 = 50;

/// What something needed is painted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// The leather of a patch.
    Leather,
    /// The pale sheet.
    Vellum,
}

impl On {
    /// The ink of what lacks and stands out, and of what is there.
    const fn inks(self) -> (Ink, Ink) {
        match self {
            On::Leather => (Ink::Parchment, Ink::Tan),
            On::Vellum => (Ink::Script, Ink::ScriptDim),
        }
    }
}

impl Kit<'_> {
    /// `need` over `r`: a tray `side` wide in its middle, beside it the name
    /// over the count. In a narrow place the count takes two lines, what is
    /// needed and what there is, or where `r` is low too ([`THREE`]) the
    /// first half stands before the name.
    // check-text: not a data name, the view's words in the player's language
    pub fn need(&mut self, need: &NeedView, side: i32, r: PxRect, on: On) {
        let tray = Rect::new(r.x, r.y + (r.h - side) / 2 / 2 * 2, side, side);
        self.need_tray(need, tray);
        let (short, held) = on.inks();
        let x = tray.x + side + S2;
        let room = r.x + r.w - S2 - x;
        // Where it is had is said where there is room for it.
        let fits = |words: &str| self.link_width(Face::Note, words) <= room;
        let words = if need.short && fits(&need.full) {
            &need.full
        } else {
            &need.count
        };
        let halves = !need.has.is_empty() && !fits(words);
        let three = halves && r.h >= THREE;
        // In a low place its lines stand closer.
        let (step, lines) = match (three, r.h < 38) {
            (true, _) => (16, 3),
            (false, true) => (17, 2),
            (false, false) => (19, 2),
        };
        let top = r.y + (r.h - 19 - step * (lines - 1)) / 2;
        let name = if halves && !three {
            &need.amount
        } else {
            &need.name
        };
        let name = self.fitted(Face::Note, name, room);
        self.text(Face::Note, &name, x, top, short);
        let ink = if need.short { short } else { held };
        let (mut words, mut y) = (words, top + step);
        if three {
            self.text(Face::Note, &need.takes, x, y, ink);
            y += step;
        }
        if halves {
            words = &need.has;
        }
        self.need_words(need, words, (Face::Note, ink), (x, y), room);
        self.need_hit(need, Rect::new(r.x, r.y, r.w - S2, r.h));
    }

    /// `need` in the one line `r`, where there is little room: its icon small,
    /// how many it takes and its name, and at the right how many are held.
    // check-text: not a data name, the view's words in the player's language
    pub fn need_row(&mut self, need: &NeedView, r: PxRect, on: On) {
        let (stands_out, held) = on.inks();
        let y = self.middle(Face::Note, r);
        let icon = Rect::new(r.x, r.y + (r.h - 16) / 2, 16, 16);
        self.icon(&need.icon.id, need.short, icon);
        let ink = match (need.short, on) {
            (false, _) => held,
            (true, On::Leather) => Ink::Danger,
            (true, On::Vellum) => Ink::ScriptDanger,
        };
        let (name, count) = if need.has.is_empty() {
            (&need.name, &need.count)
        } else {
            (&need.amount, &need.has)
        };
        let x = icon.x + icon.w + S2;
        let mark = if need.chosen { 18 + S2 } else { 0 };
        let wide = |face| {
            if need.leads() {
                self.link_width(face, count)
            } else {
                self.width(face, count)
            }
        };
        // Both smaller where the name has no room beside the count.
        let all = x + self.width(Face::Note, name) + mark + S2 + wide(Face::Note);
        let face = if all > r.x + r.w {
            Face::Small
        } else {
            Face::Note
        };
        let wide = wide(face);
        let from = r.x + r.w - wide;
        self.need_words(need, count, (face, ink), (from, y), wide);
        let name = self.fitted(face, name, from - S2 - mark - x);
        let end = self.text(face, &name, x, y, stands_out);
        if need.chosen {
            self.sieve(end + S2, r.y + (r.h - 16) / 2);
        }
        self.need_hit(need, r);
    }

    /// The tray of `need` over `r`: empty, its icon dim and marked, while
    /// there is too little of it.
    pub fn need_tray(&mut self, need: &NeedView, r: PxRect) {
        self.help_tray(need, r);
        if need.short {
            self.lack(r);
        }
    }

    /// [`Kit::need_tray`] of what only helps: never marked, as nothing is wrong
    /// without it.
    pub fn help_tray(&mut self, need: &NeedView, r: PxRect) {
        let rim = if need.short { Rim::Empty } else { Rim::Common };
        self.item(&need.icon.id, need.short, r, rim);
        if need.chosen {
            self.chosen(r);
        }
    }

    /// `words` about `need` from `(x, y)`, no wider than `width`, with a
    /// link's arrow where it leads somewhere. Says where they end. Small words too
    /// long for that are smaller still before they are cut.
    pub fn need_words(
        &mut self,
        need: &NeedView,
        words: &str,
        (face, ink): (Face, Ink),
        (x, y): (i32, i32),
        width: i32,
    ) -> i32 {
        let faces = match face {
            Face::Note => &[Face::Note, Face::Small][..],
            _ => &[face],
        };
        if !need.leads() {
            let (face, words) = self.fitted_in(faces, words, width);
            return self.text(face, &words, x, y, ink);
        }
        let arrow = self.link_width(face, "");
        let (face, words) = self.fitted_in(faces, words, width - arrow);
        self.link(face, &words, (x, y), ink)
    }

    /// [`Kit::need_words`], a hit as they are: the line that says why
    /// something can't be done. With no `need` they are words alone.
    pub fn need_line(
        &mut self,
        need: Option<&NeedView>,
        words: &str,
        (face, ink): (Face, Ink),
        (x, y): (i32, i32),
        width: i32,
    ) -> i32 {
        let Some(need) = need else {
            let words = self.fitted(face, words, width);
            return self.text(face, &words, x, y, ink);
        };
        let end = self.need_words(need, words, (face, ink), (x, y), width);
        let tall = self.line_height(face);
        self.need_hit(need, Rect::new(x - 4, y - 2, end - x + 8, tall + 4));
        end
    }

    /// [`Kit::need_line`] as a paragraph `r.w` wide from `r`'s top, no more lines
    /// than `r` holds: the arrow stands after the last. Says how tall it is.
    pub fn need_wrapped(
        &mut self,
        need: Option<&NeedView>,
        words: &str,
        (face, ink): (Face, Ink),
        r: PxRect,
    ) -> i32 {
        let Some(need) = need.filter(|need| need.leads()) else {
            return self.text_wrapped(face, words, r, ink);
        };
        let step = self.line_height(face);
        let most = usize::try_from(r.h / step.max(1)).unwrap_or(0);
        let lines = self.some_lines(face, words, self.need_room(Some(need), r.w), most);
        let (mut y, mut end) = (r.y, r.x);
        for (n, line) in (1..).zip(&lines) {
            end = end.max(if n == lines.len() {
                self.link(face, line, (r.x, y), ink)
            } else {
                self.text(face, line, r.x, y, ink)
            });
            y += step;
        }
        self.need_hit(
            need,
            Rect::new(r.x - 4, r.y - 2, end - r.x + 8, y - r.y + 4),
        );
        y - r.y
    }

    /// What is left of `width` for the words of a line about `need`, beside
    /// its arrow.
    pub fn need_room(&self, need: Option<&NeedView>, width: i32) -> i32 {
        let leads = need.is_some_and(NeedView::leads);
        width
            - if leads {
                self.link_width(Face::Note, "")
            } else {
                0
            }
    }

    /// Makes `at` the link to where `need` is had, if it is anywhere.
    pub fn need_hit(&mut self, need: &NeedView, at: PxRect) {
        if need.leads() {
            self.link_to(at, (widget::NEED, need.hit));
        }
    }
}
