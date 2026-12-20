//! The game's actions: everything a player can ask for, by mouse or by
//! key (architecture §13.7). The long form of the engine's `ActionSet`,
//! written by hand because `action_set!` makes every action required
//! (engine#2429): only the engine's six moves are required here, and
//! the rest are shortcuts a player may leave with no key.
//!
//! Screens react to these, never to keys. `files/keymap.ron` gives each
//! its default keys; text names one as `{NextTab}`, which shows the
//! player's own key. A right-click is [`Action::ItemMenu`] (bound to the
//! mouse's right button), a shift-click a click whose
//! `PointerInput::held` has [`Action::Bulk`].

use std::sync::OnceLock;

use shuyi::assets::keymap::Chord;
use shuyi::prelude::{ActionSet, UiAction};

/// Everything a player can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// One of the engine's six moves (`Up`, `Down`, `Left`, `Right`,
    /// `Confirm`, `Cancel`), which its menus and screens take too.
    Ui(UiAction),
    /// Move the focus to the next region (sidebar, tabs, body, detail).
    NextRegion,
    /// Move the focus to the previous region.
    PrevRegion,
    /// Show the page's next tab.
    NextTab,
    /// Show the page's previous tab.
    PrevTab,
    /// Start or stop the focused action.
    Toggle,
    /// Open the menu of the focused or pointed item (the mouse's right
    /// button by default).
    ItemMenu,
    /// Held: a click or Confirm acts on the whole stack (shift-click).
    Bulk,
    /// Type into the page's search box.
    Search,
    /// Open the bank.
    GoBank,
    /// Open the shop.
    GoShop,
    /// Open the character page.
    GoCharacter,
    /// Open the combat page.
    GoCombat,
    /// Open the log.
    GoLog,
}

impl Action {
    /// Up.
    pub const UP: Self = Self::Ui(UiAction::Up);
    /// Down.
    pub const DOWN: Self = Self::Ui(UiAction::Down);
    /// Left.
    pub const LEFT: Self = Self::Ui(UiAction::Left);
    /// Right.
    pub const RIGHT: Self = Self::Ui(UiAction::Right);
    /// Confirm, choose.
    pub const CONFIRM: Self = Self::Ui(UiAction::Confirm);
    /// Cancel, go back; plain Escape too, which no player can rebind.
    pub const CANCEL: Self = Self::Ui(UiAction::Cancel);
}

impl ActionSet for Action {
    /// No two actions share a key.
    type Group = ();

