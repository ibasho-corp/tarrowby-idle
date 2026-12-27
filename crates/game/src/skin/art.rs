//! The look's own pictures (`files/skin/kit.ron`): the materials, the
//! frames and the marks [`super::kit::Kit`] draws with ([`Piece`]), and a
//! painted band for each page ([`Art::scene`]). The file and its two
//! sheets are the private files', written by their script
//! (`private/docs/look/kit.py`); a build without them has no [`Art`], and
//! the kit draws flat shapes in the palette's roles.

use std::collections::BTreeMap;

use serde::Deserialize;
use shuyi::assets::image::{ImageRect, ImageTable, Picture};
use shuyi::assets::parse_ron;
use shuyi::prelude::{Bundle, ContentError};

use super::pets::PetArt;
use super::place::TitlePlace;
use super::roadmap::RoadMap;
use super::yard::YardArt;

/// The kit file's path in the game's files.
// check-text: not player text, a file's path
pub const KIT_FILE: &str = "skin/kit.ron";
/// The cards' pictures' file, beside it.
// check-text: not player text, a file's path
pub const CARDS_FILE: &str = "skin/cards.ron";
/// The fighters' portraits' file, beside it.
// check-text: not player text, a file's path
pub const PORTRAITS_FILE: &str = "skin/portraits.ron";
/// The file that says which of two figures a creature is shown by.
// check-text: not player text, a file's path
pub const FIGURES_FILE: &str = "skin/figures.ron";
/// The file of what moves in them and on the workbench, beside it.
// check-text: not player text, a file's path
pub const PROPS_FILE: &str = "skin/props.ron";
/// The crops' pictures' file, beside it.
// check-text: not player text, a file's path
pub const CROPS_FILE: &str = "skin/crops.ron";
/// The ranch's animals' file, beside it.
// check-text: not player text, a file's path
pub const RANCH_FILE: &str = "skin/ranch.ron";
/// The scene of a page that has none of its own.
// check-text: not player text, a scene's id
pub const HOME: &str = "home";

