//! The skin chosen at start from the game's data (ticket 0501): the glyph
//! skin on the public files, whose `skin/icons.ron` names no picture, and
//! the picture skin once a layer of art names some. The art here is a
//! test sheet the test draws itself (a few solid-colour cells), never a
//! bought file: the tests read the sprites painted, never pixels.

use std::collections::BTreeMap;

use game::shell::layout::Region;
use game::shell::modal::hit;
use game::skin::{FrameKind, Look, Skin, chosen, widget};
use shuyi::prelude::{Cell, GlyphBuffer, Layer, Rect, Rgb};
use shuyi::ui::frame::Sprite;
use shuyi_cli::prelude::encode_png;

use crate::{click_hit, click_key};

/// A `cols × rows` sheet of `side`-pixel cells, each one solid colour.
fn sheet(cols: u32, rows: u32, side: u32) -> Vec<u8> {
    let (w, h) = (cols * side, rows * side);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let n = u8::try_from(y / side * cols + x / side).unwrap_or(u8::MAX);
            rgba.extend([n.wrapping_mul(40), 200 - n.wrapping_mul(20), 90, 255]);
        }
    }
    encode_png(w, h, &rgba).unwrap_or_else(|e| panic!("the sheet encodes: {e}"))
}

/// The game with `icons` as its `skin/icons.ron`, over a test sheet and a
/// frame picture, on its public files alone: the private files are read
/// before every other layer, so their `skin/icons.ron` (the bought art's)
/// would hide the test's. An empty private layer replaces them.
fn game_with(icons: &str) -> shuyi::prelude::BasicGame<game::stages::Action, game::stages::Own> {
    let files = BTreeMap::from([
        ("skin/icons.ron".to_owned(), icons.as_bytes().to_vec()),
        ("skin/test/sheet.png".to_owned(), sheet(4, 2, 16)),
        ("skin/test/frame.png".to_owned(), sheet(3, 3, 4)),
    ]);
    let layer = Layer::owned("test-art".to_owned(), files).unwrap_or_else(|e| panic!("{e}"));
    let no_private =
        Layer::owned("no-private".to_owned(), BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
    game::game().private(no_private).over(layer)
}

fn buffer() -> GlyphBuffer {
    let black = Rgb::new(0, 0, 0);
    GlyphBuffer::with_spec(game::CONSOLE.sized(40, 12), Cell::new(' ', black, black))
}

/// What `skin` paints for an icon with a picture in the test layer, one
/// without, and a panel frame: the sprites, in order.
fn paint(skin: &dyn Skin, look: &Look) -> (Vec<Sprite>, GlyphBuffer) {
    let mut buf = buffer();
    skin.icon("coins", None, 1, 1, look, &mut buf);
    skin.icon("page.log", None, 4, 1, look, &mut buf);
    skin.frame(
        FrameKind::Panel,
        &Region::new(Rect::new(1, 3, 10, 5), buf.spec().cell_px()),
        look,
        &mut buf,
    );
    buf.seal();
    (buf.sprites(), buf)
}

#[test]
fn the_public_files_choose_the_glyph_skin() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e}"));
    let skin = chosen(&ctx.game).unwrap_or_else(|e| panic!("{e:?}"));
    let (sprites, buf) = paint(skin.as_ref(), &Look::of(&ctx));
    // The private files' icons.ron may name pictures; the public one doesn't.
    if !ctx
        .game
        .bundle
        .is_private(&ctx.game.bundle.display_path("skin/icons.ron"))
    {
        assert!(sprites.is_empty(), "{sprites:?}");
        assert_eq!(buf.get(1, 3).map(|c| c.glyph), Some('┌'));
    }
}

#[test]
fn a_layer_of_art_chooses_the_picture_skin_and_glyphs_fill_the_gaps() {
    let icons = r#"(
    sheets: { "test": (image: "skin/test/sheet.png", cell: (16, 16)) },
    icons: { "coins": Cell("test", 6) },
    frames: { "panel": (picture: File("skin/test/frame.png"), borders: (4, 4, 4, 4)) },
)"#;
    let ctx = game_with(icons).ctx().unwrap_or_else(|e| panic!("{e}"));
    let skin = chosen(&ctx.game).unwrap_or_else(|e| panic!("{e:?}"));
    let look = Look::of(&ctx);
    let (sprites, buf) = paint(skin.as_ref(), &look);
    let coins = sprites[0];
    assert_eq!(coins.image.path(), "skin/test/sheet.png");
    assert_eq!(
        coins.src,
        Rect::new(32, 16, 16, 16),
        "cell 6: third across, second down"
    );
    assert_eq!(coins.dest, Rect::new(8, 16, 16, 16));
    // No picture for page.log: its glyph.
    let glyph = game::skin::glyph::GlyphSkin::load(&ctx.game.bundle)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .glyph("page.log")
        .0;
    assert_eq!(buf.get(4, 1).map(|c| c.glyph), Some(glyph));
    // The panel: nine parts of the frame picture, no box glyphs.
    let frame: Vec<_> = sprites[1..]
        .iter()
        .filter(|s| s.image.path() == "skin/test/frame.png")
        .collect();
    assert_eq!(frame.len(), 9, "{sprites:?}");
    assert_eq!(buf.get(1, 3).map(|c| c.glyph), Some(' '));
}

