//! The farm (ticket 0350): fields that are sown anew each time, and garden
//! beds whose plants stay and are picked again and again.
//!
//! **What grows needs no clock of its own.** A plant holds the moments it was
//! sown and is ripe, both of `World.now`, so how far it is follows from the
//! time alone, live or away, however the time is split. A ripe crop waits, and
//! so does the care it could have had: being away loses nothing.
//!
//! **The work** is two actions of kind `Tend` of one skill, one for the fields
//! and one for the garden; the tuning names them. Each attempt is one job, worked out from the state when it is
//! planned ([`jobs`]): the first plot with something due is looked after,
//! harvested or sown. With nothing due a round (`Until::Due`) is over, and
//! other work betters the soil.
//!
//! **The year and rotation** (ticket 0352): crops have seasons ([`seasons`]),
//! and the order they follow each other in betters or wears a field
//! ([`rotation`]).
//!
//! **Seed.** What is sown is what is harvested. A field sown again with the
//! same crop keeps back its own seed, at the quality of that harvest, so a
//! line of seed gets better, up to what the soil and the skill allow.
//!
//! ```text
//! care k of n comes due at sown + grow x k / (n + 1)
//! amount  = gives x (1 + care_more x cared + soil_more x soil + turned
//!                      + in season, or - out of it)
//!                 x (garden: young + older x times picked)                 one floor
//! quality = roll(min(ql_from_skill(eff), (soil + seed) / 2 + care_ql x cared), spread)
//! ```
//!
//! A world that never farmed has an empty part: [`plots`] says the plots it
//! starts with, and the first command or job writes them down.

use std::borrow::Cow;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::allow::Taker;
use crate::command::Command;
use crate::content::Content;
use crate::content::cx::{Cx, Origin};
use crate::content::kinds::action::{Input, RawInput, Req, resolve_inputs};
use crate::event::{Event, Sink};
use crate::ids::{ActionId, CropId, ItemId, SkillId, TagId, ToolKind};
use crate::projects;
use crate::refusal::Refusal;
use crate::sim::Sim;
use crate::state::{Pick, Rarity, StackKey, Until, World};
use crate::time::Hooks;
use crate::units::{Coins, Curve, Dec, Mult, Pts, Ql, Steps, Worth, mul_div};
use crate::work;

mod jobs;
pub mod rotation;
mod save;
pub mod seasons;

pub use jobs::{Do, Harvest, Job, Seed, grows_for, harvest, next, seed, stroke, tool, wants};
pub(crate) use jobs::{done, plan};
pub use rotation::{Family, Order, STEPS, to_sow};
pub(crate) use save::adopt;
pub use save::{FarmDto, PlantDto, PlotDto};
pub(crate) use seasons::skip;
pub use seasons::{Season, Year, in_season, season};

/// The text key of a crop refused for a plot it doesn't grow in.
pub const REFUSED_WRONG_PLOT: &str = "refused.wrong_plot";
/// The text key of a plan for a bed whose plant stays.
pub const REFUSED_PLANTED: &str = "refused.planted";
/// The text key of a plot with nothing to dig up.
pub const REFUSED_NOTHING_GROWS: &str = "refused.nothing_grows";
/// The text key of one more plot refused because all are made.
pub const REFUSED_ALL_PLOTS: &str = "refused.all_plots";

/// What the player asks of this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FarmCmd {
    /// Says what is sown in a plot next (none: it is left empty).
    Plan {
        /// The plot, by its place.
        plot: u8,
        /// The crop.
        crop: Option<CropId>,
    },
    /// The same for every plot the crop can be sown in.
    PlanAll {
        /// The crop.
        crop: CropId,
    },
    /// Takes out what grows: a field's seed comes back, a bed's plant goes to
    /// the nursery as old and good as it is. A rotation stays, at its next step,
    /// or at the one dug up where other fields share it, so that they go on
    /// together; a plot with one crop alone is left empty.
    DigUp {
        /// The plot, by its place.
        plot: u8,
    },
    /// Makes one more field, or bed.
    Clear {
        /// Whether it is a bed.
        garden: bool,
    },
    /// Whether work on the soil uses compost.
    Compost {
        /// On or off.
        on: bool,
    },
    /// Puts a crop at a step of a field's rotation, or takes the step out.
    Step {
        /// The plot, by its place.
        plot: u8,
        /// The step; the one after the last makes one more.
        step: u8,
        /// The crop.
        crop: Option<CropId>,
    },
    /// Has a field sown with a rotation in good order of what is in season
    /// ([`rotation::planned`]), from now on.
    Auto {
        /// The plot, by its place.
        plot: u8,
    },
    /// Gives every field the rotation of this one, all at the same step.
    RotateAll {
        /// The plot, by its place.
        plot: u8,
    },
}

