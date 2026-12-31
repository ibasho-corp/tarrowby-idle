//! Projects (ticket 0309): what is built piece by piece, the stations among
//! them, and the loads that burn in a station's rooms by themselves.
//!
//! **Building.** An action of kind `Build` that names a `project` sets one
//! piece of it with each success, of the first part not finished; a miss
//! uses nothing. Work can stop and go on. The last piece finishes it, at the
//! average quality of its pieces: its `slots` are added to the bank and its
//! `mods` count from then on ([`mods`], one source of `mods::lasting`).
//!
//! **Stations.** A project with a `station` part is a grade of the station it
//! is `of`, which is what work asks for (`station: "kiln"`). The highest grade
//! built stands; the start part gives some. A grade may be skipped, one below
//! what stands is never built, and the one that stands can be built again: the
//! better quality of the two is kept.
//!
//! **Loads.** Work of kind `Burn` is put in a station's room by
//! [`ProjectCmd::Load`]: its inputs are used up at once, and after the
//! action's own `time`, whatever the skill or the number of units, each unit
//! comes out. It goes on whatever the character does, live or away. A unit
//! that misses comes out at half its quality: nothing is lost. What has no
//! room in the bank waits in the station. The same work is loaded again, as
//! much as fits and is held, unless the player said no or what it makes
//! doesn't stack.
//!
//! ```text
//! quality = roll(min(ql_cap_make(eff), what went in), spread)      a miss: x 0.5, at least 1
//! gain    = the action's for its length x units / room              capped as any attempt's
//! ```
//!
//! Each unit draws exactly [`BURN_DRAWS`] from `rng.world`, and one number more
//! if it is better with a ware ([`crate::work::ware`]) and one is held then. The
//! load holds none while it burns.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::allow::{self, Taker};
use crate::autosell;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::event::{Event, Sink};
use crate::fires::{self, Fire, FireDto};
use crate::ids::{ActionId, ItemId, ProjectId};
use crate::improve::REFUSED_NOT_UPGRADABLE;
use crate::luck::{BURN_DRAWS, draws, ppb_hit, span};
use crate::mods::Modifier;
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, PassDto, SavePart, TimerDto};
use crate::sim::Sim;
use crate::state::{Bank, Instance, Lot, Pass, Pick, Rarity, Stack, StackKey, Way, World};
use crate::time::Hooks;
use crate::units::{Fine, Mult, Pts, Ql, Worth, mul_div};
use crate::work::gain::{self, Gains, Lesson};
use crate::work::plan::{Pace, Plan, attempt, lacking_in};
use crate::work::{quality, ware};

/// The share of its quality a unit that misses comes out with.
pub const MISSED: Mult = Mult(5_000);
/// The text key of a `Build` refused because the project is finished.
pub const REFUSED_BUILT: &str = "refused.built";
/// The text key of a `Build` refused because a better grade stands.
pub const REFUSED_BETTER_STANDS: &str = "refused.better_stands";
/// The text key of a `Start` of work that is loaded instead.
pub const REFUSED_LOAD_IT: &str = "refused.load_it";
/// The text key of a load refused because no room is free.
pub const REFUSED_ROOMS_FULL: &str = "refused.rooms_full";
/// The text key of a room with nothing in it.
pub const REFUSED_NOTHING_THERE: &str = "refused.nothing_there";

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectCmd {
    /// Puts a load in the first free room of the action's station.
    Load {
        /// The `Burn` action.
        action: ActionId,
        /// How many units; 0 for as many as fit and are held.
        units: u32,
    },
    /// Takes out what is done and waits, as far as there is room.
    Take {
        /// The station.
        station: ProjectId,
    },
    /// Takes a load out before it is done: all that went in comes back.
    Unload {
        /// The station.
        station: ProjectId,
        /// The room, from 0.
        room: u8,
    },
    /// Whether what is done is loaded again by itself.
    Again {
        /// The station.
        station: ProjectId,
        /// On or off.
        on: bool,
    },
    /// What a station's fire burns ([`crate::fires`]).
    Feed {
        /// The station.
        station: ProjectId,
        /// The fuel; nothing for no fire.
        fuel: Option<ItemId>,
    },
}

/// How far an unfinished project is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// The pieces set.
    pub done: u32,
    /// Their raw qualities, summed.
    pub ql_sum: u64,
}

/// Units of one item in a load: what went in, or what came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Units {
    /// The item.
    pub item: ItemId,
    /// How many (1 for what doesn't stack).
    pub count: u64,
    /// Their raw qualities, summed.
    pub ql_sum: u64,
}

impl Units {
    /// Their average quality, floored.
    #[must_use]
    pub fn ql(&self) -> Ql {
        let ql = self.ql_sum.checked_div(self.count).unwrap_or(0);
        Ql(u32::try_from(ql).unwrap_or(u32::MAX))
    }
}

/// A load in a station's room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    /// The `Burn` action.
    pub action: ActionId,
    /// How many units of it.
    pub units: u32,
    /// What went in.
    pub taken: Vec<Units>,
    /// Until it is done.
    pub left: Countdown,
    /// Whether it is done, and waits for room in the bank.
    pub done: bool,
    /// What came out and waits.
    pub out: Vec<Units>,
}

/// A station's rooms.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rooms {
    /// Each room's load, up to the last one with any.
    pub loads: Vec<Option<Load>>,
    /// Whether it is loaded again by itself, where the player said.
    pub again: Option<bool>,
}

