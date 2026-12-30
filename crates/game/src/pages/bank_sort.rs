//! What order the slots of the bank and of the pantry are in (ticket 0711):
//! as the rules keep them, or by name, quality, amount or what the whole of
//! a slot sells for, either way round.
//!
//! Work changes amounts and qualities all the time, and a slot that moves
//! under the pointer is sold by mistake. So what a slot was sorted by is
//! kept ([`Laid`]): slots stay in place whatever changes in them, and only a
//! new thing takes its place among them. They are sorted anew when the page
//! is opened and when the player picks an order.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::bank::SlotId;
use serde::Serialize;

use super::workbench::MenuView;
use crate::text::Text;
use crate::view::ButtonView;

/// The `BUTTON` hit of the order's menu.
pub const SORT: u32 = 60;
/// That of the way round.
pub const WAY: u32 = 61;

/// What the slots are ordered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// As the rules keep them: like things together.
    #[default]
    Own,
    /// The name, from A.
    Name,
    /// The quality, the best first.
    Quality,
    /// How many, the most first.
    Amount,
    /// What all of it sells for, the most first.
    Value,
}

impl Order {
    /// Every one, as the menu lists them.
    pub const ALL: [Order; 5] = [
        Order::Own,
        Order::Name,
        Order::Quality,
        Order::Amount,
        Order::Value,
    ];

    /// Its id, which the storage keeps.
    // check-text: not player text, ids (text keys `bank.order.<id>`)
    const fn id(self) -> &'static str {
        match self {
            Order::Own => "own",
            Order::Name => "name",
            Order::Quality => "quality",
            Order::Amount => "amount",
            Order::Value => "value",
        }
    }

    /// The text keys of its two ways round, its own first; none for the rules'.
    // check-text: not player text, text keys
    const fn ways(self) -> Option<[&'static str; 2]> {
        match self {
            Order::Own => None,
            Order::Name => Some(["bank.way.a", "bank.way.z"]),
            Order::Quality => Some(["pick.best", "pick.worst"]),
            Order::Amount | Order::Value => Some(["bank.way.most", "bank.way.least"]),
        }
    }
}

/// An order and which way round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sort {
    /// What by.
    pub by: Order,
    /// Whether it is the other way round.
    pub back: bool,
}

impl Sort {
    /// What stands before the id of an order that is the other way round.
    const BACK: char = '-';

    /// The same as text, for the storage: nothing for the rules' order.
    pub fn text(self) -> String {
        if self.by == Order::Own {
            return String::new();
        }
        let back = if self.back { "-" } else { "" };
        format!("{back}{}", self.by.id())
    }

    /// What `text` says; the rules' order, for what doesn't read.
    pub fn parse(text: &str) -> Sort {
        let (id, back) = match text.strip_prefix(Self::BACK) {
            Some(id) => (id, true),
            None => (text, false),
        };
        let by = Order::ALL.into_iter().find(|by| by.id() == id);
        by.map_or_default(|by| Sort { by, back })
    }
}

/// What a slot is sorted by: a number, or its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// Its quality, how many or its price.
    Much(u64),
    /// Its name.
    Name(String),
}

/// The order the slots lie in while the page is open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    sort: Sort,
    /// Each slot in the rules' order, with what it was sorted by.
    rows: Vec<(SlotId, Rank)>,
    /// The places in the rules' order, as the slots lie.
    order: Vec<usize>,
}

impl Laid {
    /// The places of `all`, the slots in the rules' order, as they lie sorted
    /// by `sort`, if they are laid out so.
    pub fn order(&self, sort: Sort, all: impl Iterator<Item = SlotId>) -> Option<&[usize]> {
        let own = self.rows.iter().map(|(holding, _)| *holding);
        (self.sort == sort && own.eq(all)).then_some(&self.order)
    }

    /// Lays `all` out by `sort`: a slot that is there already keeps what it was
    /// sorted by, `key` says that of any other by its place in `all`.
    pub fn lay(&mut self, sort: Sort, all: &[SlotId], key: impl Fn(usize) -> Rank) {
        let mut had: BTreeMap<SlotId, Rank> = if self.sort == sort {
            std::mem::take(&mut self.rows).into_iter().collect()
        } else {
            BTreeMap::new()
        };
        let rows = all.iter().enumerate().map(|(at, holding)| {
            let own = had.remove(holding);
            (*holding, own.unwrap_or_else(|| key(at)))
        });
        let rows: Vec<(SlotId, Rank)> = rows.collect();
        let way = |a: usize, b: usize| -> Ordering {
            let up = rows[a].1.cmp(&rows[b].1);
            // Names go up from A, all else down from the most.
            if (sort.by == Order::Name) == sort.back {
                up.reverse()
            } else {
                up
            }
        };
        let mut order: Vec<usize> = (0..rows.len()).collect();
        // Stable: those alike stay as the rules keep them.
        order.sort_by(|&a, &b| way(a, b));
        *self = Laid { sort, rows, order };
    }
}

