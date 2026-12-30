//! One job on a plot (ticket 0350): which is next, what it takes, and what it
//! does. The next job is always worked out from the state and never kept, so
//! what the player changes meanwhile counts at once.

use crate::allow::Taker;
use crate::content::Content;
use crate::content::kinds::action::{ActionDef, Input};
use crate::event::{Event, Sink};
use crate::gear;
use crate::ids::{ActionId, CropId, ItemId, ToolKind};
use crate::improve;
use crate::loot;
use crate::luck::{WORK_DRAWS, ppb_hit, span};
use crate::mods;
use crate::projects;
use crate::rarity::{self, How};
use crate::records;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Bank, Pick, Rarity, StackKey, Until, World};
use crate::units::{Chance, Mult, Pts, Ql, Steps, mul_div};
use crate::work::REFUSED_NOTHING_DUE;
use crate::work::check;
use crate::work::plan::{Pace, Plan, Take, an_hour, attempt, of_stack};
use crate::work::quality;

use super::rotation::{Order, keeps, order, place, soil_after, stands_for, to_sow};
use super::{FarmEvent, Growing, Plant, Plot, care_due, in_garden, in_season, open, plots};

/// The tool quality a job done by hand takes its time as.
const EVEN: Ql = Ql(50 * Ql::SCALE);
/// Steps in an hour.
const HOUR: u64 = Steps::secs(3_600).0;

/// What a job does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Looks after what grows.
    Care,
    /// Harvests what is ripe.
    Harvest,
    /// Sows what is planned.
    Sow,
    /// Betters the soil.
    Soil,
}

/// A job on a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    /// The plot, by its place.
    pub plot: u8,
    /// What it does there.
    pub what: Do,
    /// The crop it is about; none for the soil.
    pub crop: Option<CropId>,
}

/// Where what is sown comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seed {
    /// Kept back in the plot from its last harvest.
    Kept(Ql),
    /// A garden plant dug up before, by its place in the nursery.
    Plant(usize, Plant),
    /// From the bank or the pantry.
    Held(Take),
}

impl Seed {
    /// Its quality.
    #[must_use]
    pub const fn ql(&self) -> Ql {
        match self {
            Seed::Kept(ql) => *ql,
            Seed::Plant(_, plant) => plant.ql,
            Seed::Held(take) => take.ql,
        }
    }
}

/// What `plot` would be sown with if `crop` were next there; `None` when there
/// isn't enough. A rare unit is never sown.
#[must_use]
pub fn seed(content: &Content, world: &World, plot: &Plot, crop: CropId) -> Option<Seed> {
    if let Some(ql) = plot.kept(crop) {
        return Some(Seed::Kept(ql));
    }
    let nursery = world.farm.nursery.iter().enumerate();
    let own = nursery.filter(|(_, p)| plot.garden && p.crop == crop);
    // The oldest, then the best, then the first dug up.
    let own = own.max_by_key(|(at, p)| (p.picked, p.ql, std::cmp::Reverse(*at)));
    if let Some((at, plant)) = own {
        return Some(Seed::Plant(at, *plant));
    }
    let def = content.crops.get(crop);
    let asks = (u64::from(def.seed), None);
    let (key, way) = world.bank.pick_item_as(def.plant, asks, Pick::Best)?;
    Some(Seed::Held(of_stack(&world.bank, key, def.seed, way)))
}

/// Whether what `crop` gives has room, whichever stack its quality puts it in.
fn room(content: &Content, bank: &Bank, crop: CropId) -> bool {
    let item = content.crops.get(crop).item;
    let tiers = 0..=u8::from(bank.splits.contains_key(&item));
    let mut keys = tiers.map(|tier| StackKey {
        tier,
        ..StackKey::common(item)
    });
    keys.all(|key| bank.has_room_for(content, key))
}

