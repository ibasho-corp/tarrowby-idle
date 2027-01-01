//! Toasts, floaters and the log (architecture §13.8): what the world's
//! events look like to the player while they play.
//!
//! - **Toasts** at the right of the page's head: one per thing that happened, the same
//!   thing again within [`MERGE_TICKS`] growing the toast already shown
//!   (`+7 birch log, quality 31.20`). Each shows for [`LIFE_TICKS`] ([`LONG_LIFE_TICKS`]
//!   for a rare find); at most [`MAX_TOASTS`] show, the
//!   next waiting for one to leave ([`MAX_WAITING`] at most). None shows
//!   while [`Toasts::hold`] is on, under an open window: what came meanwhile
//!   shows after it, all of it. Each [`ToastKind`] can be turned off; the log
//!   keeps every one.
//! - **Floaters**: each skill gain (`+0.022230`) rises for
//!   [`FLOATER_TICKS`].
//! - **The log**: the latest [`LOG_LINES`] things that happened, for the log
//!   page.
//!
//! Ages count the frame's ticks: a look, never a rule. Nothing here reads
//! the world: [`parts`] turns events into [`Part`]s with their names, and
//! [`Toasts`] keeps them; the words are made when the view is built
//! ([`words`]), so a test of the merging needs no text.

use std::collections::{BTreeSet, VecDeque};

use rules::away::AwayReport;
use rules::combat::CombatEvent;
use rules::event::{Event, StopReason};
use rules::farm::FarmEvent;
use rules::hunt::camps::CampEvent;
use rules::hunt::uniques::BeastEvent;
use rules::ids::{ActionId, ItemId, SkillId, TagId};
use rules::in_use::{Role, Thing};
use rules::medicine::MedicineEvent;
use rules::projects::ProjectEvent;
use rules::rarity::How;
use rules::roads::RoadEvent;
use rules::state::Rarity;
use rules::units::Pts;
use rules::veins::VeinEvent;
use rules::{Holding, ProjectId, Refusal, RoadId, Sim, SpeciesId};
use shuyi::ui::input::PointerInput;

use crate::fmt::{Fmt, STEPS_PER_SECOND};
use crate::pages::allow::{fuel_words, none_to_restore, none_words};
use crate::pages::bank::Fact;
use crate::pages::camps;
use crate::pages::coats;
use crate::pages::draughts;
use crate::pages::gear_facts;
use crate::pages::hunt;
use crate::pages::in_use;
use crate::pages::need::{self, Want};
use crate::pages::picks::band_name;
use crate::pages::plots;
use crate::pages::ranch;
use crate::pages::refusal_text;
use crate::pages::roads;
use crate::pages::upgrade::stuff;
use crate::pages::{
    Place, action_icon, action_name, any_of, item_in_line, item_name, locked_away, opened, some_of,
    tool_name,
};
use crate::skin::pets::PAW;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::overlay::{FloaterView, LogRow, LogView, ToastKind, ToastView};
use crate::view::{ButtonView, IconRef, TabView};

use super::intent::{Intent, ModalOpen, PageRef};
use super::modal::AWAY_CARD_STEPS;
use super::news::{self, Opening};
use super::state::UiState;

/// A part within this many ticks of the toast it matches grows it.
pub const MERGE_TICKS: u32 = 60;
/// How long a toast shows.
pub const LIFE_TICKS: u32 = 180;
/// How long a toast shows that says why something can't be, or is over: it
/// takes reading, and stays while others wait.
pub const READ_TICKS: u32 = 360;
/// How long a rare find's toast shows, and one of gear nothing keeps up.
pub const LONG_LIFE_TICKS: u32 = 600;
/// The most toasts that show at once.
pub const MAX_TOASTS: usize = 2;
/// The most that wait their turn, the oldest forgotten first (the log has
/// it).
pub const MAX_WAITING: usize = 4;
/// How long a floater rises.
pub const FLOATER_TICKS: u32 = 60;
/// The most floaters at once.
pub const MAX_FLOATERS: usize = 6;
/// The lines the log keeps.
pub const LOG_LINES: usize = 100;
/// Among how many of the newest lines what came in finds its own: more
/// than any place gives kinds of thing.
const FINDS_AMONG: usize = 8;

/// Something that happened, with its names, as a toast holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Items came into the bank: how many, and their raw quality summed.
    Got {
        /// The item's name.
        item: String,
        /// How many.
        count: u64,
        /// Their raw quality summed (`count × ql`).
        ql_sum: u64,
    },
    /// A skill reached a whole level.
    Level {
        /// The skill's name.
        skill: String,
        /// The level.
        level: u8,
        /// The names of what it opened.
        new: Vec<String>,
    },
    /// Attempts failed: at what, and how many.
    Failed(String, u32),
    /// Something was bought.
    Bought {
        /// Its name.
        item: String,
        /// How many.
        count: u64,
        /// What it cost, in copper coins.
        copper: u64,
        /// Whether it went to the pantry, not the bank.
        pantry: bool,
    },
    /// Work sold what it made: only the log says it.
    Sold {
        /// Its name.
        item: String,
        /// How many.
        count: u64,
        /// What they paid, in copper coins.
        copper: u64,
    },
    /// A recipe was learned: its name.
    Learned(String),
    /// Pages and skills that can be worked for the first time.
    Opened(Vec<Opening>),
    /// Something of the hunt, in words: a place or a great beast that can be
    /// fought, an alpha or a beast beaten, an easier foe picked.
    Hunt(String),
    /// A great beast turned up, in words, the name of its place, and where it is
    /// told of: it stays until it is read.
    Beast(String, String, Place),
    /// News of a goblin camp in words, the lines under them, and where it is
    /// told of.
    Camp(String, Vec<String>, Place),
    /// News of the coats of a kind of animal, in words, and the line under
    /// them.
    Coat(String, String, SpeciesId),
    /// Something found that comes once in weeks, in words: a wishbone.
    Treasure(String),
    /// Money changed, in copper coins.
    Coins(i64),
    /// Patients paid, in copper coins.
    Paid(u64),
    /// A thing was upgraded: its name, its quality before and now, and
    /// whether no step of the last pass missed.
    Upgraded(String, (u32, u32), bool),
    /// A worn thing got quality back: its name and its quality now.
    Restored(String, u32),
    /// A thing in use is worn, and there is nothing to bring it back with:
    /// its name, and what it takes.
    CantRestore(String, String),
    /// A vein was uncovered: its name, its ore, and whether it is a pure seam.
    Vein(String, u32, bool),
    /// A casket turned up: its name, and whether a trail ended at it.
    Casket(String, bool),
    /// A piece of a map: whether it is followed now.
    Map(bool),
    /// A step of the trail is done, of how many.
    Step(u32, u32),
    /// A rare find: its tier (1 rare, 2 supreme, 3 fantastic) and item.
    Rare(u8, String),
    /// An upgrade's lucky step on a thing as rare already: its tier and item.
    RareAgain(u8, String),
    /// What came of rare material is ordinary: what it is.
    Ordinary(String),
    /// Work with rare material stopped before it worked: the material's tier
    /// and name, and why.
    RareLeft(u8, String, String),
    /// A lucky moment came to nothing: in a fight, or at work.
    LuckLost(bool),
    /// What lucky moments are, told once.
    Lucky,
    /// The work stopped by itself: why, in words.
    Stopped(String),
    /// What it did ended by itself, for this reason if there is one to say, and it
    /// went back to this gathering.
    WentBack(Option<String>, String),
    /// A meal is over and nothing is next: what it was.
    MealOver(String),
    /// Something is used from now on in the place of another.
    TookOver(Box<TookOver>),
    /// The medicine bag used the last of a cure.
    OutOfCure(String),
    /// Something of the player's is out: the arrows. In words.
    Gone(String),
    /// What went to the bank's hold or was thrown away, in words: a click goes there.
    Hold(String),
    /// A command was refused: why, in words.
    Refused(String),
    /// Crops are ripe: their names, each once.
    Ripe(Vec<String>),
    /// Time away was caught up: its steps, and what ran.
    Away(u64, Option<String>),
    /// Something to know of the save, the clock or a ware, in words, and whether it
    /// is good news. No switch turns it off, and no report takes its place.
    Told(String, bool),
    /// A station is finished: its name.
    Built(String),
    /// What a station made has no room in the bank: the station's name.
    Waits(String),
    /// The fuel picked for a fire is gone: the station's name, what it burnt, and
    /// whether logs burn in its place.
    Out(String, String, bool),
    /// A stretch of road was finished: its road's name, and the news in words.
    Road(String, String),
    /// A pet came: a line of the log alone, as its card tells of it.
    Pet {
        /// Its name.
        name: String,
        /// The time worked until then, in words.
        hours: String,
        /// Its skill's name.
        skill: String,
    },
}

/// The news that something is used in the place of another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TookOver {
    /// For what: one that takes over again for the same joins it.
    role: Role,
    /// What is used now, in a sentence.
    now: String,
    /// The same of what it is used in the place of.
    instead: String,
    /// The name of that.
    from: String,
    /// What its metal gives, of a tool of a better one.
    gives: Option<String>,
    /// It: a click goes to where it is told of.
    what: Holding,
}

