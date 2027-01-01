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
//! A station that was built is upgraded the same way (ticket 0746), by an action of its
//! grade's own that names it (`upgrades`) and has no target: its quality is
//! [`Projects::built`](crate::projects::Projects::built), and it never wears.
//!
//! While the character works or fights, what it uses is restored by itself
//! once it has lost `upkeep_from` ([`upkeep`]), never above its best.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::allow::{self, Rule, Taker};
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::content::kinds::improve::{ImproveDef, ImproveStepDef};
use crate::content::kinds::tuning::CoreTuning;
use crate::event::{Discard, Event, Sink, StopReason};
use crate::gear;
use crate::ids::{ActionId, InstanceId, ItemId, ProjectId, Table, TagId, ToolKind};
use crate::projects::{self, ProjectEvent};
use crate::records;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, ImproveStep, Instance, Pass, Pick, Until, Work, World};
use crate::units::{Chance, Mult, Pts, Ql, apply_mults, mul_div};
use crate::work::check::{self, Parts, ToolInHand};
use crate::work::gain::{self, Gains, Lesson};
use crate::work::plan::{Pace, Plan, Source, Take, an_hour, attempt, lacking_in, of_stack};
use crate::work::{familiarity, learn, use_up};

/// The text key of an upgrade refused for a thing the action doesn't work on, or
/// can raise no further than its best.
pub const REFUSED_NOT_UPGRADABLE: &str = "refused.not_upgradable";
/// The text key of an upgrade refused at the limit of the skill.
pub const REFUSED_AT_LIMIT: &str = "refused.at_limit";
/// The text key of an upgrade that stopped at the limit of the skill.
pub const STOPPED_AT_LIMIT: &str = "stopped.at_limit";

/// The tool quality a step with none takes its time as.
const EVEN: Ql = Ql(50 * Ql::SCALE);
/// Of the passes so far, and of the quality left to the limit, the part a forecast takes
/// for passes that are all alike: it works out one of them.
const PART: u32 = 10;
const ROOM: u32 = 2;
/// The most passes a forecast plays.
const MOST_PASSES: u32 = 2_000;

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

/// What an upgrade uses up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// Any of a kind.
    Kind(TagId),
    /// An item: a station's own material.
    Item(ItemId),
}

/// What an upgrade would come to, the skill it teaches on the way counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Forecast {
    /// The attempts that bring it back to its best first.
    pub restores: u32,
    /// The passes after that, the one under way counted.
    pub passes: u32,
    /// The time, in steps.
    pub steps: u64,
    /// The units of each material it uses up.
    pub uses: Vec<(Stuff, u64)>,
    /// The material that runs out first and stops it.
    pub runs_out: Option<Stuff>,
    /// The quality it gets to.
    pub reaches: Ql,
    /// The passes that were planned for it: what it cost to work out.
    pub reckoned: u32,
}

impl Forecast {
    /// `n` attempts of `plan`, the step `up`, are done with the units of `bank`.
    fn does(&mut self, plan: &Plan, up: UpgradePlan, n: u32, bank: &mut Bank) {
        for take in &plan.takes {
            take_from(bank, take, n);
            let what = match up.uses {
                ImproveStep::Material(tag) => Stuff::Kind(tag),
                _ => Stuff::Item(take.item),
            };
            self.count(what, take.count.saturating_mul(n));
        }
        self.steps += u64::from(plan.steps) * u64::from(n);
    }

    /// Counts `units` more of `what` used.
    fn count(&mut self, what: Stuff, units: u32) {
        let units = u64::from(units);
        match self.uses.iter_mut().find(|(w, _)| *w == what) {
            Some((_, n)) => *n += units,
            None => self.uses.push((what, units)),
        }
    }
}

