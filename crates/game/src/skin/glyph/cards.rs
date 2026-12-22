//! The glyph skin's Cards painter: the page's tab row (shared with the
//! workbench, [`tab_row`]) and its grid of cards, three to a row, each a
//! square card frame (the running card's in the focus ink). Inside: its
//! name; its icon, large, and beside it the chance and the gain pips, the
//! time and the quality range, the skill and the items per hour; the tool
//! or the inputs (or, on a locked card, why); and the familiarity with its
//! bar, or on the running card its attempt's bar. Each card is a `CARD` hit whose item is
//! its index, each tab a `TAB` hit.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::scroll::{BAR_COLS, height};
use super::shell::{cols, print_to};
use crate::pages::cards::{CardView, CardsView};
use crate::shell::layout::{Region, Size};
use crate::shell::scroll::Bar;
use crate::skin::{FrameKind, Ink, Look, Skin, icon_over, target, widget};
use crate::view::{Level, ScrollView, TabView};

/// Cards to a row.
pub const PER_ROW: i32 = 3;
/// A card's height in cells, its frame included.
pub const CARD_ROWS: i32 = 9;
/// A card's icon, in cells: 64 pixels square.
const ICON: (i32, i32) = (8, 4);
/// The tab row and the rule under it.
pub const TAB_ROWS: i32 = 2;
/// Between two tabs.
const TAB_GAP: i32 = 2;

/// Paints the tabs in the top row of `region` and a rule under them:
/// the tab shown in ochre, underlined; each a `TAB` hit.
pub fn tab_row(
    skin: &dyn Skin,
    tabs: &[TabView],
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let (y, end) = (region.cells.y, region.right());
    let rule: String =
        std::iter::repeat_n('─', usize::try_from(region.cells.w.max(0)).unwrap_or(0)).collect();
    buf.print_fg(region.cells.x, y + 1, &rule, look.ink(Ink::Edge));
    let mut x = region.cells.x + 1;
    for (i, tab) in tabs.iter().enumerate() {
        let w = cols(&tab.label).min(end - x);
        if w <= 0 {
            break;
        }
        let r = Region::new(Rect::new(x, y, w, 1), region.cell);
        let ink = if tab.current { Ink::Ochre } else { Ink::Dim };
        print_to(buf, x, y, end, &tab.label, look.ink(ink));
        if tab.current {
            let px = r.px();
            let under = Rect::new(px.x, px.y + px.h - 2, px.w, 2);
            skin.bar(under, 1, 1, Ink::Ochre, look, buf);
        }
        target(buf, &r, widget::TAB, u32::try_from(i).unwrap_or(u32::MAX));
        x += w + TAB_GAP;
    }
}

/// How many rows of cards the page's inside `region` shows, and how many
/// there are.
pub fn rows(view: &CardsView, region: &Region) -> (usize, usize) {
    let side = |n: i32| usize::try_from(n.max(1)).unwrap_or(1);
    let room = height(region).saturating_sub(side(TAB_ROWS));
    (
        room / side(CARD_ROWS),
        view.cards.len().div_ceil(side(PER_ROW)),
    )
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
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let (Some(tabs), Some(grid)) = (parts.first(), parts.get(1)) else {
        return;
    };
    tab_row(skin, &view.tabs, tabs, look, buf);
    let per_row = usize::try_from(PER_ROW).unwrap_or(1);
    super::scroll::paint(Bar::Page, scroll, grid, look, buf);
    let (first, shown) = (usize::from(scroll.first), usize::from(scroll.shown));
    // The bar's cells are kept free, so a card is as wide without one.
    let card_w = (grid.cells.w - BAR_COLS - (PER_ROW - 1)) / PER_ROW;
    for (i, card) in view.cards.iter().enumerate() {
        let row = i / per_row;
        if row < first || row >= first + shown {
            continue;
        }
        let col = i32::try_from(i % per_row).unwrap_or(0);
        let y = grid.cells.y + i32::try_from(row - first).unwrap_or(0) * CARD_ROWS;
        let x = grid.cells.x + col * (card_w + 1);
        let r = Region::new(Rect::new(x, y, card_w, CARD_ROWS), grid.cell);
        paint_card(skin, card, &r, look, buf);
        target(buf, &r, widget::CARD, u32::try_from(i).unwrap_or(u32::MAX));
    }
}

