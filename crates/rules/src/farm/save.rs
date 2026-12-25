//! The farm, saved (`docs/architecture.md` §12): every crop by its string id.
//! What grows of a crop this content doesn't know is kept as an orphan, and
//! grows on where it was once the crop is known again.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::ids::CropId;
use crate::save::dto::{Loader, SavePart};
use crate::state::is_default;
use crate::units::{Ql, Steps};

use super::{Farm, Growing, Plant, Plot, STEPS, Year, first_plots, rotation};

/// A plant, or seed, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlantDto {
    /// The crop id.
    pub crop: String,
    /// Its quality, in ten-thousandths.
    pub ql: u32,
    /// How many times it was picked.
    #[serde(skip_serializing_if = "is_default")]
    pub picked: u16,
}

/// A plot, saved.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one thing about the plot, left out of the save when it isn't so"
)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotDto {
    /// Whether it is a garden bed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub garden: bool,
    /// Its soil, in ten-thousandths.
    pub soil: u32,
    /// The crop id sown next.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// The crop ids of its rotation, in turn.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub row: Vec<String>,
    /// The step of it that is sown next.
    #[serde(skip_serializing_if = "is_default")]
    pub turn: u8,
    /// Whether it is planned for the player.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    /// The seed kept back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<PlantDto>,
    /// What more of it a rotation keeps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stocks: Vec<PlantDto>,
    /// What grows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<PlantDto>,
    /// When it was sown, in steps of simulated time.
    #[serde(skip_serializing_if = "is_default")]
    pub sown: u64,
    /// When it is ripe.
    #[serde(skip_serializing_if = "is_default")]
    pub ripe: u64,
    /// Whether it was sown out of season.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// How many times it was looked after.
    #[serde(skip_serializing_if = "is_default")]
    pub cared: u8,
    /// Whether it was said to be ripe.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// The step of its rotation what grows was sown for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u8>,
    /// The crop id last harvested here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// Whether it was said that the work passes it by.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub passed: bool,
}

/// The farm, saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FarmDto {
    /// The plots, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plots: Vec<PlotDto>,
    /// The plants dug up.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nursery: Vec<PlantDto>,
    /// Whether work on the soil uses compost.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub compost: bool,
    /// The time since the first day of the first spring; a save from before
    /// there were seasons starts there.
    #[serde(skip_serializing_if = "is_default")]
    pub date: u64,
    /// How many seasons that turned were told of.
    #[serde(skip_serializing_if = "is_default")]
    pub turns: u32,
}

impl SavePart for Farm {
    type Dto = FarmDto;

    fn to_dto(&self, content: &Content) -> FarmDto {
        let name = |crop: CropId| content.crops.names.name(crop).to_owned();
        let plant = |crop, ql: Ql, picked| PlantDto {
            crop: name(crop),
            ql: ql.0,
            picked,
        };
        let stocks = |p: &Plot| -> Vec<PlantDto> {
            let kept = p.stock.iter().flatten();
            kept.map(|&(crop, ql)| plant(crop, ql, 0)).collect()
        };
        let plots = self.plots.iter().map(|p| PlotDto {
            garden: p.garden,
            soil: p.soil.0,
            plan: p.plan.map(name),
            row: p.row.iter().flatten().map(|&crop| name(crop)).collect(),
            turn: p.turn,
            auto: p.auto,
            stock: stocks(p).into_iter().next(),
            stocks: stocks(p).into_iter().skip(1).collect(),
            crop: p.grows.map(|g| plant(g.crop, g.ql, g.picked)),
            sown: p.grows.map_or(0, |g| g.sown.0),
            ripe: p.grows.map_or(0, |g| g.ripe.0),
            off: p.grows.is_some_and(|g| g.off),
            cared: p.grows.map_or(0, |g| g.cared),
            told: p.grows.is_some_and(|g| g.told),
            step: p.grows.and_then(|g| g.step),
            last: p.last.map(name),
            passed: p.passed,
        });
        let nursery = self.nursery.iter();
        FarmDto {
            plots: plots.collect(),
            nursery: nursery.map(|p| plant(p.crop, p.ql, p.picked)).collect(),
            compost: self.compost,
            date: self.year.date.0,
            turns: self.year.turns,
        }
    }

