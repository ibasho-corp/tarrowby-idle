//! The Cards painter (`docs/design/look.md`): the page's tab row (shared
//! with the workbench, [`tab_row`]) and its cards on the bench. A card is a
//! patch of leather with a picture of the place in a copper window: its
//! name and what it gives in a tray, the chance and the quality large, then
//! what an hour of it brings, the familiarity, or the molten bar while it
//! runs, its work going on in the picture, and its Start or Stop button. A
//! locked card shows its place by night under a padlock, what it would give
//! in full colour, why it is locked, and how far the skill is toward it.
//!
//! Up to four cards stand tall in one row; more go in rows of low ones
//! ([`Grid`]). Each card is a `CARD` hit whose item is its index, each tab
//! a `TAB` hit. Beside the card under the pointer a slip says what it may
//! find and what it uses up ([`Slip`]).

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::live::{self, Hour};
use super::scroll::BAR_COLS;
use super::work::{self, Work};
use crate::pages::cards::{BOW, CardView, CardsView};
use crate::pages::search::SEARCH_W;
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::space::{BAR, BUTTON, GAP, METER, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, ql_band, widget};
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
    Kit::new(skin, look, buf).tabs(tabs, (r.x, r.y - 6), r.x + r.w);
}

/// [`tab_row`] beside a search box at the right end of its line.
pub fn tab_row_by_search(
    skin: &dyn Skin,
    tabs: &[TabView],
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    let right = r.x + r.w - SEARCH_W - S2;
    Kit::new(skin, look, buf).tabs(tabs, (r.x, r.y - 6), right);
}

/// How large the picture of a card at work is: one of many, one of four, one of three.
pub const AT_WORK: [(i32, i32); 3] = [(218, 84), (218, 156), (304, 172)];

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
    if view.rock.is_some() {
        return (1, 1);
    }
    let part = grid_part(region);
    let grid = Grid::of(view.cards.len(), part.px(), BAR_COLS * part.cell.0);
    (grid.rows, view.cards.len().div_ceil(grid.per_row))
}

/// How many cards a row of the page's inside `region` has.
pub fn across(view: &CardsView, region: &Region) -> usize {
    let part = grid_part(region);
    Grid::of(view.cards.len(), part.px(), BAR_COLS * part.cell.0).per_row
}

/// What the road to the page's place gives, at the right of its tabs.
fn road_tag(
    skin: &dyn Skin,
    view: &CardsView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if let Some(road) = &view.road {
        let r = region.px();
        let mut kit = Kit::new(skin, look, buf);
        super::roads::tag(&mut kit, road, r.x + r.w, r.y - 6);
    }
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
    if let Some(rock) = &view.rock {
        let card = |i: usize, r: PxRect, buf: &mut GlyphBuffer| {
            let Some(card) = view.cards.get(i) else {
                return;
            };
            let n = i32::try_from(i).unwrap_or(0);
            let mut painter = CardPainter {
                skin,
                view,
                card,
                n,
                look,
                buf,
                lack: None,
            };
            painter.hit(r);
            painter.tall(r);
            painter.hits(r, true);
        };
        super::veins::paint(skin, (view, rock), part.px(), look, buf, card);
        tab_row(skin, &view.tabs, region, look, buf);
        road_tag(skin, view, region, look, buf);
        return;
    }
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
            lack: None,
        };
        let tall = grid.rows == 1;
        painter.hit(r);
        if tall {
            painter.tall(r);
        } else {
            painter.low(r);
        }
        painter.hits(r, tall);
    }
    tab_row(skin, &view.tabs, region, look, buf);
    road_tag(skin, view, region, look, buf);
    if let Some(bow) = &view.bow {
        let mut kit = Kit::new(skin, look, buf);
        let r = region.px();
        let w = kit.width(Face::Note, &bow.label) + S4;
        let at = Rect::new(r.x + r.w - w, r.y - 2, w, 28);
        kit.tag(at, bow.lit);
        let y = kit.middle(Face::Note, at) - 1;
        let ink = if bow.lit { Ink::Parchment } else { Ink::Tan };
        kit.text_center(Face::Note, &bow.label, at, y, ink);
        kit.buf.hit(at, widget::BUTTON, BOW);
    }
    let over = look.over().filter(|over| over.widget == widget::CARD.0);
    let over = over.and_then(|over| usize::try_from(over.item).ok());
    if let Some(i) = over
        && let (Some(card), Some(r)) = (view.cards.get(i), grid.place(i, from))
    {
        let slip = Slip::of(card, view);
        slip.paint(r, region.px(), &mut Kit::new(skin, look, buf));
    }
}

