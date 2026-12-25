//! The Homestead page (ticket 0335): every station and project as a tray down
//! the left with one line of what is true of it now, and the one picked on
//! the right: what it gives, its fire or its loads, and its next grade with
//! what the rest of it takes and the button that builds it.
//!
//! Any content's project shows here by itself, a grade of a station under its
//! station. A click on a tray picks it; the rest are `HOMESTEAD` hits
//! ([`item`]). Building is an errand: the work it takes the place of goes on
//! after it ([`Until::Due`]).

use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Input};
use rules::content::kinds::project::ProjectDef;
use rules::fires;
use rules::ids::{ActionId, ItemId, ProjectId};
use rules::mods::{Modifier, Op, Target};
use rules::projects::{self, ProjectCmd};
use rules::refusal::Refusal;
use rules::state::{Rarity, Until};
use rules::units::{Mult, Pts, Ql};
use rules::{Command, Sim};
use serde::Serialize;
use shuyi::ui::input::PointerInput;

use super::cards::item_of;
use super::food::share;
use super::{BarView, Place, item_name, refusal_text, running, source, workbench};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::shell::state::UiState;
use crate::skin::{ql_band, widget};
use crate::text::Text;
use crate::view::{ButtonView, IconRef, wheel};

/// The items of the page's `HOMESTEAD` hits.
pub mod item {
    /// Builds the next grade, or stops.
    pub const BUILD: u32 = 0;
    /// Whether a load goes in again.
    pub const AGAIN: u32 = 1;
    /// To the recipes that are loaded here.
    pub const CHOOSE: u32 = 2;
    /// No fire; the fuels follow it.
    pub const FUEL: u32 = 10;
    /// The first room's button.
    pub const ROOM: u32 = 40;
    /// The first thing the next grade takes.
    pub const NEED: u32 = 60;
}

/// The page's own state in the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HomesteadUi {
    /// The station or project picked, by id.
    pub picked: Option<String>,
    /// How often the next of the fuels were asked for.
    pub turned: usize,
}

/// A station or a project in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct TrayRow {
    /// Its id.
    pub id: String,
    /// Its name as it stands, or of its first grade.
    pub name: String,
    /// Its picture.
    pub icon: IconRef,
    /// One line that is true now.
    pub note: String,
    /// Whether it isn't built.
    pub absent: bool,
    /// Whether something of it waits for the player.
    pub waits: bool,
    /// Whether it is the one picked.
    pub selected: bool,
    /// How far what goes on in it is.
    pub progress: Option<(u32, u32)>,
}

/// A fuel the fire can burn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FuelView {
    /// The fuel (none: no fire).
    #[serde(skip)]
    pub item: Option<ItemId>,
    /// Its picture.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many the bank holds, short; empty for no fire.
    pub held: String,
    /// How much faster it makes work, and how long one lasts.
    pub note: String,
    /// Whether it is the one picked.
    pub lit: bool,
    /// Whether it is no fuel but the way to those that don't show.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
}

/// A station's fire.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct FireView {
    /// Its heading.
    pub title: String,
    /// What it does now, in a line.
    pub state: String,
    /// What is left of the piece burning.
    pub burning: Option<BarView>,
    /// No fire, then each fuel held (and the one picked), the hottest first.
    pub fuels: Vec<FuelView>,
}

/// A room of a station.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RoomView {
    /// The picture of what is in it.
    pub icon: Option<IconRef>,
    /// What is in it, or that it is empty, or what opens it.
    pub name: String,
    /// How long it goes on.
    pub bar: Option<BarView>,
    /// Takes it out.
    pub button: Option<ButtonView>,
}

/// A station's loads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct LoadsView {
    /// Their heading.
    pub title: String,
    /// Its rooms.
    pub rooms: Vec<RoomView>,
    /// Whether a load goes in again, lit while it does.
    pub again: ButtonView,
    /// To the recipes.
    pub choose: Option<(ButtonView, Place)>,
}

/// What the rest of a grade takes of one thing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct NeedView {
    /// Its picture.
    pub icon: IconRef,
    /// Its name.
    pub name: String,
    /// How many are held of how many it takes.
    pub count: String,
    /// Whether that is too few.
    pub short: bool,
    /// The same with the page it is had on, for a line with the room.
    pub from: String,
    /// Where it is had, when it is short.
    pub source: Option<Place>,
}

