//! What the game sounds like (`docs/design/sound.md`): which cues of
//! `files/audio.ron` a click, the world's events and the page play, and
//! when.
//!
//! The shell keeps a [`Sounds`]. A sound is asked for with
//! [`Sounds::say`] as a [`Phrase`], a few cues a few ticks apart (two bites
//! of the hatchet, the four bells of a level), and played by
//! [`Sounds::frame`], which also keeps the music: a page has a [`Mood`],
//! a mood a pool of tracks. The music follows the page once the player has
//! stayed on it ([`settles`]): between calm pages after [`CALM_TICKS`], so a
//! visit to the bank doesn't cut a tune, and into a fight's page or out of one
//! almost at once. A track gives way to its pool's next after a few times round
//! ([`TURN_MS`]) and a silence ([`QUIET_TICKS`]).
//!
//! What belongs to a place is heard on its pages ([`Mood::heard_on`]): a fight's
//! blows and its music on the fight's, whatever goes on elsewhere. News is heard
//! everywhere.
//!
//! Like toasts it is a look, never a rule: it counts the frames' ticks and
//! reads the world's events, and the world knows nothing of it. How loud,
//! which file and how often at most are the manifest's.

use rules::bank_cmd::BankCmd;
use rules::combat::{CombatEvent, FightCmd};
use rules::content::kinds::action::ActionKind;
use rules::draughts::DraughtEvent;
use rules::event::{Event, StopReason};
use rules::farm::FarmEvent;
use rules::grove::GroveEvent;
use rules::hunt::camps::{CampCmd, CampEvent};
use rules::hunt::uniques::BeastEvent;
use rules::projects::ProjectEvent;
use rules::state::{Activity, Rarity};
use rules::veins::VeinEvent;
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
/// The sound group of a fight's own sounds.
// check-text: not player text, a sound group's id
pub const FIGHT: &str = "fight";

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
    /// The player stops the work, or it did all that was asked.
    pub const STOP: Phrase = &[(2, "stop")];
    /// The work stops by itself: it needs the player.
    pub const HALTED: Phrase = &[(0, "halted"), (18, "halted")];
    /// Felling.
    pub const CHOP: Phrase = &[(0, "chop"), (17, "chop")];
    /// Mining.
    pub const PICK: Phrase = &[(0, "pick"), (24, "pick")];
    /// Rock breaks open on a vein: two hard blows, stone falling, a glint.
    pub const VEIN: Phrase = &[(0, "pick"), (8, "pick"), (14, "grind"), (24, "glint")];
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
    /// A pass over a thing is done: it is better. After the last stroke.
    pub const BETTER: Phrase = &[(44, "better")];
    /// Any other craft.
    pub const CRAFT: Phrase = &[(0, "knock")];
    /// An attempt failed.
    pub const BOTCHED: Phrase = &[(0, "botched")];
    /// A whole level: after the strokes that brought it, never on them.
    pub const LEVEL: Phrase = &[
        (24, "bell_low"),
        (32, "bell_mid"),
        (40, "bell_high"),
        (52, "bell_top"),
    ];
    /// The report of the time away opens.
    pub const BACK: Phrase = &[(4, "bell_low"), (12, "bell_high")];
    /// A rare find.
    pub const RARE: Phrase = &[(0, "glint"), (12, "glint")];
    /// A pet comes: the bells the other way about, and two glints.
    pub const PET: Phrase = &[
        (0, "bell_mid"),
        (10, "bell_top"),
        (24, "bell_high"),
        (30, "glint"),
        (42, "glint"),
    ];
    /// A Masterwork: the glints, and a low bell under them that stays.
    pub const MASTERWORK: Phrase = &[
        (0, "bell_low"),
        (4, "glint"),
        (16, "glint"),
        (28, "bell_high"),
    ];
    /// A Fabled thing: the bells going up through the glints.
    pub const FABLED: Phrase = &[
        (0, "bell_low"),
        (6, "glint"),
        (18, "bell_mid"),
        (24, "glint"),
        (36, "bell_high"),
        (42, "glint"),
        (54, "bell_top"),
    ];
    /// Money came or went.
    pub const COIN: Phrase = &[(0, "coin"), (5, "coin")];
    /// Spoils of a fight.
    pub const LOOT: Phrase = &[(16, "loot"), (20, "loot_note")];
    /// Your blow lands.
    pub const HIT: Phrase = &[(0, "hit")];
    /// Your arrow lands.
    pub const SHOT: Phrase = &[(0, "swish"), (6, "hit")];
    /// Your blow lands well.
    pub const CRIT: Phrase = &[(0, "hit"), (0, "crit")];
    /// Your blow misses.
    pub const MISS: Phrase = &[(0, "swish")];
    /// The foe's blow misses.
    pub const MISS_FOE: Phrase = &[(0, "swish_foe")];
    /// Your shield takes the foe's blow.
    pub const BLOCK: Phrase = &[(0, "block")];
    /// The foe's blow lands.
    pub const HURT: Phrase = &[(0, "hurt")];
    /// The foe falls.
    pub const FELLED: Phrase = &[(4, "felled")];
    /// A goblin camp is found.
    pub const CAMP_FOUND: Phrase = &[(0, "camp_found")];
    /// A brute's blow stuns you.
    pub const STUNNED: Phrase = &[(4, "stunned")];
    /// Its last defender fell.
    pub const CAMP_CLEARED: Phrase = &[(24, "camp_cleared"), (52, "bell_high")];
    /// A camp's chest is opened.
    pub const CHEST: Phrase = &[(0, "chest_open"), (14, "loot_note")];
    /// You fall.
    pub const DIED: Phrase = &[(6, "died")];
    /// A great beast turned up.
    pub const BEAST: Phrase = &[(0, "beast_came"), (40, "bell_low")];
    /// A draught is drunk.
    pub const DRINK: Phrase = &[(0, "draught"), (12, "draught"), (24, "draught")];

    /// Every phrase.
    pub const ALL: [Phrase; 48] = [
        STUNNED,
        CAMP_FOUND,
        CAMP_CLEARED,
        CHEST,
        HALTED,
        BACK,
        MISS_FOE,
        HEAT,
        FILE,
        QUENCH,
        RUB,
        BETTER,
        DIG,
        RUSTLE,
        SPLASH,
        PAN,
        DOUGH,
        GRIND,
        CLICK,
        PAGE,
        CLOSE,
        DENIED,
        START,
        STOP,
        CHOP,
        PICK,
        SAW,
        CARVE,
        ANVIL,
        CRAFT,
        BOTCHED,
        LEVEL,
        RARE,
        COIN,
        LOOT,
        HIT,
        SHOT,
        CRIT,
        MISS,
        BLOCK,
        HURT,
        FELLED,
        DIED,
        MASTERWORK,
        FABLED,
        PET,
        BEAST,
        DRINK,
    ];
}

