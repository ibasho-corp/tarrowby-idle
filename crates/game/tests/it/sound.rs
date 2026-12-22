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
use game::sound::{Mood, SETTLE_TICKS, WORK, phrase};
use game::view::sidebar::RowKind;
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

/// How many frames the music takes to follow the page.
fn settle() -> u32 {
    u32::try_from(SETTLE_TICKS).unwrap_or(u32::MAX) + 2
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
    let bundle = game::game().bundle();
    let mut tracks = bundle.files_under("music");
    tracks.retain(|path| Path::new(path).extension().is_some_and(|e| e == "ogg"));
    // A build on the public files has none, nor one at a pin before them:
    // it plays without music.
    if tracks.is_empty() {
        return;
    }
    for (id, cue) in &manifest().music {
        let path = format!("music/{}", cue.file);
        let bytes = bundle.bytes(&path).unwrap_or_else(|| panic!("no {path}"));
        assert!(bundle.is_private(&bundle.display_path(&path)), "{path}");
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
    // Every work of the list is on a sheet, its licence with its address.
    let mut screen = 0;
    for column in &CreditsScreen::default().view(&ctx).columns {
        for line in column {
            if let CreditLine::Work(work) = line {
                screen += 1;
                assert!(!work.license.is_empty() && !work.license.starts_with("credits."));
            }
        }
    }
    assert_eq!(screen, shown.len(), "the credits are one sheet for now");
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

    // A look at the bank, and back: the tune goes on.
    open(&mut h, "bank");
    h.steps(20);
    open(&mut h, "woodcutting");
    h.steps(settle());
    assert_eq!(tracks(&h).last(), work.first());

    // Staying there changes it, and going back brings the pool's next.
    open(&mut h, "bank");
    h.steps(settle());
    assert_eq!(tracks(&h).last(), pool(Mood::Home).first());
    open(&mut h, "combat");
    h.steps(settle());
    assert_eq!(tracks(&h).last(), pool(Mood::Fight).first());
    open(&mut h, "woodcutting");
    h.steps(settle());
    assert_eq!(tracks(&h).last(), work.get(1));

    // One tune gives way to another over its fade, both sounding.
    assert!(manifest.music_overlap && manifest.music_fade_in_ms > 0);
}

#[test]
fn a_track_gives_way_to_its_pools_next() {
    let mut h = in_the_world();
    // More than the longest a track plays.
    for _ in 0..20 {
        h.steps(1_000);
    }
    let work = &manifest().pools[Mood::Work.pool()];
    let heard = tracks(&h);
    assert!(heard.ends_with(&work[..2]), "{heard:?}");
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
    for (group, cue) in [(WORK, "chop"), (MASTER, "coin")] {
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
