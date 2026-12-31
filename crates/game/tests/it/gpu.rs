//! What a frame asks of the graphics chip, counted without one: the
//! engine's renderer (`shuyi-app`'s `render.rs`) and macroquad's batching
//! gone through on the frame's buffer, item by item (ticket 0535).
//!
//! `cargo test -p tarrowby-idle --test it gpu -- --nocapture` prints a
//! line a page.

use std::collections::BTreeMap;

use game::skin::ground::{Ground, SETTLE, turn_off, turn_on};
use shuyi::prelude::{Ctx, GameData, GlyphBuffer};
use shuyi::ui::frame::painted::PaintedId;
use shuyi::ui::frame::{Blend, Item, Layer, Paint, PxRect};

use shuyi_cli::prelude::{Image, Painter};

use crate::H;

/// What a quad is drawn from. macroquad starts a draw call where it
/// changes, or the blend does.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum From {
    /// macroquad's white pixel: a rectangle.
    White,
    /// The console's letters.
    Letters,
    /// An image, and its recolored copy if it is one.
    Image(&'static str, Option<&'static str>),
    /// A picture painted while the game runs.
    Painted(PaintedId),
}

/// The console's letters' picture.
const FONT_PNG: &str = "font/atlas.png";

/// The most quads in one of macroquad's draw calls (5,000 indices).
const BATCH: u32 = 833;

/// What one frame costs.
#[derive(Clone, Debug, Default)]
struct Cost {
    rects: u32,
    sprites: u32,
    cells: u32,
    letters: u32,
    draws: u32,
    /// Console pixels blended, the ones under the letterbox left out.
    pixels: u64,
    /// Bytes of painted pictures the engine uploads again.
    uploaded: u64,
    /// The textures drawn from, and their bytes.
    textures: BTreeMap<From, u64>,
    last: Option<(From, bool, u32)>,
}

impl Cost {
    fn quad(&mut self, from: From, added: bool, area: PxRect, bytes: u64) {
        match &mut self.last {
            Some((last, blend, n)) if *last == from && *blend == added && *n < BATCH => *n += 1,
            last => {
                *last = Some((from.clone(), added, 1));
                self.draws += 1;
            }
        }
        self.pixels += u64::try_from(i64::from(area.w) * i64::from(area.h)).unwrap_or(0);
        self.textures.insert(from, bytes);
    }
}

/// Counts a frame after another, as the renderer keeps what it uploaded.
#[derive(Default)]
struct Meter {
    uploaded: BTreeMap<PaintedId, u32>,
}

impl Meter {
    /// What drawing `buf`, a frame of the game of `ctx`, costs.
    fn frame(&mut self, ctx: &Ctx<game::Data>, buf: &GlyphBuffer) -> Cost {
        let mut cost = Cost::default();
        cost.quad(From::White, false, buf.pixel_bounds(), 4);
        let clear = ctx.game.blank_cell(&ctx.palette).bg;
        let (cw, ch) = buf.spec().cell_px();
        for y in 0..i32::from(buf.height()) {
            for x in 0..i32::from(buf.width()) {
                let Some(c) = buf.get(x, y) else { continue };
                if !c.see_through && (buf.backdrop().is_some() || c.bg != clear) {
                    cost.cells += 1;
                    cost.quad(From::White, false, PxRect::new(x * cw, y * ch, cw, ch), 4);
                }
            }
        }
        self.items(ctx, buf, Layer::Under, &mut cost);
        for (x, y, c, _) in buf.glyphs() {
            if c.glyph != ' ' {
                cost.letters += 1;
                cost.quad(From::Letters, false, PxRect::new(x * cw, y * ch, cw, ch), 0);
            }
        }
        self.items(ctx, buf, Layer::Over, &mut cost);
        let drawn = |id: &PaintedId| cost.textures.contains_key(&From::Painted(*id));
        self.uploaded.retain(|id, _| drawn(id));
        cost
    }