/// This system's part of the world: nothing until the first farm work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farm {
    /// The fields and beds, in the order they were made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plots: Vec<Plot>,
    /// Garden plants dug up, to be planted again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nursery: Vec<Plant>,
    /// Whether work on the soil uses compost.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compost: bool,
    /// How far the year is.
    #[serde(default, skip_serializing_if = "crate::state::is_default")]
    pub year: Year,
}

/// A field or a garden bed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    /// Whether it is a garden bed.
    pub garden: bool,
    /// How good its soil is.
    pub soil: Ql,
    /// What is sown next.
    pub plan: Option<CropId>,
    /// The crops of its rotation, in turn; none for one crop alone.
    pub row: [Option<CropId>; STEPS],
    /// The step of it that is sown next.
    pub turn: u8,
    /// Whether its rotation is planned for it anew as it goes on.
    pub auto: bool,
    /// Seed kept back from its harvests, for one sowing each, and its quality.
    pub stock: [Option<(CropId, Ql)>; STEPS],
    /// What grows in it.
    pub grows: Option<Growing>,
    /// The crop last harvested here.
    pub last: Option<CropId>,
    /// Whether it was said that the work passes it by.
    pub passed: bool,
}

/// What grows in a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Growing {
    /// The crop.
    pub crop: CropId,
    /// When it was sown, or last picked.
    pub sown: Steps,
    /// When it is ripe.
    pub ripe: Steps,
    /// Whether it was out of season then.
    pub off: bool,
    /// How many times it was looked after since.
    pub cared: u8,
    /// The quality of its seed; a garden plant's, of its last harvest.
    pub ql: Ql,
    /// How many times a garden plant was picked.
    pub picked: u16,
    /// Whether it was said to be ripe.
    pub told: bool,
    /// The step of the field's rotation it was sown for, if it was for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u8>,
}

/// A garden plant out of the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plant {
    /// The crop.
    pub crop: CropId,
    /// Its quality.
    pub ql: Ql,
    /// How many times it was picked.
    pub picked: u16,
}

/// What happened in this system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum FarmEvent {
    /// Something was sown or planted.
    Sown {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
    },
    /// It went in the place of the crop due in the player's rotation, for want
    /// of seed.
    Instead {
        /// The plot.
        plot: u8,
        /// The crop sown.
        crop: CropId,
        /// The one there was no seed of.
        planned: CropId,
    },
    /// A crop is ripe.
    Ripe {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
    },
    /// A crop was harvested.
    Harvest {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
        /// How much, the seed kept back too.
        count: u64,
        /// Its quality.
        ql: Ql,
    },
    /// Work goes on without a ripe crop: the bank has no room for it.
    NoRoom {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
    },
    /// Work goes on without a plot to sow: there is no seed for it.
    NoSeed {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
    },
    /// What grew was taken out.
    DugUp {
        /// The plot.
        plot: u8,
        /// The crop.
        crop: CropId,
    },
    /// One more plot was made.
    Cleared {
        /// Whether it is a bed.
        garden: bool,
    },
    /// The season turned.
    Season {
        /// The one that began.
        season: Season,
    },
}

/// One more plot, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMore {
    /// The skill it asks for.
    pub level: Dec<Pts>,
    /// Its price.
    pub coins: Dec<Worth>,
    /// What it takes.
    #[serde(default)]
    pub inputs: Vec<RawInput>,
}

