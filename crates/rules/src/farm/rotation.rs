//! Crop rotation (ticket 0352): what a crop does to the soil, and what a field
//! is sown with in turn.
//!
//! **The wheel.** Every field crop is of one of a few families, which stand in
//! a ring (the tuning's `wheel`). A crop of the family right after the last
//! one's gives more and betters the soil; the same family again wears it down.
//! A family may feed the soil or take from it by itself too. All of it is a
//! share of the way to what the skill allows, or down to the soil a new field
//! has, so soil never runs away and no field is ever useless:
//!
//! ```text
//! up   = (family feeds + in order) - (family takes + the same again)
//! soil + up x (limit - soil)      up above 0
//! soil + up x (soil - new soil)   up below 0
//! ```
//!
//! **A field's rotation** is up to [`STEPS`] crops sown in turn. When the next
//! one is out of season, or there is no seed of it, the best crop of its family
//! that is in season is sown in its place, else it anyway or another of its
//! family, else the step after it: work never stops for it. What goes in its
//! place counts as the step that was due, so fields given one rotation stay at
//! one step ([`shares`]) whatever seed runs out. One crop alone is sown as chosen.
//!
//! **Planned for the player** ([`Plot::auto`], as every new field is) it is made
//! anew each time something is sown and when the season turns: the best crops the
//! character can grow, in good order after what grows. With seed of none of them
//! it is sown with the best crop of any family there is seed for.

use std::cmp::Reverse;

use crate::content::Content;
use crate::event::Sink;
use crate::ids::CropId;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::World;
use crate::units::{Mult, Ql, Steps};

use super::seasons::in_season;
use super::{Plot, REFUSED_PLANTED, REFUSED_WRONG_PLOT, grown, open, plots, put_back, seed};

/// The most crops in a rotation.
pub const STEPS: usize = 4;

/// A family of crops, at its place on the wheel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Family {
    /// Its id, which crops name.
    pub id: String,
    /// The share of the way up a harvest betters the soil by.
    pub feeds: Mult,
    /// The share of the way down it wears it by.
    pub takes: Mult,
}

/// How a crop follows the last one of its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Nothing grew here before.
    First,
    /// Its family is the next on the wheel.
    Next,
    /// The same family again.
    Again,
    /// Any other.
    Other,
}

/// The place of `crop`'s family on the wheel.
#[must_use]
pub fn place(content: &Content, crop: CropId) -> Option<usize> {
    let family = &content.crops.get(crop).family;
    let wheel = &content.tuning.farm.wheel;
    wheel.iter().position(|f| f.id == *family)
}

/// The place on the wheel that is best after `last`.
#[must_use]
pub fn after(content: &Content, last: CropId) -> Option<usize> {
    let next = place(content, last)? + 1;
    Some(next % content.tuning.farm.wheel.len())
}

/// How `crop` follows `last`.
#[must_use]
pub fn order(content: &Content, last: Option<CropId>, crop: CropId) -> Order {
    let Some(last) = last else {
        return Order::First;
    };
    let own = place(content, crop);
    match own {
        Some(_) if own == place(content, last) => Order::Again,
        Some(_) if own == after(content, last) => Order::Next,
        _ => Order::Other,
    }
}

/// The soil of the field `plot` once `crop` is harvested from it, while the
/// skill allows `limit`. A bed's stays.
#[must_use]
pub fn soil_after(content: &Content, plot: &Plot, crop: CropId, limit: Ql) -> Ql {
    let farm = &content.tuning.farm;
    let Some(family) = place(content, crop).filter(|_| !plot.garden) else {
        return plot.soil;
    };
    let family = &farm.wheel[family];
    let order = order(content, plot.last, crop);
    let when = |is, share: Mult| if order == is { share.0 } else { 0 };
    let up = family.feeds.0.saturating_add(when(Order::Next, farm.next));
    let down = family
        .takes
        .0
        .saturating_add(when(Order::Again, farm.again));
    let share = |by: u32, way: Ql| {
        let by = Mult(by).apply(u64::from(way.0));
        Ql(u32::try_from(by).unwrap_or(u32::MAX))
    };
    let soil = plot.soil;
    if up >= down {
        soil.add_capped(share(up - down, limit.sub_floor(soil)))
    } else {
        soil.sub_floor(share(down - up, soil.sub_floor(farm.soil)))
    }
}

