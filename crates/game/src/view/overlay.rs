//! What the shell shows over its page (architecture §13.6, §13.8): the
//! toasts, the gains rising over the work, and the modals. Plain data,
//! built by [`crate::shell::toasts`] and [`crate::shell::modal`] each
//! frame; the skin paints them ([`crate::skin::glyph::toasts`],
//! [`crate::skin::glyph::modal`]) and tests read them.

use serde::Serialize;

use super::scroll::ScrollView;
use super::{ButtonView, HoverRef, IconRef, NumberView, TabView};
use crate::pages::Place;
use crate::pages::almanac::Entry;
use crate::pages::bank::Fact;
use crate::pages::need::NeedView;
use crate::shell::intent::Intent;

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
    /// A rare (or better) find.
    Rare,
    /// The work stopped by itself.
    Stopped,
    /// Something asked for could not be done.
    Refused,
    /// A short time away, caught up.
    Away,
    /// News of a station: one built, one full, a fire gone out.
    Homestead,
}

impl ToastKind {
    /// Every kind, in order.
    pub const ALL: [ToastKind; 8] = [
        ToastKind::Got,
        ToastKind::Level,
        ToastKind::Coins,
        ToastKind::Rare,
        ToastKind::Stopped,
        ToastKind::Refused,
        ToastKind::Away,
        ToastKind::Homestead,
    ];

    /// Its own name, which what is stored knows it by.
    // check-text: not player text, ids
    pub const fn id(self) -> &'static str {
        match self {
            ToastKind::Got => "got",
            ToastKind::Level => "level",
            ToastKind::Coins => "coins",
            ToastKind::Rare => "rare",
            ToastKind::Stopped => "stopped",
            ToastKind::Refused => "refused",
            ToastKind::Away => "away",
            ToastKind::Homestead => "homestead",
        }
    }
}

/// A toast.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ToastView {
    /// What it is about.
    pub kind: ToastKind,
    /// Its picture.
    pub icon: IconRef,
    /// Its words, cut where they have no room.
    pub text: String,
    /// What stands after them whole: a quality.
    pub tail: String,
    /// More of it under the words, the first a link: a click on the toast
    /// goes there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// The copper coins gained or spent, if that is what it is about.
    pub copper: Option<i64>,
    /// Ticks since it began or last grew.
    pub age: u32,
    /// The ticks it shows for.
    pub life: u32,
}

/// A gain rising over the work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FloaterView {
    /// Its words (`+0.0222 Woodcutting`).
    pub text: String,
    /// Whether it is of an attempt that failed.
    pub failed: bool,
    /// Ticks since it began.
    pub age: u32,
    /// The ticks it rises for.
    pub life: u32,
}

/// Something found rare: the card over the page's head, or the body of a
/// better one's modal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FindView {
    /// Its picture.
    pub icon: IconRef,
    /// Its rarity: 1 rare, 2 masterwork, 3 fabled.
    pub rarity: u8,
    /// Its name with its tier (`Rare birch log`).
    pub name: String,
    /// What it does.
    pub line: String,
    /// See it, and for what some recipe takes Use it.
    pub buttons: Vec<ButtonView>,
}

/// A recipe a rare thing goes in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UseRow {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// The chance that one unit passes its tier on, in words.
    pub note: String,
    /// Why it can't be done now, if it can't.
    pub lacks: Option<String>,
    /// The action's dense id, for its intent (not shown).
    #[serde(skip)]
    pub action: u16,
}

/// The recipes a rare thing goes in: a click goes there with one chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UsesView {
    /// The thing, for commands.
    pub holding: rules::Holding,
    /// What they are, in a line.
    pub about: String,
    /// The recipes.
    pub rows: Vec<UseRow>,
}

/// A thing of a kind that may be used, or not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AllowRow {
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many are held, or that none is, and where it is had: a click on
    /// that goes there.
    pub need: NeedView,
    /// The quality of what is held, and its band.
    pub ql: Option<(String, u8)>,
    /// The level it needs, where each has its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<LevelView>,
    /// Whether it may be used: a switch, lit while on.
    pub switch: ButtonView,
    /// Switches it on and all others off; off itself while that is so. None
    /// where one alone is lit anyway.
    pub only: Option<ButtonView>,
    /// Whether it is what is used now.
    pub used: bool,
    /// Whether it shows bright though its switch is off: it is there to pick.
    pub bright: bool,
}

/// The level something needs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LevelView {
    /// The skill and its level (`Carpentry 22`).
    pub words: String,
    /// Whether it is closed yet: a padlock.
    pub shut: bool,
}