/// One kind of plot, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGround {
    /// The action that works it.
    pub work: String,
    /// How many there are at the start.
    pub start: u8,
    /// Those that can be made, in order.
    pub more: Vec<RawMore>,
}

const fn nothing() -> Dec<Mult> {
    Dec(Mult::ZERO)
}

/// A family of crops, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFamily {
    /// Its id, which crops name.
    pub id: String,
    /// The share of the way to the skill's limit a harvest betters the soil by.
    #[serde(default = "nothing")]
    pub feeds: Dec<Mult>,
    /// The share of the way to new soil it wears it by.
    #[serde(default = "nothing")]
    pub takes: Dec<Mult>,
}

/// This system's tuning part, as content writes it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFarm {
    /// The fields.
    pub fields: RawGround,
    /// The garden's beds.
    pub beds: RawGround,
    /// The soil a plot starts with.
    pub soil: Dec<Ql>,
    /// What one good stroke adds to the soil, by the soil it is.
    pub soil_gain: Curve<Ql, Ql>,
    /// How many strokes one care is worth to the soil.
    pub soil_care: Dec<Mult>,
    /// What a unit of compost multiplies a stroke by, and its tag.
    pub compost: (String, Dec<Mult>),
    /// How much more each care gives.
    pub care_more: Dec<Mult>,
    /// The quality each care adds.
    pub care_ql: Dec<Ql>,
    /// How much more each point of soil gives.
    pub soil_more: Dec<Mult>,
    /// How much more a crop of the next family on the wheel gives.
    pub turned: Dec<Mult>,
    /// The families, each before the one that goes best after it.
    pub wheel: Vec<RawFamily>,
    /// The share of the way up the soil goes for a crop of the next family.
    pub next: Dec<Mult>,
    /// The share of the way down it goes for the same family again.
    pub again: Dec<Mult>,
    /// How long a season is.
    pub season: Dec<Steps>,
    /// How much more a crop in season gives.
    pub in_season: Dec<Mult>,
    /// How much longer a crop out of season grows, and how much less it gives.
    pub off: (Dec<Mult>, Dec<Mult>),
    /// The share of a harvest a new garden plant gives.
    pub young: Dec<Mult>,
    /// How much of a harvest each picking adds to that, and how many do.
    pub older: (Dec<Mult>, u16),
    /// How much harder a job is than its crop's level.
    pub harder: Dec<Pts>,
    /// How far below the skill a crop is at most, for what it teaches.
    pub easiest: Dec<Pts>,
    /// The skill ten seconds of work on a crop give, and how long a crop has to
    /// grow for all of it: one that comes up more often gives that much less.
    pub crop_gain: (Dec<Pts>, Dec<Steps>),
    /// How much more for each hour it grows.
    pub crop_gain_hour: Dec<Pts>,
}

/// One more plot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct More {
    /// The skill it asks for.
    pub level: Pts,
    /// Its price.
    pub coins: Coins,
    /// What it takes.
    pub inputs: Vec<Input>,
}

/// One kind of plot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    /// The action that works it; none on content without a farm.
    pub work: Option<ActionId>,
    /// How many there are at the start.
    pub start: u8,
    /// Those that can be made, in order.
    pub more: Vec<More>,
}

/// This system's tuning part ([`RawFarm`] says what each is).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(missing_docs, reason = "each is written up once, on `RawFarm`")]
pub struct FarmTuning {
    pub fields: Ground,
    pub beds: Ground,
    pub soil: Ql,
    pub soil_gain: Curve<Ql, Ql>,
    pub soil_care: Mult,
    pub compost: Option<(TagId, Mult)>,
    pub care_more: Mult,
    pub care_ql: Ql,
    pub soil_more: Mult,
    pub turned: Mult,
    pub wheel: Vec<Family>,
    pub next: Mult,
    pub again: Mult,
    pub season: Steps,
    pub in_season: Mult,
    pub off: (Mult, Mult),
    pub young: Mult,
    pub older: (Mult, u16),
    pub harder: Pts,
    pub easiest: Pts,
    pub crop_gain: (Pts, Steps),
    pub crop_gain_hour: Pts,
}

