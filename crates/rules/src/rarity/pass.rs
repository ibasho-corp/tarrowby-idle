//! Using rare material (ticket 0234, `docs/design/quality.md` §7): the player
//! picks what goes in, reads the chance, and does it once.
//!
//! ```text
//! units    = every unit the job uses but fuel
//! factor   = 80% to fit parts together (the product keeps the rarity of one
//!            of them), else 20%
//! chance t = factor x units of tier t / units
//! ```
//!
//! One draw of `rng.rarity` a try, against Fabled, then Masterwork, then Rare,
//! so a tier comes out as it went in or not at all, and one thing at most. A
//! try that fails keeps every rare unit and is made again; the first that
//! works uses them up, and the work it took the place of goes on.
//!
//! Whatever comes out, the job teaches more and turns out better by its rare
//! units ([`help`]).
//!
//! Two things make the chance a certainty: a rare unit of the one part whose rarity the
//! product keeps, where the job takes exactly one ([`one_part`]: a pickaxe's head, not its
//! shaft, nor a mail shirt's links), and a unit of a sure material ([`super::sure`]).

use serde::{Deserialize, Serialize};

use crate::bank_cmd;
use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::event::{Event, Sink};
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::kitchen;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, Rarity, StackKey, Until, World};
use crate::units::{Chance, Pts, Ql, mul_div};
use crate::work::gain::{self, Basis, Gains, Lesson};
use crate::work::{self, Plan, check};

use super::{gives_rare, place, sure};

/// Units of rare things picked for a job.
pub type Picked = Vec<(Holding, u32)>;

/// The text key of a pick that doesn't go in the job.
pub const REFUSED_NO_PLACE: &str = "refused.no_place_for_rare";
/// The tag of what is burnt: it makes no part of a thing.
// check-text: not player text, a tag
pub(crate) const FUEL: &str = "fuel";
/// The steps of a lesson taught at the skill it starts at: five minutes.
const SLICE: u32 = 5 * 60 * 60;

/// What the player asks of rare things.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RareCmd {
    /// Does `action` with these units of rare stacks and rare single things,
    /// until it works once.
    Use {
        /// What to make.
        action: ActionId,
        /// What goes in, and how many of each.
        with: Picked,
    },
    /// Uses a wishbone up to make this single thing one tier rarer.
    Raise(InstanceId),
}

/// Applies `cmd`: a pick the bank lacks is `Unknown`; one that is common,
/// locked, in use or has no place in the job is a `Rule` refusal.
pub(crate) fn apply(sim: &mut Sim, cmd: &RareCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let (action, with) = match cmd {
        RareCmd::Use { action, with } => (action, with),
        RareCmd::Raise(id) => return raise(sim, *id, sink),
    };
    if action.0 >= sim.content.actions.len() {
        return Err(Refusal::Unknown);
    }
    let bank = &sim.world.bank;
    for (what, n) in with {
        let (held, rarity, locked) = match what {
            Holding::Stack(key) => {
                let stack = bank.stack(*key).ok_or(Refusal::Unknown)?;
                (stack.count, key.rarity, stack.locked)
            }
            Holding::Instance(id) => {
                let one = bank.instances.get(id).ok_or(Refusal::Unknown)?;
                if bank_cmd::in_use(&sim.world, *id) {
                    return Err(Refusal::Rule("refused.in_use"));
                }
                (1, one.rarity, one.locked)
            }
        };
        if locked {
            return Err(Refusal::Rule("refused.locked"));
        }
        if rarity == Rarity::Common || u64::from(*n) > held {
            return Err(Refusal::Rule(REFUSED_NO_PLACE));
        }
    }
    let def = sim.content.actions.get(*action);
    if with.is_empty() || places(&sim.content, bank, def, with).is_none() {
        return Err(Refusal::Rule(REFUSED_NO_PLACE));
    }
    if !kitchen::knows(&sim.content, &sim.world, *action) {
        return Err(Refusal::Rule(kitchen::NOT_LEARNED));
    }
    work::begin_with(sim, (*action, None, Until::Due), with.clone(), sink)
}

/// The tag of what makes a thing rarer for certain: a wishbone.
// check-text: not player text, a tag
const WISHBONE: &str = "wishbone";
/// The text key of a wishbone asked for with none held.
pub const REFUSED_NO_WISHBONE: &str = "refused.no_wishbone";
/// The text key of a wishbone for a thing as rare as one makes it.
pub const REFUSED_RAISED: &str = "refused.raised";