/// Everything that fits a need of any of a kind, a switch each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AllowView {
    /// The page of the Almanac of what is chosen among.
    pub book: Option<Entry>,
    /// What the choice holds for, where no button says it.
    pub about: String,
    /// That nothing is on, or what else a click changes, if so.
    pub warn: Option<String>,
    /// What the buttons on top say, before them.
    pub head: String,
    /// The buttons on top, of what the choice holds for; none where it can't be
    /// another.
    pub scopes: Vec<ButtonView>,
    /// What each of them opens or does.
    #[serde(skip)]
    pub scope_opens: Vec<crate::shell::intent::Intent>,
    /// The things, those held first.
    pub rows: Vec<AllowRow>,
    /// What a click on each row does.
    #[serde(skip)]
    pub acts: Vec<rules::Command>,
    /// The recipe whose sheet a click on each row shows, by its action's id, where it
    /// changes nothing in the world.
    #[serde(skip)]
    pub sheets: Vec<String>,
    /// What each row's "Only this" does.
    #[serde(skip)]
    pub onlys: Vec<rules::Command>,
    /// What each button does; the last only closes.
    #[serde(skip)]
    pub presses: Vec<Vec<crate::shell::intent::Intent>>,
}

/// What a recipe sells as it is made: a line for each thing the player says of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AutoSellView {
    /// The lines.
    pub rows: Vec<AutoSellRow>,
    /// What each of their buttons does, one line's after the other's.
    #[serde(skip)]
    pub acts: Vec<rules::Command>,
}

/// A line of [`AutoSellView`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AutoSellRow {
    /// What it is; empty for more of the line over it.
    pub label: String,
    /// How it stands, where no button says it.
    pub value: String,
    /// The number that the value is, if it can be typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<NumberView>,
    /// The band of the quality that the value is, if it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ql_band: Option<u8>,
    /// Why its buttons can't be pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Its buttons.
    pub buttons: Vec<ButtonView>,
}

/// The guide's note: one small goal, or the one just met.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct GuideView {
    /// The goal's id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// How it is done, in a line.
    pub how: String,
    /// Its icon.
    pub icon: IconRef,
    /// How much of it is done, and how much it asks.
    pub progress: (u64, u64),
    /// The same in words; empty for a goal of one.
    pub count: String,
    /// Whether it was just met.
    pub done: bool,
    /// Ticks since the note began to say this.
    pub age: u32,
    /// Its close mark.
    pub close: String,
    /// What to click next, on the frame: it glows.
    pub target: Option<HoverRef>,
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
    /// The lists told on the left: what came in and went out. The others, what was learned, are on the right.
    // check-text: not player text, the lists' ids
    const THINGS: [&'static str; 11] = [
        "in_use",
        "pets",
        "came",
        "found",
        "hold",
        "homestead",
        "roads",
        "upgraded",
        "got",
        "used",
        "eaten",
    ];

    /// What stands over the rows of `section`: what comes in and goes out is
    /// one list, and so is what was learned.
    fn head<'a>(&'a self, section: &'a AwaySection) -> &'a str {
        match section.id.as_str() {
            "got" | "used" | "eaten" => &self.heads[0],
            "skills" | "chars" => &self.heads[1],
            _ => &section.title,
        }
    }

    /// Its lines, those of things and those of what was learned: each list's
    /// head, then its rows.
    pub fn columns(&self) -> [Vec<AwayLine<'_>>; 2] {
        let lines = |things: bool| {
            let mut lines = Vec::new();
            let mut over = None;
            let mine = |s: &&AwaySection| Self::THINGS.contains(&s.id.as_str()) == things;
            for section in self.sections.iter().filter(mine) {
                let head = self.head(section);
                if over != Some(head) && !section.rows.is_empty() {
                    lines.push(AwayLine::Head(head));
                    over = Some(head);
                }
                lines.extend(section.rows.iter().map(AwayLine::Row));
            }
            lines
        };
        [lines(true), lines(false)]
    }

    /// Whether the things are few enough to stand large, beside a list of
    /// what was learned at least as long: only what came in does, of one kind.
    pub fn haul(&self) -> bool {
        let [things, learned] = self.columns();
        let heads = things.iter().filter(|l| matches!(l, AwayLine::Head(_)));
        let kept = !things
            .iter()
            .any(|l| matches!(l, AwayLine::Row(row) if row.spent));
        // A find has no count to stand large.
        let found = self.sections.iter().any(|s| s.id == "found");
        let rows = things.len().saturating_sub(1);
        !found && kept && heads.count() == 1 && rows * 2 <= learned.len().saturating_sub(1).max(2)
    }

    /// How many lines its longer column has under its first head.
    pub fn lines(&self) -> usize {
        let long = self.columns().iter().map(Vec::len).max().unwrap_or(0);
        long.saturating_sub(1)
    }
}

