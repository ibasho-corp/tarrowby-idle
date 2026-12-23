//! Toasts, floaters and the log (architecture §13.8): what the world's
//! events look like to the player while they play.
//!
//! - **Toasts** at the right of the page's head: one per thing that happened, the same
//!   thing again within [`MERGE_TICKS`] growing the toast already shown
//!   (`+7 birch log, quality 31.20`). Each shows for [`LIFE_TICKS`] ([`LONG_LIFE_TICKS`]
//!   for a rare find); at most [`MAX_TOASTS`] show, the
//!   next waiting for one to leave ([`MAX_WAITING`] at most). None shows
//!   while [`Toasts::hold`] is on, under the away report. Each [`ToastKind`] can be turned off; the log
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

use rules::event::{Event, StopReason};
use rules::state::Rarity;
use rules::{Refusal, Sim};
use shuyi::ui::input::PointerInput;

use crate::fmt::{Fmt, STEPS_PER_SECOND};
use crate::pages::bank::Fact;
use crate::pages::upgrade::stuff;
use crate::pages::{action_icon, action_name, any_of, tool_name};
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::overlay::{FloaterView, LogRow, LogView, ToastKind, ToastView};
use crate::view::{IconRef, TabView};

use super::intent::Intent;
use super::state::UiState;

/// A part within this many ticks of the toast it matches grows it.
pub const MERGE_TICKS: u32 = 60;
/// How long a toast shows.
pub const LIFE_TICKS: u32 = 180;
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
    },
    /// A recipe was learned: its name.
    Learned(String),
    /// Money changed, in copper coins.
    Coins(i64),
    /// A thing was upgraded: its name, its quality before and now, and
    /// whether no step of the last pass missed.
    Upgraded(String, (u32, u32), bool),
    /// A worn thing got quality back: its name and its quality now.
    Restored(String, u32),
    /// A thing in use is worn, and there is nothing to bring it back with:
    /// its name, and what it takes.
    CantRestore(String, String),
    /// A rare find: its tier (1 rare, 2 supreme, 3 fantastic) and item.
    Rare(u8, String),
    /// The work stopped by itself: why, in words.
    Stopped(String),
    /// A meal is over and nothing is next: what it was.
    MealOver(String),
    /// A command was refused: why, in words.
    Refused(String),
    /// A short time away was caught up: its steps.
    Away(u64),
}

