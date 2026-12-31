//! When work stops by itself, and why (ticket 0708): one answer for every kind of
//! work that uses something up or fills the bank.
//!
//! Work is played ahead on a copy of the game by its expected values, drawing nothing.
//! Each round plans one attempt as the rules do (its inputs, what is switched off, the
//! quality picked, the fire, the room), then does as many of the same at once as nothing
//! below changes, and all else that time brings (a meal eaten, a load done) with them:
//!
//! ```text
//! n = the least of   (held - an attempt's) / used by one on average + 1   for each input
//!                    the attempts left, the pieces left of a part, what fills the bank
//!                    while the same fire burns
//!                    1/8 of those done so far                             skill grows
//! ```
//!
//! A load that goes in again by itself is played as it is ([`load_ends`]), and an
//! upgrade by its own forecast.

use std::collections::BTreeMap;

use shuyi_core::timer::Countdown;

use crate::autosell;
use crate::butchery;
use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::event::{Discard, StopReason};
use crate::farm;
use crate::fires;
use crate::gear;
use crate::ids::{ActionId, InstanceId, ItemId, ProjectId};
use crate::improve::{self, Stuff};
use crate::projects::{self, ProjectCmd};
use crate::roads;
use crate::sim::Sim;
use crate::state::bundles::first;
use crate::state::{Activity, Instance, Rarity, Until, Work};
use crate::time;
use crate::units::{Chance, Ql, Steps, mul_div};
use crate::wardrobe;

use super::plan::{Plan, Source, free_instances, weighted};
use super::{learn, one_is_all, stop_of};

/// The fewest attempts a round does, where nothing else ends it.
const FEWEST: u64 = 4;
/// Of the attempts so far, the part a round does.
const PART: u64 = 8;
/// The rounds in which skill grows; after them each goes as far as it can.
const GROWING: u32 = 64;
/// The most rounds, and the most loads.
const MOST: u32 = 256;
/// The longest that is told: past it, nothing ends the work.
const LONGEST: u64 = 3_600 * 1_000 * Steps::PER_SECOND;
/// A whole one in parts per billion.
const ONE: u64 = Chance::ONE.0 as u64;

/// When work stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ends {
    /// The steps until then.
    pub steps: u64,
    /// The attempts, about; the loads of a station.
    pub attempts: u64,
    /// How many of its first output it makes, about; the passes of an upgrade.
    pub made: u64,
    /// Why it stops: what runs out first, a full bank, or that it is done.
    pub why: StopReason,
    /// Only what speeds it up runs out: it goes on without.
    pub goes_on: bool,
}

/// How many units of an input of `count` an attempt of `def` uses on
/// average, in parts per billion: a success gives them back at the chance `back`.
pub(crate) fn each_uses(def: &ActionDef, count: u32, chance: u64, back: Chance) -> u64 {
    let used = chance - mul_div(chance, back.0.into(), ONE).min(chance);
    let missed = def.fail_consumes.apply(count.into());
    u64::from(count) * used + missed * ONE.saturating_sub(chance)
}

/// When `action` begun now, to go on `until` then, would stop. `None` where it can't
/// begin and where nothing ends it. Gathering that something only speeds up never does:
/// told is when that runs out ([`Ends::goes_on`]).
#[must_use]
pub fn ends(
    sim: &Sim,
    job: (ActionId, Option<InstanceId>, Until),
    rare: &[(Holding, u32)],
) -> Option<Ends> {
    let (action, target, until) = job;
    let def = sim.content.actions.get(action);
    if def.kind == ActionKind::Improve {
        return upgrade(sim, action, target, until);
    }
    if nothing_ends(sim, action, until) {
        return None;
    }
    if until == Until::Forever && def.without.is_some() {
        return goes_without(sim, action);
    }
    let mut ahead = Ahead::of(sim, job, rare);
    for round in 0..MOST {
        if ahead.round(round)? {
            return Some(ahead.out);
        }
        if ahead.out.steps > LONGEST {
            return None;
        }
    }
    None
}

/// When what only speeds `action` up runs out and it goes on without
/// ([`ActionDef::without`]); `None` where it uses none.
fn goes_without(sim: &Sim, action: ActionId) -> Option<Ends> {
    let mut ahead = Ahead::of(sim, (action, None, Until::Forever), &[]);
    let input = sim.content.actions.get(action).inputs.first()?;
    ahead.out.why = match *input {
        Input::Item { item, .. } => StopReason::OutOfInputs(item),
        Input::Tag { tag, .. } => StopReason::OutOfAny(tag),
    };
    ahead.out.goes_on = true;
    for round in 0..MOST {
        let plan = ahead.sim.plan_job(ahead.job, &[]).ok()?;
        if plan.without {
            return (round > 0).then_some(ahead.out);
        }
        if ahead.round(round)? || ahead.out.steps > LONGEST {
            return None;
        }
    }
    None
}

