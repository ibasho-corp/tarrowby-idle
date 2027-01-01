//! The body: wounds healing (`docs/architecture.md` §10.4, §10.5); meals
//! and what they give (`docs/design/food-and-cooking.md`, ticket 0305).
//!
//! Eating is never needed: no meal is the normal pace. A meal's clock runs
//! only while the character works or fights. When it ends, or there is
//! none, the best of the foods the player lets it eat by itself is next
//! ([`top_up`], checked after what can change it, never as a clock).

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use shuyi_core::timer::Countdown;

use crate::buffs::RestedTuning;
use crate::content::Content;
use crate::content::kinds::item::FoodDef;
use crate::event::{Event, Sink};
use crate::ids::ItemId;
use crate::mods::{self, Served};
use crate::rarity;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Activity, Pick, Rarity, StackKey, World};
use crate::time::Hooks;
use crate::units::{Chance, Dec, Mult, Ql, Steps};

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyCmd {
    /// Eats one of a stack now, in place of the meal there is.
    Eat {
        /// The stack.
        food: StackKey,
    },
    /// Eats one of the units of a stack that `pick` takes first.
    EatOf {
        /// The stack.
        food: StackKey,
        /// Which of its units.
        pick: Pick,
    },
    /// Lets the character eat an item by itself when it has no meal, or
    /// stops it.
    AutoEat {
        /// The food.
        item: ItemId,
        /// Whether it may.
        on: bool,
    },
}

/// The meal the character is on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meal {
    /// What was eaten.
    pub item: ItemId,
    /// Its quality.
    pub ql: Ql,
    /// How long it still lasts.
    pub left: Countdown,
    /// Its rarity. Left out while common, so a world from before rare meals
    /// hashes the same.
    #[serde(default, skip_serializing_if = "crate::state::is_default")]
    pub rarity: Rarity,
}

/// What a meal gives, each a share: 1,000 is a tenth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gives {
    /// More skill gained, by every skill.
    pub gain: Mult,
    /// Less time for every attempt.
    pub speed: Mult,
    /// More chance of success.
    pub chance: Chance,
    /// More damage dealt.
    pub damage: Mult,
    /// Faster healing of wounds.
    pub heal: Mult,
}

impl Gives {
    /// All of it times `by`, each at most whole.
    #[must_use]
    pub fn times(self, by: Mult) -> Gives {
        let m = |m: Mult| of(m, by).min(Mult::ONE);
        let chance = by.apply(u64::from(self.chance.0));
        Gives {
            gain: m(self.gain),
            speed: m(self.speed),
            chance: Chance(u32::try_from(chance).unwrap_or(u32::MAX)).min(Chance::ONE),
            damage: m(self.damage),
            heal: m(self.heal),
        }
    }
}

/// This system's part of the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    /// Wounds, 0 to 100: foes' blows add them, natural healing takes them
    /// away; at 100 the character dies (combat, §10.5).
    pub wounds: Ql,
    /// Natural healing's clock: runs only while there are wounds, and
    /// heals `BodyTuning::heal_by` each time it runs out.
    pub heal: Countdown,
    /// The meal it is on. Left out while there is none, so a world that
    /// never ate hashes as before meals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meal: Option<Meal>,
    /// The foods it may eat by itself.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub auto_eat: BTreeSet<ItemId>,
}

impl Default for Body {
    /// A new character: unhurt.
    fn default() -> Body {
        Body {
            wounds: Ql::ZERO,
            heal: Countdown::default(),
            meal: None,
            auto_eat: BTreeSet::new(),
        }
    }
}

/// This system's tuning part.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyTuning {
    /// How often natural healing heals, in steps (`"15s"`).
    #[serde(default = "BodyTuning::default_heal_every", deserialize_with = "steps")]
    pub heal_every: u32,
    /// The wounds natural healing takes away each time (`"1"`).
    #[serde(default = "BodyTuning::default_heal_by", deserialize_with = "ql")]
    pub heal_by: Ql,
    /// How fast wounds heal by how many there are: up to how many, the least
    /// first, and the share of the usual pace. More than the last heal as it
    /// does; with none written all heal alike.
    #[serde(default, deserialize_with = "bands")]
    pub heal_bands: Vec<(Ql, Mult)>,
    /// What meals give.
    #[serde(default)]
    pub meal: MealTuning,
    /// How Rested is earned and what it gives.
    #[serde(default)]
    pub rested: RestedTuning,
}

