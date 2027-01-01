//! Rarity (`docs/design/quality.md` §7, ticket 0232): lucky moments, and the
//! tiers they give.
//!
//! About once in six hours of work or fighting a **lucky moment** comes: the
//! job under way when the clock runs out is the lucky one. If it works, one
//! thing it brings is Rare, or now and then better; if it fails, the moment
//! is gone, and the next wait starts.
//!
//! ```text
//! wait       = span(rng.rarity, 3h, 9h)       1h to 3h until the first find
//!            x (1 + RarityGap)                 Attunement and the lasting bonuses
//! q          = max(the job's chance, 25%)      times its table's chance to give anything
//! Fabled     = 1/400 / q
//! Masterwork = 1/32 / q                        else Rare
//! ```
//!
//! Dividing by `q` gives easy and hard work the same Masterworks an hour: a
//! hard job makes fewer finds, and better ones.
//!
//! The clock counts time, never jobs, and stands still while the character
//! does nothing, is dead, only brings a worn thing back to its best, or does
//! work that gives nothing rare ([`runs`]). A wait is drawn at the first step
//! that needs one, so a world that hasn't worked is as it was.

pub mod gives;
pub mod pass;
pub mod sure;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use shuyi_core::timer::Countdown;

use crate::combat;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, ActionKind};
use crate::event::{Event, Sink};
use crate::gear;
use crate::ids::{ActionId, InstanceId, ItemId};
use crate::loot::Drop;
use crate::luck::{SPARK_DRAWS, draws, ppb_hit, span};
use crate::mods::{self, Target};
use crate::records;
use crate::save::dto::{Loader, SavePart, TimerDto};
use crate::sim::Sim;
use crate::state::{Activity, Instance, Rarity, World};
use crate::time::Hooks;
use crate::units::{Chance, Dec, Pts, Ql, Steps, mul_div};

pub use gives::{TierGives, gone_worth, rank, sells_for, worth};
pub(crate) use pass::apply;
pub use pass::{Picked, RareCmd, passes};

/// How a thing came to be rare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// By a lucky moment.
    Luck,
    /// From a rare material it was made of.
    Passed,
    /// It was as rare already, and a lucky moment made it better.
    Again,
    /// A wishbone made it a tier rarer.
    Raised,
    /// It is a sure material ([`sure`]), which is always Rare: chosen work brought it.
    Sure,
}

/// Until the next lucky moment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarityClock {
    /// The time of work left; of length 0 while the wait isn't drawn yet.
    #[serde(default, skip_serializing_if = "crate::state::is_default")]
    pub next: Countdown,
    /// Whether the job under way is the lucky one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lucky: bool,
}

/// Every thing found rare or better, by item: how many of each tier (Rare,
/// Masterwork, Fabled), by luck or passed on.
pub type Finds = BTreeMap<ItemId, [u32; 3]>;

/// This system's tuning part.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct RarityTuning {
    /// The shortest and longest wait for a lucky moment.
    pub wait: (Dec<Steps>, Dec<Steps>),
    /// The same until the first find.
    pub first_wait: (Dec<Steps>, Dec<Steps>),
    /// The chance of a Masterwork at a moment, for a job that never fails.
    pub masterwork: Dec<Chance>,
    /// The chance of a Fabled.
    pub fabled: Dec<Chance>,
    /// The least chance of success those two are divided by.
    pub chance_floor: Dec<Chance>,
    /// The quality a thing gains that was as rare already.
    pub again_ql: Dec<Ql>,
    /// The chance a tier is passed on by a job all of whose units have it.
    pub pass_material: Dec<Chance>,
    /// The same for a job that fits parts together.
    pub pass_fitted: Dec<Chance>,
    /// The chance of a Masterwork from a sure material ([`sure`]), whatever the job.
    pub sure_masterwork: Dec<Chance>,
    /// The chance of a Fabled from one.
    pub sure_fabled: Dec<Chance>,
    /// The rarest a wishbone makes a thing.
    pub raise_to: Rarity,
    /// The most levels one job's rare units teach.
    pub lesson_most: Dec<Pts>,
    /// What a Rare thing gives.
    pub rare: TierGives,
    /// What a Masterwork gives.
    pub supreme: TierGives,
    /// What a Fabled thing gives.
    pub fantastic: TierGives,
}

