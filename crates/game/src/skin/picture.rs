//! The picture skin: the glyph skin with pictures where the game's files
//! have them (architecture §13.6, ADR-0008). An icon id that
//! `files/skin/icons.ron` names is drawn as a sprite, at the largest whole
//! zoom that fits its place (the engine draws nearest-neighbour only); a
//! frame kind it names is a nine-slice of sprites (the engine's
//! `GlyphBuffer::nine_slice`); everything else, and every icon without a
//! picture, is the glyph skin's. The public `icons.ron` names nothing, so a
//! build without the private files paints with the glyph skin; the private
//! copy names the bought art ([`super::chosen`] picks the skin at start).
//! Where the files have the look's own kit too ([`super::Art`]), frames
//! and bars are the kit's.
//!
//! The icon file, every part optional:
//!
//! ```ron
//! (
//!     // Sheets cut in a grid: the picture, its cell, where the first cell
//!     // starts and the pixels between two cells. Cells count from 0, row
//!     // by row from the top-left.
//!     sheets: {
//!         "items": (image: "skin/items.png", cell: (16, 16), origin: (0, 0), gap: (0, 0)),
//!     },
//!     // Each icon id: a cell of a sheet, or a whole picture.
//!     icons: {
//!         "coins": Cell("items", 12),
//!         "page.bank": File("skin/bank.png"),
//!     },
//!     // Each frame kind (panel, card, focus, modal): a picture cut at its
//!     // borders (left, top, right, bottom, in its pixels), its edges and
//!     // middle stretched or tiled (the middle may be Empty), at a zoom.
//!     frames: {
//!         "panel": (picture: File("skin/panel.png"), borders: (4, 4, 4, 4), edges: Tile, center: Stretch, zoom: 1),
//!     },
//! )
//! ```
//!
//! Grid sheets are cut here, by the file's description, until the engine
//! cuts named pictures from a sheet (engine#3850; `engine-notes.md`).

use std::collections::BTreeMap;

use serde::Deserialize;
use shuyi::assets::image::{ImageInfo, ImageRect, ImageTable, Picture};
use shuyi::assets::nine_slice::{Borders, CenterFill, EdgeFill, NineSlice};
use shuyi::assets::{line_of, parse_ron};
use shuyi::prelude::{Bundle, Cell, ContentError, GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Paint, PxRect, Sprite};

use super::glyph::{GLYPHS_FILE, GlyphSkin};
use super::kit::{Kit, Patch, Tone};
use super::space::METER;
use super::{Art, FrameKind, ICON_CELLS, Ink, Look, Skin};
use crate::shell::layout::Region;

/// The icon file's path in the game's files.
// check-text: not player text, a file's path
pub const ICONS_FILE: &str = "skin/icons.ron";

/// The icon file as written.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct IconsFile {
    #[serde(default)]
    sheets: BTreeMap<String, SheetDef>,
    #[serde(default)]
    icons: BTreeMap<String, PictureDef>,
    #[serde(default)]
    frames: BTreeMap<String, FrameDef>,
}

/// A sheet cut in a grid.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetDef {
    image: String,
    cell: (u32, u32),
    #[serde(default)]
    origin: (u32, u32),
    #[serde(default)]
    gap: (u32, u32),
}

/// Where a picture is: a cell of a sheet, or a whole file.
#[derive(Debug, Deserialize)]
enum PictureDef {
    Cell(String, u32),
    File(String),
}

/// A frame kind's nine-slice.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameDef {
    picture: PictureDef,
    borders: (u32, u32, u32, u32),
    #[serde(default)]
    edges: Fill,
    #[serde(default)]
    center: Fill,
    #[serde(default = "one")]
    zoom: u8,
}

/// How a nine-slice's edges or middle fill.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
enum Fill {
    #[default]
    Stretch,
    Tile,
    Empty,
}

/// A zoom of one, the default.
const fn one() -> u8 {
    1
}

/// A sheet resolved against the image table.
struct Sheet {
    image: shuyi::assets::image::ImageId,
    cell: (u32, u32),
    origin: (u32, u32),
    gap: (u32, u32),
    columns: u32,
    rows: u32,
}