/// How much meals give (`docs/design/food-and-cooking.md` §2, §3).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MealTuning {
    /// The nourishment of any food.
    pub base: Dec<Mult>,
    /// What each point of quality adds to it.
    pub by_ql: Dec<Mult>,
    /// What each ingredient adds to it.
    pub by_part: Dec<Mult>,
    /// The skill gain full nourishment adds.
    pub gain: Dec<Mult>,
    /// The time full carbs take off an attempt.
    pub carbs: Dec<Mult>,
    /// The damage full protein adds.
    pub protein: Dec<Mult>,
    /// The healing full protein adds.
    pub protein_heal: Dec<Mult>,
    /// The chance of success full vitamins add.
    pub vitamins: Dec<Chance>,
}

impl Default for MealTuning {
    fn default() -> MealTuning {
        MealTuning {
            base: Dec(Mult(2_000)),
            by_ql: Dec(Mult(50)),
            by_part: Dec(Mult(300)),
            gain: Dec(Mult(1_000)),
            carbs: Dec(Mult(1_000)),
            protein: Dec(Mult(1_000)),
            protein_heal: Dec(Mult(2_500)),
            vitamins: Dec(Chance(50_000_000)),
        }
    }
}

/// `part` of `whole`, both shares.
fn of(part: Mult, whole: Mult) -> Mult {
    Mult(u32::try_from(part.apply(u64::from(whole.0))).unwrap_or(u32::MAX))
}

/// How nourishing `food` of quality `ql` is, up to 1.
#[must_use]
pub fn nourishment(tuning: &MealTuning, food: &FoodDef, ql: Ql) -> Mult {
    let by_ql = u64::from(tuning.by_ql.0.0) * u64::from(ql.0) / u64::from(Ql::SCALE);
    let by_part = u64::from(tuning.by_part.0.0) * u64::from(food.complexity);
    let sum = u64::from(tuning.base.0.0) + by_ql + by_part;
    Mult(u32::try_from(sum).unwrap_or(u32::MAX)).min(Mult::ONE)
}

/// What a meal of `food` of quality `ql` gives while it lasts.
#[must_use]
pub fn gives_of(tuning: &MealTuning, food: &FoodDef, ql: Ql) -> Gives {
    let chance = food.vitamins.apply(u64::from(tuning.vitamins.0.0));
    Gives {
        gain: of(nourishment(tuning, food, ql), tuning.gain.0),
        speed: of(food.carbs, tuning.carbs.0),
        chance: Chance(u32::try_from(chance).unwrap_or(u32::MAX)),
        damage: of(food.protein, tuning.protein.0),
        heal: of(food.protein, tuning.protein_heal.0),
    }
}

/// What the meal the character is on gives: nothing without one.
#[must_use]
pub fn gives(content: &Content, world: &World) -> Gives {
    let Some(meal) = &world.body.meal else {
        return Gives::default();
    };
    let food = content.items.get(meal.item).food.as_ref();
    let (times, _) = rarity::gives::meal(content, meal.rarity);
    food.map_or_default(|food| gives_of(&content.tuning.body.meal, food, meal.ql).times(times))
}

/// One and `m` more, as a multiplier.
pub(crate) const fn more(m: Mult) -> Mult {
    Mult(Mult::SCALE.saturating_add(m.0))
}

/// The steps between two healings, as the character is now.
#[must_use]
pub fn heal_every(content: &Content, world: &World) -> u32 {
    let resting = matches!(&world.activity, Activity::Fighting(fight) if fight.resting);
    heal_every_when(content, world, resting)
}

/// The steps between two healings: one product, one floor. Everything that
/// heals faster has its factor here.
///
/// ```text
/// heal_every / (1 + what the meal gives) / (1 + the lasting bonuses)
///            / the share of the pace so many wounds heal at (`heal_bands`)
///            / (rest_heal + food_heal x protein)      stepped back from a fight
/// ```
pub(crate) fn heal_every_when(content: &Content, world: &World, resting: bool) -> u32 {
    let pace = content.tuning.body.pace_at(world.body.wounds);
    heal_every_at(content, world, (resting, pace))
}