/// When the work under way stops, the attempt being done counted.
#[must_use]
pub fn ends_now(sim: &Sim) -> Option<Ends> {
    let Activity::Working(work) = &sim.world.activity else {
        return None;
    };
    let until = match work.until {
        Until::Count(n) => Until::Count(n.saturating_sub(work.done).max(1)),
        until => until,
    };
    let job = (work.action, work.target, until);
    let mut ends = ends(sim, job, &work.rare)?;
    // The attempt under way is partly done.
    ends.steps = ends
        .steps
        .saturating_sub(work.timer.length().into())
        .saturating_add(work.timer.remaining().into());
    Some(ends)
}

/// When the station of `action` stands still: what is in it done, and loaded again
/// as long as it does so by itself. With nothing in it, once it is loaded.
#[must_use]
pub fn load_ends(sim: &Sim, action: ActionId) -> Option<Ends> {
    let station = sim.content.actions.get(action).station?;
    let mut sim = sim.clone();
    sim.world.activity = Activity::Idle;
    sim.world.wait(Vec::new());
    let left = |sim: &Sim| {
        let rooms = sim.world.projects.rooms.get(&station);
        let loads = rooms.into_iter().flat_map(|r| r.loads.iter().flatten());
        let going = loads.filter(|l| !l.done);
        going.map(|l| u64::from(l.left.remaining())).min()
    };
    if left(&sim).is_none() {
        let load = ProjectCmd::Load { action, units: 0 };
        projects::apply(&mut sim, &load, &mut Discard).ok()?;
    }
    let mut out = Ends {
        steps: 0,
        attempts: 0,
        made: 0,
        why: StopReason::UntilMet,
        goes_on: false,
    };
    while let Some(steps) = left(&sim) {
        if out.attempts >= MOST.into() || out.steps > LONGEST {
            return None;
        }
        time::advance_by(&mut sim, steps, &mut Discard);
        out.steps += steps;
        out.attempts += 1;
    }
    let content = &sim.content;
    let rooms = sim.world.projects.rooms.get(&station);
    if rooms.is_some_and(|r| r.loads.iter().flatten().any(|l| l.done)) {
        out.why = StopReason::BankFull;
    } else if projects::loads_again(content, &sim.world, station)
        && projects::goes_again(content, action)
        && let Err(why) = projects::loadable(&sim, action)
    {
        out.why = stop_of(&why);
    }
    Some(out)
}

/// [`ends`] of an upgrade, by [`improve::forecast`].
fn upgrade(sim: &Sim, action: ActionId, target: Option<InstanceId>, until: Until) -> Option<Ends> {
    let says = improve::forecast(sim, action, target, until)?;
    let why = match (says.runs_out, until) {
        (Some(Stuff::Kind(tag)), _) => StopReason::OutOfAny(tag),
        (Some(Stuff::Item(item)), _) => StopReason::OutOfInputs(item),
        // The skill it teaches raises the limit.
        (None, Until::Forever) => return None,
        (None, Until::QlAtLeast(ql)) if says.reaches < ql => improve::at_limit(),
        (None, _) => StopReason::UntilMet,
    };
    (says.steps > 0).then_some(Ends {
        steps: says.steps,
        attempts: u64::from(says.restores) + u64::from(says.passes),
        made: says.passes.into(),
        why,
        goes_on: false,
    })
}

/// Whether `action` is a round of what is due, plots, trees or stores: it ends when
/// there is no more, at a time nobody can tell.
#[must_use]
pub fn is_round(content: &Content, action: ActionId) -> bool {
    let rounds = content.actions.get(action).herd.as_ref();
    rounds.is_some_and(|herd| herd.rounds)
        || farm::plans(content, action)
        || crate::grove::round(content) == Some(action)
}

