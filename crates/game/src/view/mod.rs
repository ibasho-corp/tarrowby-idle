//! The shell's views (architecture §13.6, ADR-0008): plain data built from
//! the world and the shell's own state each frame, which a skin paints and
//! tests read. Nothing here knows how it looks.
//!
//! [`ShellView`] is the whole frame: the sidebar ([`sidebar`]), the header
//! and its active strip ([`header`]), the page and its scroll bar, the hint
//! row, the toasts, a modal and what the pointer is over. Each page's body has its own
//! variant of [`PageView`], filled by its page ticket (`pages/<page>.rs`);
//! until then a body is empty. `play.ron` reads these at `/scene/data/...`
//! through the tools' scene (`stages::tools`).

pub mod header;
pub mod overlay;
pub mod scroll;
pub mod sidebar;
pub mod wheel;
pub mod work;

use serde::Serialize;
use shuyi::ui::frame::{Hit, PxRect};
use shuyi::ui::input::PointerInput;

use crate::pages::almanac::Entry;
pub use crate::pages::bank::BankView;
pub use crate::pages::camps::CampsView;
pub use crate::pages::character::CharacterView;
pub use crate::pages::collection::CollectionView;
pub use crate::pages::combat::CombatView;
pub use crate::pages::hunt::BeastsView;
pub use crate::pages::settings::SettingsView;
pub use crate::pages::sheet::SheetView;
pub use crate::pages::shop::ShopView;
pub use header::HeaderView;
pub use overlay::{FindView, FloaterView, GuideView, LogView, ModalBody, ModalView, ToastView};
pub use scroll::ScrollView;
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
    /// The window on the page's list or grid, if it has one.
    pub scroll: ScrollView,
    /// The window on the list of the page's sheet, and the sheet's place, where
    /// the wheel turns it (not shown).
    #[serde(skip)]
    pub side: (ScrollView, Option<PxRect>),
    /// What a click does on what the pointer is over, in words.
    pub hint: String,
    /// The toasts, oldest first.
    pub toasts: Vec<ToastView>,
    /// The gains rising over the work, oldest first.
    pub floaters: Vec<FloaterView>,
    /// The card of a rare find, until it was looked at.
    pub find: Option<FindView>,
    /// The guide's note, while it has something to say.
    pub guide: Option<GuideView>,
    /// The modal over the page, if one is open.
    pub modal: Option<ModalView>,
    /// What the player came to the page for: it is lit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aim: Option<HoverRef>,
    /// What the pointer is over.
    pub hover: Option<HoverRef>,
    /// Whether the pointer holds it down.
    pub held: bool,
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
    /// The things a trade upgrades (ticket 0221).
    Upgrade(Box<UpgradeView>),
    /// Pits and jars, and what goes in them (ticket 0341).
    Loads(Box<LoadsView>),
    /// The medicine bag (ticket 0342).
    Bag(Box<BagView>),
    /// A sheet of passive skills (ticket 0407).
    Sheet(SheetView),
    /// The kinds of tool, and which one is used (ticket 0667), boxed as the
    /// combat page is.
    Kit(Box<KitView>),
    /// Areas, foes and the fight (ticket 0407), boxed: the largest body.
    Combat(Box<CombatView>),
    /// Great beasts (ticket 0331), boxed as the combat page is.
    Beasts(Box<BeastsView>),
    /// The goblin camp and its chests (ticket 0332), boxed as the combat page is.
    Camps(Box<CampsView>),
    /// The bank (ticket 0406).
    Bank(Box<BankView>),
    /// The shop (ticket 0406).
    Shop(ShopView),
    /// Projects and stations.
    Homestead(HomesteadView),
    /// Farm plots, boxed as the combat page is.
    Plots(Box<PlotsView>),
    /// Animal pens (ticket 0355), boxed as the combat page is.
    Pens(Box<PensView>),
    /// A deity's shrine.
    Shrine(ShrineView),
    /// Meditation paths.
    Meditation(MeditationView),
    /// Finding recipes (ticket 0413), boxed as the combat page is.
    Kitchen(Box<KitchenView>),
    /// The character (ticket 0407).
    Character(CharacterView),
    /// What the character wears and holds (ticket 0322).
    Gear(GearView),
    /// The log.
    Log(LogView),
    /// The settings (ticket 0407), boxed as the combat page is.
    Settings(Box<SettingsView>),
    /// Where things come from and go.
    Almanac(Box<BookView>),
    /// The pets, and what else is gathered for good (ticket 0416).
    Collection(CollectionView),
    /// Treasure caskets and the trail (ticket 0388), boxed as the combat page is.
    Treasure(Box<TreasureView>),
    /// The grove (ticket 0326), boxed as the combat page is.
    Grove(Box<GroveView>),
    /// A page the player can't use yet (ticket 0424), boxed as the combat page
    /// is.
    Closed(Box<ClosedView>),
    /// The roads, on a map of the land (ticket 0227), boxed as the combat
    /// page is.
    Roads(Box<RoadsView>),
}

