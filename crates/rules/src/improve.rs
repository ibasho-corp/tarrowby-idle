//! Upgrading things (`docs/architecture.md` §9.6, `docs/design/quality.md`
//! §5 and §6, tickets 0220 and 0231).
//!
//! Use lowers a thing's quality slowly ([`gear::wear`]); it remembers its
//! best. Below its best an attempt **restores** it: one unit of the profile's
//! `restore` brings back up to `restore_by`, in `restore_time`, whatever the
//! skill. It never fails, and teaches as little as it brings back.
//!
//! From its best on, the profile gives the steps of one **pass** over it,
//! always in the same order. Each step is an attempt: with a tool, or with
//! one unit of a material, used up whether it works or not. A step that
//! works sets its part aside on the thing; the thing's quality rises once,
//! at the end of the pass. A miss only loses its part and the bonus of a
//! clean pass.
//!
//! ```text
//! base   = Parts::pre_tool()                 the skill, with no tool's help
//! limit  = upgrade_limit(base)
//! chance = chance_of(eff - upgrade_difficulty(Q) - the thing's material)     + the meal
//! part   = upgrade_gain(Q) x upgrade_room(limit - Q) x upgrade_help(q - Q) / steps
//! end    : Q = min(limit, Q + parts (x clean_bonus with no miss)), never below Q
//! ```
//!
//! `Q` is the thing's quality, `q` the tool's (with what its tier and its metal add) or the
//! material's average.
//!
//! While the character works or fights, what it uses is restored by itself
//! once it has lost `upkeep_from` ([`upkeep`]), never above its best.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::allow::{self, Rule, Taker};
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::content::kinds::improve::{ImproveDef, ImproveStepDef};
use crate::content::kinds::tuning::CoreTuning;
use crate::event::{Event, Sink, StopReason};
use crate::gear;
use crate::ids::{ActionId, InstanceId, ItemId, TagId};
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, ImproveStep, Instance, Pass, Pick, Until, Work, World};
use crate::units::{Chance, Mult, Pts, Ql, apply_mults, mul_div};
use crate::work::check::{self, Parts};
use crate::work::gain::{self, Gains, Lesson};
use crate::work::plan::{Pace, Plan, Source, Take, an_hour, attempt, of_stack};
use crate::work::{familiarity, use_up};

/// The text key of an upgrade refused for a thing the action doesn't work on, or
/// can raise no further than its best.
pub const REFUSED_NOT_UPGRADABLE: &str = "refused.not_upgradable";
/// The text key of an upgrade refused at the limit of the skill.
pub const REFUSED_AT_LIMIT: &str = "refused.at_limit";
/// The text key of an upgrade that stopped at the limit of the skill.
pub const STOPPED_AT_LIMIT: &str = "stopped.at_limit";

/// The tool quality a step with none takes its time as.
const EVEN: Ql = Ql(50 * Ql::SCALE);
/// The most passes a forecast plays.
const MOST_PASSES: u32 = 600;

/// The step of a pass an attempt is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpgradePlan {
    /// Its place in the pass, from 0.
    pub at: u8,
    /// How many a pass has.
    pub of: u8,
    /// What it uses.
    pub uses: ImproveStep,
    /// The highest quality the character's skill allows.
    pub limit: Ql,
    /// The quality it sets aside if it works.
    pub part: Ql,
}

/// What one attempt brings back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestorePlan {
    /// The quality the thing has after it.
    pub to: Ql,
}

/// What an upgrade would come to, at the present skill.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Forecast {
    /// The attempts that bring it back to its best first.
    pub restores: u32,
    /// The passes after that, the one under way counted.
    pub passes: u32,
    /// The time, in steps.
    pub steps: u64,
    /// The units of each kind of material it uses up.
    pub uses: Vec<(TagId, u64)>,
    /// The material that runs out first and stops it.
    pub runs_out: Option<TagId>,
    /// The quality it gets to.
    pub reaches: Ql,
}

