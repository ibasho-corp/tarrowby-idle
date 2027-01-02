//! The grove: trees planted, tended and felled (ticket 0326).
//!
//! A **place** holds a wish (which wood to plant there, and whether to fell it
//! grown, old or ancient) and maybe a tree. There are four, and one more at each ten
//! levels of the grove's skill up to 80. No clock runs: a tree's age is
//! `world.now` less when it was planted, so a grove is the same live, away and
//! however the time is split.
//!
//! ```text
//! sapling  to G / 3      young  to G      grown  to 3 G      old  to 6 G, then ancient at f 92
//!                                                            G: the wood's `grows`
//! tending  once as a sapling, once young, once grown, and once old if it is left to become
//!          ancient; a stage missed can be made up later
//!
//!              grown                          old                          ancient
//! logs         12 + f / 10                    40 + f / 4                   60 + f / 4
//! quality      ql_from_skill(eff) + 10        + 20                         + 20      at most 95, 100
//!              x 70, 80, 90, 100% by times tended, x 90..100% by d[1]
//! cuttings     1                              2                            2
//! heartwood    0                              1 + f / 50 if tended three times
//! clear        0                              0                            1 at 6 G / its wait
//!                                                                          if tended four times
//! ```
//!
//! f: whole levels of the skill. Below [`ANCIENT_FROM`] an old tree stays old, however long
//! it stands.
//!
//! Clear heartwood (tickets 0783 and 0791) is a sure material ([`crate::rarity::sure`]). Its
//! chance follows the age at which a tree is ancient, so that every wood brings as many in a
//! year; one left standing longer has no better chance. A Rare unit takes no slot, so it needs
//! no room.
//!
//! A wood is a row of kind `Grow` (its level, difficulty, cutting and `tree`),
//! never started itself. The work is one action of kind `Tend` in the same
//! skill ([`tends`]): each attempt does the first thing due ([`due`]) at the
//! chance and gain of that wood, and a miss costs only the time. A tree ready to
//! be felled is tended first where that is owed, so no care is lost. With nothing
//! due the round is over, and an errand goes back to what it took the place of.
//! Nothing ever dies, a grown tree waits, and a tree with no room in the bank
//! stands until there is some.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use crate::event::{Event, Sink};
use crate::hold;
use crate::ids::{ActionId, ItemId};
use crate::luck::ppb_hit;
use crate::records;
use crate::refusal::Refusal;
use crate::save::dto::{Loader, SavePart};
use crate::sim::Sim;
use crate::state::{Pick, Stack, StackKey, World};
use crate::units::{Chance, Mult, Pts, Ql, Steps, mul_div};
use crate::work::REFUSED_NOTHING_DUE;
use crate::work::plan::{Pace, Plan, Take, attempt, of_stack};
use crate::work::quality;

/// The places open from the start.
pub const PLACES: usize = 4;
/// The most places.
pub const PLACES_MOST: usize = 12;
/// How many times a tree is tended.
pub const CARE: u8 = 3;
/// How many times one that becomes ancient is.
pub const CARE_ANCIENT: u8 = 4;
/// The level from which a tree can become ancient.
pub const ANCIENT_FROM: u8 = 92;
/// How many times what it takes to be grown a tree takes to be old, and to be ancient.
const OLD: u64 = 3;
const ANCIENT: u64 = 6;
/// The text key of a `Grow` row asked to start: its cutting is planted in the
/// grove instead.
pub const REFUSED_PLANT_IT: &str = "refused.plant_it";

/// When the trees of a place are felled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fell {
    /// As soon as they are grown.
    #[default]
    Grown,
    /// Once they are old.
    Old,
    /// Once they are ancient, from level [`ANCIENT_FROM`].
    Ancient,
}

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroveCmd {
    /// What is planted at a place from now on; the tree there stands until it
    /// is felled.
    Wish {
        /// The place, from 0.
        place: u8,
        /// The `Grow` action of the wood; none for nothing more.
        wood: Option<ActionId>,
    },
    /// When the trees of a place are felled.
    Fell {
        /// The place, from 0.
        place: u8,
        /// When.
        when: Fell,
    },
}

/// A tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    /// Its wood's `Grow` action.
    pub wood: ActionId,
    /// When it was planted.
    pub planted: Steps,
    /// How many times it was tended.
    pub tended: u8,
}

