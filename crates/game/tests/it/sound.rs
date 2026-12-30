//! What is heard (`game::sound`, `files/audio.ron`): the cues each thing
//! asks for, the music following the page, the volumes and their switches,
//! and the credits the tracks' licences ask for. Read from the Harness's
//! audio requests, never from a sound card.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use game::credits::{self, CreditLine, CreditsScreen};
use game::pages::settings::{self, VolumePart};
use game::shell::Shell;
use game::shell::modal::hit;
use game::skin::widget;
use game::sound::music::Tunes;
use game::sound::{
    ANSWER_TICKS, CALM_TICKS, FIGHT, LEAVE_TICKS, Mood, SETTLE_TICKS, Sounds, WORK, phrase,
};
use game::view::sidebar::RowKind;
use rules::combat::CombatEvent;
use rules::event::{Event, StopReason};
use rules::grove::GroveEvent;
use shuyi::assets::audio::{AudioManifest, track_length_ms};
use shuyi::prelude::{Ctx, GameData, SystemEvent};
use shuyi::ui::audio::groups::{MASTER, MUSIC};
use shuyi::ui::audio::{AudioRequest, MusicClock, MusicCommand, MusicState};

use crate::{H, click_hit, hit_px, in_the_world};

/// The game's manifest.
fn manifest() -> AudioManifest {
    let data = game::game().data().unwrap_or_else(|e| panic!("{e:?}"));
    data.audio_manifest().clone()
}

/// The tracks asked for so far, each once in a row.
fn tracks(h: &H) -> Vec<String> {
    let mut out: Vec<String> = h
        .audio_requests()
        .into_iter()
        .filter_map(|r| match r {
            AudioRequest::PlayMusic { cue, .. } => Some(cue),
            _ => None,
        })
        .collect();
    out.dedup();
    out
}

/// The live world's shell.
fn shell(h: &H) -> &Shell {
    h.screen::<Shell>()
        .unwrap_or_else(|| panic!("no shell: {:?}", h.screens()))
}

/// Opens page `id` by its sidebar row.
fn open(h: &mut H, id: &str) {
    let rows = &shell(h).view().sidebar.rows;
    let row = rows
        .iter()
        .position(|r| r.kind != RowKind::Group && r.id == id)
        .unwrap_or_else(|| panic!("no page {id}"));
    click_hit(h, widget::SIDEBAR, u32::try_from(row).unwrap_or(u32::MAX));
}

/// Clicks `part` of the volume of `group` on the settings page.
fn click_volume(h: &mut H, group: &str, part: VolumePart) {
    click_hit(h, widget::BUTTON, settings::part_item(row_of(group), part));
}

/// The row of `group`'s volume.
fn row_of(group: &str) -> usize {
    let mut rows = settings::VOLUMES.iter();
    rows.position(|(id, _)| *id == group)
        .unwrap_or_else(|| panic!("no volume {group}"))
}

/// How many frames the music takes to follow the player to a fight.
fn settle() -> u32 {
    u32::try_from(SETTLE_TICKS).unwrap_or(u32::MAX) + 2
}

/// How many it takes to follow them out of one.
fn leave() -> u32 {
    u32::try_from(LEAVE_TICKS).unwrap_or(u32::MAX) + 2
}

/// How many it takes to follow them from one calm page to another.
fn calm() -> u32 {
    u32::try_from(CALM_TICKS).unwrap_or(u32::MAX) + 2
}

#[test]
fn every_cue_the_game_names_is_in_the_manifest_and_every_cue_there_is_played() {
    let manifest = manifest();
    let mut played: BTreeSet<&str> = ["ui_move", "ui_select", "ui_cancel", "ui_cursor"].into();
    for phrase in phrase::ALL {
        assert_ne!(phrase, []);
        played.extend(phrase.iter().map(|(_, cue)| *cue));
    }
    let there: BTreeSet<&str> = manifest.sounds.keys().map(String::as_str).collect();
    assert_eq!(played, there);
    let mut pooled = BTreeSet::new();
    for mood in Mood::ALL {
        let pool = &manifest.pools[mood.pool()];
        assert!(pool.len() > 1, "{mood:?} always plays one tune");
        pooled.extend(pool.iter().cloned());
    }
    assert_eq!(pooled, manifest.music.keys().cloned().collect());
    // Settings has a volume for every group that plays something.
    let config = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    for cue in manifest.sounds.keys() {
        let group = config.sound_groups().sound_group(cue);
        assert!(settings::VOLUMES.iter().any(|(id, _)| *id == group));
    }
}

