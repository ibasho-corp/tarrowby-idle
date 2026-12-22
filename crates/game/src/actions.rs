//! The game's actions. The game is played with the mouse alone (ADR-0011):
//! it has no action of its own, only the engine's six moves, which the
//! engine's menus take and a keymap must bind (`files/keymap.ron` gives
//! them the template's keys). The shell reacts to none of them: it reads
//! the pointer.

use std::sync::OnceLock;

use shuyi::assets::keymap::Chord;
use shuyi::prelude::{ActionSet, UiAction};

/// What a key or a controller's button can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// One of the engine's six moves (`Up`, `Down`, `Left`, `Right`,
    /// `Confirm`, `Cancel`), which its menus and screens take.
    Ui(UiAction),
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

    /// The engine's move it is.
    const fn of(self) -> UiAction {
        let Self::Ui(ui) = self;
        ui
    }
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
    ];

    fn name(self) -> &'static str {
        self.of().name()
    }

    fn is_repeatable(self) -> bool {
        self.of().is_repeatable()
    }

    fn is_required(self) -> bool {
        self.of().is_required()
    }

    fn is_rebindable(self) -> bool {
        self.of().is_rebindable()
    }

    fn group(self) {}

    fn ui(self) -> Option<UiAction> {
        Some(self.of())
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
        Some(match self.of() {
            UiAction::Up => "key_bindings.action.up",
            UiAction::Down => "key_bindings.action.down",
            UiAction::Left => "key_bindings.action.left",
            UiAction::Right => "key_bindings.action.right",
            UiAction::Confirm => "key_bindings.action.confirm",
            UiAction::Cancel => "key_bindings.action.cancel",
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_actions_are_the_engines_six_and_no_other() {
        let six: Vec<Action> = UiAction::ALL.iter().map(|&ui| Action::Ui(ui)).collect();
        assert_eq!(Action::ALL, six.as_slice());
        for &action in Action::ALL {
            assert_eq!(Action::from_name(action.name()), Some(action));
            assert!(action.label_key().is_some(), "{action:?}");
            assert!(action.is_required() && action.is_rebindable());
        }
        let repeating: Vec<Action> = Action::ALL
            .iter()
            .copied()
            .filter(|a| a.is_repeatable())
            .collect();
        assert_eq!(
            repeating,
            [Action::UP, Action::DOWN, Action::LEFT, Action::RIGHT]
        );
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
}
