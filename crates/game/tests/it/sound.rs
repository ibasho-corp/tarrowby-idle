//! What is heard (`game::sound`, `files/audio.ron`): the cues each thing
//! asks for, the music following the page, the volumes and their switches,
//! and the credits the tracks' licences ask for. Read from the Harness's
//! audio requests, never from a sound card.

use std::collections::BTreeSet;
use std::path::Path;

use game::credits::{self, CreditLine, CreditsScreen};
use game::pages::settings::{self, VolumePart};
use game::shell::Shell;
use game::shell::modal::hit;
use game::skin::widget;
use game::sound::{
    ANSWER_TICKS, CALM_TICKS, FIGHT, LEAVE_TICKS, Mood, QUIET_TICKS, SETTLE_TICKS, Sounds, WORK,
    phrase,
};
use game::view::sidebar::RowKind;
use rules::combat::CombatEvent;
use rules::event::{Event, StopReason};
use rules::grove::GroveEvent;
use shuyi::assets::audio::{AudioManifest, track_length_ms};
use shuyi::prelude::GameData;
use shuyi::ui::audio::AudioRequest;
use shuyi::ui::audio::groups::{MASTER, MUSIC};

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
fn a_track_gives_way_to_its_pools_next_after_a_silence() {
    let mut h = in_the_world();
    // Every frame counts one tick here: when the music stops, and starts.
    let stops = |h: &H| {
        let all = h.audio_requests().into_iter();
        all.filter(|r| matches!(r, AudioRequest::StopMusic)).count()
    };
    let mut ticks = 0;
    while stops(&h) == 0 {
        h.steps(100);
        ticks += 100;
        assert!(ticks < 20_000, "it never ends");
    }
    // At least the three and a half minutes of a turn.
    assert!(ticks > 12_000, "{ticks}");
    let work = &manifest().pools[Mood::Work.pool()];
    assert_eq!(tracks(&h).last(), work.first());
    let quiet = u32::try_from(QUIET_TICKS).unwrap();
    for _ in 0..10 {
        h.steps((quiet - 200) / 10);
    }
    assert_eq!(tracks(&h).last(), work.first());
    h.steps(300);
    assert_eq!((tracks(&h).last(), stops(&h)), (work.get(1), 1));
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
