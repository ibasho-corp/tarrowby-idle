//! Fires and the stations work is done at (ticket 0336): which station
//! serves a piece of work, what it gives there, and the fire in it.
//!
//! **Serving.** Work names the station it needs. A station built that `serves`
//! its skill can do it as well (an oven serves the Baking tab of Cooking, which
//! else bakes at the campfire): it is done where it brings the most ([`at`]), and gets what the
//! grade there `helps` with ([`helps`], one source of `mods::for_work`). Work that needs no station gets nothing from one.
//!
//! **Fires.** The player picks a fuel for a station with a hearth
//! ([`feed`]); nothing lights one unasked, and work goes on as well as ever
//! without. While the character works there it burns a unit at a time, live or
//! away, and only then. Work beside it is faster by its heat, or by the most
//! the station's grade can use. A unit is taken as an attempt starts
//! ([`stoke`]), so an attempt's length never changes under way, and no clock
//! of its own ends one. With none left the fire goes out, says so once, and
//! work goes on; it lights again when that fuel is back.
//!
//! **A station that needs a fire** ([`needs`]: the forge) has no work without
//! one. It burns any log by itself, of the wood worth least first, those the
//! player switched off for every taker left out, as a log or as fuel; the fuel
//! picked goes before them while there is any. With none to spare the work
//! can't start, or stops. A fire is lit from what the work's own recipe leaves
//! ([`next`]). Work that takes fuel itself, as smelting and upgrading do, is
//! done over that and needs no fire besides ([`rests`]): only the fuel picked for the station burns then, as it
//! would where none is needed.
//!
//! ```text
//! a unit lasts   burns x (50% + quality%) x (100% + skill%)      floored once
//! faster by      min(the fuel's heat, the grade's)
//! ```

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::allow::{self, Off, Taker};
use crate::command::Holding;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input};
use crate::event::{Event, Sink, StopReason};
use crate::gear;
use crate::ids::{ActionId, InstanceId, ItemId, ProjectId, TagId};
use crate::mods::{self, Modifier, Op, Sel, Target};
use crate::projects::{self, ProjectEvent};
use crate::refusal::Refusal;
use crate::save::dto::{Loader, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, Bank, Pick, Rarity, StackKey, Until, World};
use crate::units::{Chance, Mult, Pts, Ql, mul_div};
use crate::wardrobe;
use crate::work::check::{self, Parts, ToolInHand};
use crate::work::gain::Gains;
use crate::work::{Source, Take};
use crate::work::{familiarity, tools};

/// The text key of a fuel refused at a station with no hearth, or of a thing
/// that doesn't burn.
pub const REFUSED_NO_FIRE: &str = "refused.no_fire";

/// The fire of a station.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fire {
    /// The fuel the player picked, if any.
    pub feed: Option<ItemId>,
    /// The unit burning.
    pub burning: Option<Burning>,
    /// Whether it went out for want of fuel, which was said.
    pub out: bool,
}

/// A unit of fuel burning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burning {
    /// The fuel.
    pub item: ItemId,
    /// Its heat.
    pub heat: Mult,
    /// Work until it is gone.
    pub left: Countdown,
}

/// An action, what it is done to, and until when.
type Job = (ActionId, Option<InstanceId>, Until);

/// What feeds a fire next: a stack, and how many units of it the work leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fuel {
    /// The stack.
    pub key: StackKey,
    /// The units over what the work itself takes.
    pub spare: u64,
}

/// The tag of what a station that needs a fire burns unasked.
#[must_use]
pub fn basic(content: &Content) -> Option<TagId> {
    content.tags.get(&content.tuning.fires.basic)
}

