//! Graphics are a skin (architecture §13.6, ADR-0008): pages build plain
//! views, and a [`Skin`] paints them in the look of `docs/design/look.md`,
//! the workshop by lamplight.
//!
//! # Painting a page: use these, invent nothing
//!
//! A painter opens a [`kit::Kit`] on the skin, the look and the buffer
//! (`let mut kit = Kit::new(skin, look, buf);`) and draws in console
//! pixels. Every primitive, in a line:
//!
//! - **Letters** ([`Face`]): `Title` 88 the game's name · `Display` 44 a page's name · `Head` 30 a
//!   modal's or a picked item's name, whole levels · `Name` 22 a card's
//!   name, a gain · `Action` 18 buttons, tabs · `Body` 17 numbers and
//!   sentences · `Note` 15 labels, hints.
//! - [`kit::Kit::text`] / `text_right` / `text_center`: a line, from its
//!   top; `text_on_scene`: outlined, over a picture; `text_wrapped`: a
//!   paragraph, says its height; `fitted`: cut to a width with an
//!   ellipsis; `width`: how wide.
//! - [`kit::Kit::fact`]: a quiet label at the left, its value at the
//!   right: every number on a page says what it is.
//! - [`kit::Kit::section`]: a group's name and a rule to the right edge.
//! - **Materials**: `bench` oak, under a page · `strap` dark hide, the
//!   shell · [`kit::Kit::patch`] leather, a thing to start or a panel
//!   ([`Patch`]: `Plain`, `Rest`, `Running`, `Locked`) · `vellum` what is
//!   being read · `drawer` a copper frame on dark, holding trays · `window`
//!   the same frame round a picture · `rail` the shell's copper edge ·
//!   `rule` a quiet line.
//! - [`kit::Kit::tray`]: the dark recess every item icon sits in, its rim
//!   the item's rarity ([`Rim`]: `Common`, `Rare`, `Masterwork`,
//!   `Fabled`, `Empty`, `Picked`).
//! - [`kit::Kit::icon`]: an icon, as big as fits; `item`: a tray and the
//!   icon in it.
//! - [`kit::Kit::portrait`]: a fighter before its place; `coins`: a price in
//!   coins; `padlock`: what is locked.
//! - [`kit::Kit::need`]: something needed, a link to where it is had, the
//!   only way one is painted ([`need`]); `need_line`, `need_tray`, `need_hit`.
//! - [`kit::Kit::pet`]: a pet, whole or its shape alone; `pose_of`: how it
//!   holds itself now.
//! - [`kit::Kit::quality`]: the struck hallmark and the number beside it.
//! - [`kit::Kit::button`] ([`Press`]: `Main`, `Quiet`, `Danger`, `Off`): a button,
//!   its hit, hover and pressed look; `button_width`: how wide its words
//!   need. `tag`: a strap, lit or not; `tabs`: a row of them with hits.
//! - **Bars** ([`Tone`]): `Work` molten, only for what is running now ·
//!   `Kept` verdigris, for what stays · `Wound` · [`kit::Kit::bar`] in a
//!   groove, `line` two pixels under a name; `pips` a rating in studs.
//! - [`kit::Kit::scene`]: a page's painted place; `lamp`, `glow`: light,
//!   which means *running* or *picked* and nothing else.
//! - `sheen`, `outline`: what the pointer is over. The shell
//!   lights every hit by itself: a page only records its hits.
//! - [`motion`]: `rise`, `fade`, `flicker`, `pulse`, `ease_out`, from ticks
//!   alone.
//! - **Space** ([`space`]): `S1` 4, `S2` 8, `S3` 16, `S4` 24; `MARGIN` a
//!   page's edge, `GAP` between cards, `PAD` inside a patch. Positions are
//!   even: an art pixel is two console pixels.
//!
//! This module holds what every skin shares: the palette's roles
//! ([`Ink`]), read once a frame into a [`Look`] with the letters
//! ([`Type`]); the kinds of frame ([`FrameKind`]) of painters that still
//! draw in cells; the widget keys of hits ([`widget`]); and the [`Skin`]
//! trait, which [`glyph::GlyphSkin`] paints with glyphs and flat shapes
//! and [`picture::PictureSkin`] with the pictures of `files/skin/`.
//! [`chosen`] picks one from the game's files, and every screen paints
//! with [`of`] its data's.
//!
//! Colour is never the only cue: a quality band's colour goes with its
//! number, a locked card with its words.