/// A thing on a slip: its icon's id, its name, its chance or count.
type Thing<'a> = (&'a str, &'a str, &'a str);

/// The slip beside a card: headings, each over its things with their icon,
/// name and chance or count.
struct Slip<'a> {
    parts: Vec<(&'a str, Vec<Thing<'a>>)>,
    /// What is said under them.
    says: Vec<&'a String>,
}

impl<'a> Slip<'a> {
    /// A slip's width, in whole cells.
    const W: i32 = 272;
    /// From its edge to its words.
    const IN: i32 = PAD + 6;
    /// A heading's line, and a thing's.
    const LINE: i32 = 24;
    const ROW: i32 = 36;

    /// What `card` may find and what it uses up: nothing for work whose
    /// card says it all.
    // check-text: not a data name, the view's words in the player's language
    fn of(card: &'a CardView, view: &'a CardsView) -> Slip<'a> {
        let finds = card.plan.finds.iter();
        let finds = finds.map(|f| (f.icon.id.as_str(), f.name.as_str(), f.chance.as_str()));
        let uses = card.plan.uses.iter();
        let uses = uses.map(|t| (t.icon.id.as_str(), t.name.as_str(), t.count.as_str()));
        let parts = [
            (view.labels.finds.as_str(), finds.collect::<Vec<_>>()),
            (view.labels.uses.as_str(), uses.collect()),
        ];
        let parts = parts.into_iter().filter(|(_, things)| !things.is_empty());
        Slip {
            parts: parts.collect(),
            says: {
                let found = card.trail.iter().filter_map(|t| t.found.as_ref());
                found.chain(&card.speeds).chain(&card.stops).collect()
            },
        }
    }

    /// Its height, in whole cells.
    fn height(&self, kit: &Kit<'_>) -> i32 {
        let part =
            |things: &Vec<_>| Self::LINE + i32::try_from(things.len()).unwrap_or(0) * Self::ROW;
        let h: i32 = self.parts.iter().map(|(_, things)| part(things)).sum();
        let w = Self::W - 2 * Self::IN;
        let lines = self.says.iter().map(|s| kit.lines(Face::Note, s, w).len());
        let lines = i32::try_from(lines.sum::<usize>()).unwrap_or(0);
        (h + lines * kit.line_height(Face::Note) + 2 * PAD + 4 + 15) / 16 * 16
    }

    /// Where it goes for the card over `card` in `page`: to its right, or
    /// its left where the right has no room, and never past the page's foot.
    fn place(&self, kit: &Kit<'_>, card: PxRect, page: PxRect) -> PxRect {
        let h = self.height(kit);
        let right = card.x + card.w + S1;
        let x = if right + Self::W <= page.x + page.w {
            right
        } else {
            card.x - S1 - Self::W
        };
        let y = card.y.min(page.y + page.h - h).max(page.y);
        Rect::new(x / 8 * 8, y / 16 * 16, Self::W, h)
    }

    fn paint(&self, card: PxRect, page: PxRect, kit: &mut Kit<'_>) {
        if self.parts.is_empty() {
            return;
        }
        let r = self.place(kit, card, page);
        kit.clear(r);
        kit.patch(r, Patch::Rest);
        let (x, right) = (r.x + Self::IN, r.x + r.w - Self::IN);
        let mut y = r.y + PAD + 4;
        for (name, things) in &self.parts {
            kit.text(Face::Note, name, x, y, Ink::Tan);
            y += Self::LINE;
            for (icon, name, value) in things {
                kit.icon(icon, false, Rect::new(x, y, 32, 32));
                let line = Rect::new(x, y, right - x, 32);
                let at = kit.middle(Face::Body, line);
                kit.text_right(Face::Body, value, right, at, Ink::Parchment);
                let room = right - x - 40 - kit.width(Face::Body, value) - S2;
                let name = kit.fitted(Face::Note, name, room);
                let at = kit.middle(Face::Note, line);
                kit.text(Face::Note, &name, x + 40, at, Ink::Parchment);
                y += Self::ROW;
            }
        }
        for says in &self.says {
            let room = Rect::new(x, y, right - x, r.y + r.h - y);
            y += kit.text_wrapped(Face::Note, says, room, Ink::Tan);
        }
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
    /// Where the line of what it lacks was painted.
    lack: Option<PxRect>,
}