/// How long a fight's page must be shown before its music starts: a second
/// and a half.
pub const SETTLE_TICKS: u64 = 90;
/// How long after a fight's page is left its music goes: half a second, so that
/// with its fade it is gone within two and a half.
pub const LEAVE_TICKS: u64 = 30;
/// How long another calm page's must before the music follows it: 20 seconds, so
/// a visit to the bank or the shop leaves the tune playing.
pub const CALM_TICKS: u64 = 20 * 60;
/// The silence after each track's turn: a minute.
pub const QUIET_TICKS: u64 = 60 * 60;
/// A track plays whole times round until at least this long, then gives
/// way to its pool's next.
pub const TURN_MS: u32 = 210_000;
/// A track shorter than this goes round [`MOST_ROUNDS`] times at most.
const SHORT_MS: u32 = 60_000;
/// The most a short track goes round in a turn.
const MOST_ROUNDS: u64 = 3;
/// How long after your blow the foe's is heard when both land in one step,
/// in ticks: a fifth of a second, so each is heard.
pub const ANSWER_TICKS: u64 = 12;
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

    /// Whether what is heard in a place of this mood is heard on a page of the
    /// mood `page`: a fight only on its own, and work not over a fight.
    pub const fn heard_on(self, page: Mood) -> bool {
        match self {
            Mood::Home => true,
            Mood::Work => !matches!(page, Mood::Fight),
            Mood::Fight => matches!(page, Mood::Fight),
        }
    }

    /// The mood of `page`.
    pub const fn of(page: &PageView) -> Mood {
        match page {
            PageView::Combat(_) | PageView::Beasts(_) | PageView::Camps(_) => Mood::Fight,
            PageView::Cards(_)
            | PageView::Workbench(_)
            | PageView::Upgrade(_)
            | PageView::Loads(_)
            | PageView::Bag(_)
            | PageView::Grove(_)
            | PageView::Plots(_)
            | PageView::Pens(_)
            | PageView::Treasure(_)
            | PageView::Kitchen(_)
            | PageView::Roads(_) => Mood::Work,
            // Each by name, so that a new page is asked what it is.
            PageView::Sheet(_)
            | PageView::Kit(_)
            | PageView::Bank(_)
            | PageView::Shop(_)
            | PageView::Homestead(_)
            | PageView::Shrine(_)
            | PageView::Meditation(_)
            | PageView::Character(_)
            | PageView::Gear(_)
            | PageView::Log(_)
            | PageView::Settings(_)
            | PageView::Almanac(_)
            | PageView::Collection(_)
            | PageView::Closed(_) => Mood::Home,
        }
    }
}