    const ALL: &'static [Self] = &[
        Self::UP,
        Self::DOWN,
        Self::LEFT,
        Self::RIGHT,
        Self::CONFIRM,
        Self::CANCEL,
        Self::NextRegion,
        Self::PrevRegion,
        Self::NextTab,
        Self::PrevTab,
        Self::Toggle,
        Self::ItemMenu,
        Self::Bulk,
        Self::Search,
        Self::GoBank,
        Self::GoShop,
        Self::GoCharacter,
        Self::GoCombat,
        Self::GoLog,
    ];

    // check-text: not player text, the keymap file's action names
    fn name(self) -> &'static str {
        match self {
            Self::Ui(ui) => ui.name(),
            Self::NextRegion => "NextRegion",
            Self::PrevRegion => "PrevRegion",
            Self::NextTab => "NextTab",
            Self::PrevTab => "PrevTab",
            Self::Toggle => "Toggle",
            Self::ItemMenu => "ItemMenu",
            Self::Bulk => "Bulk",
            Self::Search => "Search",
            Self::GoBank => "GoBank",
            Self::GoShop => "GoShop",
            Self::GoCharacter => "GoCharacter",
            Self::GoCombat => "GoCombat",
            Self::GoLog => "GoLog",
        }
    }

    /// The four moves repeat while held, as the engine's do.
    fn is_repeatable(self) -> bool {
        match self {
            Self::Ui(ui) => ui.is_repeatable(),
            _ => false,
        }
    }

    /// Only the six moves must keep a key and a button: every other
    /// action is a shortcut for something the pointer and the six reach.
    fn is_required(self) -> bool {
        match self {
            Self::Ui(ui) => ui.is_required(),
            _ => false,
        }
    }

    fn is_rebindable(self) -> bool {
        match self {
            Self::Ui(ui) => ui.is_rebindable(),
            _ => true,
        }
    }

    fn group(self) {}

    fn ui(self) -> Option<UiAction> {
        match self {
            Self::Ui(ui) => Some(ui),
            _ => None,
        }
    }

    /// The engine's own fixed keys for its six moves (plain Escape
    /// cancels), read from `UiAction`, so no key is named here.
    fn fixed_keys() -> &'static [(Chord, Self)] {
        static FIXED: OnceLock<Vec<(Chord, Action)>> = OnceLock::new();
        FIXED.get_or_init(|| {
            UiAction::fixed_keys()
                .iter()
                .map(|&(chord, ui)| (chord, Self::Ui(ui)))
                .collect()
        })
    }

    // check-text: not player text, the text keys of the Key bindings rows
    fn label_key(self) -> Option<&'static str> {
        Some(match self {
            Self::Ui(UiAction::Up) => "key_bindings.action.up",
            Self::Ui(UiAction::Down) => "key_bindings.action.down",
            Self::Ui(UiAction::Left) => "key_bindings.action.left",
            Self::Ui(UiAction::Right) => "key_bindings.action.right",
            Self::Ui(UiAction::Confirm) => "key_bindings.action.confirm",
            Self::Ui(UiAction::Cancel) => "key_bindings.action.cancel",
            Self::Ui(_) => return None,
            Self::NextRegion => "key_bindings.action.next_region",
            Self::PrevRegion => "key_bindings.action.prev_region",
            Self::NextTab => "key_bindings.action.next_tab",
            Self::PrevTab => "key_bindings.action.prev_tab",
            Self::Toggle => "key_bindings.action.toggle",
            Self::ItemMenu => "key_bindings.action.item_menu",
            Self::Bulk => "key_bindings.action.bulk",
            Self::Search => "key_bindings.action.search",
            Self::GoBank => "key_bindings.action.go_bank",
            Self::GoShop => "key_bindings.action.go_shop",
            Self::GoCharacter => "key_bindings.action.go_character",
            Self::GoCombat => "key_bindings.action.go_combat",
            Self::GoLog => "key_bindings.action.go_log",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_is_found_by_its_name_and_the_six_lead() {
        for &action in Action::ALL {
            assert_eq!(Action::from_name(action.name()), Some(action));
            assert!(action.label_key().is_some(), "{action:?}");
        }
        let six: Vec<Action> = UiAction::ALL.iter().map(|&ui| Action::Ui(ui)).collect();
        assert_eq!(&Action::ALL[..6], six.as_slice());
        for &ui in UiAction::ALL {
            assert_eq!(Action::for_ui(ui), Some(Action::Ui(ui)));
        }
    }

    #[test]
    fn only_the_six_are_required_and_only_the_moves_repeat() {
        let required: Vec<Action> = Action::ALL
            .iter()
            .copied()
            .filter(|a| a.is_required())
            .collect();
        assert_eq!(required, &Action::ALL[..6]);
        let repeating: Vec<Action> = Action::ALL
            .iter()
            .copied()
            .filter(|a| a.is_repeatable())
            .collect();
        assert_eq!(
            repeating,
            [Action::UP, Action::DOWN, Action::LEFT, Action::RIGHT]
        );
        assert!(Action::ALL.iter().all(|a| a.is_rebindable()));
    }

    #[test]
    fn the_fixed_keys_are_the_engines() {
        let ours: Vec<(Chord, Action)> = Action::fixed_keys().to_vec();
        let engines: Vec<(Chord, Action)> = UiAction::fixed_keys()
            .iter()
            .map(|&(chord, ui)| (chord, Action::Ui(ui)))
            .collect();
        assert_eq!(ours, engines);
        assert!(ours.iter().all(|&(_, a)| a == Action::CANCEL));
    }

    #[test]
    fn the_label_keys_are_the_macros_names() {
        // `action_set!` writes `key_bindings.action.<snake case name>`.
        for &action in Action::ALL {
            let mut snake = String::new();
            for (i, c) in action.name().char_indices() {
                if c.is_ascii_uppercase() && i > 0 {
                    snake.push('_');
                }
                snake.push(c.to_ascii_lowercase());
            }
            let want = format!("key_bindings.action.{snake}");
            assert_eq!(action.label_key(), Some(want.as_str()));
        }
    }
}