impl Part {
    /// The icon of its kind, for one with none of its own.
    // check-text: not player text, icon ids
    fn icon(&self) -> &'static str {
        match self {
            Part::Coins(_) => "coins",
            Part::Rare(..) => "spark",
            Part::Upgraded(..) | Part::Restored(..) | Part::CantRestore(..) => "page.tools",
            Part::Stopped(_) | Part::MealOver(_) => "page.log",
            Part::Away(_) => "meter.rested",
            Part::Got { .. } | Part::Level { .. } | Part::Learned(_) | Part::Refused(_) => {
                "unknown"
            }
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
            Part::Got { .. } | Part::Upgraded(..) | Part::Restored(..) => ToastKind::Got,
            Part::Level { .. } | Part::Learned(_) => ToastKind::Level,
            Part::Coins(_) => ToastKind::Coins,
            Part::Rare(..) => ToastKind::Rare,
            Part::Stopped(_) | Part::MealOver(_) => ToastKind::Stopped,
            Part::Refused(_) | Part::CantRestore(..) => ToastKind::Refused,
            Part::Away(_) => ToastKind::Away,
        }
    }

    /// How long its toast shows.
    pub fn life(&self) -> u32 {
        match self {
            Part::Rare(..) | Part::CantRestore(..) => LONG_LIFE_TICKS,
            _ => LIFE_TICKS,
        }
    }

    /// Whether `other` is the same thing: one item's gets, one skill's
    /// levels, coins.
    fn same(&self, other: &Part) -> bool {
        match (self, other) {
            (Part::Got { item, .. }, Part::Got { item: i, .. }) => item == i,
            (Part::Level { skill, .. }, Part::Level { skill: s, .. }) => skill == s,
            (Part::Coins(_), Part::Coins(_)) => true,
            // One that goes on from where the other ended.
            (Part::Upgraded(a, (_, to), _), Part::Upgraded(b, (from, _), _)) => {
                a == b && to == from
            }
            (Part::Restored(a, _), Part::Restored(b, _)) => a == b,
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
            (Part::Level { level, .. }, Part::Level { level: l, .. }) => *level = (*level).max(*l),
            (Part::Coins(a), Part::Coins(b)) => *a = a.saturating_add(*b),
            (Part::Upgraded(_, (_, to), clean), Part::Upgraded(_, (_, now), c)) => {
                (*to, *clean) = (*now, *c);
            }
            (Part::Restored(_, ql), Part::Restored(_, now)) => *ql = *now,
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
            Part::Level { .. } => &mut self.levels,
            Part::Rare(..) => &mut self.rare,
            Part::Learned(_)
            | Part::Upgraded(..)
            | Part::Restored(..)
            | Part::CantRestore(..)
            | Part::Stopped(_)
            | Part::MealOver(_)
            | Part::Refused(_)
            | Part::Away(_) => return,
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
}

/// A floater rising.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floater {
    /// Its words.
    pub text: String,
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
        self.tally.add(&part);
        self.log(&part, &icon);
        if self.off.contains(&part.kind()) {
            return;
        }
        let all = self.waiting.iter_mut().rev();
        let mut all = all.chain(self.shown.iter_mut().rev());
        if let Some(toast) = all.find(|t| t.age < MERGE_TICKS && t.part.same(&part)) {
            toast.part.merge(&part);
            toast.age = 0;
            return;
        }
        self.waiting.push_back(Toast { part, icon, age: 0 });
        self.fill();
        while self.waiting.len() > MAX_WAITING {
            self.waiting.pop_front();
        }
    }

    /// Lets in those waiting while there is room.
    fn fill(&mut self) {
        while self.shown.len() < MAX_TOASTS
            && let Some(next) = self.waiting.pop_front()
        {
            self.shown.push(next);
        }
    }

    /// Forgets every toast: a report has the same news.
    pub fn clear(&mut self) {
        self.shown.clear();
        self.waiting.clear();
    }

    /// Notes `part` in the log, merged into its newest line when they are
    /// the same thing.
    fn log(&mut self, part: &Part, icon: &str) {
        let now = self.now;
        // Work that finds one thing or another says each once: what came in
        // joins its line among the newest, if only such lines are newer.
        let among = if part.kind() == ToastKind::Got {
            FINDS_AMONG
        } else {
            1
        };
        let gain = part.kind() == ToastKind::Got;
        let newest = self.log.iter_mut().take(among);
        let mut joined = newest
            .take_while(|line| !gain || line.part.kind() == ToastKind::Got)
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
        });
        self.log.truncate(LOG_LINES);
    }

    /// Adds a floater saying `text`.
    pub fn float(&mut self, text: String) {
        self.floaters.push(Floater { text, age: 0 });
        if self.floaters.len() > MAX_FLOATERS {
            self.floaters.remove(0);
        }
    }

    /// Ages every toast and floater by `ticks`; those past their life go.
    pub fn tick(&mut self, ticks: u32) {
        self.now = self.now.saturating_add(u64::from(ticks));
        if !self.hold {
            for toast in &mut self.shown {
                toast.age = toast.age.saturating_add(ticks);
            }
            // A long one doesn't keep others waiting.
            let most = if self.waiting.is_empty() {
                LONG_LIFE_TICKS
            } else {
                LIFE_TICKS
            };
            self.shown.retain(|t| t.age < t.part.life().min(most));
            self.fill();
        }
        for floater in &mut self.floaters {
            floater.age = floater.age.saturating_add(ticks);
        }
        self.floaters.retain(|f| f.age < FLOATER_TICKS);
    }

    /// Takes the toast at `index` away (a click on it).
    pub fn dismiss(&mut self, index: usize) {
        if index < self.shown.len() {
            self.shown.remove(index);
            self.fill();
        }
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

    /// The toasts' views.
    pub fn views(&self, text: &Text<'_>, fmt: &Fmt) -> Vec<ToastView> {
        let shown = self.shown.iter().filter(|_| !self.hold);
        shown
            .map(|t| ToastView {
                kind: t.part.kind(),
                icon: IconRef::new(t.icon.clone()),
                text: words(&t.part, text, fmt),
                copper: t.part.copper(),
                age: t.age,
                life: t.part.life(),
            })
            .collect()
    }

    /// The floaters' views.
    pub fn floater_views(&self) -> Vec<FloaterView> {
        self.floaters
            .iter()
            .map(|f| FloaterView {
                text: f.text.clone(),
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
            ql,
            ago,
        }
    }

    /// Shows the toasts and floaters of `events`, from `sim`'s world.
    pub fn events(&mut self, events: &[Event], sim: &Sim, text: &Text<'_>, fmt: &Fmt) {
        for event in events {
            if let Event::Gained { skill, by } = event {
                let name = &sim.content.skills.get(*skill).id;
                let skill = text.get(&format!("skill.{name}"));
                let gain = fmt.gain_small(i64::from(by.0));
                self.float(
                    text.ctx()
                        .text_with("toast.gain", &[("gain", &gain), ("skill", &skill)]),
                );
            }
        }
        for (part, icon) in parts(events, sim, text) {
            self.add_with(part, icon);
        }
    }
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
            })
            .collect(),
        rows: toasts.log_rows(LOG_TABS[tab].1, text, &fmt),
        empty: text.get(if toasts.log.is_empty() {
            "log.empty"
        } else {
            "log.none"
        }),
        empty_how: text.get("log.empty_how"),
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

