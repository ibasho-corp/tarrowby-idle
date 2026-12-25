//! Roads: from home to each place, laid stretch by stretch
//! (`crate::roads`, ticket 0227).

use serde::Deserialize;

use crate::content::cx::{Cx, Origin};
use crate::ids::ActionId;
use crate::mods::{Modifier, RawModifier, Target};

/// A grade of a road as content writes it:
/// `(lay: "lay_forest_sand", stretches: 5, load: 100)`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGrade {
    /// The `Build` action that lays it.
    pub lay: String,
    /// How many stretches it has.
    pub stretches: u8,
    /// What a load of quality 0 lays, in hundredths of a yard.
    pub load: u32,
}

/// A grade of a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradeDef {
    /// The action that lays it.
    pub lay: ActionId,
    /// How many stretches it has (1 or more).
    pub stretches: u8,
    /// What a load of quality 0 lays, in hundredths of a yard (1 or more).
    pub load: u32,
}

/// A road as a content file writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawRoad {
    /// Its id: the place it goes to is the text `road.<id>`.
    pub id: String,
    /// Its place among the roads (smaller first), the order they are laid
    /// in when one is done.
    pub sort: u16,
    /// The icon id of where it goes.
    pub icon: String,
    /// Where it ends on the map, in the map's own pixels.
    pub spot: (i32, i32),
    /// How long a stretch is, in yards.
    pub length: u32,
    /// What each stretch gives for good: `Speed` or `Prices`.
    pub gives: Vec<RawModifier>,
    /// Its grades, in the order they are laid.
    pub grades: Vec<RawGrade>,
}

/// A road, built and resolved to dense ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoadDef {
    /// Its id.
    pub id: String,
    /// Its place among the roads.
    pub sort: u16,
    /// The icon id of where it goes.
    pub icon: String,
    /// Where it ends on the map.
    pub spot: (i32, i32),
    /// How long a stretch is, in hundredths of a yard (1 or more).
    pub length: u32,
    /// What each stretch gives.
    pub gives: Vec<Modifier>,
    /// Its grades, in the order they are laid.
    pub grades: Vec<GradeDef>,
}

impl RoadDef {
    /// How many stretches all its grades have.
    #[must_use]
    pub fn stretches(&self) -> u8 {
        let all = self.grades.iter().map(|g| g.stretches);
        all.fold(0, u8::saturating_add)
    }

    /// The grade being laid after `done` stretches, and how many of its own
    /// are done; `None` on a road laid to the end.
    #[must_use]
    pub fn at(&self, done: u8) -> Option<(usize, u8)> {
        let mut left = done;
        for (n, grade) in self.grades.iter().enumerate() {
            if left < grade.stretches {
                return Some((n, left));
            }
            left -= grade.stretches;
        }
        None
    }
}

/// Builds `raw`: it has a length, grades that lay something, and gives only
/// what is read ([`Target::Speed`], [`Target::Prices`]).
pub fn resolve(raw: &RawRoad, at: &Origin, cx: &mut Cx) -> RoadDef {
    let empty = |g: &RawGrade| g.stretches == 0 || g.load == 0;
    if raw.length == 0 || raw.grades.is_empty() || raw.grades.iter().any(empty) {
        cx.error(
            at,
            Some("grades"),
            format!(
                "road `{}` needs a `length`, and grades with `stretches` and a `load`",
                raw.id
            ),
        );
    }
    let gives = cx.mods(at, &raw.gives);
    let read = |m: &Modifier| matches!(m.target, Target::Speed(_) | Target::Prices);
    if gives.is_empty() || !gives.iter().all(read) {
        cx.error(
            at,
            Some("gives"),
            format!(
                "road `{}` gives `Speed` or `Prices`, no other bonus",
                raw.id
            ),
        );
    }
    RoadDef {
        id: raw.id.clone(),
        sort: raw.sort,
        icon: raw.icon.clone(),
        spot: raw.spot,
        length: raw.length.saturating_mul(100).max(1),
        gives,
        grades: raw
            .grades
            .iter()
            .map(|g| GradeDef {
                lay: cx.action(at, &g.lay),
                stretches: g.stretches,
                load: g.load.max(1),
            })
            .collect(),
    }
}
