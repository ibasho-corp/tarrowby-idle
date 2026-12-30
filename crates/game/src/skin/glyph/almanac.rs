//! The Almanac's painter (ticket 0731): an open book of two sheets of vellum,
//! over it the way the player came and the search. A thing's page has what it
//! is and what it sells for at the left, which stays, and at the right the
//! lists of what it is made of and what is made of it, which scroll. The first
//! pages have the chapters, a chapter and a search one list over both pages.
//!
//! Of all else the left page has the facts, and the lists that fit whole: what
//! doesn't goes first at the right ([`turn`]).
//!
//! What scrolls is a column of [`Block`]s as tall as their words need, measured
//! once for each page ([`crate::pages::almanac::book::Shared`]).

use std::collections::BTreeMap;

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::bank::{press, search};
use crate::pages::almanac::book::{BookView, ChapterView, Laid, Leaf, ListView, item};
use crate::pages::almanac::prices::SellsView;
use crate::pages::almanac::{Entry, Page, RecipeView, Row, Section, Told};
use crate::pages::bank::Fact;
use crate::pages::search::SEARCH_W;
use crate::shell::layout::Region;
use crate::shell::scroll::Bar;
use crate::skin::measure::Measure;
use crate::skin::space::{BUTTON, LINE, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, widget};
use crate::view::{ButtonView, ScrollView};

/// The margin of a page of the book.
const MARGIN: i32 = 20;
/// The picture of a row, of a chapter and of a thing's own page.
const TRAY: i32 = 36;
const PLATE: i32 = 72;
const LARGE: i32 = 104;
/// A chapter's part of the first pages.
const CHAPTER_H: i32 = 122;
/// A heading's height, and a skill's in a list grouped by them.
const HEAD_H: i32 = 32;
const GROUP_H: i32 = 26;
/// How many rows of a long list show at first, and the least of each skill.
const FEW: usize = 8;
const LEAST: usize = 2;
/// How many ways of making a thing show at first.
const WAYS: usize = 2;
/// The most and the least a row of the table is tall: a long one is closer.
const ROW: (i32, i32) = (22, 20);
/// A padlock and its gap.
const LOCK_W: i32 = 20;

/// Where the parts of the book lie in the page's inside.
struct Parts {
    bar: PxRect,
    /// The two sheets.
    sheets: [PxRect; 2],
    /// What is written on, inside their margins.
    pages: [PxRect; 2],
}

fn parts(body: &Region) -> Parts {
    let r = body.px();
    let bar = Rect::new(r.x + S1, r.y, r.w - S2, BUTTON);
    let top = r.y + BUTTON + S2;
    let half = r.w / 4 * 2;
    let sheets = [r.x, r.x + half].map(|x| Rect::new(x, top, half, (r.y + r.h - top - S1) / 2 * 2));
    let inside = |s: PxRect| Rect::new(s.x + MARGIN, s.y + S3, s.w - 2 * MARGIN, s.h - 2 * S3);
    Parts {
        bar,
        pages: sheets.map(inside),
        sheets,
    }
}

/// The part of the book that scrolls, in whole cells for its bar.
fn list_of(view: &BookView, body: &Region) -> Region {
    let [left, right] = parts(body).pages;
    let (r, top) = match &*view.leaf {
        Leaf::Page(_) => (right, right.y),
        // Under its title.
        _ => (
            Rect::new(left.x, left.y, right.x + right.w - left.x, left.h),
            left.y + HEAD_H + S2,
        ),
    };
    let (cw, ch) = body.cell;
    let y = (top + ch - 1) / ch;
    let foot = (r.y + r.h) / ch;
    // The bar is in the margin.
    let right = (r.x + r.w + S2) / cw;
    Region::new(
        Rect::new(r.x / cw, y, right - r.x / cw, foot - y),
        body.cell,
    )
}

