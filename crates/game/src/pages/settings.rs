//! The settings page (architecture §12, §13.9): each sound group's volume
//! on a bar, louder or quieter by its buttons, by a click on the bar or a
//! drag along it, and silenced or brought back by its switch, all kept in
//! the engine's settings; fullscreen where the game has a window; a picture
//! that fills the window, or one of whole pixels; the save
//! as a file the player keeps (Export), and back in from one (Import,
//! where the platform has a file picker; where a file dropped on the
//! window is heard, a line says so), with a line that the browser may
//! clear it where it lives in the browser's site storage; each toast kind
//! turned on or off; and the way to the credits ([`crate::credits`]).
//! Every control is a `BUTTON`; there is no keys row and no way into the
//! engine's Options or Key bindings screens (the game is mouse only,
//! ADR-0011).

use serde::Serialize;
use shuyi::prelude::{Ctx, GameData};
use shuyi::ui::audio::groups::{MASTER, MUSIC, SFX, UI};
use shuyi::ui::frame::Hit;
use shuyi::ui::frame::console::ScaleMode;
use shuyi::ui::input::PointerInput;
use shuyi::ui::platform_facts::{PlatformFacts, StoragePlace};
use shuyi::ui::settings::MAX_VOLUME;

use crate::Data;
use crate::app_info::APP;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::sound::{FIGHT, WORK};
use crate::text::Text;
use crate::view::ButtonView;
use crate::view::overlay::ToastKind;

/// The `BUTTON` item of Export.
pub const EXPORT: u32 = 0;
/// The `BUTTON` item of Import.
pub const IMPORT: u32 = 1;
/// The `BUTTON` item of the fullscreen switch.
pub const FULLSCREEN: u32 = 2;
/// The `BUTTON` item of the way to the credits.
pub const CREDITS: u32 = 3;
/// The `BUTTON` item of the way to the folder an exported save is in.
pub const OPEN_FOLDER: u32 = 4;
/// The `BUTTON` item of the switch for less movement.
pub const STILL: u32 = 5;
/// The `BUTTON` item of the switch for the guide.
pub const GUIDE: u32 = 6;
/// The `BUTTON` item of the switch for a picture that fills the window.
pub const FILL: u32 = 7;
/// The `BUTTON` item of the first volume's first part; its other parts
/// follow it, and the next volume's are [`VOLUME_PARTS`] on ([`part`]).
pub const FIRST_VOLUME: u32 = 64;
/// How far apart two volumes' parts are.
pub const VOLUME_PARTS: u32 = 16;
/// The volumes: each sound group's id and its words' text key.
// check-text: not player text, text keys
pub const VOLUMES: [(&str, &str); 6] = [
    (MASTER, "settings.volume.master"),
    (MUSIC, "settings.volume.music"),
    (SFX, "settings.volume.sound"),
    (WORK, "settings.volume.work"),
    (FIGHT, "settings.volume.fight"),
    (UI, "settings.volume.ui"),
];
/// A click moves a volume to the next multiple of this, which is what a
/// notch of its bar is worth.
const VOLUME_STEP: u8 = 10;
/// The notches of a volume's bar.
pub const NOTCHES: u8 = MAX_VOLUME / VOLUME_STEP;

/// A part of a volume's row a click reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumePart {
    /// Its switch: silent, or as loud as it was.
    Mute,
    /// A step quieter.
    Less,
    /// A step louder.
    More,
    /// A notch of its bar, from 1 to [`NOTCHES`].
    Notch(u8),
}

/// The `BUTTON` item of `part` of the volume at `row` of [`VOLUMES`].
pub fn part_item(row: usize, part: VolumePart) -> u32 {
    let row = u32::try_from(row).unwrap_or(0) * VOLUME_PARTS + FIRST_VOLUME;
    row + match part {
        VolumePart::Mute => 0,
        VolumePart::Less => 1,
        VolumePart::More => 2,
        VolumePart::Notch(n) => 2 + u32::from(n),
    }
}

/// The volume's row and part of a `BUTTON` item, if it is one's.
pub fn part_of(item: u32) -> Option<(usize, VolumePart)> {
    let at = item.checked_sub(FIRST_VOLUME)?;
    let row = usize::try_from(at / VOLUME_PARTS).ok()?;
    let part = match at % VOLUME_PARTS {
        0 => VolumePart::Mute,
        1 => VolumePart::Less,
        2 => VolumePart::More,
        n => VolumePart::Notch(u8::try_from(n - 2).ok().filter(|n| *n <= NOTCHES)?),
    };
    (row < VOLUMES.len()).then_some((row, part))
}

