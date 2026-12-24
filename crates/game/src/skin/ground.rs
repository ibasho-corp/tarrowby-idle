//! What stands still on a frame, painted once (ticket 0535).
//!
//! A painter lays a page down as thousands of small sprites over each
//! other, sixty times a second, and the graphics chip blends every one of
//! them again though nothing but a bar moved. A [`Ground`] goes over the
//! frame once it is painted: what has stood still for a while
//! ([`SETTLE`]) goes into pictures the game paints itself, a [`TILE`] of
//! the console each, and the frame keeps those pictures and what moves.
//! The engine uploads a tile again only when it was painted again, so a
//! frame where only a bar moves uploads nothing.
//!
//! What is kept out of the tiles is drawn over them, so an item goes in
//! only if nothing under it moves: from the first that moves up, all that
//! touches it stays out. A frame shows the same as without a ground, pixel
//! for pixel at every whole scale (`tests/it/gpu.rs`): a tile is painted by
//! the engine's own arithmetic (`shuyi_ui::frame::raster`).
//!
//! Only the binary and the tests that ask turn it on ([`Ground::new`],
//! [`turn_on`]): the tools and the other tests read the items as they were
//! painted.

use std::cell::{Cell as Flag, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread::Builder;

use rules::Content;
use shuyi::assets::format::{AssetPath, DecodeCx, Formats};
use shuyi::assets::image::{Image, ImageId};
use shuyi::prelude::{Bundle, Cell, Ctx, GameData, GlyphBuffer, Rect, Rgb};
use shuyi::ui::frame::painted::{Painted, PaintedId, PaintedSprite};
use shuyi::ui::frame::{Blend, Item, Layer, Masking, Overlay, PxRect, Sprite};

use crate::Data;

/// A tile's size in console pixels: whole cells, small enough that one
/// changed is little to upload (90 KB), few enough to be few draws.
pub const TILE: (i32, i32) = (160, 144);

/// How many frames an item stays the same before it goes into a tile: half
/// a second at 60 a second. Sooner, a bar that moves a few times a second
/// has its tiles painted again at each step; later, a page just opened
/// costs its full price for longer.
pub const SETTLE: u32 = 30;

/// How many frames later the items of each row of tiles go in.
const ROW: u32 = 2;

/// The side of a square of [`Marks`], in console pixels.
const MARK: i32 = 8;

thread_local! {
    /// The ground of the game on this thread; none until [`turn_on`].
    static ON: RefCell<Option<Ground>> = const { RefCell::new(None) };
    /// Whether [`ON`] has one, to ask without borrowing it.
    static IS_ON: Flag<bool> = const { Flag::new(false) };
}

/// Has the frames of the game on this thread stand on `ground`.
pub fn turn_on(ground: Ground) {
    ON.set(Some(ground));
    IS_ON.set(true);
}

/// Has the frames of the game on this thread stay as they are painted.
pub fn turn_off() {
    ON.set(None);
    IS_ON.set(false);
}

/// Puts what stands still on `buf`, a frame just painted, into the ground,
/// if there is one ([`turn_on`]).
pub fn lay(ctx: &Ctx<Data>, buf: &mut GlyphBuffer) {
    if IS_ON.get() {
        let blank = ctx.game.blank_cell(&ctx.palette);
        ON.with_borrow_mut(|on| {
            if let Some(ground) = on {
                ground.of_content(&ctx.game.own);
                ground.lay(&ctx.game.bundle, blank, buf);
            }
        });
    }
}

/// A fast hash of what an item is made of: never kept past the run, never
/// of what a player gives.
#[derive(Clone, Copy)]
struct Fast(u64);

impl Default for Fast {
    fn default() -> Self {
        Fast(0xcbf2_9ce4_8422_2325)
    }
}

impl Fast {
    fn word(&mut self, word: u64) {
        let mixed = (self.0.rotate_left(5) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = mixed ^ (mixed >> 29);
    }
}

impl Hasher for Fast {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.word(u64::from_le_bytes(word));
        }
        self.word(bytes.len() as u64);
    }

    fn write_u8(&mut self, n: u8) {
        self.word(n.into());
    }

    fn write_u32(&mut self, n: u32) {
        self.word(n.into());
    }

    fn write_i32(&mut self, n: i32) {
        self.word(n.cast_unsigned().into());
    }

    fn write_u64(&mut self, n: u64) {
        self.word(n);
    }

    fn write_usize(&mut self, n: usize) {
        self.word(n as u64);
    }

    fn write_isize(&mut self, n: isize) {
        self.word(n.cast_unsigned() as u64);
    }
}