/// What half a day of `crop` is worth by itself to someone who looks in twice a
/// day: how crops of a family are told apart.
#[must_use]
pub fn worth(content: &Content, crop: CropId) -> u64 {
    const HALF_DAY: u64 = Steps::secs(12 * 3_600).0;
    let def = content.crops.get(crop);
    let gives = u64::from(def.gives.0) + u64::from(def.gives.1);
    let visits = u64::from(def.grow).div_ceil(HALF_DAY).max(1);
    gives.saturating_mul(content.items.get(def.item).value.0) / visits
}

/// The best field crop of the family at `place` that the character can grow and
/// `take` takes.
fn best(
    content: &Content,
    world: &World,
    family: usize,
    take: impl Fn(CropId) -> bool,
) -> Option<CropId> {
    let all = content.crops.iter().filter(|(_, c)| !c.garden);
    let own = all.map(|(id, _)| id).filter(|&id| {
        place(content, id) == Some(family) && grown(content, world, id).is_ok() && take(id)
    });
    own.max_by_key(|&id| (worth(content, id), Reverse(id)))
}

impl Plot {
    /// The crops it is sown with in turn: one, for a plot without a rotation.
    #[must_use]
    pub fn steps(&self) -> Vec<CropId> {
        if self.rotates() {
            self.row.iter().flatten().copied().collect()
        } else {
            self.plan.into_iter().collect()
        }
    }

    /// Whether it has a rotation.
    #[must_use]
    pub const fn rotates(&self) -> bool {
        self.row[0].is_some()
    }

    /// The quality of the seed of `crop` it kept back, if it did.
    #[must_use]
    pub fn kept(&self, crop: CropId) -> Option<Ql> {
        let mut kept = self.stock.iter().flatten();
        kept.find(|(own, _)| *own == crop).map(|(_, ql)| *ql)
    }

    /// Lets go of the seed it kept back but for the crops `which` says; what
    /// stays stands first.
    pub(super) fn keep(&mut self, which: impl Fn(CropId) -> bool) {
        let kept = self.stock.into_iter().flatten();
        let mut kept = kept.filter(|&(crop, _)| which(crop));
        self.stock = std::array::from_fn(|_| kept.next());
    }

    /// Plans its rotation anew, and from now on; it is the `n`th field.
    pub(super) fn plan_itself(&mut self, content: &Content, world: &World, n: usize) {
        self.auto = true;
        let steps = planned(content, world, self, n);
        self.set_steps(content, &steps);
    }

    /// Goes on to the next step, whichever crop was sown for the one due; says
    /// which that was.
    pub(super) fn step_on(&mut self) -> Option<u8> {
        if !self.rotates() {
            return None;
        }
        let due = self.turn;
        self.stand_at(due.saturating_add(1));
        Some(due)
    }

    /// Has the step `turn` of its rotation sown next.
    pub(super) fn stand_at(&mut self, turn: u8) {
        let steps = self.steps();
        let at = usize::from(turn) % steps.len().max(1);
        self.turn = u8::try_from(at).unwrap_or(0);
        self.plan = steps.get(at).copied();
    }

