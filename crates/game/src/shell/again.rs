//! Where to find again what was shown once and put away (ticket 0618).
//! Whatever the game shows on its own and lets the player close has a home it
//! can be had from later. A new kind of box doesn't build until it is given
//! one here, and a test goes through them all.

use super::intent::ModalOpen;

/// Where something put away is found again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// Its switch on the Settings page: the guide.
    Settings,
    /// Its line in the log.
    Log,
    /// The log's button for the last time away.
    LastAway,
    /// Its tile on the Collection page.
    Collection,
    /// The page it was opened from, whenever the player opens it.
    Asked,
    /// It says how things stand, and the header does as long as they do.
    Header,
}

/// Where the guide is found once it is put away.
pub const GUIDE: Again = Again::Settings;
/// Where a notice that went by is found.
pub const TOAST: Again = Again::Log;

/// Where what `modal` says is found once it is closed.
pub const fn of(modal: &ModalOpen) -> Again {
    match modal {
        ModalOpen::Away(_) => Again::LastAway,
        ModalOpen::StorageFull => Again::Header,
        ModalOpen::Pet(_) => Again::Collection,
        ModalOpen::Notice(_) | ModalOpen::Find(_) | ModalOpen::Won(_) => Again::Log,
        ModalOpen::Confirm(_)
        | ModalOpen::Quantity(_)
        | ModalOpen::Uses(_)
        | ModalOpen::Allow(..)
        | ModalOpen::OneOf(_)
        | ModalOpen::Fuel(_)
        | ModalOpen::AutoSell(_)
        | ModalOpen::Tool(_) => Again::Asked,
    }
}
