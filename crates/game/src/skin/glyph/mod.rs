//! The glyph skin: everything drawn with the font's glyphs, pixel
//! rectangles (`Overlay`s) and the palette's roles. Frames are the box
//! glyphs, bars and pips are pixel rectangles (never glyphs the font may
//! lack), and an icon is one glyph from `files/skin/glyphs.ron`. Each
//! page's painter (tickets 0403 on) lives beside this file and paints its
//! view with these.

pub mod almanac;
pub mod bag;
pub mod bank;
mod bank_hold;
mod bank_select;
pub mod camps;
pub mod cards;
pub mod character;
pub mod closed;
pub mod coats;
pub mod collection;
pub mod combat;
pub mod credits;
pub mod find;
pub mod gear;
pub mod grove;
pub mod guide;
pub mod header;
pub mod homestead;
pub mod hover;
pub mod hunt;
pub mod kit_list;
pub mod kitchen;
pub mod live;
pub mod loads;
pub mod modal;
pub mod pause;
pub mod pet;
pub mod picks;
pub mod plots;
pub mod ranch;
pub mod roads;
pub mod scroll;
pub mod settings;
pub mod sheet;
pub mod shell;
pub mod shop;
pub mod sidebar;
#[cfg(feature = "tools")]
pub mod specimen;
pub mod title;
pub mod toasts;
pub mod traps;
pub mod treasure;
pub mod upgrade;
pub mod veins;
pub mod work;
pub mod workbench;
pub mod yard;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use shuyi::assets::parse_ron;
use shuyi::prelude::{BoxStyle, Bundle, Cell, ContentError, GlyphBuffer, Rect};
use shuyi::ui::frame::{Layer, Overlay, PxRect};

use super::pets::{PAW, is_face};
use super::{FrameKind, Ink, Look, Skin};
use crate::shell::layout::Region;

/// The glyph skin: the icons' glyphs, by icon id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphSkin {
    glyphs: BTreeMap<String, (char, Ink)>,
}

/// The icon file's path in the game's files.
// check-text: not player text, a file's path
pub const GLYPHS_FILE: &str = "skin/glyphs.ron";

/// The icon id that stands in for an id with no row.
// check-text: not player text, an icon id
pub const UNKNOWN: &str = "unknown";

/// What an icon with no row and no `unknown` row is drawn as.
const LAST_RESORT: (char, Ink) = ('?', Ink::Ash);

impl GlyphSkin {
    /// The skin of the icon file `source` (shown as `file` in its errors):
    /// a map from icon id to a glyph and a palette role,
    /// `{ "coins": ('¤', "ochre") }`. Every role must be one of [`Ink`]'s,
    /// and the file must have an `unknown` row.
    pub fn parse(file: &str, source: &str) -> Result<GlyphSkin, Vec<ContentError>> {
        let raw: BTreeMap<String, (char, String)> = parse_ron(file, source).map_err(|e| vec![e])?;
        let mut errors = Vec::new();
        let mut glyphs = BTreeMap::new();
        for (id, (glyph, role)) in raw {
            match Ink::from_name(&role) {
                Some(ink) => {
                    glyphs.insert(id, (glyph, ink));
                }
                // check-text: not player text, a file's error for its author
                None => errors.push(ContentError::new(
                    file,
                    format!("icon \"{id}\": \"{role}\" is no palette role of the skin"),
                )),
            }
        }
        if !glyphs.contains_key(UNKNOWN) {
            // check-text: not player text, a file's error for its author
            errors.push(ContentError::new(
                file,
                format!("no \"{UNKNOWN}\" icon, which stands in for an icon with no row"),
            ));
        }
        if errors.is_empty() {
            Ok(GlyphSkin { glyphs })
        } else {
            Err(errors)
        }
    }

    /// The skin of the game's icon file ([`GLYPHS_FILE`]).
    pub fn load(bundle: &Bundle) -> Result<GlyphSkin, Vec<ContentError>> {
        // check-text: not player text, a file's error for its author
        let missing = || vec![ContentError::new(GLYPHS_FILE, "missing or not UTF-8")];
        let source = bundle.file(GLYPHS_FILE).ok_or_else(missing)?;
        Self::parse(&bundle.display_path(GLYPHS_FILE), &source)
    }

