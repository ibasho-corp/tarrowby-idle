//! How much room words, prices and buttons take: the one place that says what
//! fits where. A painter asks it before it lays anything out, and the
//! [`Kit`](super::Kit) asks it again as it draws, so a word too long for its
//! place is written smaller, put under the other, or cut with an ellipsis, and
//! never runs over what is beside it.

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use super::kit::purse;
use super::laid::{self, What};
use super::letters::{COIN_GAP, Face, Type};
use super::space::{S1, S2, S3};

/// What a word cut short ends with.
pub const CUT: char = '…';

/// What a button says: its words, and the price after them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Label<'a> {
    /// Its words.
    pub words: &'a str,
    /// What it costs, in copper.
    pub price: Option<u64>,
    /// How it is written, where others beside it are written so.
    pub way: Option<Way>,
}

impl<'a> From<&'a str> for Label<'a> {
    fn from(words: &'a str) -> Label<'a> {
        Label {
            words,
            ..Label::default()
        }
    }
}

impl<'a> From<&'a String> for Label<'a> {
    fn from(words: &'a String) -> Label<'a> {
        words.as_str().into()
    }
}

/// How a button's label is written, the first that fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In one line.
    Line(Face),
    /// The price under the words.
    Under(Face),
}

impl Way {
    /// From the best to the closest.
    const ALL: [Way; 4] = [
        Way::Line(Face::Action),
        Way::Line(Face::Note),
        Way::Under(Face::Action),
        Way::Under(Face::Note),
    ];

    /// The face of the words.
    pub const fn face(self) -> Face {
        match self {
            Way::Line(face) | Way::Under(face) => face,
        }
    }

    /// The face of a price's figures beside words in [`Way::face`].
    pub const fn figures(self) -> Face {
        match self.face() {
            Face::Note => Face::Note,
            _ => Face::Body,
        }
    }

    /// How tall a button with it is, one of a single line being `line`.
    pub const fn tall(self, line: i32) -> i32 {
        match self {
            Way::Line(_) => line,
            Way::Under(_) => line + S3,
        }
    }
}

/// The game's letters on a console, to measure with.
#[derive(Clone, Copy, Debug)]
pub struct Measure<'a> {
    letters: &'a Type,
    cell: (i32, i32),
}

impl<'a> Measure<'a> {
    /// Measures in `letters` on a console of cells `cell` pixels large.
    pub const fn new(letters: &'a Type, cell: (i32, i32)) -> Measure<'a> {
        Measure { letters, cell }
    }

    /// How wide `text` is in `face`.
    pub fn width(&self, face: Face, text: &str) -> i32 {
        self.letters.width(face, text, self.cell.0)
    }

    /// How tall a line of `face` is.
    pub fn line_height(&self, face: Face) -> i32 {
        self.letters.line(face, self.cell.1)
    }

    /// `text` as wide as `width` at most, an ellipsis where it is cut.
    pub fn fitted(&self, face: Face, text: &str, width: i32) -> String {
        if self.width(face, text) <= width {
            return text.to_owned();
        }
        let mut cut: String = text.to_owned();
        while cut.pop().is_some() {
            let short = format!("{}{CUT}", cut.trim_end());
            if self.width(face, &short) <= width {
                return short;
            }
        }
        if !text.is_empty() {
            let none = PxRect::new(0, 0, 0, 0);
            laid::note(|| What::Gone(text.to_owned()), none, false);
        }
        String::new()
    }

    /// The first of `faces` that `text` fits `width` in, whole, with `text`; cut
    /// in the last one if none.
    pub fn fitted_in(&self, faces: &[Face], text: &str, width: i32) -> (Face, String) {
        let fits = faces.iter().find(|&&face| self.width(face, text) <= width);
        let face = fits.or(faces.last()).copied().unwrap_or(Face::Note);
        (face, self.fitted(face, text, width))
    }

    /// `text` broken at its spaces into lines no wider than `width`.
    pub fn lines(&self, face: Face, text: &str, width: i32) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || self.width(face, &longer) <= width {
                line = longer;
            } else {
                out.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
        out
    }

    /// The same as many lines, none of them a number alone: the word before it
    /// goes with it where both have room.
    pub fn lines_kept(&self, face: Face, text: &str, width: i32) -> Vec<String> {
        let mut out = self.lines(face, text, width);
        for at in 1..out.len() {
            let line = &out[at];
            let number = line.starts_with(|c: char| !c.is_alphabetic());
            if !number || line.contains(' ') {
                continue;
            }
            let Some((rest, word)) = out[at - 1].rsplit_once(' ') else {
                continue;
            };
            let both = format!("{word} {line}");
            if self.width(face, &both) <= width {
                let rest = rest.to_owned();
                out[at - 1] = rest;
                out[at] = both;
            }
        }
        out
    }

    /// How tall `text` is as a paragraph `width` wide.
    pub fn tall(&self, face: Face, text: &str, width: i32) -> i32 {
        let lines = self.lines(face, text, width).len();
        i32::try_from(lines).unwrap_or(0) * self.line_height(face)
    }

    /// How wide `copper` coins are.
    pub fn coins(&self, face: Face, copper: u64) -> i32 {
        self.coins_by(face, copper, S2)
    }

    /// The same with `gap` between the metals.
    pub fn coins_by(&self, face: Face, copper: u64, gap: i32) -> i32 {
        let kinds = purse(copper);
        let gaps = i32::try_from(kinds.len()).unwrap_or(1) - 1;
        let each = kinds
            .iter()
            .map(|(count, metal)| self.width(face, &count.to_string()) + COIN_GAP + metal.side());
        each.sum::<i32>() + gaps * gap
    }

    /// The width of `label` written `way`.
    pub fn label(&self, label: Label<'_>, way: Way) -> i32 {
        let words = self.width(way.face(), label.words);
        let Some(copper) = label.price else {
            return words;
        };
        let coins = self.coins(way.figures(), copper);
        match way {
            Way::Line(_) => words + S2 + coins,
            Way::Under(_) => words.max(coins),
        }
    }

    /// The width a button needs for `label` in one line, with room about it.
    pub fn button<'l>(&self, label: impl Into<Label<'l>>) -> i32 {
        // Even, so its frame's pixels are the art's.
        (self.label(label.into(), Way::Line(Face::Action)) + 2 * S3 + 1) / 2 * 2
    }