/// A part of a page, one under the other.
enum Block<'a> {
    /// A heading, and the hit that shows all of its list, or fewer.
    Head(&'a str),
    /// The skill whose work the rows under it are.
    Group(&'a Row),
    /// Things side by side.
    Rows(Vec<&'a Row>),
    /// A line of words.
    Line(&'a str),
    /// What waits for something.
    Locked(&'a str),
    /// A fact of the left page.
    Told(&'a Told),
    /// Facts in one line.
    Facts(&'a [Fact]),
    /// The button that shows all of a list, or fewer.
    More(u32, bool),
    /// Room under a list.
    Gap,
}

/// The blocks of `all` rows, `across` side by side.
fn rows<'a>(out: &mut Vec<Block<'a>>, all: &[&'a Row], across: usize) {
    out.extend(all.chunks(across).map(|some| Block::Rows(some.to_vec())));
}

/// A way of making: what goes in, then what it is done by.
// check-text: not a data name, the view's words in the player's language
fn recipe<'a>(out: &mut Vec<Block<'a>>, view: &'a RecipeView) {
    if !view.name.is_empty() {
        out.push(Block::Line(&view.name));
    }
    if !view.locked.is_empty() {
        out.push(Block::Locked(&view.locked));
    }
    let all: Vec<&Row> = view.materials.rows.iter().collect();
    rows(out, &all, 2);
    if !view.materials.undiscovered.is_empty() {
        out.push(Block::Line(&view.materials.undiscovered));
    }
    let needs: Vec<&Row> = view.needs.iter().collect();
    rows(out, &needs, 2);
    out.push(Block::Facts(&view.facts));
    if let Some(gives) = &view.gives {
        out.push(Block::Head(&gives.title));
        let all: Vec<&Row> = gives.rows.iter().collect();
        rows(out, &all, 2);
        if !gives.undiscovered.is_empty() {
            out.push(Block::Line(&gives.undiscovered));
        }
    }
}

/// The lists of `page` as they are written: the left page's own first.
fn lists(page: &Page) -> impl Iterator<Item = &Section> {
    page.left.iter().chain(&page.sections)
}

/// Whether `section` shows only some of its rows until it is asked for all.
fn long(section: &Section) -> bool {
    section.rows.len() > FEW + LEAST
}

/// `section`, all of it, without the heads of its skills.
fn whole_list(section: &Section) -> Vec<Block<'_>> {
    let mut out = vec![Block::Head(&section.title)];
    let all: Vec<&Row> = section.rows.iter().collect();
    rows(&mut out, &all, 2);
    if !section.undiscovered.is_empty() {
        out.push(Block::Line(&section.undiscovered));
    }
    out.push(Block::Gap);
    out
}

/// Which lists of `page` the left page has, `room` tall under its facts: its
/// own that fit whole, or where it has none the first other that does. The
/// right page is never left without any.
fn turn(measure: Measure<'_>, page: &Page, (wide, mut room): (i32, i32)) -> Vec<bool> {
    let mut left = vec![false; lists(page).count()];
    if page.sells.is_some() {
        return left;
    }
    let tall = |section: &Section| {
        let blocks = whole_list(section);
        let tall = blocks.iter().map(|b| height(measure, b, wide, 2));
        tall.sum::<i32>()
    };
    let more = page.recipes.len();
    let own = page.left.len();
    for (at, section) in lists(page).enumerate() {
        let taken = left.iter().filter(|there| **there).count();
        // Past its own lists only one, and never the last of all.
        if (at >= own && taken > 0) || taken + 1 == left.len() + more {
            // cut: the right page has the others.
            break;
        }
        let tall = tall(section);
        if !long(section) && tall <= room {
            room -= tall;
            left[at] = true;
        }
    }
    left
}

/// The left page's facts and lists, those that are `left` there.
fn left_blocks<'a>(page: &'a Page, left: &[bool]) -> Vec<Block<'a>> {
    let mut out: Vec<Block<'a>> = page.facts.iter().map(Block::Told).collect();
    if !out.is_empty() {
        out.push(Block::Gap);
    }
    let own = lists(page).zip(left).filter(|(_, left)| **left);
    out.extend(own.flat_map(|(section, _)| whole_list(section)));
    out
}

/// What the right page of `page` shows, `whole` being the lists shown whole
/// and `left` those the left page has.
fn blocks<'a>(page: &'a Page, whole: &[u32], left: &[bool]) -> Vec<Block<'a>> {
    let mut out = Vec::new();
    if !page.recipes.is_empty() {
        out.push(Block::Head(&page.recipes_title));
        let all = whole.contains(&item::ALL);
        let most = if all { page.recipes.len() } else { WAYS };
        // cut: the button under them shows the others.
        for (n, view) in page.recipes.iter().take(most).enumerate() {
            if n > 0 {
                out.push(Block::Gap);
            }
            recipe(&mut out, view);
        }
        if page.recipes.len() > WAYS {
            out.push(Block::More(item::ALL, all));
        }
        out.push(Block::Gap);
    }
    let there = left.iter().chain(std::iter::repeat(&false));
    for ((hit, section), left) in (item::ALL + 1..).zip(lists(page)).zip(there) {
        if *left {
            continue;
        }
        out.push(Block::Head(&section.title));
        let all = whole.contains(&hit);
        let long = long(section);
        let groups = section.skills.len().max(1);
        let each = (FEW / groups).next_multiple_of(2).max(LEAST);
        let most = if all || !long { usize::MAX } else { each };
        if section.skills.is_empty() {
            // cut: the button under them shows the others.
            let some: Vec<&Row> = section.rows.iter().take(most).collect();
            rows(&mut out, &some, 2);
        } else {
            let own = section
                .skills
                .iter()
                .map(|(id, row)| (Some(*id), Some(row)));
            for (id, head) in own.chain([(None, None)]) {
                let some = section.rows.iter().filter(|row| row.skill == id);
                // cut: the button under them shows the others.
                let some: Vec<&Row> = some.take(most).collect();
                if !some.is_empty() {
                    out.extend(head.map(Block::Group));
                }
                rows(&mut out, &some, 2);
            }
        }
        if !section.undiscovered.is_empty() {
            out.push(Block::Line(&section.undiscovered));
        }
        if long {
            out.push(Block::More(hit, all));
        }
        out.push(Block::Gap);
    }
    // Nothing comes after the last.
    out.pop();
    out
}

