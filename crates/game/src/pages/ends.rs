//! When work stops by itself, in words (ticket 0708): on the sheet it is begun from,
//! in the bar at the top of the window and in the report of a time away. The rules
//! work it out ([`rules::work::ends`]) when something is changed and every 20 seconds,
//! more often near the end, and it counts down between.

use rules::content::kinds::action::ActionKind;
use rules::roads;
use rules::state::{Activity, Until};
use rules::units::Steps;
use rules::work::{
    self,
    ends::{self, Ends},
};
use rules::{ActionId, Command, InstanceId, Pts, Sim, StopReason};
use serde::Serialize;

use crate::fmt::Fmt;
use crate::shell::intent;
use crate::shell::state::UiState;
use crate::shell::toasts::stop_words;
use crate::skin::widget;
use crate::text::Text;
use crate::view::PageView;

/// When some work stops.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct EndsView {
    /// How long until then, and why (`Runs out in 2h 14m: iron lump`).
    pub text: String,
    /// How many more it makes (`about 240 more`); empty where it makes nothing.
    pub more: String,
    /// The same without what or why, where there is no room (`Runs out in 2h 14m`).
    pub short: String,
    /// It stops because all of it is done.
    pub done: bool,
}

/// What the character goes on with when the `job` begun now ends, or for none what it
/// does now ([`work::then`]): `Then back to: Nettles`.
pub fn then(sim: &Sim, job: Option<(ActionId, Until)>, text: &Text<'_>) -> Option<String> {
    let next = work::then(sim, job)?;
    let work = super::combat::doing_words(sim, &next, text)?;
    Some(text.ctx().text_with("ends.then", &[("work", &work)]))
}

/// Something told, and from when.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    job: (ActionId, Until),
    /// What is worked on, and the whole level of the skill.
    on: (Option<InstanceId>, u32),
    at: Steps,
    ends: Option<Ends>,
}

/// What was worked out last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndsUi {
    /// Of the work under way.
    now: Option<Told>,
    /// Of what the sheet shown would begin.
    sheet: Option<Told>,
    /// Of the station shown.
    loads: Option<Told>,
    /// How many were worked out: each is dear, so a test counts them.
    pub worked_out: u32,
}

/// Told again after this long at most, and sooner near the end, where a miss counts.
const AGAIN: u64 = 20 * Steps::PER_SECOND;

/// `ends` of `job`, as `told` said it if that still holds, else worked out anew.
fn ask(
    sim: &Sim,
    (told, worked_out): (&mut Option<Told>, &mut u32),
    job: (ActionId, Until),
    ends: impl FnOnce() -> Option<Ends>,
) -> Option<Ends> {
    let now = sim.world.now;
    let target = match &sim.world.activity {
        Activity::Working(work) if work.action == job.0 => work.target,
        _ => None,
    };
    let skill = sim.content.actions.get(job.0).skill;
    let level = sim.world.skills[usize::from(skill.0)].0 / Pts::SCALE;
    let on = (target, level);
    let holds = |t: &Told| {
        let left = t.ends.as_ref().map_or(u64::MAX, |ends| ends.steps);
        let again = AGAIN.min((left / 20).max(Steps::PER_SECOND));
        t.job == job && t.on == on && t.at <= now && now.0 - t.at.0 < again
    };
    let told = match told {
        Some(told) if holds(told) => told,
        told => {
            *worked_out += 1;
            told.insert(Told {
                job,
                on,
                at: now,
                ends: ends(),
            })
        }
    };
    told.ends.clone()
}

impl EndsUi {
    /// Something changed: all is worked out anew.
    pub fn forget(&mut self) {
        *self = EndsUi {
            worked_out: self.worked_out,
            ..EndsUi::default()
        };
    }

    /// Works out when the work under way stops, if anything that rests on has changed.
    pub fn settle(&mut self, sim: &Sim) {
        if let Activity::Working(work) = &sim.world.activity {
            let told = (&mut self.now, &mut self.worked_out);
            ask(sim, told, (work.action, work.until), || ends::ends_now(sim));
        } else {
            self.now = None;
        }
    }