/// Takes the units of `n` times `take` from `bank`, a forecast's copy.
fn take_from(bank: &mut Bank, take: &Take, n: u32) {
    if let Source::Stack(key) = take.from {
        bank.take_as(key, u64::from(take.count) * u64::from(n), take.way);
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
        ImproveStep::Tool(_) | ImproveStep::Inputs => None,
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

/// What an action upgrades: a thing, or a station that was built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Over<'a> {
    /// The steps of its passes.
    pub profile: &'a ImproveDef,
    /// The item; none for a station.
    pub item: Option<ItemId>,
    /// Its quality.
    pub ql: Ql,
    /// The best it has been: a station never wears.
    pub best: Ql,
    /// The pass under way over it.
    pub pass: Pass,
}

/// What `action` over `target` upgrades, or over the station it is for.
#[must_use]
pub fn over(sim: &Sim, action: ActionId, target: Option<InstanceId>) -> Option<Over<'_>> {
    let content = &*sim.content;
    let def = content.actions.get(action);
    if let Some((project, profile)) = def.upgrades {
        let ql = projects::quality_of(content, &sim.world, project).ok()?;
        return Some(Over {
            profile: content.improve.get(profile),
            item: None,
            ql,
            best: ql,
            pass: pass_over(&sim.world, project),
        });
    }
    let held = sim.world.bank.instances.get(&target?)?;
    Some(Over {
        profile: profile(content, def, held.item)?,
        item: Some(held.item),
        ql: held.ql,
        best: held.best,
        pass: held.pass,
    })
}

/// Gives each upgrade of a station what the building of that grade asks for: it opens with
/// the grade it is for, never before its material does.
pub(crate) fn open_with_builds(content: &mut Content) {
    let asks = |project: ProjectId| {
        let mut builds = content.actions.iter().map(|(_, def)| def);
        let build = builds.find(|def| def.project == Some(project));
        build.map_or_default(|def| def.requires.clone())
    };
    let actions = content.actions.iter().map(|(_, def)| {
        let mut def = def.clone();
        if let Some((project, _)) = def.upgrades {
            for req in asks(project) {
                if !def.requires.contains(&req) {
                    def.requires.push(req);
                }
            }
        }
        (def.id.clone(), def)
    });
    content.actions = Table::new(actions.collect::<Vec<_>>());
}

/// The action that upgrades station `project`, a grade of it.
#[must_use]
pub fn action_of(content: &Content, project: ProjectId) -> Option<ActionId> {
    let mut actions = content.actions.iter();
    let found = actions.find(|(_, def)| def.upgrades.is_some_and(|(p, _)| p == project));
    found.map(|(id, _)| id)
}

/// The quality of what `action` upgrades: `target`, or the station it is for.
#[must_use]
pub fn quality(sim: &Sim, action: ActionId, target: Option<InstanceId>) -> Option<Ql> {
    match sim.content.actions.get(action).upgrades {
        Some(_) => Some(over(sim, action, None)?.ql),
        None => Some(sim.world.bank.instances.get(&target?)?.ql),
    }
}

/// The pass under way over station `project`.
fn pass_over(world: &World, project: ProjectId) -> Pass {
    let pass = world.projects.passes.get(&project);
    pass.copied().unwrap_or_default()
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
    if let Some((project, _)) = def.upgrades {
        if let Err(why) = projects::quality_of(&sim.content, &sim.world, project) {
            return barred(sim, def, refused(why));
        }
        if let Some(Over {
            profile, ql, pass, ..
        }) = over(sim, action, None)
        {
            let plan = step(
                sim,
                action,
                profile,
                (None, ql),
                (pass.at, bank),
                &mut Known::default(),
            );
            return barred(sim, def, limited(plan, ql));
        }
    }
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
    let thing = (Some(held.item), held.ql);
    let plan = step(
        sim,
        action,
        profile,
        thing,
        (held.pass.at, bank),
        &mut Known::default(),
    );
    barred(sim, def, limited(plan, held.ql))
}