/// The wounds from `to` up to `from` by how fast they heal: how many of them, and the
/// steps between two healings there.
pub(crate) fn stretches(
    content: &Content,
    world: &World,
    resting: bool,
    (from, to): (Ql, Ql),
) -> impl Iterator<Item = (Ql, u32)> {
    let bands = &content.tuning.body.heal_bands;
    let last = (Ql(u32::MAX), content.tuning.body.pace_at(Ql(u32::MAX)));
    let mut low = Ql::ZERO;
    bands
        .iter()
        .copied()
        .chain([last])
        .filter_map(move |(high, pace)| {
            let part = high.min(from).sub_floor(low.max(to));
            low = high;
            (part > Ql::ZERO).then(|| (part, heal_every_at(content, world, (resting, pace))))
        })
}

/// The steps in which the wounds `from` heal down to `to`, as the character is now.
#[must_use]
pub fn heals_in(content: &Content, world: &World, resting: bool, wounds: (Ql, Ql)) -> u64 {
    let by = u64::from(content.tuning.body.heal_by.0.max(1));
    let parts = stretches(content, world, resting, wounds);
    parts
        .map(|(part, every)| u64::from(part.0) * u64::from(every) / by)
        .sum()
}

/// [`heal_every_when`] at a share of the pace.
fn heal_every_at(content: &Content, world: &World, (resting, pace): (bool, Mult)) -> u32 {
    let combat = &content.tuning.combat;
    let rest = if resting {
        let by_food = of(
            meal(content, world).map_or(Mult::ZERO, |f| f.protein),
            combat.food_heal,
        );
        Mult(combat.rest_heal.0.saturating_add(by_food.0))
    } else {
        Mult::ONE
    };
    let fed = more(gives(content, world).heal);
    let factors = [fed, crate::mods::healing(content, world), rest, pace];
    let mut every = u128::from(content.tuning.body.heal_every);
    let mut by = 1u128;
    for factor in factors {
        every *= u128::from(Mult::SCALE);
        by *= u128::from(factor.0.max(1));
    }
    u32::try_from(every / by).unwrap_or(u32::MAX).max(1)
}

/// The food of the meal the character is on.
fn meal<'a>(content: &'a Content, world: &World) -> Option<&'a FoodDef> {
    let meal = world.body.meal.as_ref()?;
    content.items.get(meal.item).food.as_ref()
}

/// The fat in the meal the character is on: Rested drains slower by it
/// ([`crate::buffs`]).
pub(crate) fn meal_fat(content: &Content, world: &World) -> Mult {
    let meal = world.body.meal.as_ref();
    let fat = meal.and_then(|m| {
        let food = content.items.get(m.item).food.as_ref()?;
        Some(of(food.fat, rarity::gives::meal(content, m.rarity).0))
    });
    fat.unwrap_or(Mult::ZERO)
}

/// What the meal, Rested and the lasting bonuses multiply every skill's gain
/// by, one each: the one list of them, one product, one floor.
pub(crate) fn gain_mults(content: &Content, world: &World) -> [Mult; 3] {
    gain_mults_by(content, world, crate::mods::gain(content, world))
}

/// [`gain_mults`] with what the lasting bonuses come to.
pub(crate) fn gain_mults_by(content: &Content, world: &World, lasting: Mult) -> [Mult; 3] {
    [
        more(gives(content, world).gain),
        crate::buffs::gain(content, world),
        lasting,
    ]
}

/// Whether a meal's clock runs: only while the character works or fights.
pub(crate) const fn busy(world: &World) -> bool {
    matches!(world.activity, Activity::Working(_) | Activity::Fighting(_))
}

/// How long a meal of `item` of `tier` begun now lasts: the food's own time, or a
/// rare meal's, times what the lasting bonuses add for a dish or a drink
/// ([`mods::lasts`]). None for what is no food. The one rule of it: eating and
/// every page ask it. A meal keeps the time it began with, whatever is
/// owned after.
#[must_use]
pub fn lasts(content: &Content, world: &World, (item, tier): (ItemId, Rarity)) -> Steps {
    let def = content.items.get(item);
    let Some(food) = &def.food else {
        return Steps(0);
    };
    let (_, own) = rarity::gives::meal(content, tier);
    let own = own.unwrap_or(Steps(u64::from(food.lasts)));
    let kinds = [Served::Dish, Served::Drink].into_iter();
    let mut kinds = kinds.filter(|kind| {
        let tag = content.tags.get(kind.tag());
        tag.is_some_and(|tag| def.tags.contains(&tag))
    });
    let by = kinds
        .next()
        .map_or(Mult::ONE, |kind| mods::lasts(content, world, kind));
    Steps(by.apply(own.0))
}

