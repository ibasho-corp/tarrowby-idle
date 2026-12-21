//! The shell's views (architecture §13.6, ADR-0008): plain data built from
//! the world and the shell's own state each frame, which a skin paints and
//! tests read. Nothing here knows how it looks.
//!
//! [`ShellView`] is the whole frame: the sidebar ([`sidebar`]), the header
//! and its active strip ([`header`]), the page, the help row, the toasts,
//! a modal and where the keys' focus is. Each page's body has its own
//! variant of [`PageView`], filled by its page ticket (`pages/<page>.rs`);
//! until then a body is empty. `play.ron` reads these at `/scene/data/...`
//! through the tools' scene (`stages::tools`).

pub mod header;
pub mod sidebar;

use serde::Serialize;
use shuyi::prelude::text::{StyledText, TextRole};

pub use header::HeaderView;
pub use sidebar::SidebarView;

/// Everything the shell shows in one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ShellView {
    /// The pages by group, and the characteristics at its foot.
    pub sidebar: SidebarView,
    /// The page's title line and the active strip.
    pub header: HeaderView,
    /// The page's body.
    pub page: PageView,
    /// The keys of what can be done now, keys named from the keymap.
    pub help: Vec<HelpSpan>,
    /// The toasts, oldest first (ticket 0405).
    pub toasts: Vec<ToastView>,
    /// The modal over the page, if one is open (ticket 0405).
    pub modal: Option<ModalView>,
    /// Where the keys' focus is.
    pub focus: FocusView,
}

/// A page's body, by its layout. Every kind is declared now; each page
/// ticket fills its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum PageView {
    /// A grid of action cards (ticket 0404).
    Cards(CardsView),
    /// A recipe list and its detail (ticket 0404).
    Workbench(WorkbenchView),
    /// A sheet of passive skills (ticket 0407).
    Sheet(SheetView),
    /// Areas, foes and the fight (ticket 0407).
    Combat(CombatView),
    /// The bank (ticket 0406).
    Bank(BankView),
    /// The shop (ticket 0406).
    Shop(ShopView),
    /// Projects and stations.
    Homestead(HomesteadView),
    /// Farm plots.
    Plots(PlotsView),
    /// Animal pens.
    Pens(PensView),
    /// A deity's shrine.
    Shrine(ShrineView),
    /// Meditation paths.
    Meditation(MeditationView),
    /// Cooking.
    Kitchen(KitchenView),
    /// The character (ticket 0407).
    Character(CharacterView),
    /// The log.
    Log(LogView),
    /// The settings (ticket 0407).
    Settings(SettingsView),
    /// Where things come from and go.
    Almanac(AlmanacView),
}

impl Default for PageView {
    fn default() -> Self {
        PageView::Cards(CardsView::default())
    }
}

/// Declares the page bodies no ticket has filled yet: empty.
macro_rules! empty_views {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
            #[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
            pub struct $name {}
        )*
    };
}

pub use crate::pages::cards::CardsView;
pub use crate::pages::workbench::WorkbenchView;

empty_views! {
    /// A skill sheet's body.
    SheetView;
    /// The combat page's body.
    CombatView;
    /// The bank's body.
    BankView;
    /// The shop's body.
    ShopView;
    /// The homestead's body.
    HomesteadView;
    /// The plots' body.
    PlotsView;
    /// The pens' body.
    PensView;
    /// The shrine's body.
    ShrineView;
    /// The meditation page's body.
    MeditationView;
    /// The kitchen's body.
    KitchenView;
    /// The character page's body.
    CharacterView;
    /// The log's body.
    LogView;
    /// The settings' body.
    SettingsView;
    /// The almanac's body.
    AlmanacView;
    /// A modal's away report (ticket 0405).
    AwayView;
    /// A modal's question (ticket 0405).
    ConfirmView;
    /// A modal's count picker (ticket 0405).
    QuantityView;
    /// An item's menu (ticket 0405).
    ItemMenuView;
}