/// When an item was first seen, of the frames in a row it was in, and last;
/// and whether it can go into a tile ([`fits`]), once known.
#[derive(Clone, Copy)]
struct Seen {
    first: u32,
    last: u32,
    fits: Option<bool>,
}

/// An image's pixels, for the tiles: `None` for one that can't be decoded,
/// whose sprites stay out.
enum Pixels {
    /// Being read on a thread of its own.
    Coming(Receiver<Option<Image>>),
    Here(Option<Image>),
}

/// One tile: its picture, and what it was last painted of.
struct Tile {
    id: PaintedId,
    at: PxRect,
    /// The hash of what is in it; none before it was painted.
    of: Option<u64>,
}

/// The console in squares of [`MARK`] pixels: those something that moves
/// touches.
#[derive(Default)]
struct Marks {
    /// Words to a row.
    wide: usize,
    bits: Vec<u64>,
}

impl Marks {
    /// None marked, over `bounds`.
    fn clear(&mut self, bounds: PxRect) {
        let side = |px: i32| usize::try_from(px.max(0)).unwrap_or(0);
        self.wide = side(bounds.w).div_ceil(side(MARK) * 64);
        self.bits.clear();
        self.bits
            .resize(self.wide * side(bounds.h).div_ceil(side(MARK)), 0);
    }

    /// Calls `each` with every word `r` touches and the bits of it there,
    /// until it says stop.
    fn over(&mut self, r: PxRect, mut each: impl FnMut(&mut u64, u64) -> bool) {
        let square = |px: i32| usize::try_from(px.max(0) / MARK).unwrap_or(0);
        let (left, right) = (square(r.x), square(r.x + r.w - 1));
        for y in square(r.y)..=square(r.y + r.h - 1) {
            for word in left / 64..=right / 64 {
                let from = if word == left / 64 { left % 64 } else { 0 };
                let to = if word == right / 64 { right % 64 } else { 63 };
                let bits = (u64::MAX >> (63 - to)) & (u64::MAX << from);
                if let Some(at) = self.bits.get_mut(y * self.wide + word)
                    && each(at, bits)
                {
                    return;
                }
            }
        }
    }

    fn mark(&mut self, r: PxRect) {
        self.over(r, |word, bits| {
            *word |= bits;
            false
        });
    }

    fn touches(&mut self, r: PxRect) -> bool {
        let mut hit = false;
        self.over(r, |word, bits| {
            hit = *word & bits != 0;
            hit
        });
        hit
    }
}

/// By image, part of it and size drawn.
type Whole = HashMap<(ImageId, PxRect, (i32, i32)), bool, BuildHasherDefault<Fast>>;

/// What stands still, and the tiles it is painted in.
pub struct Ground {
    settle: u32,
    /// The content its images were read with, if it is the game's own.
    content: Option<Arc<Content>>,
    frame: u32,
    seen: HashMap<u64, Seen, BuildHasherDefault<Fast>>,
    tiles: Vec<Tile>,
    marks: Marks,
    /// Whether images are read on threads of their own.
    aside: bool,
    /// The images, read the first time one is to go into a tile.
    images: BTreeMap<ImageId, Pixels>,
    /// Whether each part of an image, at the size it is drawn, is the same
    /// at every scale of the window ([`is_whole`]).
    whole: Whole,
    // Kept for their room.
    items: Vec<(Item, u64)>,
    moving: Vec<Item>,
}