impl Sheet {
    /// How many whole cells of `cell` fit along `len` from `origin`, `gap`
    /// apart.
    fn fit(len: u32, origin: u32, cell: u32, gap: u32) -> u32 {
        match len
            .checked_sub(origin)
            .and_then(|room| room.checked_sub(cell))
        {
            Some(rest) => rest / (cell.saturating_add(gap)) + 1,
            None => 0,
        }
    }

    /// The cells it holds.
    fn cells(&self) -> u64 {
        u64::from(self.columns) * u64::from(self.rows)
    }

    /// Cell `index`, row by row, if the sheet holds it.
    fn picture(&self, index: u32) -> Option<Picture> {
        if u64::from(index) >= self.cells() {
            return None;
        }
        let (column, row) = (index % self.columns, index / self.columns);
        let step = |n: u32, cell: u32, gap: u32| n * (cell + gap);
        let rect = ImageRect {
            x: self.origin.0 + step(column, self.cell.0, self.gap.0),
            y: self.origin.1 + step(row, self.cell.1, self.gap.1),
            w: self.cell.0,
            h: self.cell.1,
        };
        Some(Picture {
            image: self.image,
            rect,
        })
    }
}

/// The 1-based line of `"key"` in the `section:` part of `source`, or of
/// its first `"key"` anywhere.
fn line_in(source: &str, section: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\"");
    let start = source
        .lines()
        .position(|line| line.trim_start().starts_with(&format!("{section}:")));
    let found = start.and_then(|start| {
        source
            .lines()
            .enumerate()
            .skip(start)
            .find(|(_, line)| line.contains(&needle))
            .map(|(i, _)| i + 1)
    });
    match found {
        Some(line) => u32::try_from(line).ok(),
        None => line_of(source, &needle),
    }
}

/// An error of `file`, at `line` when known.
fn error(file: &str, line: Option<u32>, message: String) -> ContentError {
    let e = ContentError::new(file, message);
    match line {
        Some(line) => e.at(line, None),
        None => e,
    }
}

/// The picture skin: the glyph skin, the icons' pictures by id and the
/// frames' nine-slices by kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureSkin {
    glyph: GlyphSkin,
    icons: BTreeMap<String, Picture>,
    frames: [Option<NineSlice>; FrameKind::ALL.len()],
    art: Option<Art>,
}

impl PictureSkin {
    /// The skin of the icon file `source` (shown as `file` in its errors)
    /// over `glyph`, its pictures looked up in `images` (the game's image
    /// table). Every problem, each at its line: a sheet or a picture the
    /// table lacks, a cell past its sheet's, an icon id with no glyph row
    /// (the glyph skin and the fallback draw it from there), a frame kind
    /// the skin lacks, borders that leave no middle.
    pub fn parse(
        glyph: GlyphSkin,
        file: &str,
        source: &str,
        images: &ImageTable,
    ) -> Result<PictureSkin, Vec<ContentError>> {
        let raw: IconsFile = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        let sheets = sheets(&raw, file, source, images, &mut errors);
        let resolve = |def: &PictureDef| -> Result<Picture, String> {
            match def {
                PictureDef::Cell(name, index) => {
                    // check-text: not player text, a file's error for its author
                    let sheet = sheets.get(name).ok_or_else(|| {
                        format!("no sheet \"{name}\" in sheets (or it has errors)")
                    })?;
                    // check-text: not player text, a file's error for its author
                    sheet.picture(*index).ok_or_else(|| {
                        format!(
                            "cell {index} is past the {} cells of sheet \"{name}\" ({} across, {} down)",
                            sheet.cells(),
                            sheet.columns,
                            sheet.rows
                        )
                    })
                }
                PictureDef::File(path) => {
                    let image = images.id(path);
                    let info = image.and_then(|id| images.info(id));
                    match (image, info) {
                        (Some(image), Some(info)) => Ok(whole(image, info)),
                        // check-text: not player text, a file's error for its author
                        _ => Err(format!("no picture {path} in the game's files")),
                    }
                }
            }
        };

        let mut icons = BTreeMap::new();
        for (id, def) in &raw.icons {
            let line = line_in(source, "icons", id);
            if !glyph.has(id) {
                // check-text: not player text, a file's error for its author
                errors.push(error(
                    file,
                    line,
                    format!(
                        "icon \"{id}\": no row in {GLYPHS_FILE}, which the glyph skin draws it from"
                    ),
                ));
            }
            match resolve(def) {
                Ok(picture) => {
                    icons.insert(id.clone(), picture);
                }
                // check-text: not player text, a file's error for its author
                Err(why) => errors.push(error(file, line, format!("icon \"{id}\": {why}"))),
            }
        }

        let mut frames = [None; FrameKind::ALL.len()];
        for (name, def) in &raw.frames {
            let line = line_in(source, "frames", name);
            let Some(kind) = FrameKind::from_name(name) else {
                // check-text: not player text, a file's error for its author
                errors.push(error(
                    file,
                    line,
                    format!("frame \"{name}\": no such frame; the frames are panel, card, focus and modal"),
                ));
                continue;
            };
            match resolve(&def.picture).and_then(|picture| slice(picture, def)) {
                Ok(slice) => frames[kind as usize] = Some(slice),
                // check-text: not player text, a file's error for its author
                Err(why) => errors.push(error(file, line, format!("frame \"{name}\": {why}"))),
            }
        }

        if errors.is_empty() {
            Ok(PictureSkin {
                glyph,
                icons,
                frames,
                art: None,
            })
        } else {
            Err(errors)
        }
    }

