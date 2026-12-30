//! Which tune plays (`docs/design/sound.md`, *The music*): each [`Mood`] has a
//! pool of `files/audio.ron`, gone through in order. A tune goes round for its
//! turn and gives way to its pool's next with no silence between them, as
//! `files/tunes.ron` says ([`Tunes`]). The music follows the page once the
//! player has stayed on it ([`settles`]).
//!
//! The engine doesn't say that a tune failed to load: it warns in the log, and
//! [`Ctx::music_clock`] never names the tune. So one that isn't heard in time
//! is left for the next, with the old one, if any, going on until that sounds.
//! It may only be slow (a web page's first tune, or a browser that waits for a
//! click), so it is never left for good: once none of a pool sounds, the last
//! one asked for may still come, and another is tried every [`REST_TICKS`].

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use shuyi::prelude::{Ctx, GameData};
use shuyi::ui::audio::MusicSwitch;

use super::{Mood, settles};
use crate::Data;

/// A tune plays whole times round until at least this long, then gives way to
/// its pool's next.
pub const TURN_MS: u32 = 210_000;
/// A tune shorter than this goes round [`MOST_ROUNDS`] times at most.
const SHORT_MS: u32 = 60_000;
/// The most a short tune goes round in a turn.
const MOST_ROUNDS: u64 = 3;
/// How long a tune may take to sound while the old one goes on: two and a half
/// seconds, before the engine lets go of the old one after three.
pub const PATIENCE_TICKS: u64 = 150;
/// How long when nothing else sounds: fifteen seconds, for a slow connection.
pub const SILENT_PATIENCE_TICKS: u64 = 15 * 60;
/// How long until another is tried after none of a pool sounded: half a minute.
pub const REST_TICKS: u64 = 30 * 60;
/// The most of one frame that counts as waiting: a load can't end while the
/// game's window stands still.
const MOST_WAITED: u64 = 10;
/// How long a tune that wasn't heard is passed over for the others: ten
/// minutes.
const PASSED_OVER_TICKS: u64 = 10 * 60 * 60;

/// How tunes give way to each other: `files/tunes.ron`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tunes {
    /// How long a tune goes out as the next of its mood comes in.
    pub out_ms: u32,
    /// How long that one comes in, from the same moment.
    pub in_ms: u32,
    /// The tunes with a quiet ending, each with how long it is.
    pub quiet_ends_ms: BTreeMap<String, u32>,
    /// How much earlier than it must the next of those is started.
    pub spare_ms: u32,
}

impl Tunes {
    /// The file, in the game's files.
    // check-text: not player text, a file's name
    pub const FILE: &str = "tunes.ron";

    /// The file's, from `data`'s files.
    pub fn of(data: &Data) -> Tunes {
        // The game's tests read the file, so a build that ships has no problem
        // in it.
        let source = data.bundle.file(Self::FILE).unwrap_or_default();
        ron::from_str(&source).unwrap_or_default()
    }

    /// How long before the end of `cue` the next starts.
    pub fn lead_ms(&self, cue: &str) -> u32 {
        let quiet = self.quiet_ends_ms.get(cue);
        quiet.map_or(self.out_ms, |quiet| {
            self.out_ms.max(quiet + self.in_ms + self.spare_ms)
        })
    }

    /// How long a turn of `cue` is, a tune `length_ms` long.
    pub fn turn_ms(&self, cue: &str, length_ms: u32) -> u64 {
        let length = u64::from(length_ms.max(1));
        let rounds = u64::from(TURN_MS).div_ceil(length);
        let rounds = if self.quiet_ends_ms.contains_key(cue) {
            1
        } else if length_ms < SHORT_MS {
            rounds.min(MOST_ROUNDS)
        } else {
            rounds
        };
        (length * rounds).saturating_sub(u64::from(self.lead_ms(cue)))
    }

    /// How a tune gives way to the next of its mood.
    const fn between(&self) -> MusicSwitch {
        MusicSwitch::crossfade(self.out_ms).with_in_ms(self.in_ms)
    }
}

