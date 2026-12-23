//! What the game sounds like (`docs/design/sound.md`): which cues of
//! `files/audio.ron` a click, the world's events and the page play, and
//! when.
//!
//! The shell keeps a [`Sounds`]. A sound is asked for with
//! [`Sounds::say`] as a [`Phrase`], a few cues a few ticks apart (two bites
//! of the hatchet, the four bells of a level), and played by
//! [`Sounds::frame`], which also keeps the music: a page has a [`Mood`],
//! a mood a pool of tracks. The music follows the page once the player has
//! stayed on it ([`SETTLE_TICKS`]), so a look at the bank doesn't cut a
//! tune, and a track gives way to its pool's next after a few times round
//! ([`TURN_MS`]).
//!
//! Like toasts it is a look, never a rule: it counts the frames' ticks and
//! reads the world's events, and the world knows nothing of it. How loud,
//! which file and how often at most are the manifest's.

use rules::combat::{CombatEvent, FightCmd};
use rules::content::kinds::action::ActionKind;
use rules::event::Event;
use rules::state::{Activity, Rarity};
use rules::{Command, Sim, improve};
use shuyi::prelude::{Ctx, GameData};
use shuyi::ui::audio::groups::{MASTER, MUSIC, SFX};
use shuyi::ui::frame::Hit;

use crate::Data;
use crate::pages::settings;
use crate::shell::intent::Intent;
use crate::shell::modal::hit;
use crate::skin::widget;
use crate::view::PageView;
use crate::view::work::Motion;

/// The sound group of work's own sounds, in `files/audio.ron`.
// check-text: not player text, a sound group's id
pub const WORK: &str = "work";

/// Cues, each some ticks after the phrase began.
pub type Phrase = &'static [(u64, &'static str)];

/// The cues of `files/audio.ron`, as the phrases the game plays.
// check-text: not player text, sound cues' ids
pub mod phrase {
    use super::Phrase;

    /// A click on something that does something.
    pub const CLICK: Phrase = &[(0, "ui_select")];
    /// A page, a tab or a group opened.
    pub const PAGE: Phrase = &[(0, "ui_page"), (0, "ui_select")];
    /// Something closed.
    pub const CLOSE: Phrase = &[(0, "ui_cancel")];
    /// It can't be done.
    pub const DENIED: Phrase = &[(0, "ui_denied")];
    /// Work starts: flint, and the lamp's warm note.
    pub const START: Phrase = &[(2, "start_flint"), (6, "start")];
    /// Work stops.
    pub const STOP: Phrase = &[(2, "stop")];
    /// Felling.
    pub const CHOP: Phrase = &[(0, "chop"), (17, "chop")];
    /// Mining.
    pub const PICK: Phrase = &[(0, "pick"), (24, "pick")];
    /// Digging.
    pub const DIG: Phrase = &[(0, "dig"), (26, "dig")];
    /// A hand among leaves.
    pub const RUSTLE: Phrase = &[(0, "rustle"), (14, "rustle")];
    /// Something out of the water.
    pub const SPLASH: Phrase = &[(0, "splash")];
    /// A pan or a pot.
    pub const PAN: Phrase = &[(0, "pan")];
    /// Dough and other soft work.
    pub const DOUGH: Phrase = &[(0, "dough"), (18, "dough")];
    /// The quern.
    pub const GRIND: Phrase = &[(0, "grind"), (26, "grind")];
    /// Sawing.
    pub const SAW: Phrase = &[(0, "saw"), (15, "saw"), (30, "saw")];
    /// Carving.
    pub const CARVE: Phrase = &[(0, "carve"), (11, "carve")];
    /// Smithing, and every work of a hammer.
    pub const ANVIL: Phrase = &[(0, "anvil"), (19, "anvil")];
    /// The fire blown up round what lies in it.
    pub const HEAT: Phrase = &[(0, "bellows"), (30, "bellows")];
    /// Filing.
    pub const FILE: Phrase = &[(0, "file"), (16, "file"), (32, "file")];
    /// Something hot goes into the tub.
    pub const QUENCH: Phrase = &[(0, "splash"), (4, "hiss")];
    /// Rubbing with a cloth.
    pub const RUB: Phrase = &[(0, "rub"), (15, "rub"), (30, "rub")];
    /// A pass over a thing is done: it is better.
    pub const BETTER: Phrase = &[(10, "glint")];
    /// Any other craft.
    pub const CRAFT: Phrase = &[(0, "knock")];
    /// An attempt failed.
    pub const BOTCHED: Phrase = &[(0, "botched")];
    /// A whole level.
    pub const LEVEL: Phrase = &[
        (0, "bell_low"),
        (8, "bell_mid"),
        (16, "bell_high"),
        (28, "bell_top"),
    ];
    /// A rare find.
    pub const RARE: Phrase = &[(0, "glint"), (12, "glint")];
    /// Money came or went.
    pub const COIN: Phrase = &[(0, "coin"), (5, "coin")];
    /// Spoils of a fight.
    pub const LOOT: Phrase = &[(16, "loot"), (20, "loot_note")];
    /// Your blow lands.
    pub const HIT: Phrase = &[(0, "hit")];
    /// Your blow lands well.
    pub const CRIT: Phrase = &[(0, "hit"), (0, "crit")];
    /// A blow, yours or the foe's, misses.
    pub const MISS: Phrase = &[(0, "swish")];
    /// Your shield takes the foe's blow.
    pub const BLOCK: Phrase = &[(0, "block")];
    /// The foe's blow lands.
    pub const HURT: Phrase = &[(0, "hurt")];
    /// The foe falls.
    pub const FELLED: Phrase = &[(4, "felled")];
    /// You fall.
    pub const DIED: Phrase = &[(6, "died")];

