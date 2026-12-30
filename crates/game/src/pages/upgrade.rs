//! The Upgrade tab of a workbench page (tickets 0221 and 0231,
//! `docs/design/ui.md` §3, `docs/design/quality.md` §5): the tools, weapons
//! and shields the page's trades upgrade down the left, each by its own, and the one picked
//! on the right: its quality, its best while it is worn, and the player's
//! limit, how far to go, the five steps of a pass with what each uses, and
//! what the whole of it takes before Start is pressed. A worn thing goes
//! back to its best first, in the same work.
//!
//! Every number is the rules' ([`improve::steps`], [`improve::forecast`]).
//! The forecast plays hundreds of passes, so the shell works it out only
//! when what it rests on has changed ([`settle`]).

use std::ops::Range;

use rules::allow::{self, Taker};
use rules::content::Content;
use rules::content::kinds::action::ActionKind;
use rules::content::kinds::improve::ImproveDef;
use rules::content::kinds::page::PageLayout;
use rules::ids::{InstanceId, ItemId, TagId};
use rules::improve::{self, Forecast};
use rules::in_use::InUse;
use rules::refusal::Refusal;
use rules::state::{Activity, ImproveStep, Instance, Pick, StackKey, Until, Work};
use rules::units::{Ql, apply_mults};
use rules::work::check::tool_bonus;
use rules::work::plan::Plan;
use rules::{ActionId, Command, Holding, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::alike;
use super::cards::item_of;
use super::follow::{self, Follow, Now};
use super::need::{self, NeedView, Want};
use super::picks::{self, PickView};
use super::rough::{self, BetterView};
use super::workbench::list_cells;
use super::{gear_facts, item_name, refusal_text, toward};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::intent::{Intent, PageRef};
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, Motion, ScrollView, TabView};

/// The tab's `BUTTON` items; Start is 0, as on every workbench.
pub mod item {
    /// The first of how far to go.
    pub const AIM: u32 = 10;
}

/// How far to upgrade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum Aim {
    /// Five more quality.
    Five,
    /// Ten more.
    Ten,
    /// To the limit of the skill as it is now.
    #[default]
    Limit,
    /// On and on: the work raises the skill, and so the limit.
    On,
    /// Back to its best and no more, for a worn thing.
    Best,
}

impl Aim {
    /// Every one, as their buttons stand: the last only for a worn thing.
    pub const ALL: [Aim; 5] = [Aim::Five, Aim::Ten, Aim::Limit, Aim::On, Aim::Best];

    /// Its words' text key.
    // check-text: not player text, text keys
    const fn key(self) -> &'static str {
        match self {
            Aim::Five => "upgrade.to.five",
            Aim::Ten => "upgrade.to.ten",
            Aim::Limit => "upgrade.to.limit",
            Aim::On => "upgrade.to.on",
            Aim::Best => "upgrade.to.best",
        }
    }

    /// When work on a thing that was at `best` stops, under `limit`.
    fn until(self, best: Ql, limit: Ql) -> Until {
        let more = |n: u32| Until::QlAtLeast(best.add_capped(Ql(n * Ql::SCALE)).min(limit));
        match self {
            Aim::Five => more(5),
            Aim::Ten => more(10),
            Aim::Limit => Until::QlAtLeast(limit),
            Aim::On => Until::Forever,
            Aim::Best => Until::QlAtLeast(best),
        }
    }

    /// Whether it can be chosen for `held`, which work `raises` or not,
    /// under `limit`.
    fn open(self, held: &Instance, raises: bool, limit: Ql) -> bool {
        let worn = held.ql < held.best;
        match self {
            Aim::Best => worn,
            // A new player sees how far it could go.
            _ if !worn && !raises => true,
            Aim::On => raises,
            Aim::Five | Aim::Ten | Aim::Limit => raises && held.best < limit,
        }
    }
}

/// What a forecast rests on: it is worked out again when any of it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Basis {
    thing: InstanceId,
    held: Instance,
    until: Until,
    /// Of each step, its odds, its length, what it adds, and the units left.
    steps: Vec<(u32, u32, Ql, u64)>,
    /// Which units its steps take, and the quality of all there are, summed.
    pick: (Pick, u64),
    /// The units left of what brings it back to its best.
    restores: u64,
}

/// What the player asked of the Upgrade tabs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpgradeUi {
    /// The thing picked.
    pub picked: Option<InstanceId>,
    /// Where it goes as its number changes.
    pub follow: Follow,
    /// How far to go.
    pub aim: Aim,
    /// The thing the pointer went down on: the list may move before it
    /// comes up.
    pressed: Option<InstanceId>,
    /// What it would take, and what that was worked out from.
    forecast: Option<(Basis, Forecast)>,
}

/// As many things all get their words, in sight or not.
const WORDED: usize = 60;
/// The rows of cells a thing's row has.
pub const ROW_CELLS: i32 = 3;

/// How many things `cells` rows of cells under the page's tabs list at once.
pub fn rows_in(cells: i32) -> usize {
    usize::try_from(cells / ROW_CELLS).unwrap_or(0)
}

/// A thing in the list. One of a long list that is out of sight has no words, only what
/// it is and whether it is picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct ThingRow {
    /// It, for commands.
    pub instance: Option<InstanceId>,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How many plain copies it stands for; empty for one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub count: String,
    /// Its rarity: 0 common to 3 fabled.
    pub rarity: u8,
    /// Its quality: of several the best.
    pub ql: String,
    /// Its quality's band.
    pub band: u8,
    /// Its best if it is worn, else whether it is in use or at the limit, in
    /// words.
    pub note: String,
    /// Whether it is in use.
    pub used: bool,
    /// Whether it is the one picked.
    pub selected: bool,
    /// The running attempt on it: steps done of its length.
    pub progress: Option<(u32, u32)>,
}