/// The next grade of a station, or a project to build.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct NextView {
    /// The action that builds it.
    #[serde(skip)]
    pub action: u16,
    /// Its heading (`Next`, `Build it again`).
    pub title: String,
    /// Its name.
    pub name: String,
    /// Its picture.
    pub icon: IconRef,
    /// What it gives.
    pub gives: String,
    /// How much of it is built, in words.
    pub words: String,
    /// The same, for its bar.
    pub built: (u32, u32),
    /// What the rest of it takes.
    pub needs: Vec<NeedView>,
    /// The quality a piece comes out with, in words.
    pub quality: String,
    /// Why it can't be built now.
    pub locked: Option<String>,
    /// The running attempt.
    pub progress: Option<(u32, u32)>,
    /// Build, or Stop.
    pub button: ButtonView,
}

/// The one picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct StationView {
    /// Its id, for its intents.
    #[serde(skip)]
    pub station: u16,
    /// Its name as it stands.
    pub name: String,
    /// Its picture.
    pub icon: IconRef,
    /// Its quality and band, once built.
    pub ql: Option<(String, u8)>,
    /// What it is for, in a sentence.
    pub about: String,
    /// What it gives now.
    pub gives: Vec<String>,
    /// Whether it stands.
    pub stands: bool,
    /// Its fire, where it has a hearth.
    pub fire: Option<FireView>,
    /// Its loads, where it has rooms.
    pub loads: Option<LoadsView>,
    /// What can be built of it.
    pub next: Option<NextView>,
}

/// The page's body.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct HomesteadView {
    /// The stations and projects, those that stand first.
    pub trays: Vec<TrayRow>,
    /// The one picked.
    pub detail: Option<Box<StationView>>,
    /// What a quality is called.
    pub quality: String,
}

/// The work that builds `project`, if some does.
pub fn work_of(content: &Content, project: ProjectId) -> Option<ActionId> {
    let mut all = content.actions.iter();
    all.find(|(_, def)| def.project == Some(project))
        .map(|(id, _)| id)
}

/// The work of the page: what builds, and what burns in a station.
pub fn works(content: &Content) -> impl Iterator<Item = (ActionId, &ActionDef)> {
    let kinds = [ActionKind::Build, ActionKind::Burn];
    let all = content.actions.iter();
    all.filter(move |(_, def)| kinds.contains(&def.kind))
}

/// Whether the content has any of it.
pub fn has_work(content: &Content) -> bool {
    works(content).next().is_some()
}

/// Whether the page can be used: some work to build or to load is open, or
/// something was built.
pub fn open(sim: &Sim) -> bool {
    !sim.world.projects.built.is_empty() || works(&sim.content).any(|(id, _)| sim.unlocked(id))
}

/// Whether something done waits in station `p`.
pub fn waits(sim: &Sim, p: ProjectId) -> bool {
    let rooms = sim.world.projects.rooms.get(&p);
    rooms.is_some_and(|r| r.loads.iter().flatten().any(|load| load.done))
}

/// Whether something done waits in any station.
pub fn any_waits(sim: &Sim) -> bool {
    sim.world.projects.rooms.keys().any(|&p| waits(sim, p))
}

/// What shows as a tray: a station by its own id, a project that is no grade
/// by its own; those with nothing to build, burn or load left out.
fn shown(sim: &Sim) -> Vec<ProjectId> {
    let content = &sim.content;
    let mut all: Vec<ProjectId> = Vec::new();
    for (id, def) in content.projects.iter() {
        let of = def.station.as_ref().map_or(id, |s| s.of);
        let builds = work_of(content, id).is_some();
        let works = def
            .station
            .as_ref()
            .is_some_and(|s| s.heat > Mult::ZERO || s.rooms > 0);
        if (builds || works) && !all.contains(&of) {
            all.push(of);
        }
    }
    // Those given at the start first, then the others that stand: hearths,
    // what is loaded, the rest; then by the level that opens them.
    let kind = |p| match projects::station(content, &sim.world, p) {
        Some(s) if s.heat > Mult::ZERO => 0,
        Some(s) if s.rooms > 0 => 1,
        _ => 2,
    };
    all.sort_by_key(|&p| {
        let stands = projects::standing(content, &sim.world, p);
        let stands = stands || sim.has_station(p);
        let level = next_of(sim, p).map_or(Pts::ZERO, |(_, action)| {
            super::needs_level(content.actions.get(action))
        });
        let level = if stands { Pts::ZERO } else { level };
        let given = content.tuning.start.stations.contains(&p);
        (!stands, !given, level, kind(p), p)
    });
    all
}