impl FarmTuning {
    /// The fields, or the garden's beds.
    #[must_use]
    pub const fn ground(&self, garden: bool) -> &Ground {
        if garden { &self.beds } else { &self.fields }
    }
}

/// Builds `raw`.
pub(crate) fn resolve_tuning(raw: &RawFarm, at: &Origin, cx: &mut Cx) -> FarmTuning {
    let mut ground = |raw: &RawGround| Ground {
        work: Some(cx.action(at, &raw.work)),
        start: raw.start,
        more: raw
            .more
            .iter()
            .map(|m| More {
                level: m.level.0,
                coins: cx.whole(at, "coins", Some(&m.coins)),
                inputs: resolve_inputs(&m.inputs, at, cx),
            })
            .collect(),
    };
    let (fields, beds) = (ground(&raw.fields), ground(&raw.beds));
    let wheel = raw.wheel.iter().map(|f| Family {
        id: f.id.clone(),
        feeds: f.feeds.0,
        takes: f.takes.0,
    });
    FarmTuning {
        fields,
        beds,
        soil: raw.soil.0,
        soil_gain: raw.soil_gain.clone(),
        soil_care: raw.soil_care.0,
        compost: Some((cx.tag(at, &raw.compost.0), raw.compost.1.0)),
        care_more: raw.care_more.0,
        care_ql: raw.care_ql.0,
        soil_more: raw.soil_more.0,
        turned: raw.turned.0,
        wheel: wheel.collect(),
        next: raw.next.0,
        again: raw.again.0,
        season: raw.season.0,
        in_season: raw.in_season.0,
        off: (raw.off.0.0, raw.off.1.0),
        young: raw.young.0,
        older: (raw.older.0.0, raw.older.1),
        harder: raw.harder.0,
        easiest: raw.easiest.0,
        crop_gain: (raw.crop_gain.0.0, raw.crop_gain.1.0),
        crop_gain_hour: raw.crop_gain_hour.0,
    }
}

/// The plots a new farm has.
fn first_plots(content: &Content) -> Vec<Plot> {
    let farm = &content.tuning.farm;
    let of = |garden: bool| {
        let plot = Plot {
            garden,
            soil: farm.soil,
            ..Plot::default()
        };
        std::iter::repeat_n(plot, usize::from(farm.ground(garden).start))
    };
    of(false).chain(of(true)).collect()
}

/// The plots of a farm nobody worked yet, each field with a rotation of what
/// can be grown now.
fn fresh_plots(content: &Content, world: &World) -> Vec<Plot> {
    let mut plots = first_plots(content);
    for (n, plot) in plots.iter_mut().filter(|p| !p.garden).enumerate() {
        plot.plan_itself(content, world, n);
    }
    plots
}

/// Every plot, in the order they were made; a farm nobody worked yet has
/// those it starts with.
#[must_use]
pub fn plots<'a>(content: &Content, world: &'a World) -> Cow<'a, [Plot]> {
    if world.farm.plots.is_empty() {
        Cow::Owned(fresh_plots(content, world))
    } else {
        Cow::Borrowed(&world.farm.plots)
    }
}

/// The plots, written down in the world.
fn open<'a>(content: &Content, world: &'a mut World) -> &'a mut Vec<Plot> {
    if world.farm.plots.is_empty() {
        world.farm.plots = fresh_plots(content, world);
    }
    &mut world.farm.plots
}

/// Whether `action` is the farm's work.
#[must_use]
pub fn plans(content: &Content, action: ActionId) -> bool {
    [false, true]
        .into_iter()
        .any(|garden| work_of(content, garden) == Some(action))
}

/// Whether the farm's work `action` is the garden's.
#[must_use]
pub fn in_garden(content: &Content, action: ActionId) -> bool {
    work_of(content, true) == Some(action)
}

/// Whether a crop of the farm's work `action` is harvested with a tool of
/// `kind`.
#[must_use]
pub fn harvests_with(content: &Content, action: ActionId, kind: ToolKind) -> bool {
    let garden = in_garden(content, action);
    let mut crops = content.crops.iter();
    plans(content, action) && crops.any(|(_, c)| c.garden == garden && c.tool == Some(kind))
}