/// Declares the pieces, each with its name in the kit file.
macro_rules! pieces {
    ($($(#[$doc:meta])* $piece:ident: $name:literal,)*) => {
        /// A piece of the kit's sheet.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Piece {
            $($(#[$doc])* $piece,)*
        }

        impl Piece {
            /// Every piece, in order.
            pub const ALL: [Piece; [$($name),*].len()] = [$(Piece::$piece),*];

            /// Its name in the kit file.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Piece::$piece => $name,)*
                }
            }
        }
    };
}

// check-text: not player text, the kit file's names
pieces! {
    /// Oak planks, tiled: the bench.
    Oak: "oak",
    /// Dark hide, tiled: the shell's strap.
    Hide: "hide",
    /// Leather, tiled: a patch.
    Leather: "leather",
    /// Vellum, tiled: what is being read.
    Vellum: "vellum",
    /// The edge of a sheet of vellum, a nine-slice.
    Paper: "paper",
    /// The copper ring a sheet of vellum hangs by.
    Eyelet: "eyelet",
    /// A patch's stitched edge, a nine-slice.
    Stitch: "patch",
    /// The edge of a running patch.
    StitchLit: "patch_lit",
    /// The edge of a locked patch.
    StitchDull: "patch_dull",
    /// A copper corner, top left.
    CopperTl: "copper_tl",
    /// Top right.
    CopperTr: "copper_tr",
    /// Bottom left.
    CopperBl: "copper_bl",
    /// Bottom right.
    CopperBr: "copper_br",
    /// A bright corner, top left.
    BrassTl: "brass_tl",
    /// Top right.
    BrassTr: "brass_tr",
    /// Bottom left.
    BrassBl: "brass_bl",
    /// Bottom right.
    BrassBr: "brass_br",
    /// The copper frame of a window or a drawer, a nine-slice.
    Molding: "molding",
    /// The riveted edge of the shell, tiled across.
    Rail: "rail",
    /// A quiet rule, tiled across.
    Divider: "divider",
    /// An item's recess, a nine-slice.
    Tray: "tray",
    /// A recess with nothing in it.
    TrayEmpty: "tray_empty",
    /// The recess picked.
    TrayLit: "tray_lit",
    /// A rare item's recess.
    TrayRare: "tray_rare",
    /// A masterwork's.
    TrayMasterwork: "tray_supreme",
    /// A fabled one's.
    TrayFabled: "tray_fantastic",
    /// The boards over a slot not bought yet.
    Shutter: "shutter",
    /// The strap of a chosen row or tab, a nine-slice.
    Tag: "tag",
    /// The strap of the others.
    TagOff: "tag_off",
    /// The main button's face, a nine-slice.
    Button: "btn",
    /// The same, held down.
    ButtonDown: "btn_down",
    /// The other buttons' face.
    Quiet: "btn_quiet",
    /// The same, held down.
    QuietDown: "btn_quiet_down",
    /// The face of a button that can't be pressed.
    Off: "btn_off",
    /// A bar's groove, a nine-slice.
    Trough: "trough",
    /// Quality's hallmark, below 20.
    Mark0: "mark0",
    /// From 20.
    Mark1: "mark1",
    /// From 40.
    Mark2: "mark2",
    /// From 60.
    Mark3: "mark3",
    /// From 80.
    Mark4: "mark4",
    /// From 95.
    Mark5: "mark5",
    /// A brass stud: a pip lit, what is new.
    Stud: "stud",
    /// The hole of a pip that isn't lit.
    Hole: "hole",
    /// A glint, for a find.
    Spark: "spark",
    /// An arrow up.
    Up: "up",
    /// An arrow up, with nothing there.
    UpOff: "up_off",
    /// An arrow down.
    Down: "down",
    /// An arrow down, with nothing there.
    DownOff: "down_off",
    /// The lamp, lit.
    LampOn: "lamp_on",
    /// The lamp, out.
    LampOff: "lamp_off",
    /// Round light, added to what is under it.
    Glow: "glow",
    /// Darkness that fades to the right, under words on a scene.
    Shade: "shade",
    /// White, for a wash of light.
    White: "white",
}

/// Quality's hallmarks, by band ([`super::ql_band`]).
pub const MARKS: [Piece; 6] = [
    Piece::Mark0,
    Piece::Mark1,
    Piece::Mark2,
    Piece::Mark3,
    Piece::Mark4,
    Piece::Mark5,
];

/// A place on a sheet: x, y, width, height.
pub(super) type Place = (u32, u32, u32, u32);

/// The kit file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KitFile {
    sheet: String,
    pieces: BTreeMap<String, Place>,
    scene_sheet: String,
    scenes: BTreeMap<String, Place>,
}

/// The cards' file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CardsFile {
    sheet: String,
    pictures: BTreeMap<String, Place>,
    #[serde(default)]
    marks: BTreeMap<String, Mark>,
}

/// Where the work goes on in a card's picture, in the picture's own pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    /// The spot a tool meets.
    pub at: (i32, i32),
    /// How wide what is worked on is, round it.
    pub wide: i32,
    /// The heads of the animals in it, no hand is ever over: left, top,
    /// width, height.
    pub heads: Vec<(i32, i32, i32, i32)>,
}

/// The figures' file as written: a creature with a bought figure beside our
/// own, and whether the bought one is shown.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FiguresFile {
    bought: BTreeMap<String, bool>,
}

/// The look's own pictures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pieces: Vec<Picture>,
    scenes: BTreeMap<String, Picture>,
    cards: BTreeMap<String, Picture>,
    marks: BTreeMap<String, Mark>,
    portraits: BTreeMap<String, Picture>,
    props: BTreeMap<String, Picture>,
    crops: BTreeMap<String, Picture>,
    animals: BTreeMap<String, Picture>,
    title: Option<TitlePlace>,
    roads: Option<RoadMap>,
    pets: PetArt,
    yard: Option<YardArt>,
}