/// This system's part of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projects {
    /// The projects begun and not finished.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub going: BTreeMap<ProjectId, Progress>,
    /// The projects built, and their quality.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub built: BTreeMap<ProjectId, Ql>,
    /// The rooms of each station with a load, or whose switch was set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rooms: BTreeMap<ProjectId, Rooms>,
    /// The upgrade passes part way (`crate::improve`), by the grade they are over.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub passes: BTreeMap<ProjectId, Pass>,
    /// The fires the player asked for.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fires: BTreeMap<ProjectId, Fire>,
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum ProjectEvent {
    /// A piece was set.
    Piece {
        /// The project.
        project: ProjectId,
        /// The pieces set now.
        done: u32,
    },
    /// A project is finished.
    Built {
        /// The project.
        project: ProjectId,
        /// Its quality.
        ql: Ql,
    },
    /// An upgrade pass over a station ended.
    Raised {
        /// The grade that stands.
        project: ProjectId,
        /// Its quality before.
        from: Ql,
        /// Its quality now.
        ql: Ql,
        /// Whether no step of the pass missed.
        clean: bool,
    },
    /// A load is done.
    Burnt {
        /// Its station.
        station: ProjectId,
        /// Its action.
        action: ActionId,
        /// Its units.
        units: u32,
        /// Whether some of it waits for room in the bank.
        waits: bool,
    },
    /// A station that loads itself again has nothing left to load, and
    /// nothing in it.
    Dry {
        /// The station.
        station: ProjectId,
        /// What it would have loaded.
        action: ActionId,
    },
    /// A fire went out: no fuel is left.
    Out {
        /// Its station.
        station: ProjectId,
        /// The fuel it burnt.
        fuel: ItemId,
    },
}

/// Whether `p` is given at the start or built.
#[must_use]
pub fn standing(content: &Content, world: &World, p: ProjectId) -> bool {
    content.tuning.start.stations.contains(&p) || world.projects.built.contains_key(&p)
}

/// The grade of station `p` that stands, and its number: `None` when none
/// does. A station with no grades of its own is its own grade 1.
#[must_use]
pub fn grade(content: &Content, world: &World, p: ProjectId) -> Option<(ProjectId, u8)> {
    let grades = content.projects.iter().filter_map(|(id, def)| {
        let station = def.station.as_ref().filter(|s| s.of == p)?;
        standing(content, world, id).then_some((id, station.grade))
    });
    let best = grades.max_by_key(|&(_, grade)| grade);
    best.or_else(|| standing(content, world, p).then_some((p, 1)))
}

/// The quality of `project`, a grade of a station that was built and stands: what
/// upgrading raises. Why there is none, if there isn't: a better grade stands, it isn't
/// built, or it is one given at the start, which has no quality.
pub fn quality_of(content: &Content, world: &World, project: ProjectId) -> Result<Ql, Refusal> {
    let station = content.projects.get(project).station.as_ref();
    let top = station.and_then(|s| grade(content, world, s.of));
    match (station, top) {
        (Some(own), Some((_, top))) if top > own.grade => {
            return Err(Refusal::Rule(REFUSED_BETTER_STANDS));
        }
        (Some(_), Some((top, _))) if top == project => {}
        _ => return Err(Refusal::NoStation(project)),
    }
    let built = world.projects.built.get(&project).copied();
    built.ok_or(Refusal::Rule(REFUSED_NOT_UPGRADABLE))
}

/// How many times what a station of quality `ql` gives counts: 5 to 10.
#[must_use]
pub fn station_times(ql: Ql) -> i64 {
    5 + i64::from(ql.0 / Ql::SCALE) / 20
}

/// The plainest plain, unlocked stack of `item`.
pub(crate) fn plainest(bank: &Bank, item: ItemId) -> Option<StackKey> {
    let held = bank.stacks.iter().filter(|(key, s)| {
        key.item == item && key.rarity == Rarity::Common && !s.locked && s.count > 0
    });
    held.min_by_key(|(key, s)| (s.ql(), **key)).map(|(k, _)| *k)
}

/// What the projects built give, each modifier with its times: a station
/// by the grade that stands alone.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    world.projects.built.iter().flat_map(move |(&id, ql)| {
        let def = content.projects.get(id);
        let times = match &def.station {
            _ if def.mods.is_empty() => 0,
            None => i64::from(ql.0 / Ql::SCALE) / 10,
            Some(s) if grade(content, world, s.of).is_some_and(|(top, _)| top == id) => {
                station_times(*ql)
            }
            Some(_) => 0,
        };
        let mods = def.mods.iter().filter(move |_| times > 0);
        mods.map(move |m| (m, times))
    })
}

/// What an attempt of `def` takes now: its own inputs, or those of the next
/// piece of its project.
#[must_use]
pub fn inputs<'a>(content: &'a Content, world: &World, def: &'a ActionDef) -> &'a [Input] {
    let Some(project) = def.project else {
        return &def.inputs;
    };
    let row = content.projects.get(project);
    let done = world.projects.going.get(&project).map_or(0, |p| p.done);
    let part = row.part_at(done).and_then(|(at, _)| row.parts.get(at));
    part.map_or(&[], |p| &p.inputs)
}

/// Why `project` can't be built on, if it can't.
#[must_use]
pub fn barred(content: &Content, world: &World, project: ProjectId) -> Option<Refusal> {
    let def = content.projects.get(project);
    let Some(station) = &def.station else {
        let built = def.parts.is_empty() || world.projects.built.contains_key(&project);
        return built.then_some(Refusal::Rule(REFUSED_BUILT));
    };
    let stands = grade(content, world, station.of).map_or(0, |(_, grade)| grade);
    if def.parts.is_empty() {
        return Some(Refusal::Rule(REFUSED_BUILT));
    }
    (stands > station.grade).then_some(Refusal::Rule(REFUSED_BETTER_STANDS))
}

/// The bank slots `project` adds over what the grade under it added.
fn more_slots(content: &Content, world: &World, project: ProjectId) -> u16 {
    if world.projects.built.contains_key(&project) {
        return 0;
    }
    let def = content.projects.get(project);
    let under = def.station.as_ref().map_or(0, |s| {
        let built = world.projects.built.keys();
        let same = built.map(|&p| content.projects.get(p));
        let same = same.filter(|p| p.station.as_ref().is_some_and(|o| o.of == s.of));
        same.map(|p| p.slots).max().unwrap_or(0)
    });
    def.slots.saturating_sub(under)
}