/// The blocks of what scrolls.
fn blocks_of<'a>(view: &'a BookView, left: &[bool]) -> Vec<Block<'a>> {
    match &*view.leaf {
        Leaf::Page(page) => blocks(page, &view.whole, left),
        Leaf::List(list) => {
            let all: Vec<&Row> = list.rows.iter().collect();
            let mut out = Vec::new();
            rows(&mut out, &all, 4);
            out
        }
        Leaf::Contents(_) => Vec::new(),
    }
}

/// Where the things of a row of `n` go in `r`: four are two on each page,
/// clear of the fold.
fn columns(n: usize, r: PxRect) -> Vec<(i32, i32)> {
    let fold = if n > 2 { 2 * MARGIN } else { 0 };
    let n = i32::try_from(n).unwrap_or(1);
    let wide = (r.w - fold - (n - 1) * S2) / n / 2 * 2;
    let after = |at| if at >= 2 { fold } else { 0 };
    (0..n)
        .map(|at| (r.x + at * (wide + S2) + after(at), wide))
        .collect()
}

/// The words of a row `wide`, in lines: its name, and what is said under it.
struct Words {
    name: (Face, Vec<String>),
    under: Vec<String>,
    pays: bool,
    locked: Vec<String>,
}

impl Words {
    // check-text: not a data name, the view's words in the player's language
    fn of(measure: Measure<'_>, row: &Row, wide: i32) -> Words {
        let room = wide - TRAY - S2 - S1;
        let mut name = (Face::Body, measure.lines_kept(Face::Body, &row.name, room));
        if name.1.len() > 1 {
            name = (Face::Note, measure.lines_kept(Face::Note, &row.name, room));
        }
        let under = match (&*row.amount, &*row.note) {
            ("", note) => note.to_owned(),
            (amount, "") => amount.to_owned(),
            (amount, note) => format!("{amount}, {note}"),
        };
        let lines = |words: &str, room| match words {
            "" => Vec::new(),
            words => measure.lines_kept(Face::Note, words, room),
        };
        Words {
            name,
            under: lines(&under, room),
            pays: row.pays.is_some(),
            locked: lines(&row.locked, room - LOCK_W),
        }
    }

    fn tall(&self, measure: Measure<'_>) -> i32 {
        let of = |face, lines: &[String]| {
            measure.line_height(face) * i32::try_from(lines.len()).unwrap_or(1)
        };
        let price = if self.pays { LINE } else { 0 };
        let under = of(Face::Note, &self.under) + of(Face::Note, &self.locked);
        of(self.name.0, &self.name.1) + price + under
    }
}