pub mod art;
pub mod glyph;
pub mod ground;
pub mod kit;
pub mod laid;
pub mod letters;
pub mod measure;
pub mod motion;
pub mod need;
pub mod pets;
pub mod picture;
pub mod place;
pub mod roadmap;
pub mod space;
pub mod yard;

use std::cell::RefCell;
use std::sync::Arc;

use rules::Content;
use shuyi::assets::image::Picture;
use shuyi::prelude::{ContentError, Ctx, EngineColor, GlyphBuffer, Rect, Rgb};
use shuyi::ui::frame::{Palette, PxRect, WidgetKey};

use crate::Data;
use crate::shell::layout::Region;
use crate::view::HoverRef;
pub use art::{Art, Piece};
use glyph::GlyphSkin;
pub use kit::{Kit, Patch, Portrait, Press, Rim, Tone};
pub use letters::{Face, Type};
use picture::PictureSkin;

/// Declares the palette's roles, each with its name in the palette file.
macro_rules! inks {
    ($($(#[$doc:meta])* $role:ident: $name:literal,)*) => {
        /// A role of the palette (`files/palette.ron`): what a thing is drawn
        /// as, never a colour written in code. The values and what each is
        /// for are `docs/design/look.md`'s.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Ink {
            $($(#[$doc])* $role,)*
        }

        impl Ink {
            /// Every role, in order.
            pub const ALL: [Ink; [$($name),*].len()] = [$(Ink::$role),*];

            /// Its name in the palette file.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Ink::$role => $name,)*
                }
            }
        }
    };
}

// check-text: not player text, the palette file's colour names
inks! {
    /// Growth, a gain, a good outcome (verdigris).
    Moss: "moss",
    /// Wood: crafting, the homestead.
    Bark: "bark",
    /// Metal: tools, smithing.
    Iron: "iron",
    /// Cream: names and values, the main text on dark.
    Parchment: "parchment",
    /// What is spent, locked or unknown.
    Ash: "ash",
    /// Flame: what is running or picked, and coins.
    Ochre: "ochre",
    /// Quality below 20: pewter.
    QlGrey: "ql_grey",
    /// Quality 20 to 40: verdigris.
    QlGreen: "ql_green",
    /// Quality 40 to 60: blued steel.
    QlBlue: "ql_blue",
    /// Quality 60 to 80: amethyst.
    QlPurple: "ql_purple",
    /// Quality 80 to 95: copper.
    QlOrange: "ql_orange",
    /// Quality 95 and over: gold.
    QlGold: "ql_gold",
    /// The empty part of a bar or a pip: a dark groove.
    Well: "well",
    /// The bench under every page (the engine's `background`).
    Ground: "background",
    /// Leather: a patch's inside (the engine's `panel`).
    Panel: "panel",
    /// A frame's edge, a rule (the engine's `border`).
    Edge: "border",
    /// Plain text (the engine's `text`).
    Text: "text",
    /// Quiet text: labels, hints (the engine's `text_dim`).
    Dim: "text_dim",
    /// What is lit: the running card's frame, what the pointer is over (the engine's `focus`).
    Lit: "focus",
    /// Rust: blocked, a wound, a breaking tool (the engine's `warning`).
    Danger: "warning",
    /// Secondary values and names on dark.
    Tan: "tan",
    /// The game's name, a heading in copper.
    Copper: "copper",
    /// The shadow under everything: outlines, gaps.
    Shade: "shade",
    /// The shell's dark strap: the sidebar and the header.
    Hide: "hide",
    /// The strap a chosen row or tab is on.
    Tag: "tag",
    /// The pale sheet of what is being read.
    Vellum: "vellum",
    /// Text on vellum, and on a copper button.
    Script: "script",
    /// Quiet text on vellum.
    ScriptDim: "script_dim",
    /// Prices on vellum.
    ScriptCoin: "script_coin",
    /// What is wrong, on vellum.
    ScriptDanger: "script_danger",
    /// A rule on vellum.
    ScriptRule: "script_rule",
    /// The main button's copper face.
    Button: "button",
    /// The other buttons' leather face.
    ButtonQuiet: "button_quiet",
    /// The face of a button that can't be pressed.
    ButtonOff: "button_off",
    /// The light on a main button's letters.
    Glint: "glint",
    /// Work's bar: its white-hot end.
    HeatTip: "heat_tip",
    /// Work's bar, from its top: the brightest band.
    Heat1: "heat_1",
    /// Work's bar, its second band.
    Heat2: "heat_2",
    /// Work's bar, its third band.
    Heat3: "heat_3",
    /// Work's bar, its foot.
    Heat4: "heat_4",
    /// A kept meter, from its top: the brightest band.
    Grow1: "grow_1",
    /// A kept meter, its second band.
    Grow2: "grow_2",
    /// A kept meter, its third band.
    Grow3: "grow_3",
    /// A kept meter, its foot.
    Grow4: "grow_4",
    /// A wound's bar, from its top: the brightest band.
    Wound1: "wound_1",
    /// A wound's bar, its second band.
    Wound2: "wound_2",
    /// A wound's bar, its third band.
    Wound3: "wound_3",
    /// A wound's bar, its foot.
    Wound4: "wound_4",
    /// How many gold coins.
    CoinGold: "coin_gold",
    /// A gold coin's face.
    CoinGoldFace: "coin_gold_face",
    /// Its shaded side, and its mark.
    CoinGoldDark: "coin_gold_dark",
    /// How many silver coins.
    CoinSilver: "coin_silver",
    /// A silver coin's face.
    CoinSilverFace: "coin_silver_face",
    /// Its shaded side, and its mark.
    CoinSilverDark: "coin_silver_dark",
    /// How many copper coins.
    CoinCopper: "coin_copper",
    /// A copper coin's face.
    CoinCopperFace: "coin_copper_face",
    /// Its shaded side.
    CoinCopperDark: "coin_copper_dark",
    /// How many gold coins, on vellum.
    ScriptGold: "script_gold",
    /// How many silver coins, on vellum.
    ScriptSilver: "script_silver",
    /// How many copper coins, on vellum.
    ScriptCopper: "script_copper",
}

impl Ink {
    /// The quality bands' inks, lowest first ([`ql_band`]).
    pub const QL_BANDS: [Ink; 6] = [
        Ink::QlGrey,
        Ink::QlGreen,
        Ink::QlBlue,
        Ink::QlPurple,
        Ink::QlOrange,
        Ink::QlGold,
    ];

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
    rules::Ql(raw).band().0
}

/// What a frame is painted with: the palette's roles as colours, the
/// letters ([`Type`]), what the pointer is on, and the time that moves
/// what moves ([`motion`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    colors: [Rgb; Ink::ALL.len()],
    letters: Arc<Type>,
    pointer: Option<(HoverRef, bool)>,
    now: u64,
    still: bool,
}