/// Whether it is plain that nothing ends `action`, or nothing it uses up does: a round
/// of plots, trees or animals ends when none is due, a vein goes back to its rock.
fn nothing_ends(sim: &Sim, action: ActionId, until: Until) -> bool {
    let content = &*sim.content;
    let def = content.actions.get(action);
    let other = match def.kind {
        ActionKind::Grow | ActionKind::Burn => true,
        // Shoeing uses nails up; the rest of the care nothing.
        ActionKind::Tend if def.inputs.is_empty() => true,
        _ if def.herd.is_some() && def.inputs.is_empty() => true,
        _ => def.vein.is_some() || farm::plans(content, action),
    };
    let stacks = || {
        let mut outs = def.outputs.iter();
        def.gathers_on() || outs.all(|o| content.items.get(o.item).stack)
    };
    let uses = !def.inputs.is_empty() || def.project.is_some();
    other || until == Until::Forever && !uses && stacks()
}

/// Work played ahead.
struct Ahead {
    sim: Sim,
    job: (ActionId, Option<InstanceId>, Until),
    rare: Vec<(Holding, u32)>,
    out: Ends,
    /// The parts of a unit of each item used and not taken yet.
    owed: BTreeMap<ItemId, u64>,
    /// The part of a success not counted yet.
    hit: u64,
    /// What is made, in thousandths.
    milli: u64,
}

impl Ahead {
    fn of(sim: &Sim, job: (ActionId, Option<InstanceId>, Until), rare: &[(Holding, u32)]) -> Ahead {
        let mut sim = sim.clone();
        let without = sim.world.activity.goes_without(job.0);
        // No attempt of it ever ends by itself.
        sim.world.wait(Vec::new());
        sim.world.activity = Activity::Working(Work {
            action: job.0,
            target: job.1,
            timer: Countdown::new(u32::MAX),
            until: job.2,
            done: 0,
            step: None,
            upkeep: 0,
            rare: Vec::new(),
            without,
        });
        Ahead {
            sim,
            job,
            rare: rare.to_vec(),
            out: Ends {
                steps: 0,
                attempts: 0,
                made: 0,
                why: StopReason::UntilMet,
                goes_on: false,
            },
            owed: BTreeMap::new(),
            hit: 0,
            milli: 0,
        }
    }

    /// One round; says whether the work stopped. `None` for work with no plan.
    fn round(&mut self, round: u32) -> Option<bool> {
        let content = std::sync::Arc::clone(&self.sim.content);
        let (mut action, target, until) = self.job;
        if until == Until::Count(0) {
            return Some(true);
        }
        if until == Until::Forever && round > 0 {
            match self.goes_on(action) {
                Ok(next) => action = next,
                Err(why) => {
                    self.out.why = why;
                    return Some(true);
                }
            }
            self.job.0 = action;
        }
        let def = content.actions.get(action);
        let job = (action, target, until);
        fires::stoke(&mut self.sim, job, &self.rare, &mut Discard);
        let plan = self.sim.plan_job(job, &self.rare);
        let plan = plan.ok()?;
        if let Some(why) = plan.missing.first() {
            self.out.why = stop_of(why);
            return (round > 0).then_some(true);
        }
        self.sim.world.activity.go_without(plan.without);
        let chance = if def.never_fails {
            ONE
        } else {
            u64::from(plan.chance.0).max(1)
        };
        // One: it is over with the first that works.
        let one = until == Until::Due && one_is_all(def);
        // A dish is learned by one attempt, worked or not.
        let takes = if crate::kitchen::knows(&content, &self.sim.world, action) {
            (ONE + chance / 2) / chance
        } else {
            1
        };
        let mut most = match round {
            0..GROWING => (self.out.attempts / PART).max(FEWEST),
            _ => LONGEST / u64::from(plan.steps.max(1)) + 1,
        };
        if one {
            most = takes;
        }
        if let Until::Count(n) = until {
            most = most.min(n.into());
        }
        let most = most.min(self.lasts(def, &plan, chance)).max(1);
        let most = most.min(self.fits(def, &plan, chance));
        let enough = !one || most >= takes;
        let (n, burning) = fires::ahead(&mut self.sim, def, &plan.takes, (plan.steps, most));
        let mut steps = n.saturating_mul(plan.steps.into());
        if one && enough && most > 1 && n == most {
            // On average, not a whole number of them.
            steps = mul_div(plan.steps.into(), ONE, chance);
        }
        self.passes(steps, burning);
        let built = self.does(def, &plan, (n, chance));
        if let Until::Count(left) = &mut self.job.2 {
            *left = left.saturating_sub(u32::try_from(n).unwrap_or(u32::MAX));
        }
        Some(built || one && enough && n == most)
    }