/// The `BUTTON` item of the first toast kind's switch; the next kinds
/// follow it.
pub const FIRST_TOAST: u32 = 16;

/// What the page said last: where the save went, or that a file was asked
/// for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The save was written as this file, in the exports folder.
    Exported(String),
    /// The browser downloads the save.
    Downloaded,
    /// The save couldn't be handed over.
    ExportFailed,
    /// The player was asked for a save file.
    Asked,
}

impl Notice {
    /// Its words.
    fn words(&self, text: &Text<'_>) -> String {
        match self {
            Notice::Exported(file) => text.ctx().text_with("settings.exported", &[("file", file)]),
            Notice::Downloaded => text.get("settings.downloaded"),
            Notice::ExportFailed => text.get("settings.export_failed"),
            Notice::Asked => text.get("settings.asked"),
        }
    }
}

/// A toast kind's switch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToastSwitch {
    /// The kind.
    pub kind: ToastKind,
    /// Its words.
    pub label: String,
    /// Whether toasts of the kind show.
    pub on: bool,
    /// The switch's state, as words.
    pub state: String,
}

/// A switch of the picture.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PictureSwitch {
    /// Its words.
    pub label: String,
    /// Whether it is on.
    pub on: bool,
    /// The switch's state, as words.
    pub state: String,
}

/// A volume.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct VolumeRow {
    /// Its words.
    pub label: String,
    /// How loud it is.
    pub value: u8,
    /// How loud it can be.
    pub of: u8,
    /// How loud it is, as text.
    pub text: String,
    /// Its switch's state, as words: heard, or silent.
    pub state: String,
}

/// The settings page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct SettingsView {
    /// The save part's heading.
    pub save_title: String,
    /// Export the save as a file.
    pub export: ButtonView,
    /// Import a save file, where the platform can pick one.
    pub import: Option<ButtonView>,
    /// Open the folder the save was just exported to.
    pub folder: Option<ButtonView>,
    /// Where a file dropped on the window is heard: that a save file can
    /// be dropped.
    pub drop_hint: Option<String>,
    /// Where the save lives in the browser: that the browser may clear it.
    pub web_note: Option<String>,
    /// What the page said last.
    pub notice: Option<String>,
    /// The sound part's heading.
    pub sound_title: String,
    /// Each volume of [`VOLUMES`].
    pub volumes: Vec<VolumeRow>,
    /// The track playing now and who made it, if one is.
    pub playing: Option<String>,
    /// The picture part's heading.
    pub display_title: String,
    /// Fullscreen, where the game has a window.
    pub fullscreen: Option<PictureSwitch>,
    /// A picture as large as the window has room for, or whole pixels only.
    pub fill: PictureSwitch,
    /// Less movement.
    pub still: PictureSwitch,
    /// The guide.
    pub guide: PictureSwitch,
    /// The credits part's heading.
    pub credits_title: String,
    /// The way to the credits.
    pub credits: ButtonView,
    /// What is in them.
    pub credits_note: String,
    /// The version of the game, to name in a report.
    pub version: String,
    /// The toasts part's heading.
    pub toasts_title: String,
    /// Each toast kind's switch.
    pub toasts: Vec<ToastSwitch>,
}

/// The text key of `kind`'s switch.
// check-text: not player text, text keys
const fn kind_key(kind: ToastKind) -> &'static str {
    match kind {
        ToastKind::Got => "settings.toast.got",
        ToastKind::Level => "settings.toast.level",
        ToastKind::Coins => "settings.toast.coins",
        ToastKind::Rare => "settings.toast.rare",
        ToastKind::Stopped => "settings.toast.stopped",
        ToastKind::Refused => "settings.toast.refused",
        ToastKind::Away => "settings.toast.away",
        ToastKind::Homestead => "settings.toast.homestead",
    }
}