    /// The skin of the game's own icon file, read once: its public file,
    /// or the private one over it. A file that doesn't read gives a skin
    /// of `unknown` alone (a test reads the game's file).
    pub fn game() -> &'static GlyphSkin {
        static SKIN: OnceLock<GlyphSkin> = OnceLock::new();
        SKIN.get_or_init(|| {
            GlyphSkin::load(&crate::game().bundle()).unwrap_or_else(|_| GlyphSkin {
                glyphs: BTreeMap::from([(UNKNOWN.to_owned(), LAST_RESORT)]),
            })
        })
    }

    /// The glyph and role of icon `id`: the `unknown` row's for an id with
    /// none.
    pub fn glyph(&self, id: &str) -> (char, Ink) {
        // Every pet is one mark without its picture.
        let id = if is_face(id) { PAW } else { id };
        self.glyphs
            .get(id)
            .or_else(|| self.glyphs.get(UNKNOWN))
            .copied()
            .unwrap_or(LAST_RESORT)
    }

    /// Whether icon `id` has a row of its own.
    pub fn has(&self, id: &str) -> bool {
        self.glyphs.contains_key(id)
    }

    /// Every icon, by id.
    pub fn icons(&self) -> impl Iterator<Item = (&str, char, Ink)> + '_ {
        self.glyphs
            .iter()
            .map(|(id, &(glyph, ink))| (id.as_str(), glyph, ink))
    }
}

/// The pixels of a bar `cells` wide from column `x` of row `y`, half a
/// cell high in the row's middle, for cells `cell` pixels in size.
pub fn cell_bar(cell: (i32, i32), x: i32, y: i32, cells: i32) -> Rect {
    Rect::new(
        x * cell.0,
        y * cell.1 + cell.1 / 4,
        cells.max(0) * cell.0,
        (cell.1 / 2).max(1),
    )
}

/// `filled` of `of` of `w` pixels, cut down: full only when `filled`
/// reaches `of`.
fn filled_px(w: i32, filled: u32, of: u32) -> i32 {
    if of == 0 || w <= 0 {
        return 0;
    }
    let part = u64::from(filled.min(of)) * u64::try_from(w).unwrap_or(0) / u64::from(of);
    i32::try_from(part).unwrap_or(w)
}

impl Skin for GlyphSkin {
    fn frame(&self, kind: FrameKind, r: &Region, look: &Look, buf: &mut GlyphBuffer) {
        let ground = look.ink(Ink::Panel);
        buf.fill_rect(r.cells, Cell::new(' ', look.ink(Ink::Text), ground));
        if r.cells.w < 2 || r.cells.h < 2 {
            return;
        }
        let (style, edge) = match kind {
            FrameKind::Panel => (BoxStyle::Single, Ink::Edge),
            FrameKind::Card => (BoxStyle::Single, Ink::Ash),
            FrameKind::Active => (BoxStyle::Single, Ink::Lit),
            FrameKind::Modal => (BoxStyle::Double, Ink::Edge),
        };
        buf.draw_box(r.cells, style, look.ink(edge), ground);
    }

    fn bar(&self, at: PxRect, filled: u32, of: u32, ink: Ink, look: &Look, buf: &mut GlyphBuffer) {
        if at.is_empty() {
            return;
        }
        buf.add_overlay(Overlay::new(at, look.ink(Ink::Well), Layer::Under));
        let w = filled_px(at.w, filled, of);
        if w > 0 {
            let fill = Rect::new(at.x, at.y, w, at.h);
            buf.add_overlay(Overlay::new(fill, look.ink(ink), Layer::Under));
        }
    }

