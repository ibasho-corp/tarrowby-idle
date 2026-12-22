//! The painter of the whole shell (architecture §13.5), through whichever
//! skin it is given: the ground, the page's frame and its body (its page's
//! painter: [`super::cards`], [`super::workbench`], the log in
//! [`super::toasts`]), the sidebar ([`super::sidebar`]), the header
//! ([`super::header`]), the hint row; then over the page the modal ([`super::modal`]), and the floaters and
//! toasts ([`super::toasts`]), which stay live over a modal; and last what
//! the pointer is over, lit ([`super::hover`]).

use shuyi::prelude::{Cell, GlyphBuffer, Rect, Rgb};
use shuyi::ui::frame::WidgetKey;

use crate::pages::bank::BankLayout;
use crate::shell::layout::{Region, ShellLayout};
use crate::skin::{FrameKind, Ink, Look, Skin, target};
use crate::view::{ButtonView, PageView, ShellView};

/// `text` cut to `cols` characters.
pub fn fit(text: &str, cols: i32) -> String {
    text.chars()
        .take(usize::try_from(cols.max(0)).unwrap_or(0))
        .collect()
}

/// How many cells `text` takes: one a character in this font.
pub fn cols(text: &str) -> i32 {
    i32::try_from(text.chars().count()).unwrap_or(i32::MAX)
}

/// Prints `text` at `(x, y)` in `ink`, no further than the column `right`
/// (exclusive); says the column after it.
pub fn print_to(buf: &mut GlyphBuffer, x: i32, y: i32, right: i32, text: &str, ink: Rgb) -> i32 {
    let text = fit(text, right - x);
    buf.print_fg(x, y, &text, ink);
    x + cols(&text)
}

/// Paints `button` from `(x, y)`, a hit of `widget`'s `item`: its words on
/// a ground of their own, the lit one's bright, a disabled one's spent.
/// Says the column after it.
pub fn button(
    button: &ButtonView,
    (x, y, right): (i32, i32, i32),
    (widget, item): (WidgetKey, u32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    let w = (cols(&button.label) + 2).min(right - x);
    if w <= 0 {
        return x;
    }
    let (ink, ground) = match (button.enabled, button.lit) {
        (false, _) => (Ink::Ash, Ink::Well),
        (true, true) => (Ink::Ground, Ink::Ochre),
        (true, false) => (Ink::Parchment, Ink::Well),
    };
    let r = Region::new(Rect::new(x, y, w, 1), buf.spec().cell_px());
    buf.fill_rect(r.cells, Cell::new(' ', look.ink(ink), look.ink(ground)));
    print_to(buf, x + 1, y, x + w, &button.label, look.ink(ink));
    target(buf, &r, widget, item);
    x + w
}

/// Paints `view` on `buf` through `skin`, its parts where `layout` puts
/// them.
pub fn paint(
    skin: &dyn Skin,
    view: &ShellView,
    layout: &ShellLayout,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let ground = Cell::new(' ', look.ink(Ink::Text), look.ink(Ink::Ground));
    buf.fill_rect(buf.bounds(), ground);
    skin.frame(FrameKind::Panel, &layout.page, look, buf);
    let body = layout.page.framed();
    match &view.page {
        PageView::Cards(cards) => super::cards::paint(skin, cards, view.scroll, &body, look, buf),
        PageView::Workbench(bench) => {
            super::workbench::paint(skin, bench, view.scroll, &body, look, buf);
        }
        PageView::Log(log) => super::toasts::log(log, view.scroll, &layout.page, look, buf),
        PageView::Bank(page) => {
            let parts = BankLayout::of(&layout.page);
            super::bank::paint(skin, page, view.scroll, &parts, look, buf);
        }
        PageView::Shop(page) => {
            super::shop::paint(skin, page, view.scroll, &layout.page, look, buf);
        }
        PageView::Combat(page) => super::combat::paint(skin, page, view.scroll, &body, look, buf),
        PageView::Sheet(page) => super::sheet::paint(skin, page, &body, look, buf),
        PageView::Character(page) => super::character::paint(skin, page, &body, look, buf),
        PageView::Settings(page) => super::settings::paint(skin, page, &body, look, buf),
        _ => {}
    }
    // A modal darkens the page, pictures and all, before the parts that
    // stay lit are painted beside it.
    if view.modal.is_some() {
        buf.fade(super::modal::DIM);
    }
    buf.fill_rect(layout.header.cells, ground);
    buf.fill_rect(layout.hint.cells, ground);
    super::sidebar::paint(skin, &view.sidebar, &layout.sidebar, look, buf);
    super::header::paint(skin, &view.header, &layout.header, look, buf);
    let hint = layout.hint.cells;
    let ink = look.ink(Ink::Dim);
    print_to(
        buf,
        hint.x + 1,
        hint.y,
        layout.hint.right(),
        &view.hint,
        ink,
    );
    if let Some(modal) = &view.modal {
        super::modal::paint(skin, modal, &layout.page, &layout.modal, look, buf);
    }
    super::toasts::floaters(&view.floaters, &layout.page, &layout.toasts, look, buf);
    super::toasts::paint(skin, &view.toasts, &layout.toasts, look, buf);
    super::hover::paint(view.hover, look, buf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_to_its_room() {
        assert_eq!(fit("Woodcutting", 4), "Wood");
        assert_eq!(fit("Mining", 10), "Mining");
        assert_eq!(fit("Mining", -1), "");
        assert_eq!(cols("·▼x"), 3);
    }
}