/// `place` on `sheet` of `images`, if both are there.
pub(super) fn cut(images: &ImageTable, sheet: &str, (x, y, w, h): Place) -> Option<Picture> {
    let image = images.id(sheet)?;
    let size = images.info(image)?;
    let fits = w > 0
        && h > 0
        && x.checked_add(w).is_some_and(|r| r <= size.width)
        && y.checked_add(h).is_some_and(|b| b <= size.height);
    let rect = ImageRect { x, y, w, h };
    fits.then_some(Picture { image, rect })
}

impl Art {
    /// The pictures of the kit file `source` (shown as `file` in its
    /// errors), on sheets of `images`. Every problem: a sheet the table
    /// lacks, a piece missing or not one of [`Piece`]'s, a place off its
    /// sheet, no [`HOME`] scene.
    // check-text: not player text, a file's errors for its author
    pub fn parse(file: &str, source: &str, images: &ImageTable) -> Result<Art, Vec<ContentError>> {
        let raw: KitFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        let mut on = |sheet: &str, name: &str, (x, y, w, h): Place| {
            let image = images.id(sheet)?;
            let size = images.info(image)?;
            let fits = w > 0
                && h > 0
                && x.checked_add(w).is_some_and(|r| r <= size.width)
                && y.checked_add(h).is_some_and(|b| b <= size.height);
            if !fits {
                errors.push(ContentError::new(
                    file,
                    format!("\"{name}\": ({x}, {y}, {w}, {h}) is off {sheet}"),
                ));
            }
            let rect = ImageRect { x, y, w, h };
            Some(Picture { image, rect })
        };
        let mut pieces = Vec::new();
        let mut missing = Vec::new();
        for piece in Piece::ALL {
            let place = raw.pieces.get(piece.name()).copied();
            match place.and_then(|place| on(&raw.sheet, piece.name(), place)) {
                Some(picture) => pieces.push(picture),
                None => missing.push(piece.name()),
            }
        }
        let mut scenes = BTreeMap::new();
        for (id, &place) in &raw.scenes {
            if let Some(picture) = on(&raw.scene_sheet, id, place) {
                scenes.insert(id.clone(), picture);
            }
        }
        for sheet in [&raw.sheet, &raw.scene_sheet] {
            if images.id(sheet).is_none() {
                errors.push(ContentError::new(file, format!("no picture {sheet}")));
            }
        }
        if !missing.is_empty() {
            let names = missing.join(", ");
            errors.push(ContentError::new(file, format!("no piece {names}")));
        }
        let known = |name: &String| Piece::ALL.iter().any(|p| p.name() == name);
        for name in raw.pieces.keys().filter(|name| !known(name)) {
            let why = format!("\"{name}\" is no piece of the kit (skin::art::Piece)");
            errors.push(ContentError::new(file, why));
        }
        if !raw.scenes.contains_key(HOME) {
            let why = format!("no \"{HOME}\" scene, for the pages without one");
            errors.push(ContentError::new(file, why));
        }
        if errors.is_empty() {
            Ok(Art {
                pieces,
                scenes,
                cards: BTreeMap::new(),
                marks: BTreeMap::new(),
                portraits: BTreeMap::new(),
                props: BTreeMap::new(),
                crops: BTreeMap::new(),
                animals: BTreeMap::new(),
                title: None,
                roads: None,
                pets: PetArt::default(),
                yard: None,
            })
        } else {
            Err(errors)
        }
    }

