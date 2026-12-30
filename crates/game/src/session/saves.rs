//! Where the save is kept (architecture §12; ADR-0007): four keys of the
//! player's profile in the engine's storage, and the save as a file the
//! player keeps.
//!
//! | Key | Holds |
//! | --- | --- |
//! | [`AUTO`] | the live save |
//! | [`PREV`] | the save before it: rotated at a session's first write, every ten minutes of play and whenever it is missing, only from a save that reads |
//! | [`KEPT`] | the last save replaced that this build couldn't read: a later build's, or a damaged one, as it was |
//! | [`HEAD`] | a [`SaveHead`], what the title's Continue row shows, and which open window the save is |
//!
//! A save that can't be read falls back to the previous one. The three saves are
//! stored packed ([`super::pack`]); the head is plain, and so is the save a
//! player takes out, for them to read. Whatever is read may be either.
//!
//! **One window at a time.** Each open world has its own number
//! ([`SaveHead::owner`]), which it writes in the head as it opens: the
//! newest window has the save. Another that is still open finds it
//! [`taken`] and writes nothing more, so two never write over each other.
//!
//! The text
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
use crate::session::pack::{pack, unpack};
use crate::session::run::Run;

/// The live save's key.
// check-text: not player text, a storage key
pub const AUTO: &str = "save_auto";
/// The previous save's key.
// check-text: not player text, a storage key
pub const PREV: &str = "save_prev";
/// The key of the last save replaced that couldn't be read.
// check-text: not player text, a storage key
pub const KEPT: &str = "save_kept";
/// The head's key.
// check-text: not player text, a storage key
pub const HEAD: &str = "save_head";
/// The name of the file a save goes out as.
// check-text: not player text, a file name
pub const EXPORT_NAME: &str = "save.ron";
/// The files a save comes in from.
// check-text: not player text, a file extension
pub const IMPORT_EXTENSIONS: &[&str] = &[".ron"];

/// What the title shows of the save without reading it: kept beside it. A
/// field it lacks is its default, so a head never hides a save.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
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
    /// The open world the save is of ([`Session::owner`]); 0 for none.
    pub owner: u64,
    /// How that world stands: played, or how it was left.
    #[serde(skip_serializing_if = "Run::unsaid")]
    pub run: Run,
    /// The id of the page shown, for the log of a run that ended without a
    /// word.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub page: String,
}

impl SaveHead {
    /// The head of `sim` saved at `saved_at_ms`.
    pub fn of(sim: &Sim, saved_at_ms: u64, edited: bool) -> Self {
        let doing = sim
            .world
            .activity
            .action()
            .filter(|a| a.0 < sim.content.actions.len())
            // A dish cooked to learn it isn't told before it is.
            .filter(|&a| rules::kitchen::knows(&sim.content, &sim.world, a))
            .map(|a| sim.content.actions.get(a).id.clone());
        Self {
            version: SAVE_VERSION,
            saved_at_ms,
            played_steps: sim.world.now.0,
            doing,
            edited,
            owner: 0,
            run: Run::Unsaid,
            page: String::new(),
        }
    }

    /// The same head, of the open world `owner`.
    #[must_use]
    pub fn owned_by(self, owner: u64) -> Self {
        Self { owner, ..self }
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
    /// The save's text, plain: [`write`] packs it.
    pub text: String,
    /// Its head.
    pub head: SaveHead,
    /// Whether the save being replaced becomes the previous one: at a
    /// session's first write, and every ten minutes of play.
    pub rotate: bool,
    /// Whether the session makes the stored save its own: its first write,
    /// whoever's it was.
    pub claim: bool,
}

/// How a write that didn't fail went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrote {
    /// The save is stored.
    Stored,
    /// The save is stored, but its head couldn't be: it still says what it
    /// did, and whose the save was.
    Headless,
    /// Nothing was written: another window has the save now ([`taken`]).
    Taken,
}

/// Whether another open window than `owner` has the stored save. Never
/// without a clock (0), nor with a head that says nothing of it.
pub fn taken(storage: &dyn Storage, owner: u64) -> bool {
    let of = head(storage).map_or(0, |head| head.owner);
    owner != 0 && of != 0 && of != owner
}