/// Eats one of the stack of `key`, as `pick` says: it is the meal now.
fn eat(sim: &mut Sim, key: StackKey, pick: Pick, sink: &mut dyn Sink) -> Result<(), Refusal> {
    if key.item.0 >= sim.content.items.len() {
        return Err(Refusal::Unknown);
    }
    if sim.content.items.get(key.item).food.is_none() {
        return Err(Refusal::Unknown);
    }
    let world = &mut sim.world;
    if world.bank.stack(key).is_none_or(|s| s.count_of(pick) == 0) {
        return Err(Refusal::NoInputs(key.item));
    }
    let lasts = lasts(&sim.content, world, (key.item, key.rarity)).clamp_u32();
    let ql = world.bank.take_as(key, 1, pick).ql();
    world.body.meal = Some(Meal {
        item: key.item,
        ql,
        left: Countdown::new(lasts.max(1)),
        rarity: key.rarity,
    });
    sink.push(Event::Ate { item: key.item, ql });
    Ok(())
}

/// The food the character eats next by itself, of those the player lets it:
/// the most nourishing (then the lowest key), but what the work uses up, and
/// never a rare one. In a
/// fight the one with the most protein, which heals.
#[must_use]
pub fn next_food(sim: &Sim) -> Option<StackKey> {
    let world = &sim.world;
    let fights = matches!(world.activity, Activity::Fighting(_));
    // Never what the work itself uses up.
    let work = world.activity.action().map(|a| sim.content.actions.get(a));
    let used = |item| work.is_some_and(|def| def.uses_up(&sim.content, item));
    let tuning = &sim.content.tuning.body.meal;
    let mut best: Option<((Mult, Mult), StackKey)> = None;
    for (key, stack) in world.bank.stacks_of_all(&world.body.auto_eat) {
        let Some(ql) = stack
            .peek(1, Pick::Best)
            .filter(|_| !stack.locked && key.is_plain())
        else {
            continue;
        };
        if used(key.item) {
            continue;
        }
        let Some(food) = &sim.content.items.get(key.item).food else {
            continue;
        };
        let protein = if fights { food.protein } else { Mult::ZERO };
        let worth = (protein, nourishment(tuning, food, ql));
        if best.is_none_or(|(most, _)| worth > most) {
            best = Some((worth, key));
        }
    }
    best.map(|(_, key)| key)
}

/// With no meal and something to do, eats the [`next_food`].
pub(crate) fn top_up(sim: &mut Sim, sink: &mut dyn Sink) {
    let world = &sim.world;
    if world.body.meal.is_some() || world.body.auto_eat.is_empty() || !busy(world) {
        return;
    }
    if let Some(key) = next_food(sim) {
        // Held and food: never refused.
        let _ = eat(sim, key, Pick::Best, sink);
    }
}

impl BodyTuning {
    /// Natural healing's period when content doesn't say: 15 s (with
    /// `HEAL_BY`, 4 wounds a minute: design `combat.md` §7).
    pub const HEAL_EVERY: u32 = 15 * 60;
    /// The wounds natural healing takes away each time when content
    /// doesn't say: 1.
    pub const HEAL_BY: Ql = Ql(Ql::SCALE);

    /// The share of the pace `wounds` heal at.
    #[must_use]
    pub fn pace_at(&self, wounds: Ql) -> Mult {
        let band = self.heal_bands.iter().find(|(most, _)| wounds <= *most);
        let band = band.or(self.heal_bands.last());
        band.map_or(Mult::ONE, |&(_, pace)| pace)
    }

    fn default_heal_every() -> u32 {
        Self::HEAL_EVERY
    }

    fn default_heal_by() -> Ql {
        Self::HEAL_BY
    }
}

impl Default for BodyTuning {
    fn default() -> BodyTuning {
        BodyTuning {
            heal_every: Self::HEAL_EVERY,
            heal_by: Self::HEAL_BY,
            heal_bands: Vec::new(),
            meal: MealTuning::default(),
            rested: RestedTuning::default(),
        }
    }
}