impl Forecast {
    /// Counts one more unit of `tag` used.
    fn count(&mut self, tag: TagId) {
        match self.uses.iter_mut().find(|(t, _)| *t == tag) {
            Some((_, n)) => *n += 1,
            None => self.uses.push((tag, 1)),
        }
    }
}

/// Takes a unit of `take` from `bank`, a forecast's copy.
fn take_from(bank: &mut Bank, take: &Take) {
    if let Source::Stack(key) = take.from {
        bank.take_as(key, 1, take.way);
    }
}

/// Whether `work` only brings its thing back towards its best.
#[must_use]
pub fn catches_up(world: &World, work: &Work) -> bool {
    let held = work.target.and_then(|t| world.bank.instances.get(&t));
    matches!((held, work.until), (Some(i), Until::QlAtLeast(ql)) if i.ql < ql && ql <= i.best)
}

/// Why an upgrade stops at the limit of the skill.
pub(crate) const fn at_limit() -> StopReason {
    StopReason::Rule(Cow::Borrowed(STOPPED_AT_LIMIT))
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

/// Whether `item` can be made better than its best by `action` as things
/// are: its craft has steps for it, and what `action` asks for is met.
#[must_use]
pub fn raises(sim: &Sim, action: ActionId, item: ItemId) -> bool {
    let def = sim.content.actions.get(action);
    let profile = profile(&sim.content, def, item);
    profile.is_some_and(|p| !p.steps.is_empty()) && sim.barred(def).is_empty()
}

/// Whether upgrading by `action` takes any of `tag`.
#[must_use]
pub fn takes(content: &Content, action: ActionId, tag: TagId) -> bool {
    materials(content, action).contains(&tag)
}

/// The kinds of material the steps of upgrading by `action` use.
#[must_use]
pub fn materials(content: &Content, action: ActionId) -> BTreeSet<TagId> {
    let def = content.actions.get(action);
    let items = content.items.names.ids();
    let steps = items.filter_map(|item| Some(&profile(content, def, item)?.steps));
    let uses = steps.flatten().filter_map(|step| match step.uses {
        ImproveStep::Material(tag) => Some(tag),
        ImproveStep::Tool(_) => None,
    });
    uses.collect()
}

/// The same, with what brings the things it works on back to their best.
#[must_use]
pub fn every_material(content: &Content, action: ActionId) -> BTreeSet<TagId> {
    let def = content.actions.get(action);
    let items = content.items.names.ids();
    let restores = items.filter_map(|item| Some(profile(content, def, item)?.restore));
    let mut all: BTreeSet<TagId> = restores.collect();
    all.append(&mut materials(content, action));
    all
}

/// What `action` may use of `tag`.
fn may_use(sim: &Sim, action: ActionId, tag: TagId) -> Rule<'_> {
    allow::rule(&sim.content, &sim.world, Taker::Action(action), tag)
}

/// The highest quality the character can upgrade a thing to by `action`:
/// its skill's say alone, no tool's.
#[must_use]
pub fn limit(content: &Content, world: &World, action: ActionId) -> Ql {
    let core = &content.tuning.core;
    let fam = familiarity::level(core, familiarity::completions(world, action));
    let parts = Parts::of(content, world, content.actions.get(action), None, fam);
    limit_of(core, &parts)
}

fn limit_of(core: &CoreTuning, parts: &Parts) -> Ql {
    core.upgrade_limit.at(i64::from(parts.pre_tool().0))
}

/// The quality one good step of a pass of `of` sets aside for a thing of
/// quality `ql` under `limit`, done with a tool or a material of quality
/// `with`: one floor.
#[must_use]
pub fn part(core: &CoreTuning, ql: Ql, limit: Ql, with: Ql, of: u8) -> Ql {
    let over = |a: Ql| i64::from(a.0) - i64::from(ql.0);
    let mults = [
        core.upgrade_room.at(over(limit)),
        core.upgrade_help.at(over(with)),
    ];
    let whole = apply_mults(u64::from(core.upgrade_gain.at(i64::from(ql.0)).0), &mults);
    Ql(u32::try_from(whole / u64::from(of.max(1))).unwrap_or(u32::MAX))
}