/// Sets one piece of quality `ql` of `project`; says whether that finished it.
pub(crate) fn set_piece(
    content: &Content,
    world: &mut World,
    project: ProjectId,
    ql: Ql,
    sink: &mut dyn Sink,
) -> bool {
    let pieces = content.projects.get(project).pieces();
    let going = world.projects.going.entry(project).or_default();
    going.done = going.done.saturating_add(1);
    going.ql_sum = going.ql_sum.saturating_add(u64::from(ql.0));
    let done = going.done;
    sink.push(Event::Project(ProjectEvent::Piece { project, done }));
    if done < pieces {
        return false;
    }
    let average = going.ql_sum / u64::from(done.max(1));
    let ql = Ql(u32::try_from(average).unwrap_or(u32::MAX)).min(Ql::MAX);
    world.projects.going.remove(&project);
    // A pass over the grade that stood ends with it.
    if let Some(station) = &content.projects.get(project).station {
        let of = |p: ProjectId| content.projects.get(p).station.as_ref().map(|s| s.of);
        let passes = &mut world.projects.passes;
        passes.retain(|&p, _| p == project || of(p) != Some(station.of));
    }
    pay_back(content, world, project, sink);
    let slots = more_slots(content, world, project);
    world.bank.slots = world.bank.slots.saturating_add(slots);
    let kept = world.projects.built.entry(project).or_insert(ql);
    *kept = (*kept).max(ql);
    let ql = *kept;
    sink.push(Event::Project(ProjectEvent::Built { project, ql }));
    true
}

/// `project` is finished: what was laid of the lower grades of its station,
/// which can't be built any more, comes back. All of it, room in the bank or
/// not: the bank keeps what it has.
fn pay_back(content: &Content, world: &mut World, project: ProjectId, sink: &mut dyn Sink) {
    let Some(built) = &content.projects.get(project).station else {
        return;
    };
    let lower = |p: &ProjectId| {
        let station = content.projects.get(*p).station.as_ref();
        station.is_some_and(|s| s.of == built.of && s.grade < built.grade)
    };
    let going: Vec<ProjectId> = world.projects.going.keys().copied().filter(lower).collect();
    for p in going {
        let Some(progress) = world.projects.going.remove(&p) else {
            continue;
        };
        let ql = progress.ql_sum / u64::from(progress.done.max(1));
        let ql = Ql(u32::try_from(ql).unwrap_or(u32::MAX)).min(Ql::MAX);
        let mut left = progress.done;
        for part in &content.projects.get(p).parts {
            let pieces = left.min(part.pieces);
            left -= pieces;
            for input in &part.inputs {
                let (item, each) = match *input {
                    Input::Item { item, count, .. } => (Some(item), count),
                    // Any of a kind: the plainest of it.
                    Input::Tag { tag, count, .. } => {
                        let of = content.items_with_tag.get(&tag).into_iter().flatten();
                        let of = of.copied().filter(|&i| content.items.get(i).stack);
                        (of.min_by_key(|&i| (content.items.get(i).value, i)), count)
                    }
                };
                let count = u64::from(pieces) * u64::from(each);
                let Some(item) = item.filter(|_| count > 0) else {
                    continue;
                };
                if content.items.get(item).stack {
                    let key = world.bank.put(item, Rarity::Common, count, ql);
                    sink.push(Event::Got { key, count, ql });
                } else {
                    for _ in 0..count {
                        let instance = world.new_instance();
                        let thing = Instance::new(item, ql);
                        world.bank.instances.insert(instance, thing);
                        sink.push(Event::Made { instance, item, ql });
                    }
                }
            }
        }
    }
}

/// The rooms of station `p` as it stands: for each, whether it is open.
/// None for a station that isn't there, or that nothing burns in.
#[must_use]
pub fn rooms(sim: &Sim, p: ProjectId) -> Vec<bool> {
    let station = station(&sim.content, &sim.world, p);
    station.map_or_else(Vec::new, |s| {
        let open = |room: usize| s.opens.get(room).is_none_or(|req| sim.met(req));
        (0..usize::from(s.rooms)).map(open).collect()
    })
}

/// The station part of `p` as it stands.
#[must_use]
pub fn station<'a>(
    content: &'a Content,
    world: &World,
    p: ProjectId,
) -> Option<&'a crate::content::kinds::project::StationDef> {
    let (top, _) = grade(content, world, p)?;
    content.projects.get(top).station.as_ref()
}

/// Whether station `p` is loaded again by itself.
#[must_use]
pub fn loads_again(content: &Content, world: &World, p: ProjectId) -> bool {
    let said = world.projects.rooms.get(&p).and_then(|r| r.again);
    said.unwrap_or_else(|| station(content, world, p).is_none_or(|s| s.again))
}

/// The fine bands of the plain, unlocked stacks `input` can take from, in the
/// order it does, and how many each has: of a kind, the item worth least
/// first, of those `taker` may use; then as `pick` says. No more of them than
/// hold the first `most` units: a full bank has a thousand stacks of many bands
/// each, and a look ahead asks at every load.
pub(crate) fn stacks(
    content: &Content,
    world: &World,
    (taker, input): (Taker, &Input),
    pick: Pick,
    most: u64,
) -> Bands {
    let (Input::Item { min_ql, .. } | Input::Tag { min_ql, .. }) = *input;
    let way = Way::from(pick).at_least(min_ql.unwrap_or(Ql::ZERO));
    let plain = |(key, s): &(StackKey, &Stack)| key.rarity == Rarity::Common && !s.locked;
    let mut held: Vec<(Worth, StackKey, &Stack)> = match *input {
        Input::Item { item, .. } => {
            let held = world.bank.stacks_of(item).filter(plain);
            held.map(|(key, s)| (Worth(0), key, s)).collect()
        }
        Input::Tag { tag, .. } => {
            let rule = allow::rule(content, world, taker, tag);
            let held = world.bank.stacks_of_all(allow::fits(content, tag));
            let held = held.filter(plain).filter(|(key, _)| rule.may(key.item));
            let worth = |key: StackKey| content.items.get(key.item).value;
            held.map(|(key, s)| (worth(key), key, s)).collect()
        }
    };
    held.sort_by_key(|(worth, ..)| *worth);
    let by_ql = |ql: Ql| {
        if way.best_first {
            u32::MAX - ql.0
        } else {
            ql.0
        }
    };
    let (mut all, mut found) = (Bands::new(), 0);
    for alike in held.chunk_by(|a, b| a.0 == b.0) {
        let mut next: Vec<(StackKey, Lot)> = Vec::new();
        for (_, key, stack) in alike {
            // What is past the first `most` of one stack is past them of all.
            let mut own = found;
            let lots = stack.lots_of(way).take_while(|lot| {
                let wanted = own < most;
                own = own.saturating_add(lot.count);
                wanted
            });
            next.extend(lots.map(|lot| (*key, *lot)));
        }
        next.sort_by_key(|(key, lot)| (by_ql(lot.ql()), *key));
        for (key, lot) in next {
            if found >= most {
                return all;
            }
            found = found.saturating_add(lot.count);
            all.push((key, lot.ql().fine(), lot.count));
        }
    }
    all
}

