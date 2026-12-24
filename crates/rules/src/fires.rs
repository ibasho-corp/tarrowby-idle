//! Fires and the stations work is done at (ticket 0336): which station
//! serves a piece of work, what it gives there, and the fire in it.
//!
//! **Serving.** Work names the station it needs. A station built that `serves`
//! its skill takes it over (an oven serves baking, which else bakes at the
//! campfire), and gives it what its grade `helps` with ([`helps`], one source
//! of `mods::for_work`). Work that needs no station gets nothing from one.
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
//! ```text
//! a unit lasts   burns x (50% + quality%) x (100% + skill%)      floored once
//! faster by      min(the fuel's heat, the grade's)
//! ```

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, Input};
use crate::event::{Event, Sink};
use crate::ids::{ItemId, ProjectId};
use crate::mods::{Modifier, Op, Sel, Target};
use crate::projects::{self, ProjectEvent};
use crate::refusal::Refusal;
use crate::save::dto::{Loader, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, Pick, Rarity, World};
use crate::units::{Mult, Ql, mul_div};
use crate::work::gain::Gains;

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

/// The station that serves the work `def`: a built one that serves its skill,
/// else the one it names. None for work that needs none.
#[must_use]
pub fn at(content: &Content, world: &World, def: &ActionDef) -> Option<ProjectId> {
    let named = def.station?;
    let serving = world.projects.built.keys().find_map(|&p| {
        let station = content.projects.get(p).station.as_ref()?;
        let stands = projects::grade(content, world, station.of).is_some_and(|(top, _)| top == p);
        (stands && station.serves.contains(&def.skill)).then_some(station.of)
    });
    Some(serving.unwrap_or(named))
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
/// the grade's `helps`, then its fire's heat.
pub(crate) fn helps<'a>(
    content: &'a Content,
    world: &'a World,
    def: &ActionDef,
) -> impl Iterator<Item = (&'a Modifier, i64)> + 'a {
    let station = at(content, world, def);
    let grade = station.and_then(|p| projects::grade(content, world, p));
    let own = grade.and_then(|(top, _)| {
        let ql = world.projects.built.get(&top)?;
        let station = content.projects.get(top).station.as_ref()?;
        Some((&station.helps, projects::station_times(*ql)))
    });
    let heat = station.and_then(|p| lit(content, world, p));
    let own = own
        .into_iter()
        .flat_map(|(mods, n)| mods.iter().map(move |m| (m, n)));
    own.chain(heat.map(|(_, heat)| (&HEAT, i64::from(heat.0))))
}

/// `ProjectCmd::Feed`: what `station` burns from now on, the unit alight
/// first; nothing for no fire.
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

/// Sees to the fire of the station that serves `def`, as an attempt of it
/// starts: the unit burnt down is gone, and the next is lit.
pub(crate) fn stoke(sim: &mut Sim, def: &ActionDef, sink: &mut dyn Sink) {
    let content = std::sync::Arc::clone(&sim.content);
    let world = &mut sim.world;
    if world.projects.fires.is_empty() {
        return;
    }
    let Some(station) = at(&content, world, def) else {
        return;
    };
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

/// Whether an attempt of `def` has what it takes with one `item` fewer: what
/// the work needs is never burnt under it.
fn to_spare(sim: &Sim, def: &ActionDef, item: ItemId) -> bool {
    let content = &sim.content;
    let inputs = projects::inputs(content, &sim.world, def).iter();
    let own = inputs.filter(|input| match input {
        Input::Item { item: own, .. } => *own == item,
        Input::Tag { tag, .. } => content.items.get(item).tags.contains(tag),
    });
    let own = own.map(|(Input::Item { count, .. } | Input::Tag { count, .. })| u64::from(*count));
    let need: u64 = own.sum();
    let held = sim.world.bank.stacks.iter();
    let held = held.filter(|(k, s)| k.item == item && k.rarity == Rarity::Common && !s.locked);
    need == 0 || held.map(|(_, s)| s.count).sum::<u64>() > need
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
    let lit = at(content, world, def).and_then(|p| lit(content, world, p));
    let Some(skill) = skill.filter(|&s| lit.is_some() && s != def.skill) else {
        return;
    };
    let part = tuning.share.apply(u64::from(gains.pre_tool.0));
    let part = crate::units::Pts(u32::try_from(part).unwrap_or(u32::MAX));
    let gains = Gains {
        skill: part,
        pre_tool: part,
    };
    crate::work::gain::award(content, world, skill, None, gains, sink);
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
