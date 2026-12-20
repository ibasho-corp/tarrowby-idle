//! The settings page, minimal (architecture §12, §13.9): the save goes out
//! as a file the player keeps (Export) and comes back in from one
//! (Import, where the platform has a file picker; where a file dropped on
//! the window is heard, a line says so), each toast kind turned on or off,
//! and, where the save lives in the browser's site storage, a line that
//! the browser may clear it. Every control is a button (`BUTTON`); there
//! is no keys row and no way into the engine's Options or Key bindings
//! screens (the game is mouse only, ADR-0011). The full page is ticket
//! T49's.

use serde::Serialize;
use shuyi::ui::input::PointerInput;
use shuyi::ui::platform_facts::{PlatformFacts, StoragePlace};

use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::ButtonView;
use crate::view::overlay::ToastKind;

/// The `BUTTON` item of Export.
pub const EXPORT: u32 = 0;
/// The `BUTTON` item of Import.
pub const IMPORT: u32 = 1;
/// The `BUTTON` item of the first toast kind's switch; the next kinds
/// follow it.
pub const FIRST_TOAST: u32 = 16;

/// What the page said last, by text key: the save went out, or a file
/// was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The save was handed over as a file.
    Exported,
    /// The player was asked for a save file.
    Asked,
}

impl Notice {
    /// Its text key.
    // check-text: not player text, text keys
    pub const fn key(self) -> &'static str {
        match self {
            Notice::Exported => "settings.exported",
            Notice::Asked => "settings.asked",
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
    /// Where a file dropped on the window is heard: that a save file can
    /// be dropped.
    pub drop_hint: Option<String>,
    /// Where the save lives in the browser: that the browser may clear it.
    pub web_note: Option<String>,
    /// What the page said last.
    pub notice: Option<String>,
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
        ToastKind::Broke => "settings.toast.broke",
        ToastKind::Rare => "settings.toast.rare",
        ToastKind::Stopped => "settings.toast.stopped",
        ToastKind::Refused => "settings.toast.refused",
        ToastKind::Away => "settings.toast.away",
    }
}

/// The settings page for the shell's state `ui` on `platform`.
pub fn build(ui: &UiState, text: &Text<'_>, platform: &PlatformFacts) -> SettingsView {
    let button = |key: &str| ButtonView {
        label: text.get(key),
        enabled: true,
        focused: false,
    };
    let toasts = ToastKind::ALL
        .into_iter()
        .map(|kind| {
            let on = !ui.toasts.off.contains(&kind);
            ToastSwitch {
                kind,
                label: text.get(kind_key(kind)),
                on,
                state: text.get(if on { "settings.on" } else { "settings.off" }),
            }
        })
        .collect();
    SettingsView {
        save_title: text.get("settings.save"),
        export: button("settings.export"),
        import: platform.can_pick_files().then(|| button("settings.import")),
        drop_hint: platform.can_drop_files().then(|| text.get("settings.drop")),
        web_note: matches!(platform.storage_place, StoragePlace::Browser { .. })
            .then(|| text.get("settings.web_note")),
        notice: ui.notice.map(|n| text.get(n.key())),
        toasts_title: text.get("settings.toasts"),
        toasts,
    }
}

/// What a click on the settings page asks for.
pub fn input(view: &SettingsView, pointer: &PointerInput) -> Vec<Intent> {
    let Some(hit) = pointer.clicked.filter(|h| h.widget == widget::BUTTON) else {
        return Vec::new();
    };
    match hit.item {
        EXPORT => vec![Intent::Export],
        IMPORT if view.import.is_some() => vec![Intent::Import],
        item => item
            .checked_sub(FIRST_TOAST)
            .and_then(|i| view.toasts.get(usize::try_from(i).ok()?))
            .map_or_else(Vec::new, |switch| vec![Intent::ToggleToast(switch.kind)]),
    }
}
