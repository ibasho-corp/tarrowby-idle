//! The kit: every primitive a painter of this game draws with
//! (`docs/design/look.md`; [`super`]'s docs list them in a line each).
//! Positions and sizes are console pixels.
//!
//! With the look's own pictures ([`super::Art`]) a material is a picture;
//! without them (the public files) it is a flat shape in the palette's
//! roles, laid out the same, so a build without the private files plays
//! and reads the same.
//!
//! What is drawn covers what was drawn before it, but for the letters of
//! the console's cells, which stay over it: clear the cells first
//! ([`Kit::clear`]), or draw over everything with [`Kit::over`].

use shuyi::assets::image::Picture;
use shuyi::assets::nine_slice::{Borders, CenterFill, EdgeFill, NineSlice};
use shuyi::prelude::{Cell, GlyphBuffer, Rect};
use shuyi::ui::frame::slice::{nine_slice_sprites, tiled_sprites};
use shuyi::ui::frame::text::{Shadow, TextStyle};
use shuyi::ui::frame::{Blend, Hit, Layer, Overlay, Paint, PxRect, Sprite, WidgetKey};

use super::art::MARKS;
use super::laid::{self, What};
use super::letters::{COIN_GAP, pieces};
use super::measure::{Label, Measure, Way};
use super::pets::{PAW, Pose, SPOT};
use super::space::{S1, S2, S3, TAB};
use crate::pages::almanac::Entry;
use crate::view::TabView;
use crate::view::header::LINK;

use super::{Face, Ink, Look, Piece, Skin, Touch, motion, widget};

/// The sign of work that goes on and on, two arrows round, in dots.
const LOOP: [&str; 9] = [
    "..####..#",
    ".#....#.#",
    "#......##",
    "#.....###",
    ".........",
    "###.....#",
    "##......#",
    "#.#....#.",
    "#..####..",
];

/// Console pixels to an art pixel.
const ZOOM: i32 = 2;
/// From a patch's edge to the seam sewn round it.
const SEAM: i32 = 8;
/// How bright a banked button's copper is, of 255.
const BANKED: u8 = 118;

/// What a patch of leather is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Patch {
    /// A panel: stitches, no corners.
    Plain,
    /// A thing to start or pick: copper corners.
    #[default]
    Rest,
    /// What is running: lit stitches, bright corners, light behind.
    Running,
    /// What can't be started yet: grey stitches.
    Locked,
}

/// A tray's rim: the item's rarity, or the tray's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rim {
    /// A common item.
    #[default]
    Common,
    /// A rare one: silver.
    Rare,
    /// A masterwork: brass.
    Masterwork,
    /// A fabled one: ember.
    Fabled,
    /// Nothing in it, or a place to type in.
    Empty,
    /// The one picked: lit.
    Picked,
}

impl Rim {
    /// The rim of rarity `rarity`, 0 common to 3 fabled.
    pub const fn of_rarity(rarity: u8) -> Rim {
        match rarity {
            0 => Rim::Common,
            1 => Rim::Rare,
            2 => Rim::Masterwork,
            _ => Rim::Fabled,
        }
    }
}

/// A button's face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Press {
    /// Copper: the one most mean to press. One to a patch.
    Main,
    /// Leather: the others.
    #[default]
    Quiet,
    /// Copper gone dim: the same, while something else runs.
    Banked,
    /// Leather, its words in rust: it takes something away for good.
    Danger,
    /// Flat: it can't be pressed.
    Off,
}

/// What a bar measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// What is running now: molten copper, a hot tip and light.
    Work,
    /// What stays: skill, familiarity. Verdigris.
    #[default]
    Kept,
    /// Wounds.
    Wound,
    /// One flat ink (a creature's swing).
    Flat(Ink),
}

impl Tone {
    /// Its four bands, from the top.
    const fn bands(self) -> [Ink; 4] {
        match self {
            Tone::Work => [Ink::Heat1, Ink::Heat2, Ink::Heat3, Ink::Heat4],
            Tone::Kept => [Ink::Grow1, Ink::Grow2, Ink::Grow3, Ink::Grow4],
            Tone::Wound => [Ink::Wound1, Ink::Wound2, Ink::Wound3, Ink::Wound4],
            Tone::Flat(ink) => [ink; 4],
        }
    }

    /// The tone of a bar asked in `ink`, by the painters that draw in
    /// cells.
    pub const fn of(ink: Ink) -> Tone {
        match ink {
            Ink::Ochre => Tone::Work,
            Ink::Moss => Tone::Kept,
            Ink::Danger => Tone::Wound,
            other => Tone::Flat(other),
        }
    }
}

/// How a line of letters is lit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cast {
    /// A shade a pixel under it, as if pressed in.
    Pressed,
    /// An outline and a deeper shade: over a picture.
    Outlined,
    /// None: ink on vellum.
    Flat,
    /// Light a pixel under it: struck in copper.
    Struck,
}

/// The kit, on one frame.
pub struct Kit<'a> {
    skin: &'a dyn Skin,
    look: &'a Look,
    /// The frame.
    pub buf: &'a mut GlyphBuffer,
    layer: Layer,
    /// What letters are cut at.
    within: Option<PxRect>,
}

impl<'a> Kit<'a> {
    /// Whether the player wants less movement.
    pub fn is_still(&self) -> bool {
        self.look.is_still()
    }

    /// The kit of `skin` and `look`, drawing on `buf`.
    pub fn new(skin: &'a dyn Skin, look: &'a Look, buf: &'a mut GlyphBuffer) -> Self {
        Kit {
            skin,
            look,
            buf,
            layer: Layer::Under,
            within: None,
        }
    }

    /// The same, drawing over the cells' letters too (toasts, gains).
    #[must_use]
    pub fn over(mut self) -> Self {
        self.layer = Layer::Over;
        self
    }

    /// Clears the cells under `r`, letters and pictures, to the bench's
    /// flat colour: what a panel over a page does first.
    pub fn clear(&mut self, r: PxRect) {
        let (cw, ch) = self.buf.spec().cell_px();
        let (x, y) = (r.x.div_euclid(cw), r.y.div_euclid(ch));
        let right = (r.x + r.w + cw - 1).div_euclid(cw);
        let foot = (r.y + r.h + ch - 1).div_euclid(ch);
        let ground = self.look.ink(Ink::Ground);
        self.buf.fill_rect(
            Rect::new(x, y, right - x, foot - y),
            Cell::new(' ', self.look.ink(Ink::Text), ground),
        );
        self.laid(What::Cleared, r);
    }

    /// Keeps that `what` was laid over `r`, for the test of it.
    fn laid(&self, what: What, r: PxRect) {
        laid::note(|| what, r, self.layer == Layer::Over);
    }

    // ---- pieces

    /// `piece`'s picture, if there is one.
    fn piece(&self, piece: Piece) -> Option<Picture> {
        self.skin.art().and_then(|art| art.piece(piece))
    }

    /// A flat rectangle in `ink`.
    pub fn fill(&mut self, r: PxRect, ink: Ink) {
        if !r.is_empty() {
            let overlay = Overlay::new(r, self.look.ink(ink), self.layer);
            self.buf.add_overlay(overlay);
        }
    }

    /// `piece` whole with its top left at `(x, y)`; says whether there is
    /// one.
    fn stamp(&mut self, piece: Piece, x: i32, y: i32) -> bool {
        let Some(p) = self.piece(piece) else {
            return false;
        };
        let src = PxRect::from(p.rect);
        let dest = Rect::new(x, y, src.w * ZOOM, src.h * ZOOM);
        self.buf
            .add_sprite(Sprite::new(p.image, src, dest, self.layer));
        true
    }

    /// `piece` repeated over `r`, or `r` flat in `ink`.
    fn material(&mut self, piece: Piece, r: PxRect, ink: Ink) {
        match self.piece(piece) {
            Some(p) => {
                // From the screen's corner, so two things of one material
                // side by side run on.
                let origin = if r.h <= i32::try_from(p.rect.h).unwrap_or(0) * ZOOM {
                    (0, r.y)
                } else {
                    (0, 0)
                };
                for tile in tiled_sprites(p, r, origin, 2, self.layer) {
                    self.buf.add_sprite(tile);
                }
            }
            None => self.fill(r, ink),
        }
    }

    /// `piece` cut at `border` art pixels and laid round `r`, its middle
    /// filled if `full`; says whether there is one.
    fn slice(&mut self, piece: Piece, r: PxRect, border: u32, full: bool) -> bool {
        self.lit_slice(piece, r, border, full, u8::MAX)
    }

    /// [`slice`](Self::slice) at `light` of its brightness, of 255.
    fn lit_slice(&mut self, piece: Piece, r: PxRect, border: u32, full: bool, light: u8) -> bool {
        let Some(p) = self.piece(piece) else {
            return false;
        };
        let center = if full {
            CenterFill::Stretch
        } else {
            CenterFill::Empty
        };
        let slice = NineSlice::new(p, Borders::uniform(border))
            .with_edges(EdgeFill::Tile)
            .with_center(center)
            .with_zoom(2);
        for mut part in nine_slice_sprites(&slice, r, self.buf.pixel_bounds(), self.layer) {
            part.brightness = light;
            self.buf.add_sprite(part);
        }
        true
    }

    /// A flat box: `face` inside a line of `edge`.
    fn flat(&mut self, r: PxRect, face: Ink, edge: Ink) {
        self.fill(r, face);
        self.frame_line(r, edge, 2);
    }

    /// A line two pixels thick just inside `r`.
    pub fn edge(&mut self, r: PxRect, ink: Ink) {
        self.frame_line(r, ink, 2);
    }