impl Part {
    /// The icon of its kind, for one with none of its own.
    // check-text: not player text, icon ids
    pub fn icon(&self) -> &'static str {
        match self {
            Part::Coins(_) | Part::Paid(_) => "coins",
            Part::Rare(..)
            | Part::Vein(..)
            | Part::Casket(..)
            | Part::RareAgain(..)
            | Part::RareLeft(..)
            | Part::Ordinary(_)
            | Part::LuckLost(_)
            | Part::Lucky => "spark",
            Part::Map(_) | Part::Step(..) => "page.wayfaring",
            Part::Upgraded(..) | Part::Restored(..) | Part::CantRestore(..) | Part::TookOver(_) => {
                "page.tools"
            }
            Part::Ripe(_) => "page.farming",
            Part::Pet { .. } => PAW,
            Part::Away(..) => "meter.rested",
            Part::Stopped(_)
            | Part::WentBack(..)
            | Part::MealOver(_)
            | Part::OutOfCure(_)
            | Part::Gone(_)
            | Part::Hold(_)
            | Part::Told(..)
            | Part::Refused(_)
            | Part::Failed(..) => "page.log",
            Part::Bought { .. } | Part::Sold { .. } => "page.shop",
            Part::Road(..) => "skill.roadbuilding",
            Part::Built(_) | Part::Waits(_) | Part::Out(..) => "page.homestead",
            Part::Got { .. }
            | Part::Level { .. }
            | Part::Learned(_)
            | Part::Hunt(_)
            | Part::Beast(..)
            | Part::Camp(..)
            | Part::Coat(..)
            | Part::Treasure(_)
            | Part::Opened(_) => "unknown",
        }
    }

    /// The copper coins it is about, if it is about coins.
    fn copper(&self) -> Option<i64> {
        match self {
            Part::Coins(delta) => Some(*delta),
            _ => None,
        }
    }

    /// Its kind.
    pub fn kind(&self) -> ToastKind {
        match self {
            Part::Got { .. }
            | Part::Upgraded(..)
            | Part::Restored(..)
            | Part::Ripe(_)
            | Part::TookOver(_) => ToastKind::Got,
            Part::Level { .. }
            | Part::Learned(_)
            | Part::Hunt(_)
            | Part::Beast(..)
            | Part::Camp(..)
            | Part::Opened(_)
            | Part::Road(..) => ToastKind::Level,
            Part::Coins(_) | Part::Paid(_) | Part::Bought { .. } | Part::Sold { .. } => {
                ToastKind::Coins
            }
            Part::Rare(..)
            | Part::Treasure(_)
            | Part::Coat(..)
            | Part::Pet { .. }
            | Part::Vein(..)
            | Part::Casket(..)
            | Part::Map(_)
            | Part::Step(..)
            | Part::RareAgain(..)
            | Part::Ordinary(_)
            | Part::LuckLost(_)
            | Part::Lucky => ToastKind::Rare,
            Part::Stopped(_)
            | Part::WentBack(..)
            | Part::MealOver(_)
            | Part::OutOfCure(_)
            | Part::Gone(_)
            | Part::Hold(_)
            | Part::Failed(..) => ToastKind::Stopped,
            Part::Refused(_)
            | Part::CantRestore(..)
            | Part::RareLeft(..)
            | Part::Told(_, false) => ToastKind::Refused,
            Part::Away(..) | Part::Told(_, true) => ToastKind::Away,
            Part::Built(_) | Part::Waits(_) | Part::Out(..) => ToastKind::Homestead,
        }
    }

    /// Whether it shows whatever is turned off.
    const fn always(&self) -> bool {
        matches!(self, Part::Told(..))
    }

    /// Whether it joins its own line among the newest of the log: it comes
    /// over and over while work goes on.
    const fn streams(&self) -> bool {
        matches!(
            self,
            Part::Got { .. }
                | Part::Sold { .. }
                | Part::Paid(_)
                | Part::Upgraded(..)
                | Part::Restored(..)
                | Part::Failed(..)
        )
    }

    /// How long its toast shows.
    pub fn life(&self) -> u32 {
        match self {
            Part::Rare(..)
            | Part::Treasure(_)
            | Part::RareAgain(..)
            | Part::Ordinary(_)
            | Part::RareLeft(..)
            | Part::Casket(..)
            | Part::CantRestore(..)
            | Part::Built(_)
            | Part::Waits(_)
            | Part::Out(..)
            | Part::Opened(_)
            | Part::Camp(..)
            | Part::Coat(..)
            | Part::Told(..) => LONG_LIFE_TICKS,
            Part::Refused(_) | Part::MealOver(_) | Part::TookOver(_) => READ_TICKS,
            Part::Beast(..) => u32::MAX,
            _ => LIFE_TICKS,
        }
    }

    /// The longest its toast shows while others wait.
    fn least(&self) -> u32 {
        match self {
            Part::Refused(_)
            | Part::MealOver(_)
            | Part::Told(..)
            | Part::Opened(_)
            | Part::Beast(..) => self.life(),
            Part::Camp(..) | Part::TookOver(_) => READ_TICKS,
            _ => LIFE_TICKS,
        }
    }

    /// Whether only the log says it.
    const fn quiet(&self) -> bool {
        matches!(self, Part::LuckLost(_) | Part::Lucky | Part::Sold { .. })
    }

    /// Whether `other` is the same thing: one item's gets, one skill's
    /// levels, coins.
    fn same(&self, other: &Part) -> bool {
        match (self, other) {
            (Part::Got { item, .. }, Part::Got { item: i, .. })
            | (Part::Bought { item, .. }, Part::Bought { item: i, .. })
            | (Part::Sold { item, .. }, Part::Sold { item: i, .. }) => item == i,
            (Part::Level { skill, .. }, Part::Level { skill: s, .. }) => skill == s,
            (Part::Coins(_), Part::Coins(_))
            | (Part::Paid(_), Part::Paid(_))
            | (Part::Opened(_), Part::Opened(_))
            | (Part::Ripe(_), Part::Ripe(_)) => true,
            (Part::Failed(a, _), Part::Failed(b, _))
            | (Part::Told(a, _), Part::Told(b, _))
            | (Part::Road(a, _), Part::Road(b, _))
            | (Part::Restored(a, _), Part::Restored(b, _))
            | (Part::Waits(a), Part::Waits(b)) => a == b,
            (Part::TookOver(a), Part::TookOver(b)) => a.role == b.role,
            // One that goes on from where the other ended.
            (Part::Upgraded(a, (_, to), _), Part::Upgraded(b, (from, _), _)) => {
                a == b && to == from
            }
            _ => false,
        }
    }

    /// Folds `other` into it, if they are the same thing; says whether it
    /// did.
    fn merge(&mut self, other: &Part) -> bool {
        if !self.same(other) {
            return false;
        }
        match (self, other) {
            (
                Part::Got { count, ql_sum, .. },
                Part::Got {
                    count: c,
                    ql_sum: q,
                    ..
                },
            ) => {
                *count = count.saturating_add(*c);
                *ql_sum = ql_sum.saturating_add(*q);
            }
            (
                Part::Level { level, new, .. },
                Part::Level {
                    level: l, new: n, ..
                },
            ) => {
                *level = (*level).max(*l);
                new.extend(n.iter().cloned());
            }
            (Part::Opened(all), Part::Opened(more)) => all.extend(more.iter().cloned()),
            (Part::Failed(_, a), Part::Failed(_, b)) => *a = a.saturating_add(*b),
            (
                Part::Bought { count, copper, .. },
                Part::Bought {
                    count: n,
                    copper: c,
                    ..
                },
            )
            | (
                Part::Sold { count, copper, .. },
                Part::Sold {
                    count: n,
                    copper: c,
                    ..
                },
            ) => {
                *count = count.saturating_add(*n);
                *copper = copper.saturating_add(*c);
            }
            (Part::Coins(a), Part::Coins(b)) => *a = a.saturating_add(*b),
            (Part::Paid(a), Part::Paid(b)) => *a = a.saturating_add(*b),
            (Part::Upgraded(_, (_, to), clean), Part::Upgraded(_, (_, now), c)) => {
                (*to, *clean) = (*now, *c);
            }
            (Part::Restored(_, ql), Part::Restored(_, now)) => *ql = *now,
            // Of several in a row, what was used before the first of them.
            (Part::TookOver(a), Part::TookOver(b)) => {
                (a.now, a.what) = (b.now.clone(), b.what);
                a.gives.clone_from(&b.gives);
            }
            (Part::Ripe(all), Part::Ripe(more)) => {
                all.extend(
                    more.iter()
                        .filter(|m| !all.contains(m))
                        .cloned()
                        .collect::<Vec<_>>(),
                );
            }
            (road @ Part::Road { .. }, Part::Road { .. }) => road.clone_from(other),
            _ => {}
        }
        true
    }
}

/// A line of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// What happened.
    pub part: Part,
    /// Its picture's icon id.
    pub icon: String,
    /// When it last grew, in ticks of [`Toasts::now`].
    pub at: u64,
    /// Whether it is of a time away: what comes after starts its own line.
    pub away: bool,
}

/// What a visit came to so far, for the log page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Things that came into the bank.
    pub got: u64,
    /// Whole levels reached.
    pub levels: u64,
    /// Rare finds.
    pub rare: u64,
    /// Copper coins earned.
    pub earned: u64,
    /// Copper coins spent.
    pub spent: u64,
}

impl Tally {
    /// Counts `part` in.
    fn add(&mut self, part: &Part) {
        let to = match part {
            Part::Got { count, .. } => {
                self.got = self.got.saturating_add(*count);
                return;
            }
            Part::Coins(delta) => {
                let to = if *delta < 0 {
                    &mut self.spent
                } else {
                    &mut self.earned
                };
                *to = to.saturating_add(delta.unsigned_abs());
                return;
            }
            Part::Paid(copper) | Part::Sold { copper, .. } => {
                self.earned = self.earned.saturating_add(*copper);
                return;
            }
            Part::Bought { copper, .. } => {
                self.spent = self.spent.saturating_add(*copper);
                return;
            }
            Part::Level { .. } => &mut self.levels,
            Part::Rare(..) => &mut self.rare,
            Part::Learned(_)
            | Part::Opened(_)
            | Part::Vein(..)
            | Part::Casket(..)
            | Part::Map(_)
            | Part::Step(..)
            | Part::Hunt(_)
            | Part::Beast(..)
            | Part::Camp(..)
            | Part::Coat(..)
            | Part::Treasure(_)
            | Part::Upgraded(..)
            | Part::Restored(..)
            | Part::CantRestore(..)
            | Part::RareAgain(..)
            | Part::Ordinary(_)
            | Part::RareLeft(..)
            | Part::LuckLost(_)
            | Part::Lucky
            | Part::Stopped(_)
            | Part::WentBack(..)
            | Part::MealOver(_)
            | Part::OutOfCure(_)
            | Part::TookOver(_)
            | Part::Gone(_)
            | Part::Hold(_)
            | Part::Refused(_)
            | Part::Ripe(_)
            | Part::Built(_)
            | Part::Waits(_)
            | Part::Out(..)
            | Part::Failed(..)
            | Part::Told(..)
            | Part::Road(..)
            | Part::Away(..)
            | Part::Pet { .. } => return,
        };
        *to = to.saturating_add(1);
    }
}

/// The log's tabs, in order, and the kinds each keeps.
// check-text: not player text, the tabs' ids (text keys `log.tab.<id>`)
pub const LOG_TABS: [(&str, &[ToastKind]); 5] = [
    ("all", &ToastKind::ALL),
    ("gains", &[ToastKind::Got, ToastKind::Rare]),
    ("levels", &[ToastKind::Level]),
    ("coins", &[ToastKind::Coins]),
    ("trouble", &[ToastKind::Stopped, ToastKind::Refused]),
];

/// A toast showing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    /// What it says.
    pub part: Part,
    /// Its picture's icon id.
    pub icon: String,
    /// Ticks since it began or last grew.
    pub age: u32,
    /// Where what it says there is no more of is had: a click goes there.
    pub way: Option<Intent>,
    /// It came while none showed: it is never forgotten for want of room.
    pub kept: bool,
}

/// A floater rising.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floater {
    /// Its words.
    pub text: String,
    /// Whether it is of an attempt that failed.
    pub failed: bool,
    /// Ticks since it began.
    pub age: u32,
}

/// The toasts, floaters and log of a shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toasts {
    /// The toasts showing, oldest first.
    pub shown: Vec<Toast>,
    /// Those waiting for one of them to leave, oldest first.
    pub waiting: VecDeque<Toast>,
    /// None shows, and none ages: something else has the news.
    pub hold: bool,
    /// The floaters rising, oldest first.
    pub floaters: Vec<Floater>,
    /// What happened, newest first.
    pub log: VecDeque<Entry>,
    /// What the visit came to so far.
    pub tally: Tally,
    /// The ticks since it opened.
    pub now: u64,
    /// The kinds turned off.
    pub off: BTreeSet<ToastKind>,
    /// What stays over the others until it is over: the save fails.
    pub pinned: Option<Part>,
    /// The toast the pointer is on: it waits for its reader.
    pub over: Option<usize>,
}

impl Toasts {
    /// Shows `part`: it grows a toast of the same thing within
    /// [`MERGE_TICKS`], or one still waiting, else a new toast joins, or
    /// waits past [`MAX_TOASTS`]. The log keeps it, its kind turned off or not.
    pub fn add(&mut self, part: Part) {
        let icon = part.icon().to_owned();
        self.add_with(part, icon);
    }

    /// [`add`](Self::add) with the icon `icon` as its picture.
    pub fn add_with(&mut self, part: Part, icon: String) {
        self.add_for(part, icon, None);
    }

    /// The same, which leads to `way`.
    pub fn add_for(&mut self, part: Part, icon: String, way: Option<Intent>) {
        self.note(&part, &icon);
        self.show_with(part, icon, way);
    }

    /// Notes `part` in the tally and the log, with nothing shown.
    pub fn note(&mut self, part: &Part, icon: &str) {
        self.tally.add(part);
        self.log(part, icon);
    }

    /// Shows `part` as [`add`](Self::add) does, for what the log has already.
    pub fn show(&mut self, part: Part) {
        let icon = part.icon().to_owned();
        self.show_with(part, icon, None);
    }

