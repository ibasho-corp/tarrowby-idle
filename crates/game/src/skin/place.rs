//! The title's painted place (`files/skin/title.ron`): its layers, back to
//! front, the pictures of its fire and its smoke, and where its lights
//! are. The file and its sheet are the private files', written by their
//! script (`private/docs/look/title.py`); without them the title is drawn
//! on the shell's dark hide ([`super::glyph::title`]).

use serde::Deserialize;
use shuyi::assets::image::{ImageRect, ImageTable, Picture};
use shuyi::assets::parse_ron;
use shuyi::prelude::{Bundle, ContentError};

/// The title file's path in the game's files.
// check-text: not player text, a file's path
pub const TITLE_FILE: &str = "skin/title.ron";

/// A place on the sheet: x, y, width, height.
type Place = (u32, u32, u32, u32);

/// A picture as written: its place on the sheet, and where its top left
/// stands in the scene.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartDef {
    at: Place,
    to: (i32, i32),
}

/// The title file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleFile {
    sheet: String,
    size: (i32, i32),
    sky: PartDef,
    clouds: PartDef,
    land: PartDef,
    fire: Vec<PartDef>,
    smoke: Vec<PartDef>,
    lights: Vec<(i32, i32, i32)>,
}

/// A picture and where its top left stands in the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// The picture.
    pub picture: Picture,
    /// Its top left, in the scene's own pixels.
    pub to: (i32, i32),
}

/// The title's place, in its own pixels (two of the console's to one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitlePlace {
    /// How wide and tall the scene is.
    pub size: (i32, i32),
    /// The sky, which fills the scene.
    pub sky: Part,
    /// The clouds, as wide as the scene: they drift, and run on.
    pub clouds: Part,
    /// What stands before the clouds.
    pub land: Part,
    /// The fire's pictures, in order.
    pub fire: Vec<Part>,
    /// The smoke's, a loop.
    pub smoke: Vec<Part>,
    /// Each light: its middle and how far across it reaches.
    pub lights: Vec<(i32, i32, i32)>,
}

impl TitlePlace {
    /// The place of the title file `source` (shown as `file` in its
    /// errors), on a sheet of `images`. Every problem: a sheet the table
    /// lacks, a picture off it, no fire or no smoke.
    // check-text: not player text, a file's errors for its author
    pub fn parse(
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<TitlePlace, Vec<ContentError>> {
        let raw: TitleFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let found = images
            .id(&raw.sheet)
            .and_then(|image| Some((image, images.info(image)?)));
        let Some((image, sheet)) = found else {
            let why = format!("no picture {}", raw.sheet);
            return Err(vec![ContentError::new(file, why)]);
        };
        let mut errors = Vec::new();
        let mut on = |def: &PartDef| {
            let (x, y, w, h) = def.at;
            let fits = w > 0
                && h > 0
                && x.checked_add(w).is_some_and(|r| r <= sheet.width)
                && y.checked_add(h).is_some_and(|b| b <= sheet.height);
            if !fits {
                let why = format!("({x}, {y}, {w}, {h}) is off {}", raw.sheet);
                errors.push(ContentError::new(file, why));
            }
            let rect = ImageRect { x, y, w, h };
            Part {
                picture: Picture { image, rect },
                to: def.to,
            }
        };
        let place = TitlePlace {
            size: raw.size,
            sky: on(&raw.sky),
            clouds: on(&raw.clouds),
            land: on(&raw.land),
            fire: raw.fire.iter().map(&mut on).collect(),
            smoke: raw.smoke.iter().map(&mut on).collect(),
            lights: raw.lights,
        };
        if place.fire.is_empty() || place.smoke.is_empty() {
            errors.push(ContentError::new(file, "the fire or the smoke is empty"));
        }
        if errors.is_empty() {
            Ok(place)
        } else {
            Err(errors)
        }
    }

    /// The place of the game's title file ([`TITLE_FILE`]), or `None`
    /// without one.
    pub fn load(
        bundle: &Bundle,
        images: &ImageTable,
    ) -> Result<Option<TitlePlace>, Vec<ContentError>> {
        match bundle.file(TITLE_FILE) {
            Some(source) => {
                Self::parse(&bundle.display_path(TITLE_FILE), &source, images).map(Some)
            }
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::assets::image::ImageInfo;

    fn parse(clouds: &str, fire: &str) -> Result<TitlePlace, Vec<ContentError>> {
        let images = ImageTable::new([("t.png", ImageInfo::new(64, 64))].into());
        let part = "(at: (0, 0, 8, 8), to: (1, 2))";
        let source = format!(
            "(sheet: \"t.png\", size: (64, 36), sky: {part}, clouds: {clouds}, land: {part}, \
             fire: [{fire}], smoke: [{part}], lights: [(3, 4, 5)])"
        );
        TitlePlace::parse("title.ron", &source, &images)
    }

    #[test]
    fn a_title_file_reads_and_its_problems_are_named() {
        let part = "(at: (0, 0, 8, 8), to: (1, 2))";
        let place = parse(part, part).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!((place.sky.to, place.lights.len()), ((1, 2), 1));
        let errors = parse("(at: (60, 0, 8, 8), to: (0, 0))", "").err();
        let errors = errors.unwrap_or_else(|| panic!("no error"));
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    #[test]
    fn the_games_title_reads_where_it_has_one() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let place = TitlePlace::load(&data.bundle, &data.images);
        let place = place.unwrap_or_else(|e| panic!("{e:?}"));
        if let Some(place) = place {
            assert!(place.fire.len() > 1 && place.smoke.len() > 1);
        }
    }
}
