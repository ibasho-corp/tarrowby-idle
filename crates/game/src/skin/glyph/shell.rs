//! The glyph skin's painter of the whole shell (architecture §13.5): the
//! ground, the sidebar ([`super::sidebar`]), the header
//! ([`super::header`]), the page's frame and its body (its page's
//! painter: [`super::cards`], [`super::workbench`], the log in
//! [`super::toasts`]), the help row, its keys in the palette's key colour;
//! then over the page the modal ([`super::modal`]), and the floaters and
//! toasts ([`super::toasts`]), which stay live over a modal.

use shuyi::prelude::{Cell, GlyphBuffer, Rgb};

use crate::pages::bank::BankLayout;
use crate::shell::layout::{Region, ShellLayout};
use crate::skin::{FrameKind, Ink, Look, Skin};
use crate::view::{HelpSpan, PageView, ShellView};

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

/// Paints `view` on `buf` through `skin`, its parts where `layout` puts
/// them; the help row's keys in `key`.
pub fn paint(
    skin: &dyn Skin,
    view: &ShellView,
    layout: &ShellLayout,
    look: &Look,
    key: Rgb,
    buf: &mut GlyphBuffer,
) {
    let ground = look.ink(Ink::Ground);
    buf.fill_rect(buf.bounds(), Cell::new(' ', look.ink(Ink::Text), ground));
    super::sidebar::paint(skin, &view.sidebar, &layout.sidebar, look, buf);
    super::header::paint(skin, &view.header, &layout.header, look, buf);
    skin.frame(FrameKind::Panel, &layout.page, look, buf);
    let body = layout.page.inset(1);
    match &view.page {
        PageView::Cards(cards) => super::cards::paint(skin, cards, &body, look, buf),
        PageView::Workbench(bench) => super::workbench::paint(skin, bench, &body, look, buf),
        PageView::Log(log) => super::toasts::log(log, &layout.page, look, buf),
        PageView::Bank(page) => {
            super::bank::paint(skin, page, &BankLayout::of(&layout.page), look, buf);
        }
        PageView::Shop(page) => super::shop::paint(skin, page, &layout.page, look, buf),
        PageView::Combat(page) => super::combat::paint(skin, page, &body, look, buf),
        PageView::Sheet(page) => super::sheet::paint(skin, page, &body, look, buf),
        PageView::Character(page) => super::character::paint(skin, page, &body, look, buf),
        PageView::Settings(page) => super::settings::paint(page, &body, look, buf),
        _ => {}
    }
    help(&view.help, &layout.help, look, key, buf);
    if let Some(modal) = &view.modal {
        super::modal::paint(skin, modal, &layout.page, &layout.modal, look, buf);
    }
    super::toasts::floaters(&view.floaters, &layout.page, &layout.toasts, look, buf);
    super::toasts::paint(skin, &view.toasts, &layout.toasts, look, buf);
}

/// The help row: plain words dim, keys in `key`.
fn help(spans: &[HelpSpan], region: &Region, look: &Look, key: Rgb, buf: &mut GlyphBuffer) {
    let y = region.cells.y;
    let mut x = region.cells.x + 1;
    for span in spans {
        let ink = if span.key { key } else { look.ink(Ink::Dim) };
        x = print_to(buf, x, y, region.right(), &span.text, ink);
    }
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