/// The work of the fields, or of the garden.
#[must_use]
pub fn work_of(content: &Content, garden: bool) -> Option<ActionId> {
    content.tuning.farm.ground(garden).work
}

/// The skill a plot's crops and its making ask for.
#[must_use]
pub fn skill_of(content: &Content, garden: bool) -> Option<SkillId> {
    work_of(content, garden).map(|work| content.actions.get(work).skill)
}

/// Whether `crop` can be sown at the character's level, or why not.
pub fn grown(content: &Content, world: &World, crop: CropId) -> Result<(), Refusal> {
    if crop.0 >= content.crops.len() {
        return Err(Refusal::Unknown);
    }
    let def = content.crops.get(crop);
    let Some(skill) = skill_of(content, def.garden) else {
        return Err(Refusal::Unknown);
    };
    if world.skill(skill) < def.level {
        return Err(Refusal::Locked(Req::Skill(skill, def.level)));
    }
    Ok(())
}

/// How far `grows` is, in thousandths: 1,000 is ripe.
#[must_use]
pub fn growth(grows: &Growing, now: Steps) -> u32 {
    let whole = grows.ripe.0.saturating_sub(grows.sown.0).max(1);
    let so_far = now.0.saturating_sub(grows.sown.0).min(whole);
    u32::try_from(mul_div(so_far, 1_000, whole)).unwrap_or(1_000)
}

/// How many times `grows` can be looked after now.
#[must_use]
pub fn care_due(content: &Content, grows: &Growing, now: Steps) -> u8 {
    let most = content.crops.get(grows.crop).care;
    let whole = grows.ripe.0.saturating_sub(grows.sown.0).max(1);
    let so_far = now.0.saturating_sub(grows.sown.0);
    let passed = mul_div(so_far, u64::from(most) + 1, whole);
    let passed = u8::try_from(passed).unwrap_or(u8::MAX).min(most);
    passed.saturating_sub(grows.cared)
}

/// What waits to be done on the farm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Due {
    /// Plots ripe, that there is room to harvest.
    pub ripe: u32,
    /// Times something can be looked after.
    pub care: u32,
    /// Plots to sow, that there is seed for.
    pub sow: u32,
    /// Plots ripe that the bank has no room for.
    pub no_room: u32,
    /// Plots to sow that there is no seed for.
    pub no_seed: u32,
}

impl Due {
    /// All that can be done: the jobs of a round, if none misses.
    #[must_use]
    pub const fn jobs(&self) -> u32 {
        self.ripe + self.care + self.sow
    }
}

/// What waits in the fields, or in the garden.
#[must_use]
pub fn due(content: &Content, world: &World, garden: bool) -> Due {
    let mut due = Due::default();
    for plot in plots(content, world).iter().filter(|p| p.garden == garden) {
        let care = plot
            .grows
            .map_or(0, |g| u32::from(care_due(content, &g, world.now)));
        due.care += care;
        // Ripe too, once it is looked after.
        match jobs::wants_past_care(content, world, plot) {
            Ok(Some(Do::Harvest)) => due.ripe += 1,
            Ok(Some(Do::Sow)) => due.sow += 1,
            Err(Refusal::BankFull) => due.no_room += 1,
            Err(Refusal::NoInputs(_)) => due.no_seed += 1,
            _ => {}
        }
    }
    due
}