    /// Whether a button `h` tall has room for `way`.
    fn stands(&self, way: Way, h: i32) -> bool {
        let lines = match way {
            Way::Line(_) => 0,
            Way::Under(face) => self.line_height(face) + self.line_height(way.figures()),
        };
        // A low button's words are smaller: the painters' that lay out in rows
        // of cells.
        lines <= h && (way.face() == Face::Note || h >= super::space::BUTTON - 4)
    }

    /// How `label` is written on a button `w` wide and `h` tall: the best way that
    /// fits.
    pub fn way(&self, label: Label<'_>, (w, h): (i32, i32)) -> Way {
        if let Some(way) = label.way.filter(|&way| self.stands(way, h)) {
            return way;
        }
        let ways = || Way::ALL.into_iter().filter(|&way| self.stands(way, h));
        ways()
            .find(|&way| self.label(label, way) <= w - S2)
            .or_else(|| ways().next_back())
            .unwrap_or(Way::Line(Face::Note))
    }

    /// The one way all of `labels` are written on buttons `w` wide, those of one
    /// line `line` tall, if they fit: those of a list look alike.
    pub fn same_way(&self, labels: &[Label<'_>], (w, line): (i32, i32)) -> Option<Way> {
        let fits = |way: &Way| {
            self.stands(*way, way.tall(line))
                && labels
                    .iter()
                    .all(|label| self.label(*label, *way) <= w - S2)
        };
        Way::ALL.into_iter().find(fits)
    }

    /// How wide an open menu is whose rows say `labels`, with `beside` more on
    /// each: `least`, or what the longest needs, no more than `most`.
    pub fn menu<'l>(
        &self,
        labels: impl Iterator<Item = &'l str>,
        beside: i32,
        (least, most): (i32, i32),
    ) -> i32 {
        let long = labels.map(|label| self.width(Face::Action, label)).max();
        (long.unwrap_or(0) + beside).max(least).min(most) / 8 * 8
    }

    /// Where buttons `labels` go in a room `w` wide from `(0, 0)`, `h` tall each:
    /// side by side, closer together if they must, else in as many lines as they
    /// need; and how tall that is.
    pub fn row(&self, labels: &[Label<'_>], (w, h): (i32, i32)) -> (Vec<PxRect>, i32) {
        let gap = S2;
        let count = i32::try_from(labels.len()).unwrap_or(0);
        let of = |face, room: i32| -> Vec<i32> {
            let one = |l: &Label<'_>| (self.label(*l, Way::Line(face)) + room + 1) / 2 * 2;
            labels.iter().map(one).collect()
        };
        let fits = |all: &Vec<i32>| all.iter().sum::<i32>() + gap * (count - 1) <= w;
        let ways = [
            of(Face::Action, 2 * S3),
            of(Face::Action, S3 + S1),
            of(Face::Note, S3),
        ];
        let widths = ways.iter().find(|all| fits(all)).unwrap_or(&ways[1]);
        let (mut x, mut y) = (0, 0);
        let mut all = Vec::with_capacity(labels.len());
        for wide in widths {
            let wide = (*wide).min(w);
            if x > 0 && x + wide > w {
                (x, y) = (0, y + h + S1);
            }
            all.push(Rect::new(x, y, wide, h));
            x += wide + gap;
        }
        (all, if labels.is_empty() { 0 } else { y + h })
    }
}