/// How long a page of the mood `to` must be shown before its music takes the
/// place of `from`'s.
pub const fn settles(from: Mood, to: Mood) -> u64 {
    match (from, to) {
        (_, Mood::Fight) => SETTLE_TICKS,
        (Mood::Fight, _) => LEAVE_TICKS,
        (Mood::Home | Mood::Work, Mood::Home | Mood::Work) => CALM_TICKS,
    }
}

/// A cue to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cue {
    /// The tick it is due.
    at: u64,
    /// Its id.
    id: &'static str,
    /// The place it belongs to; none for news.
    of: Option<Mood>,
}

/// The track playing for the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Playing {
    mood: Mood,
    /// When its turn, or the silence after it, is over.
    until: u64,
    /// Whether it is that silence.
    quiet: bool,
}

/// What the music does now.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Turn {
    /// This track starts.
    Play(String),
    /// The one playing fades out, and nothing follows for a while.
    Quiet,
}

/// The shell's sounds.
#[derive(Clone, Debug, Default)]
pub struct Sounds {
    /// Ticks since the shell opened.
    now: u64,
    /// Cues to play.
    waiting: Vec<Cue>,
    playing: Option<Playing>,
    /// The mood asked for now that isn't the one playing, since when.
    asked: Option<(Mood, u64)>,
    /// The next track of each mood's pool, as [`Mood::ALL`].
    next: [usize; Mood::ALL.len()],
}

impl Sounds {
    /// Plays `phrase` from now on.
    pub fn say(&mut self, phrase: Phrase) {
        self.say_after(0, phrase, None);
    }

    /// Plays `phrase`, a sound `of` a place, from `ticks` on.
    fn say_after(&mut self, ticks: u64, phrase: Phrase, of: Option<Mood>) {
        let room = MOST_WAITING.saturating_sub(self.waiting.len());
        let cues = phrase.iter().take(room);
        let from = self.now + ticks;
        self.waiting.extend(cues.map(|&(after, id)| Cue {
            at: from + after,
            id,
            of,
        }));
    }

    /// Says that what was clicked can't be done, in place of the click.
    pub fn deny(&mut self) {
        let click = |cue| phrase::CLICK.iter().any(|&(_, own)| own == cue);
        self.waiting.retain(|cue| !click(cue.id));
        self.say(phrase::DENIED);
    }