/// Every log a station that needs a fire burns unasked, each with the choice that
/// has it switched off, if one has: off as a log or as fuel is off.
pub fn logs<'a>(
    content: &'a Content,
    world: &'a World,
) -> impl Iterator<Item = (ItemId, Option<TagId>)> + Clone + 'a {
    let log = basic(content);
    let rule = |tag| allow::rule(content, world, Taker::Hearth, tag);
    let rules = [content.tags.get(&content.tuning.fires.tag), log].map(|tag| tag.map(rule));
    let all = log.map_or(&[][..], |log| allow::fits(content, log)).iter();
    let all = all.copied().filter(|&i| fuel(content, i).is_some());
    all.map(move |i| {
        let mut both = rules.iter().flatten();
        let off = both.find(|rule| rule.fits(i) && !rule.may(i));
        (i, off.map(|rule| rule.tag))
    })
}

/// Whether no work is done at station `p` without a fire.
#[must_use]
pub fn needs(content: &Content, p: ProjectId) -> bool {
    let station = content.projects.get(p).station.as_ref();
    station.is_some_and(|s| s.needs_fire)
}

/// Whether `def` can't be done at `p` without a fire: the station needs one, and
/// the work brings no fuel of its own, as a recipe with fuel in it does, and
/// upgrading, which heats a thing with one of its steps.
fn must(content: &Content, def: &ActionDef, p: ProjectId) -> bool {
    let fuel = |i: &Input| matches!(i, Input::Tag { tag, .. } if allow::for_all(content, *tag));
    let brings = || def.kind == ActionKind::Improve || def.inputs.iter().any(fuel);
    needs(content, p) && !brings()
}

/// Whether `def` is work that can't be done without a fire at its station, whatever
/// stands and burns now.
#[must_use]
pub fn asks(content: &Content, def: &ActionDef) -> bool {
    def.station.is_some_and(|p| must(content, def, p))
}

/// Whether the fire of `p` stays out of `def`, which brings its own fuel: none was
/// picked for a station that needs one. What burns there waits for other work.
fn rests(content: &Content, world: &World, def: &ActionDef, p: ProjectId) -> bool {
    let picked = || {
        world
            .projects
            .fires
            .get(&p)
            .is_some_and(|f| f.feed.is_some())
    };
    needs(content, p) && !must(content, def, p) && !picked()
}

/// The station whose fire the work `def` needs; none for work that goes on
/// without one or brings its own fuel.
#[must_use]
pub fn needed(content: &Content, world: &World, def: &ActionDef) -> Option<ProjectId> {
    // Most work names no such station, and asks no more.
    let named = def.station?;
    if !must(content, def, named) {
        return None;
    }
    let p = at(content, world, def)?;
    (needs(content, p) && hearth(content, world, p).is_some()).then_some(p)
}

/// What feeds the fire `action` needs once it is lit anew, over what `takes`
/// take, or why nothing does. None for work that needs no fire and while one
/// burns.
#[must_use]
pub fn next(sim: &Sim, action: ActionId, takes: &[Take]) -> Option<Result<Fuel, Refusal>> {
    let (content, world) = (&*sim.content, &sim.world);
    let p = needed(content, world, content.actions.get(action))?;
    let fire = world.projects.fires.get(&p);
    let burns = fire
        .and_then(|f| f.burning)
        .is_some_and(|b| !b.left.ready());
    (!burns).then(|| feeds(content, world, (&world.bank, Some(p)), takes))
}

/// What of the bank feeds the fire station `p` needs next, or why nothing does.
pub fn feeding(content: &Content, world: &World, p: ProjectId) -> Result<Fuel, Refusal> {
    feeds(content, world, (&world.bank, Some(p)), &[])
}

/// The log such a fire takes with no fuel picked, or why there is none.
pub fn any_log(content: &Content, world: &World) -> Result<Fuel, Refusal> {
    feeds(content, world, (&world.bank, None), &[])
}