#[test]
fn the_tracks_of_the_private_files_are_as_long_as_the_manifest_says() {
    // Beside the game, never in the program, which would hold them twice.
    let embedded = game::game().bundle().files_under("music");
    assert_eq!(embedded, Vec::<String>::new());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // A build on the public files has none: it plays without music.
    let Ok(tracks) = std::fs::read_dir(root.join("private/music")) else {
        return;
    };
    let tracks: Vec<_> = tracks.flatten().collect();
    for (id, cue) in &manifest().music {
        let path = format!("music/{}", cue.file);
        let read = std::fs::read(root.join("private").join(&path));
        let bytes = read.unwrap_or_else(|e| panic!("{path}: {e}"));
        // The build laid it where the game plays it from.
        assert!(std::fs::read(root.join(&path)).is_ok_and(|laid| laid == bytes));
        assert_eq!(track_length_ms(&path, &bytes), Some(cue.length_ms), "{id}");
        assert!(cue.looped);
    }
    assert_eq!(tracks.len(), manifest().music.len());
}

#[test]
fn every_track_is_credited_as_its_licence_asks() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let shown = credits::entries(&ctx.game);
    let manifest = manifest();
    for (id, cue) in &manifest.music {
        let ids = cue.credit.ids();
        assert_eq!(ids.len(), 1, "{id} has no credit");
        let credit = &manifest.credits[&ids[0]];
        assert!(credit.source.starts_with("https://"), "{id}");
        assert!(!credit.note.is_empty(), "{id}: what was changed in it");
        let entry = shown.iter().find(|e| e.title == credit.title);
        let entry = entry.unwrap_or_else(|| panic!("{id} isn't in the credits"));
        assert_eq!(entry.author, credit.author);
        assert_eq!(entry.license, credit.license);
    }
    // The bought figures are credited where the game has them.
    let figures = ctx.game.bundle.file(game::skin::art::FIGURES_FILE);
    let credited = shown.iter().any(|e| e.author.starts_with("Megatiles"));
    assert_eq!(credited, figures.is_some());
    // Every work of the list is on one of the sheets its buttons turn, its
    // licence with its address.
    let mut h = in_the_world();
    open(&mut h, "settings");
    click_hit(&mut h, widget::BUTTON, settings::CREDITS);
    let mut works = 0;
    loop {
        let sheet = h.screen::<CreditsScreen>().unwrap().view(h.ctx());
        for line in sheet.columns.iter().flatten() {
            if let CreditLine::Work(work) = line {
                works += 1;
                assert!(!work.license.is_empty() && !work.license.starts_with("credits."));
            }
        }
        if !sheet.turn.is_some_and(|[_, (_, more)]| more) {
            break;
        }
        click_hit(&mut h, widget::MODAL, credits::LATER);
    }
    assert_eq!(works, shown.len());
}

#[test]
fn the_music_follows_the_page_once_the_player_stays_on_it() {
    let mut h = game::game().harness();
    h.steps(2);
    let manifest = manifest();
    let pool = |mood: Mood| &manifest.pools[mood.pool()];
    assert_eq!(tracks(&h), [pool(Mood::Home)[0].clone()], "the title");
    let mut h = in_the_world();
    h.steps(5);
    let work = pool(Mood::Work);
    assert_eq!(tracks(&h).last(), work.first());

    // Some selling at the bank, and back: the tune goes on.
    open(&mut h, "bank");
    h.steps(calm() - 60);
    open(&mut h, "woodcutting");
    h.steps(calm());
    assert_eq!(tracks(&h).last(), work.first());

    // Staying there changes it, and going back brings the pool's next.
    open(&mut h, "bank");
    h.steps(calm());
    assert_eq!(tracks(&h).last(), pool(Mood::Home).first());
    // A fight's starts with it.
    open(&mut h, "combat");
    h.steps(settle());
    assert_eq!(tracks(&h).last(), pool(Mood::Fight).first());
    // It goes with it too: no other page has a fight's music (ticket 0622).
    open(&mut h, "shop");
    h.steps(leave());
    assert_eq!(tracks(&h).last(), pool(Mood::Home).get(1));
    open(&mut h, "woodcutting");
    h.steps(calm());
    assert_eq!(tracks(&h).last(), work.get(1));

    // One tune gives way to another over its fade, both sounding.
    assert!(manifest.music_overlap && manifest.music_fade_in_ms > 0);
}

