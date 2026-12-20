//! Where the save is kept (architecture §12; ADR-0007): three keys of the
//! player's profile in the engine's storage, and the save as a file the
//! player keeps.
//!
//! | Key | Holds |
//! | --- | --- |
//! | [`AUTO`] | the live save |
//! | [`PREV`] | the save before it: rotated before a write every ten minutes of play (and whenever it is missing), only from a save that reads |
//! | [`HEAD`] | a [`SaveHead`], what the title's Continue row shows |
//!
//! A save that can't be read falls back to the previous one. The text
//! goes out and comes in through the engine's player files
//! ([`offer`], [`ask`]): a download on the web, a file in `exports/` on
//! a desktop; the picked file reaches the system hook
//! ([`super::system`]), which [`import`]s it. Engine 3276 (slots and
//! autosave) and 2110 (migrations) replace this when they land.

use std::sync::Arc;

use rules::save::{LoadNotes, SAVE_VERSION, SaveError, SaveFile};
use rules::{Content, Sim};
use serde::{Deserialize, Serialize};
use shuyi::prelude::Ctx;
use shuyi::ui::storage::{Storage, StorageError};

use crate::Data;
use crate::session::Session;

/// The live save's key.
// check-text: not player text, a storage key
pub const AUTO: &str = "save_auto";
/// The previous save's key.
// check-text: not player text, a storage key
pub const PREV: &str = "save_prev";
/// The head's key.
// check-text: not player text, a storage key
pub const HEAD: &str = "save_head";
/// The name of the file a save goes out as.
// check-text: not player text, a file name
pub const EXPORT_NAME: &str = "save.ron";
/// The files a save comes in from.
// check-text: not player text, a file extension
pub const IMPORT_EXTENSIONS: &[&str] = &[".ron"];

/// What the title shows of the save without reading it: kept beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveHead {
    /// The save's version.
    pub version: u32,
    /// When it was written (ms since the Unix epoch; 0 with no clock).
    pub saved_at_ms: u64,
    /// The simulated steps played.
    pub played_steps: u64,
    /// The id of the action being worked, if any.
    pub doing: Option<String>,
    /// The save loaded before it was edited by hand.
    pub edited: bool,
}

impl SaveHead {
    /// The head of `sim` saved at `saved_at_ms`.
    pub fn of(sim: &Sim, saved_at_ms: u64, edited: bool) -> Self {
        let doing = sim
            .world
            .activity
            .action()
            .filter(|a| a.0 < sim.content.actions.len())
            .map(|a| sim.content.actions.get(a).id.clone());
        Self {
            version: SAVE_VERSION,
            saved_at_ms,
            played_steps: sim.world.now.0,
            doing,
            edited,
        }
    }

    /// As RON.
    pub fn to_text(&self) -> String {
        // Plain data: RON writes every value of it.
        ron::to_string(self).unwrap_or_default()
    }
}

/// A save to write ([`Session::prepare_save`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    /// The save's text.
    pub text: String,
    /// Its head.
    pub head: SaveHead,
    /// Whether the save being replaced becomes the previous one.
    pub rotate: bool,
}

/// Writes `write`: the save being replaced first becomes [`PREV`] if it
/// rotates (or there is no previous save) and it reads, then the save and
/// its head.
pub fn write(storage: &mut dyn Storage, write: &Write) -> Result<(), StorageError> {
    let rotate = write.rotate || storage.read(PREV)?.is_none();
    if rotate
        && let Some(old) = storage.read(AUTO)?
        && SaveFile::read(&old).is_ok()
    {
        storage.write(PREV, &old)?;
    }
    storage.write(AUTO, &write.text)?;
    storage.write(HEAD, &write.head.to_text())
}

/// The saved game's head, if there is a save (a head that doesn't read
/// counts as none).
pub fn head(storage: &dyn Storage) -> Option<SaveHead> {
    let text = storage.read(HEAD).ok()??;
    ron::from_str(&text).ok()
}