/// A place in the grove.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The wood to plant there.
    pub wood: Option<ActionId>,
    /// When its trees are felled.
    pub fell: Fell,
    /// The tree there.
    pub tree: Option<Tree>,
}

/// This system's part of the world. Left out of the hash and the save while
/// nothing was ever planted or wished for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grove {
    /// The places, up to the last one used.
    pub places: Vec<Place>,
}

/// How old a tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    /// Up to a third of its time.
    Sapling,
    /// Up to its time.
    Young,
    /// Up to three times it.
    Grown,
    /// From then on, or up to six times it where a tree can become ancient.
    Old,
    /// From then on.
    Ancient,
}

/// What is to be done at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    /// Fell its tree.
    Fell,
    /// Plant its wood.
    Plant,
    /// Tend its tree.
    Tend,
}

/// A thing due: where, what, and the wood it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    /// The place, from 0.
    pub place: usize,
    /// What.
    pub job: Job,
    /// The wood's `Grow` action.
    pub wood: ActionId,
}

/// What felling a tree gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Yield {
    /// Its logs.
    pub logs: u32,
    /// The quality they come near.
    pub ql: Ql,
    /// Its cuttings.
    pub cuttings: u32,
    /// Its heartwood.
    pub heart: u32,
    /// The sure material it may give one of, and the chance.
    pub clear: Option<(ItemId, Chance)>,
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum GroveEvent {
    /// A cutting was planted.
    Planted {
        /// Its wood.
        wood: ActionId,
    },
    /// A tree was tended.
    Tended {
        /// Its wood.
        wood: ActionId,
    },
    /// A tree was felled.
    Felled {
        /// Its wood.
        wood: ActionId,
        /// Whether it was old, or ancient.
        old: bool,
        /// The logs it gave.
        logs: u32,
        /// Their quality.
        ql: Ql,
    },
}

/// Whether `def` is the round of the grove: work of kind `Tend` in a skill with
/// woods to grow.
#[must_use]
pub fn tends(content: &Content, def: &ActionDef) -> bool {
    let grows = |a: &ActionId| content.actions.get(*a).kind == ActionKind::Grow;
    def.kind == ActionKind::Tend
        && content
            .actions_of_skill
            .get(&def.skill)
            .is_some_and(|all| all.iter().any(grows))
}

/// The action that sees to the grove, if the content has one.
#[must_use]
pub fn round(content: &Content) -> Option<ActionId> {
    let mut all = content.actions.iter();
    all.find(|(_, def)| tends(content, def)).map(|(id, _)| id)
}

/// The skill's points `def` works with.
fn level(world: &World, def: &ActionDef) -> Pts {
    world.skill(def.skill)
}

/// How many places are open at skill `level`.
#[must_use]
pub fn open_at(level: Pts) -> usize {
    (PLACES + usize::from(level.whole() / 10)).min(PLACES_MOST)
}

/// How many places are open in `world`.
#[must_use]
pub fn open(content: &Content, world: &World) -> usize {
    round(content).map_or(0, |r| open_at(level(world, content.actions.get(r))))
}

/// The level that opens place `place` (from 0): none for one open at first.
#[must_use]
pub fn opens(place: usize) -> Option<u8> {
    let after = place.checked_sub(PLACES)?;
    u8::try_from((after + 1) * 10).ok()
}

/// The steps the wood of `wood` takes to be grown.
#[must_use]
pub fn grows(content: &Content, wood: ActionId) -> u64 {
    let tree = content.actions.get(wood).tree.as_ref();
    tree.map_or(1, |t| u64::from(t.grows.max(1)))
}

/// Whether trees of `wood` can become ancient in `world`.
#[must_use]
pub fn ancients(content: &Content, world: &World, wood: ActionId) -> bool {
    level(world, content.actions.get(wood)) >= Pts::points(ANCIENT_FROM.into())
}

/// The sure material an ancient tree of `wood` with all its care may give, and the chance:
/// how old it is then, of the time one takes.
#[must_use]
pub fn clear_odds(content: &Content, wood: ActionId) -> Option<(ItemId, Chance)> {
    let (item, wait) = content.actions.get(wood).tree.as_ref()?.clear?;
    let age = grows(content, wood) * ANCIENT;
    let chance = mul_div(age, Chance::ONE.0.into(), wait.0.max(1));
    let chance = u32::try_from(chance).map_or(Chance::ONE, |c| Chance(c).min(Chance::ONE));
    Some((item, chance))
}

