//! What the player set about the screens themselves: the notifications turned
//! off, the sidebar's groups folded, less movement, what the bank's trays say. It is the
//! player's and not a world's: it is kept beside the save, for every world,
//! and changes nothing in one.
//!
//! The shell writes it whenever it has changed ([`Prefs::of`] against the last
//! written), so no page has to say so. What a later build wrote and this one
//! doesn't know is passed over.

use serde::{Deserialize, Serialize};
use shuyi::prelude::Ctx;
use shuyi::ui::storage::Storage;

use crate::Data;
use crate::pages::bank::Says;
use crate::pages::bank_sort::Sort;
use crate::view::overlay::ToastKind;

use super::state::UiState;

/// Where the storage keeps it.
// check-text: not player text, a storage key
const KEY: &str = "screens";

/// The player's settings of the screens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The kinds of notification turned off, by [`ToastKind::id`].
    pub quiet: Vec<String>,
    /// The sidebar's groups folded shut, by their ids.
    pub folded: Vec<String>,
    /// Those opened though all their pages have a padlock.
    pub unfolded: Vec<String>,
    /// Less movement.
    pub still: bool,
    /// What the bank's slots are ordered by ([`Sort::text`]).
    pub bank_sort: String,
    /// The pantry's.
    pub pantry_sort: String,
    /// Whether the trays of both say the quality, not the name.
    pub qualities: bool,
}

impl Prefs {
    /// What `ui` has now.
    pub fn of(ui: &UiState) -> Prefs {
        let quiet = ui.toasts.off.iter().map(|kind| kind.id().to_owned());
        Prefs {
            quiet: quiet.collect(),
            folded: ui.folded.iter().cloned().collect(),
            unfolded: ui.unfolded.iter().cloned().collect(),
            still: ui.still,
            bank_sort: ui.bank.sort.text(),
            pantry_sort: ui.pantry.sort.text(),
            qualities: ui.says == Says::Quality,
        }
    }

    /// Puts it in `ui`.
    pub fn put(&self, ui: &mut UiState) {
        let kinds = ToastKind::ALL.into_iter();
        let off = kinds.filter(|kind| self.quiet.iter().any(|id| id == kind.id()));
        ui.toasts.off = off.collect();
        ui.folded = self.folded.iter().cloned().collect();
        ui.unfolded = self.unfolded.iter().cloned().collect();
        ui.still = self.still;
        ui.bank.sort = Sort::parse(&self.bank_sort);
        ui.pantry.sort = Sort::parse(&self.pantry_sort);
        ui.says = if self.qualities {
            Says::Quality
        } else {
            Says::Name
        };
    }

    /// What `ctx`'s storage keeps; the defaults, for nothing or for what
    /// doesn't read.
    pub fn read(ctx: &Ctx<Data>) -> Prefs {
        let text = ctx.storage.read(KEY).ok().flatten();
        let text = text.unwrap_or_default();
        ron::from_str(&text).unwrap_or_default()
    }

    /// Keeps it in `ctx`'s storage. A write that fails costs a switch turned
    /// again the next time, no more.
    pub fn write(&self, ctx: &mut Ctx<Data>) {
        // Plain data: RON writes every value of it.
        let text = ron::to_string(self).unwrap_or_default();
        let _ = ctx.storage.write(KEY, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_set_reads_back() {
        let mut ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(Prefs::read(&ctx), Prefs::default());
        let mut ui = UiState::default();
        ui.toasts.set_on(ToastKind::Got, false);
        ui.fold("gathering", false);
        ui.fold("refining", true);
        ui.still = true;
        ui.pantry.sort = Sort::parse("-quality");
        ui.says = Says::Quality;
        Prefs::of(&ui).write(&mut ctx);
        let mut later = UiState::default();
        Prefs::read(&ctx).put(&mut later);
        assert_eq!(later.toasts.off, ui.toasts.off);
        assert_eq!(later.folded, ui.folded);
        assert_eq!(later.unfolded, ui.unfolded);
        assert!(later.still && later.says == Says::Quality);
        assert_eq!(
            (later.bank.sort, later.pantry.sort),
            (ui.bank.sort, ui.pantry.sort)
        );
    }

    #[test]
    fn what_does_not_read_or_is_not_known_is_passed_over() {
        let mut ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        ctx.storage.write(KEY, "nonsense").unwrap();
        assert_eq!(Prefs::read(&ctx), Prefs::default());
        // check-text: not player text, a stored text of a later build
        let later = "(quiet: [\"coins\", \"whispers\"], colour: 3)";
        ctx.storage.write(KEY, later).unwrap();
        let mut ui = UiState::default();
        Prefs::read(&ctx).put(&mut ui);
        assert_eq!(
            ui.toasts.off.into_iter().collect::<Vec<_>>(),
            [ToastKind::Coins]
        );
        // One of a build before the trays had names shows them.
        assert_eq!(ui.says, Says::Name);
    }
}
