//! Treasure caskets, and the trails their maps start (tickets 0388, 0389).
//!
//! Gathering of the skill a casket is `from` may turn one up at each success,
//! at a chance of the attempt's length over `every`, so a faster spade finds as
//! many an hour: the best casket whose level the work asks for. They are kept
//! beside the bank, take no slot and wait to be opened ([`open`]).
//!
//! A casket may hold a piece of a map. It starts a trail: a few steps, each a
//! handful of successes at some gathering the player can do when the trail
//! starts, the last one of the casket's own skill. Only the step the trail
//! stands at counts, whatever else goes on; it waits for ever. At its end is a
//! better casket. One trail is followed at a time; other maps wait their turn.
//!
//! Everything draws from `rng.world`, and what lies in a casket from `rng.loot`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Need, Req};
use crate::content::kinds::loot::{LootDef, LootRow};
use crate::event::{Event, Sink};
use crate::gear;
use crate::hunt::camps::CampEvent;
use crate::ids::{ActionId, CasketId, SkillId};
use crate::loot;
use crate::luck::{pick_weighted, ppb_hit, span};
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Chance, Coins, Mult, Pts, Ql, Worth, mul_div};
use crate::veins::VeinEvent;

/// How many successes a step before the last asks for, least and most.
const WALK: (u64, u64) = (6, 12);
/// How many the last one does.
const DIG: (u64, u64) = (10, 20);

/// One step of a trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// The work.
    pub action: ActionId,
    /// How many successes it asks for.
    pub need: u32,
    /// How many are done.
    pub done: u32,
}

/// A trail being followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trail {
    /// The casket its map was in.
    pub of: CasketId,
    /// Its steps, in order (1 or more; the first not done is the one to do).
    pub steps: Vec<Step>,
}

impl Trail {
    /// The place of the step to do now.
    #[must_use]
    pub fn at(&self) -> Option<usize> {
        self.steps.iter().position(|s| s.done < s.need)
    }
}

/// The caskets held, the maps waiting and the trail followed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caskets {
    /// Caskets to open.
    pub held: BTreeMap<CasketId, u32>,
    /// Maps waiting for the trail to end.
    pub maps: BTreeMap<CasketId, u32>,
    /// The trail followed.
    pub trail: Option<Trail>,
    /// Caskets ever opened.
    pub opened: u32,
}

/// The level `def` asks for in its own skill.
fn level_of(def: &ActionDef) -> Pts {
    let own = def.requires.iter().filter_map(|req| match req {
        Req::Skill(skill, level) if *skill == def.skill => Some(*level),
        _ => None,
    });
    own.max().unwrap_or(Pts::ZERO)
}

/// The casket that work of `def` turns up, if it does.
#[must_use]
pub fn from_work(content: &Content, def: &ActionDef) -> Option<CasketId> {
    if def.kind != ActionKind::Gather {
        return None;
    }
    let level = level_of(def);
    let all = content.caskets.iter().filter_map(|(id, casket)| {
        let (skill, from) = casket.from?;
        (skill == def.skill && from <= level).then_some((from, id))
    });
    all.max().map(|(_, id)| id)
}

/// The chance a success of `length` steps turns up `casket`.
#[must_use]
pub fn chance(content: &Content, casket: CasketId, length: u32) -> Chance {
    let every = content.caskets.get(casket).every;
    let one = u64::from(Chance::ONE.0);
    let chance = mul_div(one, length.into(), every).min(one);
    Chance(u32::try_from(chance).unwrap_or(Chance::ONE.0))
}

/// An attempt of `action`, `length` steps long, was a success: it may turn up a
/// casket, and may be a part of the trail's step.
pub(crate) fn worked(sim: &mut Sim, action: ActionId, length: u32, sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    if content.caskets.is_empty() {
        return;
    }
    let def = content.actions.get(action);
    if let Some(casket) = from_work(&content, def) {
        let draw = sim.world.rng.world.next_u32();
        if ppb_hit(draw, chance(&content, casket, length)) {
            hold(&mut sim.world, casket, false, sink);
        }
        // A map that found nothing to do, or lost its trail, tries again.
        let caskets = &mut sim.world.veins.caskets;
        if caskets.trail.is_none()
            && let Some((&next, _)) = caskets.maps.first_key_value()
        {
            take_one(&mut caskets.maps, next);
            begin(sim, next, sink);
        }
    }
    follow(sim, action, sink);
}