    /// A line `w` thick just inside `r`.
    fn frame_line(&mut self, r: PxRect, ink: Ink, w: i32) {
        self.fill(Rect::new(r.x, r.y, r.w, w), ink);
        self.fill(Rect::new(r.x, r.y + r.h - w, r.w, w), ink);
        self.fill(Rect::new(r.x, r.y + w, w, r.h - 2 * w), ink);
        self.fill(Rect::new(r.x + r.w - w, r.y + w, w, r.h - 2 * w), ink);
    }

    // ---- letters

    /// A cell's size.
    fn cell(&self) -> (i32, i32) {
        self.buf.spec().cell_px()
    }

    /// What says how much room words, prices and buttons take.
    pub fn measure(&self) -> Measure<'a> {
        Measure::new(self.look.letters(), self.cell())
    }

    /// How wide `text` is in `face`.
    pub fn width(&self, face: Face, text: &str) -> i32 {
        self.measure().width(face, text)
    }

    /// How tall a line of `face` is.
    pub fn line_height(&self, face: Face) -> i32 {
        self.measure().line_height(face)
    }

    /// The top of a line of `face` in the middle of `r`.
    pub fn middle(&self, face: Face, r: PxRect) -> i32 {
        r.y + (r.h - self.line_height(face)) / 2
    }

    /// Draws `text` lit as `cast`; says where it ends.
    fn letters(&mut self, face: Face, text: &str, mut at: (i32, i32), ink: Ink, cast: Cast) -> i32 {
        if laid::is_watched() && !text.trim().is_empty() {
            let ink = self.look.letters().ink(face, text, self.cell());
            let r = Rect::new(at.0 + ink.x, at.1 + ink.y, ink.w, ink.h);
            let r = self.within.and_then(|own| r.intersect(&own)).unwrap_or(r);
            self.laid(What::Words(text.to_owned()), r);
        }
        let color = self.look.ink(ink);
        let shade = self.look.ink(Ink::Shade);
        if let Some((font, style)) = self.look.letters().font(face) {
            let mut style: TextStyle = style;
            style.color = Some(color);
            style.layer = self.layer;
            match cast {
                Cast::Pressed => style.shadow = Some(Shadow::new(shade, 0, 1)),
                Cast::Outlined => {
                    style.outline = Some(shade);
                    style.shadow = Some(Shadow::new(shade, 0, 3));
                }
                Cast::Flat => {}
                Cast::Struck => {
                    style.shadow = Some(Shadow::new(self.look.ink(Ink::Glint), 0, 1));
                }
            }
            for (words, metal) in pieces(text) {
                match self.within {
                    Some(r) => self.buf.add_text_in(font, words, at, &style, r),
                    None => self.buf.add_text(font, words, at, &style),
                };
                at.0 += self.width(face, words);
                at.0 = self.coin_after(face, metal, at);
            }
        } else {
            let (cw, ch) = self.cell();
            for (words, metal) in pieces(text) {
                let (x, y) = ((at.0 + cw / 2) / cw, (at.1 + ch / 2) / ch);
                self.buf.print_fg(x, y, words, color);
                at.0 += self.width(face, words);
                at.0 = self.coin_after(face, metal, at);
            }
        }
        at.0
    }

    /// The coin of `metal`, if there is one, after a count that ends at `at` in a line of
    /// `face`; says where it ends.
    fn coin_after(&mut self, face: Face, metal: Option<Metal>, (x, y): (i32, i32)) -> i32 {
        let Some(metal) = metal else {
            return x;
        };
        let side = metal.side();
        let top = y + (self.line_height(face) - side) / 2 + 1;
        self.paint_coin(x + COIN_GAP, top, metal);
        x + COIN_GAP + side
    }

    /// `text` in `face` from `(x, y)`, its line's top left; says where it
    /// ends.
    pub fn text(&mut self, face: Face, text: &str, x: i32, y: i32, ink: Ink) -> i32 {
        self.letters(face, text, (x, y), ink, cast_of(ink))
    }

    /// `text` in the middle of the line `r`. Wider than `r` by more than a few pixels, it
    /// slides slowly to its end and back, cut at `r`'s sides; for a player who wants less
    /// movement it ends in an ellipsis.
    pub fn text_sliding(&mut self, face: Face, text: &str, r: PxRect, ink: Ink) {
        let over = self.width(face, text) - r.w;
        if motion::stands(over) {
            // Its width is known: a page has a hundred of these.
            self.letters(face, text, (r.x - over / 2, r.y), ink, cast_of(ink));
            return;
        }
        let none = self.look.letters().font(face).is_none();
        if none || self.is_still() {
            let text = self.fitted(face, text, r.w);
            return self.text_center(face, &text, r, r.y, ink);
        }
        self.within = Some(r);
        let x = r.x - motion::slide(self.look.now(), over);
        self.letters(face, text, (x, r.y), ink, cast_of(ink));
        self.within = None;
    }

    /// `text` ending at `right`.
    pub fn text_right(&mut self, face: Face, text: &str, right: i32, y: i32, ink: Ink) -> i32 {
        let x = right - self.width(face, text);
        self.letters(face, text, (x, y), ink, cast_of(ink));
        x
    }

    /// `text` in the middle of `r`'s width, its line's top at `y`.
    pub fn text_center(&mut self, face: Face, text: &str, r: PxRect, y: i32, ink: Ink) {
        let x = r.x + (r.w - self.width(face, text)) / 2;
        self.letters(face, text, (x, y), ink, cast_of(ink));
    }

    /// `text` in the middle of the strap or patch `r`, its line's top at `y`: in
    /// a button's letters, or smaller, and never past `r`.
    pub fn words_in(&mut self, text: &str, r: PxRect, y: i32, ink: Ink) {
        let (face, text) = self.fitted_in(&[Face::Action, Face::Note], text, r.w - S2);
        self.text_center(face, &text, r, y, ink);
    }

    /// `text` outlined, over a picture; says where it ends.
    pub fn text_on_scene(&mut self, face: Face, text: &str, x: i32, y: i32, ink: Ink) -> i32 {
        self.letters(face, text, (x, y), ink, Cast::Outlined)
    }

    /// Words that are a click, `text` in `ink` from `(x, y)`: a small arrow
    /// after them says so, no box and no line under them. Says where the arrow
    /// ends. The hit is the caller's: the whole row they are in.
    pub fn link(&mut self, face: Face, text: &str, (x, y): (i32, i32), ink: Ink) -> i32 {
        let end = self.text(face, text, x, y, ink) + LINK_GAP;
        let middle = (y + self.line_height(face) / 2 + 1) & !1;
        for (n, half) in (0..).zip([5, 3, 1]) {
            let bar = Rect::new(end + 2 * n, middle - half, 2, 2 * half);
            self.fill(bar, ink);
        }
        end + 6
    }

    /// The `BUTTON` hit `item` of a link: `at`, the whole row it is in, which
    /// lights a little under the pointer.
    pub fn link_hit(&mut self, at: PxRect, item: u32) {
        self.link_to(at, (widget::BUTTON, item));
    }

    /// [`Kit::link_hit`] of another widget's hit.
    pub fn link_to(&mut self, at: PxRect, (widget, item): (WidgetKey, u32)) {
        self.buf.hit(at, widget::HEADER, LINK);
        self.buf.hit(at, widget, item);
    }

    /// The small book that opens the Almanac at `page`, of what a tray over
    /// `r` shows: at the tray's top left corner, wherever it is. A tray too
    /// small for it is the button itself. After the hits of what the tray
    /// lies on.
    pub fn book(&mut self, page: Option<Entry>, r: PxRect) {
        const SHAPE: [&str; 6] = [
            "xxx...xxx",
            "xxxx.xxxx",
            "xxxx.xxxx",
            "xxxx.xxxx",
            ".xxx.xxx.",
            "....x....",
        ];
        let Some(page) = page else {
            return;
        };
        let at = if r.w < BOOKED {
            r
        } else {
            let at = Rect::new(r.x - 2, r.y - 2, 26, 20);
            self.laid(What::Panel, at);
            self.sign(at, &SHAPE, Ink::Lit);
            self.edge(at, Ink::Copper);
            at
        };
        self.book_hit(page, at);
    }

    /// Makes `at`, over words with a link's arrow ([`Kit::link`]), the way to the page
    /// `page` of the Almanac.
    pub fn book_link(&mut self, page: Option<Entry>, at: PxRect) {
        if let Some(page) = page {
            self.buf.hit(at, widget::HEADER, LINK);
            self.book_hit(page, at);
        }
    }

    /// The hit `at` that opens the Almanac at `page`.
    fn book_hit(&mut self, page: Entry, at: PxRect) {
        // Each of a frame's ways to the same page lights alone.
        let own =
            |hit: &&Hit| hit.widget == widget::ALMANAC && Entry::from_hit(hit.item) == Some(page);
        let nth = self.buf.hits().iter().filter(own).count();
        let nth = u32::try_from(nth).unwrap_or(0);
        self.buf.hit(at, widget::ALMANAC, page.hit(nth));
    }

    /// The same book after a name in `face` that ends at `(end, y)`, where
    /// the thing has no picture. It takes [`BOOK`] of the line.
    pub fn book_after(&mut self, page: Option<Entry>, (end, y): (i32, i32), face: Face) {
        let y = y + (self.line_height(face) - 20) / 2;
        self.book(page, Rect::new(end + S2 + 2, y + 2, BOOKED, BOOKED));
    }

    /// How wide [`Kit::link`] is.
    pub fn link_width(&self, face: Face, text: &str) -> i32 {
        self.width(face, text) + LINK_GAP + 6
    }

    /// The mark of what is missing, at the top right corner of a tray over
    /// `r`: a small red tab with a bar and a dot, told by its shape too.
    pub fn lack(&mut self, r: PxRect) {
        let at = Rect::new(r.x + r.w - 12, r.y - 2, 14, 18);
        self.fill(at, Ink::Shade);
        self.fill(
            Rect::new(at.x + 2, at.y + 2, at.w - 4, at.h - 4),
            Ink::Wound3,
        );
        self.fill(Rect::new(at.x + 6, at.y + 4, 2, 6), Ink::Parchment);
        self.fill(Rect::new(at.x + 6, at.y + 12, 2, 2), Ink::Parchment);
    }

    /// The mark of a need the player chose for, at the bottom left corner of a
    /// tray over `r`: a sieve, that lets only some through.
    pub fn chosen(&mut self, r: PxRect) {
        let (x, y) = (r.x - 2, r.y + r.h - 14);
        // Its dark plate hangs over the tray's edge.
        self.laid(What::Panel, Rect::new(x, y, 18, 16));
        self.sieve(x, y);
    }

    /// The same mark, 18 by 16 from `(x, y)`.
    pub fn sieve(&mut self, x: i32, y: i32) {
        const SIEVE: [&str; 5] = ["xxxxxxx", ".xxxxx.", "..xxx..", "...x...", "...x..."];
        self.sign(Rect::new(x, y, 18, 16), &SIEVE, Ink::Ochre);
    }

    /// `text` as wide as `width` at most, an ellipsis where it is cut.
    pub fn fitted(&self, face: Face, text: &str, width: i32) -> String {
        self.measure().fitted(face, text, width)
    }

    /// The first of `faces` that `text` fits `width` in, whole, with `text`; cut
    /// in the last one if none.
    pub fn fitted_in(&self, faces: &[Face], text: &str, width: i32) -> (Face, String) {
        self.measure().fitted_in(faces, text, width)
    }

    /// `text` broken at its spaces into lines no wider than `width`.
    pub fn lines(&self, face: Face, text: &str, width: i32) -> Vec<String> {
        self.measure().lines(face, text, width)
    }

    /// Tells the test of what is laid that `rows` of a list have no room over `r`
    /// and nothing on the page says so. What does say so needs no word here.
    pub fn left_out(&self, rows: usize, r: PxRect) {
        if rows > 0 {
            self.laid(What::LeftOut(rows), r);
        }
    }

    /// `text` broken into lines no wider than `width`, `most` at most: the last
    /// ends in an ellipsis where more would follow.
    pub fn some_lines(&self, face: Face, text: &str, width: i32, most: usize) -> Vec<String> {
        let mut lines = self.lines(face, text, width);
        if lines.len() > most {
            let left = lines.len() - most;
            let rest = lines.split_off(most.saturating_sub(1));
            if most > 0 {
                lines.push(self.fitted(face, &rest.join(" "), width));
            }
            self.left_out(left, Rect::new(0, 0, width, 0));
        }
        lines
    }

    /// `text` as a paragraph `r.w` wide from `r`'s top, no more lines
    /// than `r` holds; says how tall it is.
    pub fn text_wrapped(&mut self, face: Face, text: &str, r: PxRect, ink: Ink) -> i32 {
        let step = self.line_height(face);
        let most = usize::try_from(r.h / step.max(1)).unwrap_or(0);
        let mut y = r.y;
        for line in self.some_lines(face, text, r.w, most) {
            self.text(face, &line, r.x, y, ink);
            y += step;
        }
        y - r.y
    }

    /// A fact: `label` quiet at `r`'s left, `value` in `ink` at its right,
    /// in the middle of its height.
    pub fn fact(&mut self, label: &str, value: &str, r: PxRect, ink: Ink) {
        let quiet = if on_vellum(ink) {
            Ink::ScriptDim
        } else {
            Ink::Dim
        };
        // What is long is written smaller; only where that is too long as well
        // is the quiet word cut, and the value past three fifths.
        let gap = if value.is_empty() { 0 } else { S1 };
        let room = r.w - self.width(Face::Note, label) - gap;
        // So it is where the lines stand closer than large letters are tall.
        let tall = r.h > 16;
        let (face, value) = if tall && self.width(Face::Body, value) <= room {
            (Face::Body, value.to_owned())
        } else {
            let most = room.max(r.w * 3 / 5);
            (Face::Note, self.fitted(Face::Note, value, most))
        };
        let left = r.x + r.w - self.width(face, &value);
        let y = self.middle(face, r);
        self.text(face, &value, left, y, ink);
        let label = self.fitted(Face::Note, label, left - gap - r.x);
        let y = self.middle(Face::Note, r);
        self.text(Face::Note, &label, r.x, y, quiet);
    }

    /// A price: `label` quiet at `r`'s left, `copper` coins in `ink` at its
    /// right. Says where they begin.
    pub fn price(&mut self, label: &str, copper: u64, r: PxRect, ink: Ink) -> i32 {
        let faces = [Face::Body, Face::Note];
        let own = self.width(Face::Note, label);
        let fits = |face: &&Face| self.coins_width(**face, copper) + S2 + own <= r.w;
        let face = faces.iter().find(fits).copied().unwrap_or(Face::Note);
        let x = r.x + r.w - self.coins_width(face, copper);
        self.fact(label, "", Rect::new(r.x, r.y, x - S2 - r.x, r.h), ink);
        let y = self.middle(face, r);
        self.coins(face, copper, (x, y), ink);
        x
    }

    /// A group's `name` from `(x, y)` and a rule from it to `right`; says
    /// its height.
    pub fn section(&mut self, name: &str, x: i32, y: i32, right: i32) -> i32 {
        let end = self.text(Face::Note, name, x, y, Ink::Dim) + S2;
        let h = self.line_height(Face::Note);
        self.fill(
            Rect::new(end, y + h / 2 + 1, (right - end).max(0), 1),
            Ink::Edge,
        );
        h
    }

    // ---- materials

    /// The oak bench over `r`: under a page.
    pub fn bench(&mut self, r: PxRect) {
        self.material(Piece::Oak, r, Ink::Ground);
    }

    /// Dark hide over `r`: the shell.
    pub fn strap(&mut self, r: PxRect) {
        self.material(Piece::Hide, r, Ink::Hide);
    }

    /// The page's own leather over `r`: all that is on the page stays within the
    /// seam at its sides and its foot. At its top a row of buttons may hang.
    pub fn page(&mut self, r: PxRect) {
        self.patch(r, Patch::Plain);
        let (left, top) = (r.x + SEAM, r.y + SEAM);
        let (right, foot) = (r.x + r.w - SEAM - 2, r.y + r.h - SEAM - 2);
        for seam in [
            Rect::new(left, foot, r.w - 2 * SEAM, 2),
            Rect::new(left, top, 2, r.h - 2 * SEAM),
            Rect::new(right, top, 2, r.h - 2 * SEAM),
        ] {
            self.laid(What::Seam, seam);
        }
    }

    /// A patch of leather over `r`.
    pub fn patch(&mut self, r: PxRect, kind: Patch) {
        self.laid(What::Panel, r);
        self.fill(
            Rect::new(r.x + S2 / 2, r.y + r.h, r.w - S2 / 2, 4),
            Ink::Shade,
        );
        let inside = Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4);
        self.material(Piece::Leather, inside, Ink::Panel);
        let (stitch, line) = match kind {
            Patch::Plain | Patch::Rest => (Piece::Stitch, Ink::Edge),
            Patch::Running => (Piece::StitchLit, Ink::Lit),
            Patch::Locked => (Piece::StitchDull, Ink::Well),
        };
        if !self.slice(stitch, r, 6, false) {
            self.frame_line(r, line, 2);
            return;
        }
        let corners = match kind {
            Patch::Rest => [
                Piece::CopperTl,
                Piece::CopperTr,
                Piece::CopperBl,
                Piece::CopperBr,
            ],
            Patch::Running => [
                Piece::BrassTl,
                Piece::BrassTr,
                Piece::BrassBl,
                Piece::BrassBr,
            ],
            Patch::Plain | Patch::Locked => return,
        };
        // A corner is 26 pixels and wraps the edge by four.
        let (left, top) = (r.x - 4, r.y - 4);
        let (right, foot) = (r.x + r.w - 22, r.y + r.h - 22);
        let places = [(left, top), (right, top), (left, foot), (right, foot)];
        for (corner, (x, y)) in corners.into_iter().zip(places) {
            self.stamp(corner, x, y);
        }
    }

    /// A sheet of vellum over `r`, hung by a ring if `hung`: what the
    /// player is reading. Words on it are in the `Script` inks.
    pub fn vellum(&mut self, r: PxRect, hung: bool) {
        self.laid(What::Panel, r);
        self.fill(Rect::new(r.x + 4, r.y + r.h, r.w - 4, 4), Ink::Shade);
        let inside = Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4);
        self.material(Piece::Vellum, inside, Ink::Vellum);
        if !self.slice(Piece::Paper, r, 4, false) {
            self.frame_line(r, Ink::ScriptRule, 2);
        }
        if hung {
            self.stamp(Piece::Eyelet, r.x + r.w / 2 - 11, r.y + S2);
        }
    }

    /// A small plate over `r` that stands off what it lies on, a line of `edge`
    /// round it: a notice, a find's card.
    pub fn plate(&mut self, r: PxRect, edge: Ink) {
        self.laid(What::Panel, r);
        self.fill(Rect::new(r.x + 4, r.y + 4, r.w, r.h), Ink::Shade);
        self.fill(r, Ink::Panel);
        self.edge(r, edge);
        self.edge(Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4), Ink::Shade);
    }

    /// A copper frame round `r`, just inside it: a picture's.
    pub fn window(&mut self, r: PxRect) {
        if !self.slice(Piece::Molding, r, 5, false) {
            self.frame_line(r, Ink::Copper, 2);
        }
    }

    /// A drawer over `r`: a copper frame on dark, to lay trays in.
    pub fn drawer(&mut self, r: PxRect) {
        self.laid(What::Panel, r);
        self.fill(r, Ink::Shade);
        let inside = Rect::new(r.x + 6, r.y + 6, r.w - 12, r.h - 12);
        self.material(Piece::Hide, inside, Ink::Hide);
        self.window(r);
    }

    /// The shell's copper edge, 16 tall, `w` wide from `(x, y)`.
    pub fn rail(&mut self, x: i32, y: i32, w: i32) {
        let r = Rect::new(x, y, w, 16);
        if self.piece(Piece::Rail).is_some() {
            self.material(Piece::Rail, r, Ink::Copper);
        } else {
            self.fill(r, Ink::Shade);
            self.fill(Rect::new(x, y + 6, w, 4), Ink::Button);
        }
    }

    /// A quiet line, `w` wide from `(x, y)`.
    pub fn rule(&mut self, x: i32, y: i32, w: i32) {
        self.fill(Rect::new(x, y, w, 2), Ink::Shade);
        self.fill(Rect::new(x, y + 2, w, 1), Ink::Edge);
    }

    // ---- items

    /// An item's recess over `r`.
    pub fn tray(&mut self, r: PxRect, rim: Rim) {
        self.laid(What::Picture, r);
        let (piece, line) = match rim {
            Rim::Common => (Piece::Tray, Ink::Edge),
            Rim::Rare => (Piece::TrayRare, Ink::Iron),
            Rim::Masterwork => (Piece::TrayMasterwork, Ink::QlGold),
            Rim::Fabled => (Piece::TrayFabled, Ink::QlOrange),
            Rim::Empty => (Piece::TrayEmpty, Ink::Panel),
            Rim::Picked => (Piece::TrayLit, Ink::Lit),
        };
        if !self.slice(piece, r, 4, true) {
            self.flat(r, Ink::Well, line);
        }
        match rim {
            Rim::Picked => self.glow(r.x + r.w / 2, r.y + r.h / 2, r.w * 7 / 4, 150),
            Rim::Fabled => {
                let lit = 60 + motion::pulse(self.look.now(), 150, 70);
                let lit = u8::try_from(lit).unwrap_or(u8::MAX);
                self.glow(r.x + r.w / 2, r.y + r.h / 2, r.w * 3 / 2, lit);
            }
            _ => {}
        }
    }

    /// A slot not bought yet, boarded over: 72 by 72 from `(x, y)`.
    pub fn shutter(&mut self, x: i32, y: i32) {
        if !self.stamp(Piece::Shutter, x, y) {
            self.flat(Rect::new(x, y, 72, 72), Ink::Ground, Ink::Edge);
        }
    }

    /// The icon `id` as big as fits in `r` at a whole zoom, dimmed when
    /// `spent`.
    pub fn icon(&mut self, id: &str, spent: bool, r: PxRect) {
        self.laid(What::Picture, r);
        let ink = spent.then_some(Ink::Ash);
        self.skin.icon_in(id, ink, r, self.look, self.buf);
    }

    /// The pet of skill `id` in `pose`, on the foot of `r` as big as fits at
    /// a whole zoom, or its shape alone if `shadow`: the pets' mark without
    /// its picture.
    pub fn pet(&mut self, id: &str, pose: Pose, shadow: bool, r: PxRect) {
        let figure = |art: &super::Art| art.pets().figure(id, pose);
        let Some(picture) = self.skin.art().and_then(figure) else {
            self.icon(PAW, shadow, r);
            return;
        };
        let from = PxRect::from(picture.rect);
        let zoom = (r.w / from.w).min(r.h / from.h).max(1);
        let (w, h) = (from.w * zoom, from.h * zoom);
        let at = Rect::new(r.x + (r.w - w) / 2, r.y + r.h - h, w, h);
        let mut sprite = Sprite::new(picture.image, from, at, self.layer);
        if shadow {
            sprite.paint = Paint::Solid(self.look.ink(Ink::Edge));
        }
        self.buf.add_sprite(sprite);
    }

    /// The pets' pictures, if there are any.
    pub fn pets(&self) -> Option<&'a super::pets::PetArt> {
        self.skin.art().map(super::Art::pets)
    }

    /// How the pet of skill `id` holds itself at `now`.
    pub fn pose_of(&self, id: &str, now: u64, awake: bool) -> Pose {
        let art = self.skin.art();
        Pose::at(now, awake, art.is_some_and(|art| art.pets().flies(id)))
    }

    /// How far from the left of page `page`'s head the pet stands.
    pub fn pet_spot(&self, page: &str) -> i32 {
        let art = self.skin.art();
        art.map_or(SPOT, |art| art.pets().spot(page))
    }

    /// A tray over `r` with the icon `id` in it.
    pub fn item(&mut self, id: &str, spent: bool, r: PxRect, rim: Rim) {
        self.tray(r, rim);
        let inside = Rect::new(r.x + 4, r.y + 4, r.w - 8, r.h - 8);
        self.icon(id, spent, inside);
    }

    /// Quality's hallmark of `band` from `(x, y)` and `text`, its number,
    /// after it in `face`; says where it ends.
    pub fn quality(&mut self, face: Face, band: u8, text: &str, x: i32, y: i32) -> i32 {
        let ink = Ink::QL_BANDS[usize::from(band).min(MARKS.len() - 1)];
        self.quality_in(face, band, text, (x, y), ink)
    }

    /// [`quality`](Self::quality) with its number in `ink`: on vellum,
    /// where a band's own ink is too pale.
    pub fn quality_in(
        &mut self,
        face: Face,
        band: u8,
        text: &str,
        (x, y): (i32, i32),
        ink: Ink,
    ) -> i32 {
        let band = usize::from(band).min(MARKS.len() - 1);
        let line = self.line_height(face);
        if !self.stamp(MARKS[band], x, y + (line - 18) / 2) {
            self.fill(
                Rect::new(x + 4, y + line / 2 - 5, 10, 10),
                Ink::QL_BANDS[band],
            );
        }
        self.text(face, text, x + 22, y, ink)
    }

    /// `copper` coins from `x` in the line `r`'s middle, each kind's count and
    /// its coin: gold, silver, copper, bigger the more it is worth, each count
    /// in its metal's tint. What can't be paid, or is spent, is all in `ink`.
    /// None of any is no copper. Says where they end.
    pub fn coins(&mut self, face: Face, copper: u64, at: (i32, i32), ink: Ink) -> i32 {
        self.coins_in((face, S2), copper, at, |metal| metal.count_ink(ink))
    }

    /// The same, `gap` between the metals, each count in the ink `of` says for its
    /// metal.
    fn coins_in(
        &mut self,
        (face, gap): (Face, i32),
        copper: u64,
        (x, y): (i32, i32),
        of: impl Fn(Metal) -> Ink,
    ) -> i32 {
        let mut at = x;
        let line = self.line_height(face);
        for (n, (count, metal)) in purse(copper).into_iter().enumerate() {
            if n > 0 {
                at += gap;
            }
            at = self.text(face, &count.to_string(), at, y, of(metal)) + COIN_GAP;
            let side = metal.side();
            self.coin(at, y + (line - side) / 2 + 1, metal);
            at += side;
        }
        at
    }

    /// A copper coin alone at `x` in a line of `face` from `y`; says where it
    /// ends.
    pub fn copper_coin(&mut self, face: Face, x: i32, y: i32) -> i32 {
        let side = Metal::Copper.side();
        let top = y + (self.line_height(face) - side) / 2 + 1;
        self.coin(x, top, Metal::Copper);
        x + side
    }

    /// How wide [`Kit::coins`] is.
    pub fn coins_width(&self, face: Face, copper: u64) -> i32 {
        self.measure().coins(face, copper)
    }

    /// A coin of `metal` from `(x, y)`, on the art's pixels: copper small with
    /// a square hole, silver larger with a bar, gold round and large with a
    /// cross. Shape and mark tell them apart as well as colour.
    pub fn coin(&mut self, x: i32, y: i32, metal: Metal) {
        let side = metal.side();
        self.laid(What::Mark, Rect::new(x, y, side, side));
        self.paint_coin(x, y, metal);
    }

    /// Its pixels.
    fn paint_coin(&mut self, x: i32, y: i32, metal: Metal) {
        let [light, face, dark] = metal.inks();
        for (row, line) in (0..).zip(metal.shape()) {
            let mut from = 0;
            // Runs of one ink are one rectangle.
            for run in line.as_bytes().chunk_by(|a, b| a == b) {
                let wide = i32::try_from(run.len()).unwrap_or(0);
                let ink = match run[0] {
                    b'o' => Some(Ink::Shade),
                    b'l' => Some(light),
                    b'f' => Some(face),
                    b'd' => Some(dark),
                    _ => None,
                };
                if let Some(ink) = ink {
                    let at = Rect::new(x + 2 * from, y + 2 * row, 2 * wide, 2);
                    self.fill(at, ink);
                }
                from += wide;
            }
        }
    }

    /// A small sign on a dark plate over `r`: `shape`'s marks in `ink`, two
    /// pixels each, in the plate's middle.
    pub fn sign(&mut self, r: PxRect, shape: &[&str], ink: Ink) {
        self.laid(What::Mark, r);
        self.fill(r, Ink::Shade);
        let size = |n: usize| 2 * i32::try_from(n).unwrap_or(0);
        let wide = size(shape.first().map_or(0, |line| line.len()));
        let (x, y) = (r.x + (r.w - wide) / 2, r.y + (r.h - size(shape.len())) / 2);
        for (row, line) in shape.iter().enumerate() {
            let mut from = 0;
            for run in line.as_bytes().chunk_by(|a, b| a == b) {
                if run[0] == b'x' {
                    let at = Rect::new(x + size(from), y + size(row), size(run.len()), 2);
                    self.fill(at, ink);
                }
                from += run.len();
            }
        }
    }

    /// A small padlock, 14 by 18 from `(x, y)` at `zoom` 1.
    pub fn padlock(&mut self, x: i32, y: i32, zoom: i32) {
        let parts = [
            (0, 0, 14, 18, Ink::Shade),
            (4, 2, 6, 2, Ink::Iron),
            (2, 4, 2, 4, Ink::Iron),
            (10, 4, 2, 4, Ink::Iron),
            (2, 8, 10, 8, Ink::Dim),
            (2, 8, 10, 2, Ink::Iron),
            (2, 14, 10, 2, Ink::Edge),
            (6, 10, 2, 4, Ink::Shade),
        ];
        for (dx, dy, w, h, ink) in parts {
            let at = Rect::new(x + dx * zoom, y + dy * zoom, w * zoom, h * zoom);
            self.fill(at, ink);
        }
    }

    /// The portrait of `who` before `place` in a copper window over `r`:
    /// `off` its own place, white for a blow that lands if `struck`, grey
    /// when `spent`. Without its picture, the icon `icon` in a tray.
    pub fn portrait(&mut self, who: Portrait<'_>, r: PxRect) {
        let art = self.skin.art();
        let behind = art.and_then(|art| art.portrait(who.place));
        let figure = art.and_then(|art| art.portrait(who.id));
        let Some(behind) = behind else {
            self.item(who.icon, who.spent, r, Rim::Common);
            return;
        };
        let inside = Rect::new(r.x + 4, r.y + 4, r.w - 8, r.h - 8);
        let from = PxRect::from(behind.rect);
        let mut sprite = Sprite::new(behind.image, from, inside, self.layer);
        sprite.brightness = if who.spent { 130 } else { 255 };
        self.buf.add_sprite(sprite);
        if let Some(figure) = figure {
            let from = PxRect::from(figure.rect);
            let at = Rect::new(inside.x + who.off, inside.y, inside.w, inside.h);
            let mut sprite = Sprite::new(figure.image, from, at, self.layer);
            // What a lunge takes past the window's edge is cut.
            sprite.clip = inside;
            if who.spent {
                sprite.brightness = 90;
            }
            if who.struck {
                sprite.paint = Paint::Solid(self.look.ink(Ink::HeatTip));
            }
            self.buf.add_sprite(sprite);
        }
        self.window(r);
    }

    /// The picture `name` of the farm's plots over `r`; says whether the skin
    /// has one.
    pub fn plot(&mut self, name: &str, r: PxRect) -> bool {
        let art = self.skin.art().and_then(|art| art.crop(name));
        if let Some(art) = art {
            self.picture(art, PxRect::from(art.rect), r, r, false);
        }
        art.is_some()
    }

    /// The painted place of page `page`, if there are any.
    pub fn scene_of(&self, page: &str) -> Option<Picture> {
        self.skin.art().and_then(|art| art.scene(page))
    }

    /// The animal of picture `id`, its feet on the foot of `r` and in its
    /// middle, two pixels to one of its own; its icon where it has none.
    pub fn animal(&mut self, id: &str, icon: &str, r: PxRect) {
        self.animal_as(id, (icon, false), r);
    }

    /// [`animal`](Self::animal), its shape alone in shadow.
    pub fn animal_shape(&mut self, id: &str, icon: &str, r: PxRect) {
        self.animal_as(id, (icon, true), r);
    }

    fn animal_as(&mut self, id: &str, (icon, shadow): (&str, bool), r: PxRect) {
        let art = self.skin.art();
        let Some(picture) = art.and_then(|art| art.animal(id)) else {
            self.icon(icon, shadow, r);
            return;
        };
        let src = PxRect::from(picture.rect);
        let (w, h) = (src.w * ZOOM, src.h * ZOOM);
        let dest = Rect::new(r.x + (r.w - w) / 4 * 2, r.y + r.h - h, w, h);
        if shadow {
            let mut sprite = Sprite::new(picture.image, src, dest, self.layer);
            sprite.paint = Paint::Solid(self.look.ink(Ink::Edge));
            self.buf.add_sprite(sprite);
            return;
        }
        self.picture(picture, src, dest, r, false);
    }

    /// `lit` of `of` studs from `(x, y)`, 14 apart; says where they end.
    pub fn pips(&mut self, x: i32, y: i32, lit: u8, of: u8) -> i32 {
        let mut at = x;
        for n in 0..of {
            let (piece, ink) = if n < lit {
                (Piece::Stud, Ink::Ochre)
            } else {
                (Piece::Hole, Ink::Well)
            };
            if !self.stamp(piece, at, y) {
                self.fill(Rect::new(at + 2, y + 2, 8, 8), ink);
            }
            at += 14;
        }
        at
    }

    /// The stud from `(x, y)` that is being filled, `part` of `of` so far: a
    /// lit rim, and light in it from its foot up.
    pub fn filling(&mut self, x: i32, y: i32, (part, of): (u32, u32)) {
        self.pips(x, y, 1, 1);
        // Its inside is four of the art's pixels tall.
        let lit = u64::from(part) * 4 / u64::from(of.max(1));
        let empty = 8 - 2 * i32::try_from(lit.min(4)).unwrap_or(4);
        self.fill(Rect::new(x + 2, y + 2, 8, empty), Ink::Well);
        self.fill(Rect::new(x + 2, y + 2 + empty, 8, 8 - empty), Ink::Ochre);
    }

    /// A lit stud from `(x, y)`: something runs there.
    pub fn stud(&mut self, x: i32, y: i32) {
        self.pips(x, y, 1, 1);
    }

    /// A corner turned down at the top left `(x, y)` of what is new.
    pub fn fold(&mut self, x: i32, y: i32) {
        for step in 0..8 {
            let wide = 16 - 2 * step;
            self.fill(Rect::new(x, y + 2 * step, wide + 2, 2), Ink::Shade);
            let ink = if step == 0 { Ink::Grow1 } else { Ink::Grow3 };
            self.fill(Rect::new(x, y + 2 * step, wide, 2), ink);
        }
    }

    /// The sign of what the game uses now, on every page: a check on a dark plate
    /// over `r`.
    pub fn in_use(&mut self, r: PxRect) {
        const CHECK: [&str; 5] = ["....x", "...xx", "x.xx.", "xxx..", ".x..."];
        self.sign(r, &CHECK, Ink::Moss);
    }

    /// A dark plate over `r`, for words that lie over a picture's edge.
    pub fn dark(&mut self, r: PxRect) {
        self.laid(What::Panel, r);
        self.fill(r, Ink::Shade);
    }

    /// `count` on a dark plate that ends at `right`, from `y`.
    pub fn count(&mut self, count: &str, right: i32, y: i32) {
        let plate = self.count_plate(count, right, y);
        self.count_on(count, plate);
    }

    /// The plate of [`Kit::count`] alone; says where it is, for [`Kit::count_on`]. The
    /// plates of a grid are drawn together, and so are their counts.
    pub fn count_plate(&mut self, count: &str, right: i32, y: i32) -> PxRect {
        let w = self.width(Face::Body, count) + S2;
        let plate = Rect::new(right - w, y, w, 20);
        self.dark(plate);
        plate
    }

    /// `count` on its `plate`.
    pub fn count_on(&mut self, count: &str, plate: PxRect) {
        self.text(Face::Body, count, plate.x + 4, plate.y - 2, Ink::Parchment);
    }

    /// The face of `who` close up before `place`, in a tray over `r`; its
    /// icon where it has no picture, or while `spent`.
    pub fn face(&mut self, who: &str, icon: &str, spent: bool, r: PxRect, rim: Rim) {
        // check-text: not player text, a portrait's id
        let id = format!("{who}.face");
        let Some(face) = self.skin.art().and_then(|art| art.portrait(&id)) else {
            self.item(icon, spent, r, rim);
            return;
        };
        self.tray(r, rim);
        let inside = Rect::new(r.x + 4, r.y + 4, r.w - 8, r.h - 8);
        let mut sprite = Sprite::new(face.image, PxRect::from(face.rect), inside, self.layer);
        if spent {
            sprite.brightness = 110;
        }
        self.buf.add_sprite(sprite);
    }

    /// A glint at `(x, y)`, its middle: a find.
    pub fn spark(&mut self, x: i32, y: i32) {
        self.glow(x, y, 48, 190);
        if !self.stamp(Piece::Spark, x - 7, y - 7) {
            self.fill(Rect::new(x - 3, y - 3, 6, 6), Ink::Ochre);
        }
    }

    // ---- bars

    /// A bar in its groove over `r`, `done` of `of` filled. Nothing of
    /// `of` is empty; it is full only when `done` reaches `of`.
    pub fn bar(&mut self, r: PxRect, done: u64, of: u64, tone: Tone) {
        if r.is_empty() {
            return;
        }
        self.laid(What::Picture, r);
        if !self.slice(Piece::Trough, r, 3, true) {
            self.flat(r, Ink::Well, Ink::Edge);
        }
        let inside = Rect::new(r.x + 4, r.y + 4, (r.w - 6).max(0), (r.h - 6).max(0));
        let w = part(inside.w, done, of);
        if w == 0 || inside.h == 0 {
            return;
        }
        let bands = tone.bands();
        // The bright top and the dark foot stay two pixels; what is
        // between them grows with the bar.
        let shares: &[(usize, i32)] = match inside.h {
            h if h >= 8 => &[(0, 2), (1, (h - 4) / 2), (2, h - 4 - (h - 4) / 2), (3, 2)],
            h if h >= 6 => &[(0, 2), (1, 2), (2, h - 4)],
            h => &[(1, h)],
        };
        let mut y = inside.y;
        for &(band, h) in shares {
            self.fill(Rect::new(inside.x, y, w, h), bands[band]);
            y += h;
        }
        if tone == Tone::Work {
            let tip = 4.min(w);
            let end = inside.x + w;
            self.fill(Rect::new(end - tip, inside.y, tip, inside.h), Ink::HeatTip);
            self.glow(end, inside.y + inside.h / 2, inside.h * 7, 170);
        }
    }

    /// A line two pixels tall over `(x, y)`, `w` wide: a level's fraction
    /// under a name.
    pub fn line(&mut self, x: i32, y: i32, w: i32, done: u64, of: u64) {
        self.fill(Rect::new(x, y, w, 2), Ink::Shade);
        self.fill(Rect::new(x, y, part(w, done, of), 2), Ink::Moss);
    }

    // ---- light

    /// Light round `(x, y)`, `size` across, added to what is under it.
    /// It means running, or picked.
    pub fn glow(&mut self, x: i32, y: i32, size: i32, strength: u8) {
        let Some(p) = self.piece(Piece::Glow) else {
            return;
        };
        let half = size / 2;
        let dest = Rect::new(x - half, y - half, size, size);
        let mut sprite = Sprite::new(p.image, PxRect::from(p.rect), dest, self.layer);
        sprite.blend = Blend::Add;
        sprite.opacity = strength;
        self.buf.add_sprite(sprite);
    }

    /// A soft shade `wide` by `tall` round `middle`: words on a picture are
    /// read over it.
    pub fn scrim(&mut self, middle: (i32, i32), wide: i32, tall: i32) {
        let Some(glow) = self.piece(Piece::Glow) else {
            return;
        };
        let dest = Rect::new(middle.0 - wide / 2, middle.1 - tall / 2, wide, tall);
        let mut sprite = Sprite::new(glow.image, PxRect::from(glow.rect), dest, self.layer);
        sprite.paint = Paint::Solid(self.look.ink(Ink::Shade));
        self.buf.add_sprite(sprite);
    }

    /// The part `src` of `picture` over `dest`, mirrored if `flip`, none of
    /// it outside `within`.
    pub fn picture(
        &mut self,
        picture: Picture,
        src: PxRect,
        dest: PxRect,
        within: PxRect,
        flip: bool,
    ) {
        let mut sprite = Sprite::new(picture.image, src, dest, self.layer);
        let (x, y) = (dest.x.max(within.x), dest.y.max(within.y));
        let right = (dest.x + dest.w).min(within.x + within.w);
        let foot = (dest.y + dest.h).min(within.y + within.h);
        if right <= x || foot <= y {
            return;
        }
        sprite.clip = Rect::new(x, y, right - x, foot - y);
        sprite.flip_x = flip;
        self.buf.add_sprite(sprite);
    }

    /// Light behind `r`, spilling past its edges: the one card that runs.
    pub fn halo(&mut self, r: PxRect) {
        let Some(p) = self.piece(Piece::Glow) else {
            return;
        };
        let (dx, dy) = (r.w / 4, r.h / 6);
        let dest = Rect::new(r.x - dx, r.y - dy, r.w + 2 * dx, r.h + 2 * dy);
        let mut sprite = Sprite::new(p.image, PxRect::from(p.rect), dest, self.layer);
        sprite.blend = Blend::Add;
        self.buf.add_sprite(sprite);
    }

    /// [`Kit::glow`] kept inside `within`: none of it falls outside.
    pub fn glow_in(&mut self, x: i32, y: i32, size: i32, strength: u8, within: PxRect) {
        let Some(piece) = self.piece(Piece::Glow) else {
            return;
        };
        let from = PxRect::from(piece.rect);
        let half = size / 2;
        let whole = Rect::new(x - half, y - half, size, size);
        let (left, wide) = clip(whole.x, size, from.w, within.x, within.x + within.w);
        let (top, tall) = clip(whole.y, size, from.h, within.y, within.y + within.h);
        if wide <= 0 || tall <= 0 {
            return;
        }
        let part = Rect::new(from.x + left, from.y + top, wide, tall);
        let dest = Rect::new(
            whole.x + left * size / from.w,
            whole.y + top * size / from.h,
            wide * size / from.w,
            tall * size / from.h,
        );
        let mut sprite = Sprite::new(piece.image, part, dest, self.layer);
        sprite.blend = Blend::Add;
        sprite.opacity = strength;
        self.buf.add_sprite(sprite);
    }

    /// A wash of light over `r`: what the pointer is over.
    pub fn sheen(&mut self, r: PxRect, strength: u8) {
        let Some(p) = self.piece(Piece::White) else {
            self.outline(r);
            return;
        };
        let mut sprite = Sprite::new(p.image, PxRect::from(p.rect), r, Layer::Over);
        sprite.paint = Paint::Solid(self.look.ink(Ink::Copper));
        sprite.blend = Blend::Add;
        sprite.opacity = strength;
        self.buf.add_sprite(sprite);
    }

    /// A line of light round `r`.
    pub fn outline(&mut self, r: PxRect) {
        let layer = std::mem::replace(&mut self.layer, Layer::Over);
        self.frame_line(r, Ink::Lit, 2);
        self.layer = layer;
    }

    /// The lamp, 48 by 88 from `(x, y)`: lit while something runs, its
    /// light moving with the time and never leaving `within`.
    pub fn lamp(&mut self, x: i32, y: i32, lit: bool, within: PxRect) {
        if lit {
            let part = u32::from(motion::flicker(self.look.now()));
            let of = |most: u32| u8::try_from(most * part / 100).unwrap_or(u8::MAX);
            self.glow_in(x + 24, y + 56, 520, of(80), within);
            self.glow_in(x + 24, y + 56, 190, of(190), within);
        }
        let piece = if lit { Piece::LampOn } else { Piece::LampOff };
        if !self.stamp(piece, x, y) {
            let ink = if lit { Ink::Ochre } else { Ink::Edge };
            self.flat(Rect::new(x + 8, y + 24, 32, 52), Ink::Well, ink);
            self.fill(Rect::new(x + 18, y + 40, 12, 24), ink);
        }
    }

    /// The painted place of page `page` over `r`, darkened at its left
    /// where the page's name goes.
    pub fn scene(&mut self, page: &str, r: PxRect) {
        let Some(p) = self.skin.art().and_then(|art| art.scene(page)) else {
            self.fill(r, Ink::Hide);
            return;
        };
        // Its foot matters more than its sky.
        let mut p = p;
        let shown = u32::try_from(r.h / ZOOM).unwrap_or(0);
        if p.rect.h > shown {
            p.rect.y += p.rect.h - shown;
            p.rect.h = shown;
        }
        for tile in tiled_sprites(p, r, (r.x, r.y), 2, self.layer) {
            self.buf.add_sprite(tile);
        }
        if let Some(shade) = self.piece(Piece::Shade) {
            let w = (r.w * 3 / 5).min(640);
            let dest = Rect::new(r.x, r.y, w, r.h);
            let sprite = Sprite::new(shade.image, PxRect::from(shade.rect), dest, self.layer);
            self.buf.add_sprite(sprite);
        }
    }

    // ---- what is pressed

    /// The width a button needs for `label`.
    pub fn button_width<'l>(&self, label: impl Into<Label<'l>>) -> i32 {
        self.measure().button(label)
    }

    /// A button over `r` saying `label`, words or a word and its price, the hit
    /// of `widget`'s `item`: it goes down while it is held. The label is written
    /// as large as `r` has room for, a price under its word if there is none
    /// beside it.
    pub fn button<'l>(
        &mut self,
        label: impl Into<Label<'l>>,
        r: PxRect,
        press: Press,
        hit: (WidgetKey, u32),
    ) {
        self.pressed(label.into(), r, press, hit, false);
    }

    /// A [`button`](Self::button) for work that goes on and on, the sign of a loop
    /// before its `label`.
    pub fn loop_button<'l>(
        &mut self,
        label: impl Into<Label<'l>>,
        r: PxRect,
        press: Press,
        hit: (WidgetKey, u32),
    ) {
        self.pressed(label.into(), r, press, hit, true);
    }

    fn pressed(
        &mut self,
        label: Label<'_>,
        r: PxRect,
        press: Press,
        (on, item): (WidgetKey, u32),
        loops: bool,
    ) {
        self.laid(What::Button, r);
        let held = press != Press::Off && self.look.touch(on, item) == Touch::Down;
        let (piece, face, ink, cast) = match (press, held) {
            (Press::Main, false) => (Piece::Button, Ink::Button, Ink::Script, Cast::Struck),
            (Press::Main | Press::Banked, true) => {
                (Piece::ButtonDown, Ink::Button, Ink::Script, Cast::Flat)
            }
            (Press::Banked, false) => (Piece::Button, Ink::Heat4, Ink::Parchment, Cast::Pressed),
            (Press::Quiet, false) => (
                Piece::Quiet,
                Ink::ButtonQuiet,
                Ink::Parchment,
                Cast::Pressed,
            ),
            (Press::Quiet, true) => (
                Piece::QuietDown,
                Ink::ButtonQuiet,
                Ink::Parchment,
                Cast::Pressed,
            ),
            (Press::Danger, held) => (
                if held { Piece::QuietDown } else { Piece::Quiet },
                Ink::ButtonQuiet,
                Ink::Danger,
                Cast::Pressed,
            ),
            (Press::Off, _) => (Piece::Off, Ink::ButtonOff, Ink::Ash, Cast::Pressed),
        };
        let light = if press == Press::Banked && !held {
            BANKED
        } else {
            u8::MAX
        };
        if !self.lit_slice(piece, r, 3, true, light) {
            self.flat(r, face, Ink::Edge);
        }
        let down = if held { 2 } else { 0 };
        let mut on_it = r;
        if loops {
            let wide = i32::try_from(LOOP.len()).unwrap_or(0) * 2;
            let (x, y) = (r.x + S3, r.y + (r.h - wide) / 2 / 2 * 2 + down);
            for (row, dots) in (0..).zip(LOOP) {
                for (col, _) in (0..).zip(dots.bytes()).filter(|(_, dot)| *dot == b'#') {
                    self.fill(Rect::new(x + col * 2, y + row * 2, 2, 2), ink);
                }
            }
            on_it = Rect::new(r.x + S3 + wide, r.y, r.w - S3 - wide, r.h);
        }
        self.label(label, on_it, down, (ink, cast));
        self.buf.hit(r, on, item);
    }

    /// A [`button`](Self::button) with the icon `id` at its left and `words` in
    /// the middle, or where the icon leaves them room.
    pub fn icon_button(
        &mut self,
        (id, words): (&str, &str),
        r: PxRect,
        press: Press,
        hit: (WidgetKey, u32),
    ) {
        self.button("", r, press, hit);
        // Closer to the edge on a narrow one.
        let edge = if r.w < 200 { 2 } else { S2 };
        self.icon(id, false, Rect::new(r.x + edge, r.y, r.h, r.h));
        let from = r.x + edge + r.h;
        let room = r.x + r.w - edge - from;
        let (face, words) = self.fitted_in(&[Face::Action, Face::Note], words, room);
        let wide = self.width(face, &words);
        let x = (r.x + (r.w - wide) / 2).max(from + (room - wide) / 2);
        let y = self.middle(face, r) - 1;
        self.text(face, &words, x, y, Ink::Parchment);
    }

    /// The `label` of a button over `r`, `down` pixels lower while it is held.
    fn label(&mut self, label: Label<'_>, r: PxRect, down: i32, (ink, cast): (Ink, Cast)) {
        let way = self.measure().way(label, (r.w, r.h));
        let (font, figures) = (way.face(), way.figures());
        // Three metals on a narrow button stand closer together.
        let coins = |gap| {
            label
                .price
                .map_or(0, |c| self.measure().coins_by(figures, c, gap))
        };
        let gap = if coins(S2) > r.w - S2 { S1 } else { S2 };
        let coins = coins(gap);
        let beside = match way {
            Way::Line(_) if coins > 0 => coins + S2,
            _ => 0,
        };
        let words = self.fitted(font, label.words, r.w - S2 - beside);
        let wide = self.width(font, &words) + beside;
        let x = r.x + (r.w - wide) / 2;
        let y = match way {
            Way::Line(_) => self.middle(font, r) - 1 + down,
            Way::Under(_) => {
                let tall = self.line_height(font) + self.line_height(figures);
                r.y + (r.h - tall) / 2 + down
            }
        };
        let end = self.letters(font, &words, (x, y), ink, cast);
        let Some(copper) = label.price else {
            return;
        };
        let at = match way {
            Way::Line(_) => (end + S2, self.middle(figures, r) - 1 + down),
            Way::Under(_) => (r.x + (r.w - coins) / 2, y + self.line_height(font)),
        };
        // On a copper button a metal's own tint is lost.
        let on_copper = ink == Ink::Script;
        self.coins_in((figures, gap), copper, at, |metal| {
            if on_copper { ink } else { metal.count_ink(ink) }
        });
    }

    /// A strap over `r`, lit if it is the one chosen.
    pub fn tag(&mut self, r: PxRect, lit: bool) {
        self.laid(What::Panel, r);
        let (piece, face) = if lit {
            (Piece::Tag, Ink::Tag)
        } else {
            (Piece::TagOff, Ink::Hide)
        };
        if !self.slice(piece, r, 7, true) {
            self.flat(r, face, if lit { Ink::Copper } else { Ink::Edge });
        }
    }

    /// `tabs` in a row from `(x, y)`, each the `TAB` hit of its place, no
    /// further than `right`: closer together, and in smaller letters, where
    /// they are many. Says where they end.
    pub fn tabs<'t, T: Into<Tab<'t>>>(
        &mut self,
        tabs: impl IntoIterator<Item = T>,
        (x, y): (i32, i32),
        right: i32,
    ) -> i32 {
        let tabs: Vec<Tab<'t>> = tabs.into_iter().map(Into::into).collect();
        let ways = [(Face::Action, 2 * S3 + S2, S2), (Face::Note, 2 * S2, S1)];
        let wide = |kit: &Self, tab: &Tab<'_>, (face, pad, _): (Face, i32, i32)| {
            let lock = if tab.locked { LOCK } else { 0 };
            kit.width(face, tab.label) + pad + lock + kit.mark_width(tab.mark)
        };
        let fits = |kit: &Self, way: (Face, i32, i32)| {
            let all: i32 = tabs.iter().map(|tab| wide(kit, tab, way) + way.2).sum();
            x + all - way.2 <= right
        };
        let way = if fits(self, ways[0]) {
            ways[0]
        } else {
            ways[1]
        };
        let mut at = x;
        for (item, tab) in (0..).zip(&tabs) {
            let w = wide(self, tab, way);
            if at + w > right {
                break;
            }
            let r = Rect::new(at, y, w, TAB);
            self.tag(r, tab.current);
            let ink = match (tab.current, tab.locked) {
                (true, _) => Ink::Parchment,
                (false, false) => Ink::Tan,
                (false, true) => Ink::Dim,
            };
            let held = !tab.current && self.look.touch(widget::TAB, item) == Touch::Down;
            let top = self.middle(way.0, r) - 1 + if held { 2 } else { 0 };
            let mut from = at + way.1 / 2;
            if tab.locked {
                self.padlock(from - 2, r.y + (r.h - 18) / 2, 1);
                from += LOCK;
            }
            let end = self.text(way.0, tab.label, from, top, ink);
            if !tab.mark.is_empty() {
                self.mark(tab.mark, end + S1, r);
            }
            self.buf.hit(r, widget::TAB, item);
            at += w + way.2;
        }
        at
    }

    /// How much room [`mark`](Self::mark) takes, with what parts it from the
    /// words before it.
    pub fn mark_width(&self, word: &str) -> i32 {
        if word.is_empty() {
            return 0;
        }
        self.width(Face::Note, word) + 2 * S1 + S1
    }

    /// The `word` that says something is new, on a copper patch from `x` in
    /// the middle of `r`.
    pub fn mark(&mut self, word: &str, x: i32, r: PxRect) {
        let w = self.width(Face::Note, word) + 2 * S1;
        let at = Rect::new(x, r.y + (r.h - 16) / 2, w, 16);
        self.fill(at, Ink::Copper);
        let y = self.middle(Face::Note, at);
        self.text(Face::Note, word, at.x + S1, y, Ink::Shade);
    }

    /// A scroll bar's arrow over `r`'s middle, dull with nothing that way.
    pub fn arrow(&mut self, r: PxRect, down: bool, more: bool) {
        let piece = match (down, more) {
            (false, true) => Piece::Up,
            (false, false) => Piece::UpOff,
            (true, true) => Piece::Down,
            (true, false) => Piece::DownOff,
        };
        let (x, y) = (r.x + r.w / 2 - 9, r.y + r.h / 2 - 6);
        if !self.stamp(piece, x, y) {
            let ink = if more { Ink::Copper } else { Ink::Edge };
            for step in 0..5 {
                let wide = if down { 4 - step } else { step };
                self.fill(
                    Rect::new(x + 8 - 2 * wide, y + 2 * step, 4 * wide + 2, 2),
                    ink,
                );
            }
        }
    }

    /// A scroll bar's groove over `track`, its thumb at `top`, `size`
    /// tall.
    pub fn scroller(&mut self, track: PxRect, top: i32, size: i32) {
        let x = track.x + (track.w - 8) / 2;
        let groove = Rect::new(x, track.y, 8, track.h);
        if !self.slice(Piece::Trough, groove, 3, true) {
            self.fill(groove, Ink::Well);
        }
        let thumb = Rect::new(track.x + (track.w - 14) / 2, track.y + top, 14, size);
        if !self.slice(Piece::Button, thumb, 3, true) {
            self.fill(thumb, Ink::Button);
        }
    }
}