/// Over every pair of moods: out of a fight's page or into one the music follows
/// within two and a half seconds, its fade counted; between calm pages it stays
/// until the player does.
#[test]
fn no_mood_is_heard_on_a_page_of_another() {
    let manifest = manifest();
    let fade = u64::from(manifest.music_fade_ms) * 60 / 1_000;
    let pool = |mood: Mood| &manifest.pools[mood.pool()];
    for from in Mood::ALL {
        for to in Mood::ALL {
            let mut h = in_the_world();
            // The shell's own page has its tune by then.
            h.steps(10);
            let mut sounds = Sounds::default();
            let mut play = |mood: Mood, ticks: u64| {
                for _ in 0..ticks {
                    sounds.frame(h.ctx_mut(), 1, mood);
                    h.steps(1);
                }
                let all = tracks(&h);
                all.last().cloned().unwrap_or_else(|| panic!("no music"))
            };
            assert!(pool(from).contains(&play(from, SETTLE_TICKS + 2)));
            let fights = [from, to].contains(&Mood::Fight);
            let most = if to == Mood::Fight {
                SETTLE_TICKS
            } else {
                150 - fade
            };
            if from == to {
                continue;
            }
            if fights {
                let track = play(to, most + 2);
                assert!(pool(to).contains(&track), "{from:?} to {to:?}: {track}");
            } else {
                let track = play(to, CALM_TICKS - 60);
                assert!(pool(from).contains(&track), "{from:?} to {to:?}: {track}");
            }
        }
    }
}

/// A fight that goes on is heard on its own pages, whatever else is shown: on
/// every other page of the menu there is neither its music nor a blow of it.
#[test]
fn a_fight_is_heard_on_its_own_pages_alone() {
    let mut h = in_the_world();
    let manifest = manifest();
    let fight = &manifest.pools[Mood::Fight.pool()];
    let group = group_of;
    let rows = shell(&h).view().sidebar.rows.clone();
    let pages = rows.iter().filter(|r| r.kind != RowKind::Group);
    let pages: Vec<String> = pages.map(|r| r.id.clone()).collect();
    assert!(pages.len() > 10, "{pages:?}");
    for page in pages.iter().filter(|id| *id != "combat") {
        open(&mut h, "combat");
        h.steps(settle());
        assert!(fight.contains(tracks(&h).last().unwrap()));
        if !matches!(
            shell(&h).session().sim.world.activity,
            rules::state::Activity::Fighting(_)
        ) {
            click_hit(&mut h, widget::CREATURE, 1);
        }
        h.clear_audio();
        h.steps(60 * 4);
        assert!(h.sounds().iter().any(|cue| group(cue) == FIGHT), "{page}");
        open(&mut h, page);
        if matches!(shell(&h).view().page, game::view::PageView::Combat(_)) {
            continue;
        }
        h.steps(leave());
        let track = tracks(&h).last().cloned();
        assert!(track.is_some_and(|t| !fight.contains(&t)), "{page}");
        h.clear_audio();
        h.steps(60 * 4);
        let blows: Vec<String> = h.sounds();
        let blows: Vec<_> = blows.iter().filter(|cue| group(cue) == FIGHT).collect();
        assert_eq!(blows, Vec::<&String>::new(), "{page}");
    }
}

/// The sound group of `cue`.
fn group_of(cue: &str) -> String {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.sound_groups().sound_group(cue).to_owned()
}

/// Work goes on under a visit to the bank, and is silent beside a fight; news is
/// heard everywhere.
#[test]
fn each_place_keeps_its_own_sounds() {
    let sim = shell(&in_the_world()).session().sim.clone();
    let (action, _) = sim.content.actions.iter().next().unwrap();
    let stroke = [Event::Completed {
        action,
        success: false,
    }];
    let felled = [Event::Grove(GroveEvent::Felled {
        wood: action,
        old: false,
        logs: 3,
        ql: rules::Ql::ZERO,
    })];
    let news = [Event::Stopped {
        why: StopReason::BankFull,
    }];
    for (page, blow, work) in [
        (Mood::Home, false, true),
        (Mood::Work, false, true),
        (Mood::Fight, true, false),
    ] {
        let silent = |events: &[Event]| heard_on(page, events).is_empty();
        assert_eq!(!silent(&blows(true, true)), blow, "{page:?}");
        assert_eq!(!silent(&stroke), work, "{page:?}");
        assert_eq!(!silent(&felled), work, "{page:?}");
        assert!(!silent(&news), "{page:?}");
    }
}