/// The farm's work `action` starts a job and goes on `until` then: a plot it
/// passes by, for want of room or of seed, is told of once, until it can be
/// seen to again. A round that ends for want of room says so by itself.
pub(crate) fn pass_by(sim: &mut Sim, action: ActionId, until: Until, sink: &mut dyn Sink) {
    if !plans(&sim.content, action) {
        return;
    }
    let content = Arc::clone(&sim.content);
    let garden = in_garden(&content, action);
    let all = plots(&content, &sim.world);
    let mut changed: Vec<(usize, bool)> = Vec::new();
    for (at, plot) in all.iter().enumerate().filter(|(_, p)| p.garden == garden) {
        let crop = plot.grows.map(|g| g.crop).or(plot.plan);
        let plot_at = u8::try_from(at).unwrap_or(u8::MAX);
        let news = match (wants(&content, &sim.world, plot), crop) {
            (Err(Refusal::BankFull), _) if until == Until::Due => continue,
            (Err(Refusal::BankFull), Some(crop)) => Some(FarmEvent::NoRoom {
                plot: plot_at,
                crop,
            }),
            (Err(Refusal::NoInputs(_)), Some(crop)) => Some(FarmEvent::NoSeed {
                plot: plot_at,
                crop,
            }),
            _ => None,
        };
        if news.is_some() != plot.passed {
            changed.push((at, news.is_some()));
        }
        if let Some(news) = news.filter(|_| !plot.passed) {
            sink.push(Event::Farm(news));
        }
    }
    if !changed.is_empty() {
        let all = open(&content, &mut sim.world);
        for (at, passed) in changed {
            all[at].passed = passed;
        }
    }
}

/// The work a round starts with: the fields' if something is due there, else
/// the garden's; none when nothing is.
#[must_use]
pub fn round(sim: &Sim) -> Option<ActionId> {
    let (content, world) = (&*sim.content, &sim.world);
    let garden = [false, true];
    let garden = garden
        .into_iter()
        .find(|&garden| next(content, world, garden).is_some());
    work_of(content, garden?)
}

/// The other work of the farm, if something is due there: where a round goes
/// on when it is done with `action`.
pub(crate) fn turn(sim: &Sim, action: ActionId) -> Option<ActionId> {
    let content = &*sim.content;
    if !plans(content, action) {
        return None;
    }
    let other = !in_garden(content, action);
    next(content, &sim.world, other)?;
    work_of(content, other)
}

/// How many plots of a kind there are, and what the next one asks for.
#[must_use]
pub fn more<'a>(content: &'a Content, world: &World, garden: bool) -> (usize, Option<&'a More>) {
    let plots = plots(content, world);
    let have = plots.iter().filter(|p| p.garden == garden).count();
    let ground = content.tuning.farm.ground(garden);
    let made = have.saturating_sub(usize::from(ground.start));
    (have, ground.more.get(made))
}

/// Puts `count` of `item` at quality `ql` back in the bank.
fn put_back(
    sim: &mut Sim,
    (item, count, ql): (ItemId, u32, Ql),
    sink: &mut dyn Sink,
) -> Result<(), Refusal> {
    let bank = &mut sim.world.bank;
    let key = StackKey {
        tier: bank.tier_of(item, ql),
        ..StackKey::common(item)
    };
    if !bank.has_room_for(&sim.content, key) {
        return Err(Refusal::BankFull);
    }
    let count = u64::from(count);
    let key = bank.put(item, Rarity::Common, count, ql);
    sink.push(Event::Got { key, count, ql });
    Ok(())
}

/// `FarmCmd::DigUp`.
fn dig_up(sim: &mut Sim, plot: u8, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let plots = open(&content, &mut sim.world);
    let at = usize::from(plot);
    let own = *plots.get(at).ok_or(Refusal::Unknown)?;
    let mut others = plots.iter().enumerate().filter(|(n, _)| *n != at);
    let shared = others.any(|(_, p)| rotation::shares(p, &own));
    let row = &mut plots[at];
    let Growing {
        crop,
        ql,
        picked,
        step,
        ..
    } = row
        .grows
        .take()
        .ok_or(Refusal::Rule(REFUSED_NOTHING_GROWS))?;
    if !row.rotates() && !row.auto {
        row.set_steps(&content, &[]);
    }
    if let Some(step) = step.filter(|_| shared) {
        row.stand_at(step);
    }
    if row.garden {
        sim.world.farm.nursery.push(Plant { crop, ql, picked });
    } else {
        let def = content.crops.get(crop);
        put_back(sim, (def.plant, def.seed, ql), sink)?;
    }
    sink.push(Event::Farm(FarmEvent::DugUp { plot, crop }));
    Ok(())
}