/// What `plot` asks for once what grows there is looked after.
pub(super) fn wants_past_care(
    content: &Content,
    world: &World,
    plot: &Plot,
) -> Result<Option<Do>, Refusal> {
    if let Some(grows) = &plot.grows {
        return if world.now < grows.ripe {
            Ok(None)
        } else if room(content, &world.bank, grows.crop) {
            Ok(Some(Do::Harvest))
        } else {
            Err(Refusal::BankFull)
        };
    }
    let Some(crop) = to_sow(content, world, plot) else {
        return Ok(None);
    };
    super::grown(content, world, crop)?;
    match seed(content, world, plot, crop) {
        Some(_) => Ok(Some(Do::Sow)),
        None => Err(Refusal::NoInputs(content.crops.get(crop).plant)),
    }
}

/// What `plot` asks for now: nothing yet, a job, or one that can't be done
/// and why.
pub fn wants(content: &Content, world: &World, plot: &Plot) -> Result<Option<Do>, Refusal> {
    let care = |g: &Growing| care_due(content, g, world.now) > 0;
    if plot.grows.as_ref().is_some_and(care) {
        return Ok(Some(Do::Care));
    }
    wants_past_care(content, world, plot)
}

/// The next job due in the fields, or in the garden: the first plot's that
/// has one that can be done.
#[must_use]
pub fn next(content: &Content, world: &World, garden: bool) -> Option<Job> {
    let plots = plots(content, world);
    let mut own = (0u8..)
        .zip(plots.iter())
        .filter(|(_, p)| p.garden == garden);
    own.find_map(|(plot, p)| {
        let what = wants(content, world, p).ok()??;
        let crop = p.grows.map(|g| g.crop);
        let crop = crop.or_else(|| to_sow(content, world, p));
        Some(Job { plot, what, crop })
    })
}

/// The plot with the poorest soil: what is worked when nothing is due.
fn poorest(plots: &[Plot], garden: bool) -> Option<Job> {
    let own = (0u8..).zip(plots).filter(|(_, p)| p.garden == garden);
    let (plot, _) = own.min_by_key(|(at, p)| (p.soil, *at))?;
    Some(Job {
        plot,
        what: Do::Soil,
        crop: None,
    })
}

/// What a harvest of a plot comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harvest {
    /// The fewest and the most, the seed kept back too.
    pub count: (u64, u64),
    /// The lowest and the highest quality.
    pub ql: (Ql, Ql),
}

/// A harvest as it was grown: how many times it was looked after and its plant
/// was picked, and whether it was out of season when it was sown.
type Grown = (u8, u16, bool);

/// `n`, what a harvest gives by itself, with all that makes it more or less.
fn amount(
    content: &Content,
    plot: &Plot,
    crop: CropId,
    (cared, picked, off): Grown,
    n: u32,
) -> u64 {
    let farm = &content.tuning.farm;
    let soil = plot.soil.0 / Ql::SCALE;
    let follows = !plot.garden && order(content, plot.last, crop) == Order::Next;
    let turned = if follows { farm.turned.0 } else { 0 };
    let more = Mult::SCALE
        .saturating_add(farm.care_more.0.saturating_mul(cared.into()))
        .saturating_add(farm.soil_more.0.saturating_mul(soil))
        .saturating_add(turned)
        .saturating_add(if off { 0 } else { farm.in_season.0 })
        .saturating_sub(if off { farm.off.1.0 } else { 0 });
    let age = if plot.garden {
        let (each, most) = farm.older;
        let picked = u32::from(picked.min(most));
        farm.young.0.saturating_add(each.0.saturating_mul(picked))
    } else {
        Mult::SCALE
    };
    let scale = u64::from(Mult::SCALE);
    mul_div(
        u64::from(n),
        u64::from(more) * u64::from(age),
        scale * scale,
    )
}

