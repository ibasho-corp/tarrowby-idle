//! Graphics are a skin (architecture §13.6, ADR-0008): pages build plain
//! views, and a [`Skin`] paints them. This module holds what every skin
//! shares: the palette's roles ([`Ink`]), resolved once per frame into a
//! [`Look`]; the kinds of frame ([`FrameKind`]); the widget keys painters
//! record their hits with ([`widget`]); and the [`Skin`] trait's
//! primitives, which [`glyph::GlyphSkin`] paints with the font's glyphs,
//! pixel rectangles and the palette, and [`picture::PictureSkin`] with
//! the pictures `files/skin/icons.ron` names, the glyph skin's for the
//! rest. [`chosen`] picks one from the game's files, and every screen
//! paints with [`of`] its data's.
//!
//! Colour is never the only cue: a quality band's colour goes with the
//! number in the detail, a locked card with its words.

pub mod glyph;
pub mod picture;

use std::cell::RefCell;
use std::sync::Arc;

use rules::Content;
use shuyi::prelude::{ContentError, Ctx, EngineColor, GlyphBuffer, Rect, Rgb};
use shuyi::ui::frame::{Palette, PxRect, WidgetKey};

use crate::Data;
use crate::shell::layout::Region;
use glyph::GlyphSkin;
use picture::PictureSkin;

/// A role of the palette (`files/palette.ron`): what a thing is drawn as,
/// never a colour written in code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ink {
    /// Living green: growth, gathering, a good outcome.
    Moss,
    /// Wood brown: frames of crafting, the homestead.
    Bark,
    /// Cold grey-blue: metal, tools, smithing.
    Iron,
    /// Warm pale: the main text on dark ground.
    Parchment,
    /// Burnt grey: what is spent, locked or unknown.
    Ash,
    /// Earthy yellow: coins, highlights, the active action.
    Ochre,
    /// Quality below 20.
    QlGrey,
    /// Quality 20 to 40.
    QlGreen,
    /// Quality 40 to 60.
    QlBlue,
    /// Quality 60 to 80.
    QlPurple,
    /// Quality 80 to 95.
    QlOrange,
    /// Quality 95 and over.
    QlGold,
    /// The empty part of a bar or a pip: a dark well.
    Well,
    /// The screen's ground (the engine's `background`).
    Ground,
    /// A panel's inside (the engine's `panel`).
    Panel,
    /// A frame's edge (the engine's `border`).
    Edge,
    /// Plain text (the engine's `text`).
    Text,
    /// Quiet text (the engine's `text_dim`).
    Dim,
    /// What is lit: the running card's frame, what the pointer is over
    /// (the engine's `focus`).
    Lit,
    /// Danger: a wound, a breaking tool (the engine's `warning`).
    Danger,
}

impl Ink {
    /// Every role, in order.
    pub const ALL: [Ink; 20] = [
        Ink::Moss,
        Ink::Bark,
        Ink::Iron,
        Ink::Parchment,
        Ink::Ash,
        Ink::Ochre,
        Ink::QlGrey,
        Ink::QlGreen,
        Ink::QlBlue,
        Ink::QlPurple,
        Ink::QlOrange,
        Ink::QlGold,
        Ink::Well,
        Ink::Ground,
        Ink::Panel,
        Ink::Edge,
        Ink::Text,
        Ink::Dim,
        Ink::Lit,
        Ink::Danger,
    ];

    /// The quality bands' inks, lowest first ([`ql_band`]).
    pub const QL_BANDS: [Ink; 6] = [
        Ink::QlGrey,
        Ink::QlGreen,
        Ink::QlBlue,
        Ink::QlPurple,
        Ink::QlOrange,
        Ink::QlGold,
    ];