/// How far a step of the pass is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum StepState {
    /// Still to come.
    #[default]
    Waiting,
    /// The next one, or the one being done.
    Now,
    /// Done in this pass.
    Done,
}

/// A step of a pass.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StepView {
    /// Its id.
    pub id: String,
    /// Its name (`Quench`).
    pub name: String,
    /// The icon of the tool or the material it uses.
    pub icon: IconRef,
    /// What it uses: the tool, or how much of the material there is.
    pub uses: String,
    /// Its chance to work, or none while something lacks.
    pub chance: String,
    /// How far it is.
    pub state: StepState,
    /// Whether what it uses lacks.
    pub missing: bool,
    /// What it uses, and where it is had, there or not.
    pub need: NeedView,
}

/// Where the thing is worked on: what it will take, or how it goes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FootView {
    /// Its first line.
    pub first: String,
    /// Its second.
    pub second: String,
    /// Which of them are a warning.
    pub warns: [bool; 2],
    /// What it waits for, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
    /// What its second line tells of using, where the player can choose of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<NeedView>,
    /// How far the skill is toward the level asked, when that is why it
    /// can't start.
    pub toward: Option<(u32, u32)>,
    /// The running attempt: steps done of its length.
    pub progress: Option<(u32, u32)>,
    /// Start or Stop.
    pub button: ButtonView,
    /// Whether the button goes to the recipe of a better one instead.
    #[serde(skip)]
    pub leads: bool,
}

/// The thing picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UpgradeDetail {
    /// What Start asks for, if it can.
    #[serde(skip)]
    pub start: Option<Command>,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// Its rarity: 0 common to 3 fabled.
    pub rarity: u8,
    /// Its quality.
    pub ql: String,
    /// The same, raw.
    pub ql_raw: u32,
    /// The best it has been, raw.
    pub best_raw: u32,
    /// The same in words, while it is worn.
    pub best: Option<String>,
    /// Its quality's band.
    pub band: u8,
    /// Whether the work under way brings it back to its best.
    pub restoring: bool,
    /// The quality to stop at, raw.
    pub goal: u32,
    /// The highest quality the skill allows, raw.
    pub limit: u32,
    /// Your limit, the time a pass takes, the skill an hour teaches.
    pub facts: Vec<(String, String)>,
    /// What the goal's quality is good for.
    pub effect: String,
    /// What a tool's metal gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metal: Option<String>,
    /// How far to go, each with its button, the one chosen lit.
    pub aims: Vec<(Aim, ButtonView)>,
    /// The steps of a pass, in order.
    pub steps: Vec<StepView>,
    /// What the pass has come to so far.
    pub pass: String,
    /// Which quality of material the steps use.
    pub pick: Option<PickView>,
    /// Where it is worked on.
    pub foot: FootView,
    /// What to make in its place, for a free thing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub better: Option<BetterView>,
    /// How the work on it moves, while it runs.
    pub motion: Option<Motion>,
    /// What that work uses: a tool, or a material.
    pub using: (Option<IconRef>, Option<IconRef>),
}

/// The Upgrade tab's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct UpgradeView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The things there are.
    pub things: Vec<ThingRow>,
    /// What the list says without any.
    pub empty: Option<String>,
    /// What the quality is called.
    pub quality: String,
    /// The one picked.
    pub detail: Option<Box<UpgradeDetail>>,
}

/// The upgrading actions of the tab `ui` shows, one a trade; none if it is no
/// Upgrade tab.
fn trades(sim: &Sim, ui: &UiState) -> Vec<ActionId> {
    let improves = |a: &ActionId| sim.content.actions.get(*a).kind == ActionKind::Improve;
    let found = super::page_of(sim, ui).and_then(|(_, page)| {
        let tabs = super::tabs(sim, page);
        let (_, actions) = tabs.get(super::shown_tab(ui, tabs.len()))?;
        actions
            .first()
            .is_some_and(improves)
            .then(|| actions.clone())
    });
    let bench = super::layout(sim, ui) == Some(PageLayout::Workbench);
    found.filter(|_| bench).unwrap_or_default()
}

/// The upgrading action of the tab `ui` shows, if it is an Upgrade tab: the
/// one that works on the thing told of.
pub fn shown(sim: &Sim, ui: &UiState) -> Option<ActionId> {
    look(sim, ui).0
}

/// The action the Upgrade tab `ui` shows works by, and the thing it tells of.
fn look(sim: &Sim, ui: &UiState) -> (Option<ActionId>, Option<InstanceId>) {
    let trades = trades(sim, ui);
    if trades.is_empty() {
        return (None, None);
    }
    let thing = subject(
        sim,
        &ui.upgrade,
        &things(sim, &InUse::of(sim), &ui.upgrade, &trades),
    );
    let held = thing.and_then(|id| sim.world.bank.instances.get(&id));
    let own = held.and_then(|i| trade(sim, &trades, i.item));
    (own.or_else(|| trades.first().copied()), thing)
}

/// The thing the Upgrade tab `ui` shows tells of, and the action that works on it.
pub fn told(sim: &Sim, ui: &UiState) -> Option<(ActionId, InstanceId)> {
    let (action, thing) = look(sim, ui);
    Some((action?, thing?))
}