#[test]
fn a_track_gives_way_to_its_pools_next_with_no_silence_between() {
    let mut h = in_the_world();
    let work = &manifest().pools[Mood::Work.pool()];
    h.steps(10);
    assert_eq!(tracks(&h).last(), work.first());
    let mut ticks = 10;
    while tracks(&h).last() == work.first() {
        h.steps(30);
        ticks += 30;
        assert!(ticks < 20_000, "it never ends");
    }
    // At least the three and a half minutes of a turn.
    assert!(ticks > 12_000, "{ticks}");
    assert_eq!(tracks(&h).last(), work.get(1));
    // The next comes in while the last goes out: the engine is asked for a
    // crossfade, and never to stop the music.
    let asked = h.audio_requests().into_iter().rev().find_map(|r| match r {
        AudioRequest::PlayMusic { cue, switch, .. } if Some(&cue) == work.get(1) => switch,
        _ => None,
    });
    let asked = asked.unwrap_or_else(|| panic!("a change of the manifest's own"));
    assert!(asked.overlap && asked.out_ms == 4_000, "{asked:?}");
    h.steps(asked.out_ms * 60 / 1_000 + 60);
    let stop = |r: &AudioRequest<_>| {
        matches!(
            r,
            AudioRequest::StopMusic | AudioRequest::StopMusicWith { .. }
        )
    };
    assert!(!h.audio_requests().iter().any(stop));
    // Only the last one's end stops it, once it has gone out.
    let stopped: Vec<_> = h.music_log().into_iter().filter_map(stopped).collect();
    assert_eq!(stopped.last(), work.first());
}

/// The cue a command to the player stops.
fn stopped((_, command): (u32, &MusicCommand)) -> Option<String> {
    match command {
        MusicCommand::Stop { cue } => Some(cue.clone()),
        _ => None,
    }
}

/// The frames a second a [`Room`] is played at.
const ROOM_FPS: u32 = 20;

/// The game's music played by the engine's own fades to a player that loads
/// each tune in `load` seconds, and never those that are `broken`.
struct Room {
    ctx: Ctx<game::Data>,
    tunes: Tunes,
    sounds: Sounds,
    state: MusicState,
    /// Each tune there is: when it was started, and its gain.
    there: BTreeMap<String, (Option<f64>, f32)>,
    now: f64,
    load: f64,
    /// When the browser lets the first sound out: at the first click.
    click: f64,
    broken: Vec<String>,
    /// Every tune loaded, in order.
    loads: Vec<String>,
}

impl Room {
    fn new(load: f64, broken: &[&str]) -> Room {
        let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        Room {
            tunes: Tunes::of(&ctx.game),
            state: MusicState::with_switch(ctx.game.audio_manifest().music_switch()),
            ctx,
            sounds: Sounds::default(),
            there: BTreeMap::new(),
            now: 0.0,
            load,
            click: 0.0,
            broken: broken.iter().map(|cue| (*cue).to_owned()).collect(),
            loads: Vec::new(),
        }
    }

    /// The tunes that sound: how long each has, and its gain.
    fn sounding(&self) -> impl Iterator<Item = (&str, f64, f32)> {
        self.there.iter().filter_map(|(cue, (from, gain))| {
            let on = self.now - ((*from)? + self.load).max(self.click);
            (on >= 0.0 && !self.broken.contains(cue)).then_some((cue.as_str(), on, *gain))
        })
    }

    /// Plays a frame on a page of `mood` and gives how loud the music is, as
    /// power: 1 is a tune at its own loudness, and a quiet ending is nothing.
    fn frame(&mut self, mood: Mood) -> f32 {
        self.now += 1.0 / f64::from(ROOM_FPS);
        let newest = self.sounding().min_by(|a, b| a.1.total_cmp(&b.1));
        let newest = newest.map(|(cue, on, _)| (cue.to_owned(), on));
        let manifest = self.ctx.game.audio_manifest();
        self.ctx.music_clock =
            newest.and_then(|(cue, on)| MusicClock::from_elapsed(manifest, &cue, on));
        self.state.heard(self.ctx.music_clock.as_ref());
        self.sounds.frame(&mut self.ctx, 60 / ROOM_FPS, mood);
        let mut commands = Vec::new();
        for request in self.ctx.audio.take() {
            self.state.request(&request, &mut commands);
        }
        self.state.update(1.0 / 20.0, &mut commands);
        for command in commands {
            match command {
                MusicCommand::Load { cue } => {
                    self.loads.push(cue.clone());
                    self.there.insert(cue, (None, 0.0));
                }
                MusicCommand::Start { cue, gain, .. } => {
                    self.there.insert(cue, (Some(self.now), gain));
                }
                MusicCommand::Gain { cue, gain } => {
                    if let Some(tune) = self.there.get_mut(&cue) {
                        tune.1 = gain;
                    }
                }
                MusicCommand::Stop { cue } => {
                    self.there.remove(&cue);
                }
                _ => {}
            }
        }
        let manifest = self.ctx.game.audio_manifest();
        let loud = self.sounding().map(|(cue, on, gain)| {
            let length = f64::from(manifest.music[cue].length_ms) / 1_000.0;
            let quiet = self.tunes.quiet_ends_ms.get(cue).copied().unwrap_or(0);
            let ends = on % length >= length - f64::from(quiet) / 1_000.0;
            if ends { 0.0 } else { gain * gain }
        });
        loud.sum()
    }
}