/// A line of the away report's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwayLine<'a> {
    /// What the rows under it are.
    Head(&'a str),
    /// A row.
    Row(&'a AwayRow),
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
    /// Something found, better than Rare.
    Find(FindView),
    /// The recipes a rare thing goes in.
    Uses(UsesView),
    /// What may be used where any of a kind will do.
    Allow(AllowView),
    /// What a recipe sells as it is made.
    AutoSell(AutoSellView),
    /// A great beast that was beaten.
    Won(WonView),
    /// A pet that came.
    Pet(PetCardView),
}

impl Default for ModalBody {
    fn default() -> Self {
        ModalBody::StorageFull(Vec::new())
    }
}

/// A great beast that was beaten.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct WonView {
    /// Its creature's id.
    pub id: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its place's id, for what is behind it.
    pub place_id: String,
    /// Its name.
    pub name: String,
    /// What it paid, in copper.
    pub coins: u64,
    /// What it left: its icon, how many, and its name.
    pub goods: Vec<(IconRef, String, String)>,
    /// What the first win gives for good, or how often it was beaten.
    pub line: String,
    /// Where all great beasts are told of.
    #[serde(skip)]
    pub tab: Option<Place>,
}

/// A pet that came.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PetCardView {
    /// Its skill's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What animal it is.
    pub kind: String,
    /// Its sentence.
    pub about: String,
    /// What it gives.
    pub gives: String,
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
    /// What ran.
    pub headline: String,
    /// For how long the player was away, in words.
    pub time: String,
    /// Whether the work was still going at the end.
    pub going: bool,
    /// The lines under it: when and why the work stopped, attempts, time
    /// past the cap, Rested, deaths and coins.
    pub summary: Vec<String>,
    /// What stands over the things, and over what was learned.
    pub heads: [String; 2],
    /// The lists: rare finds, things upgraded, items in and out, food eaten,
    /// skills, characteristics (each only when
    /// it has a row).
    pub sections: Vec<AwaySection>,
    /// What its first button does, when the work stopped for want of
    /// something.
    #[serde(skip)]
    pub next: Option<Intent>,
}

/// A list of the away report.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct AwaySection {
    /// Its id: `pets`, `found`, `skills`, `chars`, `got`, `used`, `eaten`, `upgraded`,
    /// `homestead`, `roads`.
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
    /// Its icon.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// What of it, in words: `12.00 → 14.55`, `Quality 23.41`, `used`.
    pub value: String,
    /// How much: `+2.54`, `48`.
    pub note: String,
    /// Its rarity: 0 common to 3 fabled.
    pub rarity: u8,
    /// The raw numbers: a skill's points before and after; a stack's
    /// count and average quality (raw); a count and 0.
    pub raw: (i64, i64),
    /// What it was sold for, in copper, after what of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paid: Option<u64>,
    /// Whether it is gone: used up or eaten.
    pub spent: bool,
    /// What wants something now: a station out of fuel, or with nothing to load.
    /// A click goes there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// Whether a click goes to the bank's hold.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hold: bool,
}

/// A yes or no question: Yes, then No.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ConfirmView {
    /// What it comes to, a line for each number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
    /// The question, or what else there is to know.
    pub question: String,
    /// What it is worth, in copper coins, if it is about a sale.
    pub copper: Option<u64>,
}

/// How many: −10, −1, +1, +10, the most, then OK and Cancel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct QuantityView {
    /// The count picked.
    pub count: u32,
    /// The most it can be.
    pub max: u32,
    /// The count, which can be typed.
    pub number: NumberView,
    /// What that many come to: of bundles, the items and what they pay.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
}

/// A line of the log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LogRow {
    /// What it is about.
    pub kind: ToastKind,
    /// Its picture.
    pub icon: IconRef,
    /// Its words.
    pub text: String,
    /// The copper coins gained or spent, if that is what it is about.
    pub copper: Option<i64>,
    /// What its words are paid for with, in copper, after them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paid: Option<u64>,
    /// The quality of what was gained, and its band.
    pub ql: Option<(String, u8)>,
    /// How long ago, in words.
    pub ago: String,
}

/// The log's lines, newest first (the log page's body).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LogView {
    /// Its heading.
    pub title: String,
    /// Its tabs: a kind of line each.
    pub tabs: Vec<TabView>,
    /// The tab's lines, newest first.
    pub rows: Vec<LogRow>,
    /// What it says when it has no line.
    pub empty: String,
    /// How it gets one.
    pub empty_how: String,
    /// What opens the last report of a time away, once there is one.
    pub last_away: Option<ButtonView>,
    /// The tally's heading.
    pub tally_title: String,
    /// What the visit came to so far.
    pub tally: Vec<Fact>,
}