    /// The picture skin of the game's icon file ([`ICONS_FILE`]) over
    /// `glyph`, or `None` when the file is missing or names no picture: the
    /// game then paints with the glyph skin.
    pub fn load(
        glyph: GlyphSkin,
        bundle: &Bundle,
        images: &ImageTable,
    ) -> Result<Option<PictureSkin>, Vec<ContentError>> {
        let Some(source) = bundle.file(ICONS_FILE) else {
            return Ok(None);
        };
        let mut skin = Self::parse(glyph, &bundle.display_path(ICONS_FILE), &source, images)?;
        skin.art = Art::load(bundle, images)?;
        Ok((!skin.is_empty()).then_some(skin))
    }

    /// Whether it has no picture at all.
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty() && self.frames.iter().all(Option::is_none) && self.art.is_none()
    }

    /// The picture of icon `id`, if it has one.
    pub fn picture(&self, id: &str) -> Option<Picture> {
        let own = self.icons.get(id).copied();
        own.or_else(|| self.art.as_ref()?.pets().icon(id))
    }

    /// The nine-slice of frames of `kind`, if it has one.
    pub fn slice(&self, kind: FrameKind) -> Option<NineSlice> {
        self.frames[kind as usize]
    }

    /// The glyph skin it falls back to.
    pub fn glyph(&self) -> &GlyphSkin {
        &self.glyph
    }
}

/// Every sheet of `raw` that resolves, by name; the others' problems go to
/// `errors`.
fn sheets(
    raw: &IconsFile,
    file: &str,
    source: &str,
    images: &ImageTable,
    errors: &mut Vec<ContentError>,
) -> BTreeMap<String, Sheet> {
    let mut sheets = BTreeMap::new();
    for (name, def) in &raw.sheets {
        let line = line_in(source, "sheets", name);
        let image = images.id(&def.image);
        let Some((image, info)) = image.and_then(|id| images.info(id).map(|info| (id, info)))
        else {
            // check-text: not player text, a file's error for its author
            errors.push(error(
                file,
                line,
                format!(
                    "sheet \"{name}\": no picture {} in the game's files",
                    def.image
                ),
            ));
            continue;
        };
        let (w, h) = def.cell;
        if w == 0 || h == 0 {
            // check-text: not player text, a file's error for its author
            errors.push(error(
                file,
                line,
                format!("sheet \"{name}\": a cell of {w}×{h} pixels"),
            ));
            continue;
        }
        let columns = Sheet::fit(info.width, def.origin.0, w, def.gap.0);
        let rows = Sheet::fit(info.height, def.origin.1, h, def.gap.1);
        if columns == 0 || rows == 0 {
            // check-text: not player text, a file's error for its author
            errors.push(error(
                file,
                line,
                format!(
                    "sheet \"{name}\": {} ({}×{}) holds no whole {w}×{h} cell",
                    def.image, info.width, info.height
                ),
            ));
            continue;
        }
        let sheet = Sheet {
            image,
            cell: def.cell,
            origin: def.origin,
            gap: def.gap,
            columns,
            rows,
        };
        sheets.insert(name.clone(), sheet);
    }
    sheets
}