/// Over two hours on pages of each mood, and going from mood to mood after
/// anything from a second to ten minutes, a tune is always heard, whether a
/// tune loads at once or takes a while.
#[test]
fn no_moment_is_without_a_tune_over_two_hours() {
    let [home, work, fight] = Mood::ALL;
    let stays: [&[(Mood, u32)]; 4] = [
        &[(home, 7_200)],
        &[(work, 7_200)],
        &[(fight, 7_200)],
        &[
            (work, 400),
            (home, 21),
            (work, 1),
            (fight, 68),
            (work, 2),
            (fight, 1),
            (home, 600),
            (fight, 139),
            (work, 230),
            (home, 37),
        ],
    ];
    for load in [0.0, 0.9] {
        for stays in stays {
            let mut room = Room::new(load, &[]);
            // The first has to load.
            for _ in 0..ROOM_FPS * 4 {
                room.frame(stays[0].0);
            }
            let mut quietest = f32::MAX;
            let mut left = 7_200;
            for &(mood, secs) in stays.iter().cycle() {
                for _ in 0..secs.min(left) * ROOM_FPS {
                    let loud = room.frame(mood);
                    // Two tunes in straight lines of one length, as moods
                    // change, are half as loud at the least: 3 dB.
                    assert!(loud > 0.47, "{stays:?}, {} s: {loud}", room.now);
                    quietest = quietest.min(loud);
                }
                left -= secs.min(left);
                if left == 0 {
                    break;
                }
            }
            if stays.len() == 1 {
                // Between tunes of one mood it sinks by 1 dB at most.
                assert!(quietest > 0.78, "{stays:?}: {quietest}");
                assert!(room.loads.len() > 25, "{:?}", room.loads);
            }
        }
    }
}

#[test]
fn a_tune_that_fails_to_load_is_left_for_the_next() {
    let pool = manifest().pools[Mood::Work.pool()].clone();
    // The first of all: in silence it may only be slow, and has 15 seconds.
    let mut room = Room::new(0.2, &[&pool[0]]);
    for _ in 0..ROOM_FPS * 18 {
        room.frame(Mood::Work);
    }
    assert!(room.frame(Mood::Work) > 0.99);
    assert_eq!(room.loads, pool[..2]);
    // In the middle, twice over: the old one goes on until the third sounds.
    let mut room = Room::new(0.2, &[&pool[1], &pool[2]]);
    // It has to load and come in first.
    for _ in 0..ROOM_FPS * 3 {
        room.frame(Mood::Work);
    }
    while room.loads.len() < 4 {
        assert!(room.frame(Mood::Work) > 0.78, "{} s", room.now);
        assert!(room.now < 300.0, "{:?}", room.loads);
    }
    assert_eq!(room.loads, pool);
    // Over two hours they are tried now and then, and the rest play.
    for _ in 0..ROOM_FPS * 7_200 {
        assert!(room.frame(Mood::Work) > 0.78, "{} s", room.now);
    }
    let tries = |cue: &String| room.loads.iter().filter(|one| *one == cue).count();
    let tries: Vec<usize> = pool.iter().map(tries).collect();
    assert!(tries[0] > 10 && tries[3] > 10, "{tries:?}");
    assert!(
        tries[1..3].iter().all(|n| (5..=13).contains(n)),
        "{tries:?}"
    );
}

#[test]
fn a_mood_without_a_tune_that_loads_keeps_the_last_and_tries_now_and_then() {
    let manifest = manifest();
    // The fight's all fail: the work's goes on, and nothing is silent.
    let fight: Vec<&str> = manifest.pools["fight"].iter().map(String::as_str).collect();
    let mut room = Room::new(0.2, &fight);
    // It has to load and come in first.
    for _ in 0..ROOM_FPS * 3 {
        room.frame(Mood::Work);
    }
    for _ in 0..ROOM_FPS * 3_600 {
        assert!(room.frame(Mood::Fight) > 0.99, "{} s", room.now);
    }
    let tries = room.loads.iter().filter(|cue| fight.contains(&&***cue));
    let tries = tries.count();
    // Every half minute, and the few seconds each is waited for.
    assert!((100..=130).contains(&tries), "{tries}");
    // Back at work, its own go on, from one mood to another at first.
    let before = room.loads.len();
    for _ in 0..ROOM_FPS * 600 {
        assert!(room.frame(Mood::Work) > 0.47, "{} s", room.now);
    }
    assert!(room.loads.len() > before);
    // The fight's load again: one is there within the next try.
    room.broken.clear();
    let back = room.now;
    while !room.sounding().any(|(cue, ..)| fight.contains(&cue)) {
        assert!(room.frame(Mood::Fight) > 0.47, "{} s", room.now);
        assert!(room.now < back + 40.0);
    }

    // With no music at all a tune is tried every three quarters of a minute.
    let all: Vec<&str> = manifest.music.keys().map(String::as_str).collect();
    let mut room = Room::new(0.2, &all);
    for _ in 0..4 {
        for mood in Mood::ALL {
            for _ in 0..ROOM_FPS * 600 {
                room.frame(mood);
            }
        }
    }
    let tries = room.loads.len();
    assert!((120..=240).contains(&tries), "{tries} in two hours");
    // Once they load, the music begins.
    room.broken.clear();
    let back = room.now;
    while room.frame(Mood::Home) < 0.99 {
        assert!(room.now < back + 50.0);
    }
}

