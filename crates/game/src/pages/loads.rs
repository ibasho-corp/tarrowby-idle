//! The body of a tab whose work goes on by itself for hours (ticket 0341):
//! the tanning pits and the jars. What can go in is listed on the left; the
//! one picked is told of on the right, with what it takes and three ways to
//! fill (all that fits, five, one); under it stand the station's rooms, each
//! empty, not open yet, at work or done.
//!
//! The rules are a station's (`rules::projects`): a tab with this layout
//! shows the station its actions name, so another station's tab is a row of
//! content.

use rules::projects::{self, ProjectCmd};
use rules::units::Ql;
use rules::{ActionId, Command, ProjectId, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::bench_list;
use super::cards::item_of;
use super::draughts::Sure;
use super::need::{self, NeedView};
use super::ware::{self, WareView};
use super::workbench::{InputLine, inputs};
use super::{BarView, action_icon, action_name, item_name, refusal_text, toward};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
use crate::shell::asks;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::widget;
use crate::text::Text;
use crate::view::{ButtonView, IconRef, TabView};

/// The tab's `CLOTH` items.
pub mod item {
    /// The first of the ways to fill.
    pub const FILL: u32 = 1;
    /// Whether what is done is filled again by itself.
    pub const AGAIN: u32 = 8;
    /// The first room's button.
    pub const ROOM: u32 = 10;
}

/// How many units each way to fill puts in; 0 for all that fits.
const UNITS: [u32; 3] = [0, 5, 1];

/// What can go in, in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LoadRow {
    /// The action's id.
    pub action: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// How many could go in now, or why none can.
    pub note: String,
    /// Whether none can go in now.
    pub locked: bool,
    /// How far the skill is toward the level it needs, when that is why.
    pub toward: Option<(u32, u32)>,
    /// Whether it is the one picked.
    pub selected: bool,
}

/// The one picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LoadDetail {
    /// The action's dense id, for its intents (not shown).
    #[serde(skip)]
    pub id: u16,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// What it takes for one.
    pub inputs: Vec<InputLine>,
    /// What each is better with, which stays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ware: Option<WareView>,
    /// How long it takes, its quality, each with its label.
    pub facts: Vec<(String, String)>,
    /// What a cure or a thing worn made of it does, in a line.
    pub does: Option<String>,
    /// The ways to fill.
    pub fill: Vec<ButtonView>,
    /// Why nothing can go in now.
    pub why: Option<String>,
    /// What that is for want of, and where it is had.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lack: Option<NeedView>,
}

/// How a room stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub enum RoomState {
    /// Nothing is in it.
    #[default]
    Empty,
    /// It isn't open yet.
    Shut,
    /// Something is going on in it.
    Busy,
    /// Something is done, and waits for room in the bank.
    Done,
}

/// A room.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RoomView {
    /// How it stands.
    pub state: RoomState,
    /// Its name, or what is in it.
    pub title: String,
    /// What is in it: what comes out.
    pub icon: Option<IconRef>,
    /// How many.
    pub count: String,
    /// What it says: the time left, that it is empty, the level that opens
    /// it, that the bank is full.
    pub note: String,
    /// How far it is.
    pub bar: Option<BarView>,
    /// What can be done with it.
    pub button: Option<ButtonView>,
    /// What is asked before it is taken out unfinished.
    #[serde(skip)]
    pub sure: Option<Sure>,
}

/// The body of a tab of pits or jars.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LoadsView {
    /// The page's tabs.
    pub tabs: Vec<TabView>,
    /// The tab shown.
    pub tab: u8,
    /// The station, for its intents (not shown).
    #[serde(skip)]
    pub station: Option<ProjectId>,
    /// What can go in.
    pub rows: Vec<LoadRow>,
    /// The one picked.
    pub detail: Option<LoadDetail>,
    /// What it takes for one, as a heading.
    pub takes: String,
    /// The station's rooms.
    pub rooms: Vec<RoomView>,
    /// Whether what is done is filled again by itself: a switch.
    pub again: ButtonView,
    /// What the player does here, in a line.
    pub about: String,
}

/// The station the tab of `actions` is of.
fn station(sim: &Sim, actions: &[ActionId]) -> Option<ProjectId> {
    let mut all = actions.iter();
    all.find_map(|&a| sim.content.actions.get(a).station)
}

/// Whether something waits in a station of `actions` for room in the bank.
pub fn waits(sim: &Sim, actions: &[ActionId]) -> bool {
    let rooms = station(sim, actions).and_then(|p| sim.world.projects.rooms.get(&p));
    rooms.is_some_and(|r| r.loads.iter().flatten().any(|l| l.done))
}