/// What of `bank` feeds the fire a station needs, over what `takes` take: the
/// fuel picked for `p`, else any log.
fn feeds(
    content: &Content,
    world: &World,
    (bank, p): (&Bank, Option<ProjectId>),
    takes: &[Take],
) -> Result<Fuel, Refusal> {
    let of = |item: ItemId| {
        let held = bank.stacks_of(item);
        let held = held.filter(|(key, s)| key.rarity == Rarity::Common && !s.locked);
        let left = held.filter_map(|(key, s)| {
            let own = takes.iter().filter(|t| t.from == Source::Stack(key));
            // Of one band only, the rest of the stack doesn't count.
            let own = own.map(|t| (s.count_of(t.way), u64::from(t.count)));
            let own = own.reduce(|a, b| (a.0.min(b.0), a.1 + b.1));
            let spare = own.map_or(s.count, |(held, asks)| held.saturating_sub(asks));
            (spare > 0).then_some((s.ql(), Fuel { key, spare }))
        });
        left.min_by_key(|(ql, fuel)| (*ql, fuel.key))
            .map(|(_, f)| f)
    };
    let picked = p.and_then(|p| world.projects.fires.get(&p)?.feed);
    if let Some(fuel) = picked.and_then(of) {
        return Ok(fuel);
    }
    let Some(log) = basic(content) else {
        return Err(Refusal::Rule(REFUSED_NO_FIRE));
    };
    let all = logs(content, world);
    let logs = all.clone().filter(|(_, off)| off.is_none()).map(|(i, _)| i);
    let logs = logs.filter_map(|i| Some((content.items.get(i).value, i, of(i)?)));
    if let Some((.., fuel)) = logs.min_by_key(|&(value, item, _)| (value, item)) {
        return Ok(fuel);
    }
    let barred = all.clone().filter_map(|(i, off)| Some((off?, i)));
    let held = barred
        .clone()
        .map(|(tag, i)| (allow::free(bank, i, Pick::Worst), tag, i));
    let most = held.max_by_key(|&(n, _, i)| (n, std::cmp::Reverse(i)));
    let every = barred.count() == all.count();
    Err(match most {
        Some((_, tag, _)) if every => Refusal::NoFuel(tag, Some(Off::All)),
        Some((1.., tag, item)) => Refusal::NoFuel(tag, Some(Off::Held(item))),
        _ => Refusal::NoFuel(log, None),
    })
}

/// The stations the work `def` can be done at: the one it names, and every
/// built one that serves it. None for work that needs none.
fn all_at(content: &Content, world: &World, def: &ActionDef) -> Vec<ProjectId> {
    let Some(named) = def.station else {
        return Vec::new();
    };
    let serving = world.projects.built.keys().filter_map(|&p| {
        let station = content.projects.get(p).station.as_ref();
        // Few do: which grade stands is asked of those alone.
        let station = station.filter(|station| station.serves(def))?;
        let stands = projects::grade(content, world, station.of).is_some_and(|(top, _)| top == p);
        stands.then_some(station.of)
    });
    let mut all: Vec<ProjectId> = serving.filter(|&p| p != named).collect();
    if all.is_empty() || projects::grade(content, world, named).is_some() {
        all.push(named);
    }
    all
}

/// The station the work `def` is done at: of all it can be done at, the one
/// that brings the most an hour, then the one that helps the skill most. So
/// one more station only ever adds. None for work that needs none.
#[must_use]
pub fn at(content: &Content, world: &World, def: &ActionDef) -> Option<ProjectId> {
    let all = all_at(content, world, def);
    if all.len() < 2 {
        return all.first().copied();
    }
    let own = Own::of(content, world, def);
    let rated = all.into_iter().map(|p| (own.at(content, world, p), p));
    let best = rated.reduce(|a, b| if b.0.beats(a.0) { b } else { a });
    best.map(|(_, p)| p)
}

/// What a job brings at a station: `made` in `steps`, by a skill of `eff`.
#[derive(Clone, Copy)]
struct Rate {
    made: u128,
    steps: u32,
    eff: Pts,
}

impl Rate {
    fn beats(self, other: Rate) -> bool {
        let mine = self.made * u128::from(other.steps);
        let its = other.made * u128::from(self.steps);
        (mine, self.eff) > (its, other.eff)
    }
}