    /// [`show`](Self::show) with the icon `icon` as its picture, leading to
    /// `way`.
    fn show_with(&mut self, part: Part, icon: String, way: Option<Intent>) {
        if part.quiet() || self.off.contains(&part.kind()) && !part.always() {
            return;
        }
        let all = self.waiting.iter_mut().rev();
        let mut all = all.chain(self.shown.iter_mut().rev());
        if let Some(toast) = all.find(|t| t.age < MERGE_TICKS && t.part.same(&part)) {
            toast.part.merge(&part);
            toast.age = 0;
            toast.way = way;
            return;
        }
        self.waiting.push_back(Toast {
            part,
            icon,
            age: 0,
            way,
            kept: self.hold,
        });
        self.fill();
        while self.waiting.iter().filter(|t| !t.kept).count() > MAX_WAITING
            && let Some(first) = self.waiting.iter().position(|t| !t.kept)
        {
            self.waiting.remove(first);
        }
    }

    /// The ticks since a level was gained, while its toast shows.
    pub fn cheer(&self) -> Option<u32> {
        if self.hold {
            return None;
        }
        let levels = self
            .shown
            .iter()
            .filter(|t| matches!(t.part, Part::Level { .. }));
        levels.map(|t| t.age).min()
    }

    /// Lets in those waiting while there is room.
    fn fill(&mut self) {
        while self.shown.len() < MAX_TOASTS
            && let Some(next) = self.waiting.pop_front()
        {
            self.shown.push(next);
        }
    }

    /// Forgets every toast a report has the news of.
    pub fn clear(&mut self) {
        self.shown.retain(|t| t.part.always());
        self.waiting.retain(|t| t.part.always());
    }

    /// Notes `part` in the log, merged into its newest line when they are
    /// the same thing.
    fn log(&mut self, part: &Part, icon: &str) {
        let now = self.now;
        // Work that finds one thing or another says each once: what came in
        // joins its line among the newest, if only such lines are newer.
        let streams = part.streams();
        let among = if streams { FINDS_AMONG } else { 1 };
        // cut: where to look for the same line.
        let newest = self.log.iter_mut().take(among);
        let newest = newest.take_while(|line| !line.away);
        let mut joined = newest
            .take_while(|line| !streams || line.part.streams())
            .enumerate();
        let joined = joined.find_map(|(n, line)| line.part.merge(part).then_some(n));
        // It is the newest now.
        if let Some(mut line) = joined.and_then(|n| self.log.remove(n)) {
            line.at = now;
            self.log.push_front(line);
            return;
        }
        self.log.push_front(Entry {
            part: part.clone(),
            icon: icon.to_owned(),
            at: now,
            away: false,
        });
        // cut: the oldest lines of a long visit go.
        self.log.truncate(LOG_LINES);
    }

    /// Writes what a time away came to in the log, its own line on top (the
    /// tally is of what is played). A short one, which has no card, shows
    /// its levels and what stopped it as toasts too.
    /// `what` ran, if anything did.
    pub fn away(&mut self, report: &AwayReport, what: Option<String>, sim: &Sim, text: &Text<'_>) {
        let short = away_steps(report) < AWAY_CARD_STEPS;
        let lacks = report.stopped.as_ref();
        let lacks = lacks.and_then(|(why, _)| need::way(sim, Want::of_stop(why)?.lacking(sim)));
        for (part, icon) in away_parts(report, what, sim, text) {
            self.log.push_front(Entry {
                part: part.clone(),
                icon: icon.clone(),
                at: self.now,
                away: true,
            });
            if short && !matches!(part, Part::Got { .. }) {
                let stopped = matches!(part, Part::Stopped(_));
                self.show_with(part, icon, lacks.clone().filter(|_| stopped));
            }
        }
        // cut: the oldest lines of a long visit go.
        self.log.truncate(LOG_LINES);
    }

    /// Adds a floater saying `text`, of an attempt that `failed` or not.
    pub fn float(&mut self, text: String, failed: bool) {
        self.floaters.push(Floater {
            text,
            failed,
            age: 0,
        });
        if self.floaters.len() > MAX_FLOATERS {
            self.floaters.remove(0);
        }
    }

    /// Ages every toast and floater by `ticks`; those past their life go.
    pub fn tick(&mut self, ticks: u32) {
        self.now = self.now.saturating_add(u64::from(ticks));
        if !self.hold {
            for (n, toast) in self.shown.iter_mut().enumerate() {
                if self.over != Some(n) {
                    toast.age = toast.age.saturating_add(ticks);
                }
            }
            // A long one doesn't keep others waiting.
            let alone = self.waiting.is_empty();
            self.shown.retain(|t| {
                let life = if alone { t.part.life() } else { t.part.least() };
                t.age < life
            });
            self.fill();
        }
        for floater in &mut self.floaters {
            floater.age = floater.age.saturating_add(ticks);
        }
        self.floaters.retain(|f| f.age < FLOATER_TICKS);
    }

    /// Takes the toast at `index` away (a click on it); `true` for the one
    /// that stays.
    pub fn dismiss(&mut self, index: usize) -> bool {
        let pinned = usize::from(self.pinned.is_some());
        let Some(index) = index.checked_sub(pinned) else {
            return true;
        };
        if index < self.shown.len() {
            self.shown.remove(index);
            self.fill();
        }
        false
    }

    /// Where a click on the toast at `index` goes, if it leads anywhere.
    pub fn goes(&self, index: usize) -> Option<Intent> {
        let index = index.checked_sub(usize::from(self.pinned.is_some()))?;
        let toast = self.shown.get(index)?;
        if let Some(way) = &toast.way {
            return Some(way.clone());
        }
        let all = match &toast.part {
            Part::Opened(all) => all,
            Part::Beast(.., place) | Part::Camp(.., place) => {
                return Some(Intent::Go(place.clone()));
            }
            Part::TookOver(news) => return Some(Intent::Thing(news.what)),
            Part::Coat(.., species) => return Some(Intent::Coats(*species)),
            Part::Hold(_) => return Some(Intent::Hold),
            _ => return None,
        };
        let place = &all.first()?.place;
        Some(if place.action.is_empty() {
            Intent::Open(PageRef::from_id(&place.page))
        } else {
            Intent::Go(place.clone())
        })
    }

    /// The great beast that is here was looked at: its toast goes.
    pub fn beast_seen(&mut self) {
        let other = |t: &Toast| !matches!(t.part, Part::Beast(..));
        self.shown.retain(other);
        self.waiting.retain(other);
        self.fill();
    }

    /// Takes away every toast of `kind`.
    pub fn drop_kind(&mut self, kind: ToastKind) {
        self.shown.retain(|t| t.part.kind() != kind);
        self.waiting.retain(|t| t.part.kind() != kind);
        self.fill();
    }

    /// Turns toasts of `kind` on or off.
    pub fn set_on(&mut self, kind: ToastKind, on: bool) {
        if on {
            self.off.remove(&kind);
        } else {
            self.off.insert(kind);
            self.drop_kind(kind);
        }
    }

    /// The toasts' views, the one that stays first.
    pub fn views(&self, text: &Text<'_>, fmt: &Fmt) -> Vec<ToastView> {
        let view = |part: &Part, icon: &str, age, way: Option<&Intent>| ToastView {
            kind: part.kind(),
            icon: IconRef::new(icon),
            text: words(part, text, fmt),
            tail: tail(part, text, fmt),
            lines: match way {
                Some(way) => vec![need::way_name(way, text)],
                None => lines(part, text),
            },
            copper: part.copper(),
            age,
            life: part.life(),
        };
        let pinned = self.pinned.iter();
        // In its place, neither coming in nor going.
        let pinned = pinned.map(|part| view(part, part.icon(), LIFE_TICKS, None));
        let shown = self.shown.iter().filter(|_| !self.hold);
        pinned
            .chain(shown.map(|t| view(&t.part, &t.icon, t.age, t.way.as_ref())))
            .collect()
    }

    /// The floaters' views.
    pub fn floater_views(&self) -> Vec<FloaterView> {
        self.floaters
            .iter()
            .map(|f| FloaterView {
                text: f.text.clone(),
                failed: f.failed,
                age: f.age,
                life: FLOATER_TICKS,
            })
            .collect()
    }

    /// The log's lines of `kinds`, newest first.
    pub fn log_rows(&self, kinds: &[ToastKind], text: &Text<'_>, fmt: &Fmt) -> Vec<LogRow> {
        let kept = self.log.iter().filter(|e| kinds.contains(&e.part.kind()));
        kept.map(|entry| self.log_row(entry, text, fmt)).collect()
    }

    /// The line of `entry`: a gain's quality stands apart from its words.
    fn log_row(&self, entry: &Entry, text: &Text<'_>, fmt: &Fmt) -> LogRow {
        let (words, ql) = match &entry.part {
            Part::Got {
                item,
                count,
                ql_sum,
            } => {
                let ql = u32::try_from(ql_sum / (*count).max(1)).unwrap_or(u32::MAX);
                let n = fmt.count(i64::try_from(*count).unwrap_or(i64::MAX));
                let said = text
                    .ctx()
                    .text_with("log.count", &[("count", &n), ("item", item)]);
                (said, Some((fmt.ql(ql), ql_band(ql))))
            }
            Part::Opened(all) => {
                let [what, at] = news::words(all, text);
                let words = [("what", &what as _), ("at", &at as _)];
                (text.ctx().text_with("open.log", &words), None)
            }
            Part::Beast(what, at, _) => {
                // check-text: not player text, the names of the text's parts
                let words = [("what", what as _), ("at", at as _)];
                (text.ctx().text_with("log.beast", &words), None)
            }
            Part::Camp(what, under, _) => {
                let under = under.join(&text.get("combat.drop_sep"));
                // check-text: not player text, the names of the text's parts
                let words = [("what", what as _), ("under", &under as _)];
                (text.ctx().text_with("camp.log", &words), None)
            }
            Part::TookOver(news) => {
                // check-text: not player text, the names of the text's parts
                let words = [("now", &news.now as _), ("from", &news.from as _)];
                (text.ctx().text_with("use.log", &words), None)
            }
            Part::Coat(what, under, _) => {
                // check-text: not player text, the names of the text's parts
                let words = [("what", what as _), ("under", under as _)];
                (text.ctx().text_with("coats.log", &words), None)
            }
            part => (words(part, text, fmt), None),
        };
        // To the second, and only once it is a moment old.
        let secs = self.now.saturating_sub(entry.at) / STEPS_PER_SECOND;
        let ago = if secs < 5 {
            text.get("log.now")
        } else {
            let time = short_time(secs, fmt);
            text.ctx().text_with("log.ago", &[("time", &time)])
        };
        LogRow {
            kind: entry.part.kind(),
            icon: IconRef::new(entry.icon.clone()),
            text: words,
            copper: entry.part.copper(),
            paid: match entry.part {
                Part::Sold { copper, .. } => Some(copper),
                _ => None,
            },
            ql,
            ago,
        }
    }

