//! `Plan`: one attempt's numbers, pure, shared by the rules and the UI's
//! cards (`docs/architecture.md` §9.1). A card is built from `Sim::plan`,
//! and a completion rolls with the plan of the attempt that just ended, so
//! a card can never promise a chance, a time or a quality the rules don't
//! roll.

use std::collections::{BTreeMap, BTreeSet};

use crate::allow::{self, Taker};
use crate::autosell;
use crate::bank_cmd;
use crate::body;
use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input, Need};
use crate::farm;
use crate::fires::{self, Fuel};
use crate::gear;
use crate::grove;
use crate::ids::{ActionId, InstanceId, ItemId, SkillId};
use crate::improve::{self, RestorePlan, UpgradePlan};
use crate::kitchen;
use crate::lessons;
use crate::loot;
use crate::mods;
use crate::projects;
use crate::ranch;
use crate::rarity;
use crate::rarity::pass::{self, Help};
use crate::refusal::Refusal;
use crate::roads;
use crate::sim::Sim;
use crate::state::{Bank, Pick, Rarity, StackKey, Until, Way, World};
use crate::units::{Chance, Mult, Pts, Ql, Steps, mul_div};
use crate::veins::{self, Vein};

use super::check::{self, Parts, ToolInHand};
use super::gain::{self, Basis, Lesson};
use super::ware::{self, WarePlan};
use super::{familiarity, quality, tools};

/// Steps in an hour of play.
const HOUR: u128 = 3_600 * Steps::PER_SECOND as u128;

/// One attempt's numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The action.
    pub action: ActionId,
    /// The effective skill.
    pub eff: Pts,
    /// The action's difficulty.
    pub difficulty: Pts,
    /// Effective skill minus difficulty, in millionths of a point.
    pub margin: i64,
    /// The chance of success.
    pub chance: Chance,
    /// This attempt's length.
    pub steps: u32,
    /// Its length with what only speeds it up ([`ActionDef::without`]), used now or not.
    pub quick: u32,
    /// The lowest and highest quality a success makes.
    pub ql: (Ql, Ql),
    /// What a success gains.
    pub gain: Pts,
    /// What a failure gains.
    pub gain_fail: Pts,
    /// The skill expected per hour at this chance and length.
    pub gain_per_hour: Pts,
    /// The outputs expected per hour, times 1,000.
    pub made_per_hour_milli: u64,
    /// The gain-rating pips, 1 to 5.
    pub stars: u8,
    /// The tool it uses: the one picked, or the best owned of the kind.
    pub tool: Option<InstanceId>,
    /// Which stacks and instances the inputs come from, and their quality:
    /// one for each input there is enough of, in the inputs' order.
    pub takes: Vec<Take>,
    /// It is done without its inputs, which only speed it up ([`ActionDef::without`]):
    /// there are too few, or the work under way uses none.
    pub without: bool,
    /// Why it can't run now, in the order a start refuses (empty: it can).
    pub missing: Vec<Refusal>,
    /// The upgrade step this attempt is, when it works on an item's quality.
    pub upgrade: Option<UpgradePlan>,
    /// What this attempt brings back, when its item is worn.
    pub restore: Option<RestorePlan>,
    /// The job on a plot this attempt is.
    pub plot: Option<farm::Job>,
    /// The effective skill's parts, for the breakdown.
    pub parts: Parts,
    /// The tool's quality (0 without one).
    pub tool_ql: Ql,
    /// The tool's tool skill.
    pub tool_skill: Option<SkillId>,
    /// The familiarity level.
    pub familiarity: Pts,
    /// The quality a success aims at.
    pub target: Ql,
    /// The shares of `target` a success's quality falls between.
    pub spread: (Mult, Mult),
    /// The quality the tool's rarity, its metal and the ware add to that.
    pub more_ql: Ql,
    /// The ware it uses, which is held ([`ActionDef::ware`]).
    pub ware: Option<WarePlan>,
    /// The chance a success brings double: what it gathers, or a stack it
    /// makes, cuts from a corpse or harvests (`Target::Double`).
    pub double: Chance,
    /// The chance a success uses nothing up (`Target::Refund`, and what a tool's
    /// metal gives where one single thing is made or built).
    pub refund: Chance,
    /// The vein it is mined from.
    pub vein: Option<Vein>,
    /// In the grove, what this attempt does.
    pub grove: Option<grove::Due>,
    /// What the rare units picked for it do.
    pub rare: Help,
    /// What lights the fire the station needs as the attempt starts, where none
    /// burns there.
    pub fuel: Option<Fuel>,
    /// What a success and a failure gain without the tool's help: the
    /// parent, characteristics and tool skill take their shares of it.
    pub pre_tool: (Pts, Pts),
}

