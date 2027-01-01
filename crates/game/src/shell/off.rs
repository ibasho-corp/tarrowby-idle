//! What a click does nothing on, though it is drawn to be clicked: a button
//! that is off, or a card or an offer still locked. The sound of a click there is "can't
//! be done" ([`crate::sound::Sounds::click`]).

use shuyi::ui::frame::Hit;

use crate::pages::almanac::book;
use crate::pages::search::CLEAR_SEARCH;
use crate::pages::{
    bag, bank, combat, grove, homestead, kitchen, loads, plots, ranch, upgrade, workbench,
};
use crate::shell::modal::hit;
use crate::skin::widget;
use crate::view::header::{COINS, PRICE, SKILL};
use crate::view::overlay::ModalBody;
use crate::view::{ButtonView, PageView, ShellView};

/// Whether a click on `on` does something in `view`'s frame: what only tells of
/// itself, the ground around a window and what is off don't.
pub fn does(view: &ShellView, on: Hit) -> bool {
    let tells = match on.widget {
        widget::HEADER => matches!(on.item, 0 | COINS | SKILL | PRICE..),
        widget::BUTTON => matches!(on.item, combat::CONDITION | combat::HEALING),
        widget::MODAL => matches!(on.item, hit::BOX | hit::OUTSIDE),
        widget::YARD => match &view.page {
            PageView::Homestead(page) => page.yard.at(on.item).is_none_or(|(.., go)| go.is_none()),
            _ => false,
        },
        _ => false,
    };
    !tells && !is(view, on)
}

/// Whether `on`, clicked in `view`'s frame, is off.
pub fn is(view: &ShellView, on: Hit) -> bool {
    let nth = |buttons: &[ButtonView], from: u32| {
        let at = on.item.checked_sub(from);
        let at = at.and_then(|at| usize::try_from(at).ok());
        at.and_then(|at| buttons.get(at))
            .is_some_and(|b| !b.enabled)
    };
    if let Some(modal) = &view.modal {
        if let ModalBody::Allow(allow) = &modal.body
            && let Some(row) = on.item.checked_sub(hit::ONLY)
            && on.widget == widget::MODAL
        {
            let row = usize::try_from(row).ok().and_then(|n| allow.rows.get(n));
            return row.is_some_and(|row| row.only.as_ref().is_some_and(|b| !b.enabled));
        }
        if let ModalBody::AutoSell(sells) = &modal.body
            && let Some(at) = on.item.checked_sub(hit::SCOPE)
            && on.widget == widget::MODAL
        {
            let mut buttons = sells.rows.iter().flat_map(|row| &row.buttons);
            let at = usize::try_from(at).ok();
            return at.is_some_and(|at| buttons.nth(at).is_some_and(|b| !b.enabled));
        }
        return on.widget == widget::MODAL && nth(&modal.buttons, 0);
    }
    if on.widget == widget::MODAL {
        return match &view.page {
            PageView::Bank(page) => page.menu.as_ref().is_some_and(|m| nth(&m.rows, 0)),
            PageView::Shop(page) => page.pick.as_ref().is_some_and(|p| nth(&p.buttons, 0)),
            _ => false,
        };
    }
    if let (widget::SLOT, PageView::Bank(page)) = (on.widget, &view.page) {
        // While the player selects, only what can be chosen takes a click.
        let slot = u16::try_from(on.item).ok().and_then(|n| page.slot(n));
        return page.select.is_some() && slot.is_some_and(|slot| !slot.can_be_chosen());
    }
    if on.widget == widget::CARD {
        let PageView::Cards(page) = &view.page else {
            return false;
        };
        let card = usize::try_from(on.item).ok();
        let card = card.and_then(|at| page.cards.get(at));
        return card.is_some_and(|card| card.locked.is_some());
    }
    if let (widget::OFFER, PageView::Shop(page)) = (on.widget, &view.page) {
        let offer = usize::try_from(on.item).ok();
        let offer = offer.and_then(|at| page.offers.get(at));
        return offer.is_some_and(|offer| offer.locked);
    }
    if on.widget == widget::RANCH {
        return matches!(&view.page, PageView::Pens(page) if ranch::off(page, on.item));
    }
    if let (widget::RECIPE, PageView::Plots(page)) = (on.widget, &view.page) {
        return plots::locked(page, on.item).is_some();
    }
    match (on.widget, &view.page) {
        (widget::BUTTON, _) => {}
        (widget::GROVE, PageView::Grove(page)) => return grove::off(page, on.item),
        (widget::CLOTH, PageView::Bag(page)) => return bag::off(page, on.item),
        (widget::CLOTH, PageView::Loads(page)) => return loads::off(page, on.item),
        (widget::HOMESTEAD, PageView::Homestead(page)) => return homestead::off(page, on.item),
        _ => return false,
    }
    match &view.page {
        PageView::Workbench(page) => workbench::off(page, on.item),
        PageView::Upgrade(page) => page.detail.as_ref().is_some_and(|d| match on.item {
            0 => d.foot.progress.is_none() && !d.foot.button.enabled,
            item => {
                let at = item.checked_sub(upgrade::item::AIM);
                let at = at.and_then(|at| usize::try_from(at).ok());
                let aim = at.and_then(|at| d.aims.get(at));
                // The one chosen is chosen already.
                aim.is_some_and(|(_, button)| !button.enabled || button.lit)
            }
        }),
        PageView::Plots(page) => {
            let mut buttons = plots::buttons(page);
            buttons.any(|(item, b)| item == on.item && !b.enabled)
        }
        page if let Some(fight) = page.fight() => {
            let flee = on.item == combat::FLEE && !fight.flee.enabled;
            flee || nth(&fight.you.styles, combat::STYLE)
        }
        PageView::Almanac(page) => book::off(page, on.item),
        PageView::Bank(page) => {
            if let Some(off) = page.off(on.item) {
                return off;
            }
            let button = !matches!(on.item, bank::SEARCH_BOX | CLEAR_SEARCH);
            let detail = page.detail.as_ref().filter(|_| button);
            detail.is_some_and(|d| nth(&d.buttons, 1))
        }
        PageView::Kitchen(page) => {
            let vessel = on.item.checked_sub(kitchen::item::VESSEL);
            let vessel = vessel.and_then(|at| usize::try_from(at).ok());
            let vessel = vessel.and_then(|at| page.vessels.get(at));
            (on.item == kitchen::item::MAIN && !page.main.enabled)
                || vessel.is_some_and(|v| !v.button.enabled)
        }
        _ => false,
    }
}