/// How many of `input` a unit takes.
pub(crate) fn asks(input: &Input) -> u64 {
    let (Input::Item { count, .. } | Input::Tag { count, .. }) = input;
    u64::from(*count)
}

/// Why `taker` can't have `input` as `pick` says.
pub(crate) fn lacking(
    content: &Content,
    world: &World,
    (taker, input): (Taker, &Input),
    pick: Pick,
) -> Refusal {
    match *input {
        Input::Item { item, .. } => lacking_in(Refusal::NoInputs(item), pick),
        Input::Tag { tag, .. } => {
            allow::rule(content, world, taker, tag).lacking(&world.bank, pick)
        }
    }
}

/// Units of stacks by fine band, in the order they are taken.
pub(crate) type Bands = Vec<(StackKey, Fine, u64)>;

/// The inputs of a load, each with the bands it can take from.
type Sources<'a> = Vec<(&'a Input, Bands)>;

/// Each of `action`'s inputs, with the bands it can take from as the player
/// picked: as many as `units` units may want.
fn sources(sim: &Sim, action: ActionId, units: u32) -> Sources<'_> {
    let content = &*sim.content;
    let pick = sim.world.settings.pick(action);
    let inputs = &content.actions.get(action).inputs;
    let by = Taker::Action(action);
    // Two inputs can want the same units: what the others take is over and above.
    let one: u64 = inputs.iter().map(asks).sum();
    let most = one.saturating_mul(units.into());
    let of = |i| (i, stacks(content, &sim.world, (by, i), pick, most));
    inputs.iter().map(of).collect()
}

/// What `units` units take, input by input, each band counted once however
/// many inputs want it; or the first input there isn't enough for.
fn share_out<'a>(sources: &[(&'a Input, Bands)], units: u32) -> Result<Bands, &'a Input> {
    let mut used: BTreeMap<(StackKey, Fine), u64> = BTreeMap::new();
    let mut out = Vec::new();
    for (input, stacks) in sources {
        let mut left = asks(input).saturating_mul(u64::from(units));
        for &(key, band, held) in stacks {
            let used = used.entry((key, band)).or_default();
            let n = held.saturating_sub(*used).min(left);
            if n > 0 {
                *used += n;
                left -= n;
                out.push((key, band, n));
            }
        }
        if left > 0 {
            return Err(input);
        }
    }
    Ok(out)
}

/// The units one load of `def` can have: what a room of its station holds; 1
/// for work that is no load.
pub(crate) fn room_of(sim: &Sim, def: &ActionDef) -> u64 {
    let at = def.station.filter(|_| def.kind == ActionKind::Burn);
    let room = at.and_then(|p| station(&sim.content, &sim.world, p));
    room.map_or(1, |s| u64::from(s.room).max(1))
}

/// The units a room of `action`'s station holds; 0 where it has none.
fn room_for(sim: &Sim, action: ActionId) -> u32 {
    let at = sim.content.actions.get(action).station;
    let at = at.and_then(|p| station(&sim.content, &sim.world, p));
    at.map_or(0, |s| s.room)
}

/// The most units of `action` one load can have now: what the room holds, or
/// what there is to load.
#[must_use]
pub fn most_units(sim: &Sim, action: ActionId) -> u32 {
    let room = room_for(sim, action);
    most_of(&sources(sim, action, room), room)
}

/// The most units of `sources`, up to `most`.
fn most_of(sources: &[(&Input, Bands)], mut most: u32) -> u32 {
    // More units never fit where fewer don't: halve the span between.
    let mut fits = 0;
    while fits < most {
        let half = most - (most - fits) / 2;
        if share_out(sources, half).is_ok() {
            fits = half;
        } else {
            most = half - 1;
        }
    }
    fits
}

/// The bank's slots that the most units of `action` one load can have now leave free:
/// those of the stacks they use up whole.
pub(crate) fn freed_by_load(sim: &Sim, action: ActionId) -> u64 {
    let room = room_for(sim, action);
    let sources = sources(sim, action, room);
    let bands = share_out(&sources, most_of(&sources, room)).unwrap_or_default();
    let mut taken: BTreeMap<StackKey, u64> = BTreeMap::new();
    for (key, _, n) in bands {
        *taken.entry(key).or_default() += n;
    }
    let slotted = taken.iter().filter(|(key, n)| {
        Bank::takes_slot(&sim.content, **key) && sim.world.bank.count(**key) <= **n
    });
    slotted.count() as u64
}

/// Why `action` can't be loaded now, changing nothing; the room it would go
/// in if it can.
pub fn loadable(sim: &Sim, action: ActionId) -> Result<usize, Refusal> {
    Ok(goes_in(sim, action, 1)?.0)
}