    /// The sound of a click on `on`, which asked for `intents`; `dead` when
    /// it is a button that is off or a card still locked.
    pub fn click(&mut self, on: Hit, intents: &[Intent], dead: bool) {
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
        if dead {
            self.say(phrase::DENIED);
            return;
        }
        let loudness = |i: &Intent| matches!(i, Intent::Volume(..) | Intent::Mute(_));
        let paged = |i: &Intent| {
            matches!(
                i,
                Intent::Open(_)
                    | Intent::Tab(_)
                    | Intent::Fold(_)
                    | Intent::Pet(_)
                    | Intent::OldPet(_)
                    | Intent::Coats(_)
            )
        };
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
            Command::Start { .. }
            | Command::Fight(FightCmd::Engage { .. })
            | Command::Camp(CampCmd::Clear) => self.say(phrase::START),
            Command::Bank(BankCmd::Open(_)) | Command::Camp(CampCmd::OpenAll) => {
                self.say(phrase::CHEST);
            }
            Command::Stop | Command::Fight(FightCmd::Flee) => self.say(phrase::STOP),
            _ => {}
        }
    }

    /// The sounds of `events`, each kind once however many there are. When
    /// your blow and the foe's land together, the foe's is heard after yours.
    pub fn events(&mut self, sim: &Sim, events: &[Event]) {
        let step = step_done(sim, events);
        let swung = |e: &Event| matches!(e, Event::Combat(CombatEvent::Swung { .. }));
        let struck = |e: &Event| {
            matches!(
                e,
                Event::Combat(CombatEvent::Struck { .. } | CombatEvent::Died { .. })
            )
        };
        let both = events.iter().any(swung) && events.iter().any(struck);
        let mut said: Vec<(u64, Phrase, Option<Mood>)> = Vec::new();
        for event in events {
            let after = if both && struck(event) {
                ANSWER_TICKS
            } else {
                0
            };
            if let Some(phrase) = of_event(sim, step, event)
                && !said.iter().any(|(_, one, _)| *one == phrase)
            {
                said.push((after, phrase, place_of(sim, event)));
            }
        }
        // A kill's spoils come in with it.
        let got = |e: &Event| matches!(e, Event::Got { .. } | Event::Made { .. });
        if said.iter().any(|(_, one, _)| *one == phrase::FELLED) && events.iter().any(got) {
            said.push((0, phrase::LOOT, Some(Mood::Fight)));
        }
        for (after, phrase, of) in said {
            self.say_after(after, phrase, of);
        }
    }

    /// `ticks` more have passed, on a page of `mood`: plays what is due and
    /// keeps the music.
    pub fn frame(&mut self, ctx: &mut Ctx<Data>, ticks: u32, mood: Mood) {
        self.now += u64::from(ticks);
        let now = self.now;
        self.waiting.retain(|cue| {
            // The page shown as it is due decides.
            if cue.at <= now && cue.of.is_none_or(|of| of.heard_on(mood)) {
                ctx.audio.play_sound(cue.id);
            }
            cue.at > now
        });
        match self.track(ctx, mood) {
            Some(Turn::Play(track)) => ctx.audio.play_music(&track),
            Some(Turn::Quiet) => ctx.audio.stop_music(),
            None => {}
        }
    }

    /// What the music changes to now, if it is time to.
    fn track(&mut self, ctx: &Ctx<Data>, mood: Mood) -> Option<Turn> {
        let now = self.now;
        if let Some(playing) = &mut self.playing {
            if playing.mood == mood {
                self.asked = None;
                if now < playing.until {
                    return None;
                }
                if !playing.quiet {
                    (playing.until, playing.quiet) = (now + QUIET_TICKS, true);
                    return Some(Turn::Quiet);
                }
            } else {
                let settled = settles(playing.mood, mood);
                let since = match self.asked {
                    Some((asked, since)) if asked == mood => since,
                    _ => now,
                };
                self.asked = Some((mood, since));
                if now - since < settled {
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
            until: now + turn_ticks(length, manifest.music_fade_ms),
            quiet: false,
        });
        Some(Turn::Play(cue.clone()))
    }
}

