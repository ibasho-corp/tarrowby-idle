//! The painted yard of the Homestead page (`files/skin/yard.ron`): the land
//! in each season, everything that can stand on it, and what moves there. The
//! file and its sheet are the private files', written by their script
//! (`private/docs/look/yard.py`); without them the page has its band and no
//! yard ([`super::glyph::yard`]).
//!
//! A thing is named by its project's or its item's id. `.busy` after it is how it
//! looks with something in it, `.front` what of it stands before what is in it,
//! `.mid` what parts it in two rows. A number after a thing at home is one more of
//! its spot.

use std::collections::BTreeMap;

use serde::Deserialize;
use shuyi::assets::image::{ImageTable, Picture};
use shuyi::assets::parse_ron;
use shuyi::prelude::{Bundle, ContentError};

use super::art::{Place, cut};

/// The yard file's path in the game's files.
// check-text: not player text, a file's path
pub const YARD_FILE: &str = "skin/yard.ron";

/// A thing as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThingDef {
    at: Place,
    to: (i32, i32),
    foot: i32,
    #[serde(default)]
    fire: Option<(String, i32, i32)>,
    #[serde(default)]
    smoke: Option<(i32, i32)>,
}

/// The yard file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct YardFile {
    sheet: String,
    size: (i32, i32),
    land: BTreeMap<String, Place>,
    things: BTreeMap<String, ThingDef>,
    moves: BTreeMap<String, Vec<Place>>,
}

/// A thing's picture and where it stands, in the yard's own pixels (two of the
/// console's to one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    /// The picture.
    pub picture: Picture,
    /// Its top left on the land.
    pub to: (i32, i32),
    /// How far down its foot is: what stands lower is before it.
    pub foot: i32,
    /// What burns in it, by the name of its picture, and the middle of its
    /// foot.
    pub fire: Option<(String, i32, i32)>,
    /// Where its smoke leaves it.
    pub smoke: Option<(i32, i32)>,
}

/// The yard's pictures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YardArt {
    /// How wide and tall the land is.
    pub size: (i32, i32),
    land: BTreeMap<String, Picture>,
    things: BTreeMap<String, Stand>,
    moves: BTreeMap<String, Vec<Picture>>,
}

impl YardArt {
    /// The yard of the file `source` (shown as `file` in its errors), on a
    /// sheet of `images`. Every problem: a picture off its sheet, no land.
    // check-text: not player text, a file's errors for its author
    pub fn parse(
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<YardArt, Vec<ContentError>> {
        let raw: YardFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        let mut on = |name: &str, place: Place| {
            let found = cut(images, &raw.sheet, place);
            if found.is_none() {
                let why = format!("\"{name}\": {place:?} is not on {}", raw.sheet);
                errors.push(ContentError::new(file, why));
            }
            found
        };
        let land = raw.land.iter();
        let land = land.filter_map(|(id, &at)| Some((id.clone(), on(id, at)?)));
        let land: BTreeMap<_, _> = land.collect();
        let things = raw.things.into_iter().filter_map(|(id, def)| {
            let stand = Stand {
                picture: on(&id, def.at)?,
                to: def.to,
                foot: def.foot,
                fire: def.fire,
                smoke: def.smoke,
            };
            Some((id, stand))
        });
        let things = things.collect();
        let moves = raw.moves.iter().map(|(id, all)| {
            let all = all.iter().filter_map(|&at| on(id, at)).collect();
            (id.clone(), all)
        });
        let moves = moves.collect();
        if land.is_empty() {
            errors.push(ContentError::new(file, "the yard has no land"));
        }
        if errors.is_empty() {
            Ok(YardArt {
                size: raw.size,
                land,
                things,
                moves,
            })
        } else {
            Err(errors)
        }
    }

    /// The yard of the game's file ([`YARD_FILE`]), or `None` without one.
    pub fn load(
        bundle: &Bundle,
        images: &ImageTable,
    ) -> Result<Option<YardArt>, Vec<ContentError>> {
        match bundle.file(YARD_FILE) {
            Some(source) => Self::parse(&bundle.display_path(YARD_FILE), &source, images).map(Some),
            None => Ok(None),
        }
    }

    /// The land in `season`, or in any it has.
    pub fn land(&self, season: &str) -> Option<Picture> {
        let own = self.land.get(season);
        own.or_else(|| self.land.values().next()).copied()
    }

    /// Thing `name`, if it is drawn.
    pub fn thing(&self, name: &str) -> Option<&Stand> {
        self.things.get(name)
    }

    /// The pictures of move `name`, in order; none if it isn't drawn.
    pub fn moves(&self, name: &str) -> &[Picture] {
        self.moves.get(name).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::assets::image::ImageInfo;

    fn parse(land: &str) -> Result<YardArt, Vec<ContentError>> {
        let images = ImageTable::new([("y.png", ImageInfo::new(64, 64))].into());
        let source = format!(
            "(sheet: \"y.png\", size: (64, 32), land: {{{land}}}, things: {{ \
             \"kiln\": (at: (0, 0, 8, 8), to: (1, 2), foot: 9, fire: Some((\"tiny\", 4, 8))) }}, \
             moves: {{\"dust\": [(0, 0, 4, 4), (4, 0, 4, 4)]}})"
        );
        YardArt::parse("yard.ron", &source, &images)
    }

    #[test]
    fn a_yard_file_reads_and_its_problems_are_named() {
        let yard = parse("\"fall\": (0, 0, 64, 32)").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(
            yard.thing("kiln").map(|t| (t.to, t.foot)),
            Some(((1, 2), 9))
        );
        assert_eq!(yard.thing("forge"), None);
        assert_eq!(yard.moves("dust").len(), 2);
        assert_eq!(yard.moves("rain"), []);
        assert_eq!(yard.land("winter"), yard.land("fall"));
        let off = parse("\"fall\": (0, 40, 64, 32)").err().unwrap_or_default();
        assert_eq!(off.len(), 2, "off its sheet, and so no land: {off:?}");
    }
}