impl Default for RarityTuning {
    fn default() -> RarityTuning {
        let hours = |h: u64| Dec(Steps::secs(h * 3_600));
        let [rare, supreme, fantastic] = TierGives::defaults();
        RarityTuning {
            wait: (hours(3), hours(9)),
            first_wait: (hours(1), hours(3)),
            masterwork: Dec(Chance(31_250_000)),
            fabled: Dec(Chance(2_500_000)),
            chance_floor: Dec(Chance(250_000_000)),
            again_ql: Dec(Ql(2 * Ql::SCALE)),
            pass_material: Dec(Chance(200_000_000)),
            pass_fitted: Dec(Chance(800_000_000)),
            sure_masterwork: Dec(Chance(31_250_000)),
            sure_fabled: Dec(Chance(2_500_000)),
            raise_to: Rarity::Supreme,
            lesson_most: Dec(Pts::points(10)),
            rare,
            supreme,
            fantastic,
        }
    }
}

/// The place of `tier` among the three above common; `None` for common.
#[must_use]
pub const fn place(tier: Rarity) -> Option<usize> {
    match tier {
        Rarity::Common => None,
        Rarity::Rare => Some(0),
        Rarity::Supreme => Some(1),
        Rarity::Fantastic => Some(2),
    }
}

/// This system's clock in the time loop.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse,
    fire,
};

/// Whether `def` can give something rare. A project's pieces are no things of
/// their own, coins are none, and a search or a round of the grove brings none by itself.
#[must_use]
pub fn gives_rare(def: &ActionDef) -> bool {
    let brings = !def.outputs.is_empty() || def.extra.is_some();
    def.rarity && def.project.is_none() && (brings || def.kind == ActionKind::Improve)
}

/// Whether the character does something a lucky moment can come to: work that
/// can give something rare, or a fight.
#[must_use]
pub fn runs(content: &Content, world: &World) -> bool {
    match &world.activity {
        Activity::Working(work) => {
            let def = content.actions.get(work.action);
            // An upgrade with no step only brings its thing back.
            let restores = def.kind == ActionKind::Improve && work.step.is_none();
            gives_rare(def) && !restores
        }
        Activity::Fighting(_) => true,
        Activity::Idle | Activity::Dead { .. } => false,
    }
}

/// Steps until the next moment: never while the clock stands still or the job
/// under way is the lucky one, now while no wait is drawn.
fn next_due(sim: &Sim) -> u64 {
    let clock = &sim.world.rarity;
    if clock.lucky || !runs(&sim.content, &sim.world) {
        return u64::MAX;
    }
    u64::from(clock.next.remaining())
}

fn elapse(sim: &mut Sim, n: u64) {
    if !sim.world.rarity.lucky && runs(&sim.content, &sim.world) {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        sim.world.rarity.next.advance(n);
    }
}

/// Draws the wait if there is none; else the moment has come.
fn fire(sim: &mut Sim, _sink: &mut dyn Sink) {
    if sim.world.rarity.next.length() == 0 {
        let [x] = draws::<SPARK_DRAWS>(&mut sim.world.rng.rarity).0;
        sim.world.rarity.next = Countdown::new(wait(sim, x));
    } else {
        sim.world.rarity = RarityClock {
            next: Countdown::default(),
            lucky: true,
        };
    }
}

/// The wait the raw draw `x` gives, in steps.
fn wait(sim: &Sim, x: u32) -> u32 {
    let tuning = &sim.content.tuning.rarity;
    let (lo, hi) = if sim.world.finds.is_empty() {
        tuning.first_wait
    } else {
        tuning.wait
    };
    shorter(sim, span(x, lo.0.0, hi.0.0))
}

/// `steps` of waiting with what shortens it.
fn shorter(sim: &Sim, steps: u64) -> u32 {
    let steps = combat::fold(
        mods::everything(&sim.content, &sim.world),
        |t| matches!(t, Target::RarityGap),
        i64::try_from(steps).unwrap_or(i64::MAX),
    );
    u32::try_from(steps).unwrap_or(u32::MAX).max(1)
}

/// The average wait between two lucky moments as the character is now, once
/// something was found.
#[must_use]
pub fn average_wait(sim: &Sim) -> Steps {
    let (lo, hi) = sim.content.tuning.rarity.wait;
    Steps(shorter(sim, u64::midpoint(lo.0.0, hi.0.0)).into())
}