/// How tall `block` is over a list `wide`; `across` things stand side by side.
fn height(measure: Measure<'_>, block: &Block<'_>, wide: i32, across: usize) -> i32 {
    match block {
        Block::Head(_) => HEAD_H,
        Block::Group(_) => GROUP_H,
        Block::Rows(all) => {
            let (_, wide) = columns(across, Rect::new(0, 0, wide, 0))[0];
            let tall = all
                .iter()
                .map(|row| Words::of(measure, row, wide).tall(measure));
            tall.max().unwrap_or(0).max(TRAY) / 2 * 2 + S2
        }
        Block::Line(words) => measure.tall(Face::Body, words, wide) + S1,
        Block::Locked(words) => measure.tall(Face::Note, words, wide - LOCK_W) + S2,
        Block::Told(fact) => match told_lines(measure, fact, wide) {
            Some(lines) => LINE + i32::try_from(lines.len()).unwrap_or(1) * LINE,
            None => LINE,
        },
        Block::Facts(_) => LINE + S1,
        Block::More(..) => BUTTON + S1,
        Block::Gap => S2,
    }
}

/// The lines of a fact too long to stand beside its label: they go under it.
// check-text: not a data name, the view's words in the player's language
fn told_lines(measure: Measure<'_>, fact: &Told, wide: i32) -> Option<Vec<String>> {
    let label = measure.width(Face::Note, &fact.label);
    let value = measure.width(Face::Body, &fact.value);
    (label + S4 + value > wide).then(|| measure.lines_kept(Face::Body, &fact.value, wide - S3))
}

/// How many things of `view` stand side by side.
fn across(view: &BookView) -> usize {
    if matches!(&*view.leaf, Leaf::Page(_)) {
        2
    } else {
        4
    }
}

/// How wide what scrolls is, beside its bar.
fn width(list: &Region) -> i32 {
    list.px().w - super::scroll::BAR_COLS * list.cell.0 - S2
}

/// The heights of the blocks of `view`, measured the first time, and the lists
/// its left page has.
fn laid<'a>(view: &'a BookView, body: &Region, measure: Measure<'_>) -> &'a Laid {
    view.leaf.laid.get_or_init(|| {
        let left = match &*view.leaf {
            Leaf::Page(page) => {
                let r = parts(body).pages[0];
                let top = top(measure, page, view.go.is_some(), r);
                let facts = page.facts.iter().map(Block::Told);
                let facts = facts.map(|b| height(measure, &b, r.w, 2));
                let room = r.y + r.h - top - facts.sum::<i32>() - S2;
                turn(measure, page, (r.w, room))
            }
            _ => Vec::new(),
        };
        let wide = width(&list_of(view, body));
        let all = blocks_of(view, &left);
        let tall = all.iter().map(|b| height(measure, b, wide, across(view)));
        Laid {
            heights: tall.collect(),
            left,
        }
    })
}

/// The window on what scrolls from the block `at`. Its end is where the last
/// ones just fit, so that there is always a page full of them.
pub fn window(view: &BookView, at: u16, body: &Region, measure: Measure<'_>) -> ScrollView {
    let heights = &laid(view, body, measure).heights;
    let mut left = list_of(view, body).px().h;
    let fit = heights.iter().rev().take_while(|&&tall| {
        left -= tall;
        left >= 0
    });
    ScrollView::new(at, fit.count().max(1), heights.len())
}

/// Counts the links to each page in a frame, so that each lights alone.
#[derive(Default)]
struct Links(BTreeMap<Entry, u32>);

