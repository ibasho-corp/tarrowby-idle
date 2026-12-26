//! Roads (ticket 0227): the stretches laid from home to each place, and what
//! they give for good.
//!
//! **Laying.** An action of kind `Build` that a road's grade names lays that
//! road. An attempt is one load: the action engine's own attempt, its tool,
//! inputs, chance, time and skill. A success lays its load, further the
//! better its material; a miss lays nothing.
//!
//! ```text
//! laid = load x (1 + quality / 100)      in hundredths of a yard, one floor
//! ```
//!
//! What passes the end of a stretch goes on into the next one of the same
//! grade. A road's grades are laid in order. Nothing takes a stretch back.
//!
//! **Going on.** When a road's grade is done or what it takes is used up, work
//! that goes on for good lays the next road that can be: the first of the same
//! grade, else the first of any ([`go_on`]).
//!
//! **The bonus.** Each stretch gives the road's `gives` once ([`mods`], one
//! source of `mods::lasting`): 2% faster work at a place, 2% better prices
//! from the trader's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::allow::{self, Taker};
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, Input};
use crate::content::kinds::road::RoadDef;
use crate::event::{Event, Sink, StopReason};
use crate::ids::{ActionId, RoadId};
use crate::mods::Modifier;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{Pick, World};
use crate::units::{Chance, Ql, mul_div};
use crate::work::plan::{Plan, weighted};
use crate::work::stop_of;

/// The text key of a refusal to lay what is laid already.
pub const REFUSED_DONE: &str = "refused.road_done";
/// The text key of a refusal to lay a grade over one not finished.
pub const REFUSED_BEFORE: &str = "refused.road_before";
/// The text key of a stop because no road is left to lay now.
pub const STOPPED_DONE: &str = "stopped.road_done";

/// How far a road is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Laid {
    /// The stretches done, of all its grades.
    pub stretches: u8,
    /// Hundredths of a yard laid of the next one.
    pub part: u32,
}

/// This system's part of the world. Left out of the hash and the save while
/// it is the default, so a world without it is as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roads {
    /// How far each road begun is.
    pub laid: BTreeMap<RoadId, Laid>,
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum RoadEvent {
    /// A stretch was finished.
    Stretch {
        /// The road.
        road: RoadId,
        /// The stretches done now.
        stretches: u8,
    },
}

/// How far `road` is.
#[must_use]
pub fn laid(world: &World, road: RoadId) -> Laid {
    world.roads.laid.get(&road).copied().unwrap_or_default()
}

/// The stretches done of `road`.
#[must_use]
pub fn stretches(world: &World, road: RoadId) -> u8 {
    laid(world, road).stretches
}

/// The roads in the order they are laid.
#[must_use]
pub fn in_order(content: &Content) -> Vec<(RoadId, &RoadDef)> {
    let mut all: Vec<_> = content.roads.iter().collect();
    all.sort_by_key(|&(id, road)| (road.sort, id));
    all
}

/// The action that lays what comes next of `road`; `None` when all is laid.
#[must_use]
pub fn lay_now(content: &Content, world: &World, road: RoadId) -> Option<ActionId> {
    let def = content.roads.get(road);
    let (grade, _) = def.at(stretches(world, road))?;
    def.grades.get(grade).map(|g| g.lay)
}

/// What lays the grade that `action` lays, of every road; none for work that
/// lays none.
#[must_use]
pub fn same_grade(content: &Content, action: ActionId) -> Vec<ActionId> {
    let Some((_, grade)) = content.road_of(action) else {
        return Vec::new();
    };
    let roads = content.roads.iter();
    roads
        .filter_map(|(_, road)| Some(road.grades.get(grade)?.lay))
        .collect()
}

/// Why `action` can't lay its road now, if it lays one and can't.
pub(crate) fn barred(content: &Content, world: &World, action: ActionId) -> Option<Refusal> {
    let (road, grade) = content.road_of(action)?;
    let at = content.roads.get(road).at(stretches(world, road));
    match at {
        Some((now, _)) if now == grade => None,
        Some((now, _)) if now < grade => Some(Refusal::Rule(REFUSED_BEFORE)),
        _ => Some(Refusal::Rule(REFUSED_DONE)),
    }
}