/// The quality a thing of quality `ql` has after a pass that set `gained`
/// aside, `clean` or not.
#[must_use]
pub fn finished(core: &CoreTuning, ql: Ql, limit: Ql, gained: Ql, clean: bool) -> Ql {
    let bonus = if clean { core.clean_bonus } else { Mult::ONE };
    let gained = Ql(u32::try_from(bonus.apply(u64::from(gained.0))).unwrap_or(u32::MAX));
    ql.add_capped(gained).min(limit).max(ql)
}

/// The plan of one attempt of `def` over `target`, for work that goes on
/// `until` then: it is brought back to its best, whatever the skill, then
/// upgraded.
pub(crate) fn plan(
    sim: &Sim,
    action: ActionId,
    def: &ActionDef,
    target: Option<InstanceId>,
    until: Until,
) -> Plan {
    let refused = |why| Plan {
        missing: vec![why],
        ..attempt(sim, action, None, def.difficulty, Pace::Tool(EVEN))
    };
    let bank = &sim.world.bank;
    let held = target.and_then(|t| bank.instances.get(&t));
    let Some(held) = held else {
        return barred(sim, def, refused(Refusal::NoTarget));
    };
    let Some(profile) = profile(&sim.content, def, held.item) else {
        return barred(sim, def, refused(Refusal::Rule(REFUSED_NOT_UPGRADABLE)));
    };
    let thing = (held.ql, held.best);
    if held.ql < held.best {
        let plan = restoring(sim, action, profile, thing, bank);
        if plan.missing.is_empty() || !goes_on(sim, profile, thing, until) {
            return plan;
        }
    }
    if profile.steps.is_empty() {
        return refused(Refusal::Rule(REFUSED_NOT_UPGRADABLE));
    }
    let thing = (held.item, held.ql);
    let mut plan = step(sim, action, profile, thing, held.pass.at, bank);
    if plan.upgrade.is_some_and(|u| held.ql >= u.limit) {
        plan.missing.insert(0, Refusal::Rule(REFUSED_AT_LIMIT));
    }
    barred(sim, def, plan)
}

/// Whether a thing of quality `ql` that was at `best` is upgraded from where
/// it is when there is nothing to bring it back with: a file that files
/// itself wears a hair, and that stops no work. Work `until` its best or less
/// never upgrades it.
fn goes_on(sim: &Sim, profile: &ImproveDef, (ql, best): (Ql, Ql), until: Until) -> bool {
    let little = best.sub_floor(ql) < sim.content.tuning.core.upkeep_from;
    let past = !matches!(until, Until::QlAtLeast(goal) if goal <= best);
    little && past && !profile.steps.is_empty()
}

/// Whether work on the worn `held` `until` then upgrades it from where it is:
/// it has lost little, and there is nothing to bring it back with.
#[must_use]
pub fn skips_restoring(sim: &Sim, held: &Instance, until: Until) -> bool {
    let Some((profile, _)) = sim.content.items.get(held.item).improve else {
        return false;
    };
    let profile = sim.content.improve.get(profile);
    let bank = &sim.world.bank;
    let none = || {
        action_for(&sim.content, held.item).is_none_or(|action| {
            let rule = may_use(sim, action, profile.restore);
            bank.pick_plainest(&sim.content, &rule, 1).is_none()
        })
    };
    held.ql < held.best && goes_on(sim, profile, (held.ql, held.best), until) && none()
}