#[test]
fn a_layer_of_art_with_a_bad_icon_file_says_where() {
    let icons = r#"(
    sheets: { "test": (image: "skin/test/sheet.png", cell: (16, 16)) },
    icons: { "coins": Cell("test", 99) },
)"#;
    let data = game_with(icons).data().unwrap_or_else(|e| panic!("{e:?}"));
    let errors = chosen(&data).err().unwrap_or_else(|| panic!("no error"));
    let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(text.len(), 1, "{text:?}");
    assert!(text[0].contains("skin/icons.ron:3: "), "{text:?}");
    assert!(text[0].contains("cell 99 is past the 8 cells"), "{text:?}");
}

/// Test art for what the first page, its bank and the modals paint.
const ART: &str = r#"(
    sheets: { "test": (image: "skin/test/sheet.png", cell: (16, 16)) },
    icons: { "item.log": Cell("test", 1), "page.woodcutting": Cell("test", 2) },
    frames: { "modal": (picture: File("skin/test/frame.png"), borders: (4, 4, 4, 4)) },
)"#;

/// The sprites of cell `cell` of the test sheet's first row in the frame
/// `h` shows.
fn of_cell(h: &crate::H, cell: i32) -> Vec<Sprite> {
    let mut sprites = h.game().buffer().sprites();
    let src = Rect::new(cell * 16, 0, 16, 16);
    sprites.retain(|s| s.image.path() == "skin/test/sheet.png" && s.src == src);
    sprites
}

#[test]
fn every_screen_paints_through_the_skin_of_the_games_files() {
    let mut h = game_with(ART).harness();
    let framed = |h: &crate::H| {
        let sprites = h.game().buffer().sprites();
        sprites
            .iter()
            .any(|s| s.image.path() == "skin/test/frame.png")
    };
    assert!(framed(&h), "the title's frame");
    click_key(&mut h, "title.new_game");
    assert!(!framed(&h));
    // The page's icon, at its own size in its sidebar row.
    let sides: Vec<i32> = of_cell(&h, 2).iter().map(|s| s.dest.w).collect();
    assert_eq!(sides, [16]);
    // The cards' logs, large.
    let logs = of_cell(&h, 1);
    assert_eq!(logs.len(), 3, "a card for each tree");
    assert!(logs.iter().all(|s| s.dest.w == 64 && s.dest.h == 64));
    click_hit(&mut h, widget::HEADER, game::view::header::MENU);
    let heading = h.ctx().text("menu.heading");
    let words = h.game().buffer().texts();
    assert!(
        words.iter().any(|run| run.text == heading && !run.cut),
        "the menu is over the page: {words:?}"
    );
    // Another game's files give another skin: no picture but the letters'.
    let mut h = game_with("()").harness();
    click_key(&mut h, "title.new_game");
    let mut sprites = h.game().buffer().sprites();
    sprites.retain(|s| s.text.is_none());
    assert_eq!(sprites, Vec::<Sprite>::new());
    assert!(!h.game().buffer().texts().is_empty(), "the shell's words");
}

#[test]
fn a_modal_darkens_the_pages_pictures_and_covers_them() {
    let mut h = game_with(ART).harness();
    click_key(&mut h, "title.new_game");
    let lit = of_cell(&h, 2);
    h.show_debug("show_full");
    h.steps(1);
    assert!(of_cell(&h, 1).iter().all(|s| s.brightness < 255));
    assert_eq!(of_cell(&h, 2), lit, "the sidebar and the header stay lit");
    let hits = h.game().buffer().hits();
    let found = hits
        .iter()
        .find(|x| x.widget == widget::MODAL && x.item == hit::BOX);
    let boxed = found.map_or_else(|| panic!("no box"), |x| x.rect);
    for sprite in of_cell(&h, 1) {
        assert!(sprite.clip.intersect(&boxed).is_none(), "{sprite:?}");
    }
}