/// Writes `write`, unless another window has the save: the save being
/// replaced first becomes [`PREV`] if it rotates (as it also does when there
/// is no previous save) and it reads, or [`KEPT`] if it doesn't read here;
/// then the save and its head. What of the old saves can't be read or moved
/// never keeps the new one from being stored. The session is told how it went
/// ([`Session::written`]); on an error the save is not stored.
pub fn write(storage: &mut dyn Storage, write: &Write) -> Result<Wrote, StorageError> {
    if !write.claim && taken(storage, write.head.owner) {
        return Ok(Wrote::Taken);
    }
    let rotate = write.rotate || !matches!(storage.read(PREV), Ok(Some(_)));
    if rotate && let Ok(Some(old)) = storage.read(AUTO) {
        let reads = unpack(&old)
            .and_then(|old| SaveFile::read(&old))
            .is_ok_and(|(old, _)| !old.later_than(&crate::made()));
        let to = if reads { PREV } else { KEPT };
        let _ = storage.write(to, &old);
    }
    storage.write(AUTO, &pack(&write.text))?;
    Ok(match storage.write(HEAD, &write.head.to_text()) {
        Ok(()) => Wrote::Stored,
        Err(_) => Wrote::Headless,
    })
}

/// Makes the stored save `session`'s, just loaded from it. If that can't be
/// written, its next save does it.
pub fn claim(storage: &mut dyn Storage, session: &mut Session) {
    session.claimed = storage.write(HEAD, &session.head().to_text()).is_ok();
}

/// Whether there is a saved game, readable or not: a storage that can't be
/// read may hold one.
pub fn exists(storage: &dyn Storage) -> bool {
    [AUTO, PREV]
        .iter()
        .any(|key| !matches!(storage.read(key), Ok(None)))
}

/// The saved game's head, if there is one that reads.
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
/// save, or the previous one if the live one is damaged or gone. A save a
/// later build wrote is refused, never replaced by the previous one; nor
/// does the previous one stand in when the storage fails, which may be for a
/// moment ([`load_prev`] is for a player who asks for it).
pub fn load(
    storage: &dyn Storage,
    content: &Arc<Content>,
    now_ms: Option<u64>,
) -> Result<Loaded, LoadError> {
    let auto = storage.read(AUTO).map_err(LoadError::Storage)?;
    let Some(auto) = auto else {
        return load_prev(storage, content, now_ms);
    };
    match Session::load(content.clone(), &auto, now_ms) {
        Ok((session, notes)) => Ok(Loaded {
            session,
            notes,
            from_prev: false,
        }),
        Err(SaveError::Unreadable(why)) => {
            load_prev(storage, content, now_ms).map_err(|e| match e {
                LoadError::Missing => LoadError::Save(SaveError::Unreadable(why)),
                e => e,
            })
        }
        Err(e) => Err(LoadError::Save(e)),
    }
}

/// Loads the save before the live one.
pub fn load_prev(
    storage: &dyn Storage,
    content: &Arc<Content>,
    now_ms: Option<u64>,
) -> Result<Loaded, LoadError> {
    let prev = storage.read(PREV).map_err(LoadError::Storage)?;
    let prev = prev.ok_or(LoadError::Missing)?;
    let (session, notes) =
        Session::load(content.clone(), &prev, now_ms).map_err(LoadError::Save)?;
    Ok(Loaded {
        session,
        notes,
        from_prev: true,
    })
}

/// Hands the player `session`'s save as a file ([`EXPORT_NAME`]), plain: the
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

/// The save `text` the player picked, plain or packed, on `content`: loaded as a session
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
    let result = write(storage, &save);
    session.written(&result);
    result.map_err(ImportError::Storage)?;
    Ok((session, notes))
}

#[cfg(test)]
mod tests {
    use rules::content::fixtures;
    use shuyi::ui::storage::MemoryStorage;

    use super::*;
    use crate::session::AUTOSAVE_TICKS;