/// Why the saved game couldn't be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// There is none.
    Missing,
    /// The storage failed.
    Storage(StorageError),
    /// Neither the save nor the previous one reads.
    Save(SaveError),
}

/// A loaded game.
#[derive(Debug)]
pub struct Loaded {
    /// Its session.
    pub session: Session,
    /// What the load changed.
    pub notes: LoadNotes,
    /// The save didn't read, and this is the previous one.
    pub from_prev: bool,
}

/// Loads the saved game on `content` at wall time `now_ms`: the live
/// save, or the previous one if the live one is damaged. A save a later
/// build wrote is refused, never replaced by the previous one.
pub fn load(
    storage: &dyn Storage,
    content: &Arc<Content>,
    now_ms: Option<u64>,
) -> Result<Loaded, LoadError> {
    let auto = storage.read(AUTO).map_err(LoadError::Storage)?;
    let Some(auto) = auto else {
        return Err(LoadError::Missing);
    };
    match Session::load(content.clone(), &auto, now_ms) {
        Ok((session, notes)) => Ok(Loaded {
            session,
            notes,
            from_prev: false,
        }),
        Err(SaveError::Unreadable(why)) => {
            let prev = storage.read(PREV).map_err(LoadError::Storage)?;
            let Some(prev) = prev else {
                return Err(LoadError::Save(SaveError::Unreadable(why)));
            };
            let (session, notes) =
                Session::load(content.clone(), &prev, now_ms).map_err(LoadError::Save)?;
            Ok(Loaded {
                session,
                notes,
                from_prev: true,
            })
        }
        Err(e) => Err(LoadError::Save(e)),
    }
}

/// Hands the player `session`'s save as a file ([`EXPORT_NAME`]): the
/// system hook hears where it went.
pub fn offer(ctx: &mut Ctx<Data>, session: &Session, now_ms: Option<u64>) {
    ctx.offer_file(EXPORT_NAME, session.save_text(now_ms));
}

/// Asks the player for a save file: the system hook [`import`]s the one
/// picked. Call it in the frame of the press (a browser opens its picker
/// only then).
pub fn ask(ctx: &mut Ctx<Data>) {
    ctx.ask_for_file(IMPORT_EXTENSIONS);
}

/// Why a save file couldn't be imported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text isn't a save this build reads.
    Save(SaveError),
    /// It read, but the storage failed to keep it.
    Storage(StorageError),
}

/// The save `text` the player picked, on `content`: loaded as a session
/// (which checks it), then written as the live save, the one it replaces
/// becoming the previous. Nothing is written if it doesn't read.
pub fn import(
    storage: &mut dyn Storage,
    content: &Arc<Content>,
    text: &str,
    now_ms: Option<u64>,
) -> Result<(Session, LoadNotes), ImportError> {
    let (mut session, notes) =
        Session::load(content.clone(), text, now_ms).map_err(ImportError::Save)?;
    let mut save = session.prepare_save(now_ms);
    save.rotate = true;
    write(storage, &save).map_err(ImportError::Storage)?;
    Ok((session, notes))
}

#[cfg(test)]
mod tests {
    use rules::content::fixtures;
    use shuyi::ui::storage::MemoryStorage;

    use super::*;

    fn session() -> Session {
        Session::new_game(fixtures::tiny(), 7)
    }

    #[test]
    fn the_first_write_keeps_the_save_and_its_head() {
        let mut storage = MemoryStorage::new();
        let mut s = session();
        let save = s.prepare_save(Some(5_000));
        write(&mut storage, &save).unwrap();
        assert_eq!(storage.read(AUTO).unwrap(), Some(save.text.clone()));
        assert_eq!(storage.read(PREV).unwrap(), None);
        let head = head(&storage).unwrap();
        assert_eq!(head.saved_at_ms, 5_000);
        assert_eq!(head.version, SAVE_VERSION);
        assert_eq!(head.played_steps, 0);
        assert!(!head.edited);
    }