/// What one input takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    /// The item.
    pub item: ItemId,
    /// Where its units come from.
    pub from: Source,
    /// How many.
    pub count: u32,
    /// Their average quality.
    pub ql: Ql,
    /// Which units of a stack they are.
    pub way: Way,
}

/// Where an input's units come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// One stack.
    Stack(StackKey),
    /// Instances of an item that doesn't stack (a tool's head), one unit
    /// each, in the order the action takes them.
    Instances(Vec<InstanceId>),
}

impl Plan {
    /// The quality a success makes, from the completion's raw draw `x`.
    #[must_use]
    pub fn made(&self, x: u32) -> Ql {
        quality::roll(self.target, self.spread, x).add_capped(self.more_ql)
    }
}

impl Sim {
    /// The plan of one attempt of `action` now (`target` for the actions
    /// that work on an item). Refuses an id this content doesn't have
    /// (`Unknown`) and the kind whose system hasn't landed (`NotYet`);
    /// every other reason it can't run is in `missing`.
    pub fn plan(&self, action: ActionId, target: Option<InstanceId>) -> Result<Plan, Refusal> {
        self.plan_until(action, target, Until::Forever)
    }

    /// [`plan`](Self::plan) for work that goes on `until` then: one that goes
    /// no further than a thing's best never upgrades it.
    pub fn plan_until(
        &self,
        action: ActionId,
        target: Option<InstanceId>,
        until: Until,
    ) -> Result<Plan, Refusal> {
        self.plan_job((action, target, until), &[])
    }

    /// [`plan`](Self::plan) of a job that takes the rare units `rare` first
    /// and fills up with plain ones.
    pub fn plan_with(&self, action: ActionId, rare: &[(Holding, u32)]) -> Result<Plan, Refusal> {
        self.plan_job((action, None, Until::Due), rare)
    }

    /// The plan of the next job of a round, by the system whose work it is.
    fn round(&self, action: ActionId, def: &ActionDef, until: Until) -> Option<Plan> {
        if farm::plans(&self.content, action) {
            return Some(farm::plan(self, action, def, until));
        }
        grove::tends(&self.content, def).then(|| grove::plan(self, action, def))
    }

    /// Every plan there is.
    pub(crate) fn plan_job(
        &self,
        job: (ActionId, Option<InstanceId>, Until),
        rare: &[(Holding, u32)],
    ) -> Result<Plan, Refusal> {
        let mut plan = self.plan_unlit(job, rare)?;
        // The fire the station needs takes only what the work itself leaves.
        match fires::next(self, plan.action, &plan.takes) {
            Some(Ok(fuel)) => plan.fuel = Some(fuel),
            Some(Err(why)) => plan.missing.push(why),
            None => {}
        }
        Ok(plan)
    }