impl PageView {
    /// The fight the page shows, whole: that of the Places tab, or with a great
    /// beast its own tab's.
    pub fn fight(&self) -> Option<&CombatView> {
        match self {
            PageView::Combat(view) => Some(&**view).filter(|view| view.elsewhere.is_none()),
            PageView::Beasts(view) => view.fight.as_ref(),
            _ => None,
        }
    }

    /// The tabs of a page of work; none for any other.
    pub fn tabs(&self) -> &[TabView] {
        match self {
            PageView::Cards(view) => &view.tabs,
            PageView::Workbench(view) => &view.tabs,
            PageView::Upgrade(view) => &view.tabs,
            PageView::Kitchen(view) => &view.tabs,
            PageView::Grove(view) => &view.tabs,
            PageView::Roads(view) => &view.tabs,
            PageView::Loads(view) => &view.tabs,
            PageView::Bag(view) => &view.tabs,
            PageView::Treasure(view) => &view.tabs,
            PageView::Camps(view) => &view.tabs,
            PageView::Sheet(view) => &view.tabs,
            _ => &[],
        }
    }

    /// The hit of the card or the offer of what has the id `id`, and its row
    /// in the page's grid; none on a page that picks it by itself.
    pub fn find(&self, id: &str) -> Option<(HoverRef, usize)> {
        use crate::skin::widget;
        let (on, at) = match self {
            PageView::Cards(view) => (
                widget::CARD,
                view.cards.iter().position(|c| c.action == id)?,
            ),
            PageView::Shop(view) => (
                widget::OFFER,
                view.offers.iter().position(|o| o.item == id)?,
            ),
            _ => return None,
        };
        let item = u32::try_from(at).ok()?;
        Some((HoverRef { widget: on.0, item }, at))
    }

    /// The same, to mark.
    pub fn tabs_mut(&mut self) -> &mut [TabView] {
        match self {
            PageView::Cards(view) => &mut view.tabs,
            PageView::Workbench(view) => &mut view.tabs,
            PageView::Upgrade(view) => &mut view.tabs,
            PageView::Kitchen(view) => &mut view.tabs,
            PageView::Grove(view) => &mut view.tabs,
            PageView::Roads(view) => &mut view.tabs,
            PageView::Loads(view) => &mut view.tabs,
            PageView::Bag(view) => &mut view.tabs,
            PageView::Treasure(view) => &mut view.tabs,
            PageView::Camps(view) => &mut view.tabs,
            PageView::Sheet(view) => &mut view.tabs,
            _ => &mut [],
        }
    }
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

pub use crate::pages::almanac::book::BookView;
pub use crate::pages::bag::BagView;
pub use crate::pages::cards::CardsView;
pub use crate::pages::closed::ClosedView;
pub use crate::pages::gear::GearView;
pub use crate::pages::grove::GroveView;
pub use crate::pages::homestead::HomesteadView;
pub use crate::pages::kit_list::KitView;
pub use crate::pages::kitchen::KitchenView;
pub use crate::pages::loads::LoadsView;
pub use crate::pages::plots::PlotsView;
pub use crate::pages::ranch::PensView;
pub use crate::pages::roads::RoadsView;
pub use crate::pages::treasure::TreasureView;
pub use crate::pages::upgrade::UpgradeView;
pub use crate::pages::workbench::WorkbenchView;
pub use work::Motion;

empty_views! {
    /// The shrine's body.
    ShrineView;
    /// The meditation page's body.
    MeditationView;
}

/// An icon by id: the skin decides whether it is a glyph or a sprite.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct IconRef {
    /// Its id (`files/skin/glyphs.ron`, and a picture skin's icons).
    pub id: String,
    /// A palette role to draw it in, instead of its own.
    pub ink: Option<String>,
    /// The page of the Almanac that the book on it opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Entry>,
}