    /// The pictures of the game's kit file ([`KIT_FILE`]), or `None`
    /// without one; with them the title's place and the land of the roads, if
    /// they have their own files.
    pub fn load(bundle: &Bundle, images: &ImageTable) -> Result<Option<Art>, Vec<ContentError>> {
        let Some(source) = bundle.file(KIT_FILE) else {
            return Ok(None);
        };
        let mut art = Self::parse(&bundle.display_path(KIT_FILE), &source, images)?;
        art.title = TitlePlace::load(bundle, images)?;
        art.roads = RoadMap::load(bundle, images)?;
        art.pets = PetArt::load(bundle, images)?;
        art.yard = YardArt::load(bundle, images)?;
        if let Some(source) = bundle.file(CARDS_FILE) {
            let file = bundle.display_path(CARDS_FILE);
            art.cards = Self::parse_cards(&file, &source, images)?;
            art.marks = parse_ron::<CardsFile>(&file, &source)
                .map_err(|e| vec![e])?
                .marks;
        }
        if let Some(source) = bundle.file(PORTRAITS_FILE) {
            let file = bundle.display_path(PORTRAITS_FILE);
            art.portraits = Self::parse_cards(&file, &source, images)?;
        }
        if let Some(source) = bundle.file(FIGURES_FILE) {
            art.pick_figures(&bundle.display_path(FIGURES_FILE), &source)?;
        }
        if let Some(source) = bundle.file(PROPS_FILE) {
            art.props = Self::parse_cards(&bundle.display_path(PROPS_FILE), &source, images)?;
        }
        if let Some(source) = bundle.file(CROPS_FILE) {
            art.crops = Self::parse_cards(&bundle.display_path(CROPS_FILE), &source, images)?;
        }
        if let Some(source) = bundle.file(RANCH_FILE) {
            art.animals = Self::parse_cards(&bundle.display_path(RANCH_FILE), &source, images)?;
        }
        Ok(Some(art))
    }