/// What a job of some work comes to wherever it is done.
struct Own<'a> {
    def: &'a ActionDef,
    mods: Vec<(&'a Modifier, i64)>,
    /// What the tool's metal gives.
    metal: Vec<(&'a Modifier, i64)>,
    tool: Option<ToolInHand>,
    fam: Pts,
    quick: Mult,
}

impl<'a> Own<'a> {
    fn of(content: &'a Content, world: &'a World, def: &'a ActionDef) -> Own<'a> {
        let tool = def.tool.as_ref();
        let done = content.actions.names.get(&def.id);
        let at = done.map_or(gear::Work::Of(def.skill), gear::Work::At);
        let tool = tool.and_then(|t| gear::best_tool(content, world, &world.bank, (t.kind, at)));
        let done = done.map_or(0, |a| familiarity::completions(world, a));
        let lasting = mods::lasting(content, world);
        Own {
            def,
            mods: lasting.chain(wardrobe::mods(content, world, def)).collect(),
            metal: gear::tool_mods(content, &world.bank, tool.map(|t| t.0)).collect(),
            tool: tool.map(|(id, ql)| check::in_hand(content, &world.bank, id, ql)),
            fam: familiarity::level(&content.tuning.core, done),
            quick: tools::quickness(content, world, def),
        }
    }

    /// The same at station `p`, by the fire it has or could have.
    fn at(&self, content: &Content, world: &World, p: ProjectId) -> Rate {
        let def = self.def;
        let heat = could_burn(content, world, (def, p)).map_or(0, |heat| i64::from(heat.0));
        let own = self.mods.iter().copied();
        let own = own.chain(grade_helps(content, world, p));
        let others: Vec<_> = own.chain(std::iter::once((&HEAT, heat))).collect();
        let mods = || others.iter().chain(&self.metal).copied();
        let parts = Parts::with(content, world, (def, mods()), self.tool, self.fam);
        let eff = parts.eff();
        let margin = check::margin(eff, def.difficulty);
        let chance = check::chance_of(content, world, def, margin);
        let chance = check::fed(content, world, (def, mods()), chance);
        let ql = self.tool.map_or(Ql::ZERO, |t| t.ql);
        let core = &content.tuning.core;
        let steps = tools::steps(core, def, eff, ql, self.fam, self.quick);
        let (more, _) = mods::twice_or_back(content, def, &others, &self.metal);
        let made = u128::from(Chance::ONE.0) + u128::from(more.0);
        Rate {
            made: u128::from(chance.0) * made,
            steps: mods::faster_by(content, def, mods(), steps),
            eff,
        }
    }
}

/// The heat of the fire station `p` has, or lights for the next job.
fn could_burn(content: &Content, world: &World, (def, p): (&ActionDef, ProjectId)) -> Option<Mult> {
    if rests(content, world, def, p) {
        return None;
    }
    let hearth = hearth(content, world, p)?;
    let fire = world.projects.fires.get(&p).copied();
    if must(content, def, p) {
        // An attempt under way has the fire it began with, burnt down or not.
        let burning = fire.and_then(|f| f.burning).map(|b| b.heat);
        let next = || {
            let next = feeding(content, world, p).ok()?;
            Some(fuel(content, next.key.item)?.0)
        };
        return Some(burning.or_else(next)?.min(hearth));
    }
    let fire = fire?;
    let burning = fire.burning.filter(|b| !b.left.ready()).map(|b| b.heat);
    let next = || {
        let item = fire.feed?;
        projects::plainest(&world.bank, item)?;
        Some(fuel(content, item)?.0)
    };
    Some(burning.or_else(next)?.min(hearth))
}

/// What the grade of station `p` that stands helps with, each modifier with
/// its times.
fn grade_helps<'a>(
    content: &'a Content,
    world: &World,
    p: ProjectId,
) -> impl Iterator<Item = (&'a Modifier, i64)> + use<'a> {
    let own = projects::grade(content, world, p).and_then(|(top, _)| {
        let ql = world.projects.built.get(&top)?;
        let station = content.projects.get(top).station.as_ref()?;
        Some((&station.helps, projects::station_times(*ql)))
    });
    own.into_iter()
        .flat_map(|(mods, n)| mods.iter().map(move |m| (m, n)))
}

/// The most heat station `p` can use as it stands; none without a hearth.
#[must_use]
pub fn hearth(content: &Content, world: &World, p: ProjectId) -> Option<Mult> {
    let heat = projects::station(content, world, p)?.heat;
    (heat > Mult::ZERO).then_some(heat)
}

/// How hot `item` burns and for how long a unit at quality 50 does; `None`
/// for what doesn't burn. One with the tag of fuels and no numbers of its own
/// burns as a log does.
#[must_use]
pub fn fuel(content: &Content, item: ItemId) -> Option<(Mult, u32)> {
    let def = content.items.get(item);
    let tuning = &content.tuning.fires;
    let plain = || {
        let tagged = def.tags.iter().any(|&t| content.tags.name(t) == tuning.tag);
        tagged.then_some((tuning.heat, tuning.burns))
    };
    let own = def.fuel.map(|f| (f.heat, f.burns));
    own.or_else(plain).filter(|_| def.stack)
}

/// How long a unit of `item` of quality `ql` burns in this world, in steps of
/// work; `None` for what doesn't burn.
#[must_use]
pub fn lasts(content: &Content, world: &World, item: ItemId, ql: Ql) -> Option<u32> {
    let (_, burns) = fuel(content, item)?;
    let skill = content.tuning.fires.skill.as_ref();
    let skill = skill.and_then(|s| content.skills.names.get(s));
    let skill = skill.map_or(0, |s| u64::from(world.skill(s).0) / 10_000);
    let one = u64::from(Mult::SCALE);
    let by_ql = one / 2 + u64::from(ql.0 / 100);
    let steps = mul_div(u64::from(burns), by_ql * (one + skill), one * one);
    Some(u32::try_from(steps).unwrap_or(u32::MAX).max(1))
}

/// What makes work faster by one ten-thousandth: counted once for each of the
/// heat's.
static HEAT: Modifier = Modifier {
    target: Target::Speed(Sel::All),
    op: Op::Pct(-1),
};

/// What burns in station `p` now, and how much faster work there is by it.
#[must_use]
pub fn lit(content: &Content, world: &World, p: ProjectId) -> Option<(Burning, Mult)> {
    let burning = world.projects.fires.get(&p)?.burning?;
    Some((burning, burning.heat.min(hearth(content, world, p)?)))
}

/// What the station that serves `def` gives it, each modifier with its times:
/// the grade's `helps`, then its fire's heat; where work needs one, that of the
/// fire it would have.
pub(crate) fn helps<'a>(
    content: &'a Content,
    world: &'a World,
    def: &ActionDef,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let station = at(content, world, def);
    let own = station.map(|p| grade_helps(content, world, p));
    let heat = station.and_then(|p| {
        if must(content, def, p) {
            return could_burn(content, world, (def, p));
        }
        let lit = lit(content, world, p).filter(|_| !rests(content, world, def, p));
        lit.map(|(_, heat)| heat)
    });
    let own = own.into_iter().flatten();
    own.chain(heat.map(|heat| (&HEAT, i64::from(heat.0))))
}

/// `ProjectCmd::Feed`: what `station` burns from now on, the unit alight
/// first; nothing for no fire, or for any log where work needs one.
pub(crate) fn feed(sim: &mut Sim, station: ProjectId, item: Option<ItemId>) -> Result<(), Refusal> {
    let content = &sim.content;
    if hearth(content, &sim.world, station).is_none() {
        return Err(Refusal::Rule(REFUSED_NO_FIRE));
    }
    if let Some(item) = item {
        if item.0 >= content.items.len() {
            return Err(Refusal::Unknown);
        }
        if fuel(content, item).is_none() {
            return Err(Refusal::Rule(REFUSED_NO_FIRE));
        }
    }
    let fire = sim.world.projects.fires.entry(station).or_default();
    fire.feed = item;
    fire.out = false;
    if fire.burning.is_none() && item.is_none() {
        sim.world.projects.fires.remove(&station);
    }
    Ok(())
}

/// Sees to the fire of the station that serves the job, as an attempt of it
/// starts: the unit burnt down is gone, and the next is lit.
pub(crate) fn stoke(sim: &mut Sim, job: Job, rare: &[(Holding, u32)], sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    let def = content.actions.get(job.0);
    if let Some(p) = needed(&content, &sim.world, def) {
        return keep_lit(sim, p, (job, rare), sink);
    }
    let world = &mut sim.world;
    if world.projects.fires.is_empty() {
        return;
    }
    let Some(station) = at(&content, world, def) else {
        return;
    };
    if rests(&content, world, def, station) {
        return;
    }
    // The fire the work leaves because its fuel is gone is out as well.
    for p in all_at(&content, world, def) {
        let fire = world.projects.fires.get_mut(&p).filter(|_| p != station);
        let Some(fire) = fire.filter(|f| f.burning.is_some_and(|b| b.left.ready())) else {
            continue;
        };
        fire.burning = None;
        match fire.feed {
            Some(fuel) if projects::plainest(&world.bank, fuel).is_none() => {
                fire.out = true;
                sink.push(Event::Project(ProjectEvent::Out { station: p, fuel }));
            }
            Some(_) => {}
            None => {
                world.projects.fires.remove(&p);
            }
        }
    }
    let hot = hearth(&content, world, station).is_some();
    let Some(mut fire) = world.projects.fires.get(&station).copied() else {
        return;
    };
    if fire.burning.is_some_and(|b| b.left.ready()) {
        fire.burning = None;
    }
    if let (None, Some(item), true) = (fire.burning, fire.feed, hot) {
        let next = projects::plainest(&world.bank, item).filter(|_| to_spare(sim, def, item));
        let world = &mut sim.world;
        let ql = next.and_then(|key| world.bank.stacks.get(&key)?.peek(1, Pick::Worst));
        let burns = ql.and_then(|ql| lasts(&content, world, item, ql));
        if let (Some(key), Some(burns), Some((heat, _))) = (next, burns, fuel(&content, item)) {
            world.bank.take_as(key, 1, Pick::Worst);
            sink.push(Event::Used { key, count: 1 });
            let left = Countdown::new(burns);
            fire.burning = Some(Burning { item, heat, left });
            fire.out = false;
        } else if !fire.out {
            fire.out = true;
            let out = ProjectEvent::Out {
                station,
                fuel: item,
            };
            sink.push(Event::Project(out));
        }
    }
    let fires = &mut sim.world.projects.fires;
    if fire == Fire::default() {
        fires.remove(&station);
    } else {
        fires.insert(station, fire);
    }
}

/// [`stoke`] of station `p`, which `job` needs a fire at. With nothing that burns
/// it stays out, which stops the work.
fn keep_lit(
    sim: &mut Sim,
    p: ProjectId,
    (job, rare): (Job, &[(Holding, u32)]),
    sink: &mut dyn Sink,
) {
    let mut fire = sim.world.projects.fires.get(&p).copied();
    let burning = fire.and_then(|f| f.burning);
    if burning.is_some_and(|b| !b.left.ready()) {
        return;
    }
    // What the attempt takes is left alone.
    let next = sim.plan_job(job, rare).ok().and_then(|plan| plan.fuel);
    let mut fire = fire.take().unwrap_or_default();
    fire.burning = None;
    if let Some(Fuel { key, .. }) = next {
        let world = &mut sim.world;
        let stack = world.bank.stacks.get(&key);
        let ql = stack.and_then(|s| s.peek(1, Pick::Worst));
        let burns = ql.and_then(|ql| lasts(&sim.content, world, key.item, ql));
        if let (Some(burns), Some((heat, _))) = (burns, fuel(&sim.content, key.item)) {
            world.bank.take_as(key, 1, Pick::Worst);
            sink.push(Event::Used { key, count: 1 });
            let left = Countdown::new(burns);
            let item = key.item;
            fire.burning = Some(Burning { item, heat, left });
        }
    }
    // Of the fuel picked it says once that there is no more.
    let lit = fire.burning.map(|b| b.item);
    match fire.feed {
        Some(fuel) if lit != Some(fuel) => {
            if lit.is_some() && !fire.out {
                fire.out = true;
                let out = ProjectEvent::Out { station: p, fuel };
                sink.push(Event::Project(out));
            }
        }
        _ => fire.out = false,
    }
    let fires = &mut sim.world.projects.fires;
    if fire == Fire::default() {
        fires.remove(&p);
    } else {
        fires.insert(p, fire);
    }
}

/// The fire of `n` attempts of `def` begun now, `steps` long each, played ahead: how
/// many of them have one as it is now, and what burns after them. What they
/// burn is taken, but none of what one attempt `takes`. With no fire, all of them
/// have none.
pub(crate) fn ahead(
    sim: &mut Sim,
    def: &ActionDef,
    takes: &[Take],
    (steps, n): (u32, u64),
) -> (u64, Option<(ProjectId, Burning)>) {
    let content = std::sync::Arc::clone(&sim.content);
    let Some(station) = at(&content, &sim.world, def) else {
        return (n, None);
    };
    if rests(&content, &sim.world, def, station) {
        return (n, None);
    }
    let fire = sim.world.projects.fires.get(&station).copied();
    let Some((fire, burning)) = fire.and_then(|f| Some((f, f.burning?))) else {
        return (n, None);
    };
    let last = |burns: u32| u64::from(burns.div_ceil(steps.max(1)).max(1));
    let first = last(burning.left.remaining());
    if n <= first {
        return (n, None);
    }
    let plain = || {
        // Another fuel burns with a heat of its own, which is a round of its own.
        let next = feeds(
            &content,
            &sim.world,
            (&sim.world.bank, Some(station)),
            takes,
        )
        .ok()?;
        let Fuel { key, spare } = (next.key.item == burning.item).then_some(next)?;
        let stack = sim.world.bank.stacks.get(&key)?;
        let ql = stack.peek(1, Pick::Worst)?;
        Some((key, lasts(&content, &sim.world, key.item, ql)?, spare))
    };
    let picked = |item: ItemId| {
        let key = projects::plainest(&sim.world.bank, item)?;
        let stack = sim.world.bank.stacks.get(&key)?;
        let burns = lasts(&content, &sim.world, item, stack.peek(1, Pick::Worst)?)?;
        let held = stack.count.min(spare(sim, def, item));
        (held > 0).then_some((key, burns, held))
    };
    let next = if must(&content, def, station) {
        plain()
    } else {
        fire.feed.and_then(picked)
    };
    let Some((key, burns, held)) = next else {
        return (first, None);
    };
    let each = last(burns);
    let units = (n - first).div_ceil(each).min(held);
    sim.world.bank.take_as(key, units, Pick::Worst);
    let n = n.min(first + units * each);
    let into = (n - first - (units - 1) * each).saturating_mul(steps.into());
    let mut left = Countdown::new(burns);
    left.advance(u32::try_from(into).unwrap_or(u32::MAX).min(burns));
    (n, Some((station, Burning { left, ..burning })))
}

/// Whether an attempt of `def` has what it takes with one `item` fewer: what
/// the work needs is never burnt under it.
fn to_spare(sim: &Sim, def: &ActionDef, item: ItemId) -> bool {
    spare(sim, def, item) > 0
}

/// How many plain `item` there are over what an attempt of `def` needs.
fn spare(sim: &Sim, def: &ActionDef, item: ItemId) -> u64 {
    let content = &sim.content;
    let action = content.actions.names.get(&def.id);
    let by = action.map_or(Taker::Any, Taker::Action);
    let inputs = projects::inputs(content, &sim.world, def).iter();
    let own = inputs.filter(|input| match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => allow::rule(content, &sim.world, by, *tag).may(item),
    });
    let own = own.map(|(Input::Item { count, .. } | Input::Tag { count, .. })| u64::from(*count));
    let need: u64 = own.sum();
    let held = sim.world.bank.stacks.iter();
    let held = held.filter(|(k, s)| k.item == item && k.rarity == Rarity::Common && !s.locked);
    held.map(|(_, s)| s.count).sum::<u64>().saturating_sub(need)
}

