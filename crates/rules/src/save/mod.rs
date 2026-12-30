//! The save format (`docs/architecture.md` §12; ADR-0007): a string-keyed
//! RON envelope around the world, with migrations. Storage, autosave and
//! the wall clock are the game's (ticket 0402): the rules turn a `Sim`
//! into text and text back into a `Sim`, and read no file and no clock.
//!
//! - [`to_text`] writes a [`SaveFile`] as compact RON: the version, the
//!   engine's `Made` stamp, the game's wall times (never in the world,
//!   never hashed), a hash of the saved world, the world as a
//!   [`WorldDto`] of string ids, and the orphans.
//! - [`from_text`] reads the version alone first (`SaveHeader`): a newer
//!   save is refused untouched, an older one is moved up by
//!   [`migrate`] as a `ron::Value`; then the DTO becomes a `World` on
//!   this content, renamed ids mapped, unknown rows kept as orphans (and
//!   written back by the next save), work that can't resume stopped.
//!
//! **The hash** is the engine's `state_hash` of the saved [`WorldDto`],
//! not of the `World`: a world's dense ids move whenever content adds a
//! row, which would mark every save edited after a content change, while
//! the DTO is what the text holds. A save of the current version whose
//! DTO doesn't hash to it was edited (it still loads). A save of another
//! version, or of another build, has the hash of its own shape, so it isn't
//! checked: a player who updates is never marked for it. Only the storage's
//! head keeps the mark; no rule reads it.
//!
//! **Version 1 is not frozen** until the first playtest build Nick keeps
//! (ticket 0006): until then a saved shape may change without a
//! migration, and the golden fixtures in `tests/saves/` change with it.

pub mod dto;
pub mod migrate;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ron::Value;
use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};
use shuyi_core::hash::state_hash;
use shuyi_core::made::Made;
use shuyi_core::save::{SaveFormat, SaveHeader};

pub use dto::{Loader, SavePart, WorldDto};
pub use migrate::migrate;

use crate::content::Content;
use crate::sim::Sim;
use crate::state::World;
use crate::units::Coins;

/// The save format's version: it rises when a saved shape or meaning
/// changes, including `ORDER` and the draw counts. A new field with
/// `#[serde(default)]` that means "nothing yet" does not raise it.
///
/// Version 2 is version 1 with more in it: builds of version 1 would drop
/// what they don't know, so they are to refuse it. Version 3 (ticket 0719) has all
/// money at a hundredth of what it was.
pub const SAVE_VERSION: u32 = 3;

/// A save, as its text holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFile {
    /// The version that wrote it.
    pub version: u32,
    /// What wrote it: the engine, the game's build and its content's
    /// fingerprint. Recorded, not enforced.
    pub made: Made,
    /// The wall time it was written, from the game's clock (ms since the
    /// Unix epoch).
    pub saved_at_ms: u64,
    /// The newest wall time the world has been credited to (0: `saved_at_ms`).
    pub newest_wall_ms: u64,
    /// `state_hash` of `world` when written: a mismatch marks it edited.
    pub hash: u64,
    /// The world, every dense id as its string id.
    pub world: WorldDto,
    /// Rows this content didn't know, by key (`"kind:id"`), each the RON
    /// of its DTO: kept, so a content rollback restores them.
    #[serde(default)]
    pub orphans: BTreeMap<String, String>,
    /// What the player was told is open, and what of it they looked at: the
    /// game's own words too.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub opened: String,
    /// Where the game's guide stood: the game's own words, which the rules
    /// don't read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guide: String,
}

impl SaveFormat for SaveFile {
    const NAME: &'static str = "SaveFile";
    const VERSION: u32 = SAVE_VERSION;
}

impl SaveFile {
    /// The save of `sim`, stamped `made`, with the game's `meta`.
    #[must_use]
    pub fn of(sim: &Sim, made: &Made, meta: &SaveMeta) -> SaveFile {
        let world = sim.world.to_dto(&sim.content);
        SaveFile {
            version: SAVE_VERSION,
            made: made.clone(),
            saved_at_ms: meta.saved_at_ms,
            newest_wall_ms: meta.newest_wall_ms,
            hash: hash_of(&world),
            world,
            orphans: meta.orphans.clone(),
            opened: meta.opened.clone(),
            guide: meta.guide.clone(),
        }
    }

    /// Compact RON. A text of a million characters is written as it is, not one
    /// character at a time as `ron::to_string` escapes it: five times as fast
    /// (ADR-0021). One with a quote in it is a raw one, `r#"…"#`.
    #[must_use]
    pub fn to_text(&self) -> String {
        let compact = PrettyConfig::new().new_line("").indentor("").separator("");
        // A save is plain data: RON writes every value of it.
        ron::ser::to_string_pretty(self, compact.escape_strings(false)).unwrap_or_default()
    }

    /// Reads `text`: its version first, a newer one refused, an older one
    /// migrated. Says the save at this build's version, and whether it
    /// was migrated.
    pub fn read(text: &str) -> Result<(SaveFile, bool), SaveError> {
        let header: SaveHeader<SaveFile> = ron::from_str(text).map_err(|e| unreadable(&e))?;
        let version = header.version;
        if version > SAVE_VERSION {
            return Err(SaveError::Newer { version });
        }
        if version == SAVE_VERSION {
            let file = ron::from_str(text).map_err(|e| unreadable(&e))?;
            return Ok((file, false));
        }
        let value: Value = ron::from_str(text).map_err(|e| unreadable(&e))?;
        let mut file: SaveFile = migrate(version, value)?
            .into_rust()
            .map_err(|e| SaveError::Unreadable(e.to_string()))?;
        file.version = SAVE_VERSION;
        Ok((file, true))
    }