/// How old `tree` is, and the steps until it is older (none for one that stays as it is).
#[must_use]
pub fn stage(content: &Content, world: &World, tree: &Tree) -> (Stage, Option<u64>) {
    let age = world.now.0.saturating_sub(tree.planted.0);
    let grows = grows(content, tree.wood);
    let ends = [
        (Stage::Sapling, grows.div_ceil(3)),
        (Stage::Young, grows),
        (Stage::Grown, grows * OLD),
        (Stage::Old, grows * ANCIENT),
    ];
    let last = if ancients(content, world, tree.wood) {
        Stage::Ancient
    } else {
        Stage::Old
    };
    let mut ends = ends.into_iter().filter(|&(stage, _)| stage < last);
    let at = ends.find(|&(_, end)| age < end);
    at.map_or((last, None), |(s, end)| (s, Some(end - age)))
}

/// How many times `tree`, felled at `fell`, could be tended by now and wasn't.
#[must_use]
pub fn owed(stage: Stage, fell: Fell, tree: &Tree) -> u8 {
    let by_now = match stage {
        Stage::Sapling => 1,
        Stage::Young => 2,
        Stage::Old if fell == Fell::Ancient => CARE_ANCIENT,
        Stage::Grown | Stage::Old => CARE,
        Stage::Ancient => CARE_ANCIENT,
    };
    by_now.saturating_sub(tree.tended)
}

/// The steps a tree of `wood` takes from its cutting to being felled at `fell`.
#[must_use]
pub fn stands(content: &Content, wood: ActionId, fell: Fell) -> u64 {
    let times = match fell {
        Fell::Grown => 1,
        Fell::Old => OLD,
        Fell::Ancient => ANCIENT,
    };
    grows(content, wood) * times
}

/// The steps until the tree of `place` is ready to be felled; none without
/// one, 0 when it is.
#[must_use]
pub fn ready_in(content: &Content, now: Steps, place: &Place) -> Option<u64> {
    let tree = place.tree?;
    let age = now.0.saturating_sub(tree.planted.0);
    Some(stands(content, tree.wood, place.fell).saturating_sub(age))
}

/// What the wood `wood` takes to be planted: its cutting.
#[must_use]
pub fn cutting(content: &Content, wood: ActionId) -> Option<ItemId> {
    content
        .actions
        .get(wood)
        .inputs
        .iter()
        .find_map(|i| match i {
            Input::Item { item, .. } => Some(*item),
            Input::Tag { .. } => None,
        })
}

/// Whether the grove may plant from a stack: a rare or locked one stays in the
/// bank.
fn plain((key, stack): &(StackKey, &Stack)) -> bool {
    key.is_plain() && !stack.locked
}

/// The worst plain, unlocked stack of the cutting of `wood`.
fn cutting_held(content: &Content, world: &World, wood: ActionId) -> Option<StackKey> {
    let item = cutting(content, wood)?;
    let stacks = world.bank.stacks_of(item).filter(plain);
    let plainest = stacks.min_by_key(|(key, s)| (s.ql(), *key));
    plainest.map(|(key, _)| key)
}

/// What felling `tree` at `stage` gives, at effective skill `eff` and level `f`.
#[must_use]
pub fn gives(content: &Content, tree: &Tree, stage: Stage, (eff, f): (Pts, Pts)) -> Yield {
    let old = stage >= Stage::Old;
    let f = u32::from(f.whole());
    let allowed = content.tuning.core.ql_from_skill.at(i64::from(eff.0));
    let (more, most) = if old { (20, 100) } else { (10, 95) };
    let best = Ql(allowed.0.saturating_add(more * Ql::SCALE)).min(Ql(most * Ql::SCALE));
    let care = u32::from(tree.tended.min(CARE));
    let ql = quality::made(best, Mult(7_000 + 1_000 * care));
    let whole = tree.tended >= CARE;
    Yield {
        logs: match stage {
            Stage::Ancient => 60 + f / 4,
            Stage::Old => 40 + f / 4,
            _ => 12 + f / 10,
        },
        ql,
        cuttings: if old { 2 } else { 1 },
        heart: if old && whole { 1 + f / 50 } else { 0 },
        clear: clear_odds(content, tree.wood).filter(|_| {
            // The clear heart of an ancient tree alone.
            stage == Stage::Ancient && tree.tended >= CARE_ANCIENT
        }),
    }
}

