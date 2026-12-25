//! The pets' pictures (`files/skin/pets.ron`): each pet by its skill's id
//! in four poses and its face, and where it stands in a page's head. The
//! file and its sheet are the private files', written by their script
//! (`private/docs/look/pets.py`); a pet without a picture is the mark of
//! the pets ([`PAW`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use shuyi::assets::image::{ImageTable, Picture};
use shuyi::assets::parse_ron;
use shuyi::prelude::{Bundle, ContentError};

use super::art::{Place, cut};

/// The pets' file's path in the game's files.
// check-text: not player text, a file's path
pub const PETS_FILE: &str = "skin/pets.ron";
/// The icon that stands for any pet: the mark of the pets.
// check-text: not player text, an icon's id
pub const PAW: &str = "pet";
/// The icon of the page that shows them, the same mark.
// check-text: not player text, an icon's id
const PAGE: &str = "page.collection";

/// The icon of the pet of skill `skill`: its face.
// check-text: not player text, an icon's id
pub fn face_of(skill: &str) -> String {
    format!("{PAW}.{skill}")
}

/// Whether `id` is a pet's icon.
pub fn is_face(id: &str) -> bool {
    let rest = id.strip_prefix(PAW);
    rest.is_some_and(|rest| rest.starts_with('.'))
}

/// How a pet holds itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pose {
    /// Still.
    #[default]
    Rest,
    /// Breathing in; a flyer's wings up.
    Breath,
    /// Its eyes shut.
    Blink,
    /// Looking aside.
    Look,
}

impl Pose {
    /// Every pose.
    pub const ALL: [Pose; 4] = [Pose::Rest, Pose::Breath, Pose::Blink, Pose::Look];

    /// Its name in the file.
    // check-text: not player text, the file's names
    pub const fn name(self) -> &'static str {
        match self {
            Pose::Rest => "rest",
            Pose::Breath => "breath",
            Pose::Blink => "blink",
            Pose::Look => "look",
        }
    }

    /// The pose at `now`, in ticks: asleep unless `awake`. Awake it
    /// breathes, or beats its wings if it `flies`, blinks and now and then
    /// looks aside; the lengths share no factor, so it never repeats itself
    /// while anybody looks.
    pub const fn at(now: u64, awake: bool, flies: bool) -> Pose {
        let (beat, up) = if flies { (22, 11) } else { (96, 44) };
        if !awake || now % 233 < 8 {
            Pose::Blink
        } else if now % 611 < 40 && !flies {
            Pose::Look
        } else if now % beat < up {
            Pose::Breath
        } else {
            Pose::Rest
        }
    }
}

/// The file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PetsFile {
    sheet: String,
    /// By name: `mining.rest`, `mining.face`, `paw`.
    pictures: BTreeMap<String, Place>,
    /// The skills whose pet beats its wings.
    flies: BTreeSet<String>,
    /// By page: how far from its head's left the pet stands.
    spots: BTreeMap<String, i32>,
}

/// The pets' pictures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PetArt {
    pictures: BTreeMap<String, Picture>,
    flies: BTreeSet<String>,
    spots: BTreeMap<String, i32>,
}

/// Where a pet stands in the head of a page the file doesn't name, from
/// its left: right of the lead skill's bar.
pub const SPOT: i32 = 520;

