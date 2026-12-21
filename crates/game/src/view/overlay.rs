//! What the shell shows over its page (architecture §13.6, §13.8): the
//! toasts, the gains rising over the work, and the modals. Plain data,
//! built by [`crate::shell::toasts`] and [`crate::shell::modal`] each
//! frame; the skin paints them ([`crate::skin::glyph::toasts`],
//! [`crate::skin::glyph::modal`]) and tests read them.

use serde::Serialize;

use super::ButtonView;
use super::scroll::ScrollView;

/// What a toast is about: each kind can be turned off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum ToastKind {
    /// Items that came into the bank.
    #[default]
    Got,
    /// A skill reached a whole level.
    Level,
    /// Money gained or spent.
    Coins,
    /// A tool broke.
    Broke,
    /// A rare (or better) find.
    Rare,
    /// The work stopped by itself.
    Stopped,
    /// Something asked for could not be done.
    Refused,
    /// A short time away, caught up.
    Away,
}

impl ToastKind {
    /// Every kind, in order.
    pub const ALL: [ToastKind; 8] = [
        ToastKind::Got,
        ToastKind::Level,
        ToastKind::Coins,
        ToastKind::Broke,
        ToastKind::Rare,
        ToastKind::Stopped,
        ToastKind::Refused,
        ToastKind::Away,
    ];
}

/// A toast.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToastView {
    /// What it is about.
    pub kind: ToastKind,
    /// Its words.
    pub text: String,
    /// Ticks since it began or last grew.
    pub age: u32,
    /// The ticks it shows for.
    pub life: u32,
}

/// A gain rising over the work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FloaterView {
    /// Its words (`+0.022230`).
    pub text: String,
    /// Ticks since it began.
    pub age: u32,
    /// The ticks it rises for.
    pub life: u32,
}

/// A modal over the page: its frame's parts, and its body by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ModalView {
    /// Its title, on its top edge.
    pub title: String,
    /// Its close mark, when a click on it or outside the modal closes it
    /// (every modal but the catch-up bar).
    pub close: Option<String>,
    /// Its buttons along its foot, in order: a click on the `i`th is
    /// button `i`.
    pub buttons: Vec<ButtonView>,
    /// The window on its lists, if it has them.
    pub scroll: ScrollView,
    /// What it shows.
    pub body: ModalBody,
}

impl AwayView {
    /// How many lines its lists take: each list its heading and its rows.
    pub fn lines(&self) -> usize {
        self.sections.iter().map(|s| 1 + s.rows.len()).sum()
    }
}

impl ModalView {
    /// Whether a click outside it or on its close mark closes it.
    pub fn closable(&self) -> bool {
        self.close.is_some()
    }
}

/// What a modal shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum ModalBody {
    /// Away time being simulated.
    CatchingUp(CatchingUpView),
    /// What happened while the player was away.
    Away(AwayView),
    /// A yes or no question.
    Confirm(ConfirmView),
    /// How many.
    Quantity(QuantityView),
    /// The bank is full: its lines.
    StorageFull(Vec<String>),
}

impl Default for ModalBody {
    fn default() -> Self {
        ModalBody::StorageFull(Vec::new())
    }
}

/// The catch-up bar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct CatchingUpView {
    /// Steps simulated.
    pub done: u64,
    /// Steps credited.
    pub total: u64,
    /// How far, in words (`20m 00s of 1h 00m`).
    pub note: String,
}

/// The away report: "While you were away".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AwayView {
    /// The steps away: those simulated and those past the cap.
    pub away_steps: u64,
    /// The steps simulated.
    pub simulated_steps: u64,
    /// The steps of Rested earned.
    pub rested_steps: u64,
    /// The lines above the lists: the time away and simulated, what ran
    /// and when and why it stopped, attempts, Rested, deaths, coins,
    /// sparks and rare finds.
    pub summary: Vec<String>,
    /// The lists: skills, characteristics, items in and out, food eaten,
    /// kills, tools broken (each only when it has a row).
    pub sections: Vec<AwaySection>,
}

/// A list of the away report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AwaySection {
    /// Its id: `skills`, `chars`, `got`, `used`, `eaten`, `kills`,
    /// `broke`.
    pub id: String,
    /// Its heading.
    pub title: String,
    /// Its rows.
    pub rows: Vec<AwayRow>,
}

/// A row of the away report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AwayRow {
    /// The skill's, item's or creature's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The value, in words: `12.004100 → 14.551200`, `48 · QL 23.41`.
    pub value: String,
    /// A note: the whole points crossed (`+2`), else empty.
    pub note: String,
    /// The raw numbers: a skill's points before and after; a stack's
    /// count and average quality (raw); a count and 0.
    pub raw: (i64, i64),
}

/// A yes or no question: Yes, then No.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ConfirmView {
    /// The question.
    pub question: String,
}

/// How many: −10, −1, +1, +10, the most, then OK and Cancel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct QuantityView {
    /// The count picked.
    pub count: u32,
    /// The most it can be.
    pub max: u32,
    /// The count, in words.
    pub count_text: String,
}

/// The log's lines, newest first (the log page's body).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LogView {
    /// Its heading.
    pub title: String,
    /// Each line, newest first.
    pub lines: Vec<String>,
    /// What it says when it has no line.
    pub empty: String,
}