/// Whether the bank and the hold have room for all `y` gives of `wood`.
fn has_room(content: &Content, world: &World, wood: ActionId, y: &Yield) -> bool {
    let Some(tree) = &content.actions.get(wood).tree else {
        return false;
    };
    // The quality falls a little short of the best: both tiers it may be in.
    let low = quality::made(y.ql, SPREAD.0);
    let things = [
        (Some(tree.log), y.logs),
        (cutting(content, wood), y.cuttings),
        (tree.heart, y.heart),
    ];
    let things = things.into_iter().filter_map(|(i, n)| i.filter(|_| n > 0));
    let keys = things.flat_map(|item| {
        [low, y.ql].map(|ql| StackKey {
            tier: world.bank.tier_of(item, ql),
            ..StackKey::common(item)
        })
    });
    hold::takes(content, &world.bank, keys)
}

/// The shares of its best a tree's quality falls between.
const SPREAD: (Mult, Mult) = (Mult(9_000), Mult::ONE);

/// Everything due in the grove now, in the order it is done: what is ready is
/// felled (tended first, where that is owed), then what is empty is planted,
/// then the rest is tended. Whether a tree is ready with no room for it.
fn all_due(sim: &Sim, round: ActionId) -> (Vec<Due>, bool) {
    let (content, world) = (&*sim.content, &sim.world);
    let def = content.actions.get(round);
    let level = level(world, def);
    let eff = attempt(sim, round, None, def.difficulty, Pace::Fixed(1)).eff;
    let (mut fell, mut plant, mut tend) = (Vec::new(), Vec::new(), Vec::new());
    let mut no_room = false;
    let mut cuttings: BTreeMap<ItemId, u64> = BTreeMap::new();
    let open = open_at(level);
    for (at, place) in world.grove.places.iter().enumerate().take(open) {
        let due = |job, wood| Due {
            place: at,
            job,
            wood,
        };
        let Some(tree) = &place.tree else {
            let Some(wood) = place.wood.filter(|&w| sim.unlocked(w)) else {
                continue;
            };
            let Some(item) = cutting(content, wood) else {
                continue;
            };
            let held = || {
                let free = world.bank.stacks_of(item).filter(plain);
                free.map(|(_, s)| s.count).sum::<u64>()
            };
            let left = cuttings.entry(item).or_insert_with(held);
            if *left > 0 {
                *left -= 1;
                plant.push(due(Job::Plant, wood));
            }
            continue;
        };
        let (stage, _) = stage(content, world, tree);
        let ready = ready_in(content, world.now, place) == Some(0);
        let owed = owed(stage, place.fell, tree) > 0;
        if ready && !owed {
            let y = gives(content, tree, stage, (eff, level));
            if has_room(content, world, tree.wood, &y) {
                fell.push(due(Job::Fell, tree.wood));
            } else {
                no_room = true;
            }
        } else if ready {
            fell.push(due(Job::Tend, tree.wood));
        } else if owed {
            tend.push(due(Job::Tend, tree.wood));
        }
    }
    fell.extend(plant);
    fell.extend(tend);
    (fell, no_room)
}

/// Everything due in the grove now, in the order it is done.
#[must_use]
pub fn due(sim: &Sim) -> Vec<Due> {
    round(&sim.content).map_or_else(Vec::new, |r| all_due(sim, r).0)
}

/// Whether a tree is ready with no room for what it gives, in the bank or the hold.
#[must_use]
pub fn no_room(sim: &Sim) -> bool {
    round(&sim.content).is_some_and(|r| all_due(sim, r).1)
}

/// The attempts everything due takes: one each, and one for each stage a tree
/// is behind in its tending.
#[must_use]
pub fn attempts(sim: &Sim) -> u32 {
    let of = |d: &Due| match (d.job, sim.world.grove.places.get(d.place)) {
        (
            Job::Tend,
            Some(Place {
                tree: Some(t),
                fell,
                ..
            }),
        ) => {
            let (stage, _) = stage(&sim.content, &sim.world, t);
            u32::from(owed(stage, *fell, t))
        }
        _ => 1,
    };
    due(sim).iter().map(of).sum()
}