/// The one of `trades` that works on `item`.
fn trade(sim: &Sim, trades: &[ActionId], item: ItemId) -> Option<ActionId> {
    let content = &sim.content;
    let mut trades = trades.iter().copied();
    trades.find(|&a| improve::profile(content, content.actions.get(a), item).is_some())
}

/// What `trades` work on: what is in use, then the rest; each in the content's order, so nothing moves as it gets better.
/// The plain copies of one item and rarity are a row or two, each with how many they are:
/// the one in use with those just like it, and the others, by the one picked or the best.
fn things(
    sim: &Sim,
    in_use: &InUse<'_>,
    ui: &UpgradeUi,
    trades: &[ActionId],
) -> Vec<(InstanceId, u64)> {
    let bank = &sim.world.bank.instances;
    let used = |id: InstanceId| in_use.uses(Holding::Instance(id));
    let works = |item: ItemId| trade(sim, trades, item).is_some();
    let own = bank.own().iter().filter(|(_, i)| works(i.item));
    let mut all: Vec<_> = own.map(|(&id, i)| (!used(id), i.item, id, 1)).collect();
    for ((item, rarity), copies) in bank.copies().filter(|((item, _), _)| works(*item)) {
        let Some((&best, those)) = copies.last_key_value() else {
            continue;
        };
        let key = StackKey {
            rarity,
            ..StackKey::common(item)
        };
        let mut left = alike::of(sim, key, false).map_or(0, |alike| alike.all().count);
        let apart = used(best);
        if apart {
            all.push((false, item, best, those.count));
            left -= those.count;
        }
        let mut others = copies.keys().rev().skip(usize::from(apart)).copied();
        let first = others.next();
        let picked = ui.picked.filter(|id| copies.contains_key(id));
        let shown = picked.filter(|&id| !(apart && id == best)).or(first);
        all.extend(shown.map(|id| (true, item, id, left)));
    }
    all.sort_unstable();
    all.into_iter().map(|(_, _, id, n)| (id, n)).collect()
}

/// The work done on a thing now, if any is.
fn work_on(sim: &Sim) -> Option<(&Work, InstanceId)> {
    match &sim.world.activity {
        Activity::Working(work) => Some((work, work.target?)),
        _ => None,
    }
}

/// The one of `things` that is told of: the one picked, else the one worked
/// on, else the first.
fn subject(sim: &Sim, ui: &UpgradeUi, things: &[(InstanceId, u64)]) -> Option<InstanceId> {
    let there = |id: &InstanceId| things.iter().any(|(own, _)| own == id);
    let worked = work_on(sim).map(|(_, id)| id);
    let named = ui.picked.filter(there).or(worked.filter(there));
    named.or_else(|| things.first().map(|&(id, _)| id))
}

/// How the work on `thing` by `action` goes, if it runs.
fn runs(sim: &Sim, action: ActionId, thing: InstanceId) -> Option<&Work> {
    let (work, on) = work_on(sim)?;
    (on == thing && work.action == action).then_some(work)
}

/// How far the one told of, `held`, is to go: as chosen, or for a worn one
/// that can't go there, back to its best.
fn aim(sim: &Sim, ui: &UpgradeUi, action: ActionId, held: &Instance) -> Aim {
    let limit = improve::limit(&sim.content, &sim.world, action);
    let open = |aim: Aim| aim.open(held, improve::raises(sim, action, held.item), limit);
    match ui.aim {
        aim if open(aim) => aim,
        _ if open(Aim::Best) => Aim::Best,
        Aim::Best => Aim::default(),
        aim => aim,
    }
}

/// When work on `thing` stops: as the work running does, else as chosen.
fn until(sim: &Sim, ui: &UpgradeUi, action: ActionId, thing: InstanceId) -> Until {
    if let Some(work) = runs(sim, action, thing) {
        return work.until;
    }
    let Some(held) = sim.world.bank.instances.get(&thing) else {
        return Until::Forever;
    };
    let limit = improve::limit(&sim.content, &sim.world, action);
    aim(sim, ui, action, held).until(held.best, limit)
}

/// How many units of `tag` that `action` may use the bank holds unlocked for
/// `pick`, and the quality of all of them, summed.
fn stock(sim: &Sim, (action, tag): (ActionId, TagId), pick: Pick) -> (u64, u64) {
    let rule = allow::rule(&sim.content, &sim.world, Taker::Action(action), tag);
    let items = allow::fits(&sim.content, tag).iter();
    let items = items.filter(|&&item| rule.may(item));
    let stacks = items.flat_map(|&i| sim.world.bank.stacks_of(i));
    let stacks = stacks.filter(|(key, stack)| key.is_plain() && !stack.locked);
    stacks.fold((0, 0), |(count, sum), (_, stack)| {
        (count + stack.count_of(pick), sum + stack.ql_sum)
    })
}

/// How many units of `tag` the bank holds for `action` and `pick`.
fn units(sim: &Sim, by: (ActionId, TagId), pick: Pick) -> u64 {
    stock(sim, by, pick).0
}