    /// [`Sim::plan_job`] without the fire of the station.
    fn plan_unlit(
        &self,
        (action, target, until): (ActionId, Option<InstanceId>, Until),
        rare: &[(Holding, u32)],
    ) -> Result<Plan, Refusal> {
        if action.0 >= self.content.actions.len() {
            return Err(Refusal::Unknown);
        }
        let content: &Content = &self.content;
        let world = &self.world;
        let core = &content.tuning.core;
        let def = content.actions.get(action);
        if let Some(plan) = self.round(action, def, until) {
            return Ok(plan);
        }
        match def.kind {
            ActionKind::Improve => {
                return Ok(improve::plan(self, action, def, target, until));
            }
            // Its system's ticket.
            ActionKind::Enchant => return Err(Refusal::NotYet),
            _ => {}
        }
        let inputs = projects::inputs(content, world, def);
        let mut missing = Vec::new();
        if let Some(t) = target
            && !world.bank.instances.contains_key(&t)
        {
            missing.push(Refusal::NoTarget);
        }
        missing.extend(self.barred(def));
        let built = def
            .project
            .and_then(|p| projects::barred(content, world, p));
        missing.extend(built.or_else(|| roads::barred(content, world, action)));
        let at = gear::Work::At(action);
        let best = |kind| gear::best_tool(content, world, &world.bank, (kind, at));
        let tool = def.tool.as_ref().and_then(|u| best(u.kind));
        if let Some(u) = &def.tool
            && u.need == Need::Required
            && tool.is_none()
        {
            missing.push(Refusal::NoTool(u.kind));
        }
        let vein = veins::at(world, action);
        if def.vein.is_some() && vein.is_none() {
            missing.push(Refusal::Rule(veins::REFUSED_NO_VEIN));
        }
        if def
            .seeks
            .is_some_and(|mine| veins::at(world, mine).is_some())
        {
            missing.push(Refusal::Rule(veins::REFUSED_OPEN));
        }
        let hand = tool.map(|(id, ql)| check::in_hand(content, &world.bank, id, ql));
        let mut bank = in_reach(content, &world.bank, inputs);
        // The tool in hand and the item worked on are never used up.
        let kept: Vec<InstanceId> = tool.map(|(id, _)| id).into_iter().chain(target).collect();
        let work = (action, def, inputs);
        let found = takes_or_without(self, work, (&kept, rare), &mut bank, &mut missing);
        let (without, takes) = (found.is_none(), found.unwrap_or_default());
        let help = pass::help(content, &world.bank, def, rare);

        let tool_ql = hand.map_or(Ql::ZERO, |t| t.ql);
        let burns = def.kind == ActionKind::Burn;
        let pace = Pace::of(def, tool_ql, without);
        let plan = attempt(self, action, hand, def.difficulty, pace);
        let average = weighted(&takes).map(|q| q.add_capped(help.ql));
        let aim = match vein {
            Some(v) => core.ql_from_skill.at(i64::from(plan.eff.0)).min(v.cap),
            None => quality::target(core, def, plan.eff, average, tool_ql),
        };
        let second = vein.map_or(0, |_| veins::second(content, world).0);
        let most = Chance::ONE.0 / 2;
        let double = Chance(plan.double.0.saturating_add(second).min(most));
        let spread = quality::spread(core, def, plan.familiarity);
        let room = Room::of((content, world), action, &takes);
        let (ware, more_ql, ql) = room.bettered((self, action), plan.more_ql, (aim, spread));
        if !room.holds(def, ql) {
            missing.push(Refusal::BankFull);
        }
        if burns {
            // It is loaded: a full bank lets it wait, a full station doesn't.
            missing = projects::loadable(self, action).err().into_iter().collect();
        }
        let mut plan = Plan {
            ql,
            made_per_hour_milli: {
                // Of a full load, every unit comes out.
                let units = projects::room_of(self, def);
                let chance = if burns { Chance::ONE } else { plan.chance };
                let made = made_per_hour_milli(&room, def, chance, (plan.steps, ql));
                twice(made.saturating_mul(units), double)
            },
            takes,
            without,
            missing,
            target: aim,
            spread,
            more_ql,
            ware,
            double,
            vein,
            rare: help,
            ..plan
        };
        ranch::work::shape(content, world, action, &mut plan);
        Ok(plan)
    }

    /// The requirements and the station `def` lacks.
    pub(crate) fn barred(&self, def: &ActionDef) -> Vec<Refusal> {
        let locked = self.first_unmet(&def.requires);
        let station = def.station.filter(|&p| !self.has_station(p));
        locked
            .map(|req| Refusal::Locked(req.clone()))
            .into_iter()
            .chain(station.map(Refusal::NoStation))
            .collect()
    }
}

/// How long an attempt takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pace {
    /// The action's time, at the speed of a tool of this quality.
    Tool(Ql),
    /// The same, and this many times as long.
    Slowed(Ql, Mult),
    /// These steps, whatever the skill.
    Fixed(u32),
}

impl Pace {
    /// That of `def` with a tool of `ql`, `without` what only speeds it up or not.
    fn of(def: &ActionDef, ql: Ql, without: bool) -> Pace {
        match def.without {
            _ if def.kind == ActionKind::Burn => Pace::Fixed(def.time),
            Some(by) if without => Pace::Slowed(ql, by),
            _ => Pace::Tool(ql),
        }
    }
}

/// `steps` this many times as long.
#[must_use]
pub fn slowed(steps: u32, by: Mult) -> u32 {
    u32::try_from(by.apply(steps.into())).unwrap_or(u32::MAX)
}

/// How likely an attempt is, and what that comes from.
pub(crate) struct Odds {
    /// The level of familiarity.
    fam: Pts,
    /// The parts of the effective skill.
    parts: Parts,
    /// The effective skill.
    eff: Pts,
    /// Effective skill minus difficulty.
    margin: i64,
    /// The chance without the meal and the lasting bonuses.
    unfed: Chance,
    /// The chance.
    pub chance: Chance,
}

/// The odds of one attempt of `action` with `hand` at `difficulty`, helped by `help`.
pub(crate) fn odds(
    (content, world): (&Content, &World),
    action: ActionId,
    hand: Option<ToolInHand>,
    difficulty: Pts,
    help: &mods::Gathered<'_>,
) -> Odds {
    let core = &content.tuning.core;
    let def = content.actions.get(action);
    let fam = familiarity::level(core, familiarity::completions(world, action));
    let parts = Parts::with(content, world, (def, help.iter()), hand, fam);
    let eff = parts.eff();
    let margin = check::margin(eff, difficulty);
    let unfed = check::chance_of(content, world, def, margin);
    let chance = check::fed(content, world, (def, help.iter()), unfed);
    Odds {
        fam,
        parts,
        eff,
        margin,
        unfed,
        chance,
    }
}