/// One more `casket` to open.
pub(crate) fn hold(world: &mut World, casket: CasketId, trail: bool, sink: &mut dyn Sink) {
    let held = world.veins.caskets.held.entry(casket).or_default();
    *held = held.saturating_add(1);
    sink.push(Event::Vein(VeinEvent::Casket { casket, trail }));
}

/// One success of `action` for the trail: its step counts it, and the last
/// step's last one ends it.
fn follow(sim: &mut Sim, action: ActionId, sink: &mut dyn Sink) {
    let Some(trail) = &mut sim.world.veins.caskets.trail else {
        return;
    };
    let Some(at) = trail.at().filter(|&at| trail.steps[at].action == action) else {
        return;
    };
    let step = &mut trail.steps[at];
    step.done += 1;
    if step.done < step.need {
        return;
    }
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let (done, of) = (count(at + 1), count(trail.steps.len()));
    let casket = trail.of;
    sink.push(Event::Vein(VeinEvent::Step { done, of }));
    if done < of {
        return;
    }
    let caskets = &mut sim.world.veins.caskets;
    caskets.trail = None;
    // The next map that waits, the plainest casket's first.
    let next = caskets.maps.first_key_value().map(|(id, _)| *id);
    if let Some(next) = next {
        take_one(&mut caskets.maps, next);
    }
    records::followed(&mut sim.world, casket);
    if let Some(ends) = sim.content.caskets.get(casket).ends {
        hold(&mut sim.world, ends, true, sink);
    }
    if let Some(next) = next {
        begin(sim, next, sink);
    }
}

/// Takes one `id` out of `from`, if it holds any.
fn take_one(from: &mut BTreeMap<CasketId, u32>, id: CasketId) -> bool {
    let Some(n) = from.get_mut(&id) else {
        return false;
    };
    *n -= 1;
    if *n == 0 {
        from.remove(&id);
    }
    true
}

/// The gathering a step can ask for: what the player can do now, with a tool
/// it needs in hand, of `skill` only or of every other.
fn open_to(sim: &Sim, skill: SkillId, own: bool) -> Vec<ActionId> {
    let content = &sim.content;
    let can = |id: ActionId, def: &ActionDef| {
        let tool = def.tool.as_ref().filter(|t| t.need == Need::Required);
        let armed = tool.is_none_or(|t| {
            gear::best_tool(content, &sim.world, &sim.world.bank, (t.kind, None)).is_some()
        });
        def.kind == ActionKind::Gather
            && (def.skill == skill) == own
            // What uses something up, or comes and goes, is no place to be sent to.
            && def.inputs.is_empty()
            && def.vein.is_none()
            // Nor is another trail, whose tries are long.
            && def.trail.is_none()
            && def.station.is_none()
            && armed
            && sim.unlocked(id)
    };
    let all = content.actions.iter().filter(|(id, def)| can(*id, def));
    all.map(|(id, _)| id).collect()
}

/// Starts the trail of the map in `casket`.
fn begin(sim: &mut Sim, casket: CasketId, sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    let def = content.caskets.get(casket);
    // One that no work turns up digs where the others do.
    let own = |c: &crate::content::kinds::casket::CasketDef| c.from.map(|(s, _)| s);
    let Some(skill) = own(def).or_else(|| content.caskets.iter().find_map(|(_, c)| own(c))) else {
        return;
    };
    let mut walk = open_to(sim, skill, false);
    let last = open_to(sim, skill, true);
    let rng = &mut sim.world.rng.world;
    let mut pick = |from: &[ActionId], count: (u64, u64)| {
        let weights = vec![1; from.len()];
        let (which, need) = (rng.next_u32(), rng.next_u32());
        let action = from[pick_weighted(which, &weights)?];
        let need = u32::try_from(span(need, count.0, count.1)).unwrap_or(1);
        Some(Step {
            action,
            need,
            done: 0,
        })
    };
    let one = pick(&[ActionId(0)], (def.steps.0.into(), def.steps.1.into()));
    let count = one.map_or(1, |s| s.need);
    let mut steps = Vec::new();
    for _ in 1..count {
        let Some(step) = pick(&walk, WALK) else {
            break;
        };
        // Another trade next time, while there is one.
        let trade = content.actions.get(step.action).skill;
        let others = |a: &ActionId| content.actions.get(*a).skill != trade;
        if walk.iter().any(others) {
            walk.retain(others);
        } else {
            walk.retain(|a| *a != step.action);
        }
        steps.push(step);
    }
    steps.extend(pick(&last, DIG));
    if steps.is_empty() {
        // Nothing the player can do yet: the map waits.
        let maps = &mut sim.world.veins.caskets.maps;
        *maps.entry(casket).or_default() += 1;
        return;
    }
    sim.world.veins.caskets.trail = Some(Trail { of: casket, steps });
    sink.push(Event::Vein(VeinEvent::Map { casket, now: true }));
}