/// A web page's first tunes: each takes long to load, or the browser holds every
/// sound back until the first click. The music begins as soon as it can, and
/// goes on.
#[test]
fn the_music_begins_however_late_it_can() {
    for mood in Mood::ALL {
        let heard = |room: &mut Room| {
            while room.sounding().count() == 0 {
                room.frame(mood);
                assert!(room.now < 8_000.0, "{mood:?}: never");
            }
            let heard = room.now;
            // It comes in, and stays for good.
            for _ in 0..ROOM_FPS * 3 {
                room.frame(mood);
            }
            for _ in 0..ROOM_FPS * 1_800 {
                let loud = room.frame(mood);
                // Where no other loads in time, a tune goes round, its own quiet
                // ending with it.
                let round = room.load > 2.5 && room.sounding().any(|(.., gain)| gain > 0.99);
                assert!(loud > 0.78 || round, "{mood:?}, {} s", room.now);
            }
            heard
        };
        // As soon as the first has loaded, up to the time each is given.
        for load in [0.0, 4.0, 10.0, 14.0] {
            let at = heard(&mut Room::new(load, &[]));
            assert!(at < load + 0.2, "{mood:?}: {load} s to load, heard at {at}");
        }
        // Slower still, whichever was asked for last is waited for longer.
        for load in [16.0, 25.0, 40.0] {
            let at = heard(&mut Room::new(load, &[]));
            assert!(at < 105.0, "{mood:?}: {load} s to load, heard at {at}");
        }
        // The first click, at any moment of the tries.
        for click in [3.0, 15.0, 47.0, 80.0, 299.0, 3_600.0, 7_201.0] {
            let mut room = Room::new(0.3, &[]);
            room.click = click;
            let at = heard(&mut room);
            assert!(
                at < click + 0.5,
                "{mood:?}: click at {click}, heard at {at}"
            );
        }
    }
}

/// An hour away with the page standing still, from any moment of a tune's turn, a
/// change or a load: a tune is heard within seconds of the return.
#[test]
fn an_hour_away_leaves_a_tune_playing() {
    for mood in Mood::ALL {
        for then in Mood::ALL {
            for before in [0.05, 0.5, 1.6, 30.0, 206.0, 214.0, 216.5, 240.0, 700.0] {
                let mut room = Room::new(0.9, &[]);
                while room.now < before {
                    room.frame(mood);
                }
                room.now += 3_600.0;
                let back = room.now;
                while room.now < back + 3.5 {
                    room.frame(then);
                }
                for _ in 0..ROOM_FPS * 600 {
                    let loud = room.frame(then);
                    // The first tune may still be coming in as its mood changes.
                    let least = if room.now < back + 6.0 { 0.25 } else { 0.47 };
                    assert!(loud > least, "{mood:?}, {before} s: {} s", room.now - back);
                }
            }
        }
    }
}

/// An hour behind another window with the music's volume at 0: the tunes go on
/// one after the other all the while, so there is one as both are over.
#[test]
fn an_hour_muted_and_unseen_leaves_a_tune_playing() {
    let mut h = in_the_world();
    open(&mut h, "settings");
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    h.system(SystemEvent::FocusLost);
    // Three steps a frame.
    for _ in 0..3_600 * 20 {
        h.frame(&[], 0.05);
    }
    h.system(SystemEvent::FocusGained);
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    h.steps(60 * 5);
    assert!(h.ctx().volume(MUSIC) > 0);
    let last = tracks(&h).pop();
    let clock = h.music_clock().map(|clock| clock.cue.clone());
    assert_eq!(clock, last);
    let state = h.game().music();
    assert_eq!(state.target().map(str::to_owned), last);
    assert!(tracks(&h).len() > 12, "{:?}", tracks(&h));
}