/// Before the tab is built: works out what the thing told of would take, if
/// anything that rests on has changed.
pub fn settle(sim: &Sim, ui: &mut UiState) {
    // What was picked may have another number now.
    if let Some(id) = ui.upgrade.picked {
        let now = ui.upgrade.follow.look(sim, Holding::Instance(id), false);
        if let Some(Now::One(id) | Now::Copies(_, id)) = now {
            ui.upgrade.picked = Some(id);
        }
    }
    let (Some(action), thing) = look(sim, ui) else {
        ui.upgrade.forecast = None;
        return;
    };
    let held = thing.and_then(|id| Some((id, sim.world.bank.instances.get(&id)?)));
    let Some((thing, held)) = held else {
        ui.upgrade.forecast = None;
        return;
    };
    let until = until(sim, &ui.upgrade, action, thing);
    let steps = improve::steps(sim, action, thing).into_iter();
    let pick = sim.world.settings.pick(action);
    let mut sum = 0;
    let steps = steps.filter_map(|plan| {
        let up = plan.upgrade?;
        let left = match up.uses {
            ImproveStep::Material(tag) => {
                let (left, quality) = stock(sim, (action, tag), pick);
                sum += quality;
                left
            }
            ImproveStep::Tool(_) => 0,
        };
        Some((plan.chance.0, plan.steps, up.part, left))
    });
    let basis = Basis {
        thing,
        held: held.clone(),
        until,
        steps: steps.collect(),
        pick: (pick, sum),
        restores: improve::restores(&sim.content, held.item)
            .map_or(0, |tag| units(sim, (action, tag), Pick::Best)),
    };
    if ui
        .upgrade
        .forecast
        .as_ref()
        .is_some_and(|(b, _)| *b == basis)
    {
        return;
    }
    let forecast = improve::forecast(sim, action, thing, until);
    ui.upgrade.forecast = forecast.map(|f| (basis, f));
}

/// Shows `thing` on the Upgrade tab of its trade.
pub fn go(ui: &mut UiState, sim: &Sim, thing: InstanceId) {
    let content = &sim.content;
    let held = sim.world.bank.instances.get(&thing);
    let Some(action) = held.and_then(|i| improve::action_for(content, i.item)) else {
        return;
    };
    let found = content.pages.iter().find_map(|(_, page)| {
        let tabs = (0u8..).zip(super::tabs(sim, page));
        let mut tabs = tabs.filter(|(_, (_, actions))| actions.contains(&action));
        tabs.next().map(|(tab, _)| (page.id.clone(), tab))
    });
    if let Some((page, tab)) = found {
        ui.page = PageRef::Page(page);
        ui.tabs.insert(ui.page.clone(), tab);
        ui.scrolls.remove(&ui.page);
        ui.bench.leave();
        ui.upgrade.picked = Some(thing);
    }
}

/// The Upgrade tab `ui` shows, where `action` works on the thing told of.
pub fn build(sim: &Sim, ui: &UiState, action: ActionId, text: &Text<'_>) -> UpgradeView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return UpgradeView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let trades = trades(sim, ui);
    let in_use = InUse::of(sim);
    let things = things(sim, &in_use, &ui.upgrade, &trades);
    let picked = subject(sim, &ui.upgrade, &things);
    let limit = improve::limit(&sim.content, &sim.world, action);
    // Of a long list only the rows in sight, as the shell's scroll bar will have it,
    // get their words.
    let shown_rows = rows_in(list_cells(text));
    let window = ScrollView::new(ui.scroll(), shown_rows, things.len());
    let first = usize::from(window.first);
    let in_sight = |n: usize| things.len() <= WORDED || (first..first + shown_rows).contains(&n);
    let row = |(n, &(id, count)): (usize, &(InstanceId, u64))| {
        if !in_sight(n) {
            return Some(ThingRow {
                instance: Some(id),
                selected: Some(id) == picked,
                ..ThingRow::default()
            });
        }
        let held = sim.world.bank.instances.get(&id)?;
        let own = trade(sim, &trades, held.item)?;
        let def = sim.content.actions.get(own);
        let limit = improve::limit(&sim.content, &sim.world, own);
        let steps = improve::profile(&sim.content, def, held.item);
        let raised = steps.is_some_and(|p| !p.steps.is_empty());
        // check-text: not player text, text keys
        let note = match () {
            () if raised && held.ql >= limit => "upgrade.row_limit",
            () if in_use.uses(Holding::Instance(id)) => "use.mark",
            () => "upgrade.spare",
        };
        let work = work_on(sim).filter(|(_, on)| *on == id);
        Some(ThingRow {
            instance: Some(id),
            name: item_name(&sim.content, held.item, text),
            icon: IconRef::new(sim.content.items.get(held.item).icon.clone()),
            count: match i64::try_from(count) {
                Ok(..=1) => String::new(),
                n => fmt.count(n.unwrap_or(i64::MAX)),
            },
            ql: fmt.ql(held.ql.0),
            band: ql_band(held.ql.0),
            rarity: crate::shell::toasts::tier_of(held.rarity),
            note: match super::best(held, text, &fmt) {
                Some(best) => text.ctx().text_with("upgrade.worn", &[("best", &best)]),
                None => text.get(note),
            },
            used: in_use.uses(Holding::Instance(id)),
            selected: Some(id) == picked,
            progress: work.map(|(w, _)| (w.timer.elapsed(), w.timer.length())),
        })
    };
    let maker = Maker {
        sim,
        ui: &ui.upgrade,
        action,
        limit,
        text,
        fmt: &fmt,
    };
    UpgradeView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        things: things.iter().enumerate().filter_map(row).collect(),
        empty: things.is_empty().then(|| text.get("upgrade.none")),
        quality: text.get("bank.fact.quality"),
        detail: picked.and_then(|id| maker.detail(id, ui)).map(Box::new),
    }
}

/// What the detail is made from.
struct Maker<'a> {
    sim: &'a Sim,
    ui: &'a UpgradeUi,
    action: ActionId,
    limit: Ql,
    text: &'a Text<'a>,
    fmt: &'a Fmt,
}