/// The room `action` would go in now, and what of, enough for `units` units if there
/// is; or why it can't be loaded.
fn goes_in(sim: &Sim, action: ActionId, units: u32) -> Result<(usize, Sources<'_>), Refusal> {
    let content = &*sim.content;
    if action.0 >= content.actions.len() {
        return Err(Refusal::Unknown);
    }
    let def = content.actions.get(action);
    let (ActionKind::Burn, Some(at)) = (def.kind, def.station) else {
        return Err(Refusal::Unknown);
    };
    if let Some(why) = sim.barred(def).into_iter().next() {
        return Err(why);
    }
    let taken = sim.world.projects.rooms.get(&at);
    let free = |room: usize| taken.is_none_or(|r| r.loads.get(room).is_none_or(Option::is_none));
    let mut rooms = rooms(sim, at).into_iter().enumerate();
    let room = rooms.find(|&(room, open)| open && free(room));
    let (room, _) = room.ok_or(Refusal::Rule(REFUSED_ROOMS_FULL))?;
    let pick = sim.world.settings.pick(action);
    let why = |input| lacking(content, &sim.world, (Taker::Action(action), input), pick);
    let sources = sources(sim, action, units.max(1));
    share_out(&sources, 1).map_err(why)?;
    Ok((room, sources))
}

/// Puts `units` of `action` (0: the most) in a free room.
fn load(sim: &mut Sim, action: ActionId, units: u32, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    if action.0 >= content.actions.len() {
        return Err(Refusal::Unknown);
    }
    let holds = room_for(sim, action);
    let (room, sources) = goes_in(sim, action, holds)?;
    let def = content.actions.get(action);
    let Some(station) = def.station else {
        return Err(Refusal::Unknown);
    };
    let most = most_of(&sources, holds);
    let units = if units == 0 { most } else { units.min(most) };
    // `units` are no more than there are.
    let shares = share_out(&sources, units).map_err(|_| Refusal::Unknown)?;
    let world = &mut sim.world;
    let mut taken: Vec<Units> = Vec::new();
    for (key, band, n) in shares {
        let lot = world.bank.take_as(key, n, band);
        sink.push(Event::Used { key, count: n });
        taken.push(Units {
            item: key.item,
            count: lot.count,
            ql_sum: lot.ql_sum,
        });
    }
    let rooms = world.projects.rooms.entry(station).or_default();
    if rooms.loads.len() <= room {
        rooms.loads.resize(room + 1, None);
    }
    rooms.loads[room] = Some(Load {
        action,
        units,
        taken,
        left: Countdown::new(def.time.max(1)),
        done: false,
        out: Vec::new(),
    });
    Ok(())
}

/// Puts `units` in the bank as far as there is room; what is left has none.
fn put_away(
    content: &Content,
    world: &mut World,
    units: Vec<Units>,
    got: bool,
    sink: &mut dyn Sink,
) -> Vec<Units> {
    let mut left = Vec::new();
    for u in units {
        let ql = u.ql();
        let made = if content.items.get(u.item).stack {
            let key = StackKey {
                tier: world.bank.tier_of(u.item, ql),
                ..StackKey::common(u.item)
            };
            if !world.bank.has_room_for(content, key) {
                left.push(u);
                continue;
            }
            let (count, ql_sum) = (u.count, u.ql_sum);
            world.bank.put_lot(key, Lot { count, ql_sum });
            Event::Got { key, count, ql }
        } else {
            let instance = world.new_instance();
            let thing = Instance::new(u.item, ql);
            world.bank.instances.insert(instance, thing);
            crate::gear::take_up(content, world, instance);
            let item = u.item;
            Event::Made { instance, item, ql }
        };
        if got {
            match made {
                Event::Got { count, .. } => {
                    world.stats.got = world.stats.got.saturating_add(count);
                }
                _ => world.stats.made = world.stats.made.saturating_add(1),
            }
            records::got(world, u.item, u.count, ql);
        }
        sink.push(made);
    }
    left
}

/// The load in room `room` of `station` is done: every unit comes out, what
/// it teaches is learned, and the same goes in again.
fn finish(sim: &mut Sim, station: ProjectId, room: usize, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    let rooms = sim.world.projects.rooms.get_mut(&station);
    let Some(load) = rooms
        .and_then(|r| r.loads.get_mut(room))
        .and_then(Option::take)
    else {
        return;
    };
    let action = load.action;
    let def = content.actions.get(action);
    let core = &content.tuning.core;
    let plan = attempt(sim, action, None, def.difficulty, Pace::Fixed(def.time));
    let count: u64 = load.taken.iter().map(|u| u.count).sum();
    let sum: u64 = load.taken.iter().map(|u| u.ql_sum).sum();
    let went_in = Ql(u32::try_from(sum.checked_div(count).unwrap_or(0)).unwrap_or(u32::MAX));
    let aim = quality::target(core, def, plan.eff, Some(went_in), Ql::ZERO);
    let spread = quality::spread(core, def, plan.familiarity);
    let mut out: Vec<Units> = Vec::new();
    // Where in `out` the stacked units of an item are, by quality.
    let mut at: BTreeMap<(ItemId, Ql), usize> = BTreeMap::new();
    let mut sale: BTreeMap<ItemId, Vec<Lot>> = BTreeMap::new();
    for _ in 0..load.units {
        let d = draws::<BURN_DRAWS>(&mut sim.world.rng.world).0;
        let good = def.never_fails || ppb_hit(d[0], plan.chance);
        let ql = quality::roll(aim, spread, d[1]);
        let came = |ql| if good { ql } else { quality::made(ql, MISSED) };
        let bank = &sim.world.bank;
        let ware = ware::plan(&content, bank, def).filter(|ware| {
            let better = came(ql.add_capped(ware.adds));
            ware::fits(&content, bank, def, (came(ql), better), || 0)
        });
        let more = ware.map_or(Ql::ZERO, |ware| ware.adds);
        let ql = came(ql.add_capped(more));
        if let Some(ware) = &ware {
            ware::used(&mut sim.world, ware, sink);
        }
        for row in &def.outputs {
            let n = span(d[1], u64::from(row.count.0), u64::from(row.count.1));
            let stacks = content.items.get(row.item).stack;
            let kind = (row.item, Rarity::Common);
            if stacks && n > 0 && autosell::sells(&content, &sim.world, action, kind, ql) {
                sale.entry(row.item).or_default().push(Lot::of(n, ql));
                continue;
            }
            // Each fine band by itself, as the bank keeps them; each quality of
            // what helps at home, whose stacks know their best unit.
            let known = sim.world.bank.best_known.contains(&row.item);
            let alike = if known { ql } else { Ql(ql.fine().0) };
            let have = at.get(&(row.item, alike)).filter(|_| stacks);
            let have = have.and_then(|&n| out.get_mut(n));
            let sum = n.saturating_mul(u64::from(ql.0));
            match have {
                Some(u) => {
                    u.count = u.count.saturating_add(n);
                    u.ql_sum = u.ql_sum.saturating_add(sum);
                }
                None if stacks && n > 0 => {
                    at.insert((row.item, alike), out.len());
                    out.push(Units {
                        item: row.item,
                        count: n,
                        ql_sum: sum,
                    });
                }
                None => out.extend((0..n).map(|_| Units {
                    item: row.item,
                    count: 1,
                    ql_sum: u64::from(ql.0),
                })),
            }
        }
    }
    teach(sim, (station, &load), &plan, sink);
    let world = &mut sim.world;
    let first = world.next_instance;
    let out = put_away(&content, world, out, true, sink);
    sell_made(sim, action, (first, sale), sink);
    let world = &mut sim.world;
    let waits = !out.is_empty();
    sink.push(Event::Project(ProjectEvent::Burnt {
        station,
        action,
        units: load.units,
        waits,
    }));
    if waits {
        if let Some(rooms) = world.projects.rooms.get_mut(&station) {
            rooms.loads[room] = Some(Load {
                taken: Vec::new(),
                left: Countdown::new(1),
                done: true,
                out,
                ..load
            });
        }
    } else if loads_again(&content, world, station) {
        reload(sim, station, action, sink);
    }
    tidy(&mut sim.world, station);
}