/// The tab of pits or jars `ui` shows.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>) -> LoadsView {
    let Some((_, page)) = super::page_of(sim, ui) else {
        return LoadsView::default();
    };
    let fmt = Fmt::of(text.ctx());
    let content = &sim.content;
    let tabs = super::tabs(sim, page);
    let shown = super::shown_tab(ui, tabs.len());
    let actions: &[ActionId] = tabs.get(shown).map_or(&[], |(_, actions)| actions);
    let id = |action: ActionId| &content.actions.get(action).id;
    let picked = ui.bench.picked.get(&bench_list::place(ui));
    let picked = actions.iter().copied().find(|&a| Some(id(a)) == picked);
    // Until one is picked, the last that can go in: the best of them.
    let open = || {
        let can = |a: &&ActionId| projects::loadable(sim, **a).is_ok();
        actions.iter().rev().find(can).copied()
    };
    let picked = picked.or_else(open).or_else(|| actions.first().copied());
    let station = station(sim, actions);
    // check-text: not a data name, text keys
    let again = station.is_some_and(|p| projects::loads_again(content, &sim.world, p));
    let own = station.map_or_default(|p| content.projects.get(p).id.clone());
    LoadsView {
        tabs: super::tab_views(sim, page, &tabs, shown, text),
        tab: u8::try_from(shown).unwrap_or(u8::MAX),
        station,
        rows: actions
            .iter()
            .map(|&a| row(sim, a, Some(a) == picked, text))
            .collect(),
        detail: picked.and_then(|a| detail(sim, a, text, &fmt)),
        takes: text.get("loads.takes"),
        rooms: station.map_or_else(Vec::new, |p| rooms(sim, p, text, &fmt)),
        again: ButtonView {
            label: text.get(if again {
                "loads.again_on"
            } else {
                "loads.again_off"
            }),
            enabled: station.is_some(),
            lit: again,
        },
        about: text.find(&format!("loads.{own}")).unwrap_or_default(),
    }
}

/// The row of `action`.
fn row(sim: &Sim, action: ActionId, selected: bool, text: &Text<'_>) -> LoadRow {
    let def = sim.content.actions.get(action);
    let why = projects::loadable(sim, action).err();
    let most = projects::most_units(sim, action);
    LoadRow {
        action: def.id.clone(),
        name: action_name(def, text),
        icon: action_icon(&sim.content, def),
        note: match &why {
            None => text.ctx().text_with("loads.most", &[("n", &most)]),
            Some(why) => refused(sim, why, text),
        },
        locked: why.is_some(),
        toward: why.as_ref().and_then(|why| toward(sim, why)),
        selected,
    }
}

/// Why nothing can go in, in words.
fn refused(sim: &Sim, why: &rules::Refusal, text: &Text<'_>) -> String {
    match why {
        rules::Refusal::Rule(projects::REFUSED_ROOMS_FULL) => text.get("loads.all_full"),
        why => refusal_text(sim, why, text),
    }
}

/// `action` told of.
fn detail(sim: &Sim, action: ActionId, text: &Text<'_>, fmt: &Fmt) -> Option<LoadDetail> {
    let content = &sim.content;
    let def = content.actions.get(action);
    let plan = sim.plan(action, None).ok()?;
    let why = projects::loadable(sim, action).err();
    let most = projects::most_units(sim, action);
    let out = def.outputs.first()?;
    let hours = fmt.duration_steps(u64::from(def.time));
    let ql = format!("{}-{}", fmt.ql(plan.ql.0.0), fmt.ql(plan.ql.1.0));
    let mut facts = vec![(text.get("loads.time"), hours)];
    if !plan.takes.is_empty() {
        facts.push((text.get("pages.label_quality"), ql));
        let more = ware::bound(content, &plan, text, fmt);
        facts.extend(more.map(|more| (more.label, more.ql)));
    }
    let fill = UNITS.map(|n| {
        // check-text: not player text, text keys
        let label = match n {
            0 => text.ctx().text_with("loads.fill", &[("n", &most.max(1))]),
            n => text.ctx().text_with("loads.fill_some", &[("n", &n)]),
        };
        ButtonView {
            label,
            enabled: why.is_none() && most >= n.max(1),
            lit: n == 0,
        }
    });
    Some(LoadDetail {
        id: action.0,
        name: action_name(def, text),
        icon: links::work_icon(sim, action),
        inputs: inputs(sim, def, &plan, text, fmt),
        ware: ware::of(sim, def, &plan, text, fmt),
        facts,
        does: super::wear_facts::short(sim, out.item, plan.ql.1.max(Ql::MIN_MADE), text, fmt),
        fill: fill.to_vec(),
        lack: why
            .as_ref()
            .and_then(|why| need::lack_of(sim, why, def.skill, text)),
        why: why.map(|why| refused(sim, &why, text)),
    })
}

/// Takes out what is in `room` of `station` before it is done: once told to, if
/// that loses anything (`sure`).
pub fn unload(station: ProjectId, room: usize, sure: Option<&Sure>) -> Intent {
    let room = u8::try_from(room).unwrap_or(u8::MAX);
    let command = Command::Project(ProjectCmd::Unload { station, room });
    match sure {
        Some(sure) => sure.clone().ask(command),
        None => Intent::Run(command),
    }
}

