//! The Cards painter (`docs/design/look.md`): the page's tab row (shared
//! with the workbench, [`tab_row`]) and its cards on the bench. A card is a
//! patch of leather with a picture of the place in a copper window: its
//! name and what it gives in a tray, the chance and the quality large, then
//! an attempt's facts, and at its foot the familiarity, or the molten bar
//! while it runs, its tool swinging in the picture. A locked card shows its
//! place by night, what it would give in full colour, why it is locked, and
//! how far the skill is toward it.
//!
//! Up to four cards stand tall in one row; more go in rows of low ones
//! ([`Grid`]). Each card is a `CARD` hit whose item is its index, each tab
//! a `TAB` hit.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::live::{self, Hour, Swing};
use super::scroll::BAR_COLS;
use crate::pages::cards::{CardView, CardsView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, GAP, METER, S1, S2, S3};
use crate::skin::{Face, Ink, Kit, Look, Patch, Rim, Skin, Tone, ql_band, widget};
use crate::view::{Level, ScrollView, TabView};

/// The tabs' rows.
pub const TAB_ROWS: i32 = 2;
/// The most cards that stand tall.
const TALL: usize = 4;
/// From a card's edge to what is on it, just past its stitches.
const PAD: i32 = 12;
/// A card's shadow and its corners, past its edge.
const EDGE: i32 = 4;

/// Paints the tabs over `region` (two rows), each a `TAB` hit.
pub fn tab_row(
    skin: &dyn Skin,
    tabs: &[TabView],
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    let named = tabs.iter().map(|tab| (tab.label.as_str(), tab.current));
    Kit::new(skin, look, buf).tabs(named, (r.x, r.y - 6), r.x + r.w);
}

/// Where a page's cards go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grid {
    /// The first card's place.
    first: PxRect,
    /// Cards to a row.
    per_row: usize,
    /// Rows shown at once.
    rows: usize,
}

impl Grid {
    /// The places of `count` cards in the grid's part `r` of a page.
    fn of(count: usize, r: PxRect, bar: i32) -> Grid {
        // The bar's room is kept free, so a card is as wide without one.
        let (w, h) = (r.w - bar - EDGE, r.h - 2 * EDGE);
        let (per_row, across, rows) = match count {
            0..=3 => (3, 3, 1),
            TALL => (4, 4, 1),
            _ => (4, 4, 2),
        };
        let w = (w - (across - 1) * GAP) / across / 2 * 2;
        let down = i32::try_from(rows).unwrap_or(1);
        let h = (h - (down - 1) * GAP) / down / 2 * 2;
        Grid {
            first: Rect::new(r.x + EDGE, r.y + EDGE, w, h),
            per_row,
            rows,
        }
    }

    /// The place of card `i` with `from` rows scrolled past, if it is
    /// shown.
    fn place(&self, i: usize, from: usize) -> Option<PxRect> {
        let row = (i / self.per_row).checked_sub(from)?;
        if row >= self.rows {
            return None;
        }
        let step = |n: usize, by: i32| i32::try_from(n).unwrap_or(0) * (by + GAP);
        let c = self.first;
        let x = c.x + step(i % self.per_row, c.w);
        Some(Rect::new(x, c.y + step(row, c.h), c.w, c.h))
    }
}

/// The grid's part of the page's inside `region`.
fn grid_part(region: &Region) -> Region {
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    parts.get(1).copied().unwrap_or(*region)
}

/// How many rows of cards the page's inside `region` shows, and how many
/// there are.
pub fn rows(view: &CardsView, region: &Region) -> (usize, usize) {
    let part = grid_part(region);
    let grid = Grid::of(view.cards.len(), part.px(), BAR_COLS * part.cell.0);
    (grid.rows, view.cards.len().div_ceil(grid.per_row))
}

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &CardsView,
    scroll: ScrollView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let part = grid_part(region);
    super::scroll::paint(skin, Bar::Page, scroll, &part, look, buf);
    let grid = Grid::of(view.cards.len(), part.px(), BAR_COLS * part.cell.0);
    let from = usize::from(scroll.first);
    let shown = |active: bool| {
        let cards = view.cards.iter().enumerate();
        cards.filter(move |(_, card)| card.active == active)
    };
    // The running card last: its light falls on the others.
    for (i, card) in shown(false).chain(shown(true)) {
        let Some(r) = grid.place(i, from) else {
            continue;
        };
        let mut painter = CardPainter {
            skin,
            view,
            card,
            n: i32::try_from(i).unwrap_or(0),
            look,
            buf,
        };
        if grid.rows == 1 {
            painter.tall(r);
        } else {
            painter.low(r);
        }
        buf.hit(r, widget::CARD, u32::try_from(i).unwrap_or(u32::MAX));
    }
    tab_row(skin, &view.tabs, region, look, buf);
}