impl PetArt {
    /// The pictures of the file `source` (shown as `file` in its errors),
    /// on a sheet of `images`; every picture off it is a problem.
    // check-text: not player text, a file's errors for its author
    pub fn parse(
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<PetArt, Vec<ContentError>> {
        let raw: PetsFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut pictures = BTreeMap::new();
        let mut errors = Vec::new();
        for (name, place) in raw.pictures {
            match cut(images, &raw.sheet, place) {
                Some(picture) => {
                    pictures.insert(name, picture);
                }
                None => errors.push(ContentError::new(
                    file,
                    format!("\"{name}\": {place:?} is off {}", raw.sheet),
                )),
            }
        }
        if errors.is_empty() {
            Ok(PetArt {
                pictures,
                flies: raw.flies,
                spots: raw.spots,
            })
        } else {
            Err(errors)
        }
    }

    /// The pictures of the game's file ([`PETS_FILE`]); none without one.
    pub fn load(bundle: &Bundle, images: &ImageTable) -> Result<PetArt, Vec<ContentError>> {
        match bundle.file(PETS_FILE) {
            Some(source) => Self::parse(&bundle.display_path(PETS_FILE), &source, images),
            None => Ok(PetArt::default()),
        }
    }

    /// The pet of `skill` in `pose`.
    pub fn figure(&self, skill: &str, pose: Pose) -> Option<Picture> {
        // check-text: not player text, a picture's name
        let name = format!("{skill}.{}", pose.name());
        self.pictures.get(&name).copied()
    }

    /// Whether the pet of `skill` beats its wings.
    pub fn flies(&self, skill: &str) -> bool {
        self.flies.contains(skill)
    }

    /// The picture of icon `id`, if it is a pet's face or the pets' mark; a
    /// pet with no face has the mark.
    pub fn icon(&self, id: &str) -> Option<Picture> {
        let paw = || self.pictures.get("paw").copied();
        if id == PAGE || id == PAW {
            return paw();
        }
        let skill = id.strip_prefix(PAW)?.strip_prefix('.')?;
        // check-text: not player text, a picture's name
        let face = self.pictures.get(&format!("{skill}.face"));
        face.copied().or_else(paw)
    }

    /// How far from the left of page `page`'s head the pet stands.
    pub fn spot(&self, page: &str) -> i32 {
        self.spots.get(page).copied().unwrap_or(SPOT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::assets::image::ImageInfo;

    #[test]
    fn a_pet_sleeps_while_nothing_runs_and_moves_while_it_does() {
        for now in 0..2_000 {
            assert_eq!(Pose::at(now, false, false), Pose::Blink);
        }
        assert_eq!(Pose::at(0, true, false), Pose::Blink);
        assert_eq!(Pose::at(10, true, false), Pose::Look);
        assert_eq!(Pose::at(60, true, false), Pose::Rest);
        assert_eq!(Pose::at(100, true, false), Pose::Breath);
        assert_eq!(Pose::at(11, true, true), Pose::Rest);
        assert_eq!(Pose::at(22, true, true), Pose::Breath);
        let seen: BTreeSet<Pose> = (0..700).map(|now| Pose::at(now, true, false)).collect();
        assert_eq!(seen.len(), Pose::ALL.len());
    }

    #[test]
    fn a_pet_with_no_picture_is_the_mark() {
        let images = ImageTable::new([("p.png", ImageInfo::new(64, 32))].into());
        let read = |at: &str| {
            let source = format!(
                "(sheet: \"p.png\", pictures: {{\"mining.rest\": {at}, \"mining.face\": (32, 0, 16, 16), \
                 \"paw\": (48, 0, 16, 16)}}, flies: [\"mining\"], spots: {{\"bank\": 200}})"
            );
            PetArt::parse("pets.ron", &source, &images)
        };
        let art = read("(0, 0, 32, 32)").unwrap_or_else(|e| panic!("{e:?}"));
        assert!(art.figure("mining", Pose::Rest).is_some());
        assert_eq!(art.figure("mining", Pose::Look), None);
        let x = |id: &str| art.icon(id).map(|p| p.rect.x);
        assert_eq!(x(&face_of("mining")), Some(32));
        assert_eq!([x("pet.baking"), x("pet"), x(PAGE)], [Some(48); 3]);
        assert_eq!([x("petrol"), x("page.bank")], [None; 2]);
        assert_eq!((art.spot("bank"), art.spot("shop")), (200, SPOT));
        assert!(art.flies("mining") && !art.flies("bank"));
        assert_eq!(read("(40, 8, 32, 32)").err().map(|e| e.len()), Some(1));
    }
}