    /// Has it sown with `steps` in turn, first with the one that goes best
    /// after what grows or grew here, else with the one that stands after it.
    pub(super) fn set_steps(&mut self, content: &Content, steps: &[CropId]) {
        let last = self.grows.map(|g| g.crop).or(self.last);
        let follows = |&c: &CropId| order(content, last, c) == Order::Next;
        let after = || {
            let own = steps.iter().position(|&c| Some(c) == last)?;
            Some((own + 1) % steps.len())
        };
        let at = steps.iter().position(follows).or_else(after).unwrap_or(0);
        self.row = [None; STEPS];
        if steps.len() > 1 {
            for (row, crop) in self.row.iter_mut().zip(steps) {
                *row = Some(*crop);
            }
        }
        self.turn = u8::try_from(at).unwrap_or(0);
        self.plan = steps.get(at).copied();
        // What grows may be the step before it.
        let before = (at + steps.len().max(1) - 1) % steps.len().max(1);
        if let Some(grows) = &mut self.grows {
            let own = !self.auto && self.row[0].is_some() && steps.get(before) == Some(&grows.crop);
            grows.step = u8::try_from(before).ok().filter(|_| own);
        }
    }
}

/// Whether the plots `a` and `b` have one rotation, made by the player.
#[must_use]
pub fn shares(a: &Plot, b: &Plot) -> bool {
    a.rotates() && a.row == b.row && a.garden == b.garden && !a.auto && !b.auto
}

/// Whether `a` and `b`, which share a rotation ([`shares`]), go on together: one
/// step is next in both, or will be once what waits at `now` is harvested and
/// sown.
#[must_use]
pub fn in_step(a: &Plot, b: &Plot, now: Steps) -> bool {
    let len = a.steps().len().max(1);
    let after = |p: &Plot| {
        let waits = p.grows.is_none_or(|g| g.ripe <= now);
        (usize::from(p.turn) + usize::from(waits)) % len
    };
    a.turn == b.turn || after(a) == after(b)
}

/// The step the field `plot` is sown with next to go on with `other`, whose
/// rotation it shares ([`shares`]): both are to be sown with the same step in the
/// round after what grows in either of them. So an empty one is sown now with what
/// still grows there, the step before the one that comes next there; one where
/// something still grows leaves the step an empty one is sown with now to it; any
/// other goes on with what comes next.
pub(super) fn joins(plot: &Plot, other: &Plot, now: Steps) -> u8 {
    let len = u8::try_from(other.steps().len().max(1)).unwrap_or(1);
    let turn = other.turn % len;
    let grows = |p: &Plot| p.grows.is_some_and(|g| g.ripe > now);
    if plot.grows.is_none() && grows(other) {
        (turn + len - 1) % len
    } else if other.grows.is_none() && grows(plot) {
        (turn + 1) % len
    } else {
        turn
    }
}

/// What the new field `plot` is sown with: what every one of `fields` has, if
/// the player gave them all one rotation or one crop, at the step they are at.
/// Says whether they did.
pub(super) fn join_all(content: &Content, plot: &mut Plot, fields: &[Plot], now: Steps) -> bool {
    let Some(first) = fields.iter().find(|p| !p.garden) else {
        return false;
    };
    let mut others = fields.iter().filter(|p| !p.garden);
    let alike = |p: &Plot| {
        let one = !p.auto && !p.rotates() && p.plan.is_some() && p.plan == first.plan;
        shares(p, first) || one && !first.rotates()
    };
    if first.auto || !others.all(alike) {
        return false;
    }
    plot.auto = false;
    plot.set_steps(content, &first.steps());
    if first.rotates() {
        plot.stand_at(joins(plot, first, now));
    }
    true
}

/// Puts fields that share a rotation and were saved by a version that let them
/// drift apart at the step of the first of them. It noted no step on what grows.
pub(super) fn rejoin(plots: &mut [Plot]) {
    for first in 0..plots.len() {
        let own = plots[first];
        let mut all = plots.iter().filter(|p| shares(p, &own));
        if all.any(|p| p.grows.is_some_and(|g| g.step.is_some())) {
            continue;
        }
        for plot in &mut plots[first + 1..] {
            if shares(plot, &own) && plot.turn != own.turn {
                plot.stand_at(own.turn);
            }
        }
    }
}