/// How a blow falls on page `page`: a pick's from the right, off stone.
// check-text: not player text, a page's id
fn swing(page: &str) -> Swing {
    let stone = page == "mining";
    Swing {
        chip: if stone { Ink::Iron } else { Ink::Vellum },
        from_right: stone,
    }
}

/// One card being painted.
struct CardPainter<'a> {
    skin: &'a dyn Skin,
    view: &'a CardsView,
    card: &'a CardView,
    /// Its place in the list.
    n: i32,
    look: &'a Look,
    buf: &'a mut GlyphBuffer,
}

impl CardPainter<'_> {
    fn kit(&mut self) -> Kit<'_> {
        Kit::new(self.skin, self.look, self.buf)
    }

    /// The ink of a value: `ink`, or quiet on a locked card.
    fn ink(&self, ink: Ink) -> Ink {
        if self.card.locked.is_some() {
            Ink::Dim
        } else {
            ink
        }
    }

    /// The card's leather over `r`, and its place in a window over `at`
    /// with `tray` over the window's corner: what it gives.
    fn ground(&mut self, r: PxRect, at: PxRect, tray: PxRect) {
        let (card, look) = (self.card, self.look);
        let (patch, hour) = match (card.active, card.locked.is_some()) {
            (true, _) => (Patch::Running, Hour::Lit),
            (false, false) => (Patch::Rest, Hour::Dusk),
            (false, true) => (Patch::Locked, Hour::Night),
        };
        self.kit().patch(r, patch);
        let what = (card.action.as_str(), self.view.page.as_str(), self.n);
        live::place(self.skin, what, at, hour, look, self.buf);
        if card.active && card.progress.is_some() {
            let tool = card.plan.tool.as_ref().map(|t| t.icon.id.as_str());
            let mark = (at.x + at.w / 2 - S1, at.y + at.h * 2 / 3);
            live::strike(
                self.skin,
                tool,
                mark,
                at,
                swing(&self.view.page),
                look,
                self.buf,
            );
        }
        let rim = if card.active {
            Rim::Picked
        } else {
            Rim::Common
        };
        self.kit().item(&card.icon.id, false, tray, rim);
    }

    /// The card's name in `face` over `width` from `(x, y)`, and a stud
    /// after it when it is new.
    // check-text: not a data name, the view's words in the player's language
    fn name(&mut self, face: Face, (x, y): (i32, i32), width: i32) {
        let card = self.card;
        let ink = if card.locked.is_some() {
            Ink::Tan
        } else {
            Ink::Parchment
        };
        let mut kit = self.kit();
        let name = kit.fitted(face, &card.name, width);
        let end = kit.text(face, &name, x, y, ink);
        if card.new && card.locked.is_none() {
            let y = y + kit.line_height(face) / 2 - S1;
            kit.new_mark(end + S2, y);
        }
    }

    /// The quality range in the first of `faces` it fits `width` in, its
    /// line's middle at `middle`.
    fn quality(&mut self, faces: &[Face], x: i32, middle: i32, width: i32) {
        let plan = &self.card.plan;
        let Some((_, best)) = plan.ql else {
            return;
        };
        let locked = self.card.locked.is_some();
        let mut kit = self.kit();
        let fits = |f: &&Face| kit.width(**f, &plan.ql_span) + 22 <= width;
        let face = faces.iter().find(fits).or(faces.last());
        let face = face.copied().unwrap_or(Face::Note);
        let y = middle - kit.line_height(face) / 2;
        let ink = if locked { Ink::Dim } else { Ink::of_ql(best) };
        kit.quality_in(face, ql_band(best), &plan.ql_span, (x, y), ink);
    }

    /// The foot of a card over `r`: the bar of what runs, or how far the
    /// familiarity is toward its next level, or the skill toward what a
    /// locked card needs.
    fn foot(&mut self, r: PxRect) {
        let (card, look) = (self.card, self.look);
        let bar = Rect::new(r.x, r.y + r.h - BAR, r.w, BAR);
        if card.active {
            let (done, of) = card.progress.unwrap_or((0, 1));
            self.kit()
                .bar(bar, u64::from(done), u64::from(of), Tone::Work);
            if let Some(tip) = tip(bar, done, of) {
                live::embers(self.skin, tip, look, self.buf);
            }
            return;
        }
        let mut kit = self.kit();
        let middle = Rect::new(r.x, bar.y, r.w, BAR);
        let meter = |x: i32| Rect::new(x, bar.y + 3, (r.x + r.w - x).max(0), METER);
        if let Some((done, of)) = card.toward {
            kit.bar(meter(r.x), u64::from(done), u64::from(of), Tone::Kept);
        } else if card.locked.is_none() {
            let fam = &card.plan.familiarity;
            let y = kit.middle(Face::Note, middle);
            let end = kit.text(Face::Note, &fam.text, r.x + 2, y, Ink::Dim);
            let done = u64::from(fam.level.micro);
            kit.bar(meter(end + S2), done, Level::SCALE.into(), Tone::Kept);
        }
    }

    /// The card standing tall over `r`.
    // check-text: not a data name, the view's words in the player's language
    fn tall(&mut self, r: PxRect) {
        let (card, labels) = (self.card, &self.view.labels);
        let plan = &card.plan;
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        let right = x + w;
        let at = Rect::new(x, r.y + PAD, w, 188);
        let tray = Rect::new(right - 76, at.y + at.h - 44, 72, 72);
        self.ground(r, at, tray);
        let y = at.y + at.h + S2;
        self.name(Face::Name, (x + 2, y), w - tray.w - S3 - S2);

        // At a glance: whether it works, and how good it comes out.
        let y = y + 32;
        let past = if w > 260 { 112 } else { 78 };
        let (chance, ink) = (self.ink(Ink::Parchment), self.ink(Ink::Parchment));
        let mut kit = self.kit();
        kit.text(Face::Note, &labels.chance, x + 2, y, Ink::Dim);
        kit.text(Face::Head, &plan.chance, x + 2, y + 16, chance);
        let middle = y + 16 + kit.line_height(Face::Head) / 2;
        if plan.ql.is_some() {
            kit.text(Face::Note, &labels.quality, x + past, y, Ink::Dim);
            let faces = [Face::Name, Face::Action, Face::Body];
            self.quality(&faces, x + past, middle, w - past);
        }

        // An attempt's facts.
        let y = r.y + 298;
        let line = |n: i32| Rect::new(x + 2, y + n * 21, w - 4, 21);
        let gain = self.ink(Ink::Moss);
        let mut kit = self.kit();
        kit.rule(x, y - 6, w);
        kit.fact(&labels.time, &plan.time, line(0), ink);
        if !plan.made.is_empty() {
            kit.fact(&labels.made, &plan.made, line(1), ink);
        }
        kit.fact(&labels.gain, &plan.gain, line(2), gain);
        if w > 260 {
            let end = kit.width(Face::Note, &labels.gain) + x + S3;
            kit.pips(end, line(2).y + 5, plan.stars, PIPS);
        }
        let r3 = line(3);
        if let Some(why) = &card.locked {
            let y = kit.middle(Face::Body, r3);
            let why = kit.fitted(Face::Body, why, r3.w);
            kit.text(Face::Body, &why, r3.x, y, Ink::Danger);
        } else if let Some(tool) = &plan.tool {
            uses(&mut kit, (&tool.name, &tool.ql), plan.tool_band, r3);
        }
        self.foot(Rect::new(x, r.y + r.h - PAD - BAR, w, BAR));
    }

    /// The card low over `r`, one of two rows.
    // check-text: not a data name, the view's words in the player's language
    fn low(&mut self, r: PxRect) {
        let card = self.card;
        let plan = &card.plan;
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        let right = x + w;
        let at = Rect::new(x, r.y + PAD, w, 84);
        let tray = Rect::new(right - 44, at.y + at.h - 26, 40, 40);
        self.ground(r, at, tray);
        let y = at.y + at.h + S1;
        self.name(Face::Action, (x + 2, y), w - tray.w - S3 - S2);
        let ink = self.ink(Ink::Parchment);
        let mut kit = self.kit();
        let y = y + 22;
        let end = kit.text(Face::Name, &plan.chance, x + 2, y, ink) + S2;
        let middle = y + kit.line_height(Face::Name) / 2;
        self.quality(&[Face::Body, Face::Note], end, middle, right - end);
        let row = Rect::new(x + 2, y + 27, w - 4, 20);
        let mut kit = self.kit();
        if let Some(why) = &card.locked {
            let y = kit.middle(Face::Note, row);
            let why = kit.fitted(Face::Note, why, row.w);
            kit.text(Face::Note, &why, row.x, y, Ink::Danger);
        } else {
            let y = kit.middle(Face::Note, row);
            kit.text(Face::Note, &plan.time, row.x, y, Ink::Tan);
            kit.text_right(Face::Note, &plan.made_per_hour, right - 2, y, Ink::Tan);
        }
        self.foot(Rect::new(x, r.y + r.h - PAD - BAR, w, BAR));
    }
}