/// The whole copper in a casket that holds from `least` to `most`, by raw draw `x`: the
/// part of a copper over it is one more as often as it is large, so small caskets
/// hold one now and then and none loses anything over many.
#[must_use]
pub fn money(x: u32, (least, most): (Worth, Worth)) -> Coins {
    let one = Worth::SCALE;
    // Of each hundredth in the range a copper's worth of places: the draw says both.
    let at = span(x, least.0 * one, most.0 * one + (one - 1));
    let (worth, more) = (at / one, at % one);
    Coins(worth / one + u64::from(more < worth % one))
}

/// Opens one `casket`: its money, what lies in it and maybe a map.
///
/// # Errors
///
/// `Unknown` for one the player hasn't; `BankFull` with no room for the most
/// that can lie in it: nothing of it is ever lost.
pub(crate) fn open(sim: &mut Sim, casket: CasketId, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = std::sync::Arc::clone(&sim.content);
    can_open(sim, casket)?;
    let caskets = &mut sim.world.veins.caskets;
    take_one(&mut caskets.held, casket);
    caskets.opened = caskets.opened.saturating_add(1);
    records::opened(&mut sim.world, casket);
    let def = content.caskets.get(casket);
    let world = &mut sim.world;
    let (coins, map) = (world.rng.world.next_u32(), world.rng.world.next_u32());
    let coins = money(coins, def.coins).0;
    world.coins = Coins(world.coins.0.saturating_add(coins));
    if coins > 0 {
        sink.push(Event::Coins {
            delta: i64::try_from(coins).unwrap_or(i64::MAX),
        });
    }
    // A row with no quality of its own is of a middling one.
    let ql = Ql(50 * Ql::SCALE);
    loot::roll(&content, world, def.loot, (Mult::ONE, ql), sink);
    if let Some((chance, table)) = def.only
        && ppb_hit(world.rng.world.next_u32(), chance)
    {
        let drops = loot::rolled(&content, world, table, Mult::ONE, (ql, ql));
        let prizes: Vec<_> = drops.iter().map(|drop| drop.item).collect();
        loot::bring(&content, world, drops, false, sink);
        for item in prizes {
            sink.push(Event::Camp(CampEvent::Prize { item }));
        }
    }
    if ppb_hit(map, def.map) {
        let caskets = &mut sim.world.veins.caskets;
        if caskets.trail.is_some() {
            *caskets.maps.entry(casket).or_default() += 1;
            sink.push(Event::Vein(VeinEvent::Map { casket, now: false }));
        } else {
            begin(sim, casket, sink);
        }
    }
    Ok(())
}

/// Whether the player can open one `casket` now.
///
/// # Errors
///
/// As [`open`].
pub fn can_open(sim: &Sim, casket: CasketId) -> Result<(), Refusal> {
    if !sim.world.veins.caskets.held.contains_key(&casket) {
        return Err(Refusal::Unknown);
    }
    let def = sim.content.caskets.get(casket);
    let table = sim.content.loot.get(def.loot);
    let single = |r: &LootRow| {
        if sim.content.items.get(r.item).stack {
            1
        } else {
            u64::from(r.count.1)
        }
    };
    let most = |table: &LootDef| {
        let always: u64 = table.always.iter().map(single).sum();
        let each = table.entries.iter().map(single).max().unwrap_or(0);
        always + each * u64::from(table.rolls)
    };
    let only = def
        .only
        .map_or(0, |(_, only)| most(sim.content.loot.get(only)));
    let most = most(table) + only;
    if u64::from(sim.world.bank.free(&sim.content)) < most {
        return Err(Refusal::BankFull);
    }
    Ok(())
}