/// The quality a harvest aims at: the soil and the seed together, and each
/// care, never more than the skill brings.
fn aim(content: &Content, plot: &Plot, eff: Pts, seed: Ql, cared: u8) -> Ql {
    let farm = &content.tuning.farm;
    let allowed = content.tuning.core.ql_from_skill.at(i64::from(eff.0));
    let grown = Ql(u32::midpoint(plot.soil.0, seed.0));
    let care = Ql(farm.care_ql.0.saturating_mul(cared.into()));
    grown.add_capped(care).min(allowed)
}

/// What `plot` would give with what grows there, or was planned, looked after
/// `cared` times; `None` with neither.
#[must_use]
pub fn harvest(sim: &Sim, plot: &Plot, cared: u8) -> Option<Harvest> {
    let (content, world) = (&*sim.content, &sim.world);
    let action = super::work_of(content, plot.garden)?;
    let (crop, ql, picked, off) = match (plot.grows, to_sow(content, world, plot)) {
        (Some(g), _) => (g.crop, g.ql, g.picked, g.off),
        (None, Some(crop)) => {
            let seed = seed(content, world, plot, crop);
            let picked = match &seed {
                Some(Seed::Plant(_, p)) => p.picked,
                _ => 0,
            };
            let off = !in_season(content, world, crop);
            (crop, seed.map_or(Ql::MIN_MADE, |s| s.ql()), picked, off)
        }
        (None, None) => return None,
    };
    let def = content.crops.get(crop);
    let plan = by_hand(sim, action, def.tool, def.level);
    let aim = aim(content, plot, plan.eff, ql, cared);
    let work = content.actions.get(action);
    let spread = quality::spread(&content.tuning.core, work, plan.familiarity);
    let of = |n| amount(content, plot, crop, (cared, picked, off), n);
    Some(Harvest {
        count: (of(def.gives.0), of(def.gives.1)),
        ql: with_more(quality::range(aim, spread), more_ql(sim, &plan)),
    })
}

/// The quality `plan`'s tool adds to a harvest, by its rarity and its metal.
fn more_ql(sim: &Sim, plan: &Plan) -> Ql {
    let held = plan.tool.and_then(|id| sim.world.bank.instances.get(&id));
    held.map_or(Ql::ZERO, |held| gear::more_ql(&sim.content, held))
}

/// The range `ql` with `more` on both its ends.
fn with_more((lo, hi): (Ql, Ql), more: Ql) -> (Ql, Ql) {
    (lo.add_capped(more), hi.add_capped(more))
}

/// One attempt of `action` with the best tool of `kind` there is, or by hand:
/// nobody is ever stuck for want of one.
fn by_hand(sim: &Sim, action: ActionId, kind: Option<ToolKind>, difficulty: Pts) -> Plan {
    let (content, world, bank) = (&*sim.content, &sim.world, &sim.world.bank);
    let tool =
        kind.and_then(|kind| gear::best_tool(content, world, bank, (kind, gear::Work::At(action))));
    let hand = tool.map(|(id, ql)| check::in_hand(content, bank, id, ql));
    let pace = match (kind, hand) {
        (None, _) => EVEN,
        (Some(_), hand) => hand.map_or(Ql::ZERO, |t| t.ql),
    };
    attempt(sim, action, hand, difficulty, Pace::Tool(pace))
}

/// How hard it is to better the soil of `plot` while the skill allows `limit`.
fn hard(content: &Content, plot: &Plot, limit: Ql) -> Pts {
    let soil = plot.soil.min(limit).0;
    content.tuning.core.upgrade_difficulty.at(i64::from(soil))
}

/// One stroke at the soil with the farm's work `action`: what fills the time of
/// work without end, so what tells how fast it teaches.
#[must_use]
pub fn stroke(sim: &Sim, action: ActionId) -> Plan {
    let (content, world) = (&*sim.content, &sim.world);
    let def = content.actions.get(action);
    let plots = plots(content, world);
    let soil = poorest(&plots, in_garden(content, action));
    let soil = soil.and_then(|job| plots.get(usize::from(job.plot)));
    let limit = improve::limit(content, world, action);
    let difficulty = soil.map_or(def.difficulty, |plot| hard(content, plot, limit));
    let own = def.tool.as_ref().map(|t| t.kind);
    by_hand(sim, action, own, difficulty)
}