    /// Every phrase.
    pub const ALL: [Phrase; 35] = [
        HEAT, FILE, QUENCH, RUB, BETTER, DIG, RUSTLE, SPLASH, PAN, DOUGH, GRIND, CLICK, PAGE,
        CLOSE, DENIED, START, STOP, CHOP, PICK, SAW, CARVE, ANVIL, CRAFT, BOTCHED, LEVEL, RARE,
        COIN, LOOT, HIT, CRIT, MISS, BLOCK, HURT, FELLED, DIED,
    ];
}

/// How long the page's mood must hold before the music follows it: a
/// second and a half.
pub const SETTLE_TICKS: u64 = 90;
/// A track plays whole times round until at least this long, then gives
/// way to its pool's next.
pub const TURN_MS: u32 = 210_000;
/// The most cues waiting: a flood (a long frame's events) drops the rest.
const MOST_WAITING: usize = 24;

/// What a page's music is like: a pool of `files/audio.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// The bank, the shop, the sheets, the log, the settings, the title.
    Home,
    /// A page where something is made or gathered.
    Work,
    /// The combat page.
    Fight,
}

impl Mood {
    /// Every mood.
    pub const ALL: [Mood; 3] = [Mood::Home, Mood::Work, Mood::Fight];

    /// Its pool of tracks.
    // check-text: not player text, the manifest's pools
    pub const fn pool(self) -> &'static str {
        match self {
            Mood::Home => "home",
            Mood::Work => "work",
            Mood::Fight => "fight",
        }
    }

    /// The mood of `page`.
    pub const fn of(page: &PageView) -> Mood {
        match page {
            PageView::Combat(_) => Mood::Fight,
            PageView::Cards(_)
            | PageView::Workbench(_)
            | PageView::Upgrade(_)
            | PageView::Plots(_)
            | PageView::Pens(_)
            | PageView::Kitchen(_) => Mood::Work,
            _ => Mood::Home,
        }
    }
}

/// The track playing for the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Playing {
    mood: Mood,
    /// When it gives way to its pool's next.
    until: u64,
}

/// The shell's sounds.
#[derive(Clone, Debug, Default)]
pub struct Sounds {
    /// Ticks since the shell opened.
    now: u64,
    /// Cues to play, each at its tick.
    waiting: Vec<(u64, &'static str)>,
    playing: Option<Playing>,
    /// The mood asked for now that isn't the one playing, since when.
    asked: Option<(Mood, u64)>,
    /// The next track of each mood's pool, as [`Mood::ALL`].
    next: [usize; Mood::ALL.len()],
}

impl Sounds {
    /// Plays `phrase` from now on.
    pub fn say(&mut self, phrase: Phrase) {
        let room = MOST_WAITING.saturating_sub(self.waiting.len());
        let cues = phrase.iter().take(room);
        let now = self.now;
        self.waiting
            .extend(cues.map(|&(after, cue)| (now + after, cue)));
    }

