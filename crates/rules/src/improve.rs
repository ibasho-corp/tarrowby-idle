//! Bringing things back to their best (`docs/architecture.md` §9.6,
//! `docs/design/quality.md` §6, ticket 0231).
//!
//! Use lowers a thing's quality slowly ([`gear::wear`](crate::gear)); it
//! remembers its best. Below its best an attempt **restores** it: one unit of
//! the profile's `restore` brings back up to `restore_by`, in `restore_time`,
//! whatever the skill. It never fails, and teaches as little as it brings back.
//!
//! While the character works or fights, what it uses is restored by itself
//! once it has lost `upkeep_from` ([`upkeep`]), never above its best. Raising
//! a thing past its best, step by step, is ticket 0220's.

use std::sync::Arc;

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::improve::ImproveDef;
use crate::event::{Event, Sink};
use crate::ids::{ActionId, InstanceId, ItemId, TagId};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::Bank;
use crate::units::{Chance, Pts, Ql, mul_div};
use crate::work::gain::{self, Gains};
use crate::work::plan::{Pace, Plan, attempt, of_stack, per_hour};
use crate::work::use_up;

/// What one attempt brings back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestorePlan {
    /// The quality the thing has after it.
    pub to: Ql,
}

/// The kind of material that brings `item` back to its best; `None` for a
/// thing no use wears.
#[must_use]
pub fn restores(content: &Content, item: ItemId) -> Option<TagId> {
    let (profile, _) = content.items.get(item).improve?;
    Some(content.improve.get(profile).restore)
}

/// The profile `def` works on `item` by; `None` if it doesn't. One with no
/// steps is only brought back to its best.
#[must_use]
pub fn profile<'a>(content: &'a Content, def: &ActionDef, item: ItemId) -> Option<&'a ImproveDef> {
    let (profile, skill) = content.items.get(item).improve?;
    (def.kind == ActionKind::Improve && skill == def.skill).then(|| content.improve.get(profile))
}

/// The action that upgrades `item`, or brings it back to its best.
#[must_use]
pub fn action_for(content: &Content, item: ItemId) -> Option<ActionId> {
    let mut actions = content.actions.iter();
    let found = actions.find(|(_, def)| profile(content, def, item).is_some());
    found.map(|(id, _)| id)
}

/// The attempt by `profile` that brings a thing of quality `ql` back towards
/// `best`, with the materials of `bank`: it can't fail, takes the same time
/// for everyone, and teaches by how much it brings back.
fn restoring(
    sim: &Sim,
    action: ActionId,
    profile: &ImproveDef,
    (ql, best): (Ql, Ql),
    bank: &Bank,
) -> Plan {
    let core = &sim.content.tuning.core;
    let by = core.restore_by.max(Ql(1));
    let to = ql.add_capped(by).min(best);
    let share = |p: Pts| {
        let by = mul_div(p.0.into(), to.sub_floor(ql).0.into(), by.0.into());
        Pts(u32::try_from(by).unwrap_or(u32::MAX))
    };
    let plan = attempt(sim, action, None, Pts::ZERO, Pace::Fixed(core.restore_time));
    let gain = share(plan.gain);
    let take = bank.pick_plainest(&sim.content, profile.restore, 1);
    Plan {
        chance: Chance::ONE,
        gain,
        pre_tool: (share(plan.pre_tool.0), Pts::ZERO),
        gain_per_hour: per_hour(Chance::ONE, gain, Pts::ZERO, plan.steps),
        missing: (take.is_none())
            .then_some(Refusal::NoneOf(profile.restore))
            .into_iter()
            .collect(),
        takes: take.map(|key| of_stack(bank, key, 1)).into_iter().collect(),
        restore: Some(RestorePlan { to }),
        ..plan
    }
}

/// Brings each of `ids`, just used, that has lost `upkeep_from` or more back
/// towards its best, by one unit of its material if the bank has one, unless
/// the player said no; says the steps it takes.
pub(crate) fn upkeep(
    sim: &mut Sim,
    ids: impl IntoIterator<Item = InstanceId>,
    sink: &mut dyn Sink,
) -> u32 {
    if sim.world.settings.no_upkeep {
        return 0;
    }
    let content = Arc::clone(&sim.content);
    let from = content.tuning.core.upkeep_from.max(Ql(1));
    let mut steps = 0u32;
    for id in ids {
        let held = sim.world.bank.instances.get(&id);
        let due = held.filter(|i| i.lost() >= from);
        let found = due.and_then(|i| Some((i, action_for(&content, i.item)?)));
        let Some((held, action)) = found else {
            continue;
        };
        let def = content.actions.get(action);
        let Some(profile) = profile(&content, def, held.item) else {
            continue;
        };
        let thing = (held.ql, held.best);
        let plan = restoring(sim, action, profile, thing, &sim.world.bank);
        if !plan.missing.is_empty() {
            continue;
        }
        let world = &mut sim.world;
        for take in &plan.takes {
            use_up(world, &take.from, take.count.into(), sink);
        }
        if let (Some(held), Some(restore)) = (world.bank.instances.get_mut(&id), plan.restore) {
            let from = std::mem::replace(&mut held.ql, restore.to);
            sink.push(Event::Restored {
                instance: id,
                item: held.item,
                from,
                ql: held.ql,
            });
        }
        let gains = Gains {
            skill: plan.gain,
            pre_tool: plan.pre_tool.0,
        };
        gain::award(&content, world, def.skill, None, gains, sink);
        steps = steps.saturating_add(plan.steps);
    }
    steps
}