    /// Shows the creatures `source` (shown as `file` in its errors) says so
    /// of by their bought figure and face, `<id>.bought` and
    /// `<id>.bought.face`, wherever a portrait is asked for. One that lacks
    /// either is a problem, switched on or not.
    // check-text: not player text, a file's errors for its author
    fn pick_figures(&mut self, file: &str, source: &str) -> Result<(), Vec<ContentError>> {
        let raw: FiguresFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        for (id, on) in raw.bought {
            for part in ["", ".face"] {
                let Some(&bought) = self.portraits.get(&format!("{id}.bought{part}")) else {
                    let why = format!("{PORTRAITS_FILE} has no \"{id}.bought{part}\"");
                    errors.push(ContentError::new(file, why));
                    continue;
                };
                if on {
                    self.portraits.insert(format!("{id}{part}"), bought);
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// The cards' pictures of `source` (shown as `file` in its errors), by
    /// their action's id. Every picture that is off its sheet is a problem.
    // check-text: not player text, a file's errors for its author
    fn parse_cards(
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<BTreeMap<String, Picture>, Vec<ContentError>> {
        let raw: CardsFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut cards = BTreeMap::new();
        let mut errors = Vec::new();
        for (id, place) in raw.pictures {
            match cut(images, &raw.sheet, place) {
                Some(picture) => {
                    cards.insert(id, picture);
                }
                None => errors.push(ContentError::new(
                    file,
                    format!("\"{id}\": {place:?} is not on {}", raw.sheet),
                )),
            }
        }
        if errors.is_empty() {
            Ok(cards)
        } else {
            Err(errors)
        }
    }

    /// The picture of action `action`'s card, if it has one.
    pub fn card(&self, action: &str) -> Option<Picture> {
        self.cards.get(action).copied()
    }

    /// The same while its work goes on: `<action>.work`, without what the
    /// motion draws itself or from close by, where there is one.
    pub fn card_at_work(&self, action: &str) -> Option<Picture> {
        let own = self.cards.get(&Self::at_work(action)).copied();
        own.or_else(|| self.card(action))
    }

    /// Where the work goes on in the picture of [`Art::card_at_work`], if
    /// that is known.
    pub fn mark(&self, action: &str) -> Option<&Mark> {
        let own = self.marks.get(&Self::at_work(action));
        own.or_else(|| self.marks.get(action))
    }

    // check-text: not player text, a picture's id
    fn at_work(action: &str) -> String {
        format!("{action}.work")
    }

    /// The portrait of `who`: a creature by its id, `you` with what it
    /// holds after dots (`you.swords.shield`; with nothing where that has no
    /// picture), or the place behind one (`place.old_forest`; the wild where
    /// that has none), if it has one.
    pub fn portrait(&self, who: &str) -> Option<Picture> {
        let instead = match who.split_once('.') {
            // check-text: not player text, the portraits' ids
            Some(("you", _)) => "you",
            // check-text: not player text, the same
            Some(("place", _)) => "place.wild",
            _ => who,
        };
        let found = self.portraits.get(who);
        found.or_else(|| self.portraits.get(instead)).copied()
    }

    /// The prop `name` of the work's motions (`hand.open`, a tool in a pose
    /// as `item.shovel.45`), if it has one: it is set down by its middle.
    pub fn prop(&self, name: &str) -> Option<Picture> {
        self.props.get(name).copied()
    }

    /// The picture `name` of the farm's plots (`barley.3` ripe, `bare.field`,
    /// `new.bed`), if it has one.
    pub fn crop(&self, name: &str) -> Option<Picture> {
        self.crops.get(name).copied()
    }

    /// The picture `id` of an animal (`sheep.2.young`), if it has one.
    pub fn animal(&self, id: &str) -> Option<Picture> {
        self.animals.get(id).copied()
    }

    /// `piece`'s picture.
    pub fn piece(&self, piece: Piece) -> Option<Picture> {
        self.pieces.get(piece as usize).copied()
    }

    /// The title's painted place, if the files have it.
    pub fn title(&self) -> Option<&TitlePlace> {
        self.title.as_ref()
    }

    /// The land the roads are laid on, if the files have it.
    pub fn roads(&self) -> Option<&RoadMap> {
        self.roads.as_ref()
    }

    /// The homestead's yard, if the files have it.
    pub fn yard(&self) -> Option<&YardArt> {
        self.yard.as_ref()
    }

    /// The pets' pictures.
    pub fn pets(&self) -> &PetArt {
        &self.pets
    }

    /// The painted place of page `page`, or of a page in one season
    /// (`farming.winter`): that one, the page's own, or [`HOME`]'s.
    pub fn scene(&self, page: &str) -> Option<Picture> {
        let whole = page.split_once('.').map_or(page, |(whole, _)| whole);
        let own = self.scenes.get(page).or_else(|| self.scenes.get(whole));
        own.or_else(|| self.scenes.get(HOME)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::assets::image::ImageInfo;

    fn images() -> ImageTable {
        ImageTable::new(
            [
                ("skin/kit.png", ImageInfo::new(64, 64)),
                ("skin/scenes.png", ImageInfo::new(64, 64)),
            ]
            .into(),
        )
    }

    /// A kit file with every piece at one place but those `but` names.
    fn source(but: &[&str], extra: &str, scenes: &str) -> String {
        let names = Piece::ALL.iter().map(|p| p.name());
        let rows = names
            .filter(|n| !but.contains(n))
            .map(|n| format!("\"{n}\": (0, 0, 24, 24)"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "(sheet: \"skin/kit.png\", pieces: {{ {rows}, {extra} }}, \
             scene_sheet: \"skin/scenes.png\", scenes: {{ {scenes} }})"
        )
    }

    fn errors(source: &str) -> String {
        let errors = Art::parse("kit.ron", source, &images()).err();
        let errors = errors.unwrap_or_else(|| panic!("no error"));
        let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
        lines.join("\n")
    }

    #[test]
    fn a_page_without_a_scene_shows_home() {
        let scenes = "\"home\": (0, 0, 8, 8), \"mining\": (8, 0, 8, 8)";
        let art = Art::parse("kit.ron", &source(&[], "", scenes), &images());
        let art = art.unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(art.scene("mining").map(|p| p.rect.x), Some(8));
        assert_eq!(art.scene("log").map(|p| p.rect.x), Some(0));
        assert!(Piece::ALL.iter().all(|&p| art.piece(p).is_some()));
    }

    #[test]
    fn every_problem_of_the_file_is_named() {
        let text = errors(&source(
            &["rail", "up"],
            "\"wheel\": (0, 0, 1, 1)",
            "\"mining\": (60, 0, 8, 8)",
        ));
        for want in ["rail, up", "\"wheel\"", "\"home\"", "off skin/scenes.png"] {
            assert!(text.contains(want), "{want}: {text}");
        }
        let lost = source(&[], "", "\"home\": (0, 0, 8, 8)").replace("scenes.png", "gone.png");
        assert!(errors(&lost).contains("no picture skin/gone.png"));
    }

    #[test]
    fn a_cards_picture_is_by_its_action_and_must_be_on_its_sheet() {
        let read = |place: &str| {
            let source =
                format!("(sheet: \"skin/kit.png\", pictures: {{ \"fell_birch\": {place} }})");
            Art::parse_cards("cards.ron", &source, &images())
        };
        let cards = read("(8, 0, 16, 16)").unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(cards.get("fell_birch").map(|p| p.rect.x), Some(8));
        let errors = read("(60, 0, 16, 16)").err().unwrap_or_default();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].to_string().contains("fell_birch"), "{errors:?}");
    }

    #[test]
    fn a_creature_goes_back_to_our_figure_by_one_line() {
        let mut art = Art::parse(
            "kit.ron",
            &source(&[], "", "\"home\": (0, 0, 8, 8)"),
            &images(),
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let sheet = "(sheet: \"skin/kit.png\", pictures: { \"deer\": (0, 0, 8, 8), \
                     \"deer.face\": (0, 8, 4, 4), \"deer.bought\": (8, 0, 16, 16), \
                     \"deer.bought.face\": (8, 16, 8, 8) })";
        let read = Art::parse_cards("portraits.ron", sheet, &images());
        art.portraits = read.unwrap_or_else(|e| panic!("{e:?}"));
        let x = |art: &Art, id: &str| art.portrait(id).map(|p| p.rect.x);
        for (on, at) in [(false, 0), (true, 8)] {
            let mut art = art.clone();
            let line = format!("(bought: {{ \"deer\": {on} }})");
            assert_eq!(art.pick_figures("figures.ron", &line), Ok(()));
            assert_eq!(x(&art, "deer"), Some(at));
            assert_eq!(x(&art, "deer.face"), Some(at));
        }
        let errors = art.pick_figures("figures.ron", "(bought: { \"wolf\": false })");
        assert_eq!(errors.err().map(|e| e.len()), Some(2));
    }

    #[test]
    fn the_games_kit_reads_where_it_has_one() {
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        let art = Art::load(&data.bundle, &data.images).unwrap_or_else(|e| panic!("{e:?}"));
        if let Some(art) = art {
            assert!(art.scene("woodcutting").is_some());
            for who in data.own.creatures.iter().map(|(_, c)| c.id.as_str()) {
                assert!(art.portrait(who).is_some(), "{who} has no portrait");
                let face = format!("{who}.face");
                assert!(art.portrait(&face).is_some(), "{who} has no face");
            }
            // The character is shown with what it holds, and never with what
            // it doesn't.
            let sim = rules::Sim::new(data.own.clone(), 1);
            let starts = crate::pages::combat::figure(&sim);
            assert_eq!(starts, "you.swords.shield");
            let holds = [
                "you.swords",
                "you.axes",
                "you.knives",
                "you.hammers",
                "you.polearms",
            ];
            let with = holds.map(|id| format!("{id}.shield"));
            let ids = holds.iter().copied().chain(with.iter().map(String::as_str));
            for id in ids.chain(["you"]) {
                assert!(art.portraits.contains_key(id), "{id} has no portrait");
            }
            assert_eq!(art.portrait("you.clubs"), art.portrait("you"));
            assert_eq!(art.portrait("place.moon"), art.portrait("place.wild"));
            // A camp's defenders stand on ground of their own.
            assert!(art.portraits.contains_key("place.camp"));
            for (_, area) in data.own.areas.iter() {
                let face = format!("{}.face", area.id);
                assert!(art.portraits.contains_key(&face), "{face}");
            }
        }
    }
}