/// What a click on the log page asks for: another tab.
pub fn log_input(view: &LogView, pointer: &PointerInput) -> Vec<Intent> {
    pointer
        .clicked
        .filter(|hit| hit.widget == widget::TAB)
        .and_then(|hit| u8::try_from(hit.item).ok())
        .filter(|&tab| usize::from(tab) < view.tabs.len())
        .map(Intent::Tab)
        .into_iter()
        .collect()
}

/// The parts of `events` a toast shows, named from `sim`'s content, each
/// with its picture's icon id.
pub fn parts(events: &[Event], sim: &Sim, text: &Text<'_>) -> Vec<(Part, String)> {
    let content = &sim.content;
    let item = |id| text.get(&format!("item.{}", content.items.get(id).id));
    let learned = events.iter().any(|e| matches!(e, Event::Learned { .. }));
    // A thing brought back to its best, as asked: that is said already.
    let restored = events.iter().any(|e| matches!(e, Event::Restored { .. }));
    let mut parts = Vec::new();
    for event in events {
        let part = match event {
            // The one dish asked for is cooked: what it was is the news.
            Event::Stopped {
                why: StopReason::UntilMet,
            } if learned || restored => None,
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
            Event::CantRestore { item: id, tag } => {
                Some(Part::CantRestore(item(*id), stuff(content, *tag, text)))
            }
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
            }),
            Event::Coins { delta } => Some(Part::Coins(*delta)),
            Event::MealOver { item: id } => Some(Part::MealOver(item(*id))),
            Event::Rarity { tier, item: id } => Some(Part::Rare(tier_of(*tier), item(*id))),
            Event::Stopped { why } => Some(Part::Stopped(stop_words(why, sim, text))),
            _ => None,
        };
        let icon = match event {
            Event::Got { key, .. } => Some(&content.items.get(key.item).icon),
            Event::Made { item, .. }
            | Event::Rarity { item, .. }
            | Event::Improved { item, .. }
            | Event::Restored { item, .. }
            | Event::CantRestore { item, .. }
            | Event::MealOver { item }
            // What it stopped for want of.
            | Event::Stopped {
                why: StopReason::OutOfInputs(item),
            } => Some(&content.items.get(*item).icon),
            Event::Whole { skill, .. } => Some(&content.skills.get(*skill).icon),
            _ => None,
        };
        let dish = match event {
            Event::Learned { action } => {
                Some(action_icon(content, content.actions.get(*action)).id)
            }
            _ => None,
        };
        parts.extend(part.map(|part| {
            let own = || match event {
                Event::Stopped { why } => stop_icon(why).to_owned(),
                _ => part.icon().to_owned(),
            };
            let icon = icon.cloned().or(dish).unwrap_or_else(own);
            (part, icon)
        }));
    }
    parts
}

/// The icon of why the work stopped, for a reason that is about no item.
// check-text: not player text, icon ids
pub const fn stop_icon(why: &StopReason) -> &'static str {
    match why {
        StopReason::BankFull => "page.bank",
        StopReason::Died | StopReason::Rule(_) => "group.combat",
        StopReason::NoTool(_) => "page.tools",
        _ => "page.log",
    }
}