/// All of `image`, of size `info`.
fn whole(image: shuyi::assets::image::ImageId, info: ImageInfo) -> Picture {
    let rect = ImageRect {
        x: 0,
        y: 0,
        w: info.width,
        h: info.height,
    };
    Picture { image, rect }
}

/// The nine-slice `def` describes, of `picture`, or why it can't be.
fn slice(picture: Picture, def: &FrameDef) -> Result<NineSlice, String> {
    let (left, top, right, bottom) = def.borders;
    let (w, h) = (picture.rect.w, picture.rect.h);
    if u64::from(left) + u64::from(right) >= u64::from(w)
        || u64::from(top) + u64::from(bottom) >= u64::from(h)
    {
        // check-text: not player text, a file's error for its author
        return Err(format!(
            "borders ({left}, {top}, {right}, {bottom}) leave no middle of its {w}×{h} picture"
        ));
    }
    let edges = match def.edges {
        Fill::Stretch => EdgeFill::Stretch,
        Fill::Tile => EdgeFill::Tile,
        // check-text: not player text, a file's error for its author
        Fill::Empty => return Err("edges can be Stretch or Tile, never Empty".to_owned()),
    };
    let center = match def.center {
        Fill::Stretch => CenterFill::Stretch,
        Fill::Tile => CenterFill::Tile,
        Fill::Empty => CenterFill::Empty,
    };
    let borders = Borders {
        left,
        top,
        right,
        bottom,
    };
    Ok(NineSlice::new(picture, borders)
        .with_edges(edges)
        .with_center(center)
        .with_zoom(def.zoom.max(1)))
}

/// `picture` as big as fits in the pixels `at`, at a whole zoom (one at
/// least) and centred, as an icon asked in `ink`: in its own colours, or
/// dimmed when asked in ash (locked, spent, unknown).
fn draw(picture: Picture, ink: Option<Ink>, at: PxRect, buf: &mut GlyphBuffer) {
    let src = PxRect::from(picture.rect);
    if at.is_empty() || src.is_empty() {
        return;
    }
    let zoom = (at.w / src.w).min(at.h / src.h).max(1);
    let (w, h) = (src.w.saturating_mul(zoom), src.h.saturating_mul(zoom));
    let dest = Rect::new(at.x + (at.w - w) / 2, at.y + (at.h - h) / 2, w, h);
    let paint = match ink {
        Some(Ink::Ash) => Paint::Dimmed,
        _ => Paint::Image,
    };
    buf.add_sprite(Sprite::new(picture.image, src, dest, Layer::Under).painted(paint));
}

impl Skin for PictureSkin {
    fn frame(&self, kind: FrameKind, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
        if self.art.is_some() {
            let mut kit = Kit::new(self, look, buf);
            kit.clear(r.px());
            let patch = match kind {
                FrameKind::Panel => Patch::Plain,
                FrameKind::Card | FrameKind::Modal => Patch::Rest,
                FrameKind::Active => Patch::Running,
            };
            kit.patch(r.px(), patch);
            return;
        }
        match self.slice(kind) {
            Some(slice) if r.cells.w >= 2 && r.cells.h >= 2 => {
                let ground = look.ink(Ink::Panel);
                buf.fill_rect(r.cells, Cell::new(' ', look.ink(Ink::Text), ground));
                buf.nine_slice(&slice, r.px(), Layer::Under);
            }
            _ => self.glyph.frame(kind, r, look, buf),
        }
    }

    fn bar(&self, at: PxRect, filled: u32, of: u32, ink: Ink, look: &Look, buf: &mut GlyphBuffer) {
        // A bar thinner than its groove stays a flat line.
        if self.art.is_some() && at.h >= 8 {
            let (done, of) = (u64::from(filled), u64::from(of));
            // Half a row is all groove: it takes a little more.
            let more = (METER - at.h).max(0) / 2;
            let at = Rect::new(at.x, at.y - more, at.w, at.h + 2 * more);
            Kit::new(self, look, buf).bar(at, done, of, Tone::of(ink));
        } else {
            self.glyph.bar(at, filled, of, ink, look, buf);
        }
    }

    fn pips(&self, at: PxRect, lit: u8, of: u8, ink: Ink, look: &Look, buf: &mut GlyphBuffer) {
        self.glyph.pips(at, lit, of, ink, look, buf);
    }