/// Two of each casket that work turns up, and the trail of the plainest one's map,
/// its first step done.
#[cfg(feature = "cheats")]
pub(crate) fn cheat(sim: &mut Sim, sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    let mut found = content
        .caskets
        .iter()
        .filter_map(|(id, c)| Some((c.from?.1, id)))
        .collect::<Vec<_>>();
    found.sort_unstable();
    for &(_, id) in &found {
        sim.world.veins.caskets.held.insert(id, 2);
    }
    if let Some(&(_, first)) = found.first() {
        begin(sim, first, sink);
    }
    if let Some(step) = sim
        .world
        .veins
        .caskets
        .trail
        .as_mut()
        .and_then(|t| t.steps.first_mut())
    {
        step.done = step.need;
    }
}

/// A step, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepDto {
    /// The action's id.
    pub action: String,
    /// How many successes it asks for.
    pub need: u32,
    /// How many are done.
    pub done: u32,
}

/// The caskets, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CasketsDto {
    /// Caskets to open, by id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, u32>,
    /// Maps waiting, by the id of their casket.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub maps: BTreeMap<String, u32>,
    /// The casket whose trail is followed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trail: String,
    /// The trail's steps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<StepDto>,
    /// Caskets ever opened.
    pub opened: u32,
}

impl CasketsDto {
    /// Whether nothing of it is there.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == CasketsDto::default()
    }
}

impl SavePart for Caskets {
    type Dto = CasketsDto;

    fn to_dto(&self, content: &Content) -> CasketsDto {
        let name = |id: CasketId| content.caskets.names.name(id).to_owned();
        let rows =
            |of: &BTreeMap<CasketId, u32>| of.iter().map(|(id, n)| (name(*id), *n)).collect();
        let steps = self.trail.iter().flat_map(|t| &t.steps);
        CasketsDto {
            held: rows(&self.held),
            maps: rows(&self.maps),
            trail: self.trail.as_ref().map_or_default(|t| name(t.of)),
            steps: steps
                .map(|s| StepDto {
                    action: content.actions.names.name(s.action).to_owned(),
                    need: s.need,
                    done: s.done,
                })
                .collect(),
            opened: self.opened,
        }
    }

    fn from_dto(dto: CasketsDto, load: &mut Loader<'_>) -> Caskets {
        let mut out = Caskets {
            opened: dto.opened,
            ..Caskets::default()
        };
        let names = &load.content.caskets.names;
        for (kind, from, to) in [
            ("casket", dto.held, &mut out.held),
            ("map", dto.maps, &mut out.maps),
        ] {
            for (name, n) in from.into_iter().filter(|(_, n)| *n > 0) {
                match names.get(&name) {
                    Some(id) => {
                        to.insert(id, n);
                    }
                    None => load.orphan(format!("{kind}:{name}"), &n),
                }
            }
        }
        if dto.trail.is_empty() {
            return out;
        }
        let Some(of) = names.get(&dto.trail) else {
            load.orphan(format!("trail:{}", dto.trail), &1u32);
            return out;
        };
        // A step whose work is gone is behind the player.
        let steps = dto.steps.iter().filter_map(|s| {
            let need = s.need.max(1);
            Some(Step {
                action: load.action(&s.action)?,
                need,
                done: s.done.min(need),
            })
        });
        let trail = Trail {
            of,
            steps: steps.collect(),
        };
        if trail.at().is_some() {
            out.trail = Some(trail);
        } else {
            // Nothing of it is left to do: its map is there to follow again.
            *out.maps.entry(of).or_default() += 1;
        }
        out
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut CasketsDto, kind: &str, id: &str, text: &str) -> bool {
    let into = match kind {
        "casket" => &mut dto.held,
        "map" | "trail" => &mut dto.maps,
        _ => return false,
    };
    ron::from_str::<u32>(text).is_ok_and(|n| {
        let held = into.entry(id.to_owned()).or_default();
        *held = held.saturating_add(n);
        true
    })
}