/// Ends the lucky moment, if the job under way had it, and says so.
pub(crate) fn take_lucky(world: &mut World) -> bool {
    std::mem::take(&mut world.rarity.lucky)
}

/// The lucky moment of the job under way, if it had one, is lost.
pub(crate) fn lose(world: &mut World, action: Option<ActionId>, sink: &mut dyn Sink) {
    if take_lucky(world) {
        sink.push(Event::LuckLost { action });
    }
}

/// The tier a lucky job of chance `chance` gives when it works, from the raw
/// draw `x`.
#[must_use]
pub fn tier(content: &Content, chance: Chance, x: u32) -> Rarity {
    let tuning = &content.tuning.rarity;
    let one = u64::from(Chance::ONE.0);
    let of = chance.max(tuning.chance_floor.0).0.max(1);
    let each = |share: Dec<Chance>| {
        let by = mul_div(u64::from(share.0.0), one, u64::from(of));
        u32::try_from(by.min(one)).unwrap_or(Chance::ONE.0)
    };
    let fabled = each(tuning.fabled);
    let masterwork = fabled.saturating_add(each(tuning.masterwork));
    if ppb_hit(x, Chance(fabled)) {
        Rarity::Fantastic
    } else if ppb_hit(x, Chance(masterwork)) {
        Rarity::Supreme
    } else {
        Rarity::Rare
    }
}

/// Takes one unit of the dearest thing out of `lists`: the highest value,
/// then the first.
pub(crate) fn dearest(content: &Content, lists: &mut [&mut Vec<Drop>]) -> Option<Drop> {
    let mut best: Option<(u64, usize, usize)> = None;
    for (l, list) in lists.iter().enumerate() {
        for (n, drop) in list.iter().enumerate() {
            let value = content.items.get(drop.item).value.0;
            if drop.count > 0 && best.is_none_or(|(most, ..)| value > most) {
                best = Some((value, l, n));
            }
        }
    }
    let (_, l, n) = best?;
    let drop = lists[l][n];
    lists[l][n].count -= 1;
    if lists[l][n].count == 0 {
        lists[l].remove(n);
    }
    Some(Drop { count: 1, ..drop })
}

/// Puts one `item` of `tier` and quality `ql` in the bank, room or not, counts
/// it and says so. A find is never lost to a full bank.
pub(crate) fn add(
    content: &Content,
    world: &mut World,
    (item, tier, ql): (ItemId, Rarity, Ql),
    how: How,
    sink: &mut dyn Sink,
) -> Option<InstanceId> {
    let ql = ql.clamp(Ql::MIN_MADE, Ql::MAX);
    records::got(world, item, 1, ql);
    let instance = if content.items.get(item).stack {
        let key = world.bank.put(item, tier, 1, ql);
        world.stats.got = world.stats.got.saturating_add(1);
        sink.push(Event::Got { key, count: 1, ql });
        None
    } else {
        let instance = world.new_instance();
        let made = Instance {
            rarity: tier,
            ..Instance::new(item, ql)
        };
        world.bank.instances.insert(instance, made);
        gear::take_up(content, world, instance);
        world.stats.made = world.stats.made.saturating_add(1);
        sink.push(Event::Made { instance, item, ql });
        Some(instance)
    };
    found(world, (item, tier), instance, how, sink);
    instance
}

/// Counts a thing found and says so.
fn found(
    world: &mut World,
    (item, tier): (ItemId, Rarity),
    instance: Option<InstanceId>,
    how: How,
    sink: &mut dyn Sink,
) {
    if let Some(at) = place(tier) {
        let n = &mut world.finds.entry(item).or_default()[at];
        *n = n.saturating_add(1);
    }
    sink.push(Event::Rarity {
        tier,
        item,
        instance,
        how,
    });
}