/// One attempt of `action` with `hand` at `difficulty`: its chance, length
/// and gains. It makes and takes nothing.
pub(crate) fn attempt(
    sim: &Sim,
    action: ActionId,
    hand: Option<ToolInHand>,
    difficulty: Pts,
    pace: Pace,
) -> Plan {
    let (content, world) = (&*sim.content, &sim.world);
    let core = &content.tuning.core;
    let def = content.actions.get(action);
    let help = mods::Gathered::of(content, world, def, hand.map(|t| t.instance));
    let Odds {
        fam,
        parts,
        eff,
        margin,
        unfed,
        chance,
    } = odds((content, world), action, hand, difficulty, &help);
    let pre_margin = check::margin(parts.pre_tool(), difficulty);
    let pre_chance = check::chance_of(content, world, def, pre_margin);
    // A rare tool's help is a factor of its own, beside the lasting bonuses.
    let tool = hand.and_then(|t| world.bank.instances.get(&t.instance));
    let tier = tool.map_or(Rarity::Common, |tool| tool.rarity);
    let (rare_speed, _) = rarity::gives::tool(content, tier);
    let more_ql = tool.map_or(Ql::ZERO, |tool| gear::more_ql(content, tool));
    let (double, refund) = help.twice_or_back(content, def);
    let quick = match pace {
        Pace::Tool(ql) | Pace::Slowed(ql, _) => {
            let quick = tools::quickness(content, world, def);
            let steps = tools::steps(core, def, eff, ql, fam, quick);
            let steps = mods::faster_by(content, def, help.iter(), steps);
            mods::quicker(steps, (-i64::from(rare_speed.0), 0))
        }
        Pace::Fixed(steps) => steps.max(1),
    };
    let steps = match pace {
        Pace::Slowed(_, by) => slowed(quick, by),
        _ => quick,
    };
    let basis = Basis {
        base_gain: def.base_gain,
        steps,
        skill: parts.skill,
        fail_gain: def
            .fail_gain
            .unwrap_or(content.skills.get(def.skill).fail_gain),
        lesson: Lesson::Work(difficulty),
    };
    let fed = body::gain_mults_by(content, world, mods::gain_by(help.lasting()));
    let gain = |chance, success| gain::per_attempt(core, &basis, chance, success, &fed);
    let (won, lost) = (gain(unfed, true), gain(unfed, false));
    Plan {
        action,
        eff,
        difficulty,
        margin,
        chance,
        steps,
        quick,
        ql: (Ql::ZERO, Ql::ZERO),
        gain: won,
        gain_fail: lost,
        gain_per_hour: an_hour(sim, def.skill, chance, (won, lost), steps),
        made_per_hour_milli: 0,
        stars: gain::stars(core, unfed, parts.skill, basis.lesson),
        tool: hand.map(|t| t.instance),
        takes: Vec::new(),
        without: false,
        missing: Vec::new(),
        upgrade: None,
        restore: None,
        plot: None,
        parts,
        tool_ql: hand.map_or(Ql::ZERO, |t| t.ql),
        tool_skill: hand.and_then(|t| t.skill),
        familiarity: fam,
        target: Ql::ZERO,
        spread: (Mult::ZERO, Mult::ZERO),
        more_ql,
        ware: None,
        double,
        refund,
        vein: None,
        grove: None,
        rare: Help::default(),
        fuel: None,
        pre_tool: (gain(pre_chance, true), gain(pre_chance, false)),
    }
}

/// A copy of what `inputs` can take from `bank`: a pantry holds
/// hundreds of stacks, and a long list plans hundreds of recipes a frame.
fn in_reach(content: &Content, bank: &Bank, inputs: &[Input]) -> Bank {
    let items = inputs.iter().flat_map(|input| match input {
        Input::Item { item, .. } => std::slice::from_ref(item),
        Input::Tag { tag, .. } => content.items_with_tag.get(tag).map_or(&[][..], |i| i),
    });
    Bank {
        stacks: items
            .clone()
            .flat_map(|&item| bank.stacks_of(item))
            .map(|(key, stack)| (key, stack.clone()))
            .collect(),
        instances: bank.instances.only(items),
        splits: BTreeMap::new(),
        bundles: BTreeMap::new(),
        slots: bank.slots,
        // Nothing is put in it.
        best_known: BTreeSet::new(),
    }
}