/// Whether `item` is a wishbone: it is used, never sold.
#[must_use]
pub fn is_wishbone(content: &Content, item: ItemId) -> bool {
    let tag = content.tags.get(WISHBONE);
    tag.is_some_and(|tag| content.items.get(item).tags.contains(&tag))
}

/// The wishbone used next, if an unlocked one is held.
#[must_use]
pub fn wishbone(content: &Content, bank: &Bank) -> Option<StackKey> {
    // By the items that are one: the bank page asks for each slot of each frame.
    let bones = content.items_with_tag.get(&content.tags.get(WISHBONE)?)?;
    let mut held = bones.iter().flat_map(|&bone| bank.stacks_of(bone));
    let free = held.find(|(_, s)| s.count > 0 && !s.locked);
    free.map(|(key, _)| key)
}

/// The tier a wishbone makes the single thing `id`, or why it can't: it is
/// locked, or as rare already as the tuning's `raise_to`.
pub fn raised(sim: &Sim, id: InstanceId) -> Result<Rarity, Refusal> {
    let bank = &sim.world.bank;
    let held = bank.instances.get(&id).ok_or(Refusal::Unknown)?;
    if held.locked {
        return Err(Refusal::Rule("refused.raise_locked"));
    }
    let next = match held.rarity {
        Rarity::Common => Rarity::Rare,
        Rarity::Rare => Rarity::Supreme,
        Rarity::Supreme | Rarity::Fantastic => Rarity::Fantastic,
    };
    if held.rarity == Rarity::Fantastic || next > sim.content.tuning.rarity.raise_to {
        return Err(Refusal::Rule(REFUSED_RAISED));
    }
    Ok(next)
}

/// `RareCmd::Raise`: a wishbone is used up, and the thing is a tier rarer, in
/// use or not.
fn raise(sim: &mut Sim, id: InstanceId, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let tier = raised(sim, id)?;
    let bone = wishbone(&sim.content, &sim.world.bank);
    let key = bone.ok_or(Refusal::Rule(REFUSED_NO_WISHBONE))?;
    sim.world.bank.take(key, 1);
    sink.push(Event::Used { key, count: 1 });
    super::raise_to(&mut sim.world, id, tier, sink);
    Ok(())
}

/// The item `what` is, if `bank` has it.
#[must_use]
pub fn item_of(bank: &Bank, what: Holding) -> Option<ItemId> {
    match what {
        Holding::Stack(key) => Some(key.item),
        Holding::Instance(id) => bank.instances.get(&id).map(|i| i.item),
    }
}

/// The rarity of `what`.
#[must_use]
pub fn tier_of(bank: &Bank, what: Holding) -> Rarity {
    match what {
        Holding::Stack(key) => key.rarity,
        Holding::Instance(id) => super::gives::tier_of(bank, id),
    }
}

/// Whether `input` is burnt: its units are no part of what is made.
fn is_fuel(content: &Content, input: &Input) -> bool {
    matches!(input, Input::Tag { tag, .. } if content.tags.name(*tag) == FUEL)
}

/// How many units `input` takes.
const fn count(input: &Input) -> u32 {
    match input {
        Input::Item { count, .. } | Input::Tag { count, .. } => *count,
    }
}

/// Whether `what` is a sure material.
fn is_sure(content: &Content, bank: &Bank, what: Holding) -> bool {
    item_of(bank, what).is_some_and(|item| sure::is_sure(content, item))
}

/// Whether `what` can be one of the units of `input`; a sure material, in the place of
/// one.
fn fits(content: &Content, bank: &Bank, input: &Input, what: Holding) -> bool {
    let Some(item) = item_of(bank, what) else {
        return false;
    };
    let ql = match what {
        Holding::Stack(key) => bank.stack(key).map_or(Ql::ZERO, crate::state::Stack::ql),
        Holding::Instance(id) => bank.instances.get(&id).map_or(Ql::ZERO, |i| i.ql),
    };
    let (kind, least) = match input {
        Input::Item {
            item: own, min_ql, ..
        } => (*own == item, min_ql),
        Input::Tag { tag, min_ql, .. } => (content.items.get(item).tags.contains(tag), min_ql),
    };
    let kind = if sure::is_sure(content, item) {
        sure::stands_for(content, item, input)
    } else {
        kind
    };
    kind && !is_fuel(content, input) && least.is_none_or(|least| ql >= least)
}

/// Whether a job of `def` can take rare units: what makes something, or cuts
/// up a corpse.
fn takes(def: &ActionDef) -> bool {
    matches!(def.kind, ActionKind::Make | ActionKind::Butcher) && gives_rare(def)
}

