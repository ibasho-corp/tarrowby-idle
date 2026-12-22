//! The hint row (architecture §13.5): what a click does on the thing under
//! the pointer, in words. It names no key (ADR-0011); over nothing to
//! click it is empty.

use crate::pages::search::CLEAR_SEARCH;
use crate::pages::settings::{self, VolumePart};
use crate::pages::workbench::{self, WorkbenchView};
use crate::skin::widget;
use crate::text::Text;
use crate::view::header::{COINS, MEAL, MENU, RESTED, STOP};
use crate::view::sidebar::RowKind;
use crate::view::{HoverRef, PageView, ShellView};

/// The hint of `view`'s frame for what the pointer is over.
pub fn of(view: &ShellView, text: &Text<'_>) -> String {
    let Some(over) = view.hover else {
        return String::new();
    };
    let ctx = text.ctx();
    let item = usize::try_from(over.item).unwrap_or(usize::MAX);
    if let PageView::Workbench(bench) = &view.page
        && let Some(hint) = long_list(over, bench, text)
    {
        return hint;
    }
    let key = match over {
        HoverRef { widget, item: MENU } if widget == widget::HEADER.0 => "hint.menu",
        HoverRef { widget, item: STOP } if widget == widget::HEADER.0 => "hint.stop_work",
        HoverRef {
            widget,
            item: COINS,
        } if widget == widget::HEADER.0 => "hint.coins",
        HoverRef { widget, item: MEAL } if widget == widget::HEADER.0 => "hint.meal",
        HoverRef {
            widget,
            item: RESTED,
        } if widget == widget::HEADER.0 => match &view.header.rested {
            Some(rested) if rested.kept => "hint.rested_kept",
            _ => "hint.rested",
        },
        HoverRef { widget, .. } if widget == widget::SIDEBAR.0 => {
            let Some(row) = view.sidebar.rows.get(item) else {
                return String::new();
            };
            let key = match (row.kind, row.open) {
                (RowKind::Group, Some(true)) => "hint.fold",
                (RowKind::Group, _) => "hint.unfold",
                _ => "hint.page",
            };
            // check-text: not a data name, the row's words from its text key
            return ctx.text_with(key, &[("name", &row.name)]);
        }
        HoverRef { widget, .. } if widget == widget::CARD.0 => {
            let PageView::Cards(cards) = &view.page else {
                return String::new();
            };
            match cards.cards.get(item) {
                Some(card) if card.active => "hint.stop",
                Some(card) if card.locked.is_some() => "hint.locked",
                Some(card) => {
                    let gives = &card.plan.familiarity.gives;
                    return ctx.text_with("hint.start", &[("gives", gives)]);
                }
                None => return String::new(),
            }
        }
        HoverRef { widget, .. } => match widget {
            w if w == widget::TAB.0 => "hint.tab",
            w if w == widget::RECIPE.0 && !matches!(view.page, PageView::Workbench(_)) => {
                "hint.skill"
            }
            w if w == widget::RECIPE.0 => "hint.recipe",
            w if w == widget::SLOT.0 => "hint.slot",
            w if w == widget::OFFER.0 => "hint.offer",
            w if w == widget::CREATURE.0 => "hint.fight",
            w if w == widget::TOAST.0 => "hint.toast",
            w if w == widget::GUIDE.0 && over.item == super::guide::item::CLOSE => {
                "hint.guide_away"
            }
            w if w == widget::GUIDE.0 => "hint.guide",
            w if w == widget::SCROLL.0 => "hint.scroll",
            w if w == widget::BUTTON.0
                && over.item == CLEAR_SEARCH
                && matches!(view.page, PageView::Workbench(_) | PageView::Bank(_)) =>
            {
                "hint.clear_search"
            }
            w if w == widget::BUTTON.0
                && over.item >= workbench::USES
                && matches!(view.page, PageView::Workbench(_)) =>
            {
                "hint.use"
            }
            w if w == widget::BUTTON.0
                && over.item > 0
                && matches!(view.page, PageView::Workbench(_)) =>
            {
                "hint.source"
            }
            w if w == widget::BUTTON.0
                && matches!(view.page, PageView::Sheet(_) | PageView::Character(_)) =>
            {
                "hint.rises"
            }
            w if w == widget::BUTTON.0 && matches!(view.page, PageView::Settings(_)) => {
                match settings::part_of(over.item) {
                    Some((_, VolumePart::Mute)) => "hint.mute",
                    Some(_) => "hint.volume",
                    None => return String::new(),
                }
            }
            _ => return String::new(),
        },
    };
    text.get(key)
}

/// The hint of what is `over` on a long list of recipes and round it.
fn long_list(over: HoverRef, bench: &WorkbenchView, text: &Text<'_>) -> Option<String> {
    use workbench::item::{CAN_MAKE, CLEAR, ORDER, SEARCH, USES};
    let filters = bench.filters.as_ref()?;
    if over.widget == widget::RECIPE.0 {
        // Its rows are too low to say why one can't start.
        let row = bench.recipe(usize::try_from(over.item).ok()?);
        let row = row.filter(|row| row.locked)?;
        let why = &row.note;
        return Some(text.ctx().text_with("hint.recipe_short", &[("why", why)]));
    }
    if over.widget != widget::BUTTON.0 {
        return None;
    }
    // check-text: not player text, text keys
    Some(text.get(match over.item {
        SEARCH => "hint.bench_search",
        CAN_MAKE if filters.can_make.lit => "hint.can_make_off",
        CAN_MAKE => "hint.can_make",
        ORDER => "hint.order",
        USES => "hint.uses",
        CLEAR => "hint.clear",
        _ => return None,
    }))
}