/// What a load that is done teaches: as much of a full one's as it had units.
fn teach(sim: &mut Sim, (station, load): (ProjectId, &Load), plan: &Plan, sink: &mut dyn Sink) {
    let content = Arc::clone(&sim.content);
    let action = load.action;
    let def = content.actions.get(action);
    let size = self::station(&content, &sim.world, station).map_or(load.units, |s| s.room);
    let size = u64::from(size.max(load.units).max(1));
    let share = |p: Pts| {
        let part = mul_div(u64::from(p.0), u64::from(load.units), size);
        Pts(u32::try_from(part).unwrap_or(u32::MAX))
    };
    let gains = Gains {
        skill: share(plan.gain),
        pre_tool: share(plan.pre_tool.0),
        lesson: Lesson::Work(plan.difficulty),
    };
    let world = &mut sim.world;
    gain::award(&content, world, def.skill, None, gains, sink);
    let fam = world.familiarity.entry(action).or_insert(0);
    *fam = fam.saturating_add(load.units);
}

/// Sells, or saves up, what a load of `action` made below the player's mark: the single
/// things with the numbers from `first` on, and the units of `sale`, which the bank doesn't
/// have.
fn sell_made(
    sim: &mut Sim,
    action: ActionId,
    (first, sale): (u32, BTreeMap<ItemId, Vec<Lot>>),
    sink: &mut dyn Sink,
) {
    autosell::things(sim, action, first, sink);
    for (item, lots) in sale {
        let mut all = Lot::default();
        for lot in &lots {
            all.put(*lot);
        }
        let (key, count, ql) = (StackKey::common(item), all.count, all.ql());
        let world = &mut sim.world;
        world.stats.got = world.stats.got.saturating_add(count);
        records::got(world, item, count, ql);
        sink.push(Event::Got { key, count, ql });
        autosell::units(sim, action, (item, Rarity::Common), lots, sink);
    }
}

/// Whether `action` is loaded again by itself: what it makes stacks. Of a
/// pot, each takes a place in the bank, and one is what the player asked for.
#[must_use]
pub fn goes_again(content: &Content, action: ActionId) -> bool {
    let mut outputs = content.actions.get(action).outputs.iter();
    outputs.all(|o| content.items.get(o.item).stack)
}

/// Loads `action` again in `station` with what there is, if it can be; says so
/// if there is nothing left to load and the station stands empty.
fn reload(sim: &mut Sim, station: ProjectId, action: ActionId, sink: &mut dyn Sink) {
    // Refused, it changes nothing.
    if !goes_again(&sim.content, action) || load(sim, action, 0, sink).is_ok() {
        return;
    }
    let rooms = sim.world.projects.rooms.get(&station);
    if rooms.is_none_or(|r| r.loads.iter().all(Option::is_none)) {
        sink.push(Event::Project(ProjectEvent::Dry { station, action }));
    }
}

/// Forgets the empty rooms after `station`'s last load, and the station with
/// none and nothing said of it: a save has only loads, and the world it
/// brings back is this one.
fn tidy(world: &mut World, station: ProjectId) {
    if let Some(rooms) = world.projects.rooms.get_mut(&station) {
        let last = rooms.loads.iter().rposition(Option::is_some);
        rooms.loads.truncate(last.map_or(0, |at| at + 1));
        if *rooms == Rooms::default() {
            world.projects.rooms.remove(&station);
        }
    }
}

/// `ProjectCmd::Take`: what waits in `station` goes in the bank.
fn take(sim: &mut Sim, station: ProjectId, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let rooms = sim.world.projects.rooms.get(&station);
    let done = |load: &Option<Load>| load.as_ref().is_some_and(|l| l.done);
    let waiting: Vec<usize> = rooms.map_or_else(Vec::new, |r| {
        let all = r.loads.iter().enumerate();
        all.filter(|(_, l)| done(l)).map(|(n, _)| n).collect()
    });
    if waiting.is_empty() {
        return Err(Refusal::Rule(REFUSED_NOTHING_THERE));
    }
    let mut moved = false;
    for room in waiting {
        let rooms = sim.world.projects.rooms.get_mut(&station);
        let Some(load) = rooms.and_then(|r| r.loads[room].take()) else {
            continue;
        };
        let before: u64 = load.out.iter().map(|u| u.count).sum();
        let out = put_away(&content, &mut sim.world, load.out.clone(), true, sink);
        moved |= out.iter().map(|u| u.count).sum::<u64>() < before;
        if out.is_empty() {
            if loads_again(&content, &sim.world, station) {
                reload(sim, station, load.action, sink);
            }
        } else if let Some(rooms) = sim.world.projects.rooms.get_mut(&station) {
            rooms.loads[room] = Some(Load { out, ..load });
        }
    }
    tidy(&mut sim.world, station);
    if moved {
        Ok(())
    } else {
        Err(Refusal::BankFull)
    }
}