/// A padlock's room before a tab's words.
const LOCK: i32 = 16;

/// A tab, as [`Kit::tabs`] paints it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tab<'a> {
    /// Its words.
    pub label: &'a str,
    /// It is the one shown.
    pub current: bool,
    /// Nothing on it is open yet.
    pub locked: bool,
    /// The word that says it is new, or nothing.
    pub mark: &'a str,
}

impl<'a> From<(&'a str, bool)> for Tab<'a> {
    fn from((label, current): (&'a str, bool)) -> Tab<'a> {
        Tab {
            label,
            current,
            ..Tab::default()
        }
    }
}

impl<'a> From<&'a TabView> for Tab<'a> {
    fn from(tab: &'a TabView) -> Tab<'a> {
        Tab {
            label: &tab.label,
            current: tab.current,
            locked: tab.closed.is_some(),
            mark: &tab.mark,
        }
    }
}

/// Who a portrait is of, and how it stands ([`Kit::portrait`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Portrait<'a> {
    /// Its picture's id: a creature's, or `you`.
    pub id: &'a str,
    /// The place behind it.
    pub place: &'a str,
    /// The icon that stands in for it.
    pub icon: &'a str,
    /// How far it is from its place.
    pub off: i32,
    /// A blow lands on it now.
    pub struck: bool,
    /// It is down, or gone.
    pub spent: bool,
}