/// The seed that lacks for `plot` to go once around its rotation this season,
/// with every field that shares it ([`shares`]): each crop, and how many units
/// of its seed. With `due`, only for the step that is sown next.
#[must_use]
pub fn short(content: &Content, world: &World, plot: &Plot, due: bool) -> Vec<(CropId, u64)> {
    if !plot.rotates() {
        return Vec::new();
    }
    let all = plots(content, world);
    let together = |p: &&Plot| shares(p, plot);
    let mut fields: Vec<&Plot> = all.iter().filter(together).collect();
    if fields.is_empty() {
        fields.push(plot);
    }
    let mut steps = plot.steps();
    if due {
        steps = plot.plan.into_iter().collect();
    }
    let mut crops: Vec<CropId> = Vec::new();
    for step in steps {
        let crop = stands_for(content, world, plot, step);
        if !crops.contains(&crop) {
            crops.push(crop);
        }
    }
    let lacks = |crop: CropId| {
        let def = content.crops.get(crop);
        let waits = |p: &&&Plot| {
            let grows = p.grows.is_some_and(|g| g.crop == crop);
            !grows && p.kept(crop).is_none()
        };
        let need = u64::try_from(fields.iter().filter(waits).count()).unwrap_or(0);
        // One sowing is of one stack.
        let stacks = world.bank.stacks_of(def.plant);
        let plain = stacks.filter(|(key, s)| key.is_plain() && !s.locked);
        let held: u64 = plain
            .map(|(_, s)| s.count / u64::from(def.seed.max(1)))
            .sum();
        (crop, need.saturating_sub(held) * u64::from(def.seed))
    };
    let lacks = crops.into_iter().map(lacks);
    lacks.filter(|(_, n)| *n > 0).collect()
}

/// What seed `step` of the rotation of `plot` asks for this season: its own if
/// it is in season, else that of the best crop of its family that is.
#[must_use]
pub fn stands_for(content: &Content, world: &World, plot: &Plot, step: CropId) -> CropId {
    if !plot.auto && in_season(content, world, step) {
        return step;
    }
    let own = place(content, step);
    let fits = |crop| in_season(content, world, crop);
    own.and_then(|own| best(content, world, own, fits))
        .unwrap_or(step)
}

/// Whether the field `plot` keeps back seed of `crop` for a later sowing: it
/// is sown with it again, or with its family.
pub(super) fn keeps(content: &Content, plot: &Plot, crop: CropId) -> bool {
    let own = place(content, crop);
    let steps = plot.steps();
    let again = |&c: &CropId| c == crop || plot.rotates() && place(content, c) == own;
    steps.iter().any(again)
}

/// What `plot` is sown with next: what is planned, or in a rotation what goes
/// in its place (the module's head says which). Without seed of any, what is
/// planned.
#[must_use]
pub fn to_sow(content: &Content, world: &World, plot: &Plot) -> Option<CropId> {
    let auto = plot.auto && !plot.garden;
    if !plot.rotates() && !auto {
        return plot.plan;
    }
    let has = |crop: CropId| {
        grown(content, world, crop).is_ok() && seed(content, world, plot, crop).is_some()
    };
    let for_step = |step: CropId| {
        if !plot.auto && in_season(content, world, step) && has(step) {
            return Some(step);
        }
        let own = place(content, step)?;
        let fits = |crop| in_season(content, world, crop) && has(crop);
        best(content, world, own, fits)
            .or_else(|| has(step).then_some(step))
            .or_else(|| best(content, world, own, has))
    };
    let mut steps = plot.steps();
    let turn = usize::from(plot.turn) % steps.len().max(1);
    steps.rotate_left(turn);
    // No field planned for the player stands empty while there is seed for it.
    let spare = || {
        let families = content.tuning.farm.wheel.len();
        let first = plot.last.and_then(|last| after(content, last)).unwrap_or(0);
        let around = || (first..first + families).map(|at| at % families);
        let fits = |crop| in_season(content, world, crop) && has(crop);
        around()
            .find_map(|own| best(content, world, own, fits))
            .or_else(|| around().find_map(|own| best(content, world, own, has)))
    };
    let sown = steps.into_iter().find_map(for_step);
    sown.or_else(|| spare().filter(|_| auto)).or(plot.plan)
}