/// What stops an action that takes units as `pick` says when `lacking`: with
/// one band only, that there are none of that.
pub(crate) fn lacking_in(lacking: Refusal, pick: Pick) -> Refusal {
    match (lacking, pick) {
        (Refusal::NoInputs(item), Pick::Only(band)) => Refusal::NoInputsIn(item, band),
        (Refusal::NoneOf(tag), Pick::Only(band)) => Refusal::NoneIn(tag, band),
        (other, _) => other,
    }
}

/// [`take_inputs`]; none where they only speed the action up ([`ActionDef::without`]) and
/// there are too few, or the work under way uses none.
fn takes_or_without(
    sim: &Sim,
    work: (ActionId, &ActionDef, &[Input]),
    from: (&[InstanceId], &[(Holding, u32)]),
    bank: &mut Bank,
    missing: &mut Vec<Refusal>,
) -> Option<Vec<Take>> {
    let (action, def, _) = work;
    if def.without.is_none() {
        return Some(take_inputs(sim, work, from, bank, missing));
    }
    if sim.world.activity.goes_without(action) {
        return None;
    }
    let mut lacks = Vec::new();
    let takes = take_inputs(sim, work, from, bank, &mut lacks);
    lacks.is_empty().then_some(takes)
}

/// What there is too little of for the next attempt of `action`, which goes on
/// without it; `None` where it is kept for want of room.
pub(super) fn ran_out(sim: &Sim, action: ActionId) -> Option<Refusal> {
    let def = sim.content.actions.get(action);
    let mut bank = in_reach(&sim.content, &sim.world.bank, &def.inputs);
    let mut lacks = Vec::new();
    take_inputs(
        sim,
        (action, def, &def.inputs),
        (&[], &[]),
        &mut bank,
        &mut lacks,
    );
    lacks.into_iter().next()
}

/// Takes the `inputs` of the action `def` from `bank` (a copy), in order, the
/// units the player picked for it first (`PlaySettings::pick`): an item input the
/// highest quality stack holding enough (or the best instances, for an
/// item that doesn't stack), a tag input the pinned stack while it
/// qualifies, else the highest quality (for gathering, praying and casting, the plainest)
/// of what the player lets it use ([`crate::allow`]).
/// The `rare` units the player picked go in first, each a take of its own. A missing input goes to `missing`
/// (once each).
fn take_inputs(
    sim: &Sim,
    (action, def, inputs): (ActionId, &ActionDef, &[Input]),
    (kept, rare): (&[InstanceId], &[(Holding, u32)]),
    bank: &mut Bank,
    missing: &mut Vec<Refusal>,
) -> Vec<Take> {
    let mut takes = Vec::with_capacity(inputs.len());
    let pick = sim.world.settings.pick(action);
    let places = if rare.is_empty() {
        Vec::new()
    } else if let Some(places) = pass::places(&sim.content, bank, def, rare) {
        places
    } else {
        missing.push(Refusal::Rule(pass::REFUSED_NO_PLACE));
        return takes;
    };
    for (at, input) in inputs.iter().enumerate() {
        let picks = places.get(at).map_or(&[][..], |p| p);
        let mut short = false;
        for take in picks.iter().map(|&(what, n)| of_rare(bank, what, n)) {
            match take {
                Some(take) => takes.push(take),
                None => short = true,
            }
        }
        if short {
            missing.push(Refusal::Rule(pass::REFUSED_NO_PLACE));
        }
        let had: u32 = picks.iter().map(|(_, n)| *n).sum();
        let (Input::Item { count, .. } | Input::Tag { count, .. }) = *input;
        let Some(count) = count.checked_sub(had).filter(|n| *n > 0) else {
            continue;
        };
        let (picked, lacking) = match *input {
            Input::Item { item, min_ql, .. } => {
                let picked = if sim.content.items.get(item).stack {
                    let asks = (u64::from(count), min_ql);
                    let found = bank.pick_item_as(item, asks, pick);
                    found.map(|(key, way)| of_stack(bank, key, count, way))
                } else {
                    let asks = (count, min_ql);
                    instances_of(sim, (bank, kept), item, asks, pick)
                };
                (picked, Refusal::NoInputs(item))
            }
            Input::Tag { tag, min_ql, .. } => {
                let rule = allow::rule(&sim.content, &sim.world, Taker::Action(action), tag);
                // What a dish is tried with was put in by the player.
                let tried = !kitchen::knows(&sim.content, &sim.world, action);
                let pin = sim.world.settings.pin(action, tag);
                let pin = pin.filter(|key| tried || rule.may(key.item));
                // The quality of bait or of a candle at a prayer changes little:
                // the plainest goes first.
                let kind = def.kind;
                let plain = matches!(
                    kind,
                    ActionKind::Gather | ActionKind::Pray | ActionKind::Enchant
                );
                let plain = plain && pin.is_none() && min_ql.is_none();
                let found = if plain {
                    let key = bank.pick_plainest(&sim.content, &rule, u64::from(count));
                    key.map(|key| (key, Pick::Worst.into()))
                } else {
                    let asks = (u64::from(count), min_ql);
                    bank.pick_tag_as(&rule, asks, pin, pick)
                };
                let stack = found.map(|(key, way)| of_stack(bank, key, count, way));
                let pinned = found.is_some_and(|(key, _)| Some(key) == pin);
                let tagged = sim.content.items_with_tag.get(&tag);
                let instances = tagged
                    .into_iter()
                    .flatten()
                    .filter(|&&i| !pinned && !sim.content.items.get(i).stack && rule.may(i))
                    .filter_map(|&i| instances_of(sim, (bank, kept), i, (count, min_ql), pick));
                // A stack before instances of the same quality, then the
                // lowest item.
                let picked = stack
                    .into_iter()
                    .chain(instances)
                    .reduce(|best, t| match pick {
                        Pick::Worst | Pick::Only(_) if t.ql < best.ql => t,
                        Pick::Best if t.ql > best.ql => t,
                        _ => best,
                    });
                // Looking for why goes over the bank: only where there is too little.
                let lacking = match picked {
                    Some(_) => Refusal::NoneOf(tag),
                    None => rule.lacking(&sim.world.bank, pick),
                };
                (picked, lacking)
            }
        };
        let Some(take) = picked else {
            missing.push(lacking_in(lacking, pick));
            continue;
        };
        match &take.from {
            Source::Stack(key) => {
                bank.take_as(*key, u64::from(take.count), take.way);
            }
            Source::Instances(ids) => {
                for id in ids {
                    bank.instances.remove(id);
                }
            }
        }
        takes.push(take);
    }
    takes
}