impl Ground {
    /// A ground an item goes into once it has stood still for `settle`
    /// frames.
    pub fn new(settle: u32) -> Self {
        Ground {
            settle,
            content: None,
            frame: 0,
            seen: HashMap::default(),
            tiles: Vec::new(),
            marks: Marks::default(),
            aside: false,
            images: BTreeMap::new(),
            whole: HashMap::default(),
            items: Vec::new(),
            moving: Vec::new(),
        }
    }

    /// The same, its images read on threads of their own where there are
    /// any: reading a large one takes a few frames.
    #[must_use]
    pub fn reading_aside(mut self) -> Self {
        self.aside = true;
        self
    }

    /// Starts anew when the game's content isn't the one before: its files
    /// were read again, and its pictures may be others.
    fn of_content(&mut self, content: &Arc<Content>) {
        let same = self
            .content
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(c, content));
        if !same {
            let aside = self.aside;
            *self = Ground::new(self.settle);
            (self.aside, self.content) = (aside, Some(content.clone()));
        }
    }

    /// Puts what stands still on `buf` into the tiles, painting again those
    /// it changed in, and leaves `buf` with the tiles and what moves over
    /// them. `blank` is the cell the engine fills nothing for. A frame that
    /// prints in the console's cells, or has a scene behind them, is left
    /// as it is.
    pub fn lay(&mut self, bundle: &Bundle, blank: Cell, buf: &mut GlyphBuffer) {
        self.frame = self.frame.wrapping_add(1);
        buf.seal();
        let Some((paper, others)) = paper(buf) else {
            return;
        };
        let bounds = buf.pixel_bounds();
        self.cut(bounds);
        self.part(bundle, bounds, &others, buf);

        // What each tile holds.
        let mut of = vec![(Fast::default(), false); self.tiles.len()];
        let count = |px: i32, side: i32| usize::try_from(px / side).unwrap_or(0);
        let wide = count(bounds.w + TILE.0 - 1, TILE.0);
        for (item, hash) in &self.items {
            let at = item.visible();
            for y in count(at.y, TILE.1)..=count(at.y + at.h - 1, TILE.1) {
                for x in count(at.x, TILE.0)..=count(at.x + at.w - 1, TILE.0) {
                    if let Some((into, any)) = of.get_mut(y * wide + x) {
                        into.word(*hash);
                        *any = true;
                    }
                }
            }
        }
        let hits = buf.hits().to_vec();
        let caret = buf.text_caret();
        buf.fill_rect(buf.bounds(), blank);
        for n in 0..self.tiles.len() {
            let (mut hash, any) = of[n];
            let at = self.tiles[n].at;
            if !any {
                // Bare: flat, and its picture is let go.
                self.tiles[n].of = None;
                if paper != blank.bg {
                    buf.add_overlay(Overlay::new(at, paper, Layer::Under));
                }
                continue;
            }
            paper.hash(&mut hash);
            let id = self.tiles[n].id;
            if self.tiles[n].of != Some(hash.finish()) {
                self.tiles[n].of = Some(hash.finish());
                self.paint(at, paper, buf, id);
            }
            let whole = Rect::new(0, 0, at.w, at.h);
            buf.add_painted(PaintedSprite::new(id, whole, at, Layer::Under));
        }
        for item in self.moving.drain(..) {
            match item {
                Item::Rect(rect) => buf.add_overlay(rect),
                Item::Sprite(sprite) => buf.add_sprite(sprite),
                Item::Painted(painted) => buf.add_painted(painted),
                Item::Gizmo(gizmo) => buf.add_gizmo(gizmo),
                _ => {}
            }
        }
        for hit in hits {
            buf.add_hit(hit);
        }
        if let Some((x, y)) = caret {
            buf.set_text_caret(x, y);
        }
    }

    /// The tiles of a console of `bounds`, made once.
    fn cut(&mut self, bounds: PxRect) {
        let (w, h) = TILE;
        let wide = (bounds.w + w - 1) / w;
        let count = usize::try_from(wide * ((bounds.h + h - 1) / h)).unwrap_or(0);
        if self.tiles.len() == count {
            return;
        }
        self.tiles = (0..)
            .zip(names().iter().take(count))
            .filter_map(|(n, &id)| {
                let at = Rect::new(n % wide * w, n / wide * h, w, h).intersect(&bounds)?;
                Some(Tile { id, at, of: None })
            })
            .collect();
    }

    /// Parts the items of `buf`, in the order they are drawn: what stands
    /// still into `items`, each with its hash, the rest into `moving`.
    /// `others` are the cells of another colour, under them all.
    fn part(&mut self, bundle: &Bundle, bounds: PxRect, others: &[Overlay], buf: &GlyphBuffer) {
        self.items.clear();
        self.moving.clear();
        self.marks.clear(bounds);
        // More than the tiles have names for: all of it moves.
        let room = self
            .tiles
            .iter()
            .map(|t| i64::from(t.at.w) * i64::from(t.at.h))
            .sum::<i64>()
            == i64::from(bounds.w) * i64::from(bounds.h);
        let frame = self.frame;
        let cells = others.iter().map(|o| Item::Rect(*o));
        let of = |layer| {
            buf.items()
                .iter()
                .filter(move |i| i.layer() == layer)
                .copied()
        };
        let all = cells.chain(of(Layer::Under)).chain(of(Layer::Over));
        for mut item in all {
            // A sprite's run of text is numbered by those before it: the
            // same letter has another number once a line above it is gone.
            if let Item::Sprite(sprite) = &mut item {
                sprite.text = None;
            }
            let mut hash = Fast::default();
            item.hash(&mut hash);
            let hash = hash.finish();
            let seen = self
                .seen
                .entry(hash)
                .and_modify(|seen| {
                    if seen.last != frame && seen.last.wrapping_add(1) != frame {
                        seen.first = frame;
                    }
                    seen.last = frame;
                })
                .or_insert(Seen {
                    first: frame,
                    last: frame,
                    fits: None,
                });
            let at = item.visible();
            // A row of tiles after the other, so that a page just opened
            // isn't painted all in one frame.
            let row = u32::try_from(at.y / TILE.1).unwrap_or(0);
            let mut still = room
                && frame.wrapping_sub(seen.first) >= self.settle + ROW * row
                && !self.marks.touches(at);
            if still {
                if seen.fits.is_none() {
                    seen.fits = match &item {
                        Item::Rect(_) => Some(true),
                        Item::Sprite(sprite) => fits(
                            &mut self.images,
                            &mut self.whole,
                            self.aside,
                            bundle,
                            sprite,
                        ),
                        _ => Some(false),
                    };
                }
                still = seen.fits == Some(true);
            }
            if still {
                self.items.push((item, hash));
            } else {
                self.marks.mark(at);
                self.moving.push(item);
            }
        }
        // What is gone, now and then.
        if self.seen.len() > 4 * (self.items.len() + self.moving.len()) {
            self.seen.retain(|_, seen| seen.last == frame);
        }
    }

    /// Paints the tile of picture `id` over `at` again, on `paper`.
    fn paint(&self, at: PxRect, paper: Rgb, buf: &mut GlyphBuffer, id: PaintedId) {
        let side = |px: i32| u16::try_from(px).unwrap_or(0);
        let picture = buf
            .pictures_mut()
            .get_or_insert_with(id, || Painted::rgba(side(at.w), side(at.h)));
        let mut on = Canvas {
            at,
            pixels: picture.pixels_mut(),
        };
        on.fill(at, paper);
        for (item, _) in &self.items {
            match item {
                Item::Rect(rect) => on.fill(rect.rect, rect.color),
                Item::Sprite(sprite) => {
                    if let Some(Pixels::Here(Some(image))) = self.images.get(&sprite.image) {
                        on.sprite(sprite, image);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The colour of `buf`'s cells, the middle one's, and those of another (a
/// modal darkens the page and not the shell round it) as rectangles over
/// it. None for a frame with a letter in its cells or something behind
/// them.
fn paper(buf: &GlyphBuffer) -> Option<(Rgb, Vec<Overlay>)> {
    let (w, h) = (i32::from(buf.width()), i32::from(buf.height()));
    let (cw, ch) = buf.spec().cell_px();
    let paper = buf.get(w / 2, h / 2)?.bg;
    let mut others: Vec<Overlay> = Vec::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let cell = buf.get(x, y)?;
            if cell.glyph != ' ' || cell.see_through {
                return None;
            }
            let from = x;
            x += 1;
            if cell.bg == paper {
                continue;
            }
            // A run of one colour, joined to the same one a row above.
            let same = |c: &Cell| c.glyph == ' ' && !c.see_through && c.bg == cell.bg;
            while x < w && buf.get(x, y).is_some_and(same) {
                x += 1;
            }
            let r = Rect::new(from * cw, y * ch, (x - from) * cw, ch);
            let above = others.iter_mut().rev().take(8).find(|o| {
                let at = o.rect;
                (at.x, at.w, at.y + at.h) == (r.x, r.w, r.y) && o.color == cell.bg
            });
            match above {
                Some(above) => above.rect.h += ch,
                None => others.push(Overlay::new(r, cell.bg, Layer::Under)),
            }
        }
    }
    (buf.backdrop().is_none() && buf.veil().is_none()).then_some((paper, others))
}

/// The pictures' names, more than a console has tiles.
fn names() -> &'static [PaintedId] {
    static NAMES: OnceLock<Vec<PaintedId>> = OnceLock::new();
    NAMES.get_or_init(|| {
        (0..128)
            // check-text: not player text, a picture's name
            .map(|n| PaintedId::new(Box::leak(format!("ground.{n}").into_boxed_str())))
            .collect()
    })
}

/// The pixels of `image`, from the game's files.
fn decoded(bundle: &Bundle, image: ImageId) -> Option<Image> {
    let bytes = bundle.bytes(image.path())?;
    Formats::standard()
        .decode(&AssetPath::new(image.path()), &bytes, &DecodeCx::new())
        .ok()
}

/// Whether `sprite` can go into a tile: plainly drawn, its image read, and
/// its pixels the same drawn at the console's size and then made bigger as
/// drawn at the window's. `None` while its image is being read.
fn fits(
    images: &mut BTreeMap<ImageId, Pixels>,
    whole: &mut Whole,
    aside: bool,
    bundle: &Bundle,
    sprite: &Sprite,
) -> Option<bool> {
    if sprite.masking != Masking::Free || sprite.band.is_some() {
        return Some(false);
    }
    let id = sprite.image;
    let pixels = images.entry(id).or_insert_with(|| {
        let (send, coming) = channel();
        let own = bundle.clone();
        // Nobody waits for one that comes too late.
        let read = move || drop(send.send(decoded(&own, id)));
        // Where there are no threads (the web), here and now.
        if aside && Builder::new().spawn(read).is_ok() {
            Pixels::Coming(coming)
        } else {
            Pixels::Here(decoded(bundle, id))
        }
    });
    if let Pixels::Coming(coming) = pixels {
        match coming.try_recv() {
            Ok(image) => *pixels = Pixels::Here(image),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => *pixels = Pixels::Here(None),
        }
    }
    let Pixels::Here(Some(image)) = pixels else {
        return Some(false);
    };
    let size = (sprite.dest.w, sprite.dest.h);
    let known = whole.entry((id, sprite.src, size));
    Some(*known.or_insert_with(|| is_whole(image, sprite.src, size)))
}

/// Whether the part `src` of `image` drawn `size` big shows a texel over
/// whole console pixels only: along each side, its zoom is whole or its
/// texels are all the same. Else a window that shows a console pixel as
/// four finds an edge in the middle of one, which a tile hasn't: a soft
/// light, a portrait a little bigger than drawn.
fn is_whole(image: &Image, src: PxRect, size: (i32, i32)) -> bool {
    let (texels, _) = image.rgba.as_chunks::<4>();
    let at = |x: i32, y: i32| {
        let n = |v: i32| usize::try_from(v).unwrap_or(usize::MAX);
        let wide = image.width as usize;
        texels.get(n(y).saturating_mul(wide).saturating_add(n(x)))
    };
    let (xs, ys) = (src.x..src.x + src.w, src.y..src.y + src.h);
    let mut pixels = ys.flat_map(|y| xs.clone().map(move |x| (x, y)));
    let (mut across, mut down) = (size.0 % src.w == 0, size.1 % src.h == 0);
    if across && down {
        return true;
    }
    let even = pixels.clone().all(|(x, y)| at(x, y) == at(src.x, y));
    across |= even;
    down |= pixels.all(|(x, y)| at(x, y) == at(x, src.y));
    across && down
}

/// A tile being painted: its place on the console and its RGBA pixels.
struct Canvas<'a> {
    at: PxRect,
    pixels: &'a mut [u8],
}

/// `v` as the engine's raster has it: 0 to 1.
fn unit(v: u8) -> f32 {
    f32::from(v) / 255.0
}

/// Back to a byte, rounded once, as the raster does.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..=255
fn byte(v: f32) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

impl Canvas<'_> {
    /// The pixels of the row `y` of the console from `x`, `w` wide.
    fn row(&mut self, x: i32, y: i32, w: i32) -> &mut [[u8; 4]] {
        let n = |v: i32| usize::try_from(v).unwrap_or(0);
        let from = n(y - self.at.y) * n(self.at.w) + n(x - self.at.x);
        let (pixels, _) = self.pixels.as_chunks_mut::<4>();
        &mut pixels[from..from + n(w)]
    }

    fn fill(&mut self, r: PxRect, color: Rgb) {
        let Some(r) = r.intersect(&self.at) else {
            return;
        };
        for y in r.y..r.y + r.h {
            self.row(r.x, y, r.w)
                .fill([color.r, color.g, color.b, u8::MAX]);
        }
    }

    /// Draws `sprite` of `image`: each pixel takes the texel under its
    /// middle, colored, then laid over what is there or added to it.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )] // pixels of a picture
    fn sprite(&mut self, sprite: &Sprite, image: &Image) {
        let clip = sprite.clip;
        let Some(r) = clip.intersect(&self.at) else {
            return;
        };
        if image.width == 0 || image.height == 0 {
            return;
        }
        let [src_x, src_y, src_w, src_h] = sprite.clipped_src();
        let texel = |at: f32, most: u32| (at.floor() as i64).clamp(0, i64::from(most) - 1) as usize;
        let columns: Vec<usize> = (r.x..r.x + r.w)
            .map(|x| {
                let across = ((x - clip.x) as f32 + 0.5) / clip.w as f32;
                let across = if sprite.flip_x { 1.0 - across } else { across };
                texel(src_x + src_w * across, image.width)
            })
            .collect();
        let (texels, _) = image.rgba.as_chunks::<4>();
        let wide = image.width as usize;
        let bright = unit(sprite.brightness);
        let opacity = unit(sprite.opacity);
        let over = sprite.blend != Blend::Add;
        for y in r.y..r.y + r.h {
            let down = ((y - clip.y) as f32 + 0.5) / clip.h as f32;
            let line = texel(src_y + down * src_h, image.height) * wide;
            for (to, column) in self.row(r.x, y, r.w).iter_mut().zip(&columns) {
                let [red, green, blue, alpha] = texels[line + column];
                if alpha == 0 {
                    continue;
                }
                let color = sprite.paint.apply(Rgb::new(red, green, blue));
                let color = [color.r, color.g, color.b];
                let solid = over && alpha == u8::MAX && sprite.opacity == u8::MAX;
                if solid && sprite.brightness == u8::MAX {
                    to[..3].copy_from_slice(&color);
                    continue;
                }
                let alpha = unit(alpha) * opacity;
                for (to, from) in to.iter_mut().zip(color) {
                    let (from, under) = (unit(from) * bright, unit(*to));
                    *to = byte(if over {
                        from * alpha + under * (1.0 - alpha)
                    } else {
                        under + from * alpha
                    });
                }
            }
        }
    }
}