/// The plan of the grove's round `action`: one attempt at the first thing due.
pub(crate) fn plan(sim: &Sim, action: ActionId, def: &ActionDef) -> Plan {
    let content = &*sim.content;
    let (all, full) = all_due(sim, action);
    let first = all.first().copied();
    let of = first.map_or(def, |d| content.actions.get(d.wood));
    let mut plan = attempt(sim, action, None, of.difficulty, Pace::Tool(Ql::ZERO));
    plan.missing = sim.barred(def);
    plan.grove = first;
    match first {
        None if full => plan.missing.push(Refusal::BankFull),
        None => plan.missing.push(Refusal::Rule(REFUSED_NOTHING_DUE)),
        Some(due) if due.job == Job::Plant => {
            let key = cutting_held(content, &sim.world, due.wood);
            let take: Option<Take> = key.map(|key| of_stack(&sim.world.bank, key, 1, Pick::Worst));
            plan.takes.extend(take);
        }
        Some(due) if due.job == Job::Fell => {
            let place = sim.world.grove.places.get(due.place);
            if let Some(tree) = place.and_then(|p| p.tree) {
                let (stage, _) = stage(content, &sim.world, &tree);
                let y = gives(content, &tree, stage, (plan.eff, level(&sim.world, def)));
                (plan.target, plan.spread) = (y.ql, SPREAD);
                plan.ql = quality::range(y.ql, SPREAD);
            }
        }
        Some(_) => {}
    }
    plan
}

/// An attempt of `plan` succeeded: its job is done (a cutting planted was
/// used up already), with the quality draw `x`.
pub(crate) fn work(
    content: &Content,
    world: &mut World,
    (def, plan): (&ActionDef, &Plan),
    x: u32,
    sink: &mut dyn Sink,
) {
    let Some(Due { place, job, wood }) = plan.grove else {
        return;
    };
    let now = world.now;
    let f = level(world, def);
    let tree = world.grove.places.get(place).and_then(|p| p.tree);
    let stage = tree.map(|t| stage(content, world, &t).0);
    let Some(here) = world.grove.places.get_mut(place) else {
        return;
    };
    match (job, here.tree.as_mut()) {
        (Job::Plant, _) => {
            here.tree = Some(Tree {
                wood,
                planted: now,
                tended: 0,
            });
            sink.push(Event::Grove(GroveEvent::Planted { wood }));
        }
        (Job::Tend, Some(tree)) => {
            tree.tended = tree.tended.saturating_add(1).min(CARE_ANCIENT);
            sink.push(Event::Grove(GroveEvent::Tended { wood }));
        }
        (Job::Fell, Some(tree)) => {
            let stage = stage.unwrap_or(Stage::Grown);
            let y = gives(content, tree, stage, (plan.eff, f));
            here.tree = None;
            // Drawn only where there may be one, so that no other draw moves.
            let clear = y
                .clear
                .filter(|&(_, chance)| ppb_hit(world.rng.world.next_u32(), chance));
            records::did(world, records::GROVE_FELLED);
            let ql = quality::roll(y.ql, SPREAD, x);
            sink.push(Event::Grove(GroveEvent::Felled {
                wood,
                old: stage >= Stage::Old,
                logs: y.logs,
                ql,
            }));
            let Some(tree) = &content.actions.get(wood).tree else {
                return;
            };
            let things = [
                (Some(tree.log), y.logs),
                (cutting(content, wood), y.cuttings),
                (tree.heart, y.heart),
                (clear.map(|(item, _)| item), 1),
            ];
            for (item, n) in things {
                let (Some(item), n) = (item, u64::from(n)) else {
                    continue;
                };
                if n == 0 {
                    continue;
                }
                hold::bring_in(content, world, (item, ql), n, sink);
            }
        }
        (Job::Tend | Job::Fell, None) => {}
    }
}

