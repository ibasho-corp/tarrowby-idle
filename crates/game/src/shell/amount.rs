//! Amounts that can be typed (ticket 0739). Wherever the player sets a number with
//! buttons, the number itself is a field: a click on it lets the player type another one
//! in its place, Enter or a click elsewhere ends that. One is typed at a time, and it is
//! the only thing that reads the keyboard then, as a search box is (ADR-0011).
//!
//! Only digits count, and the number stays within 0 and the most there can be as it is
//! typed. An empty field counts as 0 while it is open, and is the old number again once the
//! typing ends (ticket 0773).

use rules::Command;
use rules::autosell::AutoSell;
use rules::settings::SettingCmd;
use rules::units::Ql;
use shuyi::prelude::{Ctx, FrameInput};
use shuyi::ui::frame::{Hit, WidgetKey};
use shuyi::ui::input::{PointerInput, TextKey, text_key};

use super::intent::{Intent, ModalOpen};
use super::modal::hit;
use super::state::UiState;
use crate::Data;
use crate::pages::{bank_select, step_back};
use crate::skin::widget;
use crate::stages::Action;
use crate::view::{ModalBody, NumberView, PageView, ShellView};

/// Which number it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// That of the window that asks how many.
    Window,
    /// How many the shop's picker buys.
    Shop,
    /// The quality under which a recipe's things are sold.
    AutoSell,
    /// The quality at which Select cuts the bank.
    Cut,
    /// The wounds the character rests at.
    Rest,
}

/// The number being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typing {
    of: Of,
    /// What is typed: digits, or nothing.
    words: String,
    /// Whether the next digit takes the place of all of it.
    all: bool,
    /// What it was before.
    was: u32,
    /// How many come at once.
    pack: u32,
}

impl Typing {
    /// Typing begins on `number`.
    fn new(of: Of, number: &NumberView) -> Typing {
        Typing {
            of,
            words: number.now.to_string(),
            all: true,
            was: number.now,
            pack: number.pack.max(1),
        }
    }

    /// The number typed.
    fn value(&self) -> u32 {
        self.words.parse().unwrap_or(0)
    }

    /// The number once the typing is done: what it was before, if nothing is typed.
    fn done(&self) -> u32 {
        if self.words.is_empty() {
            self.was
        } else {
            self.value()
        }
    }

    /// Types `c`, if it is a digit; more than `most` is `most`.
    fn put(&mut self, c: char, most: u32) {
        let Some(digit) = c.to_digit(10) else {
            return;
        };
        if std::mem::take(&mut self.all) {
            self.words.clear();
        }
        let typed = u64::from(self.value()) * 10 + u64::from(digit);
        self.words = typed.min(most.into()).to_string();
    }

    /// Deletes the last digit, or all while all is marked.
    fn delete(&mut self) {
        if std::mem::take(&mut self.all) {
            self.words.clear();
        }
        self.words.pop();
    }
}

/// The number that a click can type in on what `view` shows, and its hit area.
fn field(view: &ShellView) -> Option<(Of, &NumberView, (WidgetKey, u32))> {
    if let Some(modal) = &view.modal {
        let (of, number) = match &modal.body {
            ModalBody::Quantity(quantity) => (Of::Window, &quantity.number),
            ModalBody::AutoSell(sells) => {
                let mut rows = sells.rows.iter();
                (Of::AutoSell, rows.find_map(|row| row.number.as_ref())?)
            }
            _ => return None,
        };
        return Some((of, number, (widget::MODAL, hit::NUMBER)));
    }
    match &view.page {
        PageView::Shop(shop) => {
            let pick = shop.pick.as_ref()?;
            Some((Of::Shop, &pick.number, (widget::MODAL, hit::NUMBER)))
        }
        PageView::Bank(bank) => {
            let select = bank.select.as_ref().filter(|own| own.menu.is_none())?;
            let number = select.mark.as_ref()?;
            Some((Of::Cut, number, (widget::BUTTON, bank_select::NUMBER)))
        }
        PageView::Combat(fight) => {
            let menu = fight.you.step_back.menu.as_ref()?;
            Some((Of::Rest, &menu.number, (widget::MODAL, hit::NUMBER)))
        }
        _ => None,
    }
}

/// Whether the hit `item` of `widget` is the number that `view` lets the player type.
pub fn is(view: &ShellView, widget: WidgetKey, item: u32) -> bool {
    field(view).is_some_and(|(_, _, hit)| hit == (widget, item))
}

/// `number` as it shows while the player types it.
pub fn shown(ui: &UiState, of: Of, number: NumberView) -> NumberView {
    match ui.amount.as_ref().filter(|typing| typing.of == of) {
        Some(typing) => NumberView {
            words: typing.words.clone(),
            typing: true,
            all: typing.all,
            ..number
        },
        None => number,
    }
}