/// What a coin is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    /// Worth a hundred silver ones.
    Gold,
    /// Worth a hundred copper ones.
    Silver,
    /// The smallest.
    Copper,
}

impl Metal {
    /// Each, the dearest first, as [`crate::fmt::COIN_MARKS`] has them.
    pub(super) const ALL: [Metal; 3] = [Metal::Gold, Metal::Silver, Metal::Copper];

    /// How far across its coin is.
    pub(super) fn side(self) -> i32 {
        2 * i32::try_from(self.shape().len()).unwrap_or(0)
    }

    /// Its light, its face and its shaded side.
    const fn inks(self) -> [Ink; 3] {
        match self {
            Metal::Gold => [Ink::HeatTip, Ink::CoinGoldFace, Ink::CoinGoldDark],
            Metal::Silver => [Ink::Parchment, Ink::CoinSilverFace, Ink::CoinSilverDark],
            Metal::Copper => [Ink::Glint, Ink::CoinCopperFace, Ink::CoinCopperDark],
        }
    }

    /// What its count is written in where other prices are in `ink`: its own
    /// tint, but `ink` for what can't be paid or is locked.
    const fn count_ink(self, ink: Ink) -> Ink {
        match (ink, self) {
            (Ink::Danger | Ink::ScriptDanger | Ink::Dim | Ink::Ash, _) => ink,
            (_, Metal::Gold) if on_vellum(ink) => Ink::ScriptGold,
            (_, Metal::Silver) if on_vellum(ink) => Ink::ScriptSilver,
            (_, Metal::Copper) if on_vellum(ink) => Ink::ScriptCopper,
            (_, Metal::Gold) => Ink::CoinGold,
            (_, Metal::Silver) => Ink::CoinSilver,
            (_, Metal::Copper) => Ink::CoinCopper,
        }
    }