/// `ProjectCmd::Unload`: what went in comes back, and the time is lost.
fn unload(sim: &mut Sim, station: ProjectId, room: u8, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    let rooms = world.projects.rooms.get_mut(&station);
    let slot = rooms.and_then(|r| r.loads.get_mut(usize::from(room)));
    let load = slot.and_then(|l| if l.as_ref()?.done { None } else { l.take() });
    let load = load.ok_or(Refusal::Rule(REFUSED_NOTHING_THERE))?;
    let left = put_away(&content, world, load.taken, false, sink);
    tidy(world, station);
    if left.is_empty() {
        Ok(())
    } else {
        Err(Refusal::BankFull)
    }
}

/// Applies `cmd`.
pub(crate) fn apply(sim: &mut Sim, cmd: &ProjectCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let known = |p: ProjectId| {
        let there = p.0 < sim.content.projects.len();
        if there { Ok(()) } else { Err(Refusal::Unknown) }
    };
    match *cmd {
        ProjectCmd::Load { action, units } => load(sim, action, units, sink),
        ProjectCmd::Take { station } => {
            known(station)?;
            take(sim, station, sink)
        }
        ProjectCmd::Unload { station, room } => {
            known(station)?;
            unload(sim, station, room, sink)
        }
        ProjectCmd::Again { station, on } => {
            known(station)?;
            let rooms = sim.world.projects.rooms.entry(station).or_default();
            rooms.again = Some(on);
            Ok(())
        }
        ProjectCmd::Feed { station, fuel } => {
            known(station)?;
            fires::feed(sim, station, fuel)
        }
    }
}

/// This system's clocks in the time loop: the loads burning.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Every load burning, with its station and its room.
fn burning(world: &World) -> impl Iterator<Item = (ProjectId, usize, &Load)> {
    world.projects.rooms.iter().flat_map(|(&station, rooms)| {
        let loads = rooms.loads.iter().enumerate();
        let loads = loads.filter_map(|(n, l)| Some((n, l.as_ref()?)));
        loads
            .filter(|(_, l)| !l.done)
            .map(move |(n, l)| (station, n, l))
    })
}

fn next_due(sim: &Sim) -> u64 {
    let left = burning(&sim.world).map(|(_, _, l)| u64::from(l.left.remaining()));
    left.min().unwrap_or(u64::MAX)
}

fn elapse(sim: &mut Sim, n: u64) {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let rooms = sim.world.projects.rooms.values_mut();
    for load in rooms.flat_map(|r| r.loads.iter_mut().flatten()) {
        if !load.done {
            load.left.advance(n);
        }
    }
    fires::elapse(sim, n);
}

/// The first load that is done, by station then by room; the loop asks again
/// for the next.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    let done = burning(&sim.world).find(|(_, _, l)| l.left.ready());
    if let Some((station, room)) = done.map(|(p, n, _)| (p, n)) {
        finish(sim, station, room, sink);
    }
}

/// Units of an item in a load, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitsDto {
    /// The item id.
    pub item: String,
    /// How many.
    pub count: u64,
    /// Their raw qualities, summed.
    pub ql_sum: u64,
}

/// A load, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoadDto {
    /// Its room, from 0.
    pub room: u8,
    /// The action id.
    pub action: String,
    /// Its units.
    pub units: u32,
    /// What went in.
    pub taken: Vec<UnitsDto>,
    /// Until it is done.
    pub left: TimerDto,
    /// Whether it is done and waits.
    pub done: bool,
    /// What waits.
    pub out: Vec<UnitsDto>,
}

/// A station's rooms, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomsDto {
    /// The loads.
    pub loads: Vec<LoadDto>,
    /// Whether it is loaded again, where the player said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub again: Option<bool>,
}

/// The projects, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectsDto {
    /// Pieces set and their qualities summed, by project id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub going: BTreeMap<String, Progress>,
    /// Quality in ten-thousandths, by project id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub built: BTreeMap<String, u32>,
    /// The rooms, by station id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rooms: BTreeMap<String, RoomsDto>,
    /// The upgrade passes part way, by the id of the grade.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub passes: BTreeMap<String, PassDto>,
    /// The fires, by station id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fires: BTreeMap<String, FireDto>,
}

impl SavePart for Projects {
    type Dto = ProjectsDto;

    fn to_dto(&self, content: &Content) -> ProjectsDto {
        let name = |p: &ProjectId| content.projects.names.name(*p).to_owned();
        let units = |all: &[Units]| {
            let of = all.iter().map(|u| UnitsDto {
                item: content.items.names.name(u.item).to_owned(),
                count: u.count,
                ql_sum: u.ql_sum,
            });
            of.collect()
        };
        let rooms = |r: &Rooms| RoomsDto {
            loads: (0u8..)
                .zip(&r.loads)
                .filter_map(|(room, load)| {
                    let load = load.as_ref()?;
                    Some(LoadDto {
                        room,
                        action: content.actions.names.name(load.action).to_owned(),
                        units: load.units,
                        taken: units(&load.taken),
                        left: TimerDto::of(load.left),
                        done: load.done,
                        out: units(&load.out),
                    })
                })
                .collect(),
            again: r.again,
        };
        ProjectsDto {
            going: self.going.iter().map(|(p, g)| (name(p), *g)).collect(),
            built: self.built.iter().map(|(p, q)| (name(p), q.0)).collect(),
            rooms: self
                .rooms
                .iter()
                .map(|(p, r)| (name(p), rooms(r)))
                .collect(),
            passes: self
                .passes
                .iter()
                .map(|(p, pass)| (name(p), PassDto::of(*pass)))
                .collect(),
            fires: self
                .fires
                .iter()
                .map(|(p, f)| (name(p), FireDto::of(f, content)))
                .collect(),
        }
    }