/// Takes `count` units of the rare `what` out of `bank`, if it holds them.
fn of_rare(bank: &mut Bank, what: Holding, count: u32) -> Option<Take> {
    match what {
        Holding::Stack(key) => {
            if bank.count(key) < u64::from(count) {
                return None;
            }
            let take = of_stack(bank, key, count, Pick::Best);
            bank.take(key, u64::from(count));
            Some(take)
        }
        Holding::Instance(id) => {
            let one = bank.instances.remove(&id)?;
            Some(Take {
                item: one.item,
                from: Source::Instances(vec![id]),
                count: 1,
                ql: one.ql,
                way: Pick::Best.into(),
            })
        }
    }
}

/// `count` units of the stack of `key`, which holds them, as `pick` takes
/// them.
pub(crate) fn of_stack(bank: &Bank, key: StackKey, count: u32, way: impl Into<Way>) -> Take {
    let way = way.into();
    let ql = bank.peek(key, u64::from(count), way);
    Take {
        item: key.item,
        from: Source::Stack(key),
        count,
        ql,
        way,
    }
}

/// The instances of `item` in `bank` at or above `min_ql` that `way` may
/// take, the first taken first: by quality, then the lowest `InstanceId`. Never one that is
/// `kept`, locked, worn or worked on, and never a rare one. With how many each is.
pub(crate) fn free_instances(
    sim: &Sim,
    (bank, kept): (&Bank, &[InstanceId]),
    item: ItemId,
    min_ql: Option<Ql>,
    way: Way,
) -> Vec<(Ql, InstanceId, u64)> {
    let may = |ql: Ql| way.holds(ql) && min_ql.is_none_or(|min| ql >= min);
    let held = bank.instances.of_with(item);
    let mut free: Vec<(Ql, InstanceId, u64)> = held
        .filter(|(_, i, _)| !i.locked && may(i.ql) && i.rarity == Rarity::Common)
        .filter(|(id, _, _)| !bank_cmd::in_use(&sim.world, *id))
        .map(|(id, i, n)| (i.ql, id, n - u64::from(kept.contains(&id))))
        .filter(|&(_, _, n)| n > 0)
        .collect();
    free.sort_unstable_by_key(|&(ql, id, _)| {
        let place = if way.best_first {
            u32::MAX - ql.0
        } else {
            ql.0
        };
        (place, id)
    });
    free
}