/// `parts` that aren't empty, joined by a dot.
pub fn dotted(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The gain pips: as many as a card shows.
pub const PIPS: u8 = 5;

/// Paints `lit` of the [`PIPS`] gain pips from the cell `(x, y)` of
/// cells `cell` pixels in size, a third of a cell tall; says the column
/// after them.
pub fn pips_at(
    skin: &dyn Skin,
    lit: u8,
    x: i32,
    y: i32,
    cell: (i32, i32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    let (cw, ch) = cell;
    let side = (ch / 3).max(1);
    let w = i32::from(PIPS) * (side + 1);
    skin.pips(
        Rect::new(x * cw, y * ch + side, w, side),
        lit,
        PIPS,
        Ink::Ochre,
        look,
        buf,
    );
    x + (w + cw - 1) / cw.max(1)
}

/// A level's fraction as a bar along the foot of the one-row cells
/// `cells` of the region `r`.
pub fn level_bar(
    skin: &dyn Skin,
    level: Level,
    cells: Rect,
    r: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let (cw, ch) = r.cell;
    let at = Rect::new(cells.x * cw, cells.y * ch + ch - 3, cells.w.max(0) * cw, 2);
    skin.bar(at, level.micro, Level::SCALE, Ink::Moss, look, buf);
}

/// Paints `card` in `r`, its frame included.
// check-text: not a data name, the view's words in the player's language
fn paint_card(skin: &dyn Skin, card: &CardView, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let kind = if card.active {
        FrameKind::Active
    } else {
        FrameKind::Card
    };
    skin.frame(kind, r, look, buf);
    let (x, y, end) = (r.cells.x + 2, r.cells.y + 1, r.right() - 2);
    let name_ink = if card.locked.is_some() {
        Ink::Ash
    } else {
        Ink::Parchment
    };
    print_to(buf, x, y, end - 2, &card.name, look.ink(name_ink));
    if card.new && card.locked.is_none() {
        buf.print_fg(end - 1, y, "*", look.ink(Ink::Ochre));
    }
    let plan = &card.plan;
    let spent = card.locked.is_some().then_some(Ink::Ash);
    let icon = Rect::new(x, y + 1, ICON.0, ICON.1);
    icon_over(skin, &card.icon.id, spent, icon, look, buf);
    let tx = x + ICON.0 + 1;
    let after = print_to(buf, tx, y + 1, end, &plan.chance, look.ink(Ink::Moss));
    pips_at(skin, plan.stars, after + 1, y + 1, r.cell, look, buf);
    let (cw, ch) = r.cell;
    print_to(
        buf,
        tx,
        y + 2,
        end,
        &dotted(&[&plan.time, &plan.ql_text]),
        look.ink(Ink::Text),
    );
    for (row, rate) in (y + 3..).zip([&plan.gain_per_hour, &plan.made_per_hour]) {
        print_to(buf, tx, row, end, rate, look.ink(Ink::Dim));
    }
    if let Some(why) = &card.locked {
        print_to(buf, x, y + 5, end, why, look.ink(Ink::Danger));
    } else if let Some(tool) = &plan.tool {
        skin.icon(&tool.icon.id, None, x, y + 5, look, buf);
        print_to(
            buf,
            x + 3,
            y + 5,
            end,
            &format!("{} {}", tool.name, tool.ql),
            look.ink(Ink::Iron),
        );
    } else if let Some(take) = plan.takes.first() {
        skin.icon(&take.icon.id, None, x, y + 5, look, buf);
        let words = format!("{} {} {}", take.count, take.name, take.ql);
        print_to(buf, x + 3, y + 5, end, &words, look.ink(Ink::Text));
    }
    if let Some((done, of)) = card.progress {
        let at = Rect::new(x * cw, (y + 6) * ch + ch / 4, (end - x).max(0) * cw, ch / 2);
        skin.bar(at, done, of, Ink::Ochre, look, buf);
    } else {
        let fam = &plan.familiarity;
        let after = print_to(buf, x, y + 6, end, &fam.text, look.ink(Ink::Dim));
        let cells = Rect::new(after + 1, y + 6, end - after - 1, 1);
        level_bar(skin, fam.level, cells, r, look, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_parts_leave_no_dot() {
        assert_eq!(dotted(&["5.0s", "QL 1.00-2.00"]), "5.0s · QL 1.00-2.00");
        assert_eq!(dotted(&["5.0s", ""]), "5.0s");
        assert_eq!(dotted(&["", ""]), "");
    }
}