    /// What work with no end goes on with, as the rules do between two attempts.
    fn goes_on(&self, action: ActionId) -> Result<ActionId, StopReason> {
        let content = &self.sim.content;
        if content.road_of(action).is_some() {
            return roads::go_on(&self.sim, action);
        }
        if content.actions.get(action).kind == ActionKind::Butcher {
            let plan = self.sim.plan(action, None);
            if plan.is_ok_and(|p| !p.missing.is_empty()) {
                return Ok(butchery::best(&self.sim).unwrap_or(action));
            }
        }
        Ok(action)
    }

    /// How many attempts what `plan` takes from lasts.
    fn lasts(&self, def: &ActionDef, plan: &Plan, chance: u64) -> u64 {
        let bank = &self.sim.world.bank;
        // For each source, the units there, those of an attempt, and those it uses.
        let mut all: Vec<(&Source, u64, u64, u64)> = Vec::new();
        for take in &plan.takes {
            let uses = each_uses(def, take.count, chance, plan.refund);
            let count = u64::from(take.count);
            let same = all.iter_mut().find(|(from, ..)| match (from, &take.from) {
                (Source::Stack(a), Source::Stack(b)) => a == b,
                _ => false,
            });
            if let Some((_, _, asks, used)) = same {
                *asks += count;
                *used += uses;
                continue;
            }
            let held = match &take.from {
                Source::Stack(key) if key.is_plain() => {
                    bank.stack(*key).map_or(0, |s| s.count_of(take.way))
                }
                // Rare units are taken by the one that works.
                Source::Stack(_) => continue,
                Source::Instances(_) => self.free(plan, take).len() as u64,
            };
            all.push((&take.from, held, count, uses));
        }
        let lasts = all.into_iter().filter(|(.., uses)| *uses > 0);
        let lasts = lasts.map(|(_, held, asks, uses)| {
            (held.saturating_sub(asks)).saturating_mul(ONE) / uses + 1
        });
        lasts.min().unwrap_or(u64::MAX)
    }

    /// The things `take` may be of, the first first.
    fn free(&self, plan: &Plan, take: &super::Take) -> Vec<(InstanceId, u64)> {
        let kept: Vec<InstanceId> = plan.tool.into_iter().chain(self.job.1).collect();
        let from = (&self.sim.world.bank, &kept[..]);
        let least = self.least(take.item);
        let free = free_instances(&self.sim, from, take.item, least, take.way);
        free.into_iter().map(|(_, id, n)| (id, n)).collect()
    }

    /// The least quality the work asks of `item`.
    fn least(&self, item: ItemId) -> Option<Ql> {
        let content = &self.sim.content;
        let inputs = projects::inputs(content, &self.sim.world, content.actions.get(self.job.0));
        inputs.iter().find_map(|input| match input {
            Input::Item {
                item: own, min_ql, ..
            } => (*own == item).then_some(*min_ql)?,
            Input::Tag { tag, min_ql, .. } => {
                let tagged = content.items_with_tag.get(tag)?;
                tagged.contains(&item).then_some(*min_ql)?
            }
        })
    }

    /// How many attempts until what is made fills the bank, or the part or the stretch
    /// being built is done.
    fn fits(&self, def: &ActionDef, plan: &Plan, chance: u64) -> u64 {
        let (content, world) = (&*self.sim.content, &self.sim.world);
        // Of `n` successes, one more than what is left over takes them.
        let tries = |n: u64| (n.saturating_mul(ONE).saturating_sub(self.hit)).div_ceil(chance);
        if let Some(project) = def.project {
            let row = content.projects.get(project);
            let done = world.projects.going.get(&project).map_or(0, |p| p.done);
            let part = row.part_at(done);
            let left = part.map_or(1, |(at, set)| row.parts[at].pieces - set);
            return tries(left.into()).max(1);
        }
        if content.road_of(plan.action).is_some() {
            let says = roads::forecast(&self.sim, plan.action, plan);
            // The loads the stretch still takes.
            let loads = says.map_or(1, |says| mul_div(says.attempts, chance, ONE));
            return tries(loads).max(1);
        }
        let single = |item: ItemId| !content.items.get(item).stack;
        let outs = def.outputs.iter().filter(|o| single(o.item));
        let takes: u64 = outs.map(|o| u64::from(o.count.0.max(o.count.1))).sum();
        let gives = plan.takes.iter().map(|t| match &t.from {
            Source::Instances(ids) => ids.len() as u64,
            Source::Stack(_) => 0,
        });
        let net = takes.saturating_sub(gives.sum());
        let free = u64::from(world.bank.free(content));
        match (free / takes.max(1)).checked_sub(1) {
            Some(more) if net > 0 => tries(more * takes / net + 1).max(1),
            _ if net > 0 => 1,
            _ => u64::MAX,
        }
    }