    /// Its coin, a letter for each of the art's pixels: outline, light, face,
    /// dark.
    // check-text: not player text, a small picture
    const fn shape(self) -> &'static [&'static str] {
        match self {
            Metal::Gold => &[
                "..oooooo..",
                ".ollllffo.",
                "ollfddffdo",
                "olffddffdo",
                "olddddddfo",
                "olddddddfo",
                "olffddffdo",
                "offfddffdo",
                ".offffddo.",
                "..oooooo..",
            ],
            Metal::Silver => &[
                "..ooooo..",
                ".ollllfo.",
                "ollfdfffo",
                "olffdffdo",
                "olffdffdo",
                "olffdffdo",
                "offfdffdo",
                ".offdddo.",
                "..ooooo..",
            ],
            Metal::Copper => &[
                "..oooo..", ".ollffo.", "olffffdo", "offoofdo", "offoofdo", "offffddo", ".offddo.",
                "..oooo..",
            ],
        }
    }
}

/// `copper` coins by metal, the dearest first, without those there are none
/// of; no copper for none at all.
pub(super) fn purse(copper: u64) -> Vec<(u64, Metal)> {
    const STEP: u64 = crate::fmt::COIN_STEP;
    let kinds = [
        (copper / (STEP * STEP), Metal::Gold),
        (copper / STEP % STEP, Metal::Silver),
        (copper % STEP, Metal::Copper),
    ];
    let mut shown: Vec<_> = kinds.into_iter().filter(|&(n, _)| n > 0).collect();
    if shown.is_empty() {
        shown.push(kinds[2]);
    }
    shown
}