    /// Its name in the palette file.
    // check-text: not player text, the palette file's colour names
    pub const fn name(self) -> &'static str {
        match self {
            Ink::Moss => "moss",
            Ink::Bark => "bark",
            Ink::Iron => "iron",
            Ink::Parchment => "parchment",
            Ink::Ash => "ash",
            Ink::Ochre => "ochre",
            Ink::QlGrey => "ql_grey",
            Ink::QlGreen => "ql_green",
            Ink::QlBlue => "ql_blue",
            Ink::QlPurple => "ql_purple",
            Ink::QlOrange => "ql_orange",
            Ink::QlGold => "ql_gold",
            Ink::Well => "well",
            Ink::Ground => "background",
            Ink::Panel => "panel",
            Ink::Edge => "border",
            Ink::Text => "text",
            Ink::Dim => "text_dim",
            Ink::Lit => "focus",
            Ink::Danger => "warning",
        }
    }

    /// The role named `name` in the palette file, if one is.
    pub fn from_name(name: &str) -> Option<Ink> {
        Ink::ALL.iter().copied().find(|ink| ink.name() == name)
    }

    /// The ink of a quality's band.
    pub fn of_ql(raw: u32) -> Ink {
        Ink::QL_BANDS[usize::from(ql_band(raw))]
    }
}

/// The band of a quality from raw ten-thousandths (`fmt::QL_SCALE`): 0
/// below 20, 1 from 20, 2 from 40, 3 from 60, 4 from 80, 5 from 95.
pub fn ql_band(raw: u32) -> u8 {
    const FROM: [u32; 5] = [200_000, 400_000, 600_000, 800_000, 950_000];
    let band = FROM.iter().filter(|&&from| raw >= from).count();
    u8::try_from(band).unwrap_or(5)
}

/// The palette's roles as colours, read once for a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    colors: [Rgb; Ink::ALL.len()],
}

impl Look {
    /// Every role's colour from `palette`, or the names of those it lacks.
    pub fn from_palette(palette: &Palette) -> Result<Look, Vec<&'static str>> {
        let missing: Vec<&'static str> = Ink::ALL
            .iter()
            .filter(|ink| palette.lookup(ink.name()).is_none())
            .map(|ink| ink.name())
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        Ok(Self::lenient(palette))
    }

    /// The game's look: [`from_palette`](Self::from_palette) of its
    /// palette, a role it lacks drawn in the engine's text colour (a test
    /// checks the game's palette has every role).
    pub fn of(ctx: &Ctx<Data>) -> Look {
        Self::lenient(&ctx.palette)
    }

    /// Every role's colour, the engine's text colour for one `palette`
    /// lacks.
    fn lenient(palette: &Palette) -> Look {
        let text = palette.engine(EngineColor::Text);
        Look {
            colors: Ink::ALL.map(|ink| palette.lookup(ink.name()).unwrap_or(text)),
        }
    }

    /// The colour of `ink`.
    pub fn ink(&self, ink: Ink) -> Rgb {
        self.colors[ink as usize]
    }
}

/// The kinds of frame a skin draws around a region: square, never
/// rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameKind {
    /// A panel: a page's part, the sidebar.
    Panel,
    /// A card or a slot: quieter than a panel.
    Card,
    /// What is running: a card, a recipe's detail (`focus` in the files).
    Active,
    /// A modal over the page: a double edge.
    Modal,
}

impl FrameKind {
    /// Every kind, in order.
    pub const ALL: [FrameKind; 4] = [
        FrameKind::Panel,
        FrameKind::Card,
        FrameKind::Active,
        FrameKind::Modal,
    ];

    /// Its name in `files/skin/icons.ron`'s `frames`.
    // check-text: not player text, the icon file's names of frames
    pub const fn name(self) -> &'static str {
        match self {
            FrameKind::Panel => "panel",
            FrameKind::Card => "card",
            FrameKind::Active => "focus",
            FrameKind::Modal => "modal",
        }
    }

    /// The kind named `name` in the icon file, if one is.
    pub fn from_name(name: &str) -> Option<FrameKind> {
        FrameKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.name() == name)
    }
}