/// `plan` with what `def` asks for and lacks first of what is missing.
fn barred(sim: &Sim, def: &ActionDef, mut plan: Plan) -> Plan {
    let mut missing = sim.barred(def);
    missing.append(&mut plan.missing);
    Plan { missing, ..plan }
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
    let rule = may_use(sim, action, profile.restore);
    let take = bank.pick_plainest(&sim.content, &rule, 1);
    Plan {
        chance: Chance::ONE,
        gain,
        pre_tool: (share(plan.pre_tool.0), Pts::ZERO),
        gain_per_hour: an_hour(
            sim,
            sim.content.actions.get(action).skill,
            Chance::ONE,
            (gain, Pts::ZERO),
            plan.steps,
        ),
        missing: (take.is_none())
            .then(|| rule.lacking(bank, Pick::Best))
            .into_iter()
            .collect(),
        takes: take
            .map(|key| of_stack(bank, key, 1, Pick::Worst))
            .into_iter()
            .collect(),
        restore: Some(RestorePlan { to }),
        ..plan
    }
}

/// One attempt of each step of a pass of `action` over `target`, in order,
/// as each would go once it is at its best; empty for a thing it can't raise.
#[must_use]
pub fn steps(sim: &Sim, action: ActionId, target: InstanceId) -> Vec<Plan> {
    let bank = &sim.world.bank;
    let held = bank.instances.get(&target);
    let found = held.and_then(|held| {
        let def = sim.content.actions.get(action);
        Some((held, profile(&sim.content, def, held.item)?))
    });
    let Some((held, profile)) = found else {
        return Vec::new();
    };
    let thing = (held.item, held.best);
    let barred = sim.barred(sim.content.actions.get(action));
    let all = (0u8..).zip(&profile.steps);
    let all = all.map(|(at, _)| step(sim, action, profile, thing, at, bank));
    all.map(|plan| Plan {
        missing: barred.iter().cloned().chain(plan.missing).collect(),
        ..plan
    })
    .collect()
}

/// The step `at` of a pass by `profile` over an `item` of quality `ql`,
/// with the tools and materials of `bank`.
fn step(
    sim: &Sim,
    action: ActionId,
    profile: &ImproveDef,
    (item, ql): (ItemId, Ql),
    at: u8,
    bank: &Bank,
) -> Plan {
    let content = &*sim.content;
    let core = &content.tuning.core;
    let last = profile.steps.len().saturating_sub(1);
    let ImproveStepDef { uses, .. } = &profile.steps[usize::from(at).min(last)];
    let (hand, take, missing) = match *uses {
        ImproveStep::Tool(kind) => {
            let own = (kind, gear::Work::At(action));
            let hand = gear::best_tool(content, &sim.world, bank, own);
            let hand = hand.map(|(id, ql)| check::in_hand(content, bank, id, ql));
            (hand, None, Refusal::NoTool(kind))
        }
        ImproveStep::Material(tag) => {
            let pin = sim.world.settings.pin(action, tag);
            let pick = sim.world.settings.pick(action);
            let rule = may_use(sim, action, tag);
            let pin = pin.filter(|key| rule.may(key.item));
            let found = bank.pick_tag_as(&rule, (1, None), pin, pick);
            let take = found.map(|(key, way)| of_stack(bank, key, 1, way));
            let lacking = match take {
                Some(_) => Refusal::NoneOf(tag),
                None => rule.lacking(bank, pick),
            };
            (None, take, lacking)
        }
    };
    let with = hand.map(|t| {
        let held = bank.instances.get(&t.instance);
        t.ql.add_capped(held.map_or(Ql::ZERO, |held| gear::more_ql(content, held)))
    });
    let with = with.or(take.as_ref().map(|t| t.ql));
    let material = content.items.get(item).material;
    let material = material.map_or(Pts::ZERO, |m| content.materials.get(m).improve_difficulty);
    let difficulty = core.upgrade_difficulty.at(i64::from(ql.0));
    let difficulty = Pts(difficulty.0.saturating_add(material.0));
    let pace = Pace::Tool(hand.map_or(EVEN, |t| t.ql));
    let plan = attempt(sim, action, hand, difficulty, pace);
    let limit = limit_of(core, &plan.parts);
    let of = u8::try_from(profile.steps.len()).unwrap_or(u8::MAX);
    Plan {
        upgrade: Some(UpgradePlan {
            at,
            of,
            uses: *uses,
            limit,
            part: part(core, ql, limit, with.unwrap_or(Ql::ZERO), of),
        }),
        missing: with.is_none().then_some(missing).into_iter().collect(),
        takes: take.into_iter().collect(),
        ..plan
    }
}