    /// Shows the toasts and floaters of `events`, from `sim`'s world; with
    /// `spoils` what came in only in the log, for a page that lays it out
    /// itself.
    pub fn events(
        &mut self,
        events: &[Event],
        spoils: bool,
        sim: &Sim,
        text: &Text<'_>,
        fmt: &Fmt,
    ) {
        // A failure is said once, with the first of what it taught.
        let missed = |e: &Event| matches!(e, Event::Completed { success: false, .. });
        let mut failed = events.iter().any(missed);
        for event in events {
            if let Event::Gained { skill, by } = event {
                let name = &sim.content.skills.get(*skill).id;
                let skill = text.get(&format!("skill.{name}"));
                let gain = fmt.gain_small(i64::from(by.0));
                // Too little to show in its digits.
                if !failed && gain == fmt.gain_small(0) {
                    continue;
                }
                let words = [("gain", &gain as _), ("skill", &skill as _)];
                // check-text: not player text, text keys
                let key = if failed {
                    "toast.failed_gain"
                } else {
                    "toast.gain"
                };
                self.float(text.ctx().text_with(key, &words), failed);
                failed = false;
            }
        }
        if failed {
            self.float(text.get("toast.failed"), true);
        }
        let boxed = parts(
            &in_a_box(events, sim, self.off.contains(&ToastKind::Rare)),
            sim,
            text,
        );
        for (part, icon, want) in told(events, sim, text) {
            // A find's card tells of it (`super::finds`).
            let logged = matches!(part, Part::Failed(..) | Part::Rare(..))
                || boxed.iter().any(|(told, _)| *told == part);
            if logged || (spoils && matches!(part, Part::Got { .. })) {
                self.note(&part, &icon);
            } else {
                let way = want.and_then(|want| need::way(sim, want.lacking(sim)));
                self.add_for(part, icon, way);
            }
        }
    }
}

/// Those of `events` a card or a box tells of (`super::finds`): a great beast
/// beaten with what it left, and what only a goblin camp gives, unless cards of
/// finds are turned `off`.
fn in_a_box(events: &[Event], sim: &Sim, off: bool) -> Vec<Event> {
    let won = hunt::won(events, sim);
    let prizes = events.iter().filter_map(|e| match e {
        Event::Camp(CampEvent::Prize { item }) if !off => Some(*item),
        _ => None,
    });
    let prizes: Vec<_> = prizes.collect();
    let boxed = |event: &&Event| {
        let prize = match event {
            Event::Camp(CampEvent::Prize { item }) | Event::Made { item, .. } => Some(*item),
            Event::Got { key, .. } => Some(key.item),
            _ => None,
        };
        prize.is_some_and(|item| prizes.contains(&item))
            || won.as_ref().is_some_and(|won| hunt::tells(won, event))
    };
    events.iter().filter(boxed).cloned().collect()
}

/// `secs` in its largest unit alone (`42s`, `3m`): how long ago a thing was.
fn short_time(secs: u64, fmt: &Fmt) -> String {
    let long = fmt.duration_secs(secs);
    if secs < 60 {
        // No tenth of a second.
        let (whole, unit) = (
            secs.to_string(),
            long.trim_start_matches(|c: char| !c.is_alphabetic()),
        );
        return format!("{whole}{unit}");
    }
    long.split(' ').next().unwrap_or_default().to_owned()
}

/// The log page's body: what happened, newest first, the tab's kinds; and
/// what the visit came to.
pub fn log_view(ui: &UiState, text: &Text<'_>) -> LogView {
    let fmt = Fmt::of(text.ctx());
    let toasts = &ui.toasts;
    let tab = usize::from(ui.tab()).min(LOG_TABS.len() - 1);
    let tally = &toasts.tally;
    let count = |key: &str, n: u64| {
        let n = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        Fact::new(text.get(key), n)
    };
    let coins = |key: &str, n: u64| Fact::price(text.get(key), fmt.coins(n), n);
    LogView {
        title: text.get("log.title"),
        tabs: LOG_TABS
            .iter()
            .enumerate()
            .map(|(n, (id, _))| TabView {
                id: (*id).to_owned(),
                label: text.get(&format!("log.tab.{id}")),
                current: n == tab,
                closed: None,
                mark: String::new(),
            })
            .collect(),
        rows: toasts.log_rows(LOG_TABS[tab].1, text, &fmt),
        empty: text.get(if toasts.log.is_empty() {
            "log.empty"
        } else {
            "log.none"
        }),
        empty_how: text.get("log.empty_how"),
        last_away: ui.last_away.is_some().then(|| ButtonView {
            label: text.get("log.last_away"),
            enabled: true,
            lit: false,
        }),
        tally_title: text.get("log.tally"),
        tally: vec![
            Fact::new(
                text.get("log.tally.time"),
                short_time(toasts.now / STEPS_PER_SECOND, &fmt),
            ),
            count("log.tally.got", tally.got),
            count("log.tally.levels", tally.levels),
            count("log.tally.rare", tally.rare),
            coins("log.tally.earned", tally.earned),
            coins("log.tally.spent", tally.spent),
        ],
    }
}

/// What a click on the log page asks for: another tab, or the last report of
/// a time away.
pub fn log_input(view: &LogView, ui: &UiState, pointer: &PointerInput) -> Vec<Intent> {
    let on_button = pointer.clicked.is_some_and(|h| h.widget == widget::BUTTON);
    if let (true, Some(report)) = (on_button, &ui.last_away) {
        return vec![Intent::Modal(ModalOpen::Away(report.clone()))];
    }
    pointer
        .clicked
        .filter(|hit| hit.widget == widget::TAB)
        .and_then(|hit| u8::try_from(hit.item).ok())
        .filter(|&tab| usize::from(tab) < view.tabs.len())
        .map(Intent::Tab)
        .into_iter()
        .collect()
}

/// The icon id of what `event` is about, if it is about one thing.
// check-text: not player text, icon ids
fn event_icon(event: &Event, content: &rules::Content) -> Option<String> {
    let icon = match event {
        Event::Got { key, .. } => Some(&content.items.get(key.item).icon),
        Event::Made { item, .. }
        | Event::AutoSold { item, .. }
        | Event::Rarity { item, .. }
        | Event::NotPassed { item }
        | Event::RareLeft { item, .. }
        | Event::Held { item, .. }
        | Event::ThrownAway { item, .. }
        | Event::WareUsed { item }
        | Event::Improved { item, .. }
        | Event::Restored { item, .. }
        | Event::CantRestore { item, .. }
        | Event::MealOver { item }
        | Event::Bought { item, .. }
        | Event::TookOver {
            to: Thing { item, .. },
            ..
        }
        | Event::Medicine(MedicineEvent::Out { item, .. })
        | Event::Combat(CombatEvent::NoTraps { item })
        | Event::WentWithout { item, .. }
        // What it stopped for want of.
        | Event::Stopped {
            why: StopReason::OutOfInputs(item),
        } => Some(&content.items.get(*item).icon),
        Event::Whole { skill, .. } => {
            return Some(crate::pages::skill_icon(content, *skill).to_owned());
        }
        Event::Vein(VeinEvent::Casket { casket, .. }) => {
            Some(&content.caskets.get(*casket).icon)
        }
        _ => None,
    };
    if let Some(icon) = icon {
        return Some(icon.clone());
    }
    match event {
        Event::Learned { action }
        | Event::Vein(VeinEvent::Found { action, .. } | VeinEvent::NoRoom { action })
        | Event::Completed {
            action,
            success: false,
        } => Some(action_icon(content, content.actions.get(*action)).id),
        Event::Project(
            ProjectEvent::Built { project, .. }
            | ProjectEvent::Raised { project, .. }
            | ProjectEvent::Dry {
                station: project, ..
            },
        ) => content.projects.get(*project).icon.clone(),
        Event::Farm(
            FarmEvent::Ripe { crop, .. }
            | FarmEvent::NoRoom { crop, .. }
            | FarmEvent::NoSeed { crop, .. }
            | FarmEvent::Instead { crop, .. },
        ) => {
            let item = content.crops.get(*crop).item;
            Some(content.items.get(item).icon.clone())
        }
        Event::Combat(CombatEvent::NoArrows { .. }) => Some("page.archery".to_owned()),
        _ => None,
    }
}

/// The parts of `events` a toast shows, named from `sim`'s content, each
/// with its picture's icon id.
pub fn parts(events: &[Event], sim: &Sim, text: &Text<'_>) -> Vec<(Part, String)> {
    let all = told(events, sim, text).into_iter();
    all.map(|(part, icon, _)| (part, icon)).collect()
}

/// That `item` needs repair, and there is no `tag` for it, or none that is on.
fn cant_restore(sim: &Sim, item: ItemId, tag: TagId, text: &Text<'_>) -> Part {
    let content = &sim.content;
    let stuff = match none_to_restore(sim, item, tag) {
        Refusal::NoneAllowed(..) => {
            let some = some_of(content, tag, text);
            text.ctx().text_with("toast.allowed", &[("what", &some)])
        }
        _ => stuff(content, tag, text),
    };
    Part::CantRestore(item_in_line(content, item, text), stuff)
}

/// That there is no more of `what`.
fn no_more(what: &str, text: &Text<'_>) -> Part {
    let what = what.to_lowercase();
    let words = text.ctx().text_with("pages.out_of", &[("what", &what)]);
    Part::Gone(words)
}

