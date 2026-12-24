//! The farm, saved (`docs/architecture.md` §12): every crop by its string id.
//! What grows of a crop this content doesn't know is kept as an orphan, and
//! grows on where it was once the crop is known again.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::ids::CropId;
use crate::save::dto::{Loader, SavePart};
use crate::state::is_default;
use crate::units::{Ql, Steps};

use super::{Farm, Growing, Plant, Plot, first_plots};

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
    /// The seed kept back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<PlantDto>,
    /// What grows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<PlantDto>,
    /// When it was sown, in steps of simulated time.
    #[serde(skip_serializing_if = "is_default")]
    pub sown: u64,
    /// When it is ripe.
    #[serde(skip_serializing_if = "is_default")]
    pub ripe: u64,
    /// How many times it was looked after.
    #[serde(skip_serializing_if = "is_default")]
    pub cared: u8,
    /// Whether it was said to be ripe.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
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
        let plots = self.plots.iter().map(|p| PlotDto {
            garden: p.garden,
            soil: p.soil.0,
            plan: p.plan.map(name),
            stock: p.stock.map(|(crop, ql)| plant(crop, ql, 0)),
            crop: p.grows.map(|g| plant(g.crop, g.ql, g.picked)),
            sown: p.grows.map_or(0, |g| g.sown.0),
            ripe: p.grows.map_or(0, |g| g.ripe.0),
            cared: p.grows.map_or(0, |g| g.cared),
            told: p.grows.is_some_and(|g| g.told),
            last: p.last.map(name),
            passed: p.passed,
        });
        let nursery = self.nursery.iter();
        FarmDto {
            plots: plots.collect(),
            nursery: nursery.map(|p| plant(p.crop, p.ql, p.picked)).collect(),
            compost: self.compost,
        }
    }

    fn from_dto(dto: FarmDto, load: &mut Loader<'_>) -> Farm {
        let mut farm = Farm {
            compost: dto.compost,
            ..Farm::default()
        };
        let good = |ql: u32| Ql(ql).min(Ql::MAX);
        for (at, row) in dto.plots.into_iter().enumerate() {
            let crop = row.crop.as_ref().map(|c| load.crop(&c.crop));
            let stock = row.stock.as_ref().map(|c| load.crop(&c.crop));
            let empty = Plot {
                garden: row.garden,
                soil: good(row.soil),
                plan: row.plan.as_ref().and_then(|c| load.crop(c)),
                last: row.last.as_ref().and_then(|c| load.crop(c)),
                passed: row.passed,
                ..Plot::default()
            };
            if crop == Some(None) || stock == Some(None) {
                load.orphan(format!("plot:{at}"), &row);
                farm.plots.push(empty);
                continue;
            }
            let grows = crop.flatten().zip(row.crop.as_ref());
            farm.plots.push(Plot {
                stock: stock
                    .flatten()
                    .zip(row.stock.as_ref())
                    .map(|(crop, s)| (crop, good(s.ql))),
                grows: grows.map(|(crop, g)| Growing {
                    crop,
                    sown: Steps(row.sown),
                    ripe: Steps(row.ripe.max(row.sown.saturating_add(1))),
                    cared: row.cared,
                    ql: good(g.ql),
                    picked: g.picked,
                    told: row.told,
                }),
                ..empty
            });
        }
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