/// What a load of `load` hundredths of a yard lays with material of quality
/// `ql`.
fn reach(load: u32, ql: Ql) -> u32 {
    let far = mul_div(
        load.into(),
        u64::from(Ql::MAX.0) + u64::from(ql.0),
        Ql::MAX.0.into(),
    );
    u32::try_from(far).unwrap_or(u32::MAX)
}

/// A load of quality `ql` is laid by `action`: every stretch it finishes is
/// told.
pub(crate) fn lay(
    content: &Content,
    world: &mut World,
    action: ActionId,
    ql: Ql,
    sink: &mut dyn Sink,
) {
    let Some((road, grade)) = content.road_of(action) else {
        return;
    };
    let def = content.roads.get(road);
    let laid = world.roads.laid.entry(road).or_default();
    laid.part = laid.part.saturating_add(reach(def.grades[grade].load, ql));
    while laid.part >= def.length && def.at(laid.stretches).is_some_and(|(at, _)| at == grade) {
        laid.part -= def.length;
        laid.stretches += 1;
        let stretches = laid.stretches;
        sink.push(Event::Road(RoadEvent::Stretch { road, stretches }));
    }
    // The next grade is laid with something else.
    if def.at(laid.stretches).is_none_or(|(at, _)| at != grade) {
        laid.part = 0;
    }
}

/// What laying goes on with after a load of `action`: with it while it can;
/// with its grade done or its material used up, the first road that can be
/// laid now, those of the same grade first. Or why there is none.
pub(crate) fn go_on(sim: &Sim, action: ActionId) -> Result<ActionId, StopReason> {
    let content = &*sim.content;
    let now = sim.plan(action, None).ok();
    let done = Refusal::Rule(REFUSED_DONE);
    let lacks = match now.and_then(|plan| plan.missing.into_iter().next()) {
        Some(why @ (Refusal::NoInputs(_) | Refusal::NoneOf(_) | Refusal::NoneAllowed(..))) => {
            Some(why)
        }
        Some(why) if why == done => None,
        // It can go on, or the work itself says why not.
        _ => return Ok(action),
    };
    let grade = content.road_of(action).map(|(_, grade)| grade);
    let next = in_order(content).into_iter().filter_map(|(road, _)| {
        let lay = lay_now(content, &sim.world, road)?;
        sim.unlocked(lay).then_some(lay)
    });
    let (same, other): (Vec<_>, Vec<_>) =
        next.partition(|&lay| content.road_of(lay).map(|(_, g)| g) == grade);
    let mut why = lacks.map(|lacks| stop_of(&lacks));
    for lay in same.into_iter().chain(other) {
        match sim.plan(lay, None).map(|p| p.missing.into_iter().next()) {
            Ok(None) => return Ok(lay),
            Ok(Some(lacks)) => {
                why.get_or_insert_with(|| stop_of(&lacks));
            }
            Err(_) => {}
        }
    }
    Err(why.unwrap_or(StopReason::Rule(STOPPED_DONE.into())))
}

/// What the stretches laid give, each modifier with how many of them.
pub(crate) fn mods<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    world.roads.laid.iter().flat_map(move |(&road, laid)| {
        let gives = content.roads.get(road).gives.iter();
        let times = i64::from(laid.stretches);
        gives.filter(move |_| times > 0).map(move |m| (m, times))
    })
}

/// What a road is about to take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecast {
    /// The attempts the stretch being laid still takes, about.
    pub attempts: u64,
    /// How long they take, in steps.
    pub steps: u64,
    /// For each input, how many units the stretch still uses and how many
    /// are held.
    pub needs: Vec<(u64, u64)>,
    /// How long what is held lasts, in steps, and which input ends first.
    pub lasts: Option<(u64, usize)>,
}