/// That the last of what work or a fight goes on without is gone.
fn used_up(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<Part> {
    match event {
        Event::Combat(CombatEvent::NoTraps { item }) => {
            let id = &sim.content.items.get(*item).id;
            Some(no_more(&text.get(&format!("item.{id}")), text))
        }
        Event::Combat(CombatEvent::NoArrows { .. }) => Some(Part::Gone(text.get("bow.no_arrows"))),
        Event::WentWithout { why, .. } => Some(Part::Gone(first_up(&stop_words(why, sim, text)))),
        _ => None,
    }
}

/// `words` with a large first letter, as a notice begins.
fn first_up(words: &str) -> String {
    let mut chars = words.chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.chain(chars).collect()
}

/// The same, each with what it says there is no more of.
fn told(events: &[Event], sim: &Sim, text: &Text<'_>) -> Vec<(Part, String, Option<Want>)> {
    let content = &sim.content;
    let item = |id| text.get(&format!("item.{}", content.items.get(id).id));
    let learned = events.iter().any(|e| matches!(e, Event::Learned { .. }));
    // A thing brought back to its best, as asked: that is said already.
    let restored = events.iter().any(|e| matches!(e, Event::Restored { .. }));
    // What was bought says what it cost.
    let paid = paid(events);
    let finished = events
        .iter()
        .any(|e| matches!(e, Event::Project(ProjectEvent::Built { .. })));
    // The rare one's own line says that it came in.
    let rare = events.iter().filter_map(|e| match e {
        Event::Rarity { instance, .. } => Some(*instance),
        _ => None,
    });
    let rare: Vec<_> = rare.collect();
    let mut parts: Vec<(Part, String, Option<Want>)> = Vec::new();
    for event in events {
        let part = match event {
            Event::Got { key, .. } if !key.is_plain() && rare.contains(&None) => None,
            Event::Got { key, .. } if draughts::is_find(content, key.item) => None,
            Event::Made { instance, .. } if rare.contains(&Some(*instance)) => None,
            // The one dish asked for is cooked: what it was is the news. So is
            // a finished project.
            Event::Stopped {
                why: StopReason::UntilMet,
            } if learned || restored || finished => None,
            // Every step missed: nothing came of it.
            Event::Improved { from, ql, .. } if from == ql => None,
            Event::Improved {
                item: id,
                from,
                ql,
                clean,
                ..
            } => Some(Part::Upgraded(item(*id), (from.0, ql.0), *clean)),
            Event::Restored { item: id, ql, .. } => Some(Part::Restored(item(*id), ql.0)),
            Event::CantRestore { item: id, tag } => Some(cant_restore(sim, *id, *tag, text)),
            Event::Learned { action } => Some(Part::Learned(action_name(
                content.actions.get(*action),
                text,
            ))),
            Event::Got { key, count, ql } => Some(Part::Got {
                item: item(key.item),
                count: *count,
                ql_sum: count.saturating_mul(u64::from(ql.0)),
            }),
            Event::Made { item: id, ql, .. } => Some(Part::Got {
                item: item(*id),
                count: 1,
                ql_sum: u64::from(ql.0),
            }),
            Event::Whole { skill, level } => Some(Part::Level {
                skill: text.get(&format!("skill.{}", content.skills.get(*skill).id)),
                level: *level,
                new: opened_by(sim, *skill, *level, text),
            }),
            Event::Road(RoadEvent::Stretch { road, .. }) => Some(stretch_done(sim, *road, text)),
            Event::Completed {
                action,
                success: false,
            } => Some(Part::Failed(told_name(sim, *action, text), 1)),
            Event::Bought {
                item: id, count, ..
            } => Some(Part::Bought {
                item: item(*id),
                count: *count,
                copper: paid.unwrap_or(0),
                pantry: content.in_pantry(*id),
            }),
            Event::Coins { .. } if paid.is_some() => None,
            Event::Coins { delta } => Some(Part::Coins(*delta)),
            Event::Paid { coins, .. } => Some(Part::Paid(coins.0)),
            Event::MealOver { item: id } => Some(Part::MealOver(item(*id))),
            Event::Medicine(MedicineEvent::Out { item: id, .. }) => {
                Some(Part::OutOfCure(item(*id)))
            }
            Event::Combat(CombatEvent::NoTraps { .. } | CombatEvent::NoArrows { .. })
            | Event::WentWithout { .. } => used_up(event, sim, text),
            Event::Stopped { why } => Some(Part::Stopped(stop_words(why, sim, text))),
            Event::WentBack { to } => went_back(&mut parts, told_name(sim, *to, text)),
            Event::Vein(event) => vein_part(event, sim, text),
            Event::Project(news) => homestead(news, sim, text),
            Event::Farm(news) => farm_news(news, sim, text),
            _ => of_luck(event, sim, text),
        };
        let icon = event_icon(event, content);
        // The first of all is explained, once.
        let explained = matches!(event, Event::Rarity { how, .. } if !matches!(how, How::Again | How::Raised | How::Sure))
            && first_find(sim, rare.len())
            && !parts.iter().any(|(part, ..)| *part == Part::Lucky);
        parts.extend(part.map(|part| {
            let own = || match event {
                Event::Stopped { why } => stop_icon(why).to_owned(),
                _ => part.icon().to_owned(),
            };
            let icon = icon.unwrap_or_else(own);
            (part, icon, Want::of_event(sim, event))
        }));
        parts.extend(page_news(event, sim, text).map(|(part, icon)| (part, icon, None)));
        if explained {
            parts.push((Part::Lucky, Part::Lucky.icon().to_owned(), None));
        }
    }
    parts
}

/// That the character went back to `work`: a part of its own, or in the line of
/// `parts` that says why what it did before stopped.
fn went_back(parts: &mut [(Part, String, Option<Want>)], work: String) -> Option<Part> {
    let stopped = parts.iter_mut().rev();
    let mut stopped = stopped.filter(|(part, ..)| matches!(part, Part::Stopped(_)));
    let Some((part, ..)) = stopped.next() else {
        return Some(Part::WentBack(None, work));
    };
    if let Part::Stopped(why) = part {
        *part = Part::WentBack(Some(std::mem::take(why)), work);
    }
    None
}

/// The news that work has begun to use the ware `item`, told once ever. No
/// switch turns it off.
fn ware_used(sim: &Sim, item: ItemId, text: &Text<'_>) -> Part {
    let item = item_in_line(&sim.content, item, text);
    let words = [("item", &item as _)];
    Part::Told(text.ctx().text_with("toast.ware_used", &words), true)
}

/// The news that `to` is used for `role` in the place of `from`.
fn took_over(sim: &Sim, role: &Role, (from, to): (&Thing, &Thing), text: &Text<'_>) -> Part {
    let fmt = Fmt::of(text.ctx());
    let [now, instead, from] = in_use::took_over(sim, role, (from, to), text, &fmt);
    Part::TookOver(Box::new(TookOver {
        role: role.clone(),
        now,
        instead,
        from,
        gives: gear_facts::metal_line(&sim.content, to.item, rules::gear::Work::All, text, &fmt),
        what: to.what,
    }))
}

/// What `event` is in the words of the page it belongs to, with its icon.
fn page_news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(Part, String)> {
    if let Some(news) = coats::news(event, sim, text) {
        return Some(coat_part(news));
    }
    if let Some((words, under, icon)) = camps::news(event, sim, text) {
        let part = match camps::place(&sim.content).filter(|_| !under.is_empty()) {
            Some(place) => Part::Camp(words, under, place),
            None => Part::Hunt(words),
        };
        return Some((part, icon));
    }
    let (words, icon) = hunt::news(event, sim, text)
        .or_else(|| draughts::news(event, sim, text))
        .or_else(|| ranch::news(event, sim, text))
        .or_else(|| plots::news(event, sim, text))?;
    let came = match event {
        Event::Beast(BeastEvent::Came { area, .. }) => hunt::page(&sim.content).zip(Some(*area)),
        _ => None,
    };
    let Some((page, area)) = came else {
        let found = matches!(event, Event::Got { .. });
        let part = if found { Part::Treasure } else { Part::Hunt };
        return Some((part(words), icon));
    };
    let at = text.get(&format!("area.{}", sim.content.areas.get(area).id));
    Some((Part::Beast(words, at, page), icon))
}

/// The news of a coat, with its icon.
fn coat_part(news: coats::News) -> (Part, String) {
    let part = Part::Coat(news.words, news.under, news.species);
    (part, news.icon)
}

/// The news of the last stretch of `road` that is finished.
fn stretch_done(sim: &Sim, road: RoadId, text: &Text<'_>) -> Part {
    let stretches = rules::roads::stretches(&sim.world, road);
    let def = sim.content.roads.get(road);
    // The one before the next is of the grade that was being laid.
    let (grade, before) = def.at(stretches.saturating_sub(1)).unwrap_or_default();
    let name = roads::road_name(sim, road, text);
    let (n, of) = (before + 1, def.grades[grade].stretches);
    let (layer, gives) = (
        roads::grade_name(grade, text),
        roads::gives(sim, road, stretches, text),
    );
    // check-text: not player text, the names of the text's parts
    let words = [
        ("n", &n as _),
        ("of", &of as _),
        ("road", &name as _),
        ("grade", &layer as _),
        ("gives", &gives as _),
    ];
    let words = text.ctx().text_with("toast.road", &words);
    Part::Road(name, words)
}

/// The steps `report` was away: counted and past the cap.
pub const fn away_steps(report: &AwayReport) -> u64 {
    report.credited.0.saturating_add(report.beyond_cap.0)
}

/// What a time away came to, for the log, each part with its picture's icon
/// id: what came in, the levels reached, the coins, why the work stopped,
/// then the time itself.
fn away_parts(
    report: &AwayReport,
    what: Option<String>,
    sim: &Sim,
    text: &Text<'_>,
) -> Vec<(Part, String)> {
    let content = &sim.content;
    let mut parts = Vec::new();
    for (key, &(count, ql_sum)) in &report.got {
        let def = content.items.get(key.item);
        let item = text.get(&format!("item.{}", def.id));
        let part = Part::Got {
            item,
            count,
            ql_sum,
        };
        parts.push((part, def.icon.clone()));
    }
    // In the words of the report's own rows.
    let held = report.held.iter().map(|kind| ("away.held", kind));
    let thrown = report.thrown_away.iter();
    let thrown = thrown.map(|kind| ("away.thrown_away", kind));
    for (what, (&id, count)) in held.chain(thrown) {
        let (item, what) = (item_name(content, id, text), text.get(what));
        let words = [
            ("item", &item as _),
            ("n", &count as _),
            ("what", &what as _),
        ];
        let part = Part::Hold(text.ctx().text_with("toast.away_hold", &words));
        parts.push((part, content.items.get(id).icon.clone()));
    }
    for (&skill, (before, after)) in &report.skills {
        if after.whole() > before.whole() {
            let def = content.skills.get(skill);
            let level = after.whole();
            let part = Part::Level {
                new: opened_by(sim, skill, level, text),
                skill: text.get(&format!("skill.{}", def.id)),
                level,
            };
            parts.push((part, def.icon.clone()));
        }
    }
    for (role, (from, to)) in &report.took_over {
        let icon = content.items.get(to.item).icon.clone();
        parts.push((took_over(sim, role, (from, to), text), icon));
    }
    for &ware in &report.wares_used {
        let icon = content.items.get(ware).icon.clone();
        parts.push((ware_used(sim, ware, text), icon));
    }
    for &road in report.roads.keys() {
        let icon = sim.content.roads.get(road).icon.clone();
        parts.push((stretch_done(sim, road, text), icon));
    }
    for (&species, &new) in &report.coats {
        let whole = rules::ranch::coats::whole(&sim.world, species);
        let news = coats::told(sim, species, &coats::of_bits(new), whole, text);
        parts.push(coat_part(news));
    }
    let mut own = |part: Part| {
        let icon = part.icon().to_owned();
        parts.push((part, icon));
    };
    let (paid, coins) = report.earned();
    if paid > 0 {
        own(Part::Paid(paid));
    }
    if coins != 0 {
        own(Part::Coins(coins));
    }
    for back in &report.went_back {
        let work = action_name(content.actions.get(back.to), text);
        let icon = stop_icon(&back.why).to_owned();
        let why = Some(stop_words(&back.why, sim, text));
        parts.push((Part::WentBack(why, work), icon));
    }
    if let Some((why, _)) = &report.stopped
        && !(report.learned.is_some() && *why == StopReason::UntilMet)
    {
        let icon = match why {
            StopReason::OutOfInputs(item) | StopReason::OutOfInputsIn(item, _) => {
                content.items.get(*item).icon.clone()
            }
            why => stop_icon(why).to_owned(),
        };
        parts.push((Part::Stopped(stop_words(why, sim, text)), icon));
    }
    let away = Part::Away(away_steps(report), what);
    let icon = away.icon().to_owned();
    parts.push((away, icon));
    parts
}

/// The name of `action`; a dish cooked to learn it isn't told before it is.
fn told_name(sim: &Sim, action: ActionId, text: &Text<'_>) -> String {
    if rules::kitchen::knows(&sim.content, &sim.world, action) {
        action_name(sim.content.actions.get(action), text)
    } else {
        text.get("kitchen.unknown")
    }
}

/// The copper coins `events` spent, if they bought something.
fn paid(events: &[Event]) -> Option<u64> {
    let bought = |e: &Event| matches!(e, Event::Bought { .. });
    let spent = events.iter().filter_map(|e| match e {
        Event::Coins { delta } if *delta < 0 => Some(delta.unsigned_abs()),
        _ => None,
    });
    events.iter().any(bought).then(|| spent.sum())
}

/// The names of what reaching `level` of `skill` opened.
fn opened_by(sim: &Sim, skill: SkillId, level: u8, text: &Text<'_>) -> Vec<String> {
    let to = Pts::points(u32::from(level));
    let from = Pts(to.0.saturating_sub(1));
    let new = opened(sim, |s| (s == skill).then_some((from, to)));
    let name = |&a: &_| action_name(sim.content.actions.get(a), text);
    let crops = plots::opened(sim, |s| (s == skill).then_some((from, to)), text);
    new.iter().map(name).chain(crops).collect()
}

/// The icon of why something was refused: of what it lacks, else of where it
/// is seen to.
// check-text: not player text, icon ids
pub fn refusal_icon(why: &Refusal, sim: &Sim) -> String {
    let own = match why {
        Refusal::NoInputs(item) | Refusal::NoInputsIn(item, _) => {
            return sim.content.items.get(*item).icon.clone();
        }
        Refusal::BankFull => "page.bank",
        Refusal::NoTool(_) => "page.tools",
        Refusal::NotEnoughCoins { .. } => "coins",
        Refusal::Rule(key) if FIGHT_REFUSALS.contains(key) => "group.combat",
        _ => "page.log",
    };
    own.to_owned()
}

/// The rules' refusals that are about a fight, by their text key.
// check-text: not player text, text keys
const FIGHT_REFUSALS: [&str; 4] = [
    "refused.no_weapon",
    "refused.too_wounded",
    "refused.not_in_area",
    "refused.not_fighting",
];

/// What `event` says of veins, caskets and maps.
fn vein_part(event: &VeinEvent, sim: &Sim, text: &Text<'_>) -> Option<Part> {
    let content = &sim.content;
    Some(match event {
        VeinEvent::Found { action, vein, .. } => {
            let name = action_name(content.actions.get(*action), text);
            Part::Vein(name, vein.size, vein.pure)
        }
        // The camp says how many chests it gave.
        VeinEvent::Casket { casket, .. } if rules::hunt::camps::is_chest(content, *casket) => {
            return None;
        }
        VeinEvent::Casket { casket, trail } => {
            let name = text.get(&format!("casket.{}", content.caskets.get(*casket).id));
            Part::Casket(name, *trail)
        }
        VeinEvent::Map { now, .. } => Part::Map(*now),
        VeinEvent::Step { done, of } => Part::Step(*done, *of),
        VeinEvent::NoRoom { action } => {
            let ore = content.actions.get(*action).gives(content).next()?;
            let ore = item_in_line(content, ore, text);
            Part::Gone(text.ctx().text_with("toast.no_room", &[("ore", &ore)]))
        }
        VeinEvent::Taken { .. } | VeinEvent::Dry { .. } => return None,
    })
}

/// The news of the farm that a toast shows: a crop ripe that no work under way
/// sees to, and a plot the work passes by.
fn farm_news(news: &FarmEvent, sim: &Sim, text: &Text<'_>) -> Option<Part> {
    let content = &sim.content;
    let passed = |key: &str, item| {
        let item = item_in_line(content, item, text);
        Part::Gone(text.ctx().text_with(key, &[("item", &item)]))
    };
    match *news {
        FarmEvent::Ripe { plot, crop } if !plots::seen_to(sim, plot) => {
            let item = content.crops.get(crop).item;
            Some(Part::Ripe(vec![item_name(content, item, text)]))
        }
        FarmEvent::NoRoom { crop, .. } => {
            Some(passed("toast.crop_no_room", content.crops.get(crop).item))
        }
        FarmEvent::NoSeed { crop, .. } => {
            Some(passed("toast.no_seed", content.crops.get(crop).plant))
        }
        FarmEvent::Instead { crop, planned, .. } => {
            let line = |crop| item_in_line(content, content.crops.get(crop).item, text);
            let words = [("item", &line(crop) as _), ("planned", &line(planned) as _)];
            Some(Part::Gone(
                text.ctx().text_with("toast.sown_instead", &words),
            ))
        }
        _ => None,
    }
}

/// The news of a station that a toast shows: what a load made shows as any
/// thing that comes in.
fn homestead(news: &ProjectEvent, sim: &Sim, text: &Text<'_>) -> Option<Part> {
    let content = &sim.content;
    let name = |p: ProjectId| text.get(&format!("project.{}", content.projects.get(p).id));
    // A station by the grade that stands, as its page names it.
    let stands = |p| name(rules::projects::grade(content, &sim.world, p).map_or(p, |(top, _)| top));
    match *news {
        ProjectEvent::Built { project, .. } => Some(Part::Built(name(project))),
        ProjectEvent::Raised { from, ql, .. } if from == ql => None,
        ProjectEvent::Raised {
            project,
            from,
            ql,
            clean,
        } => Some(Part::Upgraded(name(project), (from.0, ql.0), clean)),
        ProjectEvent::Burnt {
            station,
            waits: true,
            ..
        } => Some(Part::Waits(stands(station))),
        ProjectEvent::Out { station, fuel } => {
            // Where no work goes on without a fire, logs burn in its place.
            let logs = rules::fires::needs(content, station);
            let fuel = crate::pages::item_in_line(content, fuel, text);
            Some(Part::Out(stands(station), fuel, logs))
        }
        ProjectEvent::Dry { station, .. } => {
            let station = stands(station);
            let words = [("station", &station as _)];
            Some(Part::Gone(text.ctx().text_with("toast.ran_dry", &words)))
        }
        ProjectEvent::Piece { .. } | ProjectEvent::Burnt { .. } => None,
    }
}

/// What a toast or the log says of `event`, if it is about luck, rare
/// things or what had no room.
fn of_luck(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<Part> {
    let item = |id| text.get(&format!("item.{}", sim.content.items.get(id).id));
    Some(match event {
        Event::TookOver { role, from, to } => took_over(sim, role, (from, to), text),
        Event::Held { item: id, .. } => {
            let item = item_in_line(&sim.content, *id, text);
            Part::Hold(text.ctx().text_with("toast.held", &[("item", &item)]))
        }
        Event::ThrownAway { item: id, count } => {
            let item = item_in_line(&sim.content, *id, text);
            let words = [("n", &count as _), ("item", &item as _)];
            Part::Hold(text.ctx().text_with("toast.thrown_away", &words))
        }
        Event::AutoSold {
            item: id,
            count,
            coins,
        } => Part::Sold {
            item: item(*id),
            count: *count,
            copper: coins.0,
        },
        Event::WareUsed { item } => ware_used(sim, *item, text),
        Event::Rarity {
            tier,
            item: id,
            how: How::Again,
            ..
        } => Part::RareAgain(tier_of(*tier), item(*id)),
        Event::Rarity { tier, item: id, .. } => Part::Rare(tier_of(*tier), item(*id)),
        Event::NotPassed { item: id } => Part::Ordinary(item(*id)),
        Event::RareLeft {
            item: id,
            tier,
            why,
        } => Part::RareLeft(tier_of(*tier), item(*id), stop_words(why, sim, text)),
        Event::LuckLost { action } => Part::LuckLost(action.is_none()),
        _ => return None,
    })
}

/// Whether the `new` things just found rare are all there ever were.
pub fn first_find(sim: &Sim, new: usize) -> bool {
    let all = sim.world.finds.values().flatten();
    let all: u64 = all.map(|n| u64::from(*n)).sum();
    all > 0 && u64::try_from(new).is_ok_and(|new| all <= new)
}

/// The icon of why the work stopped, for a reason that is about no item.
// check-text: not player text, icon ids
pub fn stop_icon(why: &StopReason) -> &'static str {
    match why {
        StopReason::BankFull => "page.bank",
        StopReason::Rule(key) if key == rules::roads::STOPPED_DONE => "skill.roadbuilding",
        StopReason::Died | StopReason::Rule(_) => "group.combat",
        StopReason::NoTool(_) => "page.tools",
        _ => "page.log",
    }
}

/// The text key of a tier's name.
// check-text: not player text, text keys
pub const fn rarity_key(tier: u8) -> &'static str {
    match tier {
        0 => "bank.rarity.common",
        1 => "bank.rarity.rare",
        2 => "bank.rarity.masterwork",
        _ => "bank.rarity.fabled",
    }
}