/// Behind other windows the page of the web stands still while its music, only
/// muted, plays on: back at the game the same tune goes on, and still gives way
/// before its quiet ending.
#[test]
fn a_return_to_the_window_keeps_the_tune_going() {
    let fight = manifest().pools[Mood::Fight.pool()].clone();
    let mut room = Room::new(0.2, &[]);
    while room.loads.len() < 3 || room.sounding().count() > 1 {
        room.frame(Mood::Fight);
    }
    // The third plays once, and dies away.
    assert!(room.tunes.quiet_ends_ms.contains_key(&fight[2]));
    room.now += 30.0;
    room.frame(Mood::Fight);
    assert_eq!(room.loads, fight[..3]);
    while room.loads.len() < 4 || room.sounding().count() > 1 {
        assert!(room.frame(Mood::Fight) > 0.78, "{} s", room.now);
    }
    assert_eq!(room.loads, fight);
}

#[test]
fn every_tune_with_a_quiet_ending_is_one_of_the_games() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let tunes = Tunes::of(&ctx.game);
    let manifest = manifest();
    assert_eq!((tunes.out_ms, tunes.in_ms), (4_000, 2_000));
    assert_eq!(tunes.quiet_ends_ms.len(), 2);
    for (cue, quiet) in &tunes.quiet_ends_ms {
        // Its turn is once round, and the next is there before the quiet.
        let length = manifest.music[cue].length_ms;
        assert!(tunes.lead_ms(cue) >= quiet + tunes.in_ms, "{cue}");
        let turn = u64::from(length - tunes.lead_ms(cue));
        assert_eq!(tunes.turn_ms(cue, length), turn, "{cue}");
    }
}

/// Says the sounds of `events` in a new world, and gives the frame each is
/// heard on.
fn heard(events: &[Event]) -> Vec<(u64, String)> {
    let fight = events.iter().any(|e| matches!(e, Event::Combat(_)));
    heard_on(if fight { Mood::Fight } else { Mood::Work }, events)
}

/// [`heard`], on a page of `mood`.
fn heard_on(mood: Mood, events: &[Event]) -> Vec<(u64, String)> {
    let mut h = in_the_world();
    let sim = shell(&h).session().sim.clone();
    let mut sounds = Sounds::default();
    sounds.events(&sim, events);
    h.clear_audio();
    let mut out = Vec::new();
    for tick in 0..120 {
        let before = h.sounds().len();
        sounds.frame(h.ctx_mut(), u32::from(tick > 0), mood);
        // The Harness takes down what was asked for as it steps.
        h.steps(1);
        let now = h.sounds().split_off(before);
        out.extend(now.into_iter().map(|cue| (tick, cue)));
    }
    out
}

/// Your blow, and the foe's, each a hit or not.
fn blows(yours: bool, foes: bool) -> [Event; 2] {
    [
        Event::Combat(CombatEvent::Swung {
            hit: yours,
            crit: false,
            blocked: false,
            damage: rules::Ql(0),
        }),
        Event::Combat(CombatEvent::Struck {
            hit: foes,
            crit: false,
            blocked: false,
            damage: rules::Ql(0),
        }),
    ]
}

#[test]
fn two_blows_in_one_step_are_heard_one_after_the_other() {
    for (yours, foes, cues) in [
        (true, true, ["hit", "hurt"]),
        (true, false, ["hit", "swish_foe"]),
        (false, false, ["swish", "swish_foe"]),
    ] {
        let heard = heard(&blows(yours, foes));
        let want = [(0, cues[0].to_owned()), (ANSWER_TICKS, cues[1].to_owned())];
        assert_eq!(heard, want);
    }
    // The foe's alone is heard at once.
    assert_eq!(heard(&blows(true, true)[1..]), [(0, "hurt".to_owned())]);
}

#[test]
fn work_that_stops_by_itself_is_heard_apart_from_a_stop() {
    let stopped = |why| {
        let heard = heard(&[Event::Stopped { why }]);
        heard.into_iter().map(|(_, cue)| cue).collect::<Vec<_>>()
    };
    assert_eq!(stopped(StopReason::BankFull), ["halted", "halted"]);
    assert_eq!(stopped(StopReason::UntilMet), ["stop"]);
    assert_eq!(stopped(StopReason::Died), Vec::<String>::new());
}