/// A modal over the page (ticket 0405 fills them).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum ModalView {
    /// Away time being simulated: steps done of steps credited.
    CatchingUp {
        /// Steps simulated.
        done: u64,
        /// Steps credited.
        total: u64,
    },
    /// What happened while the player was away.
    Away(AwayView),
    /// A yes or no question.
    Confirm(ConfirmView),
    /// How many.
    Quantity(QuantityView),
    /// What can be done with an item.
    ItemMenu(ItemMenuView),
    /// The bank is full.
    StorageFull,
}

/// A toast (ticket 0405 fills them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToastView {
    /// Its words.
    pub text: String,
}

/// A gain rising over the active card (ticket 0405 fills them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FloaterView {
    /// Its words.
    pub text: String,
    /// Ticks since it began.
    pub age: u16,
}

/// An icon by id: the skin decides whether it is a glyph or a sprite.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct IconRef {
    /// Its id (`files/skin/glyphs.ron`, and a picture skin's icons).
    pub id: String,
    /// A palette role to draw it in, instead of its own.
    pub ink: Option<String>,
}

impl IconRef {
    /// The icon `id` in its own ink.
    pub fn new(id: impl Into<String>) -> Self {
        IconRef {
            id: id.into(),
            ink: None,
        }
    }
}

/// A skill or characteristic level: whole points and millionths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Level {
    /// The whole points: what unlocks key off.
    pub whole: u8,
    /// The millionths above them, `0..1_000_000`.
    pub micro: u32,
}

impl Level {
    /// The millionths in one point.
    pub const SCALE: u32 = rules::units::Pts::SCALE;

    /// The level of `points`.
    pub fn of(points: rules::units::Pts) -> Level {
        Level {
            whole: points.whole(),
            micro: points.0 % Self::SCALE,
        }
    }

    /// Its whole points and two decimals, with `mark` between (`20.41`).
    pub fn two_decimals(self, mark: &str) -> String {
        format!("{}{mark}{:02}", self.whole, self.micro / 10_000)
    }
}

/// A stack in the bank, as a chip (filled by the page tickets).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StackChip {
    /// The item's icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many, short.
    pub count: String,
    /// Its quality.
    pub ql: String,
}

/// A tool, as a chip (filled by the page tickets).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToolChip {
    /// The tool's icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// Its quality.
    pub ql: String,
    /// Its damage, in whole points.
    pub damage: u8,
}

/// A button (filled by the page tickets).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ButtonView {
    /// Its words.
    pub label: String,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// Whether it has the keys' focus.
    pub focused: bool,
}

/// A tab of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TabView {
    /// Its id, unique on its page.
    pub id: String,
    /// Its words.
    pub label: String,
    /// Whether it is the tab shown.
    pub current: bool,
}

/// One run of the help row's words: plain, or a key the player pressed
/// for an action (named from their keymap, never written in code).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HelpSpan {
    /// The words.
    pub text: String,
    /// Whether they name a key.
    pub key: bool,
}

/// The spans of `line`.
pub fn help_spans(line: &StyledText) -> Vec<HelpSpan> {
    line.spans()
        .iter()
        .map(|span| HelpSpan {
            text: span.text.clone(),
            key: matches!(span.role, Some(TextRole::Key | TextRole::Arrows)),
        })
        .collect()
}

/// The parts of the shell the keys' focus moves between.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum FocusRegion {
    /// The sidebar's rows.
    Sidebar,
    /// The page's tabs.
    Tabs,
    /// The page's body.
    #[default]
    Body,
    /// The page's detail pane.
    Detail,
    /// A modal.
    Modal,
}

/// Where the keys' focus is: a region, and the row or item in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FocusView {
    /// The region.
    pub region: FocusRegion,
    /// The row or item in it.
    pub index: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::units::Pts;

    #[test]
    fn a_level_splits_whole_points_and_millionths() {
        let level = Level::of(Pts(43_271_654));
        assert_eq!(
            level,
            Level {
                whole: 43,
                micro: 271_654
            }
        );
        assert_eq!(level.two_decimals("."), "43.27");
        assert_eq!(Level::of(Pts(20_041_000)).two_decimals(","), "20,04");
        assert_eq!(Level::of(Pts::MAX).two_decimals("."), "100.00");
    }
}