    /// `steps` pass, with a fire that burns `burning` after them.
    fn passes(&mut self, steps: u64, burning: Option<(ProjectId, fires::Burning)>) {
        time::advance_by(&mut self.sim, steps, &mut Discard);
        self.out.steps = self.out.steps.saturating_add(steps);
        if let Some((station, burning)) = burning
            && let Some(fire) = self.sim.world.projects.fires.get_mut(&station)
        {
            fire.burning = Some(burning);
        }
    }

    /// `n` attempts of `plan` are done: what they use, bring, teach and wear. Says
    /// whether they finished what is built.
    fn does(&mut self, def: &ActionDef, plan: &Plan, (n, chance): (u64, u64)) -> bool {
        let content = std::sync::Arc::clone(&self.sim.content);
        for take in &plan.takes {
            let each = each_uses(def, take.count, chance, plan.refund);
            let owed = self.owed.get(&take.item).copied().unwrap_or(0);
            let used = n.saturating_mul(each).saturating_add(owed);
            self.owed.insert(take.item, used % ONE);
            match &take.from {
                Source::Stack(key) if key.is_plain() => {
                    self.sim.world.bank.take_as(*key, used / ONE, take.way);
                }
                Source::Stack(_) => {}
                Source::Instances(_) => {
                    for (id, n) in first(self.free(plan, take), used / ONE) {
                        self.sim.world.bank.instances.remove_many(id, n);
                    }
                }
            }
        }
        self.hit = self.hit.saturating_add(n.saturating_mul(chance));
        let hits = self.hit / ONE;
        self.hit %= ONE;
        self.out.attempts = self.out.attempts.saturating_add(n);
        let built = self.brings(def, plan, hits);

        let world = &mut self.sim.world;
        let length = |n: u64| {
            let steps = n.saturating_mul(plan.steps.into());
            u32::try_from(steps).unwrap_or(u32::MAX)
        };
        let missed = n.saturating_sub(hits);
        for (success, n) in [(true, hits.min(n)), (false, missed)] {
            if n > 0 {
                learn(&content, world, plan, (success, length(n)), &mut Discard);
            }
        }
        let known = world.familiarity.entry(plan.action).or_insert(0);
        *known = known.saturating_add(u32::try_from(n).unwrap_or(u32::MAX));
        let clothes = wardrobe::worn(&content, world, def);
        let used = plan.tool.into_iter().chain(clothes);
        let used: Vec<InstanceId> = used
            .map(|id| gear::wear(&content, world, id, length(n), &mut Discard))
            .collect();
        for _ in 0..MOST {
            let steps = improve::upkeep(&mut self.sim, used.iter().copied(), &mut Discard);
            if steps == 0 {
                break;
            }
            self.passes(steps.into(), None);
        }
        built
    }

    /// What `hits` successes of `plan` bring, in the bank or where it is built; says
    /// whether that is finished.
    fn brings(&mut self, def: &ActionDef, plan: &Plan, hits: u64) -> bool {
        let content: &Content = &self.sim.content;
        let world = &mut self.sim.world;
        let ql = Ql(u32::midpoint(plan.ql.0.0, plan.ql.1.0));
        for _ in 0..hits {
            if let Some(project) = def.project {
                if projects::set_piece(content, world, project, ql, &mut Discard) {
                    return true;
                }
            } else if content.road_of(plan.action).is_some() {
                let ql = weighted(&plan.takes).unwrap_or_default();
                roads::lay(content, world, plan.action, ql, &mut Discard);
            } else {
                break;
            }
        }
        for (at, out) in def.outputs.iter().enumerate() {
            let each = u64::from(out.count.0) + u64::from(out.count.1);
            let mut milli = mul_div(hits * each * 500, out.chance.0.into(), ONE);
            let stack = content.items.get(out.item).stack;
            if stack {
                milli += mul_div(milli, plan.double.0.into(), ONE);
            }
            if at == 0 {
                self.milli = self.milli.saturating_add(milli);
            }
            let count = milli.div_ceil(1_000);
            let sells = autosell::sells_all(content, world, plan.action, out.item, plan.ql.1);
            if sells {
                // It never comes to the bank.
            } else if count > 0 && stack {
                world.bank.put(out.item, Rarity::Common, count, ql);
            } else {
                let thing = Instance::new(out.item, ql);
                world.bank.instances.add(&thing, count);
            }
        }
        self.out.made = (self.milli + 500) / 1_000;
        false
    }
}