/// Why one more plot can't be made now, if it can't.
pub fn clearable(sim: &Sim, garden: bool) -> Result<&More, Refusal> {
    let (content, world) = (&*sim.content, &sim.world);
    let (_, more) = more(content, world, garden);
    let more = more.ok_or(Refusal::Rule(REFUSED_ALL_PLOTS))?;
    if let Some(skill) = skill_of(content, garden)
        && world.skill(skill) < more.level
    {
        return Err(Refusal::Locked(Req::Skill(skill, more.level)));
    }
    if world.coins < more.coins {
        return Err(Refusal::NotEnoughCoins { need: more.coins });
    }
    for input in &more.inputs {
        let by = (Taker::Plot, input);
        let asks = projects::asks(input);
        let stacks = projects::stacks(content, world, by, Pick::Worst, asks);
        if stacks.iter().map(|(_, _, n)| n).sum::<u64>() < asks {
            return Err(projects::lacking(content, world, by, Pick::Worst));
        }
    }
    Ok(more)
}

/// `FarmCmd::Clear`: pays for one more plot and makes it.
fn clear(sim: &mut Sim, garden: bool, sink: &mut dyn Sink) -> Result<(), Refusal> {
    let content = Arc::clone(&sim.content);
    let more = clearable(sim, garden)?.clone();
    let world = &mut sim.world;
    for input in &more.inputs {
        let mut left = projects::asks(input);
        let by = (Taker::Plot, input);
        for (key, band, held) in projects::stacks(&content, world, by, Pick::Worst, left) {
            let count = held.min(left);
            if count > 0 {
                world.bank.take_as(key, count, band);
                sink.push(Event::Used { key, count });
                left -= count;
            }
        }
    }
    world.coins = Coins(world.coins.0.saturating_sub(more.coins.0));
    if more.coins.0 > 0 {
        let price = i64::try_from(more.coins.0).unwrap_or(i64::MAX);
        sink.push(Event::Coins { delta: -price });
    }
    let mut plot = Plot {
        garden,
        soil: content.tuning.farm.soil,
        ..Plot::default()
    };
    if !garden {
        let fields = plots(&content, world);
        if !rotation::join_all(&content, &mut plot, &fields, world.now) {
            let (n, _) = self::more(&content, world, garden);
            plot.plan_itself(&content, world, n);
        }
    }
    open(&content, world).push(plot);
    sink.push(Event::Farm(FarmEvent::Cleared { garden }));
    Ok(())
}

/// Applies `cmd`.
pub(crate) fn apply(sim: &mut Sim, cmd: &FarmCmd, sink: &mut dyn Sink) -> Result<(), Refusal> {
    match *cmd {
        FarmCmd::Plan { plot, crop } => {
            if let Some(crop) = crop {
                grown(&sim.content, &sim.world, crop)?;
            }
            rotation::set(sim, plot, (crop.as_slice(), false), sink)
        }
        FarmCmd::PlanAll { crop } => {
            grown(&sim.content, &sim.world, crop)?;
            let garden = sim.content.crops.get(crop).garden;
            let plots = plots(&sim.content, &sim.world).into_owned();
            let can = (0u8..).zip(&plots);
            let can = can.filter(|(_, p)| p.garden == garden && !(garden && p.grows.is_some()));
            let can: Vec<u8> = can.map(|(at, _)| at).collect();
            if can.is_empty() {
                return Err(Refusal::Rule(REFUSED_PLANTED));
            }
            can.into_iter()
                .try_for_each(|plot| rotation::set(sim, plot, (&[crop], false), sink))
        }
        FarmCmd::Step { plot, step, crop } => {
            if let Some(crop) = crop {
                grown(&sim.content, &sim.world, crop)?;
            }
            rotation::set_step(sim, (plot, step), crop, sink)
        }
        FarmCmd::Auto { plot } => {
            let all = plots(&sim.content, &sim.world);
            let own = all.get(usize::from(plot)).ok_or(Refusal::Unknown)?;
            let n = all[..usize::from(plot)].iter().filter(|p| !p.garden);
            let steps = rotation::planned(&sim.content, &sim.world, own, n.count());
            rotation::set(sim, plot, (&steps, true), sink)
        }
        FarmCmd::RotateAll { plot } => {
            let all = plots(&sim.content, &sim.world).into_owned();
            let own = all.get(usize::from(plot)).ok_or(Refusal::Unknown)?;
            let steps = own.steps();
            let fields = (0u8..).zip(&all).filter(|(_, p)| p.garden == own.garden);
            let fields: Vec<u8> = fields.map(|(at, _)| at).filter(|&at| at != plot).collect();
            for at in fields {
                rotation::set(sim, at, (&steps, own.auto), sink)?;
                // By hand, they all go on from one step.
                let now = sim.world.now;
                let row = &mut sim.world.farm.plots[usize::from(at)];
                if own.rotates() && !own.auto {
                    row.stand_at(rotation::joins(row, own, now));
                    let first = own.grows.and_then(|g| Some((g.crop, g.step?)));
                    if let Some(grows) = &mut row.grows {
                        let same = first.filter(|(crop, _)| *crop == grows.crop);
                        grows.step = same.map(|(_, step)| step);
                    }
                }
            }
            Ok(())
        }
        FarmCmd::DigUp { plot } => dig_up(sim, plot, sink),
        FarmCmd::Clear { garden } => clear(sim, garden, sink),
        FarmCmd::Compost { on } => {
            sim.world.farm.compost = on;
            Ok(())
        }
    }
}