    fn from_dto(dto: FarmDto, load: &mut Loader<'_>) -> Farm {
        let mut farm = Farm {
            compost: dto.compost,
            year: Year {
                date: Steps(dto.date),
                turns: dto.turns,
            },
            ..Farm::default()
        };
        let good = |ql: u32| Ql(ql).min(Ql::MAX);
        for (at, row) in dto.plots.into_iter().enumerate() {
            let crop = row.crop.as_ref().map(|c| load.crop(&c.crop));
            let kept = row.stock.iter().chain(&row.stocks).take(STEPS);
            let kept: Vec<_> = kept.map(|c| (load.crop(&c.crop), good(c.ql))).collect();
            let mut empty = Plot {
                garden: row.garden,
                soil: good(row.soil),
                plan: row.plan.as_ref().and_then(|c| load.crop(c)),
                turn: row.turn,
                auto: row.auto,
                last: row.last.as_ref().and_then(|c| load.crop(c)),
                passed: row.passed,
                ..Plot::default()
            };
            // A rotation goes on without a step this content doesn't know.
            let steps = row.row.iter().filter_map(|c| load.crop(c)).take(STEPS);
            let steps: Vec<CropId> = steps.collect();
            if steps.len() > 1 {
                let at = usize::from(row.turn);
                let known = steps.get(at).copied() == empty.plan;
                let at = if known { at } else { 0 };
                empty.turn = u8::try_from(at).unwrap_or(0);
                empty.plan = Some(steps[at]);
                for (step, crop) in empty.row.iter_mut().zip(steps) {
                    *step = Some(crop);
                }
            } else {
                empty.turn = 0;
                empty.plan = empty.plan.or(steps.first().copied());
            }
            if crop == Some(None) || kept.iter().any(|(crop, _)| crop.is_none()) {
                load.orphan(format!("plot:{at}"), &row);
                farm.plots.push(empty);
                continue;
            }
            let grows = crop.flatten().zip(row.crop.as_ref());
            for (slot, (crop, ql)) in empty.stock.iter_mut().zip(kept) {
                *slot = crop.map(|crop| (crop, ql));
            }
            farm.plots.push(Plot {
                grows: grows.map(|(crop, g)| Growing {
                    crop,
                    sown: Steps(row.sown),
                    ripe: Steps(row.ripe.max(row.sown.saturating_add(1))),
                    off: row.off,
                    cared: row.cared,
                    ql: good(g.ql),
                    picked: g.picked,
                    told: row.told,
                    // A step this content cut out is none.
                    step: row.step.filter(|&s| {
                        let steps = empty.row.iter().flatten().count();
                        usize::from(s) < steps
                    }),
                }),
                ..empty
            });
        }
        rotation::rejoin(&mut farm.plots);
        // This content may start with more than the save had.
        if !farm.plots.is_empty() {
            for garden in [false, true] {
                let start = first_plots(load.content);
                let start: Vec<Plot> = start.into_iter().filter(|p| p.garden == garden).collect();
                let have = farm.plots.iter().filter(|p| p.garden == garden).count();
                farm.plots.extend(start.into_iter().skip(have));
            }
        }
        for (at, row) in dto.nursery.into_iter().enumerate() {
            match load.crop(&row.crop) {
                Some(crop) => farm.nursery.push(Plant {
                    crop,
                    ql: good(row.ql),
                    picked: row.picked,
                }),
                None => load.orphan(format!("nursery:{at}:{}", row.crop), &row),
            }
        }
        farm
    }
}

/// Places the orphan `kind` `id` of an earlier load back in `dto`: a plot's
/// row where nothing was sown since. `false` when it can't.
pub(crate) fn adopt(dto: &mut FarmDto, kind: &str, id: &str, text: &str) -> bool {
    if kind == "nursery" {
        return ron::from_str(text).is_ok_and(|row| {
            dto.nursery.push(row);
            true
        });
    }
    let at = id.parse::<usize>().ok();
    let plot = at.and_then(|at| dto.plots.get_mut(at));
    let row = ron::from_str::<PlotDto>(text).ok();
    plot.zip(row).is_some_and(|(plot, row)| {
        let free = plot.crop.is_none() && plot.stock.is_none() && plot.garden == row.garden;
        if free {
            let soil = plot.soil.max(row.soil);
            *plot = PlotDto { soil, ..row };
        }
        free
    })
}