/// The projects that are `p` or a grade of it and can be built, by grade.
fn grades(sim: &Sim, p: ProjectId) -> Vec<(u8, ProjectId, ActionId)> {
    let content = &sim.content;
    let of = |(id, def): (ProjectId, &ProjectDef)| {
        let grade = match &def.station {
            Some(s) => (s.of == p).then_some(s.grade)?,
            None => (id == p).then_some(1)?,
        };
        Some((grade, id, work_of(content, id)?))
    };
    let mut all: Vec<_> = content.projects.iter().filter_map(of).collect();
    all.sort_unstable();
    all
}

/// What of `p` is built next, and the work that does: one begun; else the
/// first grade of one that isn't there; else the best grade over the one that
/// stands that is open, or the first that isn't; at the top the same again.
fn next_of(sim: &Sim, p: ProjectId) -> Option<(ProjectId, ActionId)> {
    let (content, world) = (&sim.content, &sim.world);
    let stands = projects::grade(content, world, p).map_or(0, |(_, grade)| grade);
    let all = grades(sim, p);
    let allowed = |&&(grade, id, _): &&(u8, ProjectId, ActionId)| {
        let def = content.projects.get(id);
        if def.station.is_some() {
            grade >= stands
        } else {
            !world.projects.built.contains_key(&id)
        }
    };
    let begun = all
        .iter()
        .filter(allowed)
        .rev()
        .find(|(_, id, _)| world.projects.going.contains_key(id));
    let over = |&&(grade, ..): &&(u8, ProjectId, ActionId)| grade > stands;
    let open = all
        .iter()
        .filter(over)
        .rev()
        .find(|(.., action)| sim.unlocked(*action));
    // One not there yet starts with its first grade: the better ones are made
    // of what it makes.
    let open = open.filter(|_| stands > 0);
    let first = all.iter().find(over);
    let again = all.iter().rfind(|(grade, ..)| *grade == stands);
    let found = begun
        .or_else(|| open.filter(|x| allowed(x)))
        .or_else(|| first.filter(|x| allowed(x)))
        .or_else(|| again.filter(|x| allowed(x)));
    found.map(|&(_, id, action)| (id, action))
}

/// `mods` counted `times`, in words: what each gives.
fn mods_words(mods: &[Modifier], times: i64, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let ctx = text.ctx();
    let share_of = |by: i32| {
        let by = i64::from(by).saturating_mul(times).unsigned_abs();
        share(Mult(u32::try_from(by).unwrap_or(u32::MAX)), fmt)
    };
    let word = |m: &Modifier| match (&m.target, m.op) {
        (Target::Speed(_), Op::Pct(by)) => {
            Some(ctx.text_with("home.faster", &[("share", &share_of(by))]))
        }
        (Target::Double(_), Op::Pct(by)) => {
            Some(ctx.text_with("home.double", &[("share", &share_of(by))]))
        }
        (Target::Effective(_), Op::Add(by)) => {
            let skill = fmt.gain_short(by.saturating_mul(times));
            Some(ctx.text_with("home.skill", &[("skill", &skill)]))
        }
        _ => None,
    };
    mods.iter().filter_map(word).collect()
}

