//! The letters the game is set in ([`Face`]): two open families baked to
//! hard-edged pixels at eight sizes (`files/fonts/`, from `files-src/` by
//! `cargo shuyi text-font`; `docs/design/look.md`, *Letters*). A look
//! with none (a test's) prints in the console's cells instead.

use shuyi::assets::font::FontTable;
use shuyi::assets::format::Formats;
use shuyi::assets::image::ImageTable;
use shuyi::prelude::{Bundle, ContentError};
use shuyi::ui::frame::PxRect;
use shuyi::ui::frame::text::{TextStyle, layout};

use super::kit::Metal;
use crate::fmt::COIN_MARKS;

/// A size and family of letters, by what it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// 88: the game's name, on its title.
    Title,
    /// 44: a page's name.
    Display,
    /// 30: a modal's or a picked item's name, a whole level.
    Head,
    /// 22: a card's name, a gain.
    Name,
    /// 18: a button, a tab.
    Action,
    /// 17: numbers and sentences.
    Body,
    /// 15: labels, hints.
    Note,
    /// 13: the names on the bank's trays.
    Small,
}

impl Face {
    /// Every face, largest first.
    pub const ALL: [Face; 8] = [
        Face::Title,
        Face::Display,
        Face::Head,
        Face::Name,
        Face::Action,
        Face::Body,
        Face::Note,
        Face::Small,
    ];

    /// Its font's id in the game's files.
    // check-text: not player text, the fonts' files
    pub const fn id(self) -> &'static str {
        match self {
            Face::Title => "fonts/display_88",
            Face::Display => "fonts/display_44",
            Face::Head => "fonts/display_30",
            Face::Name => "fonts/display_22",
            Face::Action => "fonts/display_18",
            Face::Body => "fonts/body_17",
            Face::Note => "fonts/body_15",
            Face::Small => "fonts/body_13",
        }
    }
}

/// Between a count and its coin.
pub(super) const COIN_GAP: i32 = 3;

/// `text` cut after each coin in it ([`COIN_MARKS`]): the letters before one, and what it
/// is of; the last letters have none.
pub(super) fn pieces(text: &str) -> impl Iterator<Item = (&str, Option<Metal>)> {
    text.split_inclusive(COIN_MARKS).map(|piece| {
        let last = piece.chars().next_back();
        let metal = last.and_then(|last| {
            let at = COIN_MARKS.iter().position(|mark| *mark == last)?;
            Metal::ALL.get(at).copied()
        });
        (piece.trim_end_matches(COIN_MARKS), metal)
    })
}

/// The game's fonts, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Type {
    fonts: FontTable,
}

impl Type {
    /// Every face's font from the game's files.
    pub fn load(bundle: &Bundle, images: &ImageTable) -> Result<Type, Vec<ContentError>> {
        let ids = Face::ALL.map(Face::id);
        let fonts = FontTable::load(bundle, &Formats::standard(), images, &ids)?;
        Ok(Type { fonts })
    }

    /// `face`'s font, and a plain style in it, if there is one.
    pub fn font(&self, face: Face) -> Option<(&shuyi::assets::font::Face, TextStyle)> {
        let id = self.fonts.id(face.id())?;
        Some((self.fonts.get(id)?, TextStyle::new(id)))
    }

    /// How wide `text` is in `face`, in pixels; `cell` wide a character
    /// with no font.
    pub fn width(&self, face: Face, text: &str, cell: i32) -> i32 {
        let plain = |text: &str| match self.font(face) {
            Some((font, style)) => layout(font, text, &style).rect.w,
            None => i32::try_from(text.chars().count())
                .unwrap_or(i32::MAX)
                .saturating_mul(cell),
        };
        let coin = |metal: Metal| COIN_GAP + metal.side();
        let all = pieces(text).map(|(words, metal)| plain(words) + metal.map_or(0, coin));
        all.sum()
    }

    /// The pixels `text` covers in `face` from its line's top left; `cell` a
    /// character with no font.
    pub fn ink(&self, face: Face, text: &str, cell: (i32, i32)) -> PxRect {
        let whole = |line| PxRect::new(0, 0, self.width(face, text, cell.0), line);
        let Some((font, style)) = self.font(face) else {
            return whole(cell.1);
        };
        if text.contains(COIN_MARKS) {
            return whole(self.line(face, cell.1));
        }
        let glyphs = layout(font, text, &style).glyphs;
        let mut inked = glyphs.iter().map(|(_, r)| *r).filter(|r| !r.is_empty());
        let Some(first) = inked.next() else {
            return PxRect::new(0, 0, 0, 0);
        };
        inked.fold(first, |all, r| {
            let (x, y) = (all.x.min(r.x), all.y.min(r.y));
            let right = (all.x + all.w).max(r.x + r.w);
            let bottom = (all.y + all.h).max(r.y + r.h);
            PxRect::new(x, y, right - x, bottom - y)
        })
    }

    /// How tall a line of `face` is, in pixels; `cell` with no font.
    pub fn line(&self, face: Face, cell: i32) -> i32 {
        self.font(face)
            .map_or(cell, |(font, _)| i32::from(font.font.line_height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_loads_and_draws_the_games_marks() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let letters = Type::load(&data.bundle, &data.images).unwrap_or_else(|e| panic!("{e:?}"));
        let mut last = i32::MAX;
        for face in Face::ALL {
            let (font, _) = letters.font(face).unwrap_or_else(|| panic!("{face:?}"));
            // The marks the shell's words use, the away report's arrow
            // among them.
            for c in "→×·…+-.,:%/0123456789".chars() {
                assert!(font.font.glyph(c).is_some(), "{face:?} has no {c}");
            }
            let line = letters.line(face, 16);
            assert!(line < last, "{face:?} is smaller than the one before");
            last = line;
        }
    }

    #[test]
    fn figures_are_all_one_width() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let letters = Type::load(&data.bundle, &data.images).unwrap_or_else(|e| panic!("{e:?}"));
        for face in [Face::Display, Face::Head, Face::Name, Face::Action] {
            // Between two others: a line's own ends are its letters', not
            // their advance's.
            let wide = |c: char| letters.width(face, &format!("0{c}0"), 0);
            for c in '1'..='9' {
                assert_eq!(wide(c), wide('0'), "{face:?} {c}");
            }
        }
    }

    #[test]
    fn a_look_with_no_font_counts_cells() {
        let none = Type::default();
        // check-text: not player text, test text
        assert_eq!(none.width(Face::Body, "abcd", 8), 32);
        assert_eq!(none.line(Face::Display, 16), 16);
    }
}
