//! The painted land of the Roads tab (`files/skin/roads.ron`): the land
//! itself, and each road's stretches in each grade, cut out to lie on it.
//! The file and its sheet are the private files', written by their script
//! (`private/docs/look/roads_map.py`); without them the map is flat shapes
//! ([`super::glyph::roads`]).

use std::collections::BTreeMap;

use serde::Deserialize;
use shuyi::assets::image::{ImageRect, ImageTable, Picture};
use shuyi::assets::parse_ron;
use shuyi::prelude::{Bundle, ContentError};

use super::place::Part;

/// The map file's path in the game's files.
// check-text: not player text, a file's path
pub const ROADS_FILE: &str = "skin/roads.ron";

/// A place on the sheet: x, y, width, height.
type Place = (u32, u32, u32, u32);

/// A stretch as written: its place on the sheet, and where its top left lies
/// on the land.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceDef {
    at: Place,
    to: (i32, i32),
}

/// The map file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoadsFile {
    sheet: String,
    land: Place,
    home: (i32, i32),
    /// By road id, by grade, by stretch from home.
    roads: BTreeMap<String, Vec<Vec<PieceDef>>>,
}

/// The land and what is laid on it, in its own pixels (two of the console's
/// to one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadMap {
    /// The land.
    pub land: Picture,
    /// Where home stands on it.
    pub home: (i32, i32),
    /// Each road's stretches from home, by its id and by grade.
    roads: BTreeMap<String, Vec<Vec<Part>>>,
}

impl RoadMap {
    /// The map of the file `source` (shown as `file` in its errors), on a
    /// sheet of `images`. Every problem: a sheet the table lacks, a picture
    /// off it.
    // check-text: not player text, a file's errors for its author
    pub fn parse(
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<RoadMap, Vec<ContentError>> {
        let raw: RoadsFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let found = images
            .id(&raw.sheet)
            .and_then(|image| Some((image, images.info(image)?)));
        let Some((image, sheet)) = found else {
            let why = format!("no picture {}", raw.sheet);
            return Err(vec![ContentError::new(file, why)]);
        };
        let mut errors = Vec::new();
        let mut on = |(x, y, w, h): Place| {
            let fits = w > 0
                && h > 0
                && x.checked_add(w).is_some_and(|r| r <= sheet.width)
                && y.checked_add(h).is_some_and(|b| b <= sheet.height);
            if !fits {
                let why = format!("({x}, {y}, {w}, {h}) is off {}", raw.sheet);
                errors.push(ContentError::new(file, why));
            }
            Picture {
                image,
                rect: ImageRect { x, y, w, h },
            }
        };
        let land = on(raw.land);
        let mut part = |def: &PieceDef| Part {
            picture: on(def.at),
            to: def.to,
        };
        let grades = |all: &Vec<Vec<PieceDef>>, part: &mut dyn FnMut(&PieceDef) -> Part| {
            let grade = |g: &Vec<PieceDef>, part: &mut dyn FnMut(&PieceDef) -> Part| {
                g.iter().map(&mut *part).collect::<Vec<Part>>()
            };
            all.iter().map(|g| grade(g, part)).collect::<Vec<_>>()
        };
        let roads = raw.roads.iter();
        let roads = roads
            .map(|(id, all)| (id.clone(), grades(all, &mut part)))
            .collect();
        let map = RoadMap {
            land,
            home: raw.home,
            roads,
        };
        if errors.is_empty() {
            Ok(map)
        } else {
            Err(errors)
        }
    }

    /// The map of the game's file ([`ROADS_FILE`]), or `None` without one.
    pub fn load(
        bundle: &Bundle,
        images: &ImageTable,
    ) -> Result<Option<RoadMap>, Vec<ContentError>> {
        match bundle.file(ROADS_FILE) {
            Some(source) => {
                Self::parse(&bundle.display_path(ROADS_FILE), &source, images).map(Some)
            }
            None => Ok(None),
        }
    }

    /// Stretch `n` from home of `road` in grade `grade`, if it is drawn.
    pub fn stretch(&self, road: &str, grade: usize, n: usize) -> Option<Part> {
        self.roads.get(road)?.get(grade)?.get(n).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::assets::image::ImageInfo;

    fn parse(land: &str) -> Result<RoadMap, Vec<ContentError>> {
        let images = ImageTable::new([("r.png", ImageInfo::new(64, 64))].into());
        let source = format!(
            "(sheet: \"r.png\", land: {land}, home: (3, 4), roads: {{ \
             \"wood\": [[(at: (0, 0, 8, 8), to: (1, 2)), (at: (8, 0, 8, 8), to: (5, 2))]] }})"
        );
        RoadMap::parse("roads.ron", &source, &images)
    }

    #[test]
    fn a_map_file_reads_and_its_problems_are_named() {
        let map = parse("(0, 0, 64, 32)").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(map.stretch("wood", 0, 1).map(|p| p.to), Some((5, 2)));
        assert_eq!(map.stretch("wood", 1, 0), None);
        assert_eq!(map.stretch("mine", 0, 0), None);
        let errors = parse("(0, 40, 64, 32)").err().unwrap_or_default();
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn the_games_map_has_every_stretch_of_its_roads() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let map = RoadMap::load(&data.bundle, &data.images);
        let Some(map) = map.unwrap_or_else(|e| panic!("{e:?}")) else {
            return;
        };
        for (_, road) in data.own.roads.iter() {
            for (g, grade) in road.grades.iter().enumerate() {
                for n in 0..usize::from(grade.stretches) {
                    let drawn = map.stretch(&road.id, g, n).is_some();
                    assert!(drawn, "{} {g} {n} is not drawn", road.id);
                }
            }
        }
    }
}