/// The tune asked for last.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Playing {
    mood: Mood,
    cue: String,
    /// When its turn is over.
    until: u64,
    /// How long it has been waited for; none once it was heard, or given up on.
    waited: Option<u64>,
    /// How it takes the place of the one before: the manifest's way if none.
    switch: Option<MusicSwitch>,
    /// Whether it is another mood's, going on because none of this one's
    /// sounds: it needn't be at its end to give way.
    strange: bool,
}

/// Why another tune is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    /// The page's mood is another, or nothing was asked for yet.
    Page,
    /// The tune's turn is over.
    Turn,
    /// The tune asked for doesn't sound.
    Missed,
}

/// The music of a screen.
#[derive(Clone, Debug, Default)]
pub struct Music {
    /// Ticks since it began.
    now: u64,
    tunes: Option<Arc<Tunes>>,
    playing: Option<Playing>,
    /// The mood asked for now that isn't the one playing, since when.
    asked: Option<(Mood, u64)>,
    /// The next tune of each mood's pool, as [`Mood::ALL`].
    next: [usize; Mood::ALL.len()],
    /// The tunes that weren't heard, each with when that was last.
    missed: BTreeMap<String, u64>,
}

impl Music {
    /// `ticks` more have passed, on a page of `mood`.
    pub fn frame(&mut self, ctx: &mut Ctx<Data>, ticks: u32, mood: Mood) {
        self.now += u64::from(ticks);
        let read = || Arc::new(Tunes::of(&ctx.game));
        let tunes = Arc::clone(self.tunes.get_or_insert_with(read));
        match self.due(ctx, &tunes, ticks, mood) {
            None => {}
            Some(Due::Missed) => self.give_up(ctx, &tunes),
            Some(due) => {
                self.asked = None;
                let cue = self.sounding(ctx, mood);
                let switch = (due == Due::Turn).then(|| tunes.between());
                let cue = cue.or_else(|| self.choose(ctx, mood, false));
                if let Some(cue) = cue.or_else(|| self.choose(ctx, mood, true)) {
                    self.start(ctx, &tunes, mood, cue, switch);
                }
            }
        }
    }

    /// Whether it is time for another tune.
    fn due(&mut self, ctx: &Ctx<Data>, tunes: &Tunes, ticks: u32, mood: Mood) -> Option<Due> {
        let now = self.now;
        let Some(playing) = &mut self.playing else {
            return Some(Due::Page);
        };
        let clock = ctx.music_clock.as_ref();
        let own = clock.filter(|clock| clock.cue == playing.cue);
        if own.is_some() && playing.waited.take().is_some() {
            self.missed.remove(&playing.cue);
        }
        if let Some(waited) = &mut playing.waited {
            *waited += u64::from(ticks).min(MOST_WAITED);
            let patience = if clock.is_some() {
                PATIENCE_TICKS
            } else {
                SILENT_PATIENCE_TICKS
            };
            if *waited >= patience {
                return Some(Due::Missed);
            }
        }
        if playing.mood == mood {
            self.asked = None;
            let over = match own.filter(|_| !playing.strange) {
                // Where the tune really is: it may have loaded late, or gone
                // on while the game's window stood still.
                Some(clock) => {
                    let secs = |secs| Duration::try_from_secs_f32(secs).unwrap_or_default();
                    let length = secs(clock.length);
                    let lead = Duration::from_millis(tunes.lead_ms(&playing.cue).into());
                    let last = now + length.as_secs() * 30 >= playing.until;
                    last && secs(clock.position) + lead >= length
                }
                None => now >= playing.until,
            };
            return over.then_some(Due::Turn);
        }
        let since = match self.asked {
            Some((asked, since)) if asked == mood => since,
            _ => now,
        };
        self.asked = Some((mood, since));
        (now - since >= settles(playing.mood, mood)).then_some(Due::Page)
    }