/// The kind of tool `job` is done with: a crop's own for its harvest, none for
/// sowing the garden, the work's `own` for all else.
fn tool_of(job: Job, content: &Content, garden: bool, own: Option<ToolKind>) -> Option<ToolKind> {
    let crop = job.crop.map(|crop| content.crops.get(crop));
    match (job.what, crop) {
        (Do::Harvest, Some(crop)) => crop.tool,
        (Do::Sow, _) if garden => None,
        _ => own,
    }
}

/// The kind of tool the farm's work `action` is done with on `plot`, or with none
/// named on the next that waits for it; while nothing does, what its crop will be
/// harvested with, else what the soil is worked with.
#[must_use]
pub fn tool(sim: &Sim, action: ActionId, plot: Option<u8>) -> Option<ToolKind> {
    let (content, world) = (&*sim.content, &sim.world);
    let garden = in_garden(content, action);
    let own = content.actions.get(action).tool.as_ref().map(|t| t.kind);
    let plots = plots(content, world);
    let there = plot.and_then(|at| Some((at, plots.get(usize::from(at))?)));
    let Some((plot, there)) = there else {
        let job = next(content, world, garden);
        return job.map_or(own, |job| tool_of(job, content, garden, own));
    };
    let crop = there.grows.as_ref().map(|g| g.crop);
    let harvest = crop.and_then(|crop| content.crops.get(crop).tool);
    match wants(content, world, there) {
        Ok(Some(what)) => tool_of(Job { plot, what, crop }, content, garden, own),
        _ => harvest.or(own),
    }
}