/// A rarity's tier: 0 common, 1 rare, 2 supreme, 3 fantastic.
pub fn tier_of(rarity: Rarity) -> u8 {
    match rarity {
        Rarity::Common => 0,
        Rarity::Rare => 1,
        Rarity::Supreme => 2,
        Rarity::Fantastic => 3,
    }
}

/// Why the work stopped, in words.
pub fn stop_words(why: &StopReason, sim: &Sim, text: &Text<'_>) -> String {
    let content = &sim.content;
    let ctx = text.ctx();
    let lacks = match why {
        StopReason::OutOfInputs(id) => Some(Refusal::NoInputs(*id)),
        StopReason::OutOfAny(tag) => Some(Refusal::NoneOf(*tag)),
        StopReason::OutOfInputsIn(id, band) => Some(Refusal::NoInputsIn(*id, *band)),
        StopReason::OutOfAnyIn(tag, band) => Some(Refusal::NoneIn(*tag, *band)),
        _ => None,
    };
    if let Some(item) = lacks.and_then(|lacks| locked_away(sim, &lacks)) {
        let item = item_in_line(content, item, text);
        return ctx.text_with("stop.locked_away", &[("item", &item)]);
    }
    match why {
        StopReason::OutOfInputs(id) => {
            let item = item_in_line(content, *id, text);
            ctx.text_with("stop.out_of", &[("item", &item)])
        }
        StopReason::OutOfAny(tag) => {
            let some = some_of(content, *tag, text);
            ctx.text_with("stop.out_of", &[("item", &some)])
        }
        StopReason::OutOfInputsIn(id, band) => {
            let band = band_name(*band);
            let item = item_in_line(content, *id, text);
            ctx.text_with("stop.out_of_in", &[("item", &item), ("band", &band)])
        }
        StopReason::OutOfAnyIn(tag, band) => {
            let (any, band) = (any_of(content, *tag, text), band_name(*band));
            ctx.text_with("stop.needs_in", &[("item", &any), ("band", &band)])
        }
        StopReason::NoneAllowed(_, tag, off) => none_words(
            content,
            (*tag, *off),
            ["stop.none_allowed", "stop.none_on"],
            text,
        ),
        StopReason::OutOfFuel(tag, off) => fuel_words(content, (*tag, *off), "stop.no_fuel", text),
        StopReason::NoTool(kind) => {
            let tool = tool_name(content, *kind, text).to_lowercase();
            ctx.text_with("stop.no_tool", &[("tool", &tool)])
        }
        StopReason::UntilMet => text.get("stop.until_met"),
        StopReason::BankFull => text.get("stop.bank_full"),
        StopReason::Died => text.get("stop.died"),
        StopReason::Rule(key) => text.get(key),
    }
}

/// Why a command was refused, in words.
pub fn refusal_words(refusal: &Refusal, sim: &Sim, text: &Text<'_>) -> String {
    let content = &sim.content;
    let ctx = text.ctx();
    if let Some(item) = locked_away(sim, refusal) {
        let item = item_name(content, item, text);
        return ctx.text_with("pages.locked_away", &[("item", &item)]);
    }
    match refusal {
        Refusal::NoTool(kind) => {
            let tool = tool_name(content, *kind, text);
            ctx.text_with("refused.no_tool", &[("tool", &tool)])
        }
        Refusal::NoInputs(id) => {
            let item = item_in_line(content, *id, text);
            ctx.text_with("refused.no_inputs", &[("item", &item)])
        }
        Refusal::NoneOf(tag) => {
            let any = any_of(content, *tag, text);
            ctx.text_with("refused.no_inputs", &[("item", &any)])
        }
        Refusal::NoInputsIn(id, band) => {
            let item = text.get(&format!("item.{}", content.items.get(*id).id));
            let band = band_name(*band);
            ctx.text_with("refused.none_in", &[("item", &item), ("band", &band)])
        }
        Refusal::NoneIn(tag, band) => {
            let (any, band) = (any_of(content, *tag, text), band_name(*band));
            ctx.text_with("refused.none_in", &[("item", &any), ("band", &band)])
        }
        Refusal::NoneAllowed(_, tag, off) => none_words(
            content,
            (*tag, *off),
            ["pages.none_allowed", "pages.none_on"],
            text,
        ),
        Refusal::NoFuel(tag, off) => fuel_words(content, (*tag, *off), "pages.no_fuel", text),
        Refusal::Unknown => text.get("refused.unknown"),
        Refusal::Locked(_) => text.get("refused.locked"),
        Refusal::NoStation(_) => text.get("refused.no_station"),
        Refusal::NoTarget => text.get("refused.no_target"),
        Refusal::BankFull => text.get("refused.bank_full"),
        Refusal::NotEnoughCoins { .. } => text.get("refused.coins"),
        Refusal::CatchingUp | Refusal::NotCatchingUp => text.get("refused.catching_up"),
        Refusal::Busy => text.get("refused.busy"),
        Refusal::NotYet => text.get("refused.not_yet"),
        Refusal::Rule(key) => text.get(key),
        Refusal::NoAnimal(_) => refusal_text(sim, refusal, text),
    }
}

