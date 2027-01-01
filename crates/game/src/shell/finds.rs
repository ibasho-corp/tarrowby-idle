//! What came out rare, shown one at a time (ticket 0414,
//! `docs/design/ui.md` §4). A Rare one is a card over the page's head
//! ([`FindView`], painted by [`crate::skin::glyph::find`]); a Masterwork or a
//! Fabled one is a modal ([`ModalOpen::Find`]). They wait in line, and while a
//! modal is open; the world runs on. What only a goblin camp gives is a card too,
//! and a great beast beaten a modal of its own ([`ModalOpen::Won`]), before all
//! others.
//!
//! A card stays until it is clicked, or [`STAYS`] after the mouse next moves:
//! who comes back to the screen has time to read it.

use std::collections::VecDeque;

use rules::away::AwayReport;
use rules::event::Event;
use rules::hunt::camps::CampEvent;
use rules::ids::ItemId;
use rules::rarity::{How, pass, sure};
use rules::state::Rarity;
use rules::state::singles::address;
use rules::{Holding, Sim};

use super::intent::{Intent, ModalOpen};
use super::state::UiState;
use super::toasts::{rarity_key, tier_of};
use crate::fmt::Fmt;
use crate::pages::hunt::{self, Won};
use crate::pages::rares;
use crate::text::Text;
use crate::view::overlay::{FindView, ToastKind};
use crate::view::{ButtonView, IconRef};

/// How long a card stays once the mouse has moved, in ticks: 20 seconds.
pub const STAYS: u32 = 20 * 60;

/// The items of the card's hits (`widget::FIND`).
pub mod hit {
    /// Shows it in the bank.
    pub const SEE: u32 = 0;
    /// Shows the recipes it goes in.
    pub const USE: u32 = 1;
    /// The card itself: a click closes it.
    pub const CARD: u32 = 2;
    /// The next of the rare things a recipe can take, where there are more than
    /// show.
    pub const MORE: u32 = 3;
    /// The rare things a recipe can take, from here on (`pages::rares`).
    pub const PICK: u32 = 10;
}

/// The text key of what a click on `item` of the card does. A rare thing a recipe
/// can take says its own (`RareTray::says`).
// check-text: not player text, text keys
pub const fn hint(item: u32) -> &'static str {
    match item {
        hit::SEE => "hint.find_see",
        hit::USE => "hint.find_use",
        hit::MORE => "hint.more",
        _ => "hint.toast",
    }
}

/// Something found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its rarity.
    pub tier: Rarity,
    /// The item.
    pub item: ItemId,
    /// Where it is.
    pub holding: Holding,
}

/// What waits to be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Card {
    /// Something found.
    Find(Found),
    /// A great beast beaten.
    Won(Won),
}

/// What was found and not looked at yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finds {
    /// The finds, in the order they are shown.
    pub waiting: VecDeque<Card>,
    /// The ticks the card shown has left, once the mouse has moved.
    pub left: Option<u32>,
}

impl Finds {
    /// Adds the finds of `events`; Rare ones not while `off` has them.
    pub fn events(&mut self, events: &[Event], sim: &Sim, quiet: bool) {
        for event in events {
            let (tier, item, instance) = match *event {
                Event::Rarity {
                    tier,
                    item,
                    instance,
                    how: How::Luck | How::Passed | How::Raised | How::Sure,
                } => (tier, item, instance),
                Event::Camp(CampEvent::Prize { item }) => {
                    let made = events.iter().find_map(|e| match e {
                        Event::Made {
                            instance, item: i, ..
                        } if *i == item => Some(*instance),
                        _ => None,
                    });
                    (Rarity::Common, item, made)
                }
                _ => continue,
            };
            if quiet && tier <= Rarity::Rare {
                continue;
            }
            let stack = || {
                let mut stacks = sim.world.bank.stacks_of(item);
                stacks.find(|(key, _)| key.rarity == tier)
            };
            // A plain copy is counted among those alike by now.
            let ql = |id| {
                events.iter().find_map(|e| match e {
                    Event::Made { instance, ql, .. } if *instance == id => Some(*ql),
                    _ => None,
                })
            };
            let copy = |id| ql(id).and_then(|ql| address(item, tier, ql));
            let holding = instance.map(|id| {
                let copy = copy(id).filter(|copy| sim.world.bank.instances.contains_key(copy));
                let gone = !sim.world.bank.instances.contains_key(&id);
                Holding::Instance(copy.filter(|_| gone).unwrap_or(id))
            });
            let holding = holding.or_else(|| stack().map(|(key, _)| Holding::Stack(key)));
            let found = holding.map(|holding| Found {
                tier,
                item,
                holding,
            });
            // Two chests may have held the same.
            let found = found.map(Card::Find);
            self.waiting
                .extend(found.filter(|_| tier > Rarity::Common || self.waits_for(item)));
        }
        if let Some(won) = hunt::won(events, sim) {
            self.waiting.push_front(Card::Won(won));
            self.left = None;
        }
    }

    /// Whether nothing that waits tells of `item` yet.
    fn waits_for(&self, item: ItemId) -> bool {
        let told = |n: &Card| matches!(n, Card::Find(found) if found.item == item);
        !self.waiting.iter().any(told)
    }