/// A rotation in good order for `plot`, the `n`th field, of what the character
/// can grow and is in season: the best of each family around the wheel, from
/// the one that goes after what grows or grew here.
#[must_use]
pub fn planned(content: &Content, world: &World, plot: &Plot, n: usize) -> Vec<CropId> {
    let families = content.tuning.farm.wheel.len();
    let last = plot.grows.map(|g| g.crop).or(plot.last);
    let first = last.and_then(|last| after(content, last)).unwrap_or(n);
    let around = (first..first + families).take(STEPS);
    let fits = |crop| in_season(content, world, crop);
    let best = |at: usize| best(content, world, at % families, fits);
    around.filter_map(best).collect()
}

/// The season turned: what is planned for the player is planned anew.
pub(super) fn turn(content: &Content, world: &mut World) {
    let mut plots = std::mem::take(&mut world.farm.plots);
    for (n, plot) in plots.iter_mut().filter(|p| p.auto).enumerate() {
        plot.plan_itself(content, world, n);
    }
    world.farm.plots = plots;
}

/// Has `plot` sown with `steps` in turn, planned anew as it goes on if `auto`;
/// seed it kept that it won't sow goes back to the bank.
pub(super) fn set(
    sim: &mut Sim,
    plot: u8,
    (steps, auto): (&[CropId], bool),
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let content = std::sync::Arc::clone(&sim.content);
    let now = sim.world.now;
    let plots = open(&content, &mut sim.world);
    let row = plots.get_mut(usize::from(plot)).ok_or(Refusal::Unknown)?;
    let wrong = |&c: &CropId| content.crops.get(c).garden != row.garden;
    if steps.iter().any(wrong) || row.garden && steps.len() > 1 {
        return Err(Refusal::Rule(REFUSED_WRONG_PLOT));
    }
    if row.garden && row.grows.is_some() && !steps.is_empty() {
        return Err(Refusal::Rule(REFUSED_PLANTED));
    }
    let planned = row.plan;
    row.auto = auto;
    row.set_steps(&content, steps);
    // The same rotation as another field's goes on with it.
    let own = *row;
    let with = plots.iter().enumerate();
    let mut with = with.filter(|(at, p)| *at != usize::from(plot) && shares(p, &own));
    let turn = with.next().map(|(_, p)| joins(&own, p, now));
    let row = &mut plots[usize::from(plot)];
    if let Some(turn) = turn.filter(|&turn| turn != row.turn) {
        row.stand_at(turn);
        if let Some(grows) = &mut row.grows {
            grows.step = None;
        }
    }
    // Another crop is another lack: it is told of anew.
    row.passed &= row.plan == planned;
    let own = *row;
    row.keep(|crop| keeps(&content, &own, crop));
    let back = own.stock.into_iter().flatten();
    for (crop, ql) in back.filter(|&(crop, _)| !keeps(&content, &own, crop)) {
        let def = content.crops.get(crop);
        put_back(sim, (def.plant, def.seed, ql), sink)?;
    }
    Ok(())
}

/// `FarmCmd::Step`: puts `crop` at `step` of `plot`'s rotation, or takes that
/// step out.
pub(super) fn set_step(
    sim: &mut Sim,
    (plot, step): (u8, u8),
    crop: Option<CropId>,
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let step = usize::from(step);
    let all = plots(&sim.content, &sim.world);
    let row = all.get(usize::from(plot)).ok_or(Refusal::Unknown)?;
    let mut steps = row.steps();
    match crop {
        Some(crop) if step < steps.len() => steps[step] = crop,
        Some(crop) if steps.len() < STEPS => steps.push(crop),
        None if step < steps.len() => {
            steps.remove(step);
        }
        _ => return Err(Refusal::Unknown),
    }
    set(sim, plot, (&steps, false), sink)
}