    /// Whether a later build of the game than `now` wrote it, by the version
    /// their stamps end with (`com.example.game 1.4.0`). Such a save may hold
    /// what `now` doesn't know and would drop: it is refused like one of a
    /// later format.
    #[must_use]
    pub fn later_than(&self, now: &Made) -> bool {
        let version = |made: &Made| {
            let (_, last) = made.game.rsplit_once(' ')?;
            let parts = last.split(['.', '-', '+']).take(3);
            parts
                .map(|n| n.parse::<u32>().ok())
                .collect::<Option<Vec<_>>>()
        };
        version(&self.made)
            .zip(version(now))
            .is_some_and(|(save, now)| save > now)
    }

    /// Whether the world isn't the one the hash was written for.
    #[must_use]
    pub fn edited(&self) -> bool {
        hash_of(&self.world) != self.hash
    }
}

/// The hash of a saved world.
fn hash_of(world: &WorldDto) -> u64 {
    // A DTO is plain data: its `Serialize` never refuses.
    state_hash(world).unwrap_or_default().0
}

/// A RON error, as `Unreadable`.
fn unreadable(e: &ron::error::SpannedError) -> SaveError {
    SaveError::Unreadable(e.to_string())
}

/// What the game keeps beside a loaded `Sim` and hands back to the next
/// save: the wall times, the orphans and where its guide stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveMeta {
    /// The wall time of the save (ms since the Unix epoch).
    pub saved_at_ms: u64,
    /// The newest wall time the world has been credited to.
    pub newest_wall_ms: u64,
    /// Rows this content doesn't know, written back by the next save.
    pub orphans: BTreeMap<String, String>,
    /// What was told of as open, in the game's own words.
    pub opened: String,
    /// Where the game's guide stands, in the game's own words.
    pub guide: String,
}

/// What a load changed, for the game to tell the player.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadNotes {
    /// The keys of the orphans kept (`"stack:log_ash:common:0"`).
    pub orphaned: Vec<String>,
    /// Skills this build has no more, with what was learned in each: its old
    /// id, and the skill it is part of now.
    pub joined: Vec<(String, String)>,
    /// The old ids of skills that were cut with something learned in them, the first
    /// time a save that has them is loaded.
    pub cut: Vec<String>,
    /// Items this build has no more, which were paid for: the old id, how
    /// many, and the coins.
    pub gone: Vec<(String, u64, Coins)>,
    /// What was paid back for lessons in skills that are one now.
    pub lessons: Coins,
    /// Old ids mapped to new ones by the content's renames.
    pub renamed: Vec<(String, String)>,
    /// The saved world doesn't match its hash: the text was edited.
    pub edited: bool,
    /// The activity couldn't resume (its action, target or step is gone)
    /// and the character is idle.
    pub stopped: bool,
}

/// Why a save can't be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// A later build wrote it: refused, and the text left as it is.
    Newer {
        /// Its version.
        version: u32,
    },
    /// Older than any version this build migrates from.
    TooOld {
        /// Its version.
        version: u32,
    },
    /// Not a save, or damaged: what the parser said.
    Unreadable(String),
}

/// The save text of `sim`: compact RON, stamped `made`, with the game's
/// `meta` (wall times, orphans to write back).
#[must_use]
pub fn to_text(sim: &Sim, made: &Made, meta: &SaveMeta) -> String {
    SaveFile::of(sim, made, meta).to_text()
}

/// The `Sim` of save `text` on `content`, the save's meta (to hand back
/// to the next save), and what the load changed.
/// `edited` when the text doesn't hash right, whichever build wrote it: the
/// game asks [`from_text_made`], which knows its own saves.
pub fn from_text(
    content: Arc<Content>,
    text: &str,
) -> Result<(Sim, SaveMeta, LoadNotes), SaveError> {
    from_text_made(content, text, None)
}

/// [`from_text`] for the build `made`: a save another build wrote is never
/// marked edited, as its saved shape may be another, and one a later build
/// wrote is refused ([`SaveFile::later_than`]).
pub fn from_text_made(
    content: Arc<Content>,
    text: &str,
    made: Option<&Made>,
) -> Result<(Sim, SaveMeta, LoadNotes), SaveError> {
    let (mut file, migrated) = SaveFile::read(text)?;
    if made.is_some_and(|made| file.later_than(made)) {
        let version = file.version;
        return Err(SaveError::Newer { version });
    }
    let ours = made.is_none_or(|made| *made == file.made);
    let edited = !migrated && ours && file.edited();
    // What an earlier load kept aside of a skill that was cut was told of then.
    let aside: BTreeSet<String> = file.orphans.keys().cloned().collect();
    let kept = file.world.adopt(std::mem::take(&mut file.orphans));
    let mut load = Loader::new(&content);
    load.orphans = kept;
    load.notes.edited = edited;
    let mut world = World::from_dto(file.world, &mut load);
    if migrated {
        // The bank opened smaller in the first demos.
        let slots = content.tuning.start.bank_slots;
        world.bank.slots = world.bank.slots.max(slots);
    }
    let Loader {
        mut notes, orphans, ..
    } = load;
    notes.orphaned = orphans.keys().cloned().collect();
    let told = |id: &String| aside.contains(&format!("skill:{id}"));
    notes.cut.retain(|id| !told(id));
    let meta = SaveMeta {
        saved_at_ms: file.saved_at_ms,
        newest_wall_ms: file.newest_wall_ms,
        orphans,
        opened: file.opened,
        guide: file.guide,
    };
    Ok((Sim { content, world }, meta, notes))
}