/// The one moment a still look shows: the tool raised, the lights nearly
/// full.
const STILL_AT: u64 = 72;

impl Look {
    /// Every role's colour from `palette`, or the names of those it lacks;
    /// with no letters but the console's.
    pub fn from_palette(palette: &Palette) -> Result<Look, Vec<&'static str>> {
        let missing: Vec<&'static str> = Ink::ALL
            .iter()
            .filter(|ink| palette.lookup(ink.name()).is_none())
            .map(|ink| ink.name())
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        Ok(Self::lenient(palette, Arc::default()))
    }

    /// The game's look: its palette, a role it lacks drawn in the engine's
    /// text colour (a test checks the game's palette has every role), and
    /// its letters.
    pub fn of(ctx: &Ctx<Data>) -> Look {
        Self::lenient(&ctx.palette, chosen_once(&ctx.game).letters)
    }

    /// Every role's colour, the engine's text colour for one `palette`
    /// lacks.
    fn lenient(palette: &Palette, letters: Arc<Type>) -> Look {
        let text = palette.engine(EngineColor::Text);
        Look {
            colors: Ink::ALL.map(|ink| palette.lookup(ink.name()).unwrap_or(text)),
            letters,
            pointer: None,
            now: 0,
            still: false,
        }
    }

    /// The same, the pointer over `hover` and holding it down if `held`.
    #[must_use]
    pub fn pointed(mut self, hover: Option<HoverRef>, held: bool) -> Look {
        self.pointer = hover.map(|h| (h, held));
        self
    }

    /// The same at `now`, in ticks (60 a second).
    #[must_use]
    pub fn at(mut self, now: u64) -> Look {
        self.now = now;
        self
    }

    /// The colour of `ink`.
    pub fn ink(&self, ink: Ink) -> Rgb {
        self.colors[ink as usize]
    }

    /// The game's letters.
    pub fn letters(&self) -> &Type {
        &self.letters
    }

    /// The time in ticks, for what moves by itself: one moment of it, for a
    /// player who wants less movement.
    pub fn now(&self) -> u64 {
        if self.still { STILL_AT } else { self.now }
    }

    /// The same for a player who wants less movement, if `still`.
    #[must_use]
    pub fn still(mut self, still: bool) -> Look {
        self.still = still;
        self
    }

    /// Whether the player wants less movement.
    pub fn is_still(&self) -> bool {
        self.still
    }

    /// What the pointer is over.
    pub fn over(&self) -> Option<HoverRef> {
        self.pointer.map(|(over, _)| over)
    }

    /// How `widget`'s `item` is touched.
    pub fn touch(&self, widget: WidgetKey, item: u32) -> Touch {
        match self.pointer {
            Some((over, held)) if over.widget == widget.0 && over.item == item => {
                if held {
                    Touch::Down
                } else {
                    Touch::Over
                }
            }
            _ => Touch::Rest,
        }
    }
}