/// Between a link's words and its arrow.
const LINK_GAP: i32 = 6;
/// What a book takes of the line after a name.
pub const BOOK: i32 = 34;
/// The narrowest tray with a book at its corner.
const BOOKED: i32 = 48;

/// Whether `ink` is one of vellum's.
const fn on_vellum(ink: Ink) -> bool {
    matches!(
        ink,
        Ink::Script
            | Ink::ScriptDim
            | Ink::ScriptCoin
            | Ink::ScriptDanger
            | Ink::ScriptGold
            | Ink::ScriptSilver
            | Ink::ScriptCopper
    )
}

/// How a line in `ink` is lit: flat on vellum, pressed in on dark.
const fn cast_of(ink: Ink) -> Cast {
    if on_vellum(ink) {
        Cast::Flat
    } else {
        Cast::Pressed
    }
}

/// `done` of `of` of `w` pixels, cut down to an even count: full only when
/// `done` reaches `of`.
fn part(w: i32, done: u64, of: u64) -> i32 {
    let Ok(wide) = u128::try_from(w) else {
        return 0;
    };
    if of == 0 {
        return 0;
    }
    if done >= of {
        return w;
    }
    let filled = wide * u128::from(done) / u128::from(of);
    i32::try_from(filled / 2 * 2).unwrap_or(w)
}