/// The words of `tag` in a count of it (`fat or oil`).
pub fn stuff(content: &Content, tag: TagId, text: &Text<'_>) -> String {
    text.get(&format!("tag.{}.some", content.tags.name(tag)))
}

impl Maker<'_> {
    /// Which units the steps take.
    fn pick(&self) -> Pick {
        self.sim.world.settings.pick(self.action)
    }

    /// The detail of `thing`.
    fn detail(&self, thing: InstanceId, ui: &UiState) -> Option<UpgradeDetail> {
        let Maker { sim, text, fmt, .. } = *self;
        let content = &sim.content;
        let def = content.actions.get(self.action);
        let held = sim.world.bank.instances.get(&thing)?;
        let profile = improve::profile(content, def, held.item)?;
        let run = runs(sim, self.action, thing);
        let restoring = run.is_some_and(|work| work.step.is_none());
        let until = until(sim, self.ui, self.action, thing);
        // Nothing without steps gets past its best.
        let limit = if profile.steps.is_empty() {
            held.best
        } else {
            self.limit
        };
        let goal = match until {
            Until::QlAtLeast(ql) => ql.min(limit),
            _ => limit,
        };
        let goal = goal.max(held.best);
        let plans = improve::steps(sim, self.action, thing);
        let steps = self.steps(profile, held, &plans);
        let best = super::best(held, text, fmt);
        let aims = self.aims(held, profile, until);
        let foot = self.foot(thing, held, profile, (&plans, &steps), ui);
        let start = Command::Start {
            action: self.action,
            target: Some(thing),
            until,
        };
        let now = plans.get(usize::from(held.pass.at));
        let icon = |item: ItemId| IconRef::new(content.items.get(item).icon.clone());
        let tool = now.and_then(|p| p.tool);
        let tool = tool.and_then(|t| sim.world.bank.instances.get(&t));
        let mut using = (
            tool.map(|t| icon(t.item)),
            now.and_then(|p| Some(icon(p.takes.first()?.item))),
        );
        let at = usize::from(held.pass.at);
        let step = run.and_then(|_| profile.steps.get(at));
        let mut motion = step.map(|step| Motion::of_step(&step.id));
        if restoring {
            motion = Some(Motion::Fit);
            let plan = sim.plan_until(self.action, Some(thing), until).ok();
            let takes = plan.and_then(|p| Some(p.takes.first()?.item));
            using = (None, takes.map(icon));
        }
        let so_far = fmt.ql(held.pass.gained.0);
        let whole = fmt.ql(held.best.0);
        let to_best = |key| text.ctx().text_with(key, &[("ql", &whole)]);
        let first = best.is_some() && !improve::skips_restoring(sim, held, until);
        let pass = match (held.pass.at, held.pass.missed) {
            _ if profile.steps.is_empty() => to_best("upgrade.only_best"),
            _ if first => to_best("upgrade.first_best"),
            (0, _) => text.get("upgrade.pass_how"),
            // check-text: not player text, text keys
            (_, missed) => text.ctx().text_with(
                if missed {
                    "upgrade.pass_missed"
                } else {
                    "upgrade.pass"
                },
                &[("gain", &so_far)],
            ),
        };
        Some(UpgradeDetail {
            start: (foot.button.enabled && !foot.leads).then_some(start),
            name: item_name(content, held.item, text),
            icon: links::item_icon(sim, held.item),
            ql: fmt.ql(held.ql.0),
            ql_raw: held.ql.0,
            best_raw: held.best.0,
            best,
            band: ql_band(held.ql.0),
            rarity: crate::shell::toasts::tier_of(held.rarity),
            restoring,
            goal: goal.0,
            limit: limit.0,
            facts: self.facts(&plans),
            effect: self.effect(held, goal),
            metal: gear_facts::metal_named(content, held.item, rules::gear::Work::All, text, fmt),
            aims,
            steps,
            pass,
            pick: picks::build(sim, ui, self.action, text, fmt)
                .filter(|_| !profile.steps.is_empty()),
            foot,
            better: rough::better_view(sim, held.item, text),
            motion,
            using,
        })
    }

    /// The buttons of how far `held`, of `profile`, can go; it goes `until` then.
    fn aims(&self, held: &Instance, profile: &ImproveDef, until: Until) -> Vec<(Aim, ButtonView)> {
        let Maker { sim, text, .. } = *self;
        let lit = match until {
            Until::Forever => Aim::On,
            _ => aim(sim, self.ui, self.action, held),
        };
        let raises = improve::raises(sim, self.action, held.item);
        let aims = Aim::ALL.iter().filter(|aim| match aim {
            Aim::Best => held.ql < held.best,
            _ => !profile.steps.is_empty(),
        });
        aims.map(|&aim| {
            let open = aim.open(held, raises, self.limit);
            let more = held.best < self.limit || matches!(aim, Aim::On | Aim::Best);
            let button = ButtonView {
                label: text.get(aim.key()),
                enabled: open && more,
                lit: aim == lit,
            };
            (aim, button)
        })
        .collect()
    }

    /// The facts of a pass of `plans`: the limit, the time, the skill.
    fn facts(&self, plans: &[Plan]) -> Vec<(String, String)> {
        if plans.is_empty() {
            return Vec::new();
        }
        let time: u64 = plans.iter().map(|p| u64::from(p.steps)).sum();
        let taught = plans
            .iter()
            .map(|p| u64::from(p.gain_per_hour.0) * u64::from(p.steps));
        let taught = taught.sum::<u64>().checked_div(time).unwrap_or(0);
        let taught = i64::try_from(taught).unwrap_or(i64::MAX);
        let (text, fmt) = (self.text, self.fmt);
        vec![
            (text.get("upgrade.limit"), fmt.ql(self.limit.0)),
            (text.get("upgrade.time"), fmt.duration_steps(time)),
            (text.get("pages.label_gain"), fmt.gain_short(taught)),
        ]
    }

    /// The steps of `profile` over `held`, planned as `plans`.
    fn steps(&self, profile: &ImproveDef, held: &Instance, plans: &[Plan]) -> Vec<StepView> {
        let Maker { sim, text, fmt, .. } = *self;
        let content = &sim.content;
        let icon = |item: ItemId| IconRef::new(content.items.get(item).icon.clone());
        let at = usize::from(held.pass.at);
        let all = profile.steps.iter().zip(plans).enumerate();
        all.map(|(n, (step, plan))| {
            let none = plan.takes.is_empty() && plan.tool.is_none();
            // The steps before it take theirs first; one done takes no more.
            let short = none || Self::uses(profile, at..n, step.uses) >= self.left(step.uses);
            let missing = n >= at && short;
            let used = plan.tool.and_then(|t| sim.world.bank.instances.get(&t));
            let used = used.map(|t| t.item);
            let used = used.or_else(|| Some(plan.takes.first()?.item));
            // What there is of it in the game, without one.
            let want = want_of(step.uses, self.action);
            let fits = want.items(content);
            let words = match step.uses {
                ImproveStep::Material(tag) => {
                    let n = i64::try_from(units(sim, (self.action, tag), self.pick()))
                        .unwrap_or(i64::MAX);
                    let (n, what) = (fmt.count(n), stuff(content, tag, text));
                    text.ctx()
                        .text_with("upgrade.held", &[("n", &n), ("what", &what)])
                }
                ImproveStep::Tool(kind) => {
                    if let Some(item) = used {
                        item_name(content, item, text)
                    } else {
                        let tool = super::tool_name(content, kind, text).to_lowercase();
                        text.ctx()
                            .text_with("upgrade.held", &[("n", &0), ("what", &tool)])
                    }
                }
            };
            StepView {
                id: step.id.clone(),
                name: text.get(&format!("step.{}", step.id)),
                icon: used
                    .or_else(|| super::plainest(content, &fits))
                    .map_or_default(icon),
                uses: words,
                chance: if none || missing {
                    String::new()
                } else {
                    fmt.chance(plan.chance.0)
                },
                state: match n.cmp(&at) {
                    std::cmp::Ordering::Less => StepState::Done,
                    std::cmp::Ordering::Equal => StepState::Now,
                    std::cmp::Ordering::Greater => StepState::Waiting,
                },
                missing,
                need: need::plain(sim, want, missing, text),
            }
        })
        .collect()
    }

    /// How many of the steps `of` of `profile` take what `uses` does.
    fn uses(profile: &ImproveDef, of: Range<usize>, uses: ImproveStep) -> u64 {
        let of = profile.steps.get(of).unwrap_or_default();
        let same = of.iter().filter(|s| s.uses == uses).count();
        u64::try_from(same).unwrap_or(u64::MAX)
    }

    /// How many steps what there is of `uses` is enough for: any, for a tool.
    fn left(&self, uses: ImproveStep) -> u64 {
        match uses {
            ImproveStep::Material(tag) => units(self.sim, (self.action, tag), self.pick()),
            ImproveStep::Tool(_) => u64::MAX,
        }
    }

    /// Why there is no `tag` for a step to use.
    fn none_of(&self, tag: TagId) -> Refusal {
        let (sim, by) = (self.sim, Taker::Action(self.action));
        let rule = allow::rule(&sim.content, &sim.world, by, tag);
        rule.lacking(&sim.world.bank, self.pick())
    }

    /// The words of what the steps still to come over `held` lack, if any
    /// does: a pass can't end without every one.
    // check-text: not a data name, the refusal's words in the player's language
    fn lacks(&self, profile: &ImproveDef, held: &Instance, steps: &[StepView]) -> Option<String> {
        let Maker { sim, text, .. } = *self;
        let (step, _) = profile.steps.iter().zip(steps).find(|(_, s)| s.missing)?;
        let tag = match step.uses {
            ImproveStep::Tool(kind) => {
                return Some(refusal_text(sim, &Refusal::NoTool(kind), text));
            }
            ImproveStep::Material(tag) => tag,
        };
        if units(sim, (self.action, tag), self.pick()) == 0 {
            return Some(refusal_text(sim, &self.none_of(tag), text));
        }
        let still = usize::from(held.pass.at)..profile.steps.len();
        let n = Self::uses(profile, still, step.uses);
        let what = stuff(&sim.content, tag, text);
        let words = [("n", &n as _), ("what", &what as _)];
        Some(text.ctx().text_with("upgrade.needs_some", &words))
    }

    /// What `held` is better for at quality `goal`; nothing to say at the
    /// quality it has.
    fn effect(&self, held: &Instance, goal: Ql) -> String {
        if goal <= held.ql {
            return String::new();
        }
        let Maker { sim, text, fmt, .. } = *self;
        let (content, ctx) = (&sim.content, text.ctx());
        let def = content.items.get(held.item);
        let core = &content.tuning.core;
        let at = |ql: Ql| i64::from(ql.0);
        let to = fmt.ql(goal.0);
        if def.tool.is_some() {
            let more = tool_bonus(core, goal).diff(tool_bonus(core, held.ql));
            let time = |ql| u64::from(core.tool_speed.at(at(ql)).0);
            let left = time(goal) * 100 / time(held.ql).max(1);
            let faster = 100u64.saturating_sub(left);
            return ctx.text_with(
                "upgrade.effect_tool",
                &[
                    ("ql", &to),
                    ("skill", &fmt.gain_short(more)),
                    ("n", &faster),
                ],
            );
        }
        let Some(equip) = &def.equip else {
            return String::new();
        };
        if let Some(weapon) = &equip.weapon {
            let hits = |ql: Ql| {
                let by = [content.tuning.combat.ql_damage.at(at(ql))];
                let of = |d: Ql| apply_mults(u64::from(d.0), &by);
                super::combat::range((of(weapon.damage.0), of(weapon.damage.1)), text, fmt)
            };
            let words = [
                ("ql", &to as _),
                ("to", &hits(goal) as _),
                ("now", &hits(held.ql) as _),
            ];
            return ctx.text_with("upgrade.effect_weapon", &words);
        }
        let blocks = |ql: Ql| {
            let Some(with) = equip.shield else {
                return String::new();
            };
            let chance =
                rules::combat::swing::block_as(content, &sim.world, with, (ql, held.rarity));
            fmt.chance(chance.0)
        };
        if equip.shield.is_none() {
            let does = gear_facts::line(sim, held.item, goal, 2, text, fmt).unwrap_or_default();
            let words = [("ql", &to as _), ("to", &does as _)];
            return ctx.text_with("upgrade.effect_gear", &words);
        }
        let words = [
            ("ql", &to as _),
            ("to", &blocks(goal) as _),
            ("now", &blocks(held.ql) as _),
        ];
        ctx.text_with("upgrade.effect_shield", &words)
    }

    /// The foot under `thing`, `held`, whose steps are `plans` and `steps`.
    // check-text: not a data name, the step's words in the player's language
    fn foot(
        &self,
        thing: InstanceId,
        held: &Instance,
        profile: &ImproveDef,
        (plans, steps): (&[Plan], &[StepView]),
        ui: &UiState,
    ) -> FootView {
        let Maker { sim, text, fmt, .. } = *self;
        let ctx = text.ctx();
        let button = |key: &str, enabled| ButtonView {
            label: text.get(key),
            enabled,
            lit: true,
        };
        let run = runs(sim, self.action, thing);
        let (first, second, short) = self.forecast(run.is_some().then_some(ui));
        if let Some(work) = run {
            let step = steps.get(usize::from(held.pass.at));
            let name = step.map_or_default(|s| s.name.clone());
            let (n, of) = (held.pass.at + 1, profile.steps.len());
            let words = [("step", &name as _), ("n", &n as _), ("of", &of as _)];
            let best = fmt.ql(held.best.0);
            return FootView {
                first: if work.step.is_none() {
                    ctx.text_with("upgrade.restoring", &[("ql", &best)])
                } else {
                    ctx.text_with("upgrade.running", &words)
                },
                second: if short { second } else { first },
                warns: [false, short],
                progress: Some((work.timer.elapsed(), work.timer.length())),
                button: button("pages.stop", true),
                ..FootView::default()
            };
        }
        let until = until(sim, self.ui, self.action, thing);
        if held.ql < held.best && !improve::skips_restoring(sim, held, until) {
            return self.worn(profile, (first, second, short));
        }
        if profile.steps.is_empty() {
            return FootView {
                first: text.get("upgrade.at_best"),
                button: button("upgrade.see_recipe", true),
                leads: true,
                ..FootView::default()
            };
        }
        let locked = |r: &&Refusal| matches!(r, Refusal::Locked(_) | Refusal::NoStation(_));
        let locked = plans.first().and_then(|p| p.missing.iter().find(locked));
        if let Some(why) = locked {
            return FootView {
                first: refusal_text(sim, why, text),
                lack: need::lack_of(sim, why, sim.content.actions.get(self.action).skill, text),
                warns: [true, false],
                toward: toward(sim, why),
                button: button("pages.start", false),
                ..FootView::default()
            };
        }
        if held.ql >= self.limit {
            let skill = sim.content.actions.get(self.action).skill;
            let skill = text.get(&format!("skill.{}", sim.content.skills.get(skill).id));
            return FootView {
                first: ctx.text_with("upgrade.at_limit", &[("limit", &fmt.ql(self.limit.0))]),
                second: ctx.text_with("upgrade.at_limit_how", &[("skill", &skill)]),
                button: button("pages.start", false),
                ..FootView::default()
            };
        }
        if let Some(first) = self.lacks(profile, held, steps) {
            let lacks = steps.iter().find(|s| s.missing).map(|s| s.need.clone());
            return FootView {
                first,
                lack: lacks.filter(NeedView::leads),
                warns: [true, false],
                button: button("pages.start", false),
                ..FootView::default()
            };
        }
        FootView {
            first,
            second,
            warns: [false, short],
            button: button("pages.start", self.gets_better()),
            ..FootView::default()
        }
    }

    /// The foot under a worn thing of `profile`, whose work the forecast says
    /// `first` and `second` of.
    fn worn(
        &self,
        profile: &ImproveDef,
        (first, second, short): (String, String, bool),
    ) -> FootView {
        let Maker { sim, text, .. } = *self;
        let button = |enabled| ButtonView {
            label: text.get("pages.start"),
            enabled,
            lit: true,
        };
        let by = Taker::Action(self.action);
        if units(sim, (self.action, profile.restore), Pick::Best) == 0 {
            let rule = allow::rule(&sim.content, &sim.world, by, profile.restore);
            let why = rule.lacking(&sim.world.bank, Pick::Best);
            let lack = need::lack(sim, &why, text);
            return FootView {
                first: refusal_text(sim, &why, text),
                second: text.get("upgrade.lacks_best"),
                lack,
                warns: [true, false],
                button: button(false),
                ..FootView::default()
            };
        }
        let uses = need::plain(sim, Want::Tag(profile.restore, by), short, text);
        FootView {
            first,
            second,
            uses: Some(uses).filter(|need| need.choice),
            warns: [false, short],
            button: button(self.gets_better()),
            ..FootView::default()
        }
    }

    /// Whether there is enough of everything for it to get any better.
    fn gets_better(&self) -> bool {
        let forecast = self.ui.forecast.as_ref();
        forecast.is_some_and(|(_, f)| f.passes + f.restores > 0)
    }

    /// What the forecast says: how good it gets and when, what it uses, or
    /// what runs out first and when, in the words all work has for it, and whether
    /// something does.
    fn forecast(&self, at_work: Option<&UiState>) -> (String, String, bool) {
        let Some((_, f)) = &self.ui.forecast else {
            return Default::default();
        };
        let (text, fmt, content) = (self.text, self.fmt, &self.sim.content);
        let ctx = text.ctx();
        let (ql, time) = (fmt.ql(f.reaches.0), fmt.duration_steps(f.steps));
        let words = [("ql", &ql as _), ("time", &time as _)];
        let first = ctx.text_with("upgrade.needs", &words);
        if let Some(tag) = f.runs_out {
            let what = stuff(content, tag, text);
            // At work the bar over the page says when, and the quality by then has no
            // line of its own.
            let ends = at_work.and_then(|ui| ui.ends.now(self.sim, text, fmt));
            if let Some(ends) = ends.filter(|ends| !ends.done) {
                let words = [("ends", &ends.text as _), ("ql", &ql as _)];
                return (first, ctx.text_with("upgrade.short", &words), true);
            }
            let words = [("time", &time as _), ("what", &what as _)];
            return (first, ctx.text_with("ends.runs_out", &words), true);
        }
        let uses = f.uses.iter().map(|&(tag, n)| {
            let n = fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
            format!("{n} {}", stuff(content, tag, text))
        });
        let list = uses.collect::<Vec<_>>().join(", ");
        (
            first,
            ctx.text_with("upgrade.uses", &[("list", &list)]),
            false,
        )
    }
}