/// What a bot or a tool may ask of the farm now: the first crop it can grow in
/// each empty plot with no plan, a round if something is due, one more plot.
pub(crate) fn legal(sim: &Sim) -> Vec<Command> {
    let (content, world) = (&*sim.content, &sim.world);
    let open = work_of(content, false).is_some_and(|a| sim.unlocked(a));
    if !open {
        return Vec::new();
    }
    let plots = plots(content, world);
    let empty = (0u8..).zip(plots.iter());
    let empty = empty.filter(|(_, p)| p.grows.is_none() && p.plan.is_none());
    let mut legal: Vec<Command> = empty
        .filter_map(|(plot, p)| {
            let mut crops = content.crops.iter();
            let (crop, _) =
                crops.find(|&(id, c)| c.garden == p.garden && grown(content, world, id).is_ok())?;
            let crop = Some(crop);
            Some(Command::Farm(FarmCmd::Plan { plot, crop }))
        })
        .collect();
    if let Some(action) = round(sim)
        && work::startable(sim, action, None, Until::Due).is_ok()
    {
        legal.push(Command::Start {
            action,
            target: None,
            until: Until::Due,
        });
    }
    let more = [false, true]
        .into_iter()
        .filter(|&garden| clearable(sim, garden).is_ok());
    legal.extend(more.map(|garden| Command::Farm(FarmCmd::Clear { garden })));
    legal
}

/// This system's clocks in the time loop: what is not said to be ripe yet, and
/// the season.
pub(crate) const HOOKS: Hooks = Hooks {
    next_due,
    elapse: seasons::elapse,
    fire,
};

/// What grows and wasn't said to be ripe.
fn untold(world: &World) -> impl Iterator<Item = (usize, &Growing)> {
    let plots = world.farm.plots.iter().enumerate();
    let grows = plots.filter_map(|(at, p)| Some((at, p.grows.as_ref()?)));
    grows.filter(|(_, g)| !g.told)
}

fn next_due(sim: &Sim) -> u64 {
    let now = sim.world.now.0;
    let left = untold(&sim.world).map(|(_, g)| g.ripe.0.saturating_sub(now));
    left.min().unwrap_or(u64::MAX).min(seasons::next_due(sim))
}

/// The season that turned, or the first plot that is ripe; the loop asks again
/// for the next.
fn fire(sim: &mut Sim, sink: &mut dyn Sink) {
    if seasons::turn(sim, sink) {
        return;
    }
    let now = sim.world.now;
    let ripe = untold(&sim.world).find(|(_, g)| g.ripe <= now);
    let Some(at) = ripe.map(|(at, _)| at) else {
        return;
    };
    if let Some(grows) = &mut sim.world.farm.plots[at].grows {
        grows.told = true;
        let plot = u8::try_from(at).unwrap_or(u8::MAX);
        let crop = grows.crop;
        sink.push(Event::Farm(FarmEvent::Ripe { plot, crop }));
    }
}