/// The most units of `what`, rare, one job of `def` can take: 0 for a job it
/// has no place in.
#[must_use]
pub fn most(content: &Content, bank: &Bank, def: &ActionDef, what: Holding) -> u32 {
    if !takes(def) {
        return 0;
    }
    let held = match what {
        Holding::Stack(key) => u32::try_from(bank.count(key)).unwrap_or(u32::MAX),
        Holding::Instance(_) => 1,
    };
    let inputs = def.inputs.iter();
    let inputs = inputs.filter(|i| fits(content, bank, i, what)).map(count);
    let room = inputs.fold(0, u32::saturating_add).min(held);
    if is_sure(content, bank, what) {
        room.min(u32::from(sure::makes_one(content, def)))
    } else {
        room
    }
}

/// Which of `with` each input of `def` takes: an input fills up with what
/// fits before the next one looks. `None` when some have no place, which is so
/// for a second unit of sure material, and for any where the job makes no single thing.
#[must_use]
pub fn places(
    content: &Content,
    bank: &Bank,
    def: &ActionDef,
    with: &[(Holding, u32)],
) -> Option<Vec<Picked>> {
    if with.is_empty() {
        return Some(vec![Vec::new(); def.inputs.len()]);
    }
    if !takes(def) {
        return None;
    }
    let mut left: Picked = with.to_vec();
    let of_sure = with.iter().filter(|(w, _)| is_sure(content, bank, *w));
    let sures = of_sure.fold(0u32, |all, (_, n)| all.saturating_add(*n));
    if sures > u32::from(sure::makes_one(content, def)) {
        return None;
    }
    // It may have more than one place, so it takes what the others leave.
    left.sort_by_key(|(what, _)| is_sure(content, bank, *what));
    // An input that names one item first: what goes there goes nowhere else.
    let mut order: Vec<usize> = (0..def.inputs.len()).collect();
    order.sort_by_key(|&i| matches!(def.inputs[i], Input::Tag { .. }));
    let mut out = vec![Vec::new(); def.inputs.len()];
    for i in order {
        let input = &def.inputs[i];
        let mut room = count(input);
        for (what, n) in &mut left {
            let take = room.min(*n);
            if take == 0 || !fits(content, bank, input, *what) {
                continue;
            }
            let one = matches!(what, Holding::Instance(_));
            let take = if one { 1 } else { take };
            out[i].push((*what, take));
            *n = if one { 0 } else { *n - take };
            room -= take;
        }
    }
    left.iter().all(|(_, n)| *n == 0).then_some(out)
}

/// Whether `def` fits parts together: what it makes keeps the rarity of one
/// of its inputs.
#[must_use]
pub fn fitted(content: &Content, def: &ActionDef) -> bool {
    kept(content, def).is_some()
}

/// The part whose rarity what `def` makes keeps, if it is made of it.
fn kept(content: &Content, def: &ActionDef) -> Option<ItemId> {
    let product = content.items.get(def.outputs.first()?.item);
    let part = product.keeps_rarity_of?;
    def.uses_up(content, part).then_some(part)
}

/// The part whose tier passes for certain in a job of `def`: the one whose rarity the
/// product keeps, where it takes exactly one unit of it.
#[must_use]
pub fn one_part(content: &Content, def: &ActionDef) -> Option<ItemId> {
    kept(content, def).filter(|&part| def.units_of(content, part) == 1)
}

/// The chance each tier (Rare, Masterwork, Fabled) is passed on by a job of
/// `units` units, `rares` of them of each tier. Big projects use the same.
#[must_use]
pub fn passes(content: &Content, rares: [u32; 3], units: u32, fitted: bool) -> [Chance; 3] {
    let tuning = &content.tuning.rarity;
    let factor = if fitted {
        tuning.pass_fitted.0
    } else {
        tuning.pass_material.0
    };
    rares.map(|n| {
        let by = mul_div(factor.0.into(), n.into(), units.max(1).into());
        Chance(u32::try_from(by).unwrap_or(u32::MAX)).min(Chance::ONE)
    })
}

/// What rare units do for a job.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Help {
    /// The chance each tier is passed on.
    pub passes: [Chance; 3],
    /// The work they teach as much as, in steps.
    pub lesson: u32,
    /// The quality they add to the materials' average.
    pub ql: Ql,
}