    fn items(&mut self, ctx: &Ctx<game::Data>, buf: &GlyphBuffer, layer: Layer, cost: &mut Cost) {
        for item in buf.items().iter().filter(|item| item.layer() == layer) {
            let area = item.visible();
            match item {
                Item::Rect(_) => {
                    cost.rects += 1;
                    cost.quad(From::White, false, area, 4);
                }
                Item::Sprite(s) => {
                    cost.sprites += 1;
                    let copy = match s.paint {
                        Paint::Solid(_) => Some("one color"),
                        Paint::Dimmed => Some("dimmed"),
                        Paint::Shaded(_) => Some("shaded"),
                        _ => None,
                    };
                    let info = ctx.game.images.info(s.image);
                    let bytes = info.map_or(0, |i| u64::from(i.width) * u64::from(i.height) * 4);
                    let from = From::Image(s.image.path(), copy);
                    cost.quad(from, s.blend == Blend::Add, area, bytes);
                }
                Item::Painted(p) => {
                    cost.sprites += 1;
                    let picture = buf.pictures().get(p.picture);
                    let picture = picture.unwrap_or_else(|| panic!("no {}", p.picture));
                    let (w, h) = picture.size();
                    let bytes = u64::from(w) * u64::from(h) * 4;
                    let now = picture.revision();
                    if self.uploaded.insert(p.picture, now) != Some(now) {
                        cost.uploaded += bytes;
                    }
                    cost.quad(From::Painted(p.picture), false, area, bytes);
                }
                _ => {}
            }
        }
    }
}

/// The game's frames, and the same on a ground.
struct Laid {
    h: H,
    ground: Ground,
    buf: GlyphBuffer,
}

impl Laid {
    fn new(h: H, settle: u32) -> Self {
        let buf = h.game().buffer().clone();
        Laid {
            h,
            ground: Ground::new(settle),
            buf,
        }
    }

    fn step(&mut self) {
        self.h.steps(1);
        // The pictures are kept from frame to frame, as in the game's own.
        let pictures = std::mem::take(self.buf.pictures_mut());
        self.buf.clone_from(self.h.game().buffer());
        *self.buf.pictures_mut() = pictures;
        let ctx = self.h.ctx();
        let blank = ctx.game.blank_cell(&ctx.palette);
        self.ground.lay(&ctx.game.bundle, blank, &mut self.buf);
        self.buf.seal();
    }
}

/// The engine's own picture of a frame.
fn painter(h: &H) -> Painter {
    let game = &h.ctx().game;
    let font = game
        .bundle
        .bytes(FONT_PNG)
        .unwrap_or_else(|| panic!("no {FONT_PNG}"));
    let read = |path: &str| game.bundle.bytes(path);
    let clear = game.blank_cell(&h.ctx().palette).bg;
    Painter::new(game.font.clone(), &font, &game.images, read, clear)
        .unwrap_or_else(|e| panic!("{e}"))
}

/// How many pixels of `a` and `b` differ, and the most one does.
fn differ(a: &Image, b: &Image) -> (usize, u8) {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let pairs = a.rgba.chunks(4).zip(b.rgba.chunks(4));
    let most = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
    let all: Vec<u8> = pairs.filter_map(most).filter(|&d| d > 0).collect();
    (all.len(), all.iter().copied().max().unwrap_or(0))
}

/// A page of the game: its name, the tools' channels that open it (as
/// `scripts/gallery.sh`'s), and the most a frame of it may cost on a
/// ground: draw calls, hundredths of a frame blended, and the bytes uploaded a
/// frame on average ([`UPLOADED`], twice that in a fight, whose blows and
/// loot change where the page else stands still). Each is about a tenth over what
/// it was when the ground was made.
const PAGES: [(&str, &str, u32, u32, u64); 10] = [
    ("woodcutting, at work", "click_card_0", 120, 270, UPLOADED),
    (
        "bank, full",
        "cheat_hoard,click_card_0__sidebar_bank",
        200,
        260,
        UPLOADED,
    ),
    (
        "combat, fighting",
        "cheat_skill_50,click_sidebar_combat__place_0__creature_0",
        135,
        260,
        2 * UPLOADED,
    ),
    (
        "farming, at work",
        "cheat_farm,click_card_0__sidebar_farming__slot_0__button_0",
        90,
        245,
        UPLOADED,
    ),
    (
        "collection",
        "cheat_pets_some,click_card_0__sidebar_collection",
        90,
        240,
        UPLOADED,
    ),
    (
        "combat, a dragon",
        "cheat_hunter,cheat_beast_cinder_dragon,click_sidebar_combat__place_3__creature_774",
        135,
        260,
        2 * UPLOADED,
    ),
    (
        "combat, in a camp",
        "cheat_camp_strong,click_sidebar_combat__place_5__button_40",
        135,
        260,
        2 * UPLOADED,
    ),
    (
        "great beasts",
        "cheat_hunter,cheat_beast_cinder_dragon,click_card_0__sidebar_combat__tab_1",
        135,
        260,
        UPLOADED,
    ),
    (
        "farming, in winter",
        "cheat_farm,cheat_winter,click_card_0__sidebar_farming__slot_0__button_0",
        90,
        245,
        UPLOADED,
    ),
    (
        "homestead, all built and lit",
        "cheat_skill_50,cheat_homestead_all,cheat_homestead_lit,cheat_pets_some,click_card_0__sidebar_homestead",
        128,
        280,
        UPLOADED,
    ),
];