/// The cells of a picture `cells` long, drawn `size` long from `at`, that
/// lie wholly between `low` and `high`: the first, and how many.
fn clip(at: i32, size: i32, cells: i32, low: i32, high: i32) -> (i32, i32) {
    if size <= 0 || cells <= 0 {
        return (0, 0);
    }
    let first = ((low - at).max(0) * cells + size - 1) / size;
    let end = ((high - at).clamp(0, size) * cells) / size;
    (first, end - first)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_clipped_picture_stays_between_its_bounds() {
        assert_eq!(super::clip(0, 100, 10, 0, 100), (0, 10), "all of it");
        assert_eq!(super::clip(0, 100, 10, 15, 100), (2, 8), "cut at its start");
        assert_eq!(super::clip(-50, 100, 10, 0, 27), (5, 2), "cut at both ends");
        assert!(super::clip(0, 100, 10, 200, 300).1 <= 0, "outside");
    }

    use super::*;
    use crate::skin::glyph::GlyphSkin;
    use crate::skin::measure::CUT;
    use crate::skin::space::BUTTON;
    use shuyi::prelude::{ConsoleSpec, Rgb};

    /// Runs `paint` with a kit of the public files' skin and the game's
    /// letters, the pointer `over` and `held` as given; gives the frame.
    fn painted(over: Option<(u32, bool)>, paint: impl FnOnce(&mut Kit<'_>)) -> GlyphBuffer {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let over = over.map(|(item, held)| (crate::view::HoverRef { widget: 6, item }, held));
        let look = Look::of(&ctx).pointed(over.map(|o| o.0), over.is_some_and(|o| o.1));
        let black = Rgb::new(0, 0, 0);
        let mut buf =
            GlyphBuffer::with_spec(ConsoleSpec::text(80, 20), Cell::new(' ', black, black));
        let mut kit = Kit::new(GlyphSkin::game(), &look, &mut buf);
        paint(&mut kit);
        buf.seal();
        buf
    }

    #[test]
    fn a_purse_counts_each_coin_the_largest_first() {
        let counts = |copper| purse(copper).iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(counts(0), [0]);
        assert_eq!(counts(1_32_57), [1, 32, 57]);
        assert_eq!(counts(5_00), [5]);
        assert_eq!(counts(1_000_000), [100]);
        painted(None, |kit| {
            let end = kit.coins(Face::Body, 1_32_57, (16, 16), Ink::Ochre);
            assert_eq!(end - 16, kit.coins_width(Face::Body, 1_32_57));
        });
    }

    #[test]
    fn a_part_is_even_and_full_only_at_the_end() {
        assert_eq!(part(100, 0, 10), 0);
        assert_eq!(part(100, 1, 3), 32);
        assert_eq!(part(100, 999, 1000), 98);
        assert_eq!(part(100, 1000, 1000), 100);
        assert_eq!(part(100, 5, 0), 0);
        assert_eq!(part(-4, 1, 2), 0);
        assert_eq!(part(100, u64::MAX / 2, u64::MAX), 48);
    }

    #[test]
    fn a_line_too_long_is_cut_with_an_ellipsis() {
        painted(None, |kit| {
            let long = "Weaponless fighting";
            let room = kit.width(Face::Body, "Weaponless");
            let cut = kit.fitted(Face::Body, long, room);
            assert!(cut.ends_with(CUT) && cut.len() < long.len(), "{cut}");
            assert!(kit.width(Face::Body, &cut) <= room);
            assert_eq!(kit.fitted(Face::Body, long, 1000), long);
            assert_eq!(kit.fitted(Face::Body, long, 0), "");
        });
    }

    #[test]
    fn a_paragraph_breaks_at_its_spaces_and_stops_at_its_foot() {
        let buf = painted(None, |kit| {
            let line = kit.line_height(Face::Body);
            let r = Rect::new(8, 8, 90, line * 2);
            let words = "one two three four five six seven eight";
            assert!(kit.lines(Face::Body, words, r.w).len() > 2);
            assert_eq!(kit.text_wrapped(Face::Body, words, r, Ink::Text), line * 2);
        });
        assert_eq!(buf.texts().len(), 2);
        assert!(buf.texts().iter().all(|t| t.rect.x + t.rect.w <= 98));
    }

    #[test]
    fn a_button_is_a_hit_and_its_words_go_down_while_it_is_held() {
        let at = Rect::new(16, 16, 120, BUTTON);
        let top = |over, press| {
            let buf = painted(over, |kit| {
                kit.button("Start", at, press, (widget::BUTTON, 3));
            });
            let hit = buf.hit_at(20, 20).unwrap_or_else(|| panic!("no hit"));
            assert_eq!((hit.rect, hit.item), (at, 3));
            buf.texts()[0].rect.y
        };
        let rest = top(None, Press::Main);
        assert_eq!(top(Some((3, false)), Press::Main), rest);
        assert_eq!(top(Some((3, true)), Press::Main), rest + 2);
        assert_eq!(top(Some((4, true)), Press::Main), rest, "another's");
        assert_eq!(top(Some((3, true)), Press::Off), rest, "it can't be");
    }

    #[test]
    fn without_pictures_every_material_is_still_drawn() {
        let r = Rect::new(16, 16, 200, 100);
        let all: [fn(&mut Kit<'_>, PxRect); 10] = [
            |kit, r| kit.bench(r),
            |kit, r| kit.strap(r),
            |kit, r| kit.patch(r, Patch::Running),
            |kit, r| kit.vellum(r, true),
            |kit, r| kit.drawer(r),
            |kit, r| kit.tray(r, Rim::Rare),
            |kit, r| kit.tag(r, true),
            |kit, r| kit.scene("woodcutting", r),
            |kit, r| kit.bar(r, 1, 2, Tone::Work),
            |kit, r| kit.lamp(r.x, r.y, true, r),
        ];
        for (n, draw) in all.into_iter().enumerate() {
            let buf = painted(None, |kit| draw(kit, r));
            assert!(!buf.overlays().is_empty(), "material {n}");
            assert!(buf.sprites().is_empty(), "material {n}");
        }
    }
}