/// The two buttons, and the menu of the first while it is open.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SortView {
    /// What the slots are ordered by, lit when it isn't the rules' order.
    pub by: ButtonView,
    /// Which way round (`Best first`), lit when it is the other one: a click
    /// turns it. None for the rules' order.
    pub way: Option<ButtonView>,
    /// The orders there are.
    pub menu: Option<MenuView>,
}

impl SortView {
    /// The buttons of `sort`, its menu `open` or not.
    pub fn build(sort: Sort, open: bool, text: &Text<'_>) -> SortView {
        let button = |label, lit| ButtonView {
            label,
            enabled: true,
            lit,
        };
        let name = |by: Order| text.get(&format!("bank.order.{}", by.id()));
        let rows = || {
            let all = Order::ALL.into_iter();
            all.map(|by| button(name(by), by == sort.by)).collect()
        };
        let by = name(sort.by);
        SortView {
            by: match sort.by {
                // Until one is chosen it says what the button is.
                Order::Own => button(text.ctx().text_with("bench.sort", &[("by", &by)]), false),
                _ => button(by, true),
            },
            way: sort.by.ways().map(|ways| {
                let label = text.get(ways[usize::from(sort.back)]);
                button(label, sort.back)
            }),
            menu: open.then(|| MenuView {
                under: SORT,
                rows: rows(),
                ..MenuView::default()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use rules::{Holding, InstanceId};

    use super::*;

    fn slots(ids: &[u32]) -> Vec<SlotId> {
        let ids = ids.iter();
        ids.map(|&id| SlotId::from(Holding::Instance(InstanceId(id))))
            .collect()
    }

    /// The slots as they lie, by their ids.
    fn lie(laid: &Laid, sort: Sort, all: &[SlotId]) -> Vec<SlotId> {
        let order = laid.order(sort, all.iter().copied()).unwrap();
        order.iter().map(|&at| all[at]).collect()
    }

    #[test]
    fn a_slot_keeps_its_place_whatever_becomes_of_what_is_in_it() {
        let sort = Sort {
            by: Order::Amount,
            back: false,
        };
        let mut laid = Laid::default();
        let all = slots(&[1, 2, 3]);
        assert_eq!(laid.order(sort, all.iter().copied()), None);
        laid.lay(sort, &all, |at| Rank::Much([5, 9, 5][at]));
        assert_eq!(lie(&laid, sort, &all), slots(&[2, 1, 3]), "alike: as kept");
        // One went, one came, and there is much more of the first now.
        let all = slots(&[1, 3, 4]);
        assert_eq!(laid.order(sort, all.iter().copied()), None);
        laid.lay(sort, &all, |at| Rank::Much([99, 99, 7][at]));
        assert_eq!(lie(&laid, sort, &all), slots(&[4, 1, 3]));
        // The other way round is another order: all of it is looked at anew.
        let back = Sort { back: true, ..sort };
        assert_eq!(laid.order(back, all.iter().copied()), None);
        laid.lay(back, &all, |at| Rank::Much([99, 98, 7][at]));
        assert_eq!(lie(&laid, back, &all), slots(&[4, 3, 1]));
    }

    #[test]
    fn names_go_up_and_the_rest_down() {
        let all = slots(&[1, 2]);
        let first = |by, back, keys: [Rank; 2]| {
            let (mut laid, sort) = (Laid::default(), Sort { by, back });
            laid.lay(sort, &all, |at| keys[at].clone());
            lie(&laid, sort, &all)[0] == all[0]
        };
        let names = || ["axe", "saw"].map(|name| Rank::Name(name.to_owned()));
        let much = || [9, 1].map(Rank::Much);
        assert!(first(Order::Name, false, names()) && !first(Order::Name, true, names()));
        for by in [Order::Quality, Order::Amount, Order::Value] {
            assert!(first(by, false, much()) && !first(by, true, much()));
        }
    }

    #[test]
    fn an_order_reads_back_from_its_text() {
        for by in Order::ALL {
            for back in [false, true] {
                let sort = Sort { by, back };
                let own = by == Order::Own;
                let sort = if own { Sort::default() } else { sort };
                assert_eq!(Sort::parse(&sort.text()), sort);
            }
        }
        for text in ["", "-", "color"] {
            assert_eq!(Sort::parse(text), Sort::default());
        }
    }
}