/// `n` steps pass: the fire the character works at burns down. What it burnt
/// is gone at the next attempt ([`stoke`]).
pub(crate) fn elapse(sim: &mut Sim, n: u32) {
    if sim.world.projects.fires.is_empty() {
        return;
    }
    let Activity::Working(work) = &sim.world.activity else {
        return;
    };
    let def = sim.content.actions.get(work.action);
    let Some(station) = at(&sim.content, &sim.world, def) else {
        return;
    };
    if rests(&sim.content, &sim.world, def, station) {
        return;
    }
    let fire = sim.world.projects.fires.get_mut(&station);
    if let Some(burning) = fire.and_then(|f| f.burning.as_mut()) {
        let n = n.min(burning.left.remaining());
        burning.left.advance(n);
    }
}

/// Work of `def` that taught `gains` was done by a fire: it teaches the skill
/// of fires a share of it.
pub(crate) fn teach(
    content: &Content,
    world: &mut World,
    def: &ActionDef,
    gains: Gains,
    sink: &mut dyn Sink,
) {
    if world.projects.fires.is_empty() {
        return;
    }
    let tuning = &content.tuning.fires;
    let skill = tuning.skill.as_ref();
    let skill = skill.and_then(|s| content.skills.names.get(s));
    let own = at(content, world, def).filter(|&p| !rests(content, world, def, p));
    let lit = own.and_then(|p| lit(content, world, p));
    let Some(skill) = skill.filter(|&s| lit.is_some() && s != def.skill) else {
        return;
    };
    let part = tuning.share.apply(u64::from(gains.pre_tool.0));
    let part = crate::units::Pts(u32::try_from(part).unwrap_or(u32::MAX));
    let gains = Gains {
        skill: part,
        pre_tool: part,
        lesson: gains.lesson,
    };
    crate::work::gain::award(content, world, skill, None, gains, sink);
}