    fn pips(&self, at: PxRect, lit: u8, of: u8, ink: Ink, look: &Look, buf: &mut GlyphBuffer) {
        let side = at.h;
        if side <= 0 {
            return;
        }
        for i in 0..of {
            let x = at.x + i32::from(i) * (side + 1);
            if x + side > at.x + at.w {
                // cut: a rating's marks, no list.
                break;
            }
            let color = look.ink(if i < lit { ink } else { Ink::Well });
            buf.add_overlay(Overlay::new(
                Rect::new(x, at.y, side, side),
                color,
                Layer::Under,
            ));
        }
    }

    fn icon(&self, id: &str, ink: Option<Ink>, x: i32, y: i32, look: &Look, buf: &mut GlyphBuffer) {
        let (glyph, own) = self.glyph(id);
        buf.print_fg(
            x,
            y,
            glyph.encode_utf8(&mut [0; 4]),
            look.ink(ink.unwrap_or(own)),
        );
    }

    fn icon_in(&self, id: &str, ink: Option<Ink>, at: PxRect, look: &Look, buf: &mut GlyphBuffer) {
        if at.is_empty() {
            return;
        }
        let (cw, ch) = buf.spec().cell_px();
        let (x, y) = (at.x + at.w / 2, at.y + at.h / 2);
        self.icon(id, ink, x.div_euclid(cw), y.div_euclid(ch), look, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi::prelude::{ConsoleSpec, Rgb};

    fn skin() -> GlyphSkin {
        GlyphSkin::parse(GLYPHS_FILE, include_str!("../../../files/skin/glyphs.ron"))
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

    /// The rectangles drawn, with their colours.
    fn rects(buf: &mut GlyphBuffer) -> Vec<(Rect, Rgb)> {
        buf.seal();
        buf.overlays().iter().map(|o| (o.rect, o.color)).collect()
    }

    #[test]
    fn the_games_icon_file_reads_and_every_glyph_is_in_the_font() {
        let skin = GlyphSkin::load(&crate::game().bundle()).unwrap_or_else(|e| panic!("{e:?}"));
        let data = crate::game().data().unwrap_or_else(|e| panic!("{e:?}"));
        for (id, glyph, _) in skin.icons() {
            assert!(data.font.draws(glyph), "{id}: {glyph:?} isn't in the font");
        }
        assert_eq!(skin.glyph("no such icon"), skin.glyph(UNKNOWN));
    }

    #[test]
    fn a_bad_role_and_a_missing_unknown_are_both_named() {
        let errors = GlyphSkin::parse("g.ron", r#"{ "coins": ('$', "magenta") }"#).unwrap_err();
        let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
        assert_eq!(text.len(), 2, "{text:?}");
        assert!(text[0].contains("magenta"), "{text:?}");
        assert!(text[1].contains(UNKNOWN), "{text:?}");
        assert!(GlyphSkin::parse("g.ron", "{ oops").is_err());
    }

    #[test]
    fn a_bar_fills_its_part_from_the_left_and_never_early() {
        let (skin, look) = (skin(), look());
        let at = Rect::new(8, 16, 100, 4);
        let well = look.ink(Ink::Well);
        let moss = look.ink(Ink::Moss);
        for (filled, of, want) in [
            (0, 10, None),
            (1, 3, Some(33)),
            (999, 1000, Some(99)),
            (1000, 1000, Some(100)),
            (5000, 1000, Some(100)),
            (5, 0, None),
        ] {
            let mut buf = buffer();
            skin.bar(at, filled, of, Ink::Moss, &look, &mut buf);
            let mut want_rects = vec![(at, well)];
            want_rects.extend(want.map(|w| (Rect::new(8, 16, w, 4), moss)));
            assert_eq!(rects(&mut buf), want_rects, "{filled}/{of}");
        }
        let mut buf = buffer();
        skin.bar(Rect::new(0, 0, 0, 4), 1, 1, Ink::Moss, &look, &mut buf);
        assert_eq!(rects(&mut buf), Vec::new());
    }

    #[test]
    fn pips_light_the_first_and_stop_at_the_edge() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        skin.pips(Rect::new(10, 20, 23, 5), 2, 5, Ink::Ochre, &look, &mut buf);
        let (ochre, well) = (look.ink(Ink::Ochre), look.ink(Ink::Well));
        assert_eq!(
            rects(&mut buf),
            [
                (Rect::new(10, 20, 5, 5), ochre),
                (Rect::new(16, 20, 5, 5), ochre),
                (Rect::new(22, 20, 5, 5), well),
                (Rect::new(28, 20, 5, 5), well),
            ],
            "the fifth would cross the right edge"
        );
    }

    #[test]
    fn frames_are_square_and_a_modals_is_double() {
        let (skin, look) = (skin(), look());
        let r = Region::new(Rect::new(1, 1, 6, 4), (8, 16));
        let corners = |buf: &GlyphBuffer| -> String {
            [(1, 1), (6, 1), (1, 4), (6, 4), (3, 1), (1, 2)]
                .iter()
                .filter_map(|&(x, y)| buf.get(x, y))
                .map(|c| c.glyph)
                .collect()
        };
        let mut buf = buffer();
        skin.frame(FrameKind::Panel, &r, &look, &mut buf);
        assert_eq!(corners(&buf), "┌┐└┘─│");
        assert_eq!(buf.get(3, 2).map(|c| c.bg), Some(look.ink(Ink::Panel)));
        assert_eq!(buf.get(1, 1).map(|c| c.fg), Some(look.ink(Ink::Edge)));
        let mut buf = buffer();
        skin.frame(FrameKind::Modal, &r, &look, &mut buf);
        assert_eq!(corners(&buf), "╔╗╚╝═║");
        let mut buf = buffer();
        skin.frame(FrameKind::Active, &r, &look, &mut buf);
        assert_eq!(buf.get(1, 1).map(|c| c.fg), Some(look.ink(Ink::Lit)));
        let mut buf = buffer();
        let thin = Region::new(Rect::new(0, 0, 5, 1), (8, 16));
        skin.frame(FrameKind::Card, &thin, &look, &mut buf);
        assert_eq!(buf.get(0, 0).map(|c| c.glyph), Some(' '));
    }

    #[test]
    fn an_icon_is_its_glyph_in_its_ink_or_the_one_asked() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        let (glyph, own) = skin.glyph("coins");
        skin.icon("coins", None, 2, 3, &look, &mut buf);
        skin.icon("coins", Some(Ink::Danger), 4, 3, &look, &mut buf);
        skin.icon("no such icon", None, 6, 3, &look, &mut buf);
        let cell = |x| buf.get(x, 3).map(|c| (c.glyph, c.fg));
        assert_eq!(cell(2), Some((glyph, look.ink(own))));
        assert_eq!(cell(4), Some((glyph, look.ink(Ink::Danger))));
        let (unknown, ink) = skin.glyph(UNKNOWN);
        assert_eq!(cell(6), Some((unknown, look.ink(ink))));
    }

    #[test]
    fn an_icon_in_pixels_is_its_glyph_in_the_middle_cell() {
        let (skin, look) = (skin(), look());
        let mut buf = buffer();
        // Three cells by three, from cell (2, 1): the middle is cell (3, 2).
        skin.icon_in("coins", None, Rect::new(16, 16, 24, 48), &look, &mut buf);
        skin.icon_in("coins", None, Rect::new(0, 0, 0, 0), &look, &mut buf);
        let (glyph, _) = skin.glyph("coins");
        assert_eq!(buf.get(3, 2).map(|c| c.glyph), Some(glyph));
        assert_eq!(buf.get(0, 0).map(|c| c.glyph), Some(' '));
    }

    #[test]
    fn a_target_is_a_hit_over_the_regions_pixels() {
        let mut buf = buffer();
        let r = Region::new(Rect::new(2, 1, 4, 2), (8, 16));
        crate::skin::target(&mut buf, &r, crate::skin::widget::CARD, 7);
        let hit = buf.hit_at(20, 20).unwrap_or_else(|| panic!("no hit"));
        assert_eq!((hit.widget, hit.item), (crate::skin::widget::CARD, 7));
        assert_eq!(hit.rect, Rect::new(16, 16, 32, 32));
        assert!(buf.hit_at(15, 16).is_none());
    }
}