/// About how much `action`, planned as `plan`, still takes for its stretch at
/// its present chance: with the material a load would take now, or as plain
/// as it gets when there is none.
#[must_use]
pub fn forecast(sim: &Sim, action: ActionId, plan: &Plan) -> Option<Forecast> {
    let (content, world) = (&*sim.content, &sim.world);
    let (road, grade) = content.road_of(action)?;
    let row = content.roads.get(road);
    let def = content.actions.get(action);
    let left = row.length.saturating_sub(laid(world, road).part);
    let load = reach(
        row.grades[grade].load,
        weighted(&plan.takes).unwrap_or(Ql::ZERO),
    );
    let one = u64::from(Chance::ONE.0);
    let chance = u64::from(plan.chance.0).max(1);
    let loads = u64::from(left).div_ceil(u64::from(load.max(1)));
    let attempts = loads.saturating_mul(one).div_ceil(chance);
    let step = u64::from(plan.steps.max(1));
    let mut needs = Vec::with_capacity(def.inputs.len());
    let mut lasts: Option<(u64, usize)> = None;
    for (n, input) in def.inputs.iter().enumerate() {
        let (count, held) = (
            count_of(input),
            held(sim, action, input, sim.world.settings.pick(action)),
        );
        // Parts per billion of a unit an attempt uses, hit or miss.
        let each = each_uses(def, count, chance, plan.refund);
        let need = u128::from(attempts) * u128::from(each) / u128::from(one);
        needs.push((
            u64::try_from(need).unwrap_or(u64::MAX).max(count.into()),
            held,
        ));
        let time = u128::from(held) * u128::from(one) / u128::from(each.max(1)) * u128::from(step);
        let time = u64::try_from(time).unwrap_or(u64::MAX);
        if lasts.is_none_or(|(least, _)| time < least) {
            lasts = Some((time, n));
        }
    }
    Some(Forecast {
        attempts,
        steps: attempts.saturating_mul(step),
        needs,
        lasts,
    })
}

/// How many units of an input of `count` an attempt of `def` uses on
/// average, in parts per billion: a success gives them back at the chance `back`.
fn each_uses(def: &ActionDef, count: u32, chance: u64, back: Chance) -> u64 {
    let one = u64::from(Chance::ONE.0);
    let used = chance - mul_div(chance, back.0.into(), one).min(chance);
    let missed = def.fail_consumes.apply(count.into());
    u64::from(count) * used + missed * one.saturating_sub(chance)
}

/// How many units a load takes of `input`.
const fn count_of(input: &Input) -> u32 {
    match input {
        Input::Item { count, .. } | Input::Tag { count, .. } => *count,
    }
}

/// How many units of `input` there are for `action` to lay, of the quality
/// picked.
fn held(sim: &Sim, action: ActionId, input: &Input, pick: Pick) -> u64 {
    let by = Taker::Action(action);
    let takes = |item| match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => allow::rule(&sim.content, &sim.world, by, *tag).may(item),
    };
    let stacks = sim.world.bank.stacks.iter();
    let own = stacks.filter(|(key, s)| !s.locked && key.is_plain() && takes(key.item));
    own.map(|(_, s)| s.count_of(pick)).sum()
}

/// Its part of the world, saved: by road id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoadsDto {
    /// How far each road begun is.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub laid: BTreeMap<String, Laid>,
}

impl SavePart for Roads {
    type Dto = RoadsDto;

    fn to_dto(&self, content: &Content) -> RoadsDto {
        let name = |road: &RoadId| content.roads.names.name(*road).to_owned();
        RoadsDto {
            laid: self.laid.iter().map(|(r, l)| (name(r), *l)).collect(),
        }
    }

    /// A road shorter than it was is done to its end.
    fn from_dto(dto: RoadsDto, load: &mut Loader<'_>) -> Roads {
        let mut roads = Roads::default();
        for (name, laid) in dto.laid {
            let Some(road) = load.road(&name) else {
                load.orphan(format!("road:{name}"), &laid);
                continue;
            };
            let def = load.content.roads.get(road);
            let stretches = laid.stretches.min(def.stretches());
            let part = match def.at(stretches) {
                Some(_) => laid.part.min(def.length - 1),
                None => 0,
            };
            roads.laid.insert(road, Laid { stretches, part });
        }
        roads
    }
}

/// Places the orphan road `id` of an earlier load back in `dto`; `false` when
/// it doesn't read.
pub(crate) fn adopt(dto: &mut RoadsDto, id: &str, text: &str) -> bool {
    ron::from_str(text).is_ok_and(|laid| {
        dto.laid.entry(id.to_owned()).or_insert(laid);
        true
    })
}