/// The settings page for the shell's state `ui` on `platform`.
pub fn build(ui: &UiState, text: &Text<'_>, platform: &PlatformFacts) -> SettingsView {
    let button = |key: &str| ButtonView {
        label: text.get(key),
        enabled: true,
        lit: false,
    };
    let ctx = text.ctx();
    let state = |on: bool| text.get(if on { "settings.on" } else { "settings.off" });
    let fullscreen = platform.windowed.then(|| PictureSwitch {
        label: text.get("settings.fullscreen"),
        on: ctx.settings().fullscreen,
        state: state(ctx.settings().fullscreen),
    });
    let volumes = VOLUMES
        .into_iter()
        .map(|(group, key)| {
            let value = ctx.volume(group);
            VolumeRow {
                label: text.get(key),
                value,
                of: MAX_VOLUME,
                text: ctx.text_with("settings.volume", &[("value", &value)]),
                state: text.get(if value > 0 {
                    "settings.heard"
                } else {
                    "settings.muted"
                }),
            }
        })
        .collect();
    let toasts = ToastKind::ALL
        .into_iter()
        .map(|kind| {
            let on = !ui.toasts.off.contains(&kind);
            ToastSwitch {
                kind,
                label: text.get(kind_key(kind)),
                on,
                state: state(on),
            }
        })
        .collect();
    SettingsView {
        save_title: text.get("settings.save"),
        export: button("settings.export"),
        import: platform.can_pick_files().then(|| button("settings.import")),
        folder: matches!(ui.notice, Some(Notice::Exported(_)))
            .then(|| button("settings.open_folder")),
        drop_hint: platform.can_drop_files().then(|| text.get("settings.drop")),
        web_note: matches!(platform.storage_place, StoragePlace::Browser { .. })
            .then(|| text.get("settings.web_note")),
        notice: ui.notice.as_ref().map(|n| n.words(text)),
        sound_title: text.get("settings.sound"),
        volumes,
        playing: playing(ctx),
        display_title: text.get("settings.display"),
        fullscreen,
        fill: PictureSwitch {
            label: text.get("settings.fill"),
            on: ctx.scale_mode() == ScaleMode::Fit,
            state: state(ctx.scale_mode() == ScaleMode::Fit),
        },
        still: PictureSwitch {
            label: text.get("settings.still"),
            on: ui.still,
            state: state(ui.still),
        },
        guide: PictureSwitch {
            // check-text: not player text, text keys
            label: text.get(if ui.guide.finished() {
                "settings.guide_done"
            } else {
                "settings.guide"
            }),
            on: !ui.guide.kept.away,
            state: state(!ui.guide.kept.away),
        },
        credits_title: text.get("settings.credits_title"),
        credits: button("settings.credits"),
        credits_note: text.get("settings.credits_note"),
        version: ctx.text_with("settings.version", &[("version", &APP.version)]),
        toasts_title: text.get("settings.toasts"),
        toasts,
    }
}

/// The track that sounds now, by its credit; none in silence, for a
/// player who silenced it, or for a track of our own.
fn playing(ctx: &Ctx<Data>) -> Option<String> {
    if ctx.volume(MASTER) == 0 || ctx.volume(MUSIC) == 0 {
        return None;
    }
    let clock = ctx.music_clock.as_ref()?;
    let manifest = ctx.game.audio_manifest();
    let id = manifest.music.get(&clock.cue)?.credit.ids().first()?;
    let credit = manifest.credits.get(id)?;
    Some(ctx.text_with(
        "settings.playing",
        &[("title", &credit.title), ("author", &credit.author)],
    ))
}

/// What `part` of the volume at `row` asks for.
fn volume(view: &SettingsView, (row, part): (usize, VolumePart)) -> Option<Intent> {
    let now = view.volumes.get(row)?;
    // To the next tenth, whatever it starts from.
    let to = match part {
        VolumePart::Mute => return Some(Intent::Mute(row)),
        VolumePart::Less => now.value.saturating_sub(1) / VOLUME_STEP * VOLUME_STEP,
        VolumePart::More => (now.value / VOLUME_STEP + 1).saturating_mul(VOLUME_STEP),
        VolumePart::Notch(n) => n.saturating_mul(VOLUME_STEP),
    };
    let to = to.min(now.of);
    (to != now.value).then_some(Intent::Volume(row, to))
}