/// The first `count` of [`free_instances`].
fn instances_of(
    sim: &Sim,
    from: (&Bank, &[InstanceId]),
    item: ItemId,
    (count, min_ql): (u32, Option<Ql>),
    pick: Pick,
) -> Option<Take> {
    let way = Way::from(pick);
    let free = free_instances(sim, from, item, min_ql, way);
    let units = free.iter().flat_map(|&(ql, id, n)| {
        std::iter::repeat_n((ql, id), usize::try_from(n).unwrap_or(usize::MAX))
    });
    let picked: Vec<_> = units.take(usize::try_from(count).ok()?).collect();
    if picked.len() < usize::try_from(count).ok()? {
        return None;
    }
    let sum: u64 = picked.iter().map(|(ql, _)| u64::from(ql.0)).sum();
    let avg = sum.checked_div(u64::from(count)).unwrap_or(0);
    Some(Take {
        item,
        from: Source::Instances(picked.iter().map(|(_, id)| *id).collect()),
        count,
        ql: Ql(u32::try_from(avg).unwrap_or(u32::MAX)),
        way,
    })
}

/// The weighted average quality of `takes`, floored; none without inputs.
pub(crate) fn weighted(takes: &[Take]) -> Option<Ql> {
    let units: u64 = takes.iter().map(|t| u64::from(t.count)).sum();
    let sum: u64 = takes
        .iter()
        .map(|t| u64::from(t.count) * u64::from(t.ql.0))
        .sum();
    sum.checked_div(units)
        .map(|q| Ql(u32::try_from(q).unwrap_or(u32::MAX)))
}

/// The room in a bank once an attempt's takes are out of it.
struct Room<'a> {
    content: &'a Content,
    bank: &'a Bank,
    /// The stacks used up whole.
    spent: BTreeSet<StackKey>,
    /// The slots that frees.
    freed: u64,
    /// The world, and the work: what it sells as it is made takes no slot.
    of: (&'a World, ActionId),
}

