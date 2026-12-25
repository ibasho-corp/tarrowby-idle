//! The farm's year (ticket 0352): four seasons of the same length, one after
//! the other, and which crops are in season.
//!
//! **The date is the game's own.** It moves with the time the world is played,
//! live or away, and by the time away past the cap, which nothing else counts
//! ([`skip`]); so it keeps up with the real days without a clock in here. A new
//! game and a save from before it start on the first day of spring. A computer's
//! clock set forward only moves the date: what grows, the soil and the skill go
//! by the time played alone.
//!
//! What is sown keeps the pace of the day it was sown on ([`super::Growing`]):
//! a season that turns changes nothing that grows.

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::event::{Event, Sink};
use crate::ids::CropId;
use crate::sim::Sim;
use crate::state::World;
use crate::units::Steps;

use super::FarmEvent;

/// A quarter of the year.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[expect(missing_docs, reason = "the four seasons")]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Fall,
    Winter,
}

impl Season {
    /// The year, from its first season.
    pub const ALL: [Season; 4] = [Self::Spring, Self::Summer, Self::Fall, Self::Winter];

    /// Its name in text keys and pictures.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Spring => "spring",
            Self::Summer => "summer",
            Self::Fall => "fall",
            Self::Winter => "winter",
        }
    }
}

/// How far the year is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Year {
    /// The time since the first day of the first spring.
    pub date: Steps,
    /// How many seasons that turned were told of.
    pub turns: u32,
}

impl Year {
    /// How many seasons turned by now, if one lasts `season` steps.
    fn turned(self, season: Steps) -> u32 {
        let turned = self.date.0.checked_div(season.0).unwrap_or(0);
        u32::try_from(turned).unwrap_or(u32::MAX)
    }
}

/// The season it is.
#[must_use]
pub fn season(content: &Content, world: &World) -> Season {
    let turned = world.farm.year.turned(content.tuning.farm.season);
    Season::ALL[usize::try_from(turned % 4).unwrap_or(0)]
}

/// How long the season goes on; for ever on content without any.
#[must_use]
pub fn season_left(content: &Content, world: &World) -> Steps {
    let (season, date) = (content.tuning.farm.season.0, world.farm.year.date.0);
    let gone = date.checked_rem(season);
    Steps(gone.map_or(u64::MAX, |gone| season - gone))
}

/// Whether `crop` is in season now.
#[must_use]
pub fn in_season(content: &Content, world: &World, crop: CropId) -> bool {
    content
        .crops
        .get(crop)
        .seasons
        .contains(&season(content, world))
}

/// Steps until the season turns; 0 when one that turned was not told of yet.
pub(super) fn next_due(sim: &Sim) -> u64 {
    let season = sim.content.tuning.farm.season;
    let year = sim.world.farm.year;
    if year.turned(season) == year.turns {
        season_left(&sim.content, &sim.world).0
    } else {
        0
    }
}

/// Moves the date by `n` steps.
pub(super) fn elapse(sim: &mut Sim, n: u64) {
    if sim.content.tuning.farm.season.0 > 0 {
        let date = &mut sim.world.farm.year.date;
        *date = Steps(date.0.saturating_add(n));
    }
}

/// Tells of the season that turned; `false` when none did.
pub(super) fn turn(sim: &mut Sim, sink: &mut dyn Sink) -> bool {
    let turned = sim.world.farm.year.turned(sim.content.tuning.farm.season);
    if turned == sim.world.farm.year.turns {
        return false;
    }
    sim.world.farm.year.turns = turned;
    super::rotation::turn(&sim.content, &mut sim.world);
    let season = season(&sim.content, &sim.world);
    sink.push(Event::Farm(FarmEvent::Season { season }));
    true
}

/// The time away past the cap, `beyond`: only the date moves.
pub(crate) fn skip(sim: &mut Sim, beyond: Steps, sink: &mut dyn Sink) {
    elapse(sim, beyond.0);
    turn(sim, sink);
}