/// Applies `cmd`: a place not open yet, and a wood that is none or whose level
/// isn't reached, are refused, as are ancient trees below their level.
pub(crate) fn apply(sim: &mut Sim, cmd: &GroveCmd, _sink: &mut dyn Sink) -> Result<(), Refusal> {
    let place = match *cmd {
        GroveCmd::Wish { place, .. } | GroveCmd::Fell { place, .. } => usize::from(place),
    };
    if place >= open(&sim.content, &sim.world) {
        return Err(Refusal::Unknown);
    }
    if let GroveCmd::Wish { wood: Some(w), .. } = *cmd {
        if w.0 >= sim.content.actions.len() || sim.content.actions.get(w).kind != ActionKind::Grow {
            return Err(Refusal::Unknown);
        }
        if let Some(req) = sim.first_unmet(&sim.content.actions.get(w).requires) {
            return Err(Refusal::Locked(req.clone()));
        }
    }
    if let GroveCmd::Fell {
        when: Fell::Ancient,
        ..
    } = *cmd
        && let Some(round) = round(&sim.content)
    {
        let skill = sim.content.actions.get(round).skill;
        let req = Req::Skill(skill, Pts::points(ANCIENT_FROM.into()));
        if sim.first_unmet(std::slice::from_ref(&req)).is_some() {
            return Err(Refusal::Locked(req));
        }
    }
    let places = &mut sim.world.grove.places;
    if places.len() <= place {
        places.resize(place + 1, Place::default());
    }
    match *cmd {
        GroveCmd::Wish { wood, .. } => places[place].wood = wood,
        GroveCmd::Fell { when, .. } => places[place].fell = when,
    }
    while places.last().is_some_and(|p| *p == Place::default()) {
        places.pop();
    }
    Ok(())
}

/// A tree, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeDto {
    /// Its wood's `Grow` action, by id.
    pub wood: String,
    /// When it was planted.
    pub planted: u64,
    /// How many times it was tended.
    pub tended: u8,
}

/// A place, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceDto {
    /// The wood to plant there, by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wood: Option<String>,
    /// Whether its trees are felled old, or ancient.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub old: bool,
    /// Whether they are felled ancient (ticket 0791).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ancient: bool,
    /// The tree there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<TreeDto>,
}

/// Its part of the world, saved: string ids, every field `default`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroveDto {
    /// The places.
    pub places: Vec<PlaceDto>,
}

impl SavePart for Grove {
    type Dto = GroveDto;

    fn to_dto(&self, content: &Content) -> GroveDto {
        let name = |a: ActionId| content.actions.names.name(a).to_owned();
        let place = |p: &Place| PlaceDto {
            wood: p.wood.map(name),
            old: p.fell != Fell::Grown,
            ancient: p.fell == Fell::Ancient,
            tree: p.tree.map(|t| TreeDto {
                wood: name(t.wood),
                planted: t.planted.0,
                tended: t.tended,
            }),
        };
        GroveDto {
            places: self.places.iter().map(place).collect(),
        }
    }

    /// A wood this content doesn't know leaves its place as it is, empty, and
    /// the row is kept for a content that does.
    fn from_dto(dto: GroveDto, load: &mut Loader<'_>) -> Grove {
        let grows = |load: &mut Loader<'_>, id: &str| {
            let action = load.action(id)?;
            let kind = load.content.actions.get(action).kind;
            (kind == ActionKind::Grow).then_some(action)
        };
        let mut places = Vec::with_capacity(dto.places.len().min(PLACES_MOST));
        for (n, row) in dto.places.iter().enumerate().take(PLACES_MOST) {
            let wood = row.wood.as_ref().map(|w| grows(load, w));
            let tree = row.tree.as_ref().map(|t| {
                let wood = grows(load, &t.wood)?;
                Some(Tree {
                    wood,
                    planted: Steps(t.planted),
                    tended: t.tended.min(CARE_ANCIENT),
                })
            });
            if wood == Some(None) || tree == Some(None) {
                load.orphan(format!("grove:{n}"), row);
            }
            places.push(Place {
                wood: wood.flatten(),
                fell: match (row.ancient, row.old) {
                    (true, _) => Fell::Ancient,
                    (false, true) => Fell::Old,
                    (false, false) => Fell::Grown,
                },
                tree: tree.flatten(),
            });
        }
        while places.last().is_some_and(|p| *p == Place::default()) {
            places.pop();
        }
        Grove { places }
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`; `false`
/// for one that isn't this system's or doesn't read. A place planted since
/// keeps its own tree.
pub(crate) fn adopt(dto: &mut GroveDto, kind: &str, id: &str, text: &str) -> bool {
    let row = ron::from_str::<PlaceDto>(text).ok();
    let (true, Ok(n), Some(row)) = (kind == "grove", id.parse::<usize>(), row) else {
        return false;
    };
    if n >= PLACES_MOST {
        return false;
    }
    if dto.places.len() <= n {
        dto.places.resize(n + 1, PlaceDto::default());
    }
    let here = &mut dto.places[n];
    if here.tree.is_some() && row.tree.is_some() {
        return false;
    }
    here.tree = here.tree.take().or(row.tree);
    here.wood = here.wood.take().or(row.wood);
    true
}