/// A rarity's tier: 0 common, 1 rare, 2 supreme, 3 fantastic.
fn tier_of(rarity: Rarity) -> u8 {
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
    let item = |id| text.get(&format!("item.{}", content.items.get(id).id));
    match why {
        StopReason::OutOfInputs(id) => ctx.text_with("stop.out_of", &[("item", &item(*id))]),
        StopReason::OutOfAny(tag) => {
            let any = any_of(content, *tag, text);
            ctx.text_with("stop.needs", &[("item", &any)])
        }
        StopReason::NoTool(kind) => {
            let tool = tool_name(content, *kind, text);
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
    match refusal {
        Refusal::NoTool(kind) => {
            let tool = tool_name(content, *kind, text);
            ctx.text_with("refused.no_tool", &[("tool", &tool)])
        }
        Refusal::NoInputs(id) => {
            let item = text.get(&format!("item.{}", content.items.get(*id).id));
            ctx.text_with("refused.no_inputs", &[("item", &item)])
        }
        Refusal::NoneOf(tag) => {
            let any = any_of(content, *tag, text);
            ctx.text_with("refused.no_inputs", &[("item", &any)])
        }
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
    }
}

/// `part` in words.
pub fn words(part: &Part, text: &Text<'_>, fmt: &Fmt) -> String {
    let ctx = text.ctx();
    match part {
        Part::Got {
            item,
            count,
            ql_sum,
        } => {
            let ql = u32::try_from(ql_sum / (*count).max(1)).unwrap_or(u32::MAX);
            let n = fmt.count(i64::try_from(*count).unwrap_or(i64::MAX));
            ctx.text_with(
                "toast.got",
                &[("count", &n), ("item", item), ("ql", &fmt.ql(ql))],
            )
        }
        Part::Level { skill, level } => {
            ctx.text_with("toast.level", &[("skill", skill), ("level", level)])
        }
        Part::Learned(dish) => ctx.text_with("toast.learned", &[("dish", dish)]),
        Part::Coins(delta) => {
            let coins = fmt.coins(delta.unsigned_abs());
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
        Part::Restored(item, ql) => {
            ctx.text_with("toast.restored", &[("item", item), ("ql", &fmt.ql(*ql))])
        }
        Part::CantRestore(item, what) => {
            ctx.text_with("toast.cant_restore", &[("item", item), ("what", what)])
        }
        Part::Rare(tier, item) => {
            let key = match tier {
                3 => "toast.fabled",
                2 => "toast.masterwork",
                _ => "toast.rare",
            };
            ctx.text_with(key, &[("item", item)])
        }
        Part::MealOver(item) => ctx.text_with("toast.meal_over", &[("item", item)]),
        Part::Stopped(why) => ctx.text_with("toast.stopped", &[("why", why)]),
        Part::Refused(why) => ctx.text_with("toast.refused", &[("why", why)]),
        Part::Away(steps) => ctx.text_with("toast.away", &[("time", &fmt.duration_steps(*steps))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // check-text: not player text, test names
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
    fn toasts_age_by_ticks_and_rare_ones_last_longer() {
        let mut toasts = Toasts::default();
        toasts.add(log(1, 0));
        // check-text: not player text, test names
        toasts.add(Part::Rare(1, "birch log".to_owned()));
        toasts.float("+0.022230".to_owned());
        toasts.tick(FLOATER_TICKS);
        assert_eq!(toasts.floaters.len(), 0);
        toasts.tick(LIFE_TICKS - FLOATER_TICKS);
        assert_eq!(toasts.shown.len(), 1);
        assert_eq!(toasts.shown[0].part.kind(), ToastKind::Rare);
        toasts.tick(LONG_LIFE_TICKS - LIFE_TICKS);
        assert_eq!(toasts.shown.len(), 0);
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
        });
        toasts.add(Part::Level {
            // check-text: not player text, test names
            skill: "Woodcutting".to_owned(),
            level: 3,
        });
        assert_eq!((toasts.shown.len(), toasts.waiting.len()), (2, 1));
        assert_eq!(
            toasts.waiting[0].part,
            Part::Level {
                // check-text: not player text, test names
                skill: "Woodcutting".to_owned(),
                level: 3
            }
        );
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
        toasts.events(&events, &sim, &text, &fmt);
        let skill_name = text.get("skill.woodcutting");
        assert_eq!(
            toasts.floater_views()[0].text,
            format!("+0.0222 {skill_name}")
        );
        let views = toasts.views(&text, &fmt);
        assert_eq!(views.len(), 2, "{views:?}");
        let name = text.get("item.log_birch");
        let want = ctx.text_with(
            "toast.got",
            &[("count", &"7"), ("item", &name), ("ql", &"31.20")],
        );
        assert_eq!(views[0].text, want);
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