/// The notch of a volume's bar the pointer holds, its press begun on the
/// same bar's height: a drag along the bar.
fn dragged(pointer: &PointerInput) -> Option<(usize, VolumePart)> {
    let (_, from) = pointer.down_at?;
    let on: Hit = pointer.over.filter(|h| h.widget == widget::BUTTON)?;
    let level = (on.rect.y..on.rect.y + on.rect.h).contains(&from);
    part_of(on.item).filter(|(_, part)| level && matches!(part, VolumePart::Notch(_)))
}

/// What the pointer asks of the settings page: a click, or a volume's bar
/// dragged.
pub fn input(view: &SettingsView, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(notch) = dragged(pointer) {
        return volume(view, notch).into_iter().collect();
    }
    let Some(hit) = pointer.clicked.filter(|h| h.widget == widget::BUTTON) else {
        return Vec::new();
    };
    if let Some(part) = part_of(hit.item) {
        return volume(view, part).into_iter().collect();
    }
    match hit.item {
        EXPORT => vec![Intent::Export],
        IMPORT if view.import.is_some() => vec![Intent::Import],
        FULLSCREEN => view
            .fullscreen
            .iter()
            .map(|switch| Intent::Fullscreen(!switch.on))
            .collect(),
        FILL => vec![Intent::Fill(!view.fill.on)],
        STILL => vec![Intent::Still(!view.still.on)],
        GUIDE => vec![Intent::ShowGuide(!view.guide.on)],
        CREDITS => vec![Intent::Credits],
        OPEN_FOLDER if view.folder.is_some() => vec![Intent::OpenFolder],
        item => item
            .checked_sub(FIRST_TOAST)
            .and_then(|i| view.toasts.get(usize::try_from(i).ok()?))
            .map_or_else(Vec::new, |switch| vec![Intent::SwitchToast(switch.kind)]),
    }
}

/// Where the settings keep how loud a silenced `group` was: beside the
/// volumes, under a name that is no group's, which plays nothing.
fn before(group: &str) -> String {
    // check-text: not player text, a setting's key
    format!("{group}.before_mute")
}

/// Does what `intent` asks of the picture, and keeps it. A setting that can't be
/// written holds until the game closes.
pub fn set_picture(ctx: &mut Ctx<Data>, intent: &Intent) {
    let _ = ctx.change_settings(|s| match intent {
        Intent::Fullscreen(on) => s.fullscreen = *on,
        Intent::Fill(true) => s.scale = Some(ScaleMode::Fit),
        Intent::Fill(false) => s.scale = Some(ScaleMode::Integer),
        _ => {}
    });
}

/// Sets how loud the group at `row` of [`VOLUMES`] plays, and keeps it. A
/// setting that can't be written holds until the game closes.
pub fn set_volume(ctx: &mut Ctx<Data>, row: usize, volume: u8) {
    if let Some((group, _)) = VOLUMES.get(row) {
        ctx.preview_volume(group, volume);
        ctx.preview_settings(|s| {
            s.volumes.remove(&before(group));
        });
        let _ = ctx.keep_settings();
    }
}

/// Silences the group at `row` of [`VOLUMES`], or brings it back as loud
/// as it was (as a new player hears it, if the player turned it all the
/// way down by hand).
pub fn mute(ctx: &mut Ctx<Data>, row: usize) {
    let Some((group, _)) = VOLUMES.get(row) else {
        return;
    };
    let now = ctx.volume(group);
    if now == 0 {
        let was = ctx.settings().volumes.get(&before(group));
        let new = ctx.sound_groups().default_volume(group);
        set_volume(ctx, row, was.or(new).unwrap_or(MAX_VOLUME));
    } else {
        ctx.preview_volume(group, 0);
        ctx.preview_settings(|s| s.volumes.set(&before(group), now));
        let _ = ctx.keep_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volumes_parts_round_trip_their_items() {
        let mut parts = vec![VolumePart::Mute, VolumePart::Less, VolumePart::More];
        parts.extend((1..=NOTCHES).map(VolumePart::Notch));
        for row in 0..VOLUMES.len() {
            for part in &parts {
                assert_eq!(part_of(part_item(row, *part)), Some((row, *part)));
            }
        }
        for item in [
            EXPORT,
            IMPORT,
            FULLSCREEN,
            CREDITS,
            OPEN_FOLDER,
            STILL,
            GUIDE,
            FILL,
            FIRST_TOAST,
        ] {
            assert_eq!(part_of(item), None);
        }
        assert_eq!(part_of(part_item(VOLUMES.len(), VolumePart::Mute)), None);
    }
}