/// A duration as content writes it, in steps (at least 1).
fn steps<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    Dec::<Steps>::deserialize(d).map(|s| s.0.clamp_u32().max(1))
}

/// A quality-scaled amount as content writes it (`"1"`).
fn ql<'de, D: Deserializer<'de>>(d: D) -> Result<Ql, D::Error> {
    Dec::<Ql>::deserialize(d).map(|q| q.0)
}

/// Bands of wounds as content writes them (`[("50", "115%")]`), each above the one before.
fn bands<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(Ql, Mult)>, D::Error> {
    let raw = Vec::<(Dec<Ql>, Dec<Mult>)>::deserialize(d)?;
    let bands: Vec<_> = raw.into_iter().map(|(most, by)| (most.0, by.0)).collect();
    let above = bands.is_sorted_by(|a, b| a.0 < b.0);
    if above && bands.iter().all(|&(_, by)| by > Mult::ZERO) {
        Ok(bands)
    } else {
        let why = "`heal_bands` must go up, each with a pace above 0";
        Err(serde::de::Error::custom(why))
    }
}

/// The body's clocks in the time loop: natural healing, while there are
/// wounds, and the meal, while there is something to do.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Steps until natural healing next heals (never without wounds) or the
/// meal ends (never while idle).
fn next_due(sim: &Sim) -> u64 {
    let body = &sim.world.body;
    let heal = if body.wounds == Ql::ZERO {
        u64::MAX
    } else {
        u64::from(body.heal.remaining())
    };
    let meal = body.meal.as_ref().filter(|_| busy(&sim.world));
    heal.min(meal.map_or(u64::MAX, |m| u64::from(m.left.remaining())))
}

/// Moves natural healing's clock `n` steps (it runs only with wounds:
/// wounds change only at a firing or a command, so they are constant
/// inside a span), and the meal's (only while the character is busy).
fn elapse(sim: &mut Sim, n: u64) {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let busy = busy(&sim.world);
    let body = &mut sim.world.body;
    if body.wounds > Ql::ZERO {
        body.heal.advance(n);
    }
    if let Some(meal) = body.meal.as_mut().filter(|_| busy) {
        meal.left.advance(n);
    }
}

/// A meal that has run out ends, and the next is eaten; else natural
/// healing heals `heal_by`, and runs again while wounds are left.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    if sim.world.body.meal.as_ref().is_some_and(|m| m.left.ready()) {
        let ended = sim.world.body.meal.take();
        top_up(sim, sink);
        if let (Some(meal), None) = (ended, &sim.world.body.meal) {
            sink.push(Event::MealOver { item: meal.item });
        }
        return;
    }
    let by = sim.content.tuning.body.heal_by;
    sim.world.body.wounds = sim.world.body.wounds.sub_floor(by);
    if sim.world.body.wounds > Ql::ZERO {
        // As fast as those that are left heal.
        sim.world.body.heal = Countdown::new(heal_every(&sim.content, &sim.world));
    }
}

/// Adds `by` wounds (at most 100). Natural healing's clock starts when it
/// isn't running, so a first wound heals a whole period later.
pub(crate) fn wound(content: &Content, world: &mut World, by: Ql) {
    if by == Ql::ZERO {
        return;
    }
    world.body.wounds = world.body.wounds.add_capped(by);
    // Asked for only where it is used: it goes by every lasting bonus.
    if world.body.heal.ready() {
        world.body.heal = Countdown::new(heal_every(content, world));
    }
}

/// Applies `cmd`.
pub(crate) fn apply(sim: &mut Sim, cmd: &BodyCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        BodyCmd::Eat { food } => eat(sim, food, Pick::Best, sink),
        BodyCmd::EatOf { food, pick } => eat(sim, food, pick, sink),
        BodyCmd::AutoEat { item, on } => {
            let content = &sim.content;
            if item.0 >= content.items.len() || content.items.get(item).food.is_none() {
                return Err(Refusal::Unknown);
            }
            if on {
                sim.world.body.auto_eat.insert(item);
                top_up(sim, sink);
            } else {
                sim.world.body.auto_eat.remove(&item);
            }
            Ok(())
        }
    }
}