/// What an attempt planned as `plan` does to its thing, `success` or not;
/// says why the work stops, if it does. The work is on `target` `until`
/// then.
pub(crate) fn apply(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    (target, until): (Option<InstanceId>, Until),
    success: bool,
    sink: &mut dyn Sink,
) -> Option<StopReason> {
    let core = &content.tuning.core;
    let instance = target?;
    let held = world.bank.instances.get_mut(&instance)?;
    if let Some(restore) = plan.restore {
        let from = std::mem::replace(&mut held.ql, restore.to);
        sink.push(Event::Restored {
            instance,
            item: held.item,
            from,
            ql: held.ql,
        });
        let met = matches!(until, Until::QlAtLeast(ql) if held.ql >= ql);
        return met.then_some(StopReason::UntilMet);
    }
    let up = plan.upgrade?;
    held.pass.missed |= !success;
    if success {
        held.pass.gained = held.pass.gained.add_capped(up.part);
    }
    held.pass.at = up.at + 1;
    if held.pass.at < up.of {
        return None;
    }
    let pass = std::mem::take(&mut held.pass);
    let from = held.ql;
    held.ql = finished(core, from, up.limit, pass.gained, !pass.missed);
    held.best = held.best.max(held.ql);
    sink.push(Event::Improved {
        instance,
        item: held.item,
        from,
        ql: held.ql,
        clean: !pass.missed,
    });
    match until {
        Until::QlAtLeast(ql) if held.ql >= ql => Some(StopReason::UntilMet),
        // Work with no end goes on: the skill it teaches raises the limit.
        Until::Forever => None,
        _ => (held.ql >= up.limit).then(at_limit),
    }
}

/// Brings each of `ids`, just used, that has lost `upkeep_from` or more back
/// towards its best, by one unit of its material if the bank has one, unless
/// the player said no; says the steps it takes. It teaches as asking for it
/// does.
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
        let Some(action) = due.and_then(|i| action_for(&content, i.item)) else {
            continue;
        };
        let def = content.actions.get(action);
        let to_best = Until::QlAtLeast(sim.world.bank.instances[&id].best);
        let plan = plan(sim, action, def, Some(id), to_best);
        if !plan.missing.is_empty() {
            continue;
        }
        let world = &mut sim.world;
        for take in &plan.takes {
            use_up(world, take, take.count.into(), sink);
        }
        let on = (Some(id), Until::Forever);
        apply(&content, world, &plan, on, true, sink);
        // As new to the step it would be one of its like at rest, and another could be
        // used from here on: the one in use stays in use.
        if let Some(held) = world.bank.instances.get_mut(&id)
            && held.lost() == Ql::ZERO
        {
            held.used = held.used.max(1);
        }
        let gains = Gains {
            skill: plan.gain,
            pre_tool: plan.pre_tool.0,
            lesson: Lesson::Work(plan.difficulty),
        };
        gain::award(&content, world, def.skill, None, gains, sink);
        steps = steps.saturating_add(plan.steps);
    }
    steps
}

/// The kind `why` says there is none of.
fn out_of(why: &Refusal) -> Option<TagId> {
    match why {
        Refusal::NoneOf(tag) | Refusal::NoneIn(tag, _) | Refusal::NoneAllowed(_, tag, _) => {
            Some(*tag)
        }
        _ => None,
    }
}