/// What `with` does for a job of `def`.
#[must_use]
pub fn help(content: &Content, bank: &Bank, def: &ActionDef, with: &[(Holding, u32)]) -> Help {
    if with.is_empty() {
        return Help::default();
    }
    let parts = def.inputs.iter().filter(|i| !is_fuel(content, i));
    let units = parts.map(count).fold(0, u32::saturating_add);
    let mut rares = [0u32; 3];
    let (mut lesson, mut ql) = (0u32, 0u64);
    let one_part = one_part(content, def);
    let (mut certain, mut least) = (false, None);
    for &(what, n) in with {
        let tier = tier_of(bank, what);
        let (Some(at), Some(gives)) = (place(tier), super::gives::of(content, tier)) else {
            continue;
        };
        if is_sure(content, bank, what) {
            certain = true;
        } else {
            rares[at] = rares[at].saturating_add(n);
            if item_of(bank, what).is_some_and(|item| Some(item) == one_part) {
                least = Some(at);
            }
        }
        lesson = lesson.saturating_add(gives.lesson.0.clamp_u32().saturating_mul(n));
        ql += u64::from(gives.lesson_ql.0.0) * u64::from(n);
    }
    let mut passes = passes(content, rares, units, fitted(content, def));
    if let Some(at) = least {
        passes = at_least(passes, at);
    }
    if certain {
        passes = sure::odds(content, passes);
    }
    Help {
        passes,
        lesson,
        ql: Ql(u32::try_from(ql / u64::from(units.max(1))).unwrap_or(u32::MAX)),
    }
}

/// `passes` where the tier at `least` comes for certain: a higher one keeps its chance,
/// and a lower one never comes.
fn at_least(passes: [Chance; 3], least: usize) -> [Chance; 3] {
    let mut rest = Chance::ONE.0;
    let mut out = [Chance::ZERO; 3];
    for at in (least..out.len()).rev() {
        let own = if at == least { rest } else { passes[at].0 };
        out[at] = Chance(own.min(rest));
        rest -= out[at].0;
    }
    out
}

/// The tier the raw draw `x` passes on, if any: Fabled first.
#[must_use]
pub fn roll(passes: [Chance; 3], x: u32) -> Option<Rarity> {
    let [rare, supreme, fantastic] = passes;
    let mut sum = Chance::ZERO;
    let tiers = [
        (fantastic, Rarity::Fantastic),
        (supreme, Rarity::Supreme),
        (rare, Rarity::Rare),
    ];
    tiers.into_iter().find_map(|(chance, tier)| {
        sum = Chance(sum.0.saturating_add(chance.0));
        crate::luck::ppb_hit(x, sum).then_some(tier)
    })
}

/// Teaches what `steps` more of the work of `plan` would, successes and
/// failures at their average, with no meal and no Rested. It is worked out
/// anew every five minutes, for a skill that rises learns slower, and stops
/// at the tuning's most.
pub(crate) fn teach(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    steps: u32,
    sink: &mut dyn Sink,
) {
    let core = &content.tuning.core;
    let def = content.actions.get(plan.action);
    let fail_gain = def.fail_gain;
    let fail_gain = fail_gain.unwrap_or(content.skills.get(def.skill).fail_gain);
    let most = content.tuning.rarity.lesson_most.0;
    let limit = world.skill(def.skill).add_capped(most);
    let before = check::margin(plan.parts.pre_tool(), plan.difficulty);
    let mut left = steps;
    while left > 0 {
        let now = world.skill(def.skill);
        if now >= limit {
            return;
        }
        let slice = left.min(SLICE);
        left -= slice;
        let basis = Basis {
            base_gain: def.base_gain,
            steps: slice,
            skill: now,
            fail_gain,
            lesson: Lesson::Work(plan.difficulty),
        };
        let rose = now.diff(plan.parts.skill);
        let average = |margin: i64| {
            let chance = check::chance_of(content, world, def, margin.saturating_add(rose));
            let one = u64::from(Chance::ONE.0);
            let of = |success, share: u64| {
                let gain = gain::uncapped(core, &basis, chance, success, &[]);
                mul_div(gain.0.into(), share, one)
            };
            let won = u64::from(chance.0);
            let both = of(true, won) + of(false, one - won);
            Pts(u32::try_from(both).unwrap_or(u32::MAX))
        };
        let gains = Gains {
            skill: average(plan.margin).min(Pts(limit.0 - now.0)),
            pre_tool: average(before),
            lesson: basis.lesson,
        };
        if gains.skill == Pts::ZERO {
            return;
        }
        gain::award(content, world, def.skill, plan.tool_skill, gains, sink);
    }
}
