//! The search box of a page with much on it (the bank's items, a long
//! list of recipes): what is typed, and whether it takes typing. A click
//! on it opens it, Enter or a click elsewhere closes it and keeps the
//! search. It is the one thing on a page that reads the keyboard
//! (ADR-0011).

use shuyi::prelude::{Ctx, FrameInput};
use shuyi::ui::input::PointerInput;
use shuyi::ui::widgets::name_entry::{NameBox, NameEvent, NameRules};

use crate::Data;
use crate::skin::widget;
use crate::stages::Action;

/// The box's width in pixels.
pub const SEARCH_W: i32 = 200;
/// The `BUTTON` item of the mark at its end that clears it, on every page.
pub const CLEAR_SEARCH: u32 = 55;
/// The longest search.
const SEARCH_MAX: usize = 24;

/// A search box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchBox {
    /// The search typed.
    pub query: String,
    /// The box itself, while it takes typing.
    pub typing: Option<NameBox>,
}

impl SearchBox {
    /// Its words, or `hint` while there is no search.
    pub fn words(&self, hint: impl FnOnce() -> String) -> String {
        match &self.typing {
            Some(typing) => typing.name().to_owned(),
            None if self.query.is_empty() => hint(),
            None => self.query.clone(),
        }
    }

    /// Its mark `close`, while there are words to clear.
    pub fn mark(&self, close: impl FnOnce() -> String) -> Option<String> {
        let typed = self.typing.as_ref().is_some_and(|t| !t.name().is_empty());
        (typed || !self.query.is_empty()).then(close)
    }

    /// Reads the pointer, the box the `BUTTON` hit `item`: a click on it
    /// opens it on the search typed, one on its mark opens it empty; a press
    /// anywhere else ends its typing. Says whether the search changed.
    pub fn pointer(&mut self, p: &PointerInput, item: u32) -> bool {
        let on = |h: shuyi::ui::frame::Hit, item| (h.widget, h.item) == (widget::BUTTON, item);
        if p.pressed && !p.over.is_some_and(|h| on(h, item)) {
            self.typing = None;
        }
        let clear = p.clicked.is_some_and(|h| on(h, CLEAR_SEARCH));
        if clear {
            self.query.clear();
        }
        if clear || p.clicked.is_some_and(|h| on(h, item)) {
            let rules = NameRules::new(SEARCH_MAX).with_digits(true);
            self.typing = Some(NameBox::new(&self.query, rules));
        }
        clear
    }

    /// Types into it, if it is open, and says whether the search changed:
    /// `Done` keeps it, the box's cancel clears it.
    pub fn type_into(&mut self, input: &FrameInput<Action>, ctx: &mut Ctx<Data>) -> bool {
        let Some(typing) = &mut self.typing else {
            return false;
        };
        let event = typing.handle(input, ctx);
        let query = match event {
            NameEvent::Open | NameEvent::Done => typing.name().to_owned(),
            NameEvent::Cancel => String::new(),
        };
        if !matches!(event, NameEvent::Open) {
            self.typing = None;
        }
        let changed = query != self.query;
        self.query = query;
        changed
    }
}