/// The most bytes a second of any page may upload, a frame on average: a
/// third of a tile. A whole frame would be 3.7 million.
const UPLOADED: u64 = 30 * 1024;

/// The game on the page `channels` opens.
pub fn on_page(channels: &str) -> H {
    let mut h = game::game().harness();
    h.keys("Enter");
    if !channels.is_empty() {
        h.show_debug(channels);
    }
    h
}

/// Prints a line of what `all` the frames of page `name` cost.
#[allow(clippy::print_stdout)] // read with `--nocapture`
fn say(name: &str, all: &[Cost]) {
    let most = |of: fn(&Cost) -> u64| all.iter().map(of).max().unwrap_or(0);
    let c = all.last().cloned().unwrap_or_default();
    println!(
        "{name:<26} rects {:>3} sprites {:>4} cells {:>4} letters {:>3} draws {:>3} blended {:>5.2} uploaded {:>7} at most, {:>6} a frame, textures {:>2}, {:>5} KB",
        c.rects,
        c.sprites,
        c.cells,
        c.letters,
        most(|c| c.draws.into()),
        blended(all),
        most(|c| c.uploaded),
        uploaded(all),
        c.textures.len(),
        c.textures.values().sum::<u64>() / 1024,
    );
}

/// How many times over the frame its pixels are blended, on average.
#[allow(clippy::cast_precision_loss)]
fn blended(all: &[Cost]) -> f64 {
    let pixels: u64 = all.iter().map(|c| c.pixels).sum();
    pixels as f64 / f64::from(1280 * 720) / all.len() as f64
}

/// The bytes uploaded a frame, on average.
fn uploaded(all: &[Cost]) -> u64 {
    all.iter().map(|c| c.uploaded).sum::<u64>() / all.len() as u64
}

/// That the frame on a ground is the one painted, to the pixel, in a window
/// that shows a console pixel as `scales` by as many.
fn assert_same(name: &str, painter: &Painter, on: &Laid, scales: &[u32]) {
    for &scale in scales {
        let plain = painter.render(on.h.game().buffer(), scale);
        let laid = painter.render(&on.buf, scale);
        let (pixels, most) = differ(&plain, &laid);
        assert_eq!(pixels, 0, "{name} at {scale}: by {most} at most");
    }
}

#[test]
fn a_frame_asks_little_of_the_graphics_chip() {
    for (name, channels, draws, share, bytes) in PAGES {
        let mut on = Laid::new(on_page(channels), SETTLE);
        let (mut plain, mut laid) = (Meter::default(), Meter::default());
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for n in 0..SETTLE + 115 {
            on.step();
            let cost = laid.frame(on.h.ctx(), &on.buf);
            if n >= SETTLE + 15 {
                before.push(plain.frame(on.h.ctx(), on.h.game().buffer()));
                after.push(cost);
            }
        }
        say(name, &before);
        say("  on a ground", &after);
        let most = after.iter().map(|c| c.draws).max().unwrap_or(0);
        let over = blended(&after);
        // Without the private files' pictures a page has no ground of tiles.
        if game::has_private_files() {
            assert!(most <= draws, "{name}: {most} draw calls");
            assert!(over * 100.0 <= f64::from(share), "{name}: {over:.2} frames");
            assert_eq!(after.iter().map(|c| c.cells).max(), Some(0), "{name}");
        }
        assert!(uploaded(&after) <= bytes, "{name}: {}", uploaded(&after));
        // Most frames upload nothing: in a fight more than half of them.
        let least = if bytes > UPLOADED { 55 } else { 80 };
        let quiet = after.iter().filter(|c| c.uploaded == 0).count();
        assert!(quiet * 100 >= after.len() * least, "{name}: {quiet} quiet");
    }
}