    fn icon(&self, id: &str, ink: Option<Ink>, x: i32, y: i32, look: &Look, buf: &mut GlyphBuffer) {
        match self.picture(id) {
            Some(picture) => {
                let (cw, ch) = buf.spec().cell_px();
                let (cols, rows) = ICON_CELLS;
                draw(
                    picture,
                    ink,
                    Rect::new(x * cw, y * ch, cols * cw, rows * ch),
                    buf,
                );
            }
            None => self.glyph.icon(id, ink, x, y, look, buf),
        }
    }

    fn icon_in(&self, id: &str, ink: Option<Ink>, at: PxRect, look: &Look, buf: &mut GlyphBuffer) {
        match self.picture(id) {
            Some(picture) => draw(picture, ink, at, buf),
            None => self.glyph.icon_in(id, ink, at, look, buf),
        }
    }

    fn art(&self) -> Option<&Art> {
        self.art.as_ref()
    }

    fn picture_of(&self, id: &str) -> Option<Picture> {
        self.picture(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::prelude::{ConsoleSpec, Rgb};

    /// The game's glyph skin.
    fn glyph() -> GlyphSkin {
        GlyphSkin::parse(GLYPHS_FILE, include_str!("../../files/skin/glyphs.ron"))
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// A test table: a 64 × 32 sheet of sixteen-pixel cells (four across,
    /// two down) and a 12 × 12 frame picture. Only their sizes: the tests
    /// read the sprites, never pixels.
    fn images() -> ImageTable {
        ImageTable::new(
            [
                ("skin/test/sheet.png", ImageInfo::new(64, 32)),
                ("skin/test/frame.png", ImageInfo::new(12, 12)),
            ]
            .into(),
        )
    }

    const GOOD: &str = r#"(
    sheets: {
        "test": (image: "skin/test/sheet.png", cell: (16, 16)),
    },
    icons: {
        "coins": Cell("test", 5),
        "spark": File("skin/test/frame.png"),
    },
    frames: {
        "panel": (picture: File("skin/test/frame.png"), borders: (4, 4, 4, 4), edges: Tile),
    },
)"#;

    fn skin() -> PictureSkin {
        PictureSkin::parse(glyph(), "icons.ron", GOOD, &images())
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn look() -> Look {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        Look::of(&ctx)
    }

    fn buffer() -> GlyphBuffer {
        let black = Rgb::new(0, 0, 0);
        GlyphBuffer::with_spec(ConsoleSpec::text(40, 12), Cell::new(' ', black, black))
    }

    fn sprites(buf: &mut GlyphBuffer) -> Vec<Sprite> {
        buf.seal();
        buf.sprites()
    }

    /// The text of every error, one a line, as `file:line: message`.
    fn errors(source: &str) -> Vec<String> {
        PictureSkin::parse(glyph(), "icons.ron", source, &images())
            .err()
            .unwrap_or_else(|| panic!("no error"))
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_cell_is_counted_row_by_row_and_a_file_is_whole() {
        let skin = skin();
        let coins = skin.picture("coins").unwrap_or_else(|| panic!("coins"));
        assert_eq!(coins.image.path(), "skin/test/sheet.png");
        assert_eq!(
            coins.rect,
            ImageRect {
                x: 16,
                y: 16,
                w: 16,
                h: 16
            }
        );
        let spark = skin.picture("spark").unwrap_or_else(|| panic!("spark"));
        assert_eq!(
            spark.rect,
            ImageRect {
                x: 0,
                y: 0,
                w: 12,
                h: 12
            }
        );
        assert_eq!(skin.picture("page.bank"), None);
        assert!(skin.slice(FrameKind::Panel).is_some());
        assert_eq!(skin.slice(FrameKind::Modal), None);
    }

    #[test]
    fn a_sheet_with_an_origin_and_a_gap_cuts_between_them() {
        let source = r#"(
    sheets: { "test": (image: "skin/test/sheet.png", cell: (14, 14), origin: (1, 1), gap: (2, 2)) },
    icons: { "coins": Cell("test", 5) },
)"#;
        let skin = PictureSkin::parse(glyph(), "icons.ron", source, &images())
            .unwrap_or_else(|e| panic!("{e:?}"));
        // Four across (1 + 4 × 16 - 2 = 63 ≤ 64), two down: cell 5 is (1, 1).
        let coins = skin.picture("coins").unwrap_or_else(|| panic!("coins"));
        assert_eq!(
            coins.rect,
            ImageRect {
                x: 17,
                y: 17,
                w: 14,
                h: 14
            }
        );
    }

    #[test]
    fn an_icon_with_a_picture_is_a_sprite_at_its_cells() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        skin.icon("coins", None, 3, 2, &look, &mut buf);
        let drawn = sprites(&mut buf);
        assert_eq!(drawn.len(), 1, "{drawn:?}");
        let sprite = drawn[0];
        assert_eq!(sprite.image.path(), "skin/test/sheet.png");
        assert_eq!(sprite.src, Rect::new(16, 16, 16, 16));
        // Two cells of 8 × 16 from cell (3, 2): sixteen pixels at one zoom.
        assert_eq!(sprite.dest, Rect::new(24, 32, 16, 16));
        assert_eq!(sprite.paint, Paint::Image);
        assert_eq!(
            buf.get(3, 2).map(|c| c.glyph),
            Some(' '),
            "no glyph under it"
        );
    }

    #[test]
    fn an_icon_in_a_bigger_place_is_zoomed_whole_and_centred() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        // A 50 × 40 slot: a sixteen-pixel icon at two (32 × 32), centred.
        skin.icon_in("coins", None, Rect::new(10, 20, 50, 40), &look, &mut buf);
        // Asked in ash: dimmed.
        skin.icon_in(
            "coins",
            Some(Ink::Ash),
            Rect::new(100, 20, 48, 48),
            &look,
            &mut buf,
        );
        let drawn = sprites(&mut buf);
        assert_eq!(drawn[0].dest, Rect::new(19, 24, 32, 32));
        assert_eq!(drawn[1].dest, Rect::new(100, 20, 48, 48));
        assert_eq!(drawn[1].paint, Paint::Dimmed);
    }

    #[test]
    fn an_icon_without_a_picture_falls_back_to_its_glyph() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        skin.icon("page.bank", None, 3, 2, &look, &mut buf);
        skin.icon_in("page.log", None, Rect::new(80, 16, 24, 48), &look, &mut buf);
        assert_eq!(sprites(&mut buf), Vec::<Sprite>::new());
        let (bank, ink) = glyph().glyph("page.bank");
        assert_eq!(
            buf.get(3, 2).map(|c| (c.glyph, c.fg)),
            Some((bank, look.ink(ink)))
        );
        let (log, _) = glyph().glyph("page.log");
        assert_eq!(buf.get(11, 2).map(|c| c.glyph), Some(log));
    }