/// How long a track `length_ms` long plays, in ticks: whole times round,
/// less the `fade_ms` it goes out over.
fn turn_ticks(length_ms: u32, fade_ms: u32) -> u64 {
    let length = u64::from(length_ms.max(1));
    let rounds = u64::from(TURN_MS).div_ceil(length);
    let short = length_ms < SHORT_MS;
    let round = length
        * if short {
            rounds.min(MOST_ROUNDS)
        } else {
            rounds
        };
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
        FIGHT => &phrase::HIT[..1],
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

/// The place the sound of `event` belongs to; none for news, which is heard on
/// every page.
const fn place_of(sim: &Sim, event: &Event) -> Option<Mood> {
    match event {
        Event::Grove(GroveEvent::Felled { .. }) => Some(Mood::Work),
        // A corpse cut and gear kept up between two foes are part of the fight.
        Event::Completed { .. } | Event::Improved { .. } => match sim.world.activity {
            Activity::Fighting(_) => Some(Mood::Fight),
            _ => Some(Mood::Work),
        },
        Event::Combat(
            CombatEvent::Swung { .. }
            | CombatEvent::Struck { .. }
            | CombatEvent::Shot { .. }
            | CombatEvent::Killed { .. }
            | CombatEvent::Stunned { .. }
            | CombatEvent::Fled,
        ) => Some(Mood::Fight),
        // News. Each by name, so that a new event is asked where it is heard.
        Event::Combat(
            CombatEvent::Died { .. }
            | CombatEvent::NoArrows { .. }
            | CombatEvent::BeastBeaten { .. }
            | CombatEvent::Spawned { .. }
            | CombatEvent::Rested
            | CombatEvent::Settled { .. }
            | CombatEvent::Mended { .. },
        )
        | Event::Learned { .. }
        | Event::Gained { .. }
        | Event::CharGained { .. }
        | Event::Whole { .. }
        | Event::Got { .. }
        | Event::Made { .. }
        | Event::LeftBehind { .. }
        | Event::WareUsed { .. }
        | Event::WareBroke { .. }
        | Event::Used { .. }
        | Event::Restored { .. }
        | Event::CantRestore { .. }
        | Event::TookOver { .. }
        | Event::Rarity { .. }
        | Event::NotPassed { .. }
        | Event::RareLeft { .. }
        | Event::LuckLost { .. }
        | Event::Ate { .. }
        | Event::MealOver { .. }
        | Event::Stopped { .. }
        | Event::Sold { .. }
        | Event::Bought { .. }
        | Event::Coins { .. }
        | Event::Paid { .. }
        | Event::Butchered { .. }
        | Event::Project(_)
        | Event::Farm(_)
        | Event::Ranch(_)
        | Event::Track(_)
        | Event::Pet(_)
        | Event::Tale(_)
        | Event::Medicine(_)
        | Event::Camp(_)
        | Event::Beast(_)
        | Event::Draught(_)
        | Event::Grove(GroveEvent::Planted { .. } | GroveEvent::Tended { .. })
        | Event::Vein(_)
        | Event::Ghost(_)
        | Event::Road(_)
        | Event::Shelf(_)
        | Event::AwayOver(_) => None,
    }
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
        Event::Project(ProjectEvent::Built { .. })
        | Event::Farm(FarmEvent::Cleared { .. })
        | Event::Vein(VeinEvent::Dry { .. } | VeinEvent::Step { .. }) => phrase::BETTER,
        Event::Grove(GroveEvent::Felled { .. }) => phrase::CHOP,
        Event::Whole { .. } | Event::Learned { .. } | Event::Road(_) => phrase::LEVEL,
        Event::Vein(VeinEvent::Found { .. }) => phrase::VEIN,
        Event::Vein(VeinEvent::Casket { .. } | VeinEvent::Map { .. }) => phrase::RARE,
        Event::Rarity { tier, .. } => match tier {
            Rarity::Common => return None,
            Rarity::Rare => phrase::RARE,
            Rarity::Supreme => phrase::MASTERWORK,
            Rarity::Fantastic => phrase::FABLED,
        },
        Event::Coins { .. } | Event::Paid { .. } => phrase::COIN,
        Event::Stopped { why } => match why {
            StopReason::UntilMet => phrase::STOP,
            // The fall is heard.
            StopReason::Died => return None,
            _ => phrase::HALTED,
        },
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
            CombatEvent::Shot { hit: true, .. } => phrase::SHOT,
            CombatEvent::Swung { .. } | CombatEvent::Shot { .. } => phrase::MISS,
            CombatEvent::Struck { .. } => phrase::MISS_FOE,
            CombatEvent::Killed { .. } => phrase::FELLED,
            CombatEvent::Fled | CombatEvent::NoArrows { .. } => phrase::STOP,
            CombatEvent::Died { .. } => phrase::DIED,
            CombatEvent::Stunned { .. } => phrase::STUNNED,
            // A beast's coins are heard, and a rest's foe is seen.
            CombatEvent::Spawned { .. }
            | CombatEvent::Rested
            | CombatEvent::Settled { .. }
            | CombatEvent::Mended { .. }
            | CombatEvent::BeastBeaten { .. } => return None,
        },
        Event::Camp(event) => match event {
            CampEvent::Found { .. } => phrase::CAMP_FOUND,
            CampEvent::Cleared { .. } => phrase::CAMP_CLEARED,
            CampEvent::Prize { .. } => phrase::RARE,
            CampEvent::GivenUp { .. } => phrase::STOP,
        },
        // Stand-ins until these have sounds of their own.
        Event::Beast(event) => match event {
            BeastEvent::Came { .. } => phrase::BEAST,
            BeastEvent::Lost { .. } => phrase::STOP,
            BeastEvent::Left { .. } => return None,
        },
        Event::Draught(event) => match event {
            DraughtEvent::Drunk { .. } => phrase::DRINK,
            DraughtEvent::Over { .. } => phrase::STOP,
        },
        _ => return None,
    })
}