impl<'a> Room<'a> {
    fn of(
        (content, world): (&'a Content, &'a World),
        action: ActionId,
        takes: &[Take],
    ) -> Room<'a> {
        let bank = &world.bank;
        let mut spent: BTreeMap<StackKey, u64> = BTreeMap::new();
        for take in takes {
            if let Source::Stack(key) = &take.from {
                *spent.entry(*key).or_default() += u64::from(take.count);
            }
        }
        spent.retain(|key, n| bank.stack(*key).is_some_and(|s| s.count <= *n && !s.locked));
        let slotted = spent.keys().filter(|key| !content.in_pantry(key.item));
        let freed = slotted.count() as u64;
        Room {
            content,
            bank,
            spent: spent.into_keys().collect(),
            freed,
            of: (world, action),
        }
    }

    /// The ware `action` uses, the quality that and `more` add to what is made
    /// aiming at `aim` with `spread`, and the range then. A ware never fills the bank:
    /// where only what is made without it has room, it isn't used. A load takes one for
    /// each unit that has its room when it is done: where neither the worst nor the best
    /// would, none in between does.
    fn bettered(
        &self,
        (sim, action): (&Sim, ActionId),
        more: Ql,
        (aim, spread): (Ql, (Mult, Mult)),
    ) -> (Option<WarePlan>, Ql, (Ql, Ql)) {
        let def = self.content.actions.get(action);
        let (lo, hi) = quality::range(aim, spread);
        let with = |more: Ql| (lo.add_capped(more), hi.add_capped(more));
        let ware = ware::plan(self.content, self.bank, def).filter(|ware| {
            if def.kind == ActionKind::Burn {
                let better = with(more.add_capped(ware.adds));
                let plain = with(more);
                let freed = || projects::freed_by_load(sim, action);
                return [(plain.0, better.0), (plain.1, better.1)]
                    .into_iter()
                    .any(|qls| ware::fits(self.content, self.bank, def, qls, freed));
            }
            self.holds(def, with(more.add_capped(ware.adds))) || !self.holds(def, with(more))
        });
        let adds = ware.map_or(Ql::ZERO, |ware| ware.adds);
        let more = more.add_capped(adds);
        (ware, more, with(more))
    }

    /// Whether `n` more slots are free.
    fn slots(&self, n: u64) -> bool {
        let more = n.saturating_sub(self.freed);
        self.bank.has_slots(self.content, more)
    }

    /// The stacks that `item` made in the range `ql` goes in and that need a
    /// slot of their own.
    fn new_keys(&self, item: ItemId, ql: (Ql, Ql)) -> Vec<StackKey> {
        let mut keys = Vec::new();
        let (world, action) = self.of;
        let tier = |ql| self.bank.tier_of(item, ql);
        // The best that goes in the same stack.
        let split = self.bank.splits.get(&item);
        let split = split.filter(|_| tier(ql.0) != tier(ql.1));
        let low = split.map_or(ql.1, |line| Ql(line.0.saturating_sub(1)));
        for (ql, most) in [(ql.0, low), (ql.1, ql.1)] {
            if autosell::sells_all(self.content, world, action, item, most) {
                continue;
            }
            let key = StackKey {
                item,
                rarity: Rarity::Common,
                tier: self.bank.tier_of(item, ql),
            };
            let kept = self.bank.stacks.contains_key(&key) && !self.spent.contains(&key);
            if !kept && !self.content.in_pantry(item) && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    /// Whether some of `item` can come in: in a stack of
    /// either tier.
    fn takes(&self, item: ItemId, ql: (Ql, Ql)) -> bool {
        if !self.content.items.get(item).stack {
            return true;
        }
        let tiers = [ql.0, ql.1].map(|q| self.bank.tier_of(item, q));
        let tiers = if tiers[0] == tiers[1] { 1 } else { 2 };
        self.new_keys(item, ql).len() < tiers || self.slots(1)
    }

    /// Whether what a success of `def` brings in the range `ql` fits. Every output
    /// counts at its most, whatever its chance, and a stack in both tiers its
    /// quality range reaches, so a completion never half-applies. Work that passes
    /// things by ([`ActionDef::passes_by`]) needs room for one of all it can give.
    fn holds(&self, def: &ActionDef, ql: (Ql, Ql)) -> bool {
        if def.passes_by() {
            let mut outs = def.outputs.iter();
            let table = def.extra.map(|table| self.content.loot.get(table));
            let mut rows = table
                .into_iter()
                .flat_map(|t| t.entries.iter().chain(&t.always));
            return outs.any(|out| self.takes(out.item, ql))
                || rows.any(|row| self.takes(row.item, row.ql.unwrap_or(ql)));
        }
        // Single things take no slot.
        let stacks = def.outputs.iter();
        let stacks = stacks.filter(|out| self.content.items.get(out.item).stack);
        let new = stacks.map(|out| self.new_keys(out.item, ql).len() as u64);
        self.slots(new.fold(0, u64::saturating_add))
    }
}

/// The skill expected per hour: the expected gain of an attempt
/// (`chance x gain + (1 - chance) x gain_fail`) times attempts per hour.
pub(crate) fn per_hour(chance: Chance, gain: Pts, gain_fail: Pts, steps: u32) -> Pts {
    let one = u128::from(Chance::ONE.0);
    let c = u128::from(chance.0);
    let expected = c * u128::from(gain.0) + (one - c) * u128::from(gain_fail.0);
    let per_hour = expected * HOUR / (one * u128::from(steps.max(1)));
    Pts(u32::try_from(per_hour).unwrap_or(u32::MAX))
}

/// [`per_hour`] of `skill`, with its lessons, which no attempt's own gain has
/// yet (`gain::award` adds them).
pub(crate) fn an_hour(
    sim: &Sim,
    skill: SkillId,
    chance: Chance,
    (won, lost): (Pts, Pts),
    steps: u32,
) -> Pts {
    let bare = per_hour(chance, won, lost, steps);
    lessons::hourly(&sim.content, &sim.world, skill, bare)
}

/// `made`, and as much again as the chance `double` gives.
fn twice(made: u64, double: Chance) -> u64 {
    made.saturating_add(mul_div(made, double.0.into(), Chance::ONE.0.into()))
}

/// The outputs expected per hour, times 1,000: over every output, the
/// chance of success times its own chance times its average count, times
/// attempts per hour. Work that only finds counts its finds. What has no `room`
/// and is passed by doesn't count, unless nothing has.
fn made_per_hour_milli(
    room: &Room<'_>,
    def: &ActionDef,
    chance: Chance,
    (steps, ql): (u32, (Ql, Ql)),
) -> u64 {
    let one = u128::from(Chance::ONE.0);
    let c = u128::from(chance.0);
    let all = !def.passes_by() || !room.holds(def, ql);
    let twice_units: u128 = def
        .outputs
        .iter()
        .filter(|o| all || room.takes(o.item, ql))
        .map(|o| u128::from(o.chance.0) * (u128::from(o.count.0) + u128::from(o.count.1)))
        .sum();
    if let (true, Some(table)) = (def.only_finds(), def.extra) {
        let table = room.content.loot.get(table);
        let each = loot::average_milli(table, |row| {
            all || room.takes(row.item, row.ql.unwrap_or(ql))
        });
        let milli = c * u128::from(each) * HOUR / (one * u128::from(steps.max(1)));
        return u64::try_from(milli).unwrap_or(u64::MAX);
    }
    let milli = c * twice_units * HOUR * 1_000 / (2 * one * one * u128::from(steps.max(1)));
    u64::try_from(milli).unwrap_or(u64::MAX)
}