/// What stands after `part`'s words whatever has to be cut of them: the
/// quality of what came in.
fn tail(part: &Part, text: &Text<'_>, fmt: &Fmt) -> String {
    let Part::Got { count, ql_sum, .. } = part else {
        return String::new();
    };
    let ql = u32::try_from(ql_sum / (*count).max(1)).unwrap_or(u32::MAX);
    text.ctx().text_with("toast.got_ql", &[("ql", &fmt.ql(ql))])
}

/// The lines under a toast's words, which make it a larger one: where what
/// opened is, and what it is; a great beast's place.
fn lines(part: &Part, text: &Text<'_>) -> Vec<String> {
    let all = match part {
        Part::Opened(all) => all,
        Part::Beast(_, at, _) => return vec![at.clone()],
        Part::Coat(_, under, _) => return vec![under.clone()],
        Part::Hold(_) => return vec![text.get("page.bank")],
        Part::TookOver(news) => {
            let gives = news.gives.iter().cloned();
            return [news.instead.clone()].into_iter().chain(gives).collect();
        }
        Part::Camp(_, under, _) => return under.clone(),
        _ => return Vec::new(),
    };
    let [_, at] = news::words(all, text);
    let about = match &all[..] {
        [one] => one.about.clone(),
        _ => String::new(),
    };
    [at, about].into_iter().filter(|l| !l.is_empty()).collect()
}

/// That the fuel picked for a station's fire is gone, and whether `logs` burn in its
/// place.
fn out_words((station, fuel): (&str, &str), logs: bool, text: &Text<'_>) -> String {
    // check-text: not player text, text keys
    let key = if logs {
        "toast.fire_logs"
    } else {
        "toast.fire_out"
    };
    let words = [("station", &station as _), ("fuel", &fuel as _)];
    text.ctx().text_with(key, &words)
}

/// `count` of `item` bought for `copper`, for the `pantry` or not, in words.
fn bought(
    item: &str,
    (count, copper, pantry): (u64, u64, bool),
    text: &Text<'_>,
    fmt: &Fmt,
) -> String {
    let n = fmt.count(i64::try_from(count).unwrap_or(i64::MAX));
    let coins = Fmt::purse(copper);
    // check-text: not player text, the names of the text's parts
    let words = [
        ("count", &n as _),
        ("item", &item as _),
        ("coins", &coins as _),
    ];
    // check-text: not player text, text keys
    let key = match (copper, pantry) {
        (0, _) => "toast.taken",
        (_, true) => "toast.bought_food",
        (_, false) => "toast.bought",
    };
    text.ctx().text_with(key, &words)
}

/// `part` in words.
pub fn words(part: &Part, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    match part {
        Part::Got { item, count, .. } => {
            let n = fmt.count(i64::try_from(*count).unwrap_or(i64::MAX));
            ctx.text_with("toast.got", &[("count", &n), ("item", item)])
        }
        Part::Level { skill, level, new } => {
            let more = new.len().saturating_sub(1);
            let first = new.first().cloned().unwrap_or_default();
            // check-text: not player text, the names of the text's parts
            let words = [
                ("skill", skill as _),
                ("level", level as _),
                ("name", &first as _),
                ("n", &more as _),
            ];
            // check-text: not player text, text keys
            let key = match new.len() {
                0 => "toast.level",
                1 => "toast.level_new",
                _ => "toast.level_more",
            };
            ctx.text_with(key, &words)
        }
        Part::Failed(what, n) => {
            let n = fmt.count(i64::from(*n));
            ctx.text_with("log.failed", &[("action", what), ("count", &n)])
        }
        Part::Sold { item, count, .. } => {
            let n = fmt.count(i64::try_from(*count).unwrap_or(i64::MAX));
            ctx.text_with("log.sold", &[("count", &n), ("item", item)])
        }
        Part::Bought {
            item,
            count,
            copper,
            pantry,
        } => bought(item, (*count, *copper, *pantry), text, fmt),
        Part::Opened(all) => {
            let [what, _] = news::words(all, text);
            what
        }
        Part::Learned(dish) => ctx.text_with("toast.learned", &[("dish", dish)]),
        Part::Hunt(words)
        | Part::Beast(words, ..)
        | Part::Camp(words, ..)
        | Part::Treasure(words)
        | Part::Gone(words)
        | Part::Hold(words)
        | Part::Told(words, _) => words.clone(),
        Part::Coins(delta) => {
            let coins = Fmt::purse(delta.unsigned_abs());
            let key = if *delta < 0 {
                "toast.coins_spent"
            } else {
                "toast.coins_got"
            };
            ctx.text_with(key, &[("coins", &coins)])
        }
        Part::Upgraded(item, (_, ql), clean) => {
            let key = if *clean {
                "toast.upgraded_clean"
            } else {
                "toast.upgraded"
            };
            ctx.text_with(key, &[("item", item), ("ql", &fmt.ql(*ql))])
        }
        Part::Ripe(crops) => ctx.text_with("toast.ripe", &[("crops", &crops.join(", "))]),
        Part::Restored(item, ql) => {
            ctx.text_with("toast.restored", &[("item", item), ("ql", &fmt.ql(*ql))])
        }
        Part::CantRestore(item, what) => {
            ctx.text_with("toast.cant_restore", &[("item", item), ("what", what)])
        }
        Part::MealOver(item) => ctx.text_with("toast.meal_over", &[("item", item)]),
        Part::Stopped(why) if *why == text.get("stop.until_met") => text.get("stop.met"),
        Part::OutOfCure(item) => ctx.text_with("toast.out_of_cure", &[("item", item)]),
        Part::Stopped(why) => ctx.text_with("toast.stopped", &[("why", why)]),
        Part::WentBack(why, work) => {
            let back = ctx.text_with("toast.went_back", &[("work", work)]);
            let why = why.clone().map(Part::Stopped);
            let why = why.map(|why| words(&why, text, fmt));
            why.into_iter().chain([back]).collect::<Vec<_>>().join(". ")
        }
        Part::Refused(why) => ctx.text_with("toast.refused", &[("why", why)]),
        Part::Built(what) => ctx.text_with("toast.built", &[("what", &what)]),
        Part::Waits(station) => ctx.text_with("toast.waits", &[("station", station)]),
        Part::Out(station, fuel, logs) => out_words((station, fuel), *logs, text),
        Part::Away(steps, what) => {
            let time = fmt.duration_steps(*steps);
            match what {
                Some(what) => ctx.text_with("toast.away", &[("time", &time), ("what", what)]),
                None => ctx.text_with("toast.away_idle", &[("time", &time)]),
            }
        }
        _ => luck_words(part, text),
    }
}