    /// When the work under way stops, or what a round of what is due waits for.
    pub fn now(&self, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<EndsView> {
        let told = self.now.as_ref()?;
        if told.ends.is_none() && ends::is_round(&sim.content, told.job.0) {
            let round = text.get("ends.round");
            return Some(EndsView {
                text: round.clone(),
                short: round,
                ..EndsView::default()
            });
        }
        let mut ends = told.ends.clone()?;
        ends.steps = ends
            .steps
            .saturating_sub(sim.world.now.0.saturating_sub(told.at.0));
        Some(words(sim, told.job.0, &ends, text, fmt))
    }

    /// The same beside the work's own bar, which says it where this attempt is the last.
    pub fn strip(&self, sim: &Sim, text: &Text<'_>, fmt: &Fmt) -> Option<EndsView> {
        let told = self.now.as_ref()?;
        // A pass of an upgrade is several steps, each with a bar of its own.
        let steps = sim.content.actions.get(told.job.0).kind == ActionKind::Improve;
        let last = told.ends.as_ref().is_some_and(|ends| ends.attempts <= 1) && !steps;
        (!last).then(|| self.now(sim, text, fmt))?
    }

    /// What goes on after the work under way, if something ends it.
    pub fn then(&self, sim: &Sim, text: &Text<'_>) -> Option<String> {
        let told = self.now.as_ref()?;
        let stops = match &told.ends {
            Some(ends) => !ends.goes_on,
            None => ends::is_round(&sim.content, told.job.0),
        };
        stops.then(|| then(sim, None, text))?
    }

    /// When `action` would, begun to go on `until` then.
    fn of(&mut self, sim: &Sim, job: (ActionId, Until)) -> Option<Ends> {
        let told = (&mut self.sheet, &mut self.worked_out);
        ask(sim, told, job, || {
            ends::ends(sim, (job.0, None, job.1), &[])
        })
    }

    /// When the station of `action`, which has a load in it, stands still.
    fn loads(&mut self, sim: &Sim, action: ActionId) -> Option<Ends> {
        let (told, now) = (&mut self.loads, sim.world.now.0);
        let asked = (&mut *told, &mut self.worked_out);
        let mut ends = ask(sim, asked, (action, Until::Due), || {
            ends::load_ends(sim, action)
        })?;
        let at = told.as_ref().map_or(now, |told| told.at.0);
        ends.steps = ends.steps.saturating_sub(now.saturating_sub(at));
        Some(ends)
    }
}

/// `words` at the front of a line, with a capital letter.
fn in_front(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// `ends` of `action` in words.
fn words(sim: &Sim, action: ActionId, ends: &Ends, text: &Text<'_>, fmt: &Fmt) -> EndsView {
    let ctx = text.ctx();
    let time = fmt.duration_steps(ends.steps);
    let done = matches!(&ends.why, StopReason::UntilMet)
        || matches!(&ends.why, StopReason::Rule(key) if key == roads::STOPPED_DONE);
    let what = match &ends.why {
        StopReason::OutOfInputs(id) | StopReason::OutOfInputsIn(id, _) => {
            Some(super::item_in_line(&sim.content, *id, text))
        }
        StopReason::OutOfAny(tag)
        | StopReason::OutOfAnyIn(tag, _)
        | StopReason::NoneAllowed(_, tag, _) => Some(super::some_of(&sim.content, *tag, text)),
        StopReason::OutOfFuel(..) => Some(text.get("ends.fuel")),
        _ => None,
    };
    let runs_out = what.is_some();
    let said = match what {
        // The work goes on: it is no end.
        Some(what) if ends.goes_on => {
            let what = in_front(&what);
            ctx.text_with("ends.without", &[("time", &time), ("what", &what)])
        }
        Some(what) => ctx.text_with("ends.runs_out", &[("time", &time), ("what", &what)]),
        None if done => ctx.text_with("ends.done", &[("time", &time)]),
        None if ends.why == StopReason::BankFull => {
            ctx.text_with("ends.bank_full", &[("time", &time)])
        }
        None => {
            let why = stop_words(&ends.why, sim, text);
            ctx.text_with("ends.stops", &[("time", &time), ("why", &why)])
        }
    };
    // What patients leave behind is no count of them.
    let patients = super::workbench::treats(&sim.content, sim.content.actions.get(action));
    let more = if ends.made > 0 && !done && !patients {
        let n = fmt.count(i64::try_from(ends.made).unwrap_or(i64::MAX));
        ctx.text_with("ends.more", &[("n", &n)])
    } else {
        String::new()
    };
    let short = match () {
        () if ends.goes_on => said.clone(),
        () if runs_out => ctx.text_with("ends.runs_short", &[("time", &time)]),
        () if done || ends.why == StopReason::BankFull => said.clone(),
        () => ctx.text_with("ends.stops_short", &[("time", &time)]),
    };
    EndsView {
        text: said,
        more,
        short,
        done,
    }
}

/// The page open now, its sheet saying when its work stops.
pub fn page(sim: &Sim, ui: &mut UiState, text: &Text<'_>, fmt: &Fmt) -> PageView {
    ui.ends.settle(sim);
    let mut page = intent::page_view(&ui.page, text, sim, ui);
    fill(sim, ui, &mut page, text, fmt);
    page
}

/// Says on the sheet of `page` when its work stops.
fn fill(sim: &Sim, ui: &mut UiState, page: &mut PageView, text: &Text<'_>, fmt: &Fmt) {
    let (job, at) = match page {
        PageView::Loads(page) => {
            let rooms = page.station.and_then(|p| sim.world.projects.rooms.get(&p));
            let mut going = rooms.into_iter().flat_map(|r| r.loads.iter().flatten());
            let going = going.find(|load| !load.done).map(|load| load.action);
            if let Some((action, ends)) = going.and_then(|a| Some((a, ui.ends.loads(sim, a)?))) {
                page.about = words(sim, action, &ends, text, fmt).text;
            }
            return;
        }
        PageView::Workbench(page) => {
            let Some(d) = page.detail.as_mut() else {
                return;
            };
            if let Some(load) = &d.load {
                let ends = load.bar.as_ref();
                let ends = ends.and_then(|_| ui.ends.loads(sim, ActionId(d.id)));
                d.ends = ends.map(|ends| words(sim, ActionId(d.id), &ends, text, fmt));
                return;
            }
            if d.one_runs {
                return;
            }
            // Rare things go in one at a time.
            if d.rare.as_ref().is_some_and(|r| !r.picked.is_empty()) {
                let one = (ActionId(d.id), Until::Due);
                d.then = then(sim, (!d.active).then_some(one), text);
                return;
            }
            let until = if d.builds { Until::Due } else { Until::Forever };
            if d.locked.is_some() && !d.active {
                return;
            }
            d.then = then(sim, (!d.active).then_some((ActionId(d.id), until)), text);
            ((ActionId(d.id), until, d.active), &mut d.ends)
        }
        PageView::Cards(_) | PageView::Grove(_) | PageView::Pens(_) | PageView::Plots(_) => {
            return of_rounds(sim, ui, page, text, fmt);
        }
        PageView::Upgrade(page) => {
            let Some(d) = page.detail.as_mut() else {
                return;
            };
            // Its own forecast says when.
            let job = match (&d.foot.progress, &d.start) {
                (Some(_), _) => None,
                (None, &Some(Command::Start { action, until, .. })) if d.foot.button.enabled => {
                    Some((action, until))
                }
                _ => return,
            };
            // Upgrading on and on ends only where something runs out.
            let forever = d.foot.endless;
            d.foot.then = (!forever).then(|| then(sim, job, text)).flatten();
            return;
        }
        PageView::Homestead(page) => {
            let Some(next) = page.detail.as_mut().and_then(|d| d.next.as_mut()) else {
                return;
            };
            let active = next.progress.is_some();
            if next.locked.is_some() && !active {
                return;
            }
            let action = ActionId(next.action);
            next.then = then(sim, (!active).then_some((action, Until::Due)), text);
            let mut ends = None;
            tell(
                sim,
                ui,
                (action, Until::Due, active),
                &mut ends,
                (text, fmt),
            );
            if let Some(ends) = ends {
                next.words = if ends.done {
                    format!("{} · {}", next.pieces, ends.text)
                } else {
                    ends.text
                };
            }
            return;
        }
        PageView::Roads(page) => {
            let d = &mut page.detail;
            let active = d.progress.is_some();
            let Some((action, _)) = sim.content.actions.find(&d.action) else {
                return;
            };
            if d.why.is_some() && !active {
                return;
            }
            d.then = then(sim, (!active).then_some((action, Until::Forever)), text);
            ((action, Until::Forever, active), &mut d.ends)
        }
        _ => return,
    };
    tell(sim, ui, job, at, (text, fmt));
}

/// The same on a page of cards, whose work has no end but may run out of what speeds
/// it up, and on those of a round of what is due: what goes on after it.
fn of_rounds(sim: &Sim, ui: &mut UiState, page: &mut PageView, text: &Text<'_>, fmt: &Fmt) {
    match page {
        PageView::Cards(page) => {
            // How long what speeds it up lasts, before what comes then.
            let card = page.cards.iter_mut().find(|card| card.active);
            let ends = card
                .is_some()
                .then(|| ui.ends.now(sim, text, fmt))
                .flatten();
            if let (Some(card), Some(ends)) = (card, ends)
                && !card.speeds.is_empty()
            {
                card.speeds.insert(1, format!("{}.", ends.text));
            }
            let over = ui.hover.filter(|over| over.widget == widget::CARD.0);
            let over = over.and_then(|over| usize::try_from(over.item).ok());
            for (n, card) in page.cards.iter_mut().enumerate() {
                if card.active || over == Some(n) && card.locked.is_none() {
                    card.stops = stops(sim, ui, (ActionId(card.id), card.active), (text, fmt));
                }
            }
        }
        PageView::Grove(page) => {
            // Before the round, and while it is done.
            let round = rules::grove::round(&sim.content);
            page.then = round.and_then(|a| after_round(sim, a, page.button.enabled, text));
        }
        PageView::Pens(page) => {
            let rounds = sim.content.tuning.ranch.rounds;
            page.then = rounds.and_then(|a| after_round(sim, a, page.rounds.enabled, text));
        }
        PageView::Plots(page) => {
            let works = [false, true].map(|garden| rules::farm::work_of(&sim.content, garden));
            let open = page.foot.round.enabled || page.foot.progress.is_some();
            let mut works = works.into_iter().flatten();
            let now = works
                .clone()
                .find(|&a| is_done(sim, a))
                .or_else(|| works.next());
            page.foot.then = now.and_then(|a| after_round(sim, a, open, text));
        }
        _ => {}
    }
}

/// When the work of a card, `active` or begun now, stops and what goes on then; nothing
/// for work that nothing ends or that goes on without what runs out.
fn stops(
    sim: &Sim,
    ui: &mut UiState,
    (action, active): (ActionId, bool),
    (text, fmt): (&Text<'_>, &Fmt),
) -> Vec<String> {
    if sim.content.actions.get(action).without.is_some() {
        return Vec::new();
    }
    let mut ends = None;
    tell(
        sim,
        ui,
        (action, Until::Forever, active),
        &mut ends,
        (text, fmt),
    );
    let Some(ends) = ends else {
        return Vec::new();
    };
    let next = then(sim, (!active).then_some((action, Until::Forever)), text);
    let said = [ends.text].into_iter().chain(next);
    said.map(|words| format!("{words}.")).collect()
}

/// Whether the character does `action` now.
fn is_done(sim: &Sim, action: ActionId) -> bool {
    sim.world.activity.action() == Some(action)
}

/// [`then`] of the round `action`, under way or `open` to begin.
fn after_round(sim: &Sim, action: ActionId, open: bool, text: &Text<'_>) -> Option<String> {
    let active = is_done(sim, action);
    let job = (!active).then_some((action, Until::Due));
    (active || open).then(|| then(sim, job, text))?
}

/// Puts `at` when `action` stops: the work under way where it is `active`.
fn tell(
    sim: &Sim,
    ui: &mut UiState,
    (action, until, active): (ActionId, Until, bool),
    at: &mut Option<EndsView>,
    (text, fmt): (&Text<'_>, &Fmt),
) {
    *at = if active {
        ui.ends.now(sim, text, fmt)
    } else {
        let ends = ui.ends.of(sim, (action, until));
        ends.map(|ends| words(sim, action, &ends, text, fmt))
    };
}