/// The pictures of `scripts/gallery.sh`, a part of them each time and all
/// with `TARROWBY_GALLERY=all`, are the same on a ground nothing has to
/// stand still long for.
#[test]
fn the_gallery_is_the_same_on_a_ground() {
    let shots = crate::fits::gallery();
    assert!(shots.len() > 200, "{}", shots.len());
    let all = std::env::var("TARROWBY_GALLERY").is_ok_and(|v| v == "all");
    let step = if all { 1 } else { 60 };
    let scales: &[u32] = if all { &[1, 2] } else { &[2] };
    let (mut seen, mut moving) = (0, Vec::new());
    let mut painter: Option<Painter> = None;
    for shot in shots.iter().step_by(step) {
        let [name, channels, waits] = *shot;
        let h = if name == "title" {
            game::game().harness()
        } else {
            on_page(channels)
        };
        let mut on = Laid::new(h, 3);
        let painter = painter.get_or_insert_with(|| self::painter(&on.h));
        for wait in waits.split(' ') {
            let seconds: f32 = wait.parse().unwrap_or(0.0);
            on.h.wait((seconds - 0.2).max(0.0));
        }
        for _ in 0..12 {
            on.step();
        }
        assert_same(name, painter, &on, scales);
        if all {
            // And as the frame after changes.
            on.step();
            assert_same(name, painter, &on, scales);
        }
        seen += 1;
        if on.buf.painted_sprites().is_empty() {
            moving.push(name);
        }
    }
    assert!(
        moving.len() * 10 <= seen || !game::has_private_files(),
        "no ground: {moving:?}"
    );
}

/// The page darkened under the credits too: a tile is painted by the engine's own
/// rules, in integers. In floats it was a step of color off here and there.
#[test]
fn the_credits_are_the_same_on_a_ground() {
    let mut on = Laid::new(on_page("click_sidebar_settings__button_3"), 3);
    let painter = painter(&on.h);
    for _ in 0..12 {
        on.step();
    }
    assert_same("credits", &painter, &on, &[1, 2]);
}

/// From one page to the next, into a question and out of it, and back to a page
/// seen before: every frame on the way is the one painted, not only the one
/// things have come to rest in.
#[test]
fn no_frame_on_the_way_shows_what_was_there_before() {
    let mut on = Laid::new(on_page("click_card_0"), 3);
    let painter = painter(&on.h);
    for _ in 0..12 {
        on.step();
    }
    let way = [
        "click_sidebar_bank",
        "click_sidebar_combat",
        "click_place_0__creature_0",
        "click_sidebar_woodcutting",
        "click_sidebar_bank",
        "click_header_1",
    ];
    for channels in way {
        on.h.show_debug(channels);
        // The first ones after the click, and one as each row of tiles goes in.
        for n in 0..14 {
            on.step();
            if n < 3 || n % 4 == 0 {
                assert_same(&format!("{channels}, frame {n}"), &painter, &on, &[1]);
            }
        }
        assert!(
            !on.buf.painted_sprites().is_empty() || !game::has_private_files(),
            "{channels}: no ground"
        );
    }
}

/// The game's own way: the shell lays its frame on the ground, and the menu
/// goes over that. Behind it each item was darkened and then laid over the
/// others, and now a tile is darkened as one: the roundings of the layers
/// apart, 4 of 255 at most.
#[test]
fn the_games_menu_goes_over_the_ground() {
    let brush = painter(&on_page(""));
    let frame = |channels: &str| {
        let mut h = on_page(channels);
        h.steps(24);
        let shown = h.game().buffer().clone();
        let picture = brush.render(&shown, 1);
        (
            h.screens(),
            shown.items().len(),
            shown.hits().to_vec(),
            picture,
        )
    };
    for (channels, most) in [("click_card_0", 0), ("click_header_1", 4)] {
        let (screens, items, hits, painted) = frame(channels);
        turn_on(Ground::new(5));
        let (screens_on, fewer, hits_on, laid) = frame(channels);
        turn_off();
        assert_eq!((screens_on, hits_on), (screens, hits), "{channels}");
        assert!(
            fewer * 3 < items || !game::has_private_files(),
            "{channels}: {fewer} of {items}"
        );
        let (pixels, by) = differ(&painted, &laid);
        assert!(by <= most, "{channels}: {pixels} pixels by {by}");
    }
}