    fn session() -> Session {
        Session::new_game(fixtures::tiny(), 7)
    }

    /// The text of the save stored under `key`.
    fn text_of(storage: &dyn Storage, key: &str) -> Option<String> {
        let stored = storage.read(key).unwrap()?;
        Some(unpack(&stored).unwrap().into_owned())
    }

    #[test]
    fn the_first_write_keeps_the_save_and_its_head() {
        let mut storage = MemoryStorage::new();
        let mut s = session();
        let save = s.prepare_save(Some(5_000));
        write(&mut storage, &save).unwrap();
        assert_eq!(text_of(&storage, AUTO), Some(save.text.clone()));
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
        assert_eq!(text_of(&storage, PREV), Some(first.text.clone()));
        // Not ten minutes on: the previous stays.
        s.frame(60, None);
        let third = s.prepare_save(Some(3));
        write(&mut storage, &third).unwrap();
        assert_eq!(text_of(&storage, PREV), Some(first.text));
        // Ten minutes of play on: it rotates.
        for _ in 0..PREV_STEPS_IN_FRAMES {
            s.frame(60, None);
        }
        let fourth = s.prepare_save(Some(4));
        assert!(fourth.rotate);
        write(&mut storage, &fourth).unwrap();
        assert_eq!(text_of(&storage, PREV), Some(third.text));
        assert_eq!(text_of(&storage, AUTO), Some(fourth.text));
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
        // It is kept as it was, for a repair.
        assert_eq!(storage.read(KEPT).unwrap().as_deref(), Some("not a save"));
    }

    #[test]
    fn a_later_builds_save_is_kept_when_a_new_game_replaces_it() {
        let mut storage = MemoryStorage::new();
        let later = session().save_text(None).replacen(
            &format!("version:{SAVE_VERSION}"),
            &format!("version:{}", SAVE_VERSION + 1),
            1,
        );
        storage.write(AUTO, &later).unwrap();
        write(&mut storage, &session().prepare_save(None)).unwrap();
        assert_eq!(storage.read(KEPT).unwrap(), Some(later));
    }

    /// The save of `session`, as the next version of the game writes it.
    fn by_the_next_version(session: &Session) -> String {
        let text = session.save_text(None);
        let ours = crate::app_info::APP.version;
        let next = text.replacen(&format!(" {ours}\""), " 999.0.0\"", 1);
        assert_ne!(text, next);
        next
    }