impl IconRef {
    /// The icon `id` in its own ink.
    pub fn new(id: impl Into<String>) -> Self {
        IconRef {
            id: id.into(),
            ink: None,
            book: None,
        }
    }

    /// The same with the book that opens `page` on it, if there is one
    /// ([`links`](crate::pages::almanac::links)).
    #[must_use]
    pub fn with_book(self, book: Option<Entry>) -> Self {
        IconRef { book, ..self }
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
    /// The best it has been, in words, while it is worn; else empty.
    pub best: String,
}

/// A button (filled by the page tickets).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ButtonView {
    /// Its words.
    pub label: String,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// Whether it is the one picked, or the one most mean to press.
    pub lit: bool,
}

/// A number that a click lets the player type (`shell/amount.rs`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct NumberView {
    /// What the field shows: the number, in whole digits, or what is typed.
    pub words: String,
    /// The number it is now.
    pub now: u32,
    /// The most it can be.
    pub most: u32,
    /// How many come at once: the number is some times that.
    #[serde(skip)]
    pub pack: u32,
    /// Whether the player types it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub typing: bool,
    /// Whether all of it is marked: the next digit takes its place.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
}

impl NumberView {
    /// The number `now` of `most`, not typed.
    pub fn new(now: u32, most: u32) -> NumberView {
        NumberView {
            words: now.to_string(),
            now,
            most,
            pack: 1,
            ..NumberView::default()
        }
    }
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
    /// What opens it, in words, while nothing on it is open and it waits for
    /// another trade: it has a padlock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// The word that says it is new, until it is looked at; else nothing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
}

/// What the pointer is over: a hit's widget and item
/// ([`crate::skin::widget`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HoverRef {
    /// The hit's widget key.
    pub widget: u16,
    /// The hit's item.
    pub item: u32,
}

impl HoverRef {
    /// What `hit` is of.
    pub fn of(hit: Hit) -> HoverRef {
        HoverRef {
            widget: hit.widget.0,
            item: hit.item,
        }
    }

    /// Whether `pointer` holds down what it is over: its press began there
    /// and goes on.
    pub fn held(pointer: &PointerInput) -> bool {
        let began = pointer.down_at.filter(|_| !pointer.released);
        let on = began.zip(pointer.over);
        on.is_some_and(|((x, y), hit)| hit.rect.contains(x, y))
    }

    /// Whether `hit` is of it.
    pub fn is(self, hit: &Hit) -> bool {
        HoverRef::of(*hit) == self
    }
}

impl ShellView {
    /// Whether the page's rows are several cells tall (cards, slots), so
    /// one is a step of the wheel.
    pub fn rows_are_tall(&self) -> bool {
        matches!(
            self.page,
            PageView::Cards(_)
                | PageView::Bank(_)
                | PageView::Shop(_)
                | PageView::Kitchen(_)
                | PageView::Collection(_)
                | PageView::Almanac(_)
                | PageView::Gear(_)
                | PageView::Pens(_)
        )
    }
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