/// What upgrading `target` by `action` `until` then would come to with
/// what the bank holds: the expected values at the present skill, drawing
/// nothing; at most [`MOST_PASSES`] passes. `None` for a thing it can't
/// work on.
#[must_use]
pub fn forecast(sim: &Sim, action: ActionId, target: InstanceId, until: Until) -> Option<Forecast> {
    let content = &*sim.content;
    let core = &content.tuning.core;
    if action.0 >= content.actions.len() {
        return None;
    }
    let held = sim.world.bank.instances.get(&target)?;
    let profile = profile(content, content.actions.get(action), held.item)?;
    // Only what the steps use, so a full bank costs no more than a bare one.
    let tags = profile.steps.iter().filter_map(|s| match s.uses {
        ImproveStep::Material(tag) => Some(tag),
        ImproveStep::Tool(_) => None,
    });
    let tags: BTreeSet<TagId> = tags.chain([profile.restore]).collect();
    let used = tags
        .iter()
        .filter_map(|tag| content.items_with_tag.get(tag));
    let used: BTreeSet<&ItemId> = used.flatten().collect();
    let mut bank = Bank {
        stacks: used
            .into_iter()
            .flat_map(|&i| sim.world.bank.stacks_of(i))
            .map(|(key, stack)| (key, stack.clone()))
            .collect(),
        instances: sim.world.bank.instances.clone(),
        ..Bank::default()
    };
    let (goal, most) = match until {
        Until::QlAtLeast(ql) => (ql, u32::MAX),
        Until::Count(n) => (Ql::MAX, n),
        Until::Due => (Ql::MAX, 1),
        Until::Forever => (Ql::MAX, u32::MAX),
    };
    let mut out = Forecast {
        reaches: held.ql,
        ..Forecast::default()
    };
    let Pass { mut at, .. } = held.pass;
    // What the pass has on average so far, what it has if no step misses,
    // and the odds of that.
    let mut mean = u64::from(held.pass.gained.0);
    let mut whole = mean;
    let mut odds = if held.pass.missed {
        Chance::ZERO
    } else {
        Chance::ONE
    };
    let of = |x: u64, odds: Chance| mul_div(x, odds.0.into(), Chance::ONE.0.into());
    let mut attempts = 0;
    // First back to its best.
    while out.reaches < goal.min(held.best) && attempts < most {
        let thing = (out.reaches, held.best);
        let plan = restoring(sim, action, profile, thing, &bank);
        let (Some(take), Some(restore)) = (plan.takes.first(), plan.restore) else {
            if goes_on(sim, profile, thing, until) {
                break;
            }
            out.runs_out = Some(profile.restore);
            return Some(out);
        };
        take_from(&mut bank, take);
        out.count(profile.restore);
        out.steps += u64::from(plan.steps);
        out.restores += 1;
        out.reaches = restore.to;
        attempts += 1;
    }
    if !raises(sim, action, held.item) {
        return Some(out);
    }
    while out.passes < MOST_PASSES && out.reaches < goal && attempts < most {
        let plan = step(sim, action, profile, (held.item, out.reaches), at, &bank);
        let up = plan.upgrade?;
        if out.reaches >= up.limit {
            break;
        }
        if let Some(why) = plan.missing.first() {
            out.runs_out = out_of(why);
            break;
        }
        if let ImproveStep::Material(tag) = up.uses {
            for take in &plan.takes {
                take_from(&mut bank, take);
            }
            out.count(tag);
        }
        out.steps += u64::from(plan.steps);
        attempts += 1;
        mean += of(up.part.0.into(), plan.chance);
        whole += u64::from(up.part.0);
        odds = Chance(u32::try_from(of(odds.0.into(), plan.chance)).unwrap_or(0));
        at += 1;
        if at < up.of {
            continue;
        }
        let bonus = core.clean_bonus.apply(whole).saturating_sub(whole);
        let gained = Ql(u32::try_from(mean + of(bonus, odds)).unwrap_or(u32::MAX));
        out.reaches = finished(core, out.reaches, up.limit, gained, false);
        out.passes += 1;
        (at, mean, whole, odds) = (0, 0, 0, Chance::ONE);
    }
    Some(out)
}