impl Links {
    fn hit(&mut self, kit: &mut Kit<'_>, at: PxRect, leads: Entry) {
        let nth = self.0.entry(leads).or_default();
        kit.link_to(at, (widget::ALMANAC, leads.hit(*nth)));
        *nth += 1;
    }
}

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &BookView,
    scroll: ScrollView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let Parts { bar, sheets, pages } = parts(body);
    let mut kit = Kit::new(skin, look, buf);
    over(&mut kit, view, bar);
    for sheet in sheets {
        kit.vellum(sheet, false);
    }
    fold(&mut kit, sheets[1]);
    let mut links = Links::default();
    match &*view.leaf {
        Leaf::Contents(all) => {
            for ((title, chapters), r) in all.iter().zip(pages) {
                heading(&mut kit, title, r);
                contents(&mut kit, chapters, r);
            }
            return;
        }
        Leaf::List(list) => titles(&mut kit, list, pages),
        Leaf::Page(page) => {
            let r = pages[0];
            sheet(&mut kit, page, view.go.as_ref(), r);
            let mut y = top(kit.measure(), page, view.go.is_some(), r);
            let left = laid(view, body, kit.measure()).left.clone();
            for block in left_blocks(page, &left) {
                let tall = height(kit.measure(), &block, r.w, 2);
                let at = Rect::new(r.x, y, r.w, tall);
                paint_block(&mut kit, view, &block, at, &mut links);
                y += tall;
            }
        }
    }
    let whole = list_of(view, body);
    let wide = width(&whole);
    super::scroll::paint(skin, Bar::Page, scroll, &whole, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let Laid { heights, left } = laid(view, body, kit.measure()).clone();
    let r = whole.px();
    let mut y = r.y;
    let from = usize::from(scroll.first);
    let all = blocks_of(view, &left);
    let all: Vec<(&Block<'_>, i32)> = all.iter().zip(heights).skip(from).collect();
    for (n, &(block, tall)) in all.iter().enumerate() {
        // A heading isn't left alone at the foot.
        let over = matches!(block, Block::Head(_) | Block::Group(_));
        let next = all.get(n + 1).map_or(0, |(_, tall)| *tall);
        let needs = if over { tall + next } else { tall };
        if y + needs > r.y + r.h {
            // cut: it scrolls.
            break;
        }
        let at = Rect::new(r.x, y, wide, tall);
        paint_block(&mut kit, view, block, at, &mut links);
        y += tall;
    }
}

/// The way here and the search, on the leather over the book.
// check-text: not a data name, the view's words in the player's language
fn over(kit: &mut Kit<'_>, view: &BookView, r: PxRect) {
    let mut x = r.x;
    for (hit, button) in (item::BACK..).zip(&view.ways) {
        let wide = kit.button_width(button.label.as_str());
        let at = Rect::new(x, r.y, wide, r.h);
        kit.button(&button.label, at, press(button), (widget::BUTTON, hit));
        x += wide + S1;
    }
    let find = Rect::new(r.x + r.w - SEARCH_W, r.y, SEARCH_W, r.h);
    let words = (&*view.search, view.searching, view.search_clear.as_deref());
    search(kit, words, find, item::SEARCH);
    // The first pages are no way yet.
    if view.trail.len() < 2 {
        return;
    }
    // The last steps, as many as there is room for.
    let (from, end) = (x + S3, find.x - S3);
    let step = |kit: &Kit<'_>, name: &str| kit.link_width(Face::Note, name) + S2;
    let mut left = end - from;
    let last = view.trail.iter().rev().take_while(|name| {
        left -= step(kit, name);
        left >= 0
    });
    let first = view.trail.len() - last.count().max(1).min(view.trail.len());
    let mut x = from;
    let y = kit.middle(Face::Note, r);
    let here = view.trail.len().saturating_sub(1);
    for (at, name) in view.trail.iter().enumerate().skip(first) {
        if at == here {
            let name = kit.fitted(Face::Note, name, end - x);
            kit.text(Face::Note, &name, x, y, Ink::Parchment);
            // cut: this page is the last.
            break;
        }
        let wide = kit.link_width(Face::Note, name);
        let line = Rect::new(x - S1, r.y + 2, wide + S2, r.h - 4);
        let hit = item::STEP + u32::try_from(at).unwrap_or(0);
        kit.link(Face::Note, name, (x, y), Ink::Tan);
        kit.link_hit(line, hit);
        x += wide + S2;
    }
}

/// The fold between the two sheets, `right` being the second: the paper
/// darkens towards it.
fn fold(kit: &mut Kit<'_>, right: PxRect) {
    for (off, wide) in [(-10, 2), (-6, 2), (4, 2), (8, 2)] {
        let line = Rect::new(right.x + off, right.y + 2, wide, right.h - 4);
        kit.fill(line, Ink::ScriptRule);
    }
    let middle = Rect::new(right.x - 4, right.y, 8, right.h);
    kit.fill(middle, Ink::ScriptRule);
    kit.fill(Rect::new(right.x - 2, right.y, 4, right.h), Ink::ScriptDim);
}

/// A heading over `r`, a rule under it.
fn heading(kit: &mut Kit<'_>, title: &str, r: PxRect) {
    kit.text(Face::Name, title, r.x, r.y, Ink::ScriptCoin);
    kit.fill(Rect::new(r.x, r.y + HEAD_H - S1, r.w, 2), Ink::ScriptRule);
}

/// The title of a list over both pages, and what isn't in it.
fn titles(kit: &mut Kit<'_>, view: &ListView, [left, right]: [PxRect; 2]) {
    heading(kit, &view.title, left);
    kit.fill(
        Rect::new(right.x, right.y + HEAD_H - S1, right.w, 2),
        Ink::ScriptRule,
    );
    let end = right.x + right.w;
    kit.text_right(Face::Note, &view.more, end, right.y + S1, Ink::ScriptDim);
    if !view.none.is_empty() {
        let y = left.y + left.h / 3;
        kit.text_center(Face::Name, &view.none, left, y, Ink::ScriptDim);
    }
}

/// The chapters under their heading, three side by side, each a click.
// check-text: not a data name, the view's words in the player's language
fn contents(kit: &mut Kit<'_>, all: &[ChapterView], r: PxRect) {
    let wide = r.w / 3 / 2 * 2;
    for (n, chapter) in (0..).zip(all) {
        let (x, y) = (r.x + n % 3 * wide, r.y + HEAD_H + S2 + n / 3 * CHAPTER_H);
        let at = Rect::new(x, y, wide, CHAPTER_H - S1);
        let tray = Rect::new(x + (wide - PLATE) / 4 * 2, y + S2, PLATE, PLATE);
        kit.item(&chapter.icon.id, false, tray, Rim::Common);
        let name = tray.y + PLATE + S1;
        kit.text_center(Face::Action, &chapter.name, at, name, Ink::Script);
        kit.link_hit(at, item::CHAPTER + chapter.at);
    }
}

/// Where the facts of the left page begin: under its head and what it is, as
/// [`sheet`] paints them.
// check-text: not a data name, the view's words in the player's language
fn top(measure: Measure<'_>, page: &Page, goes: bool, r: PxRect) -> i32 {
    let wide = r.w - LARGE - S3;
    let mut y = r.y - S1 + measure.tall(Face::Head, &page.name, wide);
    y += measure.line_height(Face::Note) + S1;
    if !page.locked.is_empty() {
        y += measure.tall(Face::Note, &page.locked, wide - 2 - LOCK_W) + S1;
    }
    if goes {
        y = y.max(r.y + LARGE - BUTTON) + BUTTON;
    }
    y = y.max(r.y + LARGE) + S2;
    if !page.about.is_empty() {
        y += measure.tall(Face::Body, &page.about, r.w) + S2;
    }
    y
}

/// The left page: what the thing is, how many the player has, what it sells
/// for and the way to it.
// check-text: not a data name, the view's words in the player's language
fn sheet(kit: &mut Kit<'_>, page: &Page, go: Option<&ButtonView>, r: PxRect) {
    let tray = Rect::new(r.x, r.y, LARGE, LARGE);
    kit.item(&page.icon.id, false, tray, Rim::Common);
    let x = r.x + LARGE + S3;
    let wide = r.x + r.w - x;
    let step = kit.line_height(Face::Head);
    let mut y = r.y - S1;
    for line in kit.measure().lines_kept(Face::Head, &page.name, wide) {
        kit.text(Face::Head, &line, x, y, Ink::Script);
        y += step;
    }
    kit.text(Face::Note, &page.sort, x + 2, y, Ink::ScriptCoin);
    y += kit.line_height(Face::Note) + S1;
    if !page.locked.is_empty() {
        y += locked(kit, &page.locked, Rect::new(x + 2, y, wide - 2, 0)) + S1;
    }
    if let Some(go) = go {
        let wide = (kit.button_width(go.label.as_str()) + S4).min(wide);
        // At the picture's foot, or under a long name.
        let at = Rect::new(x + 2, y.max(r.y + LARGE - BUTTON), wide - 2, BUTTON);
        kit.button(&go.label, at, Press::Main, (widget::BUTTON, item::GO));
        y = at.y + BUTTON;
    }
    y = y.max(r.y + LARGE) + S2;
    if !page.about.is_empty() {
        let room = Rect::new(r.x, y, r.w, r.y + r.h - y);
        y += wrapped(kit, &page.about, room, Ink::Script) + S2;
    }
    if let Some(have) = &page.have {
        // Its facts go before that: what a trap does.
        let facts = page.facts.iter().map(Block::Told);
        y += facts
            .map(|b| height(kit.measure(), &b, r.w, 2))
            .sum::<i32>();
        kit.fill(Rect::new(r.x, y, r.w, 2), Ink::ScriptRule);
        y += S1;
        kit.fact(
            &have.label,
            &have.value,
            Rect::new(r.x, y, r.w, LINE),
            Ink::Script,
        );
        y += LINE + S1;
    }
    if let Some(view) = &page.sells {
        sells(kit, view, Rect::new(r.x, y, r.w, r.y + r.h - y));
    }
}

/// What it sells for from the top of `r`, the rows of the player's own quality
/// lit.
// check-text: not a data name, the view's words in the player's language
fn sells(kit: &mut Kit<'_>, view: &SellsView, r: PxRect) {
    if view.rows.is_empty() {
        let line = Rect::new(r.x, r.y, r.w, LINE);
        kit.fact(&view.title, &view.none, line, Ink::Script);
        return;
    }
    let lines = i32::try_from(view.rows.len() + 1).unwrap_or(1);
    let size = if view.bundle.is_some() { LINE + S1 } else { 0 };
    let room = r.h - HEAD_H - size;
    // Far past the sheet's margin the title makes room: the heads of the columns say it.
    let titled = room + S3 >= lines * ROW.1;
    let (mut y, room) = if titled {
        heading(kit, &view.title, r);
        (r.y + HEAD_H, room)
    } else {
        (r.y, room + HEAD_H)
    };
    let row_h = room / lines / 2 * 2;
    let row_h = row_h.clamp(ROW.1, ROW.0);
    // The columns: the quality, the method, and the price at the right.
    let method = r.x + 96;
    let end = r.x + r.w - S2;
    let [quality, how, pays] = &view.heads;
    kit.text(Face::Note, quality, r.x + S2, y, Ink::ScriptDim);
    kit.text(Face::Note, how, method, y, Ink::ScriptDim);
    kit.text_right(Face::Note, pays, end, y, Ink::ScriptDim);
    y += row_h;
    let mut before = None;
    for row in &view.rows {
        let at = Rect::new(r.x, y, r.w, row_h);
        let line = kit.middle(Face::Body, at);
        let ink = if row.yours {
            kit.fill(at, Ink::Tag);
            Ink::Parchment
        } else {
            Ink::Script
        };
        // A quality sold two ways is said once.
        if before != Some(row.ql) || row.yours {
            kit.text(Face::Body, &row.quality, r.x + S2, line, ink);
        }
        before = Some(row.ql);
        let after = kit.text(Face::Body, &row.method, method, line, ink);
        if row.yours {
            let y = kit.middle(Face::Note, at);
            kit.text(Face::Note, &view.yours, after + S3, y, Ink::Tan);
        }
        let price = if row.yours {
            Ink::Ochre
        } else {
            Ink::ScriptCoin
        };
        let wide = kit.coins_width(Face::Body, row.pays.copper);
        kit.coins(Face::Body, row.pays.copper, (end - wide, line), price);
        y += row_h;
    }
    if let Some((label, size)) = &view.bundle {
        let at = Rect::new(r.x, y + S1, r.w, LINE);
        kit.fact(label, size, at, Ink::Script);
    }
}

/// `words` from the top of `r`; says how tall they are.
fn wrapped(kit: &mut Kit<'_>, words: &str, r: PxRect, ink: Ink) -> i32 {
    let step = kit.line_height(Face::Body);
    let mut y = r.y;
    for line in kit.measure().lines_kept(Face::Body, words, r.w) {
        kit.text(Face::Body, &line, r.x, y, ink);
        y += step;
    }
    y - r.y
}

/// A padlock and what is needed, from the top of `r`; says how tall it is.
fn locked(kit: &mut Kit<'_>, words: &str, r: PxRect) -> i32 {
    let step = kit.line_height(Face::Note);
    kit.padlock(r.x, r.y + 2, 1);
    let mut y = r.y;
    for line in kit.measure().lines_kept(Face::Note, words, r.w - LOCK_W) {
        kit.text(Face::Note, &line, r.x + LOCK_W, y, Ink::ScriptDim);
        y += step;
    }
    y - r.y
}

/// `block` over `r`.
// check-text: not a data name, the view's words in the player's language
fn paint_block(
    kit: &mut Kit<'_>,
    view: &BookView,
    block: &Block<'_>,
    r: PxRect,
    links: &mut Links,
) {
    match block {
        Block::Head(title) => heading(kit, title, r),
        Block::Group(skill) => {
            let icon = Rect::new(r.x, r.y + 4, 16, 16);
            kit.icon(&skill.icon.id, false, icon);
            let y = kit.middle(Face::Note, Rect::new(r.x, r.y, r.w, GROUP_H - 2));
            let end = kit.link(Face::Note, &skill.name, (r.x + 24, y), Ink::ScriptCoin);
            let line = Rect::new(r.x, r.y, end + S1 - r.x, GROUP_H - 2);
            links.hit(kit, line, skill.leads);
        }
        Block::Rows(all) => {
            let columns = columns(across(view), r);
            for (row, (x, wide)) in all.iter().zip(columns) {
                paint_row(kit, row, Rect::new(x, r.y, wide, r.h - S1), links);
            }
        }
        Block::Line(words) => {
            wrapped(kit, words, r, Ink::ScriptDim);
        }
        Block::Locked(words) => {
            locked(kit, words, r);
        }
        Block::Told(fact) => {
            let line = Rect::new(r.x, r.y, r.w, LINE);
            if let Some(copper) = fact.copper {
                kit.fact(&fact.label, "", line, Ink::Script);
                let wide = kit.coins_width(Face::Body, copper);
                let at = (r.x + r.w - wide, kit.middle(Face::Body, line));
                kit.coins(Face::Body, copper, at, Ink::ScriptCoin);
            } else if let Some(lines) = told_lines(kit.measure(), fact, r.w) {
                kit.fact(&fact.label, "", line, Ink::Script);
                for (n, words) in (1..).zip(&lines) {
                    let at = Rect::new(r.x, r.y + n * LINE, r.w, LINE);
                    let y = kit.middle(Face::Body, at);
                    kit.text(Face::Body, words, r.x + S3, y, Ink::Script);
                }
            } else {
                kit.fact(&fact.label, &fact.value, line, Ink::Script);
            }
        }
        Block::Facts(facts) => {
            let columns = columns(2, r);
            for (fact, (x, wide)) in facts.iter().zip(columns) {
                let at = Rect::new(x, r.y, wide - S3, LINE);
                kit.fact(&fact.label, &fact.value, at, Ink::Script);
            }
        }
        Block::More(hit, whole) => {
            let label = &view.all[usize::from(*whole)];
            let wide = kit.button_width(label.as_str());
            let at = Rect::new(r.x, r.y, wide, BUTTON);
            kit.button(label, at, Press::Quiet, (widget::BUTTON, *hit));
        }
        Block::Gap => {}
    }
}

/// A thing over `r`: its picture, its name, how many or what for, and what it
/// waits for. All of it is the click.
// check-text: not a data name, the view's words in the player's language
fn paint_row(kit: &mut Kit<'_>, row: &Row, r: PxRect, links: &mut Links) {
    let words = Words::of(kit.measure(), row, r.w);
    let shut = !row.locked.is_empty();
    let tray = Rect::new(r.x + 2, r.y + 2, TRAY - 4, TRAY - 4);
    kit.item(&row.icon.id, shut, tray, Rim::Common);
    let x = r.x + TRAY + S2;
    // One line stands at the middle of its picture.
    let mut y = r.y + (TRAY - words.tall(kit.measure())).max(0) / 2;
    let (face, name) = &words.name;
    for line in name {
        kit.text(*face, line, x, y, Ink::Script);
        y += kit.line_height(*face);
    }
    let step = kit.line_height(Face::Note);
    for line in &words.under {
        kit.text(Face::Note, line, x, y, Ink::ScriptDim);
        y += step;
    }
    if let Some(copper) = row.pays {
        let at = Rect::new(x, y, 0, LINE);
        let line = kit.middle(Face::Note, at);
        kit.coins(Face::Note, copper, (x, line), Ink::ScriptCoin);
        y += LINE;
    }
    if shut {
        locked(kit, &row.locked, Rect::new(x, y, r.x + r.w - x - S1, 0));
    }
    links.hit(kit, r, row.leads);
}
