//! Why a command was refused (`docs/architecture.md` §7.5). A refused
//! command changes nothing.

use crate::allow::{Off, Taker};
use crate::content::kinds::action::Req;
use crate::ids::{ActionId, ItemId, ProjectId, TagId, ToolKind};
use crate::units::{Band, Coins};

/// Why a command was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// An id this content doesn't have.
    Unknown,
    /// A requirement not met.
    Locked(Req),
    /// No tool of the kind is owned.
    NoTool(ToolKind),
    /// An input is missing.
    NoInputs(ItemId),
    /// An input that takes any of a kind is missing.
    NoneOf(TagId),
    /// An input is missing in the one quality band the action takes.
    NoInputsIn(ItemId, Band),
    /// An input that takes any of a kind is missing in that band.
    NoneIn(TagId, Band),
    /// What may be used of an input that takes any of a kind is missing: the
    /// player switched the rest off.
    NoneAllowed(Taker, TagId, Off),
    /// The station needs a fire, and nothing the bank can spare feeds it: any of
    /// this would, and what of it the player switched off, if that is why.
    NoFuel(TagId, Option<Off>),
    /// The station isn't built.
    NoStation(ProjectId),
    /// The action needs an item to work on.
    NoTarget,
    /// The bank has no room.
    BankFull,
    /// Not enough money.
    NotEnoughCoins {
        /// The price.
        need: Coins,
    },
    /// An away run is open: only `CatchUp` goes through.
    CatchingUp,
    /// `CatchUp` with no away run open.
    NotCatchingUp,
    /// The character is busy.
    Busy,
    /// The system's ticket hasn't landed yet (a stub).
    NotYet,
    /// A system's own refusal: its text key, e.g. `"refused.priest_cannot_improve"`.
    Rule(&'static str),
    /// The animals this action asks for aren't in the pens.
    NoAnimal(ActionId),
}