/// Sets what is typed where it belongs; `ended` once the player is done.
fn set(ui: &mut UiState, typing: &Typing, ended: bool) -> Option<Intent> {
    let value = if ended { typing.done() } else { typing.value() };
    match (typing.of, ui.modal.as_mut()) {
        (Of::Window, Some(ModalOpen::Quantity(open))) => open.count = value,
        // Not at each digit: things are sold by it as they are made.
        (Of::AutoSell, Some(ModalOpen::AutoSell(action))) if ended && value != typing.was => {
            let below = (value > 0).then_some(Ql(value * Ql::SCALE));
            let what = AutoSell::Below(below);
            let action = *action;
            return Some(Intent::Run(Command::Setting(SettingCmd::AutoSell {
                action,
                what,
            })));
        }
        // Not at each digit: the first of two is no number to rest at.
        (Of::Rest, _) if ended && value != typing.was => return Some(step_back::rest_at(value)),
        (Of::Shop, _) => {
            if let Some(pick) = &mut ui.shop.pick {
                // Whole packs, and never more than was typed.
                pick.1 = value / typing.pack;
            }
        }
        (Of::Cut, _) => bank_select::cut_at(ui, value),
        _ => {}
    }
    None
}

/// Reads the pointer before what `view` shows does: a click on the number opens it, a press
/// anywhere else ends its typing.
pub fn pointer(view: &ShellView, ui: &mut UiState, p: &PointerInput) -> Option<Intent> {
    let field = field(view);
    let on = |h: Hit| {
        let hit = field.map(|(_, _, hit)| hit);
        hit == Some((h.widget, h.item))
    };
    let empty = ui.amount.as_ref().is_some_and(|own| own.words.is_empty());
    let ends = if empty {
        // Not at the press: the old number would light a button that was dimmed, and the
        // release would click it.
        p.clicked.map_or(p.released, |h| !on(h))
    } else {
        p.pressed && !p.over.is_some_and(on) || p.clicked.is_some_and(|h| !on(h))
    };
    if ends {
        let typing = ui.amount.take()?;
        return set(ui, &typing, true);
    }
    if let Some((of, number, _)) = field.filter(|_| p.clicked.is_some()) {
        match &mut ui.amount {
            Some(typing) if typing.of == of => typing.all = true,
            other => *other = Some(Typing::new(of, number)),
        }
    }
    None
}

/// Types into the number that is open.
pub fn type_into(
    view: &ShellView,
    ui: &mut UiState,
    input: &FrameInput<Action>,
    ctx: &mut Ctx<Data>,
) -> Option<Intent> {
    let mut typing = ui.amount.take()?;
    // What it is of may be gone.
    let (_, number, _) = field(view).filter(|(of, ..)| *of == typing.of)?;
    if typing.value() > number.most {
        typing.words = number.most.to_string();
    }
    for &c in input.text() {
        typing.put(c, number.most);
    }
    for &chord in input.pressed_chords() {
        match text_key(chord) {
            Some(TextKey::Done) => return set(ui, &typing, true),
            Some(TextKey::Cancel) => {
                typing.words = typing.was.to_string();
                return set(ui, &typing, true);
            }
            Some(TextKey::Delete) => typing.delete(),
            None => {}
        }
    }
    ctx.takes_text();
    let out = set(ui, &typing, false);
    ui.amount = Some(typing);
    out
}

/// Types `words` for a click channel, if a number is open.
#[cfg(feature = "tools")]
pub fn script(view: &ShellView, ui: &mut UiState, words: &str) -> bool {
    let Some(typing) = &mut ui.amount else {
        return false;
    };
    let most = field(view).map_or(0, |(_, number, _)| number.most);
    words.chars().for_each(|c| typing.put(c, most));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is in the field after `words` are typed over 7, of `most` at most.
    fn typed(words: &str, most: u32) -> (String, u32) {
        let mut typing = Typing::new(Of::Window, &NumberView::new(7, most));
        words.chars().for_each(|c| typing.put(c, most));
        (typing.words.clone(), typing.value())
    }

    #[test]
    fn what_is_typed_stays_within_none_and_the_most() {
        for (words, most, shows) in [
            ("5", 91, "5"),
            ("0", 91, "0"),
            ("007", 91, "7"),
            ("91", 91, "91"),
            ("92", 91, "91"),
            ("-3", 91, "3"),
            ("1a2 b", 91, "12"),
            ("99999999999999999999999999", 91, "91"),
            ("99999999999999999999999999", u32::MAX, "4294967295"),
            ("4", 0, "0"),
            ("abc-", 91, "7"),
            ("", 91, "7"),
        ] {
            let value = shows.parse().unwrap();
            assert_eq!(typed(words, most), (shows.to_owned(), value), "{words}");
        }
    }

    #[test]
    fn the_first_digit_takes_the_place_of_the_old_number_and_so_does_delete() {
        let mut typing = Typing::new(Of::Window, &NumberView::new(45, 91));
        typing.delete();
        assert_eq!((typing.words.as_str(), typing.value()), ("", 0));
        assert_eq!(typing.done(), 45, "nothing typed is no new number");
        typing.delete();
        typing.put('1', 91);
        typing.put('2', 91);
        typing.delete();
        assert_eq!((typing.words.as_str(), typing.value()), ("1", 1));
    }
}