/// The widget keys painters record their hits with
/// (`GlyphBuffer::hit`), one per kind of thing the pointer can land on;
/// the hit's item says which one.
pub mod widget {
    use shuyi::ui::frame::WidgetKey;

    /// A sidebar row: a page.
    pub const SIDEBAR: WidgetKey = WidgetKey(1);
    /// A page's tab.
    pub const TAB: WidgetKey = WidgetKey(2);
    /// An action card.
    pub const CARD: WidgetKey = WidgetKey(3);
    /// A recipe row of a workbench.
    pub const RECIPE: WidgetKey = WidgetKey(4);
    /// A bank slot.
    pub const SLOT: WidgetKey = WidgetKey(5);
    /// A button.
    pub const BUTTON: WidgetKey = WidgetKey(6);
    /// A shop's offer.
    pub const OFFER: WidgetKey = WidgetKey(7);
    /// A modal's own area or row.
    pub const MODAL: WidgetKey = WidgetKey(8);
    /// A toast.
    pub const TOAST: WidgetKey = WidgetKey(9);
    /// A creature to fight.
    pub const CREATURE: WidgetKey = WidgetKey(10);
    /// The header and its active strip.
    pub const HEADER: WidgetKey = WidgetKey(11);
    /// A scroll bar's arrows and track (`shell::scroll::item`).
    pub const SCROLL: WidgetKey = WidgetKey(12);
}

/// The cells an icon painted at a cell ([`Skin::icon`]) may cover: two
/// columns and one row, a 16-pixel picture at the console's 8 × 16 cells.
/// A painter leaves them free; the glyph skin uses the first.
pub const ICON_CELLS: (i32, i32) = (2, 1);

/// What a skin paints with. The glyph skin paints with the font and
/// pixel rectangles; the picture skin (ticket 0501) swaps in sprites where
/// it has them and falls back to the glyph skin's. The shell (ticket 0403)
/// adds the painting of its whole view on top of these.
pub trait Skin {
    /// A square frame of `kind` around `r`, its inside cleared to the
    /// panel's ground.
    fn frame(&self, kind: FrameKind, r: &Region, look: &Look, buf: &mut GlyphBuffer);

    /// A bar over the pixels `at`, `filled` of `of` of it in `ink` from
    /// the left and the rest a well; under the glyphs, so a label prints
    /// over it. Nothing of `of` is an empty bar.
    fn bar(&self, at: PxRect, filled: u32, of: u32, ink: Ink, look: &Look, buf: &mut GlyphBuffer);

    /// `of` square pips left to right in the pixels `at`, as tall as it,
    /// the first `lit` in `ink` and the rest wells (star ratings, mastery
    /// marks): only as many as fit.
    fn pips(&self, at: PxRect, lit: u8, of: u8, ink: Ink, look: &Look, buf: &mut GlyphBuffer);

    /// The icon `id` with its top-left cell at `(x, y)`, in `ink` or its
    /// own, over at most [`ICON_CELLS`] cells.
    fn icon(&self, id: &str, ink: Option<Ink>, x: i32, y: i32, look: &Look, buf: &mut GlyphBuffer);

    /// The icon `id` as big as it fits in the pixels `at`, centred (a
    /// bank slot, a card's corner), in `ink` or its own: a picture at the
    /// largest whole zoom that fits, a glyph in the cell at the middle.
    fn icon_in(&self, id: &str, ink: Option<Ink>, at: PxRect, look: &Look, buf: &mut GlyphBuffer);
}

/// The skin the game paints with, chosen at start from its files: the
/// picture skin when `files/skin/icons.ron` names a picture (the private
/// files' copy, with the bought art), else the glyph skin. Every problem
/// of either icon file, by file and line.
pub fn chosen(data: &Data) -> Result<Box<dyn Skin + Send + Sync>, Vec<ContentError>> {
    let glyph = GlyphSkin::load(&data.bundle)?;
    match PictureSkin::load(glyph.clone(), &data.bundle, &data.images)? {
        Some(picture) => Ok(Box::new(picture)),
        None => Ok(Box::new(glyph)),
    }
}

