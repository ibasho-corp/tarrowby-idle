//! Trails (ticket 0784): what Tracking follows.
//!
//! A trail is an action with a `trail`: how many signs it has, and what lies at
//! its end. Each try that succeeds finds one sign. The last one ends the trail at
//! its animal, which leaves a stack for certain, of the quality that try made: of
//! ordinary hides, or one prime hide (ticket 0790). Nothing is fought there. Then
//! the trail begins again with no sign, and the work goes on.
//!
//! ```text
//! signs a trail   the action's `trail`
//! time a trail    signs x the time of a try / its chance
//! ```
//!
//! The signs found stay when the player leaves a trail. A try draws nothing more
//! for it, so luck, away time and however time is split change nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::autosell;
use crate::content::Content;
use crate::event::{Event, Sink};
use crate::hold;
use crate::ids::{ActionId, ItemId};
use crate::improve;
use crate::rarity::sure;
use crate::records;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{Lot, Rarity, StackKey, World};
use crate::units::{Chance, Pts, Ql};
use crate::work::plan::Plan;

/// This system's part of the world. Left out of the hash and the save while
/// it is the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trails {
    /// The signs found of each trail begun, by its action.
    pub signs: BTreeMap<ActionId, u32>,
    /// How many times each was followed to its end.
    pub found: BTreeMap<ActionId, u32>,
}

/// What happened on a trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TrailEvent {
    /// The last sign was found, and the animal with it.
    Over {
        /// The trail.
        action: ActionId,
        /// What came of it (its `Got` came before).
        item: ItemId,
        /// Its quality.
        ql: Ql,
    },
}

/// The signs found on the trail `action`, and how many it has; none for what is
/// no trail.
#[must_use]
pub fn signs(content: &Content, world: &World, action: ActionId) -> Option<(u32, u32)> {
    let (of, ..) = content.actions.get(action).trail?;
    let found = world.trails.signs.get(&action).copied().unwrap_or(0);
    // A trail may have got shorter since.
    Some((found.min(of - 1), of))
}

/// How many times the trail `action` was followed to its end.
#[must_use]
pub fn found(world: &World, action: ActionId) -> u32 {
    world.trails.found.get(&action).copied().unwrap_or(0)
}

/// About how many steps the signs left of `plan`'s trail take, with what each try teaches,
/// drawing nothing. The tries are counted in lumps, each at the odds it begins with: of
/// what raises the skill by a point, and of an eighth of the tries at most. What is no
/// trail takes none.
#[must_use]
pub fn forecast(sim: &Sim, plan: &Plan) -> u64 {
    let Some((had, of)) = signs(&sim.content, &sim.world, plan.action) else {
        return 0;
    };
    let one = u64::from(Chance::ONE.0);
    let tries = |left: u32, chance: Chance| {
        let all = (u64::from(left) * one).div_ceil(chance.0.max(1).into());
        u32::try_from(all).unwrap_or(u32::MAX)
    };
    let (mut ahead, mut plan) = (sim.clone(), plan.clone());
    let (mut left, mut hit, mut steps) = (of - had, 0, 0u64);
    let most = tries(left, plan.chance).div_ceil(8);
    loop {
        let need = tries(left, plan.chance);
        let point = Pts::SCALE.div_ceil(plan.gain.0.max(1));
        let n = need.min(most).min(point);
        steps = steps.saturating_add(u64::from(n) * u64::from(plan.steps));
        left = left.saturating_sub(improve::learns(&mut ahead, &mut hit, &plan, n));
        if n == need || left == 0 {
            return steps;
        }
        match ahead.plan(plan.action, None) {
            Ok(next) => plan = next,
            Err(_) => return steps,
        }
    }
}

/// A try of `action` succeeded, at quality `ql`: on a trail, one sign more. What lies at
/// the end is sold, banked or held as what other gathering brings; a sure material is never
/// sold.
pub(crate) fn sign(sim: &mut Sim, (action, ql): (ActionId, Ql), sink: &mut dyn Sink) {
    let content = &*Arc::clone(&sim.content);
    let Some((_, item, count)) = content.actions.get(action).trail else {
        return;
    };
    let world = &mut sim.world;
    let Some((had, of)) = signs(content, world, action) else {
        return;
    };
    if had + 1 < of {
        world.trails.signs.insert(action, had + 1);
        return;
    }
    world.trails.signs.remove(&action);
    let n = world.trails.found.entry(action).or_default();
    *n = n.saturating_add(1);
    let (kind, n) = ((item, Rarity::Common), u64::from(count));
    if !sure::is_sure(content, item) && autosell::sells(content, world, action, kind, ql) {
        world.stats.got = world.stats.got.saturating_add(n);
        records::got(world, item, n, ql);
        let key = StackKey::common(item);
        sink.push(Event::Got { key, count: n, ql });
        autosell::units(sim, action, kind, vec![Lot::of(n, ql)], sink);
    } else {
        hold::bring_in(content, world, (item, ql), n, sink);
    }
    sink.push(Event::Trail(TrailEvent::Over { action, item, ql }));
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrailsDto {
    /// The signs found, by the id of the trail's action.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub signs: BTreeMap<String, u32>,
    /// The times each was followed to its end, by the same ids.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub found: BTreeMap<String, u32>,
}

impl SavePart for Trails {
    type Dto = TrailsDto;

    fn to_dto(&self, content: &Content) -> TrailsDto {
        let named = |all: &BTreeMap<ActionId, u32>| {
            let name = |a: ActionId| content.actions.names.name(a).to_owned();
            all.iter().map(|(a, n)| (name(*a), *n)).collect()
        };
        TrailsDto {
            signs: named(&self.signs),
            found: named(&self.found),
        }
    }

    fn from_dto(dto: TrailsDto, load: &mut Loader<'_>) -> Trails {
        let mut known = |kind: &str, all: BTreeMap<String, u32>| {
            let mut out = BTreeMap::new();
            for (name, n) in all {
                let action = load.action(&name);
                let is_trail = |a: &ActionId| load.content.actions.get(*a).trail.is_some();
                match action.filter(is_trail) {
                    Some(action) => {
                        out.insert(action, n);
                    }
                    None => load.orphan(format!("{kind}:{name}"), &n),
                }
            }
            out
        };
        Trails {
            signs: known("trail_signs", dto.signs),
            found: known("trail_found", dto.found),
        }
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read.
pub(crate) fn adopt(dto: &mut TrailsDto, kind: &str, id: &str, text: &str) -> bool {
    let all = match kind {
        "trail_signs" => &mut dto.signs,
        "trail_found" => &mut dto.found,
        _ => return false,
    };
    ron::from_str(text).is_ok_and(|n| {
        all.entry(id.to_owned()).or_insert(n);
        true
    })
}