/// The gain pips: as many as a card shows.
pub const PIPS: u8 = 5;

/// A line saying what is used, its `(name, quality)`, the quality with its
/// hallmark at the right.
fn uses(kit: &mut Kit<'_>, (name, ql): (&str, &str), band: u8, r: PxRect) {
    let y = kit.middle(Face::Note, r);
    kit.text(Face::Note, name, r.x, y, Ink::Dim);
    let x = r.x + r.w - kit.width(Face::Body, ql) - 22;
    let y = kit.middle(Face::Body, r);
    kit.quality(Face::Body, band, ql, x, y);
}

/// The hot end of a bar of work over `bar`, `done` of `of` along, once it
/// has one.
pub fn tip(bar: PxRect, done: u32, of: u32) -> Option<(i32, i32)> {
    let (done, of) = (i64::from(done.min(of)), i64::from(of));
    let along = (i64::from(bar.w) * done).checked_div(of)?;
    let along = i32::try_from(along).ok().filter(|&along| along > 0)?;
    Some((bar.x + along, bar.y + 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grid's part of a page on the game's console.
    const PART: PxRect = Rect::new(240, 256, 1024, 432);

    #[test]
    fn few_cards_stand_tall_and_many_lie_in_two_rows() {
        let grid = |count| Grid::of(count, PART, 16);
        assert_eq!((grid(1).per_row, grid(1).rows), (3, 1));
        assert_eq!((grid(4).per_row, grid(4).rows), (4, 1));
        assert_eq!((grid(9).per_row, grid(9).rows), (4, 2));
        assert!(grid(3).first.h > 2 * grid(9).first.h - 1);
    }

    #[test]
    fn cards_stay_in_their_part_and_apart() {
        for count in [1, 3, 4, 5, 8, 21] {
            let grid = Grid::of(count, PART, 16);
            let shown: Vec<PxRect> = (0..count).filter_map(|i| grid.place(i, 0)).collect();
            assert_eq!(shown.len(), count.min(grid.per_row * grid.rows));
            for (i, r) in shown.iter().enumerate() {
                assert!(r.x >= PART.x && r.x + r.w <= PART.x + PART.w - 16);
                assert!(r.y >= PART.y && r.y + r.h <= PART.y + PART.h);
                for other in &shown[..i] {
                    let beside = r.x >= other.x + other.w + GAP;
                    let under = r.y >= other.y + other.h + GAP;
                    assert!(beside || under, "{count}: {r:?} {other:?}");
                }
            }
        }
        let grid = Grid::of(9, PART, 16);
        assert_eq!(grid.place(0, 1), None, "scrolled past");
        assert_eq!(grid.place(8, 1), grid.place(4, 0));
    }

    #[test]
    fn a_bar_has_a_hot_end_once_it_has_begun() {
        let bar = Rect::new(10, 20, 100, BAR);
        assert_eq!(tip(bar, 0, 10), None);
        assert_eq!(tip(bar, 5, 10), Some((60, 22)));
        assert_eq!(tip(bar, 50, 10), Some((110, 22)));
        assert_eq!(tip(bar, 5, 0), None);
    }
}