/// How the pointer touches a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Touch {
    /// It is elsewhere.
    #[default]
    Rest,
    /// It is over it.
    Over,
    /// It holds it down.
    Down,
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
    /// The guide's note (`shell::guide::item`).
    pub const GUIDE: WidgetKey = WidgetKey(13);
    /// The roads: a place on the map, what is on the road picked's sheet, a
    /// road's tag on another page (`pages::roads::item`).
    pub const ROAD: WidgetKey = WidgetKey(14);
    /// A pet: beside the work, or a tile (`pages::collection::item`).
    pub const PET: WidgetKey = WidgetKey(23);
    /// What stands or walks in the homestead's yard (`pages::yard`).
    pub const YARD: WidgetKey = WidgetKey(27);
    /// The homestead's buttons (`pages::homestead::item`).
    pub const HOMESTEAD: WidgetKey = WidgetKey(18);
    /// A place on the combat page's path.
    pub const PLACE: WidgetKey = WidgetKey(16);
    /// The pits, the jars and the medicine bag (`pages::loads::item`,
    /// `pages::bag::item`).
    pub const CLOTH: WidgetKey = WidgetKey(19);
    /// The grove: a place, its words, its button, a wood
    /// (`pages::grove::item`).
    pub const GROVE: WidgetKey = WidgetKey(26);
    /// A find's card (`shell::finds::hit`), and what is picked of rare
    /// material.
    pub const FIND: WidgetKey = WidgetKey(24);
    /// Anything on the ranch's pens (`pages::ranch::item`).
    pub const RANCH: WidgetKey = WidgetKey(22);
    /// Something needed, on any page: its item says what
    /// (`pages::need::Want::hit`), and the shell goes to where it is had.
    pub const NEED: WidgetKey = WidgetKey(28);
    /// A thing's name that leads to its page of the Almanac
    /// (`pages::almanac::Entry::hit`).
    pub const ALMANAC: WidgetKey = WidgetKey(29);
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

    /// The look's own pieces, if the files have them ([`kit::Kit`] draws
    /// flat shapes in the palette's roles without them).
    fn art(&self) -> Option<&Art> {
        None
    }

    /// The picture of icon `id`, if it has one.
    fn picture_of(&self, _id: &str) -> Option<Picture> {
        None
    }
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