/// What a step of upgrading by `action` uses, as something wanted.
const fn want_of(uses: ImproveStep, action: ActionId) -> Want {
    match uses {
        ImproveStep::Material(tag) => Want::Tag(tag, Taker::Action(action)),
        ImproveStep::Tool(kind) => Want::Tool(kind),
    }
}

/// What a click on the foot's button asks.
fn press(detail: &UpgradeDetail) -> Vec<Intent> {
    if detail.foot.progress.is_some() {
        return vec![Intent::Run(Command::Stop)];
    }
    if !detail.foot.button.enabled {
        return Vec::new();
    }
    let better = detail.better.as_ref().and_then(|b| b.need.source.as_ref());
    match better.filter(|_| detail.foot.leads) {
        Some(place) => vec![super::workbench::visit(place)],
        None => detail.start.clone().map(Intent::Run).into_iter().collect(),
    }
}

/// What the pointer asks of the tab this frame.
pub fn input(view: &UpgradeView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    let mut intents = Vec::new();
    let pick = view.detail.as_ref().and_then(|d| d.pick.as_ref());
    if let Some(asked) = picks::input(pick, ui, pointer) {
        return asked;
    }
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        intents.push(Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX)));
    }
    let thing = |hit| view.things.get(item_of(hit, widget::RECIPE)?)?.instance;
    if pointer.pressed {
        ui.upgrade.pressed = thing(pointer.over);
    }
    if item_of(pointer.clicked, widget::RECIPE).is_some() {
        let pressed = ui.upgrade.pressed.take();
        if let Some(picked) = pressed.or_else(|| thing(pointer.clicked)) {
            ui.upgrade.picked = Some(picked);
        }
    }
    let pressed = pointer.clicked.filter(|hit| hit.widget == widget::BUTTON);
    let (Some(hit), Some(detail)) = (pressed, &view.detail) else {
        return intents;
    };
    let nth = |first: u32| usize::try_from(hit.item.checked_sub(first)?).ok();
    ui.upgrade.follow.rest();
    if hit.item == 0 {
        if let Some(Command::Start {
            target: Some(id), ..
        }) = &detail.start
        {
            // One of the plain copies gets a number of its own once it is worked on.
            ui.upgrade.picked = Some(*id);
            if follow::counted(*id) {
                ui.upgrade.follow.take();
            }
        }
        intents.extend(press(detail));
    } else if let Some(n) = nth(item::AIM)
        && let Some((aim, _)) = detail.aims.get(n).filter(|(_, b)| b.enabled && !b.lit)
    {
        let aim = *aim;
        ui.upgrade.aim = aim;
        // The work under way goes on, as far as is asked now.
        if let (true, Some(Command::Start { action, target, .. })) =
            (detail.foot.progress.is_some(), &detail.start)
        {
            let until = aim.until(Ql(detail.best_raw), Ql(detail.limit));
            intents.push(Intent::Run(Command::Start {
                action: *action,
                target: *target,
                until,
            }));
        }
    }
    intents
}