/// The plan of the next job of the farm's work `def`, which goes on `until`
/// then.
pub(crate) fn plan(sim: &Sim, action: ActionId, def: &ActionDef, until: Until) -> Plan {
    let (content, world) = (&*sim.content, &sim.world);
    let core = &content.tuning.core;
    let farm = &content.tuning.farm;
    let garden = in_garden(content, action);
    let plots = plots(content, world);
    let due = next(content, world, garden);
    let own = def.tool.as_ref().map(|t| t.kind);
    let soil = || poorest(&plots, garden).filter(|_| until != Until::Due);
    let Some(job) = due.or_else(soil) else {
        let mut missing = sim.barred(def);
        // A harvest with no room is no end without a word.
        let full = |p: &Plot| wants(content, world, p) == Err(Refusal::BankFull);
        missing.push(if plots.iter().any(full) {
            Refusal::BankFull
        } else {
            Refusal::Rule(REFUSED_NOTHING_DUE)
        });
        return Plan {
            missing,
            ..by_hand(sim, action, own, def.difficulty)
        };
    };
    let plot = &plots[usize::from(job.plot)];
    let crop = job.crop.map(|crop| content.crops.get(crop));
    let limit = improve::limit(content, world, action);
    let kind = tool_of(job, content, garden, own);
    let difficulty = crop.map_or_else(
        || hard(content, plot, limit),
        |crop| Pts(crop.level.0.saturating_add(farm.harder.0)),
    );
    let mut plan = by_hand(sim, action, kind, difficulty);
    plan.missing = sim.barred(def);
    plan.plot = Some(job);
    plan.spread = quality::spread(core, def, plan.familiarity);
    // A metal's second one and its quality are for what is harvested.
    (plan.double, plan.more_ql) = (Chance::ZERO, Ql::ZERO);
    plan.target = core.ql_from_skill.at(i64::from(plan.eff.0));
    match job.what {
        Do::Sow => {
            let seed = job.crop.and_then(|crop| seed(content, world, plot, crop));
            if let Some(Seed::Held(take)) = seed {
                plan.takes.push(take);
            }
        }
        Do::Soil if world.farm.compost && plot.soil < limit => {
            let tag = farm.compost.map(|(tag, _)| tag);
            let one = tag.map(|tag| Input::Tag {
                tag,
                count: 1,
                min_ql: None,
            });
            let by = Taker::Compost;
            let stacks =
                one.map(|one| projects::stacks(content, world, (by, &one), Pick::Worst, 1));
            let plainest = stacks.and_then(|all| all.first().copied());
            let take = plainest.map(|(key, ..)| of_stack(&world.bank, key, 1, Pick::Worst));
            plan.takes.extend(take);
        }
        Do::Harvest => {
            if let Some(g) = &plot.grows {
                plan.target = aim(content, plot, plan.eff, g.ql, g.cared);
                plan.double = gear::metal::double(content, &world.bank, plan.tool, def);
                plan.more_ql = more_ql(sim, &plan);
            }
        }
        Do::Soil | Do::Care => {}
    }
    plan.ql = with_more(quality::range(plan.target, plan.spread), plan.more_ql);
    // What a crop teaches goes by how long it grows, as it comes up as often. Not
    // so its sowing, which digging it up again could repeat at once.
    if let Some(crop) = crop.filter(|_| job.what != Do::Sow) {
        // One long known teaches as a harder one, or good order would cost skill.
        let easiest = world.skill(def.skill).0.saturating_sub(farm.easiest.0);
        if difficulty.0 < easiest {
            let harder = by_hand(sim, action, kind, Pts(easiest));
            (plan.gain, plan.gain_fail) = (harder.gain, harder.gain_fail);
            plan.pre_tool = harder.pre_tool;
        }
        let hours = mul_div(farm.crop_gain_hour.0.into(), crop.grow.into(), HOUR);
        let (own, whole) = farm.crop_gain;
        let grow = u64::from(crop.grow).min(whole.0);
        let gain = mul_div(own.0.into(), grow, whole.0.max(1)).saturating_add(hours);
        let of = |p: Pts| {
            let by = mul_div(p.0.into(), gain, def.base_gain.0.max(1).into());
            Pts(u32::try_from(by).unwrap_or(u32::MAX)).min(core.gain_cap)
        };
        plan.gain = of(plan.gain);
        plan.gain_fail = of(plan.gain_fail);
        plan.pre_tool = (of(plan.pre_tool.0), of(plan.pre_tool.1));
        let gains = (plan.gain, plan.gain_fail);
        plan.gain_per_hour = an_hour(sim, def.skill, plan.chance, gains, plan.steps);
    }
    plan
}

/// Betters the soil of plot `at` by `times` strokes, never past `limit`.
fn better(content: &Content, world: &mut World, at: usize, times: Mult, limit: Ql) {
    let Some(plot) = open(content, world).get_mut(at) else {
        return;
    };
    let stroke = content.tuning.farm.soil_gain.at(i64::from(plot.soil.0));
    let by = u32::try_from(times.apply(u64::from(stroke.0))).unwrap_or(u32::MAX);
    plot.soil = plot.soil.max(plot.soil.add_capped(Ql(by)).min(limit));
}