    /// The sound of a click on `on`, which asked for `intents`.
    pub fn click(&mut self, on: Hit, intents: &[Intent]) {
        // A volume's bar changed as the press went down, or not at all.
        let bar = on.widget == widget::BUTTON && settings::part_of(on.item).is_some();
        let quiet = match on.widget {
            widget::SCROLL => true,
            widget::MODAL => on.item == hit::BOX,
            _ => bar && intents.is_empty(),
        };
        if quiet {
            return;
        }
        let loudness = |i: &Intent| matches!(i, Intent::Volume(..) | Intent::Mute(_));
        let paged = |i: &Intent| matches!(i, Intent::Open(_) | Intent::Tab(_) | Intent::Fold(_));
        if intents.iter().any(loudness) {
            // What a volume sounds like is heard instead ([`sample`]).
        } else if matches!(intents, [Intent::Close]) {
            self.say(phrase::CLOSE);
        } else if intents.iter().any(paged) {
            self.say(phrase::PAGE);
        } else {
            self.say(phrase::CLICK);
        }
    }

    /// The sound of `command`, which the world has just carried out.
    pub fn ran(&mut self, command: &Command) {
        match command {
            Command::Start { .. } | Command::Fight(FightCmd::Engage { .. }) => {
                self.say(phrase::START);
            }
            Command::Stop | Command::Fight(FightCmd::Flee) => self.say(phrase::STOP),
            _ => {}
        }
    }

    /// The sounds of `events`, each kind once however many there are.
    pub fn events(&mut self, sim: &Sim, events: &[Event]) {
        let step = step_done(sim, events);
        let mut said: Vec<Phrase> = Vec::new();
        for phrase in events.iter().filter_map(|e| of_event(sim, step, e)) {
            if !said.contains(&phrase) {
                said.push(phrase);
            }
        }
        // A kill's spoils come in with it.
        let got = |e: &Event| matches!(e, Event::Got { .. } | Event::Made { .. });
        if said.contains(&phrase::FELLED) && events.iter().any(got) {
            said.push(phrase::LOOT);
        }
        for phrase in said {
            self.say(phrase);
        }
    }

    /// `ticks` more have passed, on a page of `mood`: plays what is due and
    /// keeps the music.
    pub fn frame(&mut self, ctx: &mut Ctx<Data>, ticks: u32, mood: Mood) {
        self.now += u64::from(ticks);
        let now = self.now;
        self.waiting.retain(|&(at, cue)| {
            if at <= now {
                ctx.audio.play_sound(cue);
            }
            at > now
        });
        if let Some(track) = self.track(ctx, mood) {
            ctx.audio.play_music(&track);
        }
    }