/// What `def` gives at quality `ql`, in words.
pub fn gives(def: &ProjectDef, ql: Ql, text: &Text<'_>, fmt: &Fmt) -> Vec<String> {
    let ctx = text.ctx();
    let mut all = Vec::new();
    if let Some(s) = &def.station {
        let times = projects::station_times(ql);
        all.extend(mods_words(&s.helps, times, text, fmt));
        all.extend(mods_words(&def.mods, times, text, fmt));
        if s.rooms > 0 {
            let words = [("room", &s.room as _), ("rooms", &s.rooms as _)];
            all.push(ctx.text_with(
                if s.rooms == 1 {
                    "home.room"
                } else {
                    "home.rooms"
                },
                &words,
            ));
        }
        if s.heat > Mult::ZERO {
            all.push(ctx.text_with("home.heat", &[("share", &share(s.heat, fmt))]));
        }
    } else {
        let tens = i64::from(ql.0 / Ql::SCALE) / 10;
        all.extend(mods_words(&def.mods, tens, text, fmt));
    }
    if def.slots > 0 {
        all.push(ctx.text_with("home.slots", &[("slots", &def.slots)]));
    }
    all
}

/// The name of station or project `p`.
fn name_of(content: &Content, p: ProjectId, text: &Text<'_>) -> String {
    text.get(&format!("project.{}", content.projects.get(p).id))
}

/// The picture of `p`: its own, or a cottage's.
// check-text: not player text, icon ids
fn icon_of(content: &Content, p: ProjectId) -> IconRef {
    let icon = content.projects.get(p).icon.clone();
    IconRef::new(icon.unwrap_or_else(|| "page.homestead".to_owned()))
}

/// Where work of `def` is done as things stand, and the fire there, in
/// words (`Clay oven`, `Forge, a charcoal fire: 8% faster`).
pub fn station_words(sim: &Sim, def: &ActionDef, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let (content, world) = (&sim.content, &sim.world);
    let at = fires::at(content, world, def)?;
    let stands = projects::grade(content, world, at).map_or(at, |(top, _)| top);
    let name = name_of(content, stands, text);
    let Some((burning, heat)) = fires::lit(content, world, at) else {
        return Some(name);
    };
    let words = [
        ("station", &name as _),
        ("fuel", &item_name(content, burning.item, text) as _),
        ("share", &share(heat, fmt) as _),
    ];
    Some(text.ctx().text_with("home.lit_at", &words))
}

/// The one line that is true now of `p`, and how far what goes on in it is.
fn note(sim: &Sim, p: ProjectId, text: &Text<'_>, fmt: &Fmt) -> (String, Option<(u32, u32)>) {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    if waits(sim, p) {
        return (text.get("home.waits"), None);
    }
    let run = running(sim).filter(|(a, _)| {
        let project = content.actions.get(*a).project;
        project.is_some_and(|b| {
            let of = content.projects.get(b).station.as_ref();
            of.map_or(b, |s| s.of) == p
        })
    });
    let next = next_of(sim, p);
    if let (Some(_), Some((project, _))) = (run, next) {
        let pieces = content.projects.get(project).pieces();
        let done = world.projects.going.get(&project).map_or(0, |g| g.done);
        let words = [("done", &done as _), ("all", &pieces as _)];
        return (ctx.text_with("home.building", &words), Some((done, pieces)));
    }
    let loads = world.projects.rooms.get(&p);
    let mut loads: Vec<_> = loads.map_or_default(|r| r.loads.iter().flatten().collect());
    loads.sort_by_key(|l| l.left.remaining());
    if let Some(load) = loads.first() {
        let name = super::action_name(content.actions.get(load.action), text);
        let left = fmt.duration_steps(load.left.remaining().into());
        let words = [("what", &name as _), ("left", &left as _)];
        let far = (load.left.elapsed(), load.left.length());
        return (ctx.text_with("home.burning", &words), Some(far));
    }
    if !sim.has_station(p) {
        let why = next.and_then(|(_, action)| {
            let def = content.actions.get(action);
            sim.first_unmet(&def.requires)
                .map(|req| refusal_text(sim, &Refusal::Locked(req.clone()), text))
        });
        return (why.unwrap_or_else(|| text.get("home.can_build")), None);
    }
    if let Some((burning, _)) = fires::lit(content, world, p) {
        let fuel = item_name(content, burning.item, text);
        return (ctx.text_with("home.fire_of", &[("fuel", &fuel)]), None);
    }
    if let Some(fuel) = world.projects.fires.get(&p).and_then(|f| f.feed) {
        let what = item_name(content, fuel, text);
        let out = world.projects.fires[&p].out;
        // check-text: not a data name, text keys
        let key = if out { "home.out_of" } else { "home.ready" };
        return (ctx.text_with(key, &[("fuel", &what)]), None);
    }
    let key = if fires::hearth(content, world, p).is_some() {
        "home.no_fire"
    } else if projects::station(content, world, p).is_some_and(|s| s.rooms > 0) {
        "home.empty"
    } else {
        "home.stands"
    };
    (text.get(key), None)
}