    /// Adds the finds of `report`, of a time away too short to be shown whole.
    pub fn away(&mut self, report: &AwayReport, sim: &Sim, quiet: bool) {
        let events = report.finds.iter().map(|find| Event::Rarity {
            tier: find.tier,
            item: find.item,
            instance: find.instance,
            how: How::Luck,
        });
        let content = &sim.content;
        let sure = report.got.keys();
        let sure = sure.filter(|key| sure::is_sure(content, key.item));
        let sure = sure.map(|key| Event::Rarity {
            tier: key.rarity,
            item: key.item,
            instance: None,
            how: How::Sure,
        });
        self.events(&events.chain(sure).collect::<Vec<_>>(), sim, quiet);
    }

    /// Forgets the first.
    pub fn next(&mut self) {
        self.waiting.pop_front();
        self.left = None;
    }

    /// Passes `ticks`, the mouse having `moved` or not: the card's time runs.
    pub fn tick(&mut self, ticks: u32, moved: bool) {
        if self.waiting.is_empty() {
            return;
        }
        if moved && self.left.is_none() {
            self.left = Some(STAYS);
        }
        if let Some(left) = &mut self.left {
            *left = left.saturating_sub(ticks);
            if *left == 0 {
                self.next();
            }
        }
    }
}

/// Where `found` is now; `None` once it is gone. A single thing whose number changed is
/// the best of its item and rarity.
fn there(sim: &Sim, found: &Found) -> Option<Holding> {
    let bank = &sim.world.bank;
    if let Holding::Stack(key) = found.holding {
        return (bank.count(key) > 0).then_some(found.holding);
    }
    if pass::item_of(bank, found.holding) == Some(found.item) {
        return Some(found.holding);
    }
    let own = bank.instances.of(found.item);
    let own = own.filter(|(_, i)| i.rarity == found.tier);
    let best = own.max_by_key(|(_, i)| i.ql);
    best.map(|(id, _)| Holding::Instance(id))
}

/// Opens the first of `ui`'s finds as a modal if it is better than Rare and
/// nothing else is open. One that is gone since is forgotten.
pub fn settle(ui: &mut UiState, sim: &Sim) {
    loop {
        let found = match ui.finds.waiting.front() {
            Some(Card::Find(found)) => *found,
            Some(Card::Won(won)) if ui.modal.is_none() => {
                let won = won.clone();
                ui.finds.next();
                ui.open(ModalOpen::Won(won));
                return;
            }
            Some(Card::Won(_)) | None => return,
        };
        let Some(holding) = there(sim, &found) else {
            ui.finds.next();
            continue;
        };
        let found = Found { holding, ..found };
        if let Some(Card::Find(first)) = ui.finds.waiting.front_mut() {
            *first = found;
        }
        if found.tier > Rarity::Rare && ui.modal.is_none() {
            ui.finds.next();
            ui.open(ModalOpen::Find(found));
        }
        return;
    }
}

/// The card of the first find, if one is to be shown.
pub fn card(ui: &UiState, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<FindView> {
    let Card::Find(found) = ui.finds.waiting.front()? else {
        return None;
    };
    let shows = ui.modal.is_none() && sim.world.away.is_none();
    (shows && found.tier <= Rarity::Rare).then(|| view(found, sim, text, fmt))
}

/// The name of `item` with its tier, if it has one: "Rare birch log".
pub fn name(sim: &Sim, item: ItemId, tier: Rarity, text: &Text<'_>) -> String {
    let own = crate::pages::item_name(&sim.content, item, text);
    if tier == Rarity::Common {
        return own;
    }
    let own = own.to_lowercase();
    let tier = text.get(rarity_key(tier_of(tier)));
    text.ctx()
        .text_with("find.name", &[("tier", &tier), ("item", &own)])
}

/// What is said of `found`.
pub fn view(found: &Found, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> FindView {
    let content = &sim.content;
    let button = |key: &str, lit: bool| ButtonView {
        label: text.get(key),
        enabled: true,
        lit,
    };
    let mut buttons = vec![button("find.see", false)];
    if rares::goes_in(sim, found.holding) {
        buttons.push(button("find.use", false));
    }
    FindView {
        icon: IconRef::new(content.items.get(found.item).icon.clone()),
        rarity: tier_of(found.tier),
        name: name(sim, found.item, found.tier, text),
        line: match found.tier {
            Rarity::Common => text.get("camp.prize_line"),
            // Its own words are too long for the card.
            _ if sure::is_sure(content, found.item) => text.get("rare.sure"),
            tier => rares::does(sim, found.item, tier, text, fmt).unwrap_or_default(),
        },
        buttons,
    }
}

/// What a click on the card's `item` asks; the card goes.
pub fn click(ui: &mut UiState, item: u32) -> Vec<Intent> {
    let Some(Card::Find(found)) = ui.finds.waiting.front() else {
        return Vec::new();
    };
    let found = *found;
    ui.finds.next();
    match item {
        hit::SEE => vec![Intent::See(found.holding)],
        hit::USE => vec![Intent::Modal(ModalOpen::Uses(found.holding))],
        _ => Vec::new(),
    }
}

/// Whether `ui` has cards of Rare finds turned off.
pub fn quiet(ui: &UiState) -> bool {
    ui.toasts.off.contains(&ToastKind::Rare)
}