    #[test]
    fn a_frame_with_a_slice_is_nine_sprites_and_the_others_are_glyphs() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        let r = Region::new(Rect::new(1, 1, 6, 4), (8, 16));
        skin.frame(FrameKind::Panel, &r, &look, &mut buf);
        let drawn = sprites(&mut buf);
        assert!(
            drawn.len() >= 9,
            "corners, tiled edges and the middle: {drawn:?}"
        );
        assert!(
            drawn
                .iter()
                .all(|s| s.image.path() == "skin/test/frame.png")
        );
        // The top-left corner: the picture's 4 × 4 corner at the region's.
        assert_eq!(drawn[0].src, Rect::new(0, 0, 4, 4));
        assert_eq!(drawn[0].dest, Rect::new(8, 16, 4, 4));
        let bottom_right = drawn
            .iter()
            .map(|s| s.clip)
            .fold(Rect::new(0, 0, 0, 0), |a, c| {
                Rect::new(0, 0, a.w.max(c.x + c.w), a.h.max(c.y + c.h))
            });
        assert_eq!(
            (bottom_right.w, bottom_right.h),
            (56, 80),
            "it meets the region's edge"
        );
        assert_eq!(buf.get(1, 1).map(|c| c.glyph), Some(' '), "no box glyphs");
        assert_eq!(buf.get(3, 2).map(|c| c.bg), Some(look.ink(Ink::Panel)));