/// The fire of `p`, if it has a hearth.
fn fire_view(
    sim: &Sim,
    p: ProjectId,
    turned: usize,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<FireView> {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let most = fires::hearth(content, world, p)?;
    let fire = world.projects.fires.get(&p);
    let feed = fire.and_then(|f| f.feed);
    let mut held: Vec<(ItemId, Mult, u64, Ql)> = Vec::new();
    for (key, stack) in &world.bank.stacks {
        let usable = key.rarity == Rarity::Common && !stack.locked;
        let Some((heat, _)) = fires::fuel(content, key.item).filter(|_| usable) else {
            continue;
        };
        match held.iter_mut().find(|(item, ..)| *item == key.item) {
            Some(row) => row.2 += stack.count,
            None => held.push((key.item, heat, stack.count, stack.ql())),
        }
    }
    if let Some(item) = feed.filter(|f| held.iter().all(|(i, ..)| i != f)) {
        let heat = fires::fuel(content, item).map_or(Mult::ZERO, |(heat, _)| heat);
        held.push((item, heat, 0, Ql(50 * Ql::SCALE)));
    }
    held.sort_by_key(|&(item, heat, ..)| (std::cmp::Reverse(heat), item));
    // The one picked shows, however many are hotter; the others in turn.
    let (held, more) = if held.len() > MOST_FUELS {
        held.sort_by_key(|&(item, ..)| Some(item) != feed);
        let kept = usize::from(feed.is_some());
        wheel::shown(held, kept, MOST_FUELS - 1, turned)
    } else {
        (held, 0)
    };
    let none = FuelView {
        name: text.get("home.no_fire"),
        lit: feed.is_none(),
        ..FuelView::default()
    };
    let fuels = held.into_iter().map(|(item, heat, count, ql)| {
        let lasts = fires::lasts(content, world, item, ql).unwrap_or(0);
        let words = [
            ("share", &share(heat.min(most), fmt) as _),
            ("lasts", &fmt.duration_steps(lasts.into()) as _),
        ];
        FuelView {
            item: Some(item),
            icon: IconRef::new(content.items.get(item).icon.clone()),
            name: item_name(content, item, text),
            held: fmt.count(i64::try_from(count).unwrap_or(i64::MAX)),
            note: ctx.text_with("home.fuel", &words),
            lit: feed == Some(item),
            more: false,
        }
    });
    let others = (more > 0).then(|| FuelView {
        name: ctx.text_with("home.fuels_more", &[("n", &more)]),
        more: true,
        ..FuelView::default()
    });
    let lit = fires::lit(content, world, p);
    let state = match (lit, feed) {
        (Some((_, heat)), _) => ctx.text_with("home.lit", &[("share", &share(heat, fmt))]),
        (None, Some(item)) if fire.is_some_and(|f| f.out) => {
            ctx.text_with("home.out_of", &[("fuel", &item_name(content, item, text))])
        }
        (None, Some(_)) => text.get("home.lights"),
        (None, None) => text.get("home.pick_fuel"),
    };
    Some(FireView {
        title: text.get("home.fire"),
        state,
        burning: lit.map(|(b, _)| BarView::of(b.left, fmt)),
        fuels: std::iter::once(none).chain(fuels).chain(others).collect(),
    })
}

/// The most fuels a fire offers at once.
const MOST_FUELS: usize = 7;

/// The first work loaded in `p` that is open, else the first of all: where
/// its recipes are.
fn recipes_of(sim: &Sim, p: ProjectId) -> Option<Place> {
    let content = &sim.content;
    let burns = |def: &ActionDef| def.kind == ActionKind::Burn && def.station == Some(p);
    let mut first = None;
    for (_, page) in content.pages.iter() {
        for (tab, (_, actions)) in (0u8..).zip(super::tabs(sim, page)) {
            for action in actions {
                let def = content.actions.get(action);
                if !burns(def) {
                    continue;
                }
                let place = Place {
                    page: page.id.clone(),
                    tab,
                    action: def.id.clone(),
                };
                if projects::loadable(sim, action).is_ok() {
                    return Some(place);
                }
                first = first.or(Some(place));
            }
        }
    }
    first
}

/// The loads of `p`, if anything burns in it.
fn loads_view(sim: &Sim, p: ProjectId, text: &Text<'_>, fmt: &Fmt) -> Option<LoadsView> {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let rooms = projects::rooms(sim, p);
    let station = projects::station(content, world, p)?;
    if rooms.is_empty() {
        return None;
    }
    let inside = world.projects.rooms.get(&p);
    let button = |key: &str| ButtonView {
        label: text.get(key),
        enabled: true,
        lit: false,
    };
    let room = |(n, open): (usize, bool)| {
        let load = inside.and_then(|r| r.loads.get(n)).and_then(Option::as_ref);
        let Some(load) = load else {
            let why = station.opens.get(n).filter(|_| !open);
            let why = why.map(|req| refusal_text(sim, &Refusal::Locked(req.clone()), text));
            return RoomView {
                name: why.unwrap_or_else(|| text.get("home.empty")),
                ..RoomView::default()
            };
        };
        let def = content.actions.get(load.action);
        let words = [
            ("n", &load.units as _),
            ("what", &super::action_name(def, text) as _),
        ];
        let name = ctx.text_with("home.load", &words);
        RoomView {
            icon: Some(super::action_icon(content, def)),
            name: if load.done {
                ctx.text_with("home.load_waits", &[("load", &name)])
            } else {
                name
            },
            bar: (!load.done).then(|| BarView::of(load.left, fmt)),
            // check-text: not a data name, text keys
            button: Some(button(if load.done {
                "home.take"
            } else {
                "home.unload"
            })),
        }
    };
    let on = projects::loads_again(content, world, p);
    Some(LoadsView {
        title: text.get("home.loads"),
        rooms: rooms.into_iter().enumerate().map(room).collect(),
        again: ButtonView {
            label: text.get(if on {
                "home.again_on"
            } else {
                "home.again_off"
            }),
            enabled: true,
            lit: on,
        },
        choose: recipes_of(sim, p).map(|place| (button("home.choose"), place)),
    })
}

/// What `n` pieces more of the project `def` from piece `done` on take, each
/// thing once.
fn rest_of(def: &ProjectDef, done: u32) -> Vec<(Input, u64)> {
    let mut all: Vec<(Input, u64)> = Vec::new();
    let mut passed = 0u32;
    for part in &def.parts {
        let left = part.pieces.min((passed + part.pieces).saturating_sub(done));
        passed += part.pieces;
        for input in part.inputs.iter().filter(|_| left > 0) {
            let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
            let n = u64::from(*count) * u64::from(left);
            let same = |other: &Input| match (other, input) {
                (Input::Item { item: a, .. }, Input::Item { item: b, .. }) => a == b,
                (Input::Tag { tag: a, .. }, Input::Tag { tag: b, .. }) => a == b,
                _ => false,
            };
            match all.iter_mut().find(|(other, _)| same(other)) {
                Some(row) => row.1 += n,
                None => all.push((input.clone(), n)),
            }
        }
    }
    all
}

/// What the rest of `project` takes.
fn needs(sim: &Sim, project: ProjectId, text: &Text<'_>, fmt: &Fmt) -> Vec<NeedView> {
    let content = &sim.content;
    let done = sim.world.projects.going.get(&project).map_or(0, |g| g.done);
    let of = rest_of(content.projects.get(project), done);
    let need = |(input, n): (Input, u64)| {
        let held = workbench::held(sim, &input, rules::state::Pick::Best);
        let (icon, name, items) = match &input {
            Input::Item { item, .. } => (Some(*item), item_name(content, *item, text), vec![*item]),
            Input::Tag { tag, .. } => {
                let items = content.items_with_tag.get(tag).cloned().unwrap_or_default();
                let name = text.get(&format!("tag.{}", content.tags.name(*tag)));
                (items.first().copied(), name, items)
            }
        };
        let count = |n: u64| fmt.count(i64::try_from(n).unwrap_or(i64::MAX));
        let words = [("held", &count(held) as _), ("n", &count(n) as _)];
        let place = (held < n).then(|| source(sim, &items)).flatten();
        let from = place.as_ref().map(|place| {
            let page = text.get(&format!("page.{}", place.page));
            let words = [words[0], words[1], ("page", &page as _)];
            text.ctx().text_with("home.held_of_from", &words)
        });
        NeedView {
            from: from.unwrap_or_default(),
            icon: icon.map_or_default(|i| IconRef::new(content.items.get(i).icon.clone())),
            name,
            count: text.ctx().text_with("home.held_of", &words),
            short: held < n,
            source: place,
        }
    };
    of.into_iter().map(need).collect()
}

/// What can be built of `p`.
fn next_view(sim: &Sim, p: ProjectId, text: &Text<'_>, fmt: &Fmt) -> Option<NextView> {
    let (content, world) = (&sim.content, &sim.world);
    let ctx = text.ctx();
    let (project, action) = next_of(sim, p)?;
    let def = content.projects.get(project);
    let run = running(sim).filter(|(a, _)| *a == action);
    let plan = sim.plan(action, None).ok()?;
    let again = world.projects.built.contains_key(&project);
    let pieces = def.pieces();
    let done = world.projects.going.get(&project).map_or(0, |g| g.done);
    let words = [("done", &done as _), ("all", &pieces as _)];
    let part = def.part_at(done).and_then(|(at, _)| def.parts.get(at));
    let part = part.map_or_default(|part| text.get(&format!("part.{}", part.id)));
    let left = pieces.saturating_sub(done);
    // At this chance, the whole of what is left.
    let chance = u64::from(plan.chance.0).max(1);
    let time = u64::from(left) * u64::from(plan.steps);
    let time = time * u64::from(rules::Chance::ONE.0) / chance;
    let time = [
        ("part", &part as _),
        ("built", &ctx.text_with("home.pieces", &words) as _),
        ("time", &fmt.duration_steps(time) as _),
    ];
    let quality = if plan.ql.1 > Ql::ZERO && !plan.takes.is_empty() {
        let (lo, hi) = (fmt.ql(plan.ql.0.0), fmt.ql(plan.ql.1.0));
        ctx.text_with("pages.ql_range", &[("lo", &lo), ("hi", &hi)])
    } else {
        String::new()
    };
    // check-text: not a data name, text keys
    let title = match (again, sim.has_station(p)) {
        (true, _) => "home.again",
        (false, true) => "home.next",
        (false, false) => "home.first",
    };
    let active = run.is_some();
    let locked = plan.missing.first().filter(|_| !active);
    Some(NextView {
        action: action.0,
        title: text.get(title),
        name: name_of(content, project, text),
        icon: icon_of(content, project),
        gives: gives(def, plan.ql.1.max(Ql(20 * Ql::SCALE)), text, fmt).join(" · "),
        words: ctx.text_with("home.pieces_left", &time),
        built: (done, pieces),
        needs: needs(sim, project, text, fmt),
        quality,
        locked: locked.map(|r| refusal_text(sim, r, text)),
        progress: run.map(|(_, far)| far),
        button: ButtonView {
            label: text.get(if active { "pages.stop" } else { "home.build" }),
            enabled: active || locked.is_none(),
            lit: true,
        },
    })
}

/// The page's body.
pub fn build(sim: &Sim, ui: &UiState, text: &Text<'_>, fmt: &Fmt) -> HomesteadView {
    let (content, world) = (&sim.content, &sim.world);
    let all = shown(sim);
    let id = |p: ProjectId| &content.projects.get(p).id;
    let picked = ui.homestead.picked.as_ref();
    let picked = all.iter().copied().find(|&p| Some(id(p)) == picked);
    let picked = picked.or_else(|| all.first().copied());
    let as_it_is = |p: ProjectId| {
        let top = projects::grade(content, world, p).map(|(top, _)| top);
        top.or_else(|| next_of(sim, p).map(|(project, _)| project))
            .unwrap_or(p)
    };
    let trays = all.iter().map(|&p| {
        let (note, progress) = note(sim, p, text, fmt);
        TrayRow {
            id: id(p).clone(),
            name: name_of(content, as_it_is(p), text),
            icon: icon_of(content, as_it_is(p)),
            note,
            absent: !sim.has_station(p),
            waits: waits(sim, p),
            selected: Some(p) == picked,
            progress,
        }
    });
    let detail = picked.map(|p| {
        let grade = projects::grade(content, world, p);
        let ql = grade.and_then(|(top, _)| world.projects.built.get(&top));
        let now = as_it_is(p);
        let given = Ql(0);
        StationView {
            station: p.0,
            name: name_of(content, now, text),
            icon: icon_of(content, now),
            ql: ql.map(|ql| (fmt.ql(ql.0), ql_band(ql.0))),
            about: text
                .find(&format!("project.{}.about", id(p)))
                .unwrap_or_default(),
            gives: grade.map_or_default(|(top, _)| {
                let def = content.projects.get(top);
                gives(def, ql.copied().unwrap_or(given), text, fmt)
            }),
            stands: grade.is_some(),
            fire: fire_view(sim, p, ui.homestead.turned, text, fmt),
            loads: loads_view(sim, p, text, fmt),
            next: next_view(sim, p, text, fmt),
        }
    });
    HomesteadView {
        trays: trays.collect(),
        detail: detail.map(Box::new),
        quality: text.get("pages.label_quality"),
    }
}

/// What the pointer asks of the page this frame.
pub fn input(view: &HomesteadView, ui: &mut UiState, pointer: &PointerInput) -> Vec<Intent> {
    if let Some(row) = item_of(pointer.clicked, widget::RECIPE).and_then(|n| view.trays.get(n)) {
        ui.homestead.picked = Some(row.id.clone());
        return Vec::new();
    }
    let hit = pointer.clicked.filter(|h| h.widget == widget::HOMESTEAD);
    let (Some(hit), Some(d)) = (hit, &view.detail) else {
        return Vec::new();
    };
    let station = ProjectId(d.station);
    let run = |cmd| vec![Intent::Run(Command::Project(cmd))];
    let at = |first: u32| usize::try_from(hit.item.checked_sub(first)?).ok();
    if let Some(n) = at(item::NEED) {
        let need = d.next.as_ref().and_then(|next| next.needs.get(n));
        let place = need.and_then(|need| need.source.as_ref());
        return place.map(workbench::visit).into_iter().collect();
    }
    if let Some(n) = at(item::ROOM) {
        let room = d.loads.as_ref().and_then(|loads| loads.rooms.get(n));
        return match room {
            Some(RoomView {
                bar: Some(_),
                button: Some(_),
                ..
            }) => run(ProjectCmd::Unload {
                station,
                room: u8::try_from(n).unwrap_or(u8::MAX),
            }),
            Some(RoomView {
                button: Some(_), ..
            }) => run(ProjectCmd::Take { station }),
            _ => Vec::new(),
        };
    }
    if let Some(n) = at(item::FUEL) {
        let fuel = d.fire.as_ref().and_then(|fire| fire.fuels.get(n));
        if fuel.is_some_and(|fuel| fuel.more) {
            ui.homestead.turned = ui.homestead.turned.wrapping_add(1);
            return Vec::new();
        }
        return fuel.map_or_default(|fuel| {
            run(ProjectCmd::Feed {
                station,
                fuel: fuel.item,
            })
        });
    }
    match hit.item {
        item::BUILD => match &d.next {
            Some(next) if next.progress.is_some() => vec![Intent::Run(Command::Stop)],
            Some(next) if next.button.enabled => vec![Intent::Run(Command::Start {
                action: ActionId(next.action),
                target: None,
                until: Until::Due,
            })],
            _ => Vec::new(),
        },
        item::AGAIN => d.loads.as_ref().map_or_default(|loads| {
            run(ProjectCmd::Again {
                station,
                on: !loads.again.lit,
            })
        }),
        item::CHOOSE => {
            let choose = d.loads.as_ref().and_then(|loads| loads.choose.as_ref());
            choose
                .map(|(_, place)| workbench::visit(place))
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}