#[test]
fn what_is_off_or_locked_says_so_in_place_of_a_click() {
    let mut h = in_the_world();
    // The tree that needs a level.
    h.steps(30);
    h.clear_audio();
    click_hit(&mut h, widget::CARD, 1);
    h.steps(3);
    assert_eq!(h.sounds(), ["ui_denied"]);
    // Forging, with nothing to forge.
    open(&mut h, "smithing");
    h.steps(30);
    h.clear_audio();
    click_hit(&mut h, widget::BUTTON, 0);
    h.steps(3);
    assert_eq!(h.sounds(), ["ui_denied"]);
}

#[test]
fn work_is_heard_as_it_starts_as_its_tool_strikes_and_as_it_stops() {
    let mut h = in_the_world();
    h.clear_audio();
    click_hit(&mut h, widget::CARD, 0);
    h.steps(20);
    let heard = h.sounds();
    for cue in ["ui_select", "start_flint", "start"] {
        assert!(heard.iter().any(|c| c == cue), "{cue}: {heard:?}");
    }
    h.steps(60 * 20);
    let heard = h.sounds();
    assert!(
        heard.iter().any(|c| c == "chop" || c == "botched"),
        "{heard:?}"
    );
    h.clear_audio();
    click_hit(&mut h, widget::CARD, 0);
    h.steps(5);
    assert!(h.sounds().iter().any(|c| c == "stop"), "{:?}", h.sounds());
}

#[test]
fn a_sale_rings_and_a_click_on_nothing_is_silent() {
    let mut h = in_the_world();
    open(&mut h, "shop");
    h.steps(30);
    h.clear_audio();
    h.click(1000, 712);
    h.steps(3);
    assert_eq!(h.sounds(), Vec::<String>::new());
    click_hit(&mut h, widget::OFFER, 0);
    // The picker's Buy.
    click_hit(&mut h, widget::MODAL, 4);
    h.steps(10);
    assert!(h.sounds().iter().any(|c| c == "coin"), "{:?}", h.sounds());
}

#[test]
fn a_switch_silences_a_volume_and_brings_it_back_as_it_was() {
    let mut h = in_the_world();
    open(&mut h, "settings");
    click_volume(&mut h, MUSIC, VolumePart::Notch(4));
    assert_eq!(h.ctx().volume(MUSIC), 40);
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    assert_eq!(h.ctx().volume(MUSIC), 0);
    // It is kept: a game started again on the same settings finds it.
    let kept = h.ctx().settings().volumes.clone();
    assert!(kept.iter().any(|(_, volume)| volume == 40), "{kept:?}");
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    assert_eq!(h.ctx().volume(MUSIC), 40);

    // Turned up by hand while silent, it forgets what it was.
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    click_volume(&mut h, MUSIC, VolumePart::More);
    assert_eq!(h.ctx().volume(MUSIC), 10);
    // Turned all the way down by hand, its switch gives the volume a new
    // player hears.
    click_volume(&mut h, MUSIC, VolumePart::Less);
    assert_eq!(h.ctx().volume(MUSIC), 0);
    click_volume(&mut h, MUSIC, VolumePart::Mute);
    let new = h.ctx().sound_groups().default_volume(MUSIC);
    assert_eq!(Some(h.ctx().volume(MUSIC)), new);
}

#[test]
fn a_volume_is_heard_as_it_moves() {
    let mut h = in_the_world();
    open(&mut h, "settings");
    h.steps(30);
    for (group, cue) in [(WORK, "chop"), (FIGHT, "hit"), (MASTER, "coin")] {
        h.clear_audio();
        click_volume(&mut h, group, VolumePart::Notch(3));
        h.steps(3);
        assert_eq!(h.sounds(), [cue]);
    }
}

#[test]
fn the_credits_open_from_settings_and_a_click_outside_closes_them() {
    let mut h = in_the_world();
    open(&mut h, "settings");
    click_hit(&mut h, widget::BUTTON, settings::CREDITS);
    assert_eq!(h.screens(), ["title", "shell", "credits"]);
    h.steps(10);
    // On the sheet, nothing.
    let (x, y) = hit_px(&h, widget::MODAL, hit::BOX).unwrap_or_else(|| panic!("no sheet"));
    h.click(x, y);
    assert_eq!(h.screens(), ["title", "shell", "credits"]);
    h.click(3, 3);
    assert_eq!(h.screens(), ["title", "shell"]);
    click_hit(&mut h, widget::BUTTON, settings::CREDITS);
    click_hit(&mut h, widget::MODAL, hit::CLOSE);
    assert_eq!(h.screens(), ["title", "shell"]);
}

#[test]
fn the_game_goes_on_in_silence_behind_other_windows() {
    let policy = game::game().harness().app().background();
    assert!(!policy.pause, "the work goes on");
    assert_eq!(policy.audio, shuyi::ui::settings::BackgroundAudio::Mute);
}