/// What the files of one content paint with.
#[derive(Clone)]
struct Chosen {
    skin: SharedSkin,
    letters: Arc<Type>,
}

thread_local! {
    /// What [`chosen_once`] last gave, with the content it came with: a
    /// game's data builds its own, so another's (or a reloaded one's)
    /// chooses again.
    static LAST: RefCell<Option<(Arc<Content>, Chosen)>> = const { RefCell::new(None) };
}

/// The skin ([`chosen`]) and the letters of `data`'s files, chosen once
/// and kept while its content is the same. Icon files that don't read (a
/// test of the game's files names their problems) paint with glyphs, and
/// fonts that don't, with the console's.
fn chosen_once(data: &Data) -> Chosen {
    LAST.with_borrow_mut(|last| {
        if let Some((content, chosen)) = last
            && Arc::ptr_eq(content, &data.own)
        {
            return chosen.clone();
        }
        let skin: SharedSkin = match chosen(data) {
            Ok(skin) => skin.into(),
            Err(_) => Arc::new(GlyphSkin::game().clone()),
        };
        let letters = Arc::new(Type::load(&data.bundle, &data.images).unwrap_or_default());
        let chosen = Chosen { skin, letters };
        *last = Some((data.own.clone(), chosen.clone()));
        chosen
    })
}

/// The skin of `data`'s files ([`chosen`]), chosen once and kept while its
/// content is the same.
pub fn of(data: &Data) -> SharedSkin {
    chosen_once(data).skin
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
        assert!(
            Ink::ALL
                .iter()
                .all(|&i| look.ink(i) == Look::of(&ctx).ink(i))
        );
        let bands: std::collections::BTreeSet<Rgb> =
            Ink::QL_BANDS.iter().map(|&ink| look.ink(ink)).collect();
        assert_eq!(bands.len(), Ink::QL_BANDS.len());
        assert_ne!(look.ink(Ink::Well), look.ink(Ink::Moss));
    }

    /// How much `a` stands out from `b`: WCAG's contrast ratio.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let light = |c: Rgb| {
            let part = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
        };
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn words_read_on_every_material_they_are_used_on() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let look = Look::of(&ctx);
        let dark = [Ink::Ground, Ink::Panel, Ink::Hide, Ink::Well];
        let words = [
            Ink::Parchment,
            Ink::Text,
            Ink::Tan,
            Ink::Dim,
            Ink::Ash,
            Ink::Copper,
            Ink::Ochre,
            Ink::Moss,
            Ink::Danger,
            Ink::Iron,
            Ink::CoinGold,
            Ink::CoinSilver,
            Ink::CoinCopper,
        ];
        let bands = Ink::QL_BANDS;
        let mut pairs: Vec<(Ink, Ink)> = Vec::new();
        for ground in dark {
            pairs.extend(words.iter().chain(&bands).map(|&ink| (ink, ground)));
        }
        let read = [
            Ink::Script,
            Ink::ScriptDim,
            Ink::ScriptCoin,
            Ink::ScriptDanger,
            Ink::ScriptGold,
            Ink::ScriptSilver,
            Ink::ScriptCopper,
        ];
        pairs.extend(read.map(|ink| (ink, Ink::Vellum)));
        pairs.extend([
            (Ink::Script, Ink::Button),
            (Ink::Parchment, Ink::ButtonQuiet),
            (Ink::Ash, Ink::ButtonOff),
            (Ink::Parchment, Ink::Tag),
            (Ink::Ochre, Ink::Tag),
        ]);
        for (ink, ground) in pairs {
            let ratio = contrast(look.ink(ink), look.ink(ground));
            assert!(ratio >= 4.5, "{ink:?} on {ground:?}: {ratio:.1}");
        }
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