/// Why a fire had no fuel, in the one text a stop is saved as.
pub(crate) fn stop_save(content: &Content, tag: TagId, off: Option<Off>) -> String {
    off.map_or_else(
        || content.tags.name(tag).to_owned(),
        |off| allow::stop_save(content, (Taker::Hearth, tag), off),
    )
}

/// The same back.
pub(crate) fn stop_load(text: &str, load: &mut Loader<'_>) -> Option<StopReason> {
    if !text.contains('|') {
        return Some(StopReason::OutOfFuel(load.tag(text)?, None));
    }
    allow::stop_load(text, load).map(|(_, tag, off)| StopReason::OutOfFuel(tag, Some(off)))
}

/// A fire, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FireDto {
    /// The fuel's item id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feed: Option<String>,
    /// What burns: its item id, its heat in ten-thousandths, what is left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burning: Option<(String, u32, TimerDto)>,
    /// Whether it went out for want of fuel.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub out: bool,
}

impl FireDto {
    /// `fire`, saved.
    pub(crate) fn of(fire: &Fire, content: &Content) -> FireDto {
        let name = |i: ItemId| content.items.names.name(i).to_owned();
        FireDto {
            feed: fire.feed.map(name),
            burning: fire
                .burning
                .map(|b| (name(b.item), b.heat.0, TimerDto::of(b.left))),
            out: fire.out,
        }
    }

    /// The fire back; `None` when this content lacks a fuel of it, or its
    /// clock has no length.
    pub(crate) fn back(&self, load: &mut Loader<'_>) -> Option<Fire> {
        let feed = match &self.feed {
            Some(name) => Some(load.item(name)?),
            None => None,
        };
        let burning = match &self.burning {
            Some((name, heat, left)) if left.length > 0 => Some(Burning {
                item: load.item(name)?,
                heat: Mult(*heat),
                left: left.countdown(),
            }),
            Some(_) => return None,
            None => None,
        };
        Some(Fire {
            feed,
            burning,
            out: self.out,
        })
    }
}