/// The sound of work that moves like `motion`: what is seen is heard.
const fn stroke(motion: Motion) -> Phrase {
    match motion {
        Motion::Fell => phrase::CHOP,
        Motion::Mine | Motion::Break | Motion::Chisel | Motion::Wall => phrase::PICK,
        Motion::Pick | Motion::Pluck | Motion::Feed | Motion::Offer => phrase::RUSTLE,
        Motion::Cut
        | Motion::Carve
        | Motion::Chop
        | Motion::Lop
        | Motion::Peel
        | Motion::Scrape
        | Motion::Shear
        | Motion::Trim => phrase::CARVE,
        Motion::Dig | Motion::Grub | Motion::Lay => phrase::DIG,
        Motion::Rod
        | Motion::Spear
        | Motion::Trap
        | Motion::Scoop
        | Motion::Pour
        | Motion::Milk
        | Motion::Wash
        | Motion::Sift
        | Motion::Tap
        | Motion::Dip => phrase::SPLASH,
        Motion::Pan | Motion::Pot | Motion::Roast => phrase::PAN,
        Motion::Bake | Motion::Knead | Motion::Churn | Motion::Throw | Motion::Mix => phrase::DOUGH,
        Motion::Mill | Motion::Stir => phrase::GRIND,
        Motion::Saw => phrase::SAW,
        Motion::Nail | Motion::Forge | Motion::Shoe => phrase::ANVIL,
        Motion::Heat | Motion::Smelt => phrase::HEAT,
        Motion::File => phrase::FILE,
        Motion::Quench => phrase::QUENCH,
        Motion::Rub
        | Motion::Treat
        | Motion::Groom
        | Motion::Twist
        | Motion::Sew
        | Motion::Weave => phrase::RUB,
        Motion::Shoot => phrase::SHOT,
        Motion::Fit | Motion::Swing => phrase::CRAFT,
    }
}