/// A lucky upgrade step makes its thing `tier`. One as rare already gains a
/// little quality instead, up to `limit`.
pub(crate) fn raise(
    content: &Content,
    world: &mut World,
    (id, limit): (InstanceId, Ql),
    tier: Rarity,
    sink: &mut dyn Sink,
) {
    let Some(held) = world.bank.instances.get_mut(&id) else {
        return;
    };
    let item = held.item;
    if tier > held.rarity {
        held.rarity = tier;
        found(world, (item, tier), Some(id), How::Luck, sink);
        return;
    }
    let more = held.ql.add_capped(content.tuning.rarity.again_ql.0);
    held.ql = more.min(limit).max(held.ql);
    held.best = held.best.max(held.ql);
    sink.push(Event::Rarity {
        tier: held.rarity,
        item,
        instance: Some(id),
        how: How::Again,
    });
}

/// A wishbone makes the thing `id` of `tier`. It counts as found, as any other.
fn raise_to(world: &mut World, id: InstanceId, tier: Rarity, sink: &mut dyn Sink) {
    let id = world.own(id);
    let Some(held) = world.bank.instances.get_mut(&id) else {
        return;
    };
    held.rarity = tier;
    let item = held.item;
    found(world, (item, tier), Some(id), How::Raised, sink);
}

/// The job under way is the lucky one, and gives `tier` if it can: the luck
/// is moved on to where it works and rolls that. For tests and tools.
#[cfg(feature = "cheats")]
pub(crate) fn force(sim: &mut Sim, want: Rarity) -> Result<(), crate::refusal::Refusal> {
    use crate::loot;
    use crate::luck::WORK_DRAWS;
    use crate::refusal::Refusal;

    /// More draws than any tier is rare.
    const TRIES: u32 = 100_000;
    if !runs(&sim.content, &sim.world) || want == Rarity::Common {
        return Err(Refusal::Unknown);
    }
    let content = std::sync::Arc::clone(&sim.content);
    match &sim.world.activity {
        Activity::Working(work) => {
            let def = content.actions.get(work.action);
            let plan = sim.plan_until(work.action, work.target, work.until)?;
            let chance = loot::job_chance(&content, def, plan.chance);
            let rng = &mut sim.world.rng.work;
            for _ in 0..TRIES {
                let d = draws::<WORK_DRAWS>(&mut rng.clone()).0;
                let works = def.never_fails || ppb_hit(d[0], plan.chance);
                if works && tier(&content, chance, d[2]) == want {
                    break;
                }
                rng.next_u32();
            }
        }
        Activity::Fighting(fight) => {
            let foe = fight
                .foe
                .as_ref()
                .map(|f| content.creatures.get(f.creature));
            let chance = foe.map_or(Chance::ONE, |foe| {
                loot::any_chance(content.loot.get(foe.loot))
            });
            let rng = &mut sim.world.rng.rarity;
            for _ in 0..TRIES {
                if tier(&content, chance, rng.clone().next_u32()) == want {
                    break;
                }
                rng.next_u32();
            }
        }
        Activity::Idle | Activity::Dead { .. } => {}
    }
    sim.world.rarity.lucky = true;
    Ok(())
}

/// The clock, saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RarityDto {
    /// The wait under way.
    pub next: TimerDto,
    /// Whether the job under way is the lucky one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lucky: bool,
}

impl SavePart for RarityClock {
    type Dto = RarityDto;

    fn to_dto(&self, _content: &Content) -> RarityDto {
        RarityDto {
            next: TimerDto::of(self.next),
            lucky: self.lucky,
        }
    }

    fn from_dto(dto: RarityDto, _load: &mut Loader<'_>) -> RarityClock {
        RarityClock {
            next: dto.next.countdown(),
            lucky: dto.lucky,
        }
    }
}

/// `finds`, saved: by item id.
pub(crate) fn finds_dto(finds: &Finds, content: &Content) -> BTreeMap<String, Vec<u32>> {
    let row = |(item, n): (&ItemId, &[u32; 3])| {
        let name = content.items.names.name(*item).to_owned();
        (name, n.to_vec())
    };
    finds.iter().map(row).collect()
}

/// The finds back; those of an item this content lacks are kept as orphans.
pub(crate) fn finds_from(dto: BTreeMap<String, Vec<u32>>, load: &mut Loader<'_>) -> Finds {
    let mut finds = Finds::new();
    for (name, row) in dto {
        let Some(item) = load.item(&name) else {
            load.orphan(format!("find:{name}"), &row);
            continue;
        };
        for (have, n) in finds.entry(item).or_default().iter_mut().zip(row) {
            *have = have.saturating_add(n);
        }
    }
    finds
}