/// The tray of a thing a card uses up.
const USED: i32 = 32;
/// A card this narrow inside is one of four in a row.
const NARROW: i32 = 260;

impl CardPainter<'_> {
    /// The card's hit over `r`. It comes before the card is painted, or it would lie
    /// over the books and links of its lines.
    fn hit(&mut self, r: PxRect) {
        let item = u32::try_from(self.n).unwrap_or(u32::MAX);
        self.buf.hit(r, widget::CARD, item);
    }

    /// Over the card `r` what it uses up: a tray each at the foot of its window, a
    /// link to where it is had, as the line that says what lacks is.
    fn hits(&mut self, r: PxRect, tall: bool) {
        let (card, lack) = (self.card, self.lack);
        let at = self.window(r, tall);
        let mut kit = self.kit();
        if let (Some(need), Some(at)) = (&card.lack, lack) {
            kit.need_hit(need, at);
        }
        kit.book(card.icon.book, at);
        let mut x = at.x + 6;
        // What only makes the work faster is nothing it lacks.
        let helps = !card.speeds.is_empty();
        let uses = card.plan.uses.iter().map(|need| (need, helps));
        let tool = card.plan.asks_tool.iter().map(|need| (need, false));
        for (need, helps) in uses.chain(tool) {
            let tray = Rect::new(x, at.y + at.h - USED - 6, USED, USED);
            if helps {
                kit.help_tray(need, tray);
            } else {
                kit.need_tray(need, tray);
            }
            kit.need_hit(need, tray);
            x += USED + S2;
        }
        // What lies at a trail's end.
        if let Some(trail) = &card.trail {
            let tray = Rect::new(x, at.y + at.h - USED - 6, USED, USED);
            kit.item(&trail.hide.id, false, tray, Rim::Common);
            kit.book(trail.hide.book, tray);
        }
    }

    /// The window of the card over `r`.
    fn window(&self, r: PxRect, tall: bool) -> PxRect {
        let w = r.w - 2 * PAD;
        let h = match (tall, self.card.locked.is_some()) {
            (false, _) => AT_WORK[0].1,
            (true, true) => 200,
            (true, false) if w <= NARROW => AT_WORK[1].1,
            (true, false) => AT_WORK[2].1,
        };
        Rect::new(r.x + PAD, r.y + PAD, w, h)
    }

    /// The line `why` it can't start from `(x, y)`, noted for its hit.
    fn why(&mut self, why: &str, (face, ink): (Face, Ink), (x, y): (i32, i32), width: i32) {
        let need = self.card.lack.as_ref();
        let mut kit = self.kit();
        let Some(need) = need else {
            let why = kit.fitted(face, why, width);
            kit.text(face, &why, x, y, ink);
            return;
        };
        let end = kit.need_words(need, why, (face, ink), (x, y), width);
        let tall = kit.line_height(face);
        self.lack = Some(Rect::new(x - 4, y - 2, end - x + 8, tall + 4));
    }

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
            (true, _) if card.plan.motion.strikes() => (Patch::Running, Hour::Struck),
            (true, _) => (Patch::Running, Hour::Lit),
            (false, false) => (Patch::Plain, Hour::Dusk),
            (false, true) => (Patch::Locked, Hour::Night),
        };
        if card.active {
            self.kit().halo(r);
        }
        self.kit().patch(r, patch);
        if card.active {
            // An ember rim: the one card that burns.
            self.kit().edge(r, Ink::Heat2);
        }
        let what = (card.action.as_str(), self.view.page.as_str(), self.n);
        live::place(self.skin, what, at, hour, look, self.buf);
        if card.active && card.progress.is_some() {
            let work = Work::of(&card.plan, &card.icon.id);
            let work = work.on_card(&card.action, card.progress, tray);
            work::paint(self.skin, &work, at, look, self.buf);
        }
        let rim = if card.active {
            Rim::Picked
        } else {
            Rim::Common
        };
        let new = &self.view.labels.new;
        let mut kit = self.kit();
        kit.item(&card.icon.id, false, tray, rim);
        let pure = card.pure.as_ref().map(|pure| &pure.mark);
        let pure = pure.filter(|mark| !mark.is_empty());
        let new = (card.new && !card.active && card.locked.is_none()).then_some(new);
        if let Some(mark) = pure.or(new) {
            // On the picture's corner, clear of the book, the name and the tray.
            let w = kit.width(Face::Note, mark) + S3;
            let book = if card.icon.book.is_some() { 24 } else { 0 };
            let plate = Rect::new(at.x + 6 + book, at.y + 6, w, 22);
            kit.fill(plate, Ink::Shade);
            let y = kit.middle(Face::Note, plate) - 1;
            kit.text_center(Face::Note, mark, plate, y, Ink::Moss);
        }
    }

    /// The card's name in `face` over `width` from `(x, y)`.
    // check-text: not a data name, the view's words in the player's language
    fn name(&mut self, face: Face, (x, y): (i32, i32), width: i32) {
        let card = self.card;
        let ink = if card.locked.is_some() {
            Ink::Tan
        } else {
            Ink::Parchment
        };
        let mut kit = self.kit();
        let whole = kit.line_height(face);
        let faces = [face, Face::Action, Face::Note];
        let (face, name) = kit.fitted_in(&faces, &card.name, width);
        // Smaller letters stand on the same line.
        let y = y + (whole - kit.line_height(face)) * 3 / 4;
        kit.text(face, &name, x, y, ink);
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
        if let Some(trail) = card.trail.as_ref().filter(|_| card.locked.is_none()) {
            let mut kit = self.kit();
            let y = kit.middle(Face::Note, bar);
            let end = kit.text(Face::Note, &trail.text, r.x + 2, y, Ink::Parchment) + S2;
            let meter = Rect::new(end, bar.y + 3, (r.x + r.w - end).max(0), METER);
            let (had, of) = trail.signs;
            kit.bar(meter, had.into(), of.into(), Tone::Kept);
            return;
        }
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

    /// The card standing tall over `r`: at a glance whether it works, how
    /// good it comes out and how long it takes; what an hour brings, quieter;
    /// and its button. A locked one shows only what it is and what it needs.
    // check-text: not a data name, the view's words in the player's language
    fn tall(&mut self, r: PxRect) {
        let (card, labels) = (self.card, &self.view.labels);
        if card.locked.is_some() {
            self.tall_locked(r);
            return;
        }
        let plan = &card.plan;
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        let right = x + w;
        // Four to a row: two figures stand large, the time joins the list.
        let narrow = w <= NARROW;
        let at = self.window(r, true);
        let tray = Rect::new(right - 76, at.y + at.h - 44, 72, 72);
        self.ground(r, at, tray);
        let y = at.y + at.h + S1;
        self.name(Face::Name, (x + 2, y), w - tray.w - S2);

        let y = y + 34;
        let past = if narrow { 84 } else { 104 };
        let mut kit = self.kit();
        kit.text(Face::Note, &labels.chance, x + 2, y, Ink::Tan);
        kit.text(Face::Head, &plan.chance, x + 2, y + 16, Ink::Parchment);
        let middle = y + 16 + kit.line_height(Face::Head) / 2;
        let mut time = 0;
        if !narrow {
            time = kit.width(Face::Name, &plan.time) + S2;
            kit.text_right(Face::Note, &labels.time, right - 2, y, Ink::Tan);
            let low = middle - kit.line_height(Face::Name) / 2;
            kit.text_right(Face::Name, &plan.time, right - 2, low, Ink::Parchment);
        }
        if plan.ql.is_some() {
            kit.text(Face::Note, &labels.quality, x + past, y, Ink::Tan);
            let faces = [Face::Name, Face::Action, Face::Body, Face::Note];
            self.quality(&faces, x + past, middle, w - past - time);
        }

        // What an hour of it brings, and what it is done with.
        let y = y + 58;
        let line = |n: i32| Rect::new(x + 2, y + n * 20, w - 4, 20);
        let mut kit = self.kit();
        kit.rule(x, y - 6, w);
        let first = i32::from(narrow);
        if narrow {
            kit.fact(&labels.time, &plan.time, line(0), Ink::Parchment);
        }
        if let Some(trail) = &card.trail {
            kit.fact(&trail.level, &trail.left, line(first), Ink::Tan);
        } else if !plan.made.is_empty() {
            kit.fact(&labels.made, &plan.made, line(first), Ink::Tan);
        }
        kit.fact(&labels.gain, &plan.gain, line(first + 1), Ink::Moss);
        if let Some(tool) = &plan.tool {
            let at = line(first + 2);
            uses(&mut kit, (&tool.name, &tool.ql), plan.tool_band, at);
        }
        if let Some(pure) = &card.pure {
            let at = line(first + 3);
            let ink = (Face::Note, Ink::Ochre);
            let y = kit.middle(Face::Note, at);
            if pure.lump.is_some() {
                kit.need_line(pure.lump.as_ref(), &pure.text, ink, (at.x, y), at.w);
            } else {
                let end = kit.text(Face::Note, &pure.text, at.x, y, Ink::Ochre);
                kit.book_after(pure.icon.book, (end, y), Face::Note);
            }
        }
        let button = Rect::new(x, r.y + r.h - PAD - BUTTON, w, BUTTON);
        self.foot(Rect::new(x, button.y - S1 - BAR, w, BAR));
        self.press(button);
    }

    /// The button of the card over `r`: the card is one hit with it.
    fn press(&mut self, r: PxRect) {
        let button = &self.card.button;
        let press = match (button.enabled, button.lit) {
            (false, _) => Press::Off,
            (true, true) if self.view.busy => Press::Banked,
            (true, true) => Press::Main,
            (true, false) => Press::Quiet,
        };
        let item = u32::try_from(self.n).unwrap_or(u32::MAX);
        self.kit()
            .button(&button.label, r, press, (widget::CARD, item));
    }

    /// A locked card standing tall over `r`: its place by night, a padlock
    /// in its corner, its name and what it gives, then what it needs over how
    /// far that is.
    // check-text: not a data name, the view's words in the player's language
    fn tall_locked(&mut self, r: PxRect) {
        let card = self.card;
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        let at = self.window(r, true);
        let tray = Rect::new(x + w - 76, at.y + at.h - 44, 72, 72);
        self.ground(r, at, tray);
        let mut kit = self.kit();
        kit.padlock(at.x + S2, at.y + S2, 2);
        let y = at.y + at.h + S2;
        self.name(Face::Name, (x + 2, y), w - tray.w - S2);
        let Some(why) = &card.locked else { return };
        let mut kit = self.kit();
        let y = y + 52;
        kit.rule(x, y - S2, w);
        let foot = r.y + r.h - PAD;
        let about = Rect::new(x + 2, y + S1, w - 4, foot - 88 - y);
        kit.text_wrapped(Face::Note, &card.about, about, Ink::Dim);
        // What it needs just over how far that is.
        self.why(why, (Face::Name, Ink::Tan), (x + 2, foot - 74), w - 4);
        let Some((done, of)) = card.toward else {
            return;
        };
        let mut kit = self.kit();
        let words = kit.fitted(Face::Note, &card.toward_text, w);
        kit.text(Face::Note, &words, x + 2, foot - 44, Ink::Dim);
        let bar = Rect::new(x, foot - BAR, w, BAR);
        kit.bar(bar, u64::from(done), u64::from(of), Tone::Kept);
    }

    /// The card low over `r`, one of two rows.
    // check-text: not a data name, the view's words in the player's language
    fn low(&mut self, r: PxRect) {
        let (card, labels) = (self.card, &self.view.labels);
        let plan = &card.plan;
        let (x, w) = (r.x + PAD, r.w - 2 * PAD);
        let right = x + w;
        let at = self.window(r, false);
        let tray = Rect::new(right - 44, at.y + at.h - 26, 40, 40);
        self.ground(r, at, tray);
        let y = at.y + at.h + S1;
        self.name(Face::Action, (x + 2, y), w - tray.w - S2);
        let ink = self.ink(Ink::Parchment);
        let mut kit = self.kit();
        match &card.trail {
            // Beside the book.
            Some(_) if card.locked.is_some() => kit.padlock(at.x + 30, at.y + 4, 1),
            // In the corner across from it, and the try under way along the foot.
            Some(trail) => {
                let w = kit.width(Face::Note, &trail.level) + S3;
                let plate = Rect::new(at.x + at.w - w - 6, at.y + 6, w, 22);
                kit.fill(plate, Ink::Shade);
                let y = kit.middle(Face::Note, plate) - 1;
                kit.text_center(Face::Note, &trail.level, plate, y, Ink::Tan);
                if let Some((done, of)) = card.progress {
                    let foot = Rect::new(at.x, at.y + at.h - 4, at.w - tray.w - S2, 4);
                    kit.fill(foot, Ink::Shade);
                    let done = i64::from(foot.w) * i64::from(done) / i64::from(of.max(1));
                    let done = i32::try_from(done).unwrap_or(0);
                    kit.fill(Rect::new(foot.x, foot.y, done, 4), Ink::Heat2);
                }
            }
            None => {}
        }
        let y = y + 22;
        let end = kit.text(Face::Name, &plan.chance, x + 2, y, ink) + S2;
        let middle = y + kit.line_height(Face::Name) / 2;
        if let Some(trust) = &card.trust {
            let line = Rect::new(end, y, right - end, 28);
            let y = kit.middle(Face::Note, line);
            let trust = kit.fitted(Face::Note, trust, line.w);
            kit.text(Face::Note, &trust, line.x, y, Ink::Tan);
        }
        if let (Some(pure), None) = (&card.pure, &card.locked) {
            let y = kit.middle(Face::Note, Rect::new(end, y, right - end, 28));
            let faces = [Face::Note, Face::Small];
            let book = if pure.icon.book.is_some() { 30 } else { 0 };
            let (face, words) = kit.fitted_in(&faces, &pure.text, right - end - book);
            let end = kit.text(face, &words, end, y, Ink::Tan);
            kit.book_after(pure.icon.book, (end, y), face);
        }
        self.quality(&[Face::Body, Face::Note], end, middle, right - end);
        let row = Rect::new(x + 2, y + 27, w - 4, 20);
        let mut kit = self.kit();
        if let Some(why) = &card.locked {
            let y = kit.middle(Face::Note, row);
            self.why(why, (Face::Note, Ink::Danger), (row.x, y), row.w);
        } else {
            let y = kit.middle(Face::Note, row);
            let end = if let Some(trail) = &card.trail {
                kit.text(Face::Note, &trail.left, row.x, y, Ink::Tan) + S2
            } else {
                let end = kit.text(Face::Note, &plan.time, row.x, y, Ink::Tan) + S2;
                kit.text(Face::Note, &plan.made_per_hour, end, y, Ink::Dim) + S2
            };
            // What an hour teaches, with its label where there is room.
            let from = right - 2 - kit.width(Face::Note, &plan.gain);
            kit.text_right(Face::Note, &plan.gain, right - 2, y, Ink::Moss);
            if from - S1 - kit.width(Face::Note, &labels.gain) >= end {
                kit.text_right(Face::Note, &labels.gain, from - S1, y, Ink::Tan);
            }
        }
        self.foot(Rect::new(x, r.y + r.h - PAD - BAR, w, BAR));
    }
}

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