/// A skin as the screens hold it.
pub type SharedSkin = Arc<dyn Skin + Send + Sync>;

thread_local! {
    /// The skin last given by [`of`], with the content it came with: a
    /// game's data builds its own, so another's (or a reloaded one's)
    /// chooses again.
    static LAST: RefCell<Option<(Arc<Content>, SharedSkin)>> = const { RefCell::new(None) };
}

/// The skin of `data`'s files ([`chosen`]), chosen once and kept while its
/// content is the same. Icon files that don't read (a test of the game's
/// files names their problems) paint with glyphs.
pub fn of(data: &Data) -> SharedSkin {
    LAST.with_borrow_mut(|last| {
        if let Some((content, skin)) = last
            && Arc::ptr_eq(content, &data.own)
        {
            return skin.clone();
        }
        let skin: SharedSkin = match chosen(data) {
            Ok(skin) => skin.into(),
            Err(_) => Arc::new(GlyphSkin::game().clone()),
        };
        *last = Some((data.own.clone(), skin.clone()));
        skin
    })
}

/// The icon `id` as big as fits in the `cells` of a console whose cells
/// are `cell` pixels ([`Skin::icon_in`]).
pub fn icon_over(
    skin: &dyn Skin,
    id: &str,
    ink: Option<Ink>,
    cells: Rect,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let at = Region::new(cells, buf.spec().cell_px()).px();
    skin.icon_in(id, ink, at, look, buf);
}

/// Records `r` as `widget`'s `item` for the pointer (`buf.hit`): every
/// painter does it for each thing it paints that a click reaches.
pub fn target(buf: &mut GlyphBuffer, r: &Region, widget: WidgetKey, item: u32) {
    buf.hit(r.px(), widget, item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_its_own_name() {
        for (i, ink) in Ink::ALL.iter().enumerate() {
            assert_eq!(*ink as usize, i, "ALL is in declaration order");
            assert_eq!(Ink::from_name(ink.name()), Some(*ink));
        }
        assert_eq!(Ink::from_name("magenta"), None);
    }

    #[test]
    fn quality_bands_change_at_20_40_60_80_and_95() {
        let at = |ql: u32| ql_band(ql * 10_000);
        assert_eq!(
            [0, 19, 20, 39, 40, 59, 60, 79, 80, 94, 95, 100].map(at),
            [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]
        );
        assert_eq!(ql_band(199_999), 0);
        assert_eq!(ql_band(u32::MAX), 5);
        assert_eq!(Ink::of_ql(712_000), Ink::QlPurple);
        assert_eq!(Ink::of_ql(0), Ink::QlGrey);
        assert_eq!(Ink::of_ql(990_000), Ink::QlGold);
    }

    #[test]
    fn the_games_palette_has_every_role_and_no_two_bands_share_a_colour() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let look = Look::from_palette(&ctx.palette).unwrap_or_else(|m| panic!("{m:?}"));
        assert_eq!(look, Look::of(&ctx));
        let bands: std::collections::BTreeSet<Rgb> =
            Ink::QL_BANDS.iter().map(|&ink| look.ink(ink)).collect();
        assert_eq!(bands.len(), Ink::QL_BANDS.len());
        assert_ne!(look.ink(Ink::Well), look.ink(Ink::Moss));
    }

    #[test]
    fn a_palette_without_a_role_is_named() {
        let def = shuyi::assets::palette::PaletteDef::from_source(
            "palette.ron",
            include_str!("../../files/palette.ron"),
            &[],
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let mut colors = def.colors.clone();
        colors.remove("moss");
        let palette = Palette::new::<EngineColor>(&shuyi::assets::palette::PaletteDef::new(colors))
            .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(Look::from_palette(&palette), Err(vec!["moss"]));
    }
}