/// Does what `plan` planned; a miss only takes its time. A lucky job brings one
/// `rare` thing beside: of what grows in the plot or is planned there, else of
/// what its soil hides. Says whether it did.
pub(crate) fn done(
    content: &Content,
    world: &mut World,
    plan: &Plan,
    (job, d): (Job, [u32; WORK_DRAWS]),
    rare: Option<(Rarity, How)>,
    sink: &mut dyn Sink,
) -> bool {
    let at = usize::from(job.plot);
    let Some(plot) = open(content, world).get(at).copied() else {
        return false;
    };
    let farm = &content.tuning.farm;
    let limit = improve::limit(content, world, plan.action);
    let ql = plan.made(d[1]);
    match (job.what, job.crop) {
        (Do::Soil, _) => {
            let compost = farm.compost.filter(|_| !plan.takes.is_empty());
            let times = compost.map_or(Mult::ONE, |(_, times)| times);
            better(content, world, at, times, limit);
            if let Some(finds) = content.actions.get(plan.action).extra {
                // What has no room is passed by.
                loot::roll(content, world, finds, (Mult::ONE, ql), sink);
            }
        }
        (Do::Care, _) => {
            if let Some(grows) = &mut world.farm.plots[at].grows {
                grows.cared = grows.cared.saturating_add(1);
            }
            better(content, world, at, farm.soil_care, limit);
        }
        (Do::Sow, Some(crop)) => {
            let (ql, picked) = match seed(content, world, &plot, crop) {
                // Its units are taken already.
                _ if !plan.takes.is_empty() => (plan.takes[0].ql, 0),
                Some(Seed::Plant(at, plant)) => {
                    world.farm.nursery.remove(at);
                    (plant.ql, plant.picked)
                }
                Some(Seed::Kept(ql)) => (ql, 0),
                Some(Seed::Held(_)) | None => return false,
            };
            let row = Growing {
                crop,
                sown: world.now,
                ripe: ripe_from(content, world, crop),
                off: !in_season(content, world, crop),
                cared: 0,
                ql,
                picked,
                told: false,
                step: None,
            };
            let instead = in_place_of(content, world, &plot, crop);
            let plot = &mut world.farm.plots[at];
            plot.keep(|own| own != crop);
            let step = plot.step_on();
            plot.grows = Some(Growing { step, ..row });
            if plot.auto {
                let mut own = *plot;
                own.plan_itself(content, world, at);
                world.farm.plots[at] = own;
            }
            let plot = job.plot;
            sink.push(Event::Farm(FarmEvent::Sown { plot, crop }));
            if let Some(planned) = instead {
                sink.push(Event::Farm(FarmEvent::Instead {
                    plot,
                    crop,
                    planned,
                }));
            }
        }
        (Do::Harvest, Some(crop)) => {
            let ground = (&plot, soil_after(content, &plot, crop, limit));
            let twice = ppb_hit(d[3], plan.double);
            gather(
                content,
                world,
                ground,
                (job.plot, crop),
                (ql, d[5], twice),
                sink,
            );
        }
        (Do::Sow | Do::Harvest, None) => {}
    }
    let grown = job.crop.or(plot.grows.map(|g| g.crop)).or(plot.plan);
    let item = grown.map(|crop| content.crops.get(crop).item);
    let item = item.or_else(|| hidden(content, plan.action));
    let Some((item, (tier, how))) = item.zip(rare) else {
        return false;
    };
    rarity::add(content, world, (item, tier, plan.ql.1), how, sink);
    true
}

/// The crop whose seed lacked where `crop` is sown in the player's rotation of
/// `plot`; none where it is what the season asks for.
fn in_place_of(content: &Content, world: &World, plot: &Plot, crop: CropId) -> Option<CropId> {
    let due = plot.plan.filter(|_| plot.rotates() && !plot.auto)?;
    let asked = stands_for(content, world, plot, due);
    (crop != due && crop != asked).then_some(asked)
}

/// The dearest thing the soil hides from `action`.
fn hidden(content: &Content, action: ActionId) -> Option<ItemId> {
    let finds = content.loot.get(content.actions.get(action).extra?);
    let items = finds.entries.iter().map(|row| row.item);
    items.max_by_key(|&item| (content.items.get(item).value, std::cmp::Reverse(item)))
}

/// How long `crop` grows if it starts now: longer out of season.
#[must_use]
pub fn grows_for(content: &Content, world: &World, crop: CropId) -> Steps {
    let grow = mods::faster_growth(content, world, content.crops.get(crop).grow);
    let grow = u64::from(grow);
    if in_season(content, world, crop) {
        Steps(grow)
    } else {
        Steps(grow.saturating_add(content.tuning.farm.off.0.apply(grow)))
    }
}