    /// The track to change to now, if it is time to.
    fn track(&mut self, ctx: &Ctx<Data>, mood: Mood) -> Option<String> {
        let now = self.now;
        if let Some(playing) = self.playing {
            if playing.mood == mood {
                self.asked = None;
                if now < playing.until {
                    return None;
                }
            } else {
                let since = match self.asked {
                    Some((asked, since)) if asked == mood => since,
                    _ => now,
                };
                self.asked = Some((mood, since));
                if now - since < SETTLE_TICKS {
                    return None;
                }
            }
        }
        self.asked = None;
        let manifest = ctx.game.audio_manifest();
        let pool = manifest.pools.get(mood.pool())?;
        let next = Mood::ALL.iter().position(|m| *m == mood)?;
        let turn = self.next.get_mut(next)?;
        let cue = pool.get(*turn % pool.len().max(1))?;
        *turn = turn.wrapping_add(1);
        let length = manifest.music.get(cue).map_or(TURN_MS, |m| m.length_ms);
        self.playing = Some(Playing {
            mood,
            until: now + turn_ticks(length, manifest.music_fade_in_ms),
        });
        Some(cue.clone())
    }
}

/// How long a track `length_ms` long plays, in ticks: whole times round,
/// less the `fade_ms` its next one comes in over.
fn turn_ticks(length_ms: u32, fade_ms: u32) -> u64 {
    let length = u64::from(length_ms.max(1));
    let round = u64::from(TURN_MS).div_ceil(length) * length;
    round.saturating_sub(u64::from(fade_ms)) * 60 / 1_000
}

/// Plays the title's music: the home's first track, which the shell's home
/// pages go on with.
pub fn title(ctx: &mut Ctx<Data>) {
    let pools = &ctx.game.audio_manifest().pools;
    if let Some(cue) = pools.get(Mood::Home.pool()).and_then(|p| p.first()) {
        ctx.audio.play_music(cue);
    }
}

/// What says how loud sound group `group` is, played as its volume moves:
/// nothing for the music, which is heard already.
pub fn sample(group: &str) -> Phrase {
    match group {
        MASTER | SFX => &phrase::COIN[..1],
        WORK => &phrase::CHOP[..1],
        MUSIC => &[],
        _ => phrase::CLICK,
    }
}

/// How the last step of the upgrade that `events` tell of moved, if they do:
/// bringing its thing back to its best, or the one before the step it is at
/// now.
fn step_done(sim: &Sim, events: &[Event]) -> Option<Motion> {
    let content = &sim.content;
    let ended = events.iter().find_map(|e| match e {
        Event::Improved { instance, .. } => Some(*instance),
        _ => None,
    });
    let on = match &sim.world.activity {
        Activity::Working(work) => work.target,
        _ => None,
    };
    let on = ended.or(on)?;
    let back = |e: &Event| matches!(e, Event::Restored { instance, .. } if *instance == on);
    if events.iter().any(back) {
        return Some(Motion::Fit);
    }
    let held = sim.world.bank.instances.get(&on)?;
    let action = improve::action_for(content, held.item)?;
    let profile = improve::profile(content, content.actions.get(action), held.item)?;
    let at = usize::from(held.pass.at);
    let step = match at {
        0 => profile.steps.last(),
        at => profile.steps.get(at - 1),
    };
    Some(Motion::of_step(&step?.id))
}

/// The sound of `event`, if it has one; an upgrade's by the `step` done.
fn of_event(sim: &Sim, step: Option<Motion>, event: &Event) -> Option<Phrase> {
    let content = &sim.content;
    Some(match event {
        Event::Completed { success: false, .. } => phrase::BOTCHED,
        Event::Completed { action, .. } => {
            let def = content.actions.get(*action);
            let step = step.filter(|_| def.kind == ActionKind::Improve);
            stroke(step.unwrap_or_else(|| Motion::of(content, def, true)))
        }
        Event::Improved { from, ql, .. } if ql > from => phrase::BETTER,
        Event::Whole { .. } | Event::Learned { .. } => phrase::LEVEL,
        Event::Rarity { tier, .. } if *tier != Rarity::Common => phrase::RARE,
        Event::Coins { .. } => phrase::COIN,
        Event::Stopped { .. } => phrase::STOP,
        Event::Combat(event) => match event {
            CombatEvent::Swung {
                hit: true, crit, ..
            } => {
                if *crit {
                    phrase::CRIT
                } else {
                    phrase::HIT
                }
            }
            CombatEvent::Struck { hit: true, .. } => phrase::HURT,
            CombatEvent::Struck { blocked: true, .. } => phrase::BLOCK,
            CombatEvent::Swung { .. } | CombatEvent::Struck { .. } => phrase::MISS,
            CombatEvent::Killed { .. } => phrase::FELLED,
            CombatEvent::Fled => phrase::STOP,
            CombatEvent::Died { .. } => phrase::DIED,
            CombatEvent::Spawned { .. } => return None,
        },
        _ => return None,
    })
}

/// The sound of work that moves like `motion`: what is seen is heard.
const fn stroke(motion: Motion) -> Phrase {
    match motion {
        Motion::Fell => phrase::CHOP,
        Motion::Mine => phrase::PICK,
        Motion::Pick => phrase::RUSTLE,
        Motion::Cut | Motion::Carve | Motion::Chop => phrase::CARVE,
        Motion::Dig | Motion::Grub => phrase::DIG,
        Motion::Rod | Motion::Spear | Motion::Trap | Motion::Scoop | Motion::Pour => phrase::SPLASH,
        Motion::Pan | Motion::Pot | Motion::Roast => phrase::PAN,
        Motion::Bake | Motion::Knead | Motion::Churn => phrase::DOUGH,
        Motion::Mill => phrase::GRIND,
        Motion::Saw => phrase::SAW,
        Motion::Nail | Motion::Forge | Motion::Smelt => phrase::ANVIL,
        Motion::Heat => phrase::HEAT,
        Motion::File => phrase::FILE,
        Motion::Quench => phrase::QUENCH,
        Motion::Rub => phrase::RUB,
        Motion::Fit | Motion::Swing => phrase::CRAFT,
    }
}