    #[test]
    fn the_save_replaced_becomes_the_previous_when_it_rotates() {
        let mut storage = MemoryStorage::new();
        let mut s = session();
        let first = s.prepare_save(Some(1));
        write(&mut storage, &first).unwrap();
        s.frame(60, None);
        // No previous save yet: the first replaced save becomes it.
        let second = s.prepare_save(Some(2));
        assert!(!second.rotate);
        write(&mut storage, &second).unwrap();
        assert_eq!(storage.read(PREV).unwrap(), Some(first.text.clone()));
        // Not ten minutes on: the previous stays.
        s.frame(60, None);
        let third = s.prepare_save(Some(3));
        write(&mut storage, &third).unwrap();
        assert_eq!(storage.read(PREV).unwrap(), Some(first.text));
        // Ten minutes of play on: it rotates.
        for _ in 0..PREV_STEPS_IN_FRAMES {
            s.frame(60, None);
        }
        let fourth = s.prepare_save(Some(4));
        assert!(fourth.rotate);
        write(&mut storage, &fourth).unwrap();
        assert_eq!(storage.read(PREV).unwrap(), Some(third.text));
        assert_eq!(storage.read(AUTO).unwrap(), Some(fourth.text));
    }

    /// Frames of 60 ticks in ten minutes.
    const PREV_STEPS_IN_FRAMES: u64 = super::super::PREV_EVERY_TICKS / 60;

    #[test]
    fn a_damaged_save_never_becomes_the_previous() {
        let mut storage = MemoryStorage::new();
        storage.write(AUTO, "not a save").unwrap();
        let mut s = session();
        let mut save = s.prepare_save(None);
        save.rotate = true;
        write(&mut storage, &save).unwrap();
        assert_eq!(storage.read(PREV).unwrap(), None);
    }

    #[test]
    fn load_falls_back_to_the_previous_save() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        assert_eq!(
            load(&storage, &content, None).unwrap_err(),
            LoadError::Missing
        );
        let mut s = session();
        s.frame(90, None);
        write(&mut storage, &s.prepare_save(None)).unwrap();
        let loaded = load(&storage, &content, None).unwrap();
        assert!(!loaded.from_prev);
        assert_eq!(loaded.session.sim.hash(), s.sim.hash());
        storage
            .write(PREV, &storage.read(AUTO).unwrap().unwrap())
            .unwrap();
        storage.write(AUTO, "(version: 1, damaged").unwrap();
        let loaded = load(&storage, &content, None).unwrap();
        assert!(loaded.from_prev);
        assert_eq!(loaded.session.sim.hash(), s.sim.hash());
    }

    #[test]
    fn a_save_from_a_later_build_is_refused() {
        let mut storage = MemoryStorage::new();
        let text = session().save_text(None).replacen(
            &format!("version:{SAVE_VERSION}"),
            &format!("version:{}", SAVE_VERSION + 1),
            1,
        );
        storage.write(AUTO, &text).unwrap();
        assert!(matches!(
            load(&storage, &fixtures::tiny(), None),
            Err(LoadError::Save(SaveError::Newer { .. }))
        ));
    }

    #[test]
    fn import_checks_the_text_then_keeps_it_as_the_live_save() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        let mut old = session();
        write(&mut storage, &old.prepare_save(None)).unwrap();
        assert!(matches!(
            import(&mut storage, &content, "nonsense", None),
            Err(ImportError::Save(SaveError::Unreadable(_)))
        ));
        let mut picked = Session::new_game(content.clone(), 99);
        picked.frame(30, None);
        let (session, _) = import(&mut storage, &content, &picked.save_text(None), None).unwrap();
        assert_eq!(session.sim.hash(), picked.sim.hash());
        assert_eq!(
            storage.read(PREV).unwrap(),
            Some(old.prepare_save(None).text)
        );
        let loaded = load(&storage, &content, None).unwrap();
        assert_eq!(loaded.session.sim.hash(), picked.sim.hash());
    }

    #[test]
    fn a_head_that_does_not_read_is_no_save() {
        let mut storage = MemoryStorage::new();
        assert_eq!(head(&storage), None);
        storage.write(HEAD, "garbage").unwrap();
        assert_eq!(head(&storage), None);
    }
}