/// `part` in words, one of what luck brought: a rare thing, a vein, a casket; and
/// what is used in the place of another, and what patients paid.
fn luck_words(part: &Part, text: &Text<'_>) -> String {
    let ctx = text.ctx();
    match part {
        Part::TookOver(news) => news.now.clone(),
        Part::Paid(copper) => ctx.text_with("toast.paid", &[("coins", &Fmt::purse(*copper))]),
        Part::Rare(tier, item) => {
            let key = match tier {
                3 => "toast.fabled",
                2 => "toast.masterwork",
                _ => "toast.rare",
            };
            ctx.text_with(key, &[("item", item)])
        }
        Part::Vein(name, ore, pure) => {
            let key = if *pure {
                "toast.vein_pure"
            } else {
                "toast.vein"
            };
            ctx.text_with(key, &[("vein", name), ("ore", ore)])
        }
        Part::Casket(name, trail) => {
            let key = if *trail {
                "toast.casket_trail"
            } else {
                "toast.casket"
            };
            ctx.text_with(key, &[("casket", name)])
        }
        Part::Map(now) => text.get(if *now { "toast.map" } else { "toast.map_waits" }),
        Part::Step(done, of) => ctx.text_with("toast.step", &[("done", done), ("of", of)]),
        Part::RareAgain(tier, item) => {
            let tier = text.get(rarity_key(*tier)).to_lowercase();
            ctx.text_with("toast.rare_again", &[("item", item), ("tier", &tier)])
        }
        Part::Ordinary(item) => ctx.text_with("toast.ordinary", &[("item", item)]),
        Part::RareLeft(tier, item, why) => {
            let tier = text.get(rarity_key(*tier)).to_lowercase();
            ctx.text_with(
                "toast.rare_left",
                &[("why", why), ("tier", &tier), ("item", item)],
            )
        }
        Part::LuckLost(true) => text.get("log.luck_lost_fight"),
        Part::LuckLost(false) => text.get("log.luck_lost"),
        Part::Lucky => text.get("log.lucky"),
        Part::Coat(words, ..) => words.clone(),
        Part::Pet { name, hours, skill } => ctx.text_with(
            "log.pet",
            &[("name", name), ("hours", hours), ("skill", skill)],
        ),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use rules::Ql;

    use super::*;

    // check-text: not player text, test names
    #[test]
    fn goods_sold_as_they_are_made_are_one_line_of_the_log_and_no_toast() {
        let sold = |count, copper| Part::Sold {
            item: "Dagger".to_owned(),
            count,
            copper,
        };
        let mut toasts = Toasts::default();
        for _ in 0..3 {
            toasts.add(log(1, 20));
            toasts.add(sold(2, 5));
        }
        let said = |toast: &Toast| matches!(toast.part, Part::Sold { .. });
        assert!(!toasts.waiting.iter().chain(&toasts.shown).any(said));
        let lines: Vec<_> = toasts.log.iter().map(|line| &line.part).collect();
        assert_eq!(lines, [&sold(6, 15), &log(3, 20)]);
    }

    #[test]
    fn a_found_vein_says_when_it_is_a_pure_seam() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(ctx.game.own.clone(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let (action, _) = sim.content.actions.find("mine_iron").unwrap();
        let said = |pure| {
            let vein = rules::veins::Vein {
                cap: Ql(50 * Ql::SCALE),
                left: 120,
                size: 120,
                pure,
            };
            let found = VeinEvent::Found {
                action,
                vein,
                first: false,
            };
            luck_words(&vein_part(&found, &sim, &text).unwrap(), &text)
        };
        assert_eq!(said(false), "Iron vein found: 120 to mine");
        assert_eq!(said(true), "Iron vein found: pure seam, 120 to mine");
    }

    fn log(count: u64, ql: u64) -> Part {
        Part::Got {
            item: "birch log".to_owned(),
            count,
            ql_sum: count * ql,
        }
    }

    #[test]
    fn the_same_gain_within_sixty_ticks_grows_one_toast() {
        let mut toasts = Toasts::default();
        toasts.add(log(3, 300_000));
        toasts.tick(30);
        toasts.add(log(4, 320_000));
        assert_eq!(toasts.shown.len(), 1);
        assert_eq!(
            toasts.shown[0].part,
            log(7, 0).with_sum(3 * 300_000 + 4 * 320_000)
        );
        assert_eq!(toasts.shown[0].age, 0, "growing starts it again");
        // Sixty ticks on, the same gain is a new toast.
        toasts.tick(MERGE_TICKS);
        toasts.add(log(1, 300_000));
        assert_eq!(toasts.shown.len(), 2);
        // The log merged them all into one line.
        assert_eq!(toasts.log.len(), 1);
    }

    impl Part {
        fn with_sum(mut self, sum: u64) -> Part {
            if let Part::Got { ql_sum, .. } = &mut self {
                *ql_sum = sum;
            }
            self
        }
    }

    #[test]
    fn two_show_at_once_and_the_rest_wait_their_turn() {
        let mut toasts = Toasts::default();
        for level in 1..=9 {
            // check-text: not player text, test names
            toasts.add(Part::Rare(1, format!("find {level}")));
        }
        assert_eq!((toasts.shown.len(), toasts.waiting.len()), (2, MAX_WAITING));
        // check-text: not player text, test names
        assert_eq!(toasts.shown[0].part, Part::Rare(1, "find 1".to_owned()));
        assert_eq!(toasts.log.len(), 9);
        // A long one makes room sooner while others wait.
        toasts.tick(LIFE_TICKS);
        // check-text: not player text, test names
        assert_eq!(toasts.shown[1].part, Part::Rare(1, "find 7".to_owned()));
        assert_eq!(toasts.waiting.len(), MAX_WAITING - 2);
        toasts.dismiss(0);
        assert_eq!(toasts.shown.len(), 2, "the next takes its place");
    }

    #[test]
    fn nothing_shows_or_ages_while_a_report_has_the_news() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let views = |t: &Toasts| t.views(&Text::of(&ctx), &Fmt::of(&ctx)).len();
        let mut toasts = Toasts {
            hold: true,
            ..Toasts::default()
        };
        toasts.add(log(1, 0));
        toasts.tick(LONG_LIFE_TICKS);
        assert_eq!((views(&toasts), toasts.shown.len()), (0, 1));
        toasts.hold = false;
        assert_eq!(views(&toasts), 1);
        toasts.clear();
        assert_eq!(views(&toasts), 0);
    }

    #[test]
    fn what_comes_while_none_shows_all_shows_after_it() {
        let mut toasts = Toasts {
            hold: true,
            ..Toasts::default()
        };
        // check-text: not player text, test names
        let find = |n: usize| Part::Rare(1, format!("find {n}"));
        let all = MAX_TOASTS + MAX_WAITING + 5;
        (0..all).for_each(|n| toasts.add(find(n)));
        toasts.hold = false;
        // What comes later pushes none of them out.
        toasts.add(find(all));
        let mut seen = Vec::new();
        while let Some(toast) = toasts.shown.first() {
            seen.push(toast.part.clone());
            toasts.dismiss(0);
        }
        assert_eq!(seen, (0..=all).map(find).collect::<Vec<_>>());
    }

    #[test]
    fn toasts_age_by_ticks_and_rare_ones_last_longer() {
        let mut toasts = Toasts::default();
        toasts.add(log(1, 0));
        // check-text: not player text, test names
        toasts.add(Part::Rare(1, "birch log".to_owned()));
        toasts.float("+0.022230".to_owned(), false);
        toasts.tick(FLOATER_TICKS);
        assert_eq!(toasts.floaters.len(), 0);
        toasts.tick(LIFE_TICKS - FLOATER_TICKS);
        assert_eq!(toasts.shown.len(), 1);
        assert_eq!(toasts.shown[0].part.kind(), ToastKind::Rare);
        toasts.tick(LONG_LIFE_TICKS - LIFE_TICKS);
        assert_eq!(toasts.shown.len(), 0);
    }

    #[test]
    fn why_not_stays_to_be_read() {
        let mut toasts = Toasts::default();
        // check-text: not player text, test names
        toasts.add(Part::Refused("no".to_owned()));
        for level in 1..=3 {
            // check-text: not player text, test names
            toasts.add(Part::Rare(1, format!("find {level}")));
        }
        toasts.tick(LIFE_TICKS);
        assert!(matches!(toasts.shown[0].part, Part::Refused(_)));
        // Under the pointer it waits; off it, it goes when it is over.
        toasts.over = Some(0);
        toasts.tick(READ_TICKS);
        assert!(matches!(toasts.shown[0].part, Part::Refused(_)));
        toasts.over = None;
        toasts.tick(READ_TICKS - LIFE_TICKS);
        assert!(!matches!(toasts.shown[0].part, Part::Refused(_)));
    }

    #[test]
    fn news_of_the_save_always_shows() {
        let mut toasts = Toasts::default();
        for kind in ToastKind::ALL {
            toasts.set_on(kind, false);
        }
        // check-text: not player text, test names
        toasts.add(Part::Told("not saved".to_owned(), false));
        toasts.clear();
        assert_eq!(toasts.shown.len(), 1);
    }

    #[test]
    fn a_failed_try_floats_once_and_fills_one_line_of_the_log() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(rules::content::fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let (action, _) = sim.content.actions.find("fell_birch").unwrap();
        let (skill, _) = sim.content.skills.find("woodcutting").unwrap();
        let (axes, _) = sim.content.skills.find("carpentry").unwrap();
        let gained = |skill| Event::Gained {
            skill,
            by: rules::units::Pts(1_000),
        };
        let tried = |success| Event::Completed { action, success };
        let mut toasts = Toasts::default();
        let failed = [tried(false), gained(skill), gained(axes)];
        toasts.events(&failed, false, &sim, &text, &fmt);
        let floats = toasts.floater_views();
        assert_eq!(floats.iter().filter(|f| f.failed).count(), 1, "{floats:?}");
        toasts.add(log(1, 0));
        toasts.events(&failed[..1], false, &sim, &text, &fmt);
        toasts.events(&[tried(true)], false, &sim, &text, &fmt);
        assert_eq!(toasts.floaters.iter().filter(|f| f.failed).count(), 2);
        let failures = toasts.log.iter().filter_map(|e| match &e.part {
            Part::Failed(_, n) => Some(*n),
            _ => None,
        });
        assert_eq!(failures.collect::<Vec<_>>(), [2]);
        let shown = toasts.shown.iter();
        assert!(
            !shown
                .map(|t| &t.part)
                .any(|p| matches!(p, Part::Failed(..)))
        );
    }

    #[test]
    fn what_was_bought_says_what_it_cost_in_one_line() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(rules::content::fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let (item, _) = sim.content.items.find("log_birch").unwrap();
        let bought = Event::Bought {
            item,
            count: 10,
            ql: rules::units::Ql(1),
        };
        let mut toasts = Toasts::default();
        let events = [bought, Event::Coins { delta: -120 }];
        toasts.events(&events, false, &sim, &text, &fmt);
        let views = toasts.views(&text, &fmt);
        assert_eq!(views.len(), 1, "{views:?}");
        assert!(views[0].text.contains(&Fmt::purse(120)), "{views:?}");
        assert_eq!(toasts.tally.spent, 120);
    }

    #[test]
    fn a_kind_turned_off_shows_nothing_but_is_logged() {
        let mut toasts = Toasts::default();
        toasts.add(Part::Coins(5));
        toasts.set_on(ToastKind::Coins, false);
        assert_eq!(toasts.shown.len(), 0);
        toasts.add(Part::Coins(7));
        assert_eq!(toasts.shown.len(), 0);
        assert_eq!(toasts.log.len(), 1);
        assert_eq!(toasts.log[0].part, Part::Coins(12));
        assert_eq!(toasts.tally.earned, 12);
        toasts.set_on(ToastKind::Coins, true);
        toasts.add(Part::Coins(1));
        assert_eq!(toasts.shown.len(), 1);
        toasts.dismiss(0);
        toasts.dismiss(3);
        assert_eq!(toasts.shown.len(), 0);
    }

    #[test]
    fn the_log_keeps_the_newest_first() {
        // check-text: not player text, test names
        let name = |s: &str| s.to_owned();
        let level = |level| Part::Level {
            skill: name("Blacksmithing"),
            level,
            new: Vec::new(),
        };
        let knife = |from, to| Part::Upgraded(name("knife"), (from, to), false);
        let mut toasts = Toasts::default();
        for part in [knife(1, 2), level(9), knife(2, 3), log(1, 0), knife(3, 4)] {
            toasts.add(part);
            toasts.tick(10);
        }
        // The first is told of before the level; the last joins its line
        // over the logs, and is the newest.
        let parts: Vec<Part> = toasts.log.iter().map(|e| e.part.clone()).collect();
        assert_eq!(parts, [knife(2, 4), log(1, 0), level(9), knife(1, 2)]);
        assert!(toasts.log.iter().is_sorted_by(|a, b| a.at >= b.at));
    }

    #[test]
    fn different_things_never_merge() {
        let mut toasts = Toasts::default();
        // check-text: not player text, test names
        let oak = Part::Got {
            item: "oak log".to_owned(),
            count: 1,
            ql_sum: 0,
        };
        toasts.add(log(1, 0));
        toasts.add(oak);
        toasts.add(Part::Level {
            // check-text: not player text, test names
            skill: "Woodcutting".to_owned(),
            level: 2,
            new: Vec::new(),
        });
        toasts.add(Part::Level {
            // check-text: not player text, test names
            skill: "Woodcutting".to_owned(),
            level: 3,
            new: Vec::new(),
        });
        assert_eq!((toasts.shown.len(), toasts.waiting.len()), (2, 1));
        assert_eq!(
            toasts.waiting[0].part,
            Part::Level {
                // check-text: not player text, test names
                skill: "Woodcutting".to_owned(),
                level: 3,
                new: Vec::new(),
            }
        );
    }

    #[test]
    fn going_back_to_gathering_is_one_notice_with_why() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(rules::content::fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let to = sim.content.actions.names.get("fell_birch").unwrap();
        let why = StopReason::BankFull;
        let back = [Event::Stopped { why }, Event::WentBack { to }];
        let said = |events: &[Event]| {
            let mut toasts = Toasts::default();
            toasts.events(events, false, &sim, &text, &fmt);
            let views = toasts.views(&text, &fmt);
            let [one] = &views[..] else {
                panic!("{views:?}");
            };
            one.text.clone()
        };
        let work = text.get("action.fell_birch");
        let (stopped, both) = (said(&back[..1]), said(&back));
        assert!(
            both.starts_with(&stopped) && both.ends_with(&work),
            "{both}"
        );
        assert!(said(&back[1..]).ends_with(&work));
    }

    #[test]
    fn a_completions_events_become_a_floater_and_toasts_in_words() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let sim = Sim::new(rules::content::fixtures::tiny(), 1);
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(&ctx);
        let (birch, _) = sim.content.items.find("log_birch").unwrap();
        let (skill, _) = sim.content.skills.find("woodcutting").unwrap();
        let key = rules::state::StackKey::common(birch);
        let events = [
            Event::Gained {
                skill,
                by: rules::units::Pts(22_230),
            },
            Event::Got {
                key,
                count: 2,
                ql: rules::units::Ql(312_000),
            },
            Event::Got {
                key,
                count: 5,
                ql: rules::units::Ql(312_000),
            },
            Event::Stopped {
                why: StopReason::BankFull,
            },
        ];
        let mut toasts = Toasts::default();
        toasts.events(&events, false, &sim, &text, &fmt);
        let skill_name = text.get("skill.woodcutting");
        assert_eq!(
            toasts.floater_views()[0].text,
            format!("+0.0222 {skill_name}")
        );
        let views = toasts.views(&text, &fmt);
        assert_eq!(views.len(), 2, "{views:?}");
        let name = text.get("item.log_birch");
        let want = ctx.text_with("toast.got", &[("count", &"7"), ("item", &name)]);
        assert_eq!(views[0].text, want);
        assert!(views[0].tail.contains("31.20"), "{views:?}");
        assert_eq!(views[1].kind, ToastKind::Stopped);
        assert!(views[1].text.contains(&text.get("stop.bank_full")));
        let rows = toasts.log_rows(&ToastKind::ALL, &text, &fmt);
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(rows[1].text.contains(&name) && !rows[1].text.contains("31.20"));
        assert_eq!(rows[1].ql, Some(("31.20".to_owned(), 1)));
        assert_eq!(rows[1].icon.id, sim.content.items.get(birch).icon);
        assert_eq!(rows[1].ago, text.get("log.now"));
        toasts.tick(90 * 60);
        let rows = toasts.log_rows(LOG_TABS[1].1, &text, &fmt);
        assert_eq!(rows.len(), 1, "the gains' tab: {rows:?}");
        assert!(rows[0].ago.contains("1m"), "{rows:?}");
        assert_eq!(toasts.tally.got, 7);
    }
}