    /// The tune of `mood` that sounds already as a screen's music begins: the
    /// title's, or the world's as the title comes back.
    fn sounding(&mut self, ctx: &Ctx<Data>, mood: Mood) -> Option<String> {
        if self.playing.is_some() {
            return None;
        }
        let cue = &ctx.music_clock.as_ref()?.cue;
        let pool = ctx.game.audio_manifest().pools.get(mood.pool())?;
        let at = pool.iter().position(|one| one == cue)?;
        *self.turn_of(mood)? = at + 1;
        Some(cue.clone())
    }

    /// Whose turn it is in `mood`'s pool.
    fn turn_of(&mut self, mood: Mood) -> Option<&mut usize> {
        let at = Mood::ALL.iter().position(|one| *one == mood)?;
        self.next.get_mut(at)
    }

    /// The next tune of `mood`'s pool but the one that sounds, and but for those
    /// that weren't heard lately unless `any` will do.
    fn choose(&mut self, ctx: &Ctx<Data>, mood: Mood, any: bool) -> Option<String> {
        let pool = ctx.game.audio_manifest().pools.get(mood.pool())?;
        let on = ctx.music_clock.as_ref().map(|clock| &clock.cue);
        for _ in pool {
            let turn = self.turn_of(mood)?;
            let cue = pool.get(*turn % pool.len())?;
            *turn = turn.wrapping_add(1);
            let missed = self.missed.get(cue);
            let lately = missed.is_some_and(|at| self.now - at < PASSED_OVER_TICKS);
            if Some(cue) != on && (any || !lately) {
                return Some(cue.clone());
            }
        }
        None
    }

    /// Asks for `cue`, which takes the place of the one playing by `switch`.
    fn start(
        &mut self,
        ctx: &mut Ctx<Data>,
        tunes: &Tunes,
        mood: Mood,
        cue: String,
        switch: Option<MusicSwitch>,
    ) {
        match switch {
            Some(switch) => ctx.audio.play_music_with(&cue, switch),
            None => ctx.audio.play_music(&cue),
        }
        let known = ctx.game.audio_manifest().music.get(&cue);
        let length = known.map_or(TURN_MS, |m| m.length_ms);
        self.playing = Some(Playing {
            mood,
            until: self.now + ticks(tunes.turn_ms(&cue, length)),
            cue,
            waited: Some(0),
            switch,
            strange: false,
        });
    }

    /// The tune asked for doesn't sound: the old one comes back, if it still
    /// does, and gives way to the next instead. Once the whole pool was tried
    /// it rests: the old one goes on, or the last one asked for may still come.
    fn give_up(&mut self, ctx: &mut Ctx<Data>, tunes: &Tunes) {
        let Some(playing) = self.playing.clone() else {
            return;
        };
        let Playing {
            mood, cue, switch, ..
        } = playing;
        self.missed.insert(cue, self.now);
        let old = ctx.music_clock.as_ref().map(|clock| clock.cue.clone());
        if let Some(old) = &old {
            // The engine holds the old one while the new one is waited for,
            // and would cut it off for a third: so the new one goes first.
            let back = MusicSwitch::crossfade(0).with_in_ms(tunes.in_ms);
            ctx.audio.play_music_with(old, back);
        }
        if let Some(cue) = self.choose(ctx, mood, false) {
            self.start(ctx, tunes, mood, cue, switch);
        } else if let Some(playing) = &mut self.playing {
            let pool = ctx.game.audio_manifest().pools.get(mood.pool());
            let own = |cue| pool.is_some_and(|pool| pool.contains(cue));
            playing.strange = old.as_ref().is_some_and(|old| !own(old));
            playing.cue = old.unwrap_or_else(|| playing.cue.clone());
            playing.waited = None;
            playing.until = self.now + REST_TICKS;
        }
    }
}

/// `ms` in ticks.
const fn ticks(ms: u64) -> u64 {
    ms * 60 / 1_000
}