    #[test]
    fn a_later_versions_save_is_refused_and_never_written_over() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        let mut old = session();
        write(&mut storage, &old.prepare_save(None)).unwrap();
        old.frame(60, None);
        write(&mut storage, &old.prepare_save(None)).unwrap();
        let later = by_the_next_version(&old);
        storage.write(AUTO, &later).unwrap();
        // Not the previous save in its place, without a word.
        assert!(matches!(
            load(&storage, &content, None),
            Err(LoadError::Save(SaveError::Newer { .. }))
        ));
        assert_eq!(storage.read(AUTO).unwrap().as_deref(), Some(&*later));
        // A new game the player said yes to keeps it, beside the previous one.
        let mut fresh = session();
        write(&mut storage, &fresh.prepare_save(None)).unwrap();
        for _ in 0..3 {
            fresh.frame(60, None);
            let mut save = fresh.prepare_save(None);
            save.rotate = true;
            write(&mut storage, &save).unwrap();
        }
        assert_eq!(storage.read(KEPT).unwrap(), Some(later));
    }

    #[test]
    fn the_game_a_new_one_replaces_becomes_the_previous_save() {
        let mut storage = MemoryStorage::new();
        let mut old = session();
        for _ in 0..2 {
            old.frame(60, None);
            write(&mut storage, &old.prepare_save(None)).unwrap();
        }
        let was = storage.read(AUTO).unwrap();
        write(&mut storage, &session().prepare_save(None)).unwrap();
        assert_eq!(storage.read(PREV).unwrap(), was);
    }

    #[test]
    fn short_visits_move_the_previous_save_each_time() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        write(&mut storage, &session().prepare_save(None)).unwrap();
        for visit in 1..=28 {
            let before = storage.read(AUTO).unwrap();
            let mut s = load(&storage, &content, None).unwrap().session;
            // Five minutes, saved three times a minute.
            for _ in 0..15 {
                s.frame(AUTOSAVE_TICKS, None);
                write(&mut storage, &s.prepare_save(None)).unwrap();
            }
            assert_eq!(storage.read(PREV).unwrap(), before, "visit {visit}");
        }
    }

    #[test]
    fn the_newest_window_has_the_save_and_the_other_writes_nothing() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        write(&mut storage, &session().prepare_save(Some(1))).unwrap();
        let mut open = |now: u64| {
            let mut s = load(&storage, &content, Some(now)).unwrap().session;
            claim(&mut storage, &mut s);
            s
        };
        let mut a = open(1_000);
        let mut b = open(2_000);
        assert!(taken(&storage, a.owner()) && !taken(&storage, b.owner()));
        b.frame(600, Some(2_100));
        let kept = b.prepare_save(Some(2_100));
        assert_eq!(write(&mut storage, &kept), Ok(Wrote::Stored));
        // The first plays on behind it, and can't write over it.
        a.frame(60, Some(2_200));
        assert_eq!(
            write(&mut storage, &a.prepare_save(Some(2_200))),
            Ok(Wrote::Taken)
        );
        assert_eq!(text_of(&storage, AUTO), Some(kept.text));
        // A new game, or an import, there is the player's choice: it counts.
        let mut fresh = session();
        let first = fresh.prepare_save(Some(3_000));
        assert_eq!(write(&mut storage, &first), Ok(Wrote::Stored));
        assert!(taken(&storage, b.owner()));
        // With no clock nothing is told apart, and nothing is refused.
        assert!(!taken(&storage, 0));
    }

    /// A storage whose keys in `bad` can't be read.
    #[derive(Debug)]
    struct Broken {
        inner: MemoryStorage,
        bad: Vec<&'static str>,
    }

    impl Storage for Broken {
        fn read(&self, key: &str) -> Result<Option<String>, StorageError> {
            if self.bad.contains(&key) {
                return Err(StorageError::Backend("not UTF-8".to_owned()));
            }
            self.inner.read(key)
        }
        fn write(&mut self, key: &str, value: &str) -> Result<(), StorageError> {
            self.inner.write(key, value)
        }
        fn delete(&mut self, key: &str) -> Result<(), StorageError> {
            self.inner.delete(key)
        }
        fn list(&self) -> Result<Vec<String>, StorageError> {
            self.inner.list()
        }
    }

    #[test]
    fn what_cannot_be_read_stops_no_save_and_never_falls_back_unasked() {
        let content = fixtures::tiny();
        for bad in [PREV, AUTO] {
            let mut storage = Broken {
                inner: MemoryStorage::new(),
                bad: Vec::new(),
            };
            let mut s = session();
            for _ in 0..2 {
                s.frame(60, None);
                write(&mut storage, &s.prepare_save(None)).unwrap();
            }
            storage.bad = vec![bad];
            assert!(exists(&storage));
            if bad == AUTO {
                let failed = load(&storage, &content, None);
                assert!(matches!(failed, Err(LoadError::Storage(_))));
                assert!(load_prev(&storage, &content, None).is_ok());
            }
            s.frame(60, None);
            let save = s.prepare_save(None);
            assert_eq!(write(&mut storage, &save), Ok(Wrote::Stored), "{bad}");
            assert_eq!(text_of(&storage.inner, AUTO), Some(save.text));
        }
    }

    /// A storage that can't write the keys in `full`.
    #[derive(Debug, Default)]
    struct Full {
        inner: MemoryStorage,
        full: Vec<&'static str>,
    }

    impl Storage for Full {
        fn read(&self, key: &str) -> Result<Option<String>, StorageError> {
            self.inner.read(key)
        }
        fn write(&mut self, key: &str, value: &str) -> Result<(), StorageError> {
            if self.full.contains(&key) {
                return Err(StorageError::Backend("full".to_owned()));
            }
            self.inner.write(key, value)
        }
        fn delete(&mut self, key: &str) -> Result<(), StorageError> {
            self.inner.delete(key)
        }
        fn list(&self) -> Result<Vec<String>, StorageError> {
            self.inner.list()
        }
    }

    /// Saves `s` at `now` as the shell does.
    fn save(storage: &mut Full, s: &mut Session, now: u64) -> Result<Wrote, StorageError> {
        s.frame(60, Some(now));
        let result = write(storage, &s.prepare_save(Some(now)));
        s.written(&result);
        result
    }

    #[test]
    fn a_game_opened_on_a_full_disk_is_never_taken_for_another_windows() {
        let content = fixtures::tiny();
        // Nothing can be written, or the head alone can't.
        for (full, first) in [
            (vec![AUTO, PREV, HEAD], None),
            (vec![HEAD], Some(Wrote::Headless)),
        ] {
            let mut storage = Full::default();
            // Who had it last is closed, and its head stays.
            save(&mut storage, &mut session(), 1_000).unwrap();
            storage.full = full;
            let mut s = load(&storage, &content, Some(2_000)).unwrap().session;
            claim(&mut storage, &mut s);
            for now in [3_000, 4_000] {
                assert!(!taken(&storage, s.owner()));
                assert_eq!(save(&mut storage, &mut s, now).ok(), first);
            }
            // Room again: it is stored, and is this window's.
            storage.full.clear();
            assert_eq!(save(&mut storage, &mut s, 5_000), Ok(Wrote::Stored));
            assert_eq!(head(&storage).unwrap().owner, s.owner());
        }
    }

    #[test]
    fn a_new_game_that_fails_to_save_at_first_keeps_the_old_one() {
        for with_head in [true, false] {
            for full in [vec![PREV, AUTO], vec![HEAD]] {
                let mut storage = Full::default();
                let mut old = session();
                for now in [1_000, 2_000, 3_000] {
                    save(&mut storage, &mut old, now).unwrap();
                }
                if !with_head {
                    storage.delete(HEAD).unwrap();
                }
                let was = storage.read(AUTO).unwrap();
                storage.full = full;
                let mut fresh = session();
                let _ = save(&mut storage, &mut fresh, 4_000);
                storage.full.clear();
                for now in [5_000, 6_000] {
                    let result = save(&mut storage, &mut fresh, now);
                    assert_eq!(result, Ok(Wrote::Stored));
                }
                assert_eq!(storage.read(PREV).unwrap(), was, "{with_head}");
            }
        }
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
        // Nor does one that is gone.
        storage.delete(AUTO).unwrap();
        assert!(exists(&storage));
        assert!(load(&storage, &content, None).unwrap().from_prev);
    }

    #[test]
    fn a_damaged_packed_save_falls_back_and_is_kept_as_it_was() {
        let content = fixtures::tiny();
        let mut s = session();
        let mut good = MemoryStorage::new();
        for _ in 0..2 {
            s.frame(60, None);
            write(&mut good, &s.prepare_save(None)).unwrap();
        }
        let packed = good.read(AUTO).unwrap().unwrap();
        assert!(packed.len() < s.save_text(None).len());
        let middle = packed.len() / 2;
        let mut flipped = packed.clone().into_bytes();
        flipped[middle] ^= 1;
        let flipped = String::from_utf8(flipped).unwrap();
        for damaged in [&packed[..middle], &flipped, "", "packed1:"] {
            let mut storage = good.clone();
            storage.write(AUTO, damaged).unwrap();
            let loaded = load(&storage, &content, None).unwrap();
            assert!(loaded.from_prev);
            assert_eq!(loaded.session.sim.world.now.0, 60);
            let mut s = loaded.session;
            write(&mut storage, &s.prepare_save(None)).unwrap();
            assert_eq!(storage.read(KEPT).unwrap().as_deref(), Some(damaged));
            assert_eq!(storage.read(PREV).unwrap(), good.read(PREV).unwrap());
            // Nor does a file like it come in.
            assert!(matches!(
                import(&mut storage, &content, damaged, None),
                Err(ImportError::Save(SaveError::Unreadable(_)))
            ));
        }
    }

    #[test]
    fn a_plain_save_of_every_older_version_opens_and_is_packed_from_then_on() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../rules/tests/saves");
        let mut files = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "ron") {
                continue;
            }
            files += 1;
            let plain = std::fs::read_to_string(&path).unwrap();
            let mut storage = MemoryStorage::new();
            storage.write(AUTO, &plain).unwrap();
            let loaded = load(&storage, &fixtures::tiny(), None);
            let mut s = loaded.unwrap_or_else(|e| panic!("{path:?}: {e:?}")).session;
            write(&mut storage, &s.prepare_save(None)).unwrap();
            // The old one is the previous save, as it was.
            assert_eq!(storage.read(PREV).unwrap(), Some(plain));
            assert!(storage.read(AUTO).unwrap().unwrap().starts_with("packed1:"));
            let back = load(&storage, &fixtures::tiny(), None).unwrap();
            assert!(!back.from_prev);
            assert_eq!(back.session.sim.hash(), s.sim.hash());
        }
        assert!(files >= 17, "{files}");
    }

    #[test]
    fn a_later_way_to_pack_is_a_newer_save_and_is_kept() {
        // Whole, of a kind this build doesn't know.
        let later = "packed2:+H/yi%4]+2anything at all";
        let mut storage = MemoryStorage::new();
        write(&mut storage, &session().prepare_save(None)).unwrap();
        storage.write(AUTO, later).unwrap();
        assert!(matches!(
            load(&storage, &fixtures::tiny(), None),
            Err(LoadError::Save(SaveError::Newer { .. }))
        ));
        write(&mut storage, &session().prepare_save(None)).unwrap();
        assert_eq!(storage.read(KEPT).unwrap().as_deref(), Some(later));
    }

    #[test]
    fn a_stored_save_comes_in_packed_and_goes_out_plain() {
        let content = fixtures::tiny();
        let mut theirs = MemoryStorage::new();
        let mut s = Session::new_game(content.clone(), 99);
        write(&mut theirs, &s.prepare_save(None)).unwrap();
        let packed = theirs.read(AUTO).unwrap().unwrap();
        let mut storage = MemoryStorage::new();
        let (session, _) = import(&mut storage, &content, &packed, None).unwrap();
        assert_eq!(session.sim.hash(), s.sim.hash());
        assert!(session.save_text(None).starts_with('('));
    }

    #[test]
    fn a_save_with_no_head_or_only_its_previous_is_still_one() {
        let mut storage = MemoryStorage::new();
        let content = fixtures::tiny();
        assert!(!exists(&storage));
        let mut s = session();
        write(&mut storage, &s.prepare_save(None)).unwrap();
        let text = storage.read(AUTO).unwrap().unwrap();
        let mut bare = MemoryStorage::new();
        bare.write(AUTO, &text).unwrap();
        assert!(exists(&bare) && head(&bare).is_none());
        let mut prev = MemoryStorage::new();
        prev.write(PREV, &text).unwrap();
        assert!(exists(&prev));
        let loaded = load(&prev, &content, None).unwrap();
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
        assert_eq!(text_of(&storage, PREV), Some(old.prepare_save(None).text));
        let loaded = load(&storage, &content, None).unwrap();
        assert_eq!(loaded.session.sim.hash(), picked.sim.hash());
    }

    #[test]
    fn a_head_that_does_not_read_is_no_head_but_hides_no_save() {
        let mut storage = MemoryStorage::new();
        assert_eq!(head(&storage), None);
        assert!(!exists(&storage));
        storage.write(HEAD, "garbage").unwrap();
        assert_eq!(head(&storage), None);
        storage.write(AUTO, &session().save_text(None)).unwrap();
        assert!(exists(&storage));
        // One from before a field was added reads.
        storage.write(HEAD, "(played_steps:60)").unwrap();
        assert_eq!(head(&storage).map(|h| h.played_steps), Some(60));
    }
}