/// What is asked before the load in `room` of `station` is taken out: its time
/// is lost.
pub fn sure(
    sim: &Sim,
    (station, room): (ProjectId, usize),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<Sure> {
    let at = u8::try_from(room).ok()?;
    let command = ProjectCmd::Unload { station, room: at };
    asks::loss(sim, &Command::Project(command))?;
    let time = fmt.duration_steps(asks::time_in(sim, station, at)?.into());
    let load = sim.world.projects.rooms.get(&station)?.loads.get(room)?;
    let action = sim.content.actions.get(load.as_ref()?.action);
    let name = action_name(action, text);
    let ctx = text.ctx();
    Some(Sure {
        title: ctx.text_with("loads.sure_title", &[("load", &name)]),
        question: ctx.text_with("loads.sure", &[("time", &time)]),
        yes: text.get("loads.sure_yes"),
        no: text.get("loads.sure_no"),
    })
}

/// The rooms of `station`.
fn rooms(sim: &Sim, station: ProjectId, text: &Text<'_>, fmt: &Fmt) -> Vec<RoomView> {
    let content = &sim.content;
    let ctx = text.ctx();
    let loads = sim.world.projects.rooms.get(&station).map(|r| &r.loads);
    let def = projects::station(content, &sim.world, station);
    let name = text.get(&format!("project.{}", content.projects.get(station).id));
    let button = |key: &str| {
        Some(ButtonView {
            label: text.get(key),
            enabled: true,
            lit: false,
        })
    };
    let open = projects::rooms(sim, station).into_iter().enumerate();
    open.map(|(n, open)| {
        let title = ctx.text_with("loads.room", &[("name", &name), ("n", &(n + 1))]);
        let load = loads.and_then(|l| l.get(n)?.as_ref());
        let Some(load) = load else {
            if open {
                return RoomView {
                    title,
                    note: text.get("loads.empty"),
                    ..RoomView::default()
                };
            }
            let req = def.and_then(|d| d.opens.get(n)).cloned();
            let why = req.map(rules::Refusal::Locked);
            return RoomView {
                state: RoomState::Shut,
                title,
                note: why.map_or_default(|why| refusal_text(sim, &why, text)),
                ..RoomView::default()
            };
        };
        let action = content.actions.get(load.action);
        let out = action.outputs.first().map(|o| o.item);
        let icon = Some(action_icon(content, action));
        let title = out.map_or(title, |item| item_name(content, item, text));
        if load.done {
            let waits: u64 = load.out.iter().map(|u| u.count).sum();
            return RoomView {
                state: RoomState::Done,
                title,
                icon,
                count: fmt.count(i64::try_from(waits).unwrap_or(i64::MAX)),
                note: text.get("loads.bank_full"),
                bar: None,
                button: button("loads.take"),
                sure: None,
            };
        }
        let bar = BarView::of(load.left, fmt);
        RoomView {
            state: RoomState::Busy,
            title,
            icon,
            count: load.units.to_string(),
            note: ctx.text_with("loads.left", &[("time", &bar.left)]),
            bar: Some(bar),
            button: button("loads.unload"),
            sure: sure(sim, (station, n), text, fmt),
        }
    })
    .collect()
}

/// Whether `on` is a way to fill that can't be done now.
pub fn off(view: &LoadsView, on: u32) -> bool {
    let way = on.checked_sub(item::FILL).filter(|_| on < item::AGAIN);
    let way = way.and_then(|n| usize::try_from(n).ok());
    let detail = view.detail.as_ref().zip(way);
    detail.is_some_and(|(d, n)| d.fill.get(n).is_some_and(|b| !b.enabled))
}

/// What the pointer asks of the tab.
pub fn input(view: &LoadsView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(tab) = item_of(pointer.clicked, widget::TAB) {
        return vec![Intent::Tab(u8::try_from(tab).unwrap_or(u8::MAX))];
    }
    if let Some(row) = item_of(pointer.clicked, widget::RECIPE).and_then(|n| view.rows.get(n)) {
        ui.bench
            .picked
            .insert(bench_list::place(ui), row.action.clone());
        return Vec::new();
    }
    let Some(on) = item_of(pointer.clicked, widget::CLOTH).and_then(|n| u32::try_from(n).ok())
    else {
        return Vec::new();
    };
    let run = |cmd| vec![Intent::Run(Command::Project(cmd))];
    let at = |first: u32| usize::try_from(on.checked_sub(first)?).ok();
    let Some(station) = view.station else {
        return Vec::new();
    };
    if let Some(n) = at(item::ROOM) {
        let room = view.rooms.get(n);
        return match room.map(|r| r.state) {
            Some(RoomState::Busy) => {
                vec![unload(station, n, room.and_then(|r| r.sure.as_ref()))]
            }
            Some(RoomState::Done) => run(ProjectCmd::Take { station }),
            _ => Vec::new(),
        };
    }
    if on == item::AGAIN {
        let on = !view.again.lit;
        return run(ProjectCmd::Again { station, on });
    }
    let way = at(item::FILL).and_then(|n| Some((n, *UNITS.get(n)?)));
    let detail = view.detail.as_ref().zip(way);
    let fill = detail.filter(|(d, (n, _))| d.fill.get(*n).is_some_and(|b| b.enabled));
    fill.map_or_else(Vec::new, |(d, (_, units))| {
        let action = ActionId(d.id);
        run(ProjectCmd::Load { action, units })
    })
}