        let mut buf = buffer();
        skin.frame(FrameKind::Modal, &r, &look, &mut buf);
        assert_eq!(sprites(&mut buf), Vec::<Sprite>::new());
        assert_eq!(buf.get(1, 1).map(|c| c.glyph), Some('╔'));
    }

    #[test]
    fn bars_and_pips_are_the_glyph_skins() {
        let (skin, look) = (skin(), look());
        let (mut a, mut b) = (buffer(), buffer());
        skin.bar(Rect::new(0, 0, 40, 4), 1, 2, Ink::Moss, &look, &mut a);
        skin.pips(Rect::new(0, 8, 40, 4), 2, 3, Ink::Ochre, &look, &mut a);
        glyph().bar(Rect::new(0, 0, 40, 4), 1, 2, Ink::Moss, &look, &mut b);
        glyph().pips(Rect::new(0, 8, 40, 4), 2, 3, Ink::Ochre, &look, &mut b);
        a.seal();
        b.seal();
        assert_eq!(a.overlays(), b.overlays());
    }

    #[test]
    fn an_empty_file_names_no_picture() {
        let skin = PictureSkin::parse(glyph(), "icons.ron", "()", &images())
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert!(skin.is_empty());
        assert!(!self::skin().is_empty());
    }

    #[test]
    fn an_unknown_sheet_is_named_with_its_file_and_line() {
        let text = errors(
            r#"(
    sheets: {
        "lost": (image: "skin/nowhere.png", cell: (16, 16)),
    },
    icons: {
        "coins": Cell("lost", 0),
        "spark": Cell("missing", 0),
    },
)"#,
        );
        assert_eq!(text.len(), 3, "{text:?}");
        assert!(text[0].starts_with("icons.ron:3: "), "{text:?}");
        assert!(text[0].contains("skin/nowhere.png"), "{text:?}");
        assert!(text[1].starts_with("icons.ron:6: "), "{text:?}");
        assert!(text[1].contains("\"lost\""), "{text:?}");
        assert!(text[2].starts_with("icons.ron:7: "), "{text:?}");
        assert!(text[2].contains("\"missing\""), "{text:?}");
    }

    #[test]
    fn a_cell_out_of_range_is_named_with_its_file_and_line() {
        let text = errors(
            r#"(
    sheets: {
        "test": (image: "skin/test/sheet.png", cell: (16, 16)),
    },
    icons: {
        "spark": Cell("test", 7),
        "coins": Cell("test", 8),
    },
)"#,
        );
        assert_eq!(text.len(), 1, "{text:?}");
        assert!(text[0].starts_with("icons.ron:7: "), "{text:?}");
        assert!(text[0].contains("cell 8 is past the 8 cells"), "{text:?}");
        assert!(text[0].contains("4 across, 2 down"), "{text:?}");
    }

    #[test]
    fn every_other_problem_is_named_too() {
        let text = errors(
            r#"(
    sheets: {
        "zero": (image: "skin/test/sheet.png", cell: (0, 16)),
        "big": (image: "skin/test/frame.png", cell: (16, 16)),
    },
    icons: {
        "no.glyph": File("skin/test/frame.png"),
        "coins": File("skin/gone.png"),
    },
    frames: {
        "window": (picture: File("skin/test/frame.png"), borders: (4, 4, 4, 4)),
        "card": (picture: File("skin/test/frame.png"), borders: (6, 4, 6, 4)),
        "modal": (picture: File("skin/test/frame.png"), borders: (4, 4, 4, 4), edges: Empty),
    },
)"#,
        );
        let want = [
            ("icons.ron:4: ", "holds no whole 16×16 cell"),
            ("icons.ron:3: ", "a cell of 0×16"),
            ("icons.ron:8: ", "no picture skin/gone.png"),
            ("icons.ron:7: ", "no row in skin/glyphs.ron"),
            ("icons.ron:12: ", "leave no middle of its 12×12 picture"),
            ("icons.ron:13: ", "never Empty"),
            ("icons.ron:11: ", "no such frame"),
        ];
        assert_eq!(text.len(), want.len(), "{text:?}");
        for (at, what) in want {
            assert!(
                text.iter().any(|t| t.starts_with(at) && t.contains(what)),
                "{at} {what}: {text:?}"
            );
        }
        assert_eq!(errors("( oops").len(), 1);
        assert_eq!(errors("(colours: {})").len(), 1, "an unknown field");
    }
}