/// When `crop` is ripe if it starts to grow now.
fn ripe_from(content: &Content, world: &World, crop: CropId) -> Steps {
    let grow = grows_for(content, world, crop);
    Steps(world.now.0.saturating_add(grow.0))
}

/// The place in `plot`'s kept seed for that of `crop`: what its family had
/// there, else a free one.
fn slot(content: &Content, plot: &Plot, crop: CropId) -> Option<usize> {
    let own = place(content, crop);
    let mut stock = plot.stock.iter();
    let family = stock.position(|s| s.is_some_and(|(kept, _)| place(content, kept) == own));
    family.or_else(|| plot.stock.iter().position(Option::is_none))
}

/// Harvests `crop` from `plot`, at quality `ql` and by the draw `x`, `twice` as
/// much by the tool's metal, which leaves its soil at `soil`.
fn gather(
    content: &Content,
    world: &mut World,
    (plot, soil): (&Plot, Ql),
    (at, crop): (u8, CropId),
    (ql, x, twice): (Ql, u32, bool),
    sink: &mut dyn Sink,
) {
    let Some(grows) = plot.grows else {
        return;
    };
    let def = content.crops.get(crop);
    let n = span(x, def.gives.0.into(), def.gives.1.into());
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    let count = amount(
        content,
        plot,
        crop,
        (grows.cared, grows.picked, grows.off),
        n,
    );
    let count = if twice {
        count.saturating_mul(2)
    } else {
        count
    };
    let again = Growing {
        crop,
        sown: world.now,
        ripe: ripe_from(content, world, crop),
        off: !in_season(content, world, crop),
        cared: 0,
        ql,
        picked: grows.picked.saturating_add(1),
        told: false,
        step: None,
    };
    // A field sown with the same again, or its family, keeps back what that
    // takes; older seed of the family goes back to the bank if it has room.
    let sown = u64::from(def.seed);
    let mut slot = slot(content, plot, crop)
        .filter(|_| !plot.garden && def.plant == def.item && count >= sown)
        .filter(|_| keeps(content, plot, crop));
    let old = slot.and_then(|slot| plot.stock[slot]);
    if let Some((old, old_ql)) = old {
        let old = content.crops.get(old);
        let key = StackKey {
            tier: world.bank.tier_of(old.plant, old_ql),
            ..StackKey::common(old.plant)
        };
        // The harvest was promised its place.
        let bank = &world.bank;
        let harvest = StackKey {
            tier: bank.tier_of(def.item, ql),
            ..StackKey::common(def.item)
        };
        let new = |key: &StackKey| !content.in_pantry(key.item) && bank.stack(*key).is_none();
        let asks = [key, harvest].iter().filter(|key| new(key)).count();
        if !new(&key) || asks <= usize::from(bank.free(content)) {
            let count = u64::from(old.seed);
            let key = world.bank.put(old.plant, Rarity::Common, count, old_ql);
            sink.push(Event::Got {
                key,
                count,
                ql: old_ql,
            });
        } else {
            slot = None;
        }
    }
    let keeps = slot.is_some();
    let row = &mut world.farm.plots[usize::from(at)];
    row.grows = plot.garden.then_some(again);
    row.soil = soil;
    if let Some(slot) = slot {
        row.stock[slot] = Some((crop, ql));
    }
    row.last = Some(crop);
    let put = if keeps { count - sown } else { count };
    if put > 0 {
        let key = world.bank.put(def.item, Rarity::Common, put, ql);
        world.stats.got = world.stats.got.saturating_add(put);
        records::got(world, def.item, put, ql);
        sink.push(Event::Got {
            key,
            count: put,
            ql,
        });
    }
    records::did(world, "harvest");
    sink.push(Event::Farm(FarmEvent::Harvest {
        plot: at,
        crop,
        count,
        ql,
    }));
}