    fn from_dto(dto: ProjectsDto, load: &mut Loader<'_>) -> Projects {
        let mut projects = Projects::default();
        for (name, going) in dto.going {
            match load.project(&name) {
                Some(p) => {
                    // At least one piece is left, however short it is now.
                    let most = load.content.projects.get(p).pieces().saturating_sub(1);
                    let done = going.done.min(most);
                    let ql_sum = mul_div(going.ql_sum, done.into(), going.done.max(1).into());
                    if done > 0 {
                        projects.going.insert(p, Progress { done, ql_sum });
                    }
                }
                None => load.orphan(format!("project_going:{name}"), &going),
            }
        }
        for (name, ql) in dto.built {
            match load.project(&name) {
                Some(p) => {
                    projects.built.insert(p, Ql(ql).min(Ql::MAX));
                }
                None => load.orphan(format!("project_built:{name}"), &ql),
            }
        }
        for (name, rooms) in dto.rooms {
            let Some(p) = load.project(&name) else {
                load.orphan(format!("project_rooms:{name}"), &rooms);
                continue;
            };
            let mut here = Rooms {
                again: rooms.again,
                ..Rooms::default()
            };
            for row in rooms.loads {
                let Some(found) = load_back(&row, load) else {
                    load.orphan(format!("project_load:{name}:{}", row.room), &row);
                    continue;
                };
                let at = usize::from(row.room);
                if here.loads.len() <= at {
                    here.loads.resize(at + 1, None);
                }
                here.loads[at] = Some(found);
            }
            if here != Rooms::default() {
                projects.rooms.insert(p, here);
            }
        }
        for (name, pass) in dto.passes {
            match load.project(&name) {
                Some(p) => {
                    projects.passes.insert(p, pass.back());
                }
                None => load.orphan(format!("project_pass:{name}"), &pass),
            }
        }
        for (name, fire) in dto.fires {
            let back = load.project(&name).zip(fire.back(load));
            match back {
                Some((p, fire)) => {
                    projects.fires.insert(p, fire);
                }
                None => load.orphan(format!("project_fire:{name}"), &fire),
            }
        }
        projects
    }
}

/// The load of `row`; `None` when this content lacks its work or a thing in
/// it, or its clock has no length.
fn load_back(row: &LoadDto, load: &mut Loader<'_>) -> Option<Load> {
    let action = load.action(&row.action)?;
    let mut units = |all: &[UnitsDto]| -> Option<Vec<Units>> {
        let of = all.iter().map(|u| {
            Some(Units {
                item: load.item(&u.item)?,
                count: u.count,
                ql_sum: u.ql_sum,
            })
        });
        of.collect()
    };
    let (taken, out) = (units(&row.taken)?, units(&row.out)?);
    (row.left.length > 0).then(|| Load {
        action,
        units: row.units,
        taken,
        left: row.left.countdown(),
        done: row.done,
        out,
    })
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut ProjectsDto, kind: &str, id: &str, text: &str) -> bool {
    match kind {
        "project_going" => ron::from_str(text).is_ok_and(|going| {
            dto.going.entry(id.to_owned()).or_insert(going);
            true
        }),
        "project_built" => ron::from_str(text).is_ok_and(|ql| {
            dto.built.entry(id.to_owned()).or_insert(ql);
            true
        }),
        "project_rooms" => ron::from_str(text).is_ok_and(|rooms| {
            dto.rooms.entry(id.to_owned()).or_insert(rooms);
            true
        }),
        "project_pass" => ron::from_str(text).is_ok_and(|pass| {
            dto.passes.entry(id.to_owned()).or_insert(pass);
            true
        }),
        "project_fire" => ron::from_str(text).is_ok_and(|fire| {
            dto.fires.entry(id.to_owned()).or_insert(fire);
            true
        }),
        "project_load" => {
            let station = id.rsplit_once(':').map(|(station, _)| station);
            let row = ron::from_str::<LoadDto>(text).ok();
            station.zip(row).is_some_and(|(station, row)| {
                let rooms = dto.rooms.entry(station.to_owned()).or_default();
                let free = rooms.loads.iter().all(|l| l.room != row.room);
                if free {
                    rooms.loads.push(row);
                }
                free
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::fixtures;

    /// A look at no more than a load takes sees the same as one at all there is.
    #[test]
    fn the_first_of_the_stacks_are_the_first_of_all() {
        let content = fixtures::with_finds();
        let mut world = World::new(7);
        let mut seed = 7_u32;
        for name in ["berry", "nut", "gem"] {
            let (item, _) = content.items.find(name).expect("bait");
            for _ in 0..60 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let ql = Ql((seed >> 8) % Ql::MAX.0);
                world
                    .bank
                    .put(item, Rarity::Common, u64::from(seed >> 30), ql);
            }
        }
        let (berry, _) = content.items.find("berry").expect("berries");
        let tag = content.tags.get("bait").expect("the tag");
        for min_ql in [None, Some(Ql(400_000))] {
            let count = 1;
            let some = Input::Tag { tag, count, min_ql };
            let one = Input::Item {
                item: berry,
                count,
                min_ql,
            };
            for input in [&some, &one] {
                for pick in [Pick::Best, Pick::Worst, Pick::Only(Ql(500_000).band())] {
                    let by = (Taker::Plot, input);
                    let all = stacks(&content, &world, by, pick, u64::MAX);
                    let held: u64 = all.iter().map(|(.., n)| n).sum();
                    assert!(held > 5 && all.iter().all(|(.., n)| *n > 0));
                    for most in 0..=held + 1 {
                        let first = stacks(&content, &world, by, pick, most);
                        assert_eq!(first[..], all[..first.len()], "{pick:?} {most}");
                        let units: u64 = first.iter().map(|(.., n)| n).sum();
                        let last = first.last().map_or(0, |(.., n)| *n);
                        assert!(units >= most.min(held), "too few");
                        assert!(most == 0 || units - last < most, "more than it takes");
                    }
                }
            }
        }
    }
}
