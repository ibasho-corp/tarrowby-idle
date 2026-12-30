//! The painter of the whole shell (architecture §13.5,
//! `docs/design/look.md`), through whichever skin it is given: the bench,
//! the page's head ([`super::header::head`]) and its body (its page's
//! painter: [`super::cards`], [`super::workbench`], the log in
//! [`super::toasts`]), the sidebar ([`super::sidebar`]) with the guide's
//! note ([`super::guide`]), the header ([`super::header`]), the hint row;
//! then over the page the modal ([`super::modal`]), and the floaters and
//! toasts ([`super::toasts`]), which stay live over a modal; and last what
//! the pointer is over, lit ([`super::hover`]).

use shuyi::prelude::{Cell, GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;
use shuyi::ui::frame::WidgetKey;

use crate::pages::bank::BankLayout;
use crate::shell::layout::{Head, Region, ShellLayout};
use crate::skin::space::S3;
use crate::skin::{Face, Ink, Kit, Look, Press, Skin};
use crate::view::{ButtonView, HoverRef, PageView, ShellView};

/// How many cells `text` takes: one a character in this font.
pub fn cols(text: &str) -> i32 {
    i32::try_from(text.chars().count()).unwrap_or(i32::MAX)
}

/// Paints `button` in the row `y` from the column `x`, a hit of
/// `widget`'s `item`, for the painters that lay out in cells: the lit one
/// copper, a disabled one flat. Says the column after it.
pub fn button(
    skin: &dyn Skin,
    button: &ButtonView,
    (x, y, right): (i32, i32, i32),
    hit: (WidgetKey, u32),
    look: &Look,
    buf: &mut GlyphBuffer,
) -> i32 {
    let w = (cols(&button.label) + 2).min(right - x);
    if w <= 0 {
        return x;
    }
    let press = match (button.enabled, button.lit) {
        (false, _) => Press::Off,
        (true, true) => Press::Main,
        (true, false) => Press::Quiet,
    };
    let r = Region::new(Rect::new(x, y, w, 1), buf.spec().cell_px()).px();
    // A little taller than its row, to look like one.
    let r = Rect::new(r.x, r.y - 4, r.w, r.h + 8);
    Kit::new(skin, look, buf).button(&button.label, r, press, hit);
    x + w
}

/// What is lit on the frame: what the player came to the page for, until the
/// next click; else what the guide says to click next.
fn lit(view: &ShellView) -> Option<HoverRef> {
    let guide = view.guide.as_ref().and_then(|note| note.target);
    view.aim.filter(|_| view.modal.is_none()).or(guide)
}

/// Paints what the page of `view` shows under its head.
fn page(
    skin: &dyn Skin,
    view: &ShellView,
    layout: &ShellLayout,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let body = layout.page.framed();
    match &view.page {
        PageView::Cards(cards) => super::cards::paint(skin, cards, view.scroll, &body, look, buf),
        PageView::Grove(grove) => super::grove::paint(skin, grove, &body, look, buf),
        PageView::Workbench(bench) => {
            super::workbench::paint(skin, bench, view.scroll, &body, look, buf);
        }
        PageView::Upgrade(page) => {
            super::upgrade::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Loads(page) => super::loads::paint(skin, page, &body, look, buf),
        PageView::Bag(page) => super::bag::paint(skin, page, &body, look, buf),
        PageView::Kitchen(page) => {
            super::kitchen::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Roads(page) => super::roads::paint(skin, page, &body, look, buf),
        PageView::Treasure(page) => super::treasure::paint(skin, page, &body, look, buf),
        PageView::Log(log) => super::toasts::log(skin, log, view.scroll, &layout.page, look, buf),
        PageView::Bank(page) => {
            let parts = BankLayout::of(&layout.page);
            super::bank::paint(skin, page, view.scroll, &parts, look, buf);
        }
        PageView::Shop(page) => {
            super::shop::paint(skin, page, view.scroll, &layout.page, look, buf);
        }
        PageView::Homestead(page) => {
            super::homestead::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Combat(page) => super::combat::paint(skin, page, &body, look, buf),
        PageView::Beasts(page) => super::hunt::paint(skin, page, &body, look, buf),
        PageView::Camps(page) => super::camps::paint(skin, page, &body, look, buf),
        PageView::Kit(page) => super::kit_list::paint(skin, page, &body, look, buf),
        PageView::Sheet(page) => super::sheet::paint(skin, page, &body, look, buf),
        PageView::Character(page) => {
            super::character::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Plots(page) => super::plots::paint(skin, page, view.scroll, &body, look, buf),
        PageView::Gear(page) => super::gear::paint(skin, page, view.scroll, &body, look, buf),
        PageView::Pens(page) => {
            let scrolls = (view.scroll, view.side.0);
            super::ranch::paint(skin, page, scrolls, &layout.page, look, buf);
        }
        PageView::Collection(page) => {
            super::collection::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Almanac(page) => {
            super::almanac::paint(skin, page, view.scroll, &body, look, buf);
        }
        PageView::Closed(page) => super::closed::paint(skin, page, &body, look, buf),
        PageView::Settings(page) => super::settings::paint(skin, page, &body, look, buf),
        _ => {}
    }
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
    let mut kit = Kit::new(skin, look, buf);
    kit.bench(layout.under.px());
    // Cards lie on the bench itself; every other page has its leather.
    if !matches!(view.page, PageView::Cards(_)) {
        let r = layout.page.px();
        kit.page(Rect::new(r.x + 2, r.y + 2, r.w - 4, r.h - 6));
    }
    let yard = match &view.page {
        PageView::Homestead(page) => Some(&page.yard),
        _ => None,
    };
    super::header::head(
        skin,
        (&view.header, yard),
        Head::of(&view.page),
        &layout.head,
        look,
        buf,
    );
    page(skin, view, layout, look, buf);
    if let Some(yard) = yard {
        let kit = Kit::new(skin, look, buf);
        let notices = super::toasts::places(&kit, &view.toasts, card(view, layout), &layout.toasts);
        let head = (&layout.head, &notices[..]);
        super::yard::label(skin, (yard, &view.header.title), head, look, buf);
    }
    // A modal darkens the page, pictures and all, before the parts that
    // stay lit are painted beside it.
    if view.modal.is_some() {
        buf.fade(super::modal::DIM);
    }
    let guide = view.guide.as_ref();
    super::sidebar::paint(skin, &view.sidebar, guide, &layout.sidebar, look, buf);
    super::header::paint(skin, &view.header, &layout.header, look, buf);
    let mut kit = Kit::new(skin, look, buf);
    let hint = layout.hint.px();
    kit.clear(hint);
    kit.bench(hint);
    kit.text(Face::Note, &view.hint, hint.x + S3, hint.y - 4, Ink::Dim);
    if let Some(modal) = &view.modal {
        super::modal::paint(skin, modal, &layout.under, &layout.modal, look, buf);
    }
    // They rise where a tall modal's title is.
    if view.modal.is_none() {
        let pet = view.header.pet.is_some() && yard.is_none();
        let pet = pet.then(|| {
            super::pet::spot(
                &Kit::new(skin, look, buf),
                &view.header.page,
                layout.head.px(),
            )
        });
        super::toasts::floaters(skin, &view.floaters, &layout.head, pet.flatten(), look, buf);
    }
    notices(skin, view, layout, look, buf);
    if let Some(aim) = lit(view) {
        super::hover::aim(skin, aim, look, buf);
    }
    super::hover::paint(skin, look, buf);
    if view.modal.is_none() {
        super::header::meal_slip(skin, &view.header, look, buf);
        super::header::gain_slip(skin, &view.header, look, buf);
        super::header::coin_slip(skin, &view.header, look, buf);
    }
}

/// Where the card of a rare find is, if there is one.
fn card(view: &ShellView, layout: &ShellLayout) -> Option<PxRect> {
    let find = view.find.as_ref();
    find.map(|_| super::find::place(&layout.head))
}

/// The card of a rare find, and the notices, which keep clear of it.
fn notices(
    skin: &dyn Skin,
    view: &ShellView,
    layout: &ShellLayout,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    if let Some(find) = &view.find {
        super::find::paint(skin, find, &layout.head, look, buf);
    }
    let card = card(view, layout);
    super::toasts::paint(skin, &view.toasts, card, &layout.toasts, look, buf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_takes_a_cell_a_character() {
        assert_eq!(cols("·▼x"), 3);
    }
}