/// `plan`, refused first of all for a thing of quality `ql` at the limit of the skill.
fn limited(mut plan: Plan, ql: Ql) -> Plan {
    if plan.upgrade.is_some_and(|u| ql >= u.limit) {
        plan.missing.insert(0, Refusal::Rule(REFUSED_AT_LIMIT));
    }
    plan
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

/// One attempt of each step of a pass of `action` over `target`, or over the station it
/// is for, in order, as each would go once it is at its best; empty for a thing it can't
/// raise.
#[must_use]
pub fn steps(sim: &Sim, action: ActionId, target: Option<InstanceId>) -> Vec<Plan> {
    let bank = &sim.world.bank;
    let Some(over) = over(sim, action, target) else {
        return Vec::new();
    };
    let (thing, profile) = ((over.item, over.best), over.profile);
    let barred = sim.barred(sim.content.actions.get(action));
    let all = (0u8..).zip(&profile.steps);
    let mut known = Known::default();
    let all = all.map(|(at, _)| step(sim, action, profile, thing, (at, bank), &mut known));
    all.map(|plan| Plan {
        missing: barred.iter().cloned().chain(plan.missing).collect(),
        ..plan
    })
    .collect()
}

/// What the steps of a pass share: working it out is most of what a step costs.
#[derive(Default)]
struct Known {
    /// The best tool of each kind, as long as the bank keeps its tools.
    hands: Vec<(ToolKind, Option<ToolInHand>)>,
    /// An attempt with each tool or none, for one skill and one quality of the thing.
    plans: Vec<(Option<InstanceId>, Plan)>,
}

/// The step `at` of a pass by `profile` over an `item`, or a station, of quality `ql`,
/// with the tools and materials of `bank`.
fn step(
    sim: &Sim,
    action: ActionId,
    profile: &ImproveDef,
    (item, ql): (Option<ItemId>, Ql),
    (at, bank): (u8, &Bank),
    known: &mut Known,
) -> Plan {
    let content = &*sim.content;
    let core = &content.tuning.core;
    let last = profile.steps.len().saturating_sub(1);
    let ImproveStepDef { uses, .. } = &profile.steps[usize::from(at).min(last)];
    let (hand, take, missing) = match *uses {
        ImproveStep::Tool(kind) => {
            let all = known.hands.iter();
            let hand = all
                .clone()
                .find(|(own, _)| *own == kind)
                .map(|(_, hand)| *hand);
            let hand = hand.unwrap_or_else(|| {
                let own = (kind, gear::Work::At(action));
                let hand = gear::best_tool(content, &sim.world, bank, own);
                let hand = hand.map(|(id, ql)| check::in_hand(content, bank, id, ql));
                known.hands.push((kind, hand));
                hand
            });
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
        ImproveStep::Inputs => match own_material(sim, action, bank) {
            Ok(take) => (None, Some(take), Refusal::NoTarget),
            Err(why) => (None, None, why),
        },
    };
    let with = hand.map(|t| {
        let held = bank.instances.get(&t.instance);
        t.ql.add_capped(held.map_or(Ql::ZERO, |held| gear::more_ql(content, held)))
    });
    let with = with.or(take.as_ref().map(|t| t.ql));
    let material = item.and_then(|item| content.items.get(item).material);
    let material = material.map_or(Pts::ZERO, |m| content.materials.get(m).improve_difficulty);
    let difficulty = core.upgrade_difficulty.at(i64::from(ql.0));
    let difficulty = Pts(difficulty.0.saturating_add(material.0));
    let by = hand.map(|t| t.instance);
    let plan = known.plans.iter().find(|(own, _)| *own == by);
    let plan = plan.map(|(_, plan)| plan.clone());
    let plan = plan.unwrap_or_else(|| {
        let pace = Pace::Tool(hand.map_or(EVEN, |t| t.ql));
        let plan = attempt(sim, action, hand, difficulty, pace);
        known.plans.push((by, plan.clone()));
        plan
    });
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

/// What a step of `action` that uses its own material takes of `bank`, or why it can't.
fn own_material(sim: &Sim, action: ActionId, bank: &Bank) -> Result<Take, Refusal> {
    let pick = sim.world.settings.pick(action);
    let own = sim.content.actions.get(action).inputs.first();
    let Some(&Input::Item { item, count, .. }) = own else {
        return Err(Refusal::NoTarget);
    };
    let found = bank.pick_item_as(item, (count.into(), None), pick);
    let take = found.map(|(key, way)| of_stack(bank, key, count, way));
    take.ok_or_else(|| lacking_in(Refusal::NoInputs(item), pick))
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
    if let Some((project, _)) = content.actions.get(plan.action).upgrades {
        let up = plan.upgrade?;
        let ql = world.projects.built.get_mut(&project)?;
        let pass = world.projects.passes.entry(project).or_default();
        let done = advance(core, up, (ql, pass), success);
        let ql = *ql;
        if pass.is_none() {
            world.projects.passes.remove(&project);
        }
        let (from, clean) = done?;
        sink.push(Event::Project(ProjectEvent::Raised {
            project,
            from,
            ql,
            clean,
        }));
        return ended(up, ql, until);
    }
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
    let (from, clean) = advance(core, up, (&mut held.ql, &mut held.pass), success)?;
    held.best = held.best.max(held.ql);
    let (item, ql) = (held.item, held.ql);
    records::upgraded(world, item, ql);
    sink.push(Event::Improved {
        instance,
        item,
        from,
        ql,
        clean,
    });
    ended(up, ql, until)
}

/// Sets the step `up` of the pass over a thing of quality `ql` aside, a `success` or not.
/// At the end of the pass the quality rises; says what it was, and whether none missed.
fn advance(
    core: &CoreTuning,
    up: UpgradePlan,
    (ql, pass): (&mut Ql, &mut Pass),
    success: bool,
) -> Option<(Ql, bool)> {
    pass.missed |= !success;
    if success {
        pass.gained = pass.gained.add_capped(up.part);
    }
    pass.at = up.at + 1;
    if pass.at < up.of {
        return None;
    }
    let pass = std::mem::take(pass);
    let from = *ql;
    *ql = finished(core, from, up.limit, pass.gained, !pass.missed);
    Some((from, !pass.missed))
}

/// Why work `until` then ends with a pass that brought its thing to `ql`, if it does.
fn ended(up: UpgradePlan, ql: Ql, until: Until) -> Option<StopReason> {
    match until {
        Until::QlAtLeast(goal) if ql >= goal => Some(StopReason::UntilMet),
        // Work with no end goes on: the skill it teaches raises the limit.
        Until::Forever => None,
        _ => (ql >= up.limit).then(at_limit),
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

/// What `why` says there is none of.
fn out_of(why: &Refusal) -> Option<Stuff> {
    match why {
        Refusal::NoneOf(tag) | Refusal::NoneIn(tag, _) | Refusal::NoneAllowed(_, tag, _) => {
            Some(Stuff::Kind(*tag))
        }
        Refusal::NoInputs(item) | Refusal::NoInputsIn(item, _) => Some(Stuff::Item(*item)),
        _ => None,
    }
}

/// The part of the bank that `profile`'s work by `def` can use: a full bank costs a forecast
/// no more than a bare one.
fn in_play(sim: &Sim, def: &ActionDef, profile: &ImproveDef) -> Bank {
    let content = &*sim.content;
    let tags = profile.steps.iter().filter_map(|s| match s.uses {
        ImproveStep::Material(tag) => Some(tag),
        ImproveStep::Tool(_) | ImproveStep::Inputs => None,
    });
    let tags: BTreeSet<TagId> = tags.chain([profile.restore]).collect();
    let used = tags
        .iter()
        .filter_map(|tag| content.items_with_tag.get(tag));
    let own = def.inputs.iter().filter_map(|input| match input {
        Input::Item { item, .. } => Some(item),
        Input::Tag { .. } => None,
    });
    let used: BTreeSet<&ItemId> = used.flatten().chain(own).collect();
    Bank {
        stacks: used
            .into_iter()
            .flat_map(|&i| sim.world.bank.stacks_of(i))
            .map(|(key, stack)| (key, stack.clone()))
            .collect(),
        instances: sim.world.bank.instances.clone(),
        ..Bank::default()
    }
}

/// What the last two passes planned came to: the quality each brought and its steps.
#[derive(Default)]
struct Trend {
    /// Which pass it was, and what it came to.
    last: Option<(u32, (u64, u64))>,
    /// How many passes before it the other was, and what that came to.
    before: Option<(u32, (u64, u64))>,
    /// Where the last took its units from: with others it says nothing of a change.
    from: Vec<Source>,
}

impl Trend {
    /// The pass `at`, planned as `plans`, came to `pass`.
    fn sees(&mut self, at: u32, pass: (u64, u64), plans: &[Plan]) {
        let from = plans.iter().flat_map(|plan| &plan.takes);
        let from: Vec<Source> = from.map(|take| take.from.clone()).collect();
        let same = self.last.filter(|_| from == self.from);
        self.before = same.map(|(was, pass)| (at - was, pass));
        self.last = Some((at, pass));
        self.from = from;
    }

    /// What `n` passes after the last come to, if they go on changing as they did; no
    /// more than half from what the last came to.
    fn over(&self, n: u32) -> (u64, u64) {
        let Some((_, last)) = self.last else {
            return (0, 0);
        };
        let n = u64::from(n);
        let (apart, before) = self.before.unwrap_or((1, last));
        let apart = 2 * u64::from(apart);
        let all = |last: u64, before: u64| {
            let by = mul_div(last.abs_diff(before), n * (n + 1), apart).min(last * n / 2);
            if last < before {
                last * n - by
            } else {
                last * n + by
            }
        };
        (all(last.0, before.0), all(last.1, before.1))
    }
}

/// How many more passes like `pass`, whose units are taken, the stacks it took from hold.
fn lasts(bank: &Bank, pass: &[Plan]) -> u32 {
    let takes = || pass.iter().flat_map(|plan| &plan.takes);
    let lasts = takes().map(|take| {
        let Source::Stack(key) = &take.from else {
            return 0;
        };
        let same = takes().filter(|other| other.from == take.from);
        let each: u64 = same.map(|other| u64::from(other.count)).sum();
        let held = bank.stack(*key).map_or(0, |s| s.count_of(take.way));
        held / each.max(1)
    });
    let lasts = lasts.min().unwrap_or(u64::MAX);
    u32::try_from(lasts).unwrap_or(u32::MAX)
}

/// The game a forecast plays its attempts in: what they teach raises the limit, the odds
/// and the pace of the next.
struct Ahead {
    sim: Sim,
    /// What it can use of the bank.
    bank: Bank,
    /// The part of a success not counted yet.
    hit: u64,
    /// The quality it is to get to, and the attempts it may still take.
    goal: Ql,
    left: u32,
    trend: Trend,
    out: Forecast,
}

/// `n` attempts of `plan` are over in a forecast's `sim`: as many of them work as its odds
/// say, with the part of a success `hit` from before. Returns how many worked.
pub(crate) fn learns(sim: &mut Sim, hit: &mut u64, plan: &Plan, n: u32) -> u32 {
    let one = u64::from(Chance::ONE.0);
    *hit += u64::from(plan.chance.0) * u64::from(n);
    let hits = u32::try_from(*hit / one).unwrap_or(n).min(n);
    *hit %= one;
    let Sim { content, world, .. } = sim;
    for (success, n) in [(true, hits), (false, n - hits)] {
        if n > 0 {
            let length = plan.steps.saturating_mul(n);
            learn(content, world, plan, (success, length), &mut Discard);
        }
    }
    let known = world.familiarity.entry(plan.action).or_insert(0);
    *known = known.saturating_add(n);
    hits
}

impl Ahead {
    /// `n` attempts of `plan`, the step `up` of a pass, are done.
    fn does(&mut self, plan: &Plan, up: UpgradePlan, n: u32) {
        self.out.does(plan, up, n, &mut self.bank);
        learns(&mut self.sim, &mut self.hit, plan, n);
        self.left -= n;
    }

    /// The thing comes back towards its `best` first, `until` then. Whether the work goes
    /// on after that.
    fn restores(
        &mut self,
        (action, profile): (ActionId, &ImproveDef),
        best: Ql,
        until: Until,
    ) -> bool {
        while self.out.reaches < self.goal.min(best) && self.left > 0 {
            let thing = (self.out.reaches, best);
            let plan = restoring(&self.sim, action, profile, thing, &self.bank);
            let (Some(take), Some(restore)) = (plan.takes.first(), plan.restore) else {
                if goes_on(&self.sim, profile, thing, until) {
                    return true;
                }
                self.out.runs_out = Some(Stuff::Kind(profile.restore));
                return false;
            };
            take_from(&mut self.bank, take, 1);
            self.out.count(Stuff::Kind(profile.restore), 1);
            self.out.steps += u64::from(plan.steps);
            self.out.restores += 1;
            self.out.reaches = restore.to;
            self.left -= 1;
            learns(&mut self.sim, &mut self.hit, &plan, 1);
        }
        true
    }

    /// After `pass`, a whole one that brought `gained` under `limit`, as many more like it
    /// as change little.
    fn repeats(&mut self, core: &CoreTuning, pass: &[Plan], (gained, limit): (Ql, Ql)) {
        let steps: u64 = pass.iter().map(|plan| u64::from(plan.steps)).sum();
        self.trend
            .sees(self.out.passes, (gained.0.into(), steps), pass);
        let gained = gained.0.max(1);
        let reaches = self.out.reaches.0;
        let of = u32::try_from(pass.len()).unwrap_or(u32::MAX).max(1);
        let more = [
            self.out.passes / PART,
            limit.0.saturating_sub(reaches) / ROOM / gained,
            self.goal.0.saturating_sub(reaches).div_ceil(gained),
            MOST_PASSES - self.out.passes,
            self.left / of,
            lasts(&self.bank, pass),
        ];
        let more = more.into_iter().min().unwrap_or(0);
        if more == 0 {
            return;
        }
        for plan in pass {
            if let Some(up) = plan.upgrade {
                self.does(plan, up, more);
            }
        }
        // They go on changing as they did.
        let (gained, took) = self.trend.over(more);
        self.out.steps = (self.out.steps + took).saturating_sub(steps * u64::from(more));
        let gained = Ql(u32::try_from(gained).unwrap_or(u32::MAX));
        self.out.reaches = finished(core, self.out.reaches, limit, gained, false);
        self.out.passes += more;
    }
}

/// What upgrading `target`, or the station `action` is for, by it `until` then would come to with
/// what the bank holds: the expected values, with what each attempt teaches, drawing
/// nothing; at most [`MOST_PASSES`] passes. `None` for a thing it can't
/// work on.
#[must_use]
pub fn forecast(
    sim: &Sim,
    action: ActionId,
    target: Option<InstanceId>,
    until: Until,
) -> Option<Forecast> {
    let content = &*sim.content;
    let core = &content.tuning.core;
    if action.0 >= content.actions.len() {
        return None;
    }
    let def = content.actions.get(action);
    let Over {
        profile,
        item,
        ql,
        best,
        pass,
    } = over(sim, action, target)?;
    let (goal, most) = match until {
        Until::QlAtLeast(ql) => (ql, u32::MAX),
        Until::Count(n) => (Ql::MAX, n),
        Until::Due => (Ql::MAX, 1),
        Until::Forever => (Ql::MAX, u32::MAX),
    };
    let mut ahead = Ahead {
        sim: sim.clone(),
        bank: in_play(sim, def, profile),
        hit: 0,
        goal,
        left: most,
        trend: Trend::default(),
        out: Forecast {
            reaches: ql,
            ..Forecast::default()
        },
    };
    let Pass { mut at, .. } = pass;
    // What the pass has on average so far, what it has if no step misses,
    // and the odds of that.
    let mut mean = u64::from(pass.gained.0);
    let mut whole = mean;
    let mut odds = if pass.missed {
        Chance::ZERO
    } else {
        Chance::ONE
    };
    let of = |x: u64, odds: Chance| mul_div(x, odds.0.into(), Chance::ONE.0.into());
    if !ahead.restores((action, profile), best, until) {
        return Some(ahead.out);
    }
    let raised = item.map_or_else(
        || sim.barred(def).is_empty(),
        |item| raises(sim, action, item),
    );
    if !raised {
        return Some(ahead.out);
    }
    // The steps of the pass that is played.
    let mut played: Vec<Plan> = Vec::new();
    let mut known = Known::default();
    while ahead.out.passes < MOST_PASSES && ahead.out.reaches < goal && ahead.left > 0 {
        let thing = (item, ahead.out.reaches);
        let by = (at, &ahead.bank);
        let plan = step(&ahead.sim, action, profile, thing, by, &mut known);
        let up = plan.upgrade?;
        if ahead.out.reaches >= up.limit {
            break;
        }
        if let Some(why) = plan.missing.first() {
            ahead.out.runs_out = out_of(why);
            break;
        }
        ahead.does(&plan, up, 1);
        mean += of(up.part.0.into(), plan.chance);
        whole += u64::from(up.part.0);
        odds = Chance(u32::try_from(of(odds.0.into(), plan.chance)).unwrap_or(0));
        at += 1;
        played.push(plan);
        if at < up.of {
            continue;
        }
        let bonus = core.clean_bonus.apply(whole).saturating_sub(whole);
        let gained = Ql(u32::try_from(mean + of(bonus, odds)).unwrap_or(u32::MAX));
        ahead.out.reaches = finished(core, ahead.out.reaches, up.limit, gained, false);
        ahead.out.passes += 1;
        ahead.out.reckoned += 1;
        (at, mean, whole, odds) = (0, 0, 0, Chance::ONE);
        known.plans.clear();
        let pass = std::mem::take(&mut played);
        // The first may have been begun before.
        if pass.len() == usize::from(up.of) {
            ahead.repeats(core, &pass, (gained, up.limit));
        }
    }
    Some(ahead.out)
}
