//! The painter of the homestead's yard (ticket 0625, `docs/design/look.md`): the
//! land in its season, and on it all that stands, the far things first; the
//! house round what is in it; fires, embers and smoke where something burns; a
//! frame round what is being built, its courses rising in it; the animals in
//! their pens and the pets about the yard. Everything there is a `YARD` hit
//! ([`crate::pages::yard`]).
//!
//! What was just built drops into place in a puff of dust. All of it moves by
//! the look's time alone. Without the yard's pictures each thing is its icon in
//! a tray.

use shuyi::assets::image::Picture;
use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::{Blend, Layer, PxRect, Sprite};

use crate::pages::yard::{Heat, WALKER, Walker, YardThing, YardView};
use crate::shell::layout::Region;
use crate::skin::space::{S1, S2, S3};
use crate::skin::yard::{Stand, YardArt};
use crate::skin::{Face, Ink, Kit, Look, Rim, Skin, motion, widget};

/// The console's pixels to one of the yard's.
const ZOOM: i32 = 2;
/// The house, which is there from the start: what is behind what stands in it,
/// and what is before.
// check-text: not player text, a picture's name
const HOUSE: &str = "house";
/// How long a thing falls into place, in ticks; then it bounces, and the dust
/// flies.
const FALLS: i32 = 14;
/// The ticks of its bounce.
const BOUNCE: i32 = 12;
/// The ticks a picture of the dust shows, of the fire, of the embers and of
/// the smoke.
const DUST: u64 = 5;
const FIRE: u64 = 7;
const EMBERS: u64 = 26;
const SMOKE: u64 = 9;
/// Where those that walk in the yard go: from, how far, and their feet.
const WALKS: [(i32, i32, i32); 6] = [
    (276, 44, 111),
    (150, 34, 110),
    (222, 40, 111),
    (384, 40, 111),
    (330, 42, 111),
    (428, 44, 111),
];
/// How far behind their pen's front rail the animals stand, one after another.
const BEHIND: [i32; 3] = [1, 3, 2];
/// A tray, where the yard has no pictures.
const TRAY: i32 = 44;

/// The yard over `r`, its foot and middle on `r`'s.
struct Yard<'a, 'b> {
    kit: Kit<'a>,
    art: &'b YardArt,
    look: &'b Look,
    /// The time: one moment for a player who wants less movement.
    now: u64,
    r: PxRect,
    /// Where the land's top left is.
    from: (i32, i32),
}

/// How a picture is laid down.
#[derive(Clone, Copy)]
struct How {
    opacity: u8,
    blend: Blend,
    flip: bool,
}

const WHOLE: How = How {
    opacity: u8::MAX,
    blend: Blend::Alpha,
    flip: false,
};

/// One that walks about, at a moment.
struct Step {
    picture: Picture,
    to: (i32, i32),
    right: bool,
    foot: i32,
}

/// What stands on the land, in the order of how near it is.
enum Part<'a> {
    /// A picture alone.
    Plain(String),
    /// The `n`th thing.
    Thing(u32, &'a YardThing),
    /// The `n`th animal of the pens.
    Animal(usize, &'a Walker),
    /// The `n`th that walks about.
    Walker(u32, &'a Walker),
}

/// Paints `view` over `r`; says whether it has pictures for it.
pub fn paint(
    skin: &dyn Skin,
    view: &YardView,
    r: PxRect,
    look: &Look,
    buf: &mut GlyphBuffer,
) -> bool {
    let mut kit = Kit::new(skin, look, buf);
    kit.fill(r, Ink::Hide);
    let Some(art) = skin.art().and_then(|art| art.yard()) else {
        trays(&mut kit, view, r);
        return false;
    };
    let from = (
        r.x + (r.w - art.size.0 * ZOOM) / 4 * 2,
        r.y + r.h - art.size.1 * ZOOM,
    );
    let now = if look.is_still() { 0 } else { look.now() };
    let mut yard = Yard {
        kit,
        art,
        look,
        now,
        r,
        from,
    };
    if let Some(land) = art.land(&view.season) {
        yard.put(land, (0, 0), WHOLE);
    }
    yard.walkers(&view.walkers);
    for (_, part) in parts(art, view) {
        match part {
            Part::Plain(name) => yard.plain(&name),
            Part::Thing(n, thing) => yard.thing(n, thing),
            Part::Animal(n, one) => yard.animal(n, one, view),
            Part::Walker(n, one) => yard.walker(n, one),
        }
    }
    true
}

/// All of `view` that `art` has pictures of, the farthest first.
// check-text: not player text, pictures' names
fn parts<'a>(art: &YardArt, view: &'a YardView) -> Vec<(i32, Part<'a>)> {
    let mut all: Vec<(i32, Part<'a>)> = Vec::new();
    let plain = |all: &mut Vec<(i32, Part<'a>)>, name: String| {
        if let Some(stand) = art.thing(&name) {
            all.push((stand.foot, Part::Plain(name)));
        }
    };
    plain(&mut all, HOUSE.to_owned());
    let own = format!("{HOUSE}.front.{}", view.season);
    let front = art.thing(&own).map(|_| own);
    plain(&mut all, front.unwrap_or_else(|| format!("{HOUSE}.front")));
    for (n, thing) in (0u32..).zip(&view.things) {
        let next = thing.next.as_ref().map(|(name, _)| name);
        let shown = if thing.picture.is_empty() {
            next.unwrap_or(&thing.picture)
        } else {
            &thing.picture
        };
        if let Some(stand) = art.thing(shown) {
            all.push((stand.foot, Part::Thing(n, thing)));
            plain(&mut all, format!("{shown}.mid"));
            plain(&mut all, format!("{shown}.front"));
        }
    }
    let rails = rails(art, view);
    for (n, one) in view.herd.iter().enumerate() {
        if let Some((_, foot)) = place(&rails, n) {
            all.push((foot, Part::Animal(n, one)));
        }
    }
    for ((n, one), walk) in (0u32..).zip(&view.walkers).zip(WALKS) {
        all.push((walk.2, Part::Walker(n, one)));
    }
    all.sort_by_key(|(foot, _)| *foot);
    all
}

/// The rails the pens of `view` have before them, the farther row's first.
// check-text: not player text, pictures' names
fn rails<'a>(art: &'a YardArt, view: &YardView) -> Vec<&'a Stand> {
    let of = |t: &YardThing| -> Vec<&'a Stand> {
        let parts = ["mid", "front"].into_iter();
        parts
            .filter_map(|part| art.thing(&format!("{}.{part}", t.picture)))
            .collect()
    };
    let pens = |t: &&YardThing| t.of.starts_with("pens.");
    view.things.iter().find(pens).map_or_default(of)
}

/// Which of the `rails` the `n`th animal stands behind, and its feet.
fn place<'a>(rails: &[&'a Stand], n: usize) -> Option<(&'a Stand, i32)> {
    let row = rails.len().max(1);
    let rail = *rails.get(n % row)?;
    Some((rail, rail.foot - BEHIND[n / row % BEHIND.len()]))
}

/// Where one that walks `span` and back is at `now`, a step in `step` ticks and
/// a rest of `rest` at each end: how far it is, whether it goes right, and
/// whether it walks.
fn stroll(now: u64, span: i32, step: u64, rest: u64) -> (i32, bool, bool) {
    let far = u64::try_from(span.max(1)).unwrap_or(1);
    let leg = far * step.max(1) + rest;
    let at = now % (2 * leg);
    let out = at < leg;
    let gone = (at % leg / step.max(1)).min(far);
    let x = if out { gone } else { far - gone };
    (i32::try_from(x).unwrap_or(0), out, gone < far)
}

/// How far above its place a thing is, `age` ticks after it was put up.
fn above(age: i32) -> i32 {
    match age {
        ..FALLS => (FALLS - age) * (FALLS - age) / 10,
        _ if age < FALLS + BOUNCE => {
            let at = u64::try_from(age - FALLS).unwrap_or(0);
            motion::pulse(at, u64::try_from(BOUNCE).unwrap_or(1), 3)
        }
        _ => 0,
    }
}

/// How wide and tall `picture` is.
fn size(picture: Picture) -> (i32, i32) {
    let r = PxRect::from(picture.rect);
    (r.w, r.h)
}

impl Yard<'_, '_> {
    /// Where the yard's `(x, y)` is on the console.
    const fn at(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (self.from.0 + x * ZOOM, self.from.1 + y * ZOOM)
    }

    /// The part of `r` inside the yard's window.
    fn inside(&self, r: PxRect) -> PxRect {
        let (x, y) = (r.x.max(self.r.x), r.y.max(self.r.y));
        let right = (r.x + r.w).min(self.r.x + self.r.w);
        let foot = (r.y + r.h).min(self.r.y + self.r.h);
        Rect::new(x, y, (right - x).max(0), (foot - y).max(0))
    }

    /// `picture` with its top left at `to` on the land; says where it is on
    /// the console.
    fn put(&mut self, picture: Picture, to: (i32, i32), how: How) -> PxRect {
        self.part(picture, 0, to, how)
    }

    /// [`put`](Self::put) without the `less` rows at its top.
    fn part(&mut self, picture: Picture, less: i32, to: (i32, i32), how: How) -> PxRect {
        let mut src = PxRect::from(picture.rect);
        src.y += less;
        src.h -= less;
        let (x, y) = self.at((to.0, to.1 + less));
        let dest = Rect::new(x, y, src.w * ZOOM, src.h * ZOOM);
        let shown = self.inside(dest);
        if src.h > 0 && !shown.is_empty() {
            let mut sprite = Sprite::new(picture.image, src, dest, Layer::Under);
            sprite.clip = shown;
            sprite.opacity = how.opacity;
            sprite.blend = how.blend;
            sprite.flip_x = how.flip;
            self.kit.buf.add_sprite(sprite);
        }
        shown
    }

    /// Move `name`'s picture at the time, each shown for `ticks`.
    fn frame(&self, name: &str, ticks: u64) -> Option<Picture> {
        let all = self.art.moves(name);
        let of = u64::try_from(all.len()).ok().filter(|&n| n > 0)?;
        let at = usize::try_from(self.now / ticks % of).ok()?;
        all.get(at).copied()
    }

    /// The light of a fire at `(x, y)`, `across` wide.
    fn light(&mut self, at: (i32, i32), across: i32, most: i32) {
        let part = i32::from(motion::flicker(self.now + u64::from(at.0.unsigned_abs())));
        let strength = u8::try_from(most * part / 100).unwrap_or(u8::MAX);
        let (x, y) = self.at(at);
        self.kit.glow_in(x, y, across * ZOOM, strength, self.r);
    }

    /// Smoke `name` from `(x, y)`.
    fn smoke(&mut self, name: &str, (x, y): (i32, i32)) {
        if let Some(smoke) = self.frame(name, SMOKE) {
            let tall = size(smoke).1;
            self.put(smoke, (x - 5, y - tall + 2), WHOLE);
        }
    }

    /// What is there by itself: the house's parts, a pen's front rail.
    fn plain(&mut self, name: &str) {
        let Some(stand) = self.art.thing(name) else {
            return;
        };
        self.put(stand.picture, stand.to, WHOLE);
        // Somebody is home.
        if let Some(at) = stand.smoke {
            self.smoke("smoke", at);
        }
    }

    /// What burns in `stand` while its fire is `heat`.
    // check-text: not player text, pictures' names
    fn fire(&mut self, stand: &Stand, heat: Heat) {
        let Some((kind, x, y)) = stand.fire.as_ref().filter(|_| heat != Heat::Cold) else {
            return;
        };
        let (x, y) = (*x, *y);
        let lit = heat == Heat::Lit;
        let (name, ticks) = if lit {
            (format!("fire.{kind}"), FIRE)
        } else {
            (format!("embers.{kind}"), EMBERS)
        };
        if let Some(fire) = self.frame(&name, ticks) {
            let (w, h) = size(fire);
            self.put(fire, (x - w / 2, y - h + 1), WHOLE);
        }
        if !lit {
            self.light((x, y - 2), 26, 90);
            return;
        }
        match kind.as_str() {
            "vents" => {
                if let Some(at) = stand.smoke {
                    self.smoke("smoke.thick", at);
                }
                return;
            }
            "lamp" => return self.light((x, y), 60, 170),
            _ => {}
        }
        self.light((x, y - 3), 84, 120);
        self.light((x, y - 3), 34, 120);
        if let Some(at) = stand.smoke {
            self.smoke("smoke", at);
        }
    }

    /// The `n`th thing, `thing`: a `YARD` hit.
    // check-text: not player text, pictures' names
    fn thing(&mut self, n: u32, thing: &YardThing) {
        let mut hit = None;
        let art = self.art;
        if let Some(stand) = art.thing(&thing.picture) {
            let full = art
                .thing(&format!("{}.busy", thing.picture))
                .filter(|_| thing.busy);
            let picture = full.unwrap_or(stand).picture;
            let age = thing.age.filter(|_| !self.kit.is_still());
            let age = age.and_then(|age| i32::try_from(age).ok());
            let to = (stand.to.0, stand.to.1 - age.map_or(0, above));
            let opacity = age.map_or(255, |age| (60 + age * 40).min(255));
            let how = How {
                opacity: u8::try_from(opacity).unwrap_or(u8::MAX),
                ..WHOLE
            };
            let at = self.put(picture, to, how);
            hit = Some(at);
            self.glint(picture, to, n, false);
            self.fire(stand, thing.heat);
            if let Some(age) = age {
                self.dust(stand, age);
            }
        }
        if let Some((name, done)) = &thing.next {
            if hit.is_none()
                && let Some(stand) = art.thing(name)
            {
                self.rising(stand, *done);
            }
            if let Some(frame) = art.thing(&format!("{}.scaffold", thing.of)) {
                let at = self.put(frame.picture, frame.to, WHOLE);
                if hit.is_none() {
                    self.glint(frame.picture, frame.to, n, false);
                    hit = Some(at);
                }
            }
        }
        let Some(at) = hit else {
            return;
        };
        self.kit.buf.hit(at, widget::YARD, n);
        if thing.waits {
            self.kit.spark(at.x + at.w / 2 - 7, at.y - 2);
        }
        if thing.selected {
            self.arrow(at);
        }
    }

    /// As much of `stand` as is built, from its foot up.
    fn rising(&mut self, stand: &Stand, (done, of): (u32, u32)) {
        let tall = size(stand.picture).1;
        let up = i64::from(tall) * i64::from(done) / i64::from(of.max(1));
        let less = tall - i32::try_from(up).unwrap_or(0);
        self.part(stand.picture, less, stand.to, WHOLE);
    }

    /// The light on the `n`th thing while the pointer is over it.
    fn glint(&mut self, picture: Picture, to: (i32, i32), n: u32, flip: bool) {
        let over = self.look.over();
        if over.is_some_and(|o| o.widget == widget::YARD.0 && o.item == n) {
            let how = How {
                opacity: 90,
                blend: Blend::Add,
                flip,
            };
            self.put(picture, to, how);
        }
    }

    /// The dust round the foot of `stand`, `age` ticks after it was put up.
    fn dust(&mut self, stand: &Stand, age: i32) {
        let Ok(age) = u64::try_from(age - FALLS + 1) else {
            return;
        };
        let all = self.art.moves("dust");
        let puff = usize::try_from(age / DUST).ok().and_then(|n| all.get(n));
        if let Some(&puff) = puff {
            let ((w, h), wide) = (size(puff), size(stand.picture).0);
            let foot = stand.to.1 + size(stand.picture).1;
            self.put(puff, (stand.to.0 + (wide - w) / 2, foot - h + 1), WHOLE);
        }
    }

    /// An arrow over `at`, the one picked.
    fn arrow(&mut self, at: PxRect) {
        let up = motion::pulse(self.now, 60, 2) * ZOOM;
        let (x, y) = (at.x + at.w / 4 * 2, (at.y - 8 - up).max(self.r.y + 2));
        for (rim, ink) in [(2, Ink::Shade), (0, Ink::Lit)] {
            for step in 0..4 {
                let half = 8 - 2 * step;
                let bar = Rect::new(x - half, y + 2 * step, 2 * half, 2);
                let bar = Rect::new(bar.x - rim, bar.y - rim, bar.w + 2 * rim, 2 + 2 * rim);
                self.kit.fill(bar, ink);
            }
        }
    }

    /// The `n`th animal of the pens, `one`, between their rails.
    fn animal(&mut self, n: usize, one: &Walker, view: &YardView) {
        let rails = rails(self.art, view);
        let (Some((rail, foot)), Some(&picture)) =
            (place(&rails, n), self.art.moves(&one.picture).first())
        else {
            return;
        };
        let (left, wide) = (rail.to.0, size(rail.picture).0);
        let late = u64::try_from(n).unwrap_or(0) * 731;
        let (w, h) = size(picture);
        // Each has its own stretch of the row, so that none hides another.
        let row = rails.len().max(1);
        let beside = (view.herd.len() - n % row).div_ceil(row).max(1);
        let part = |n: usize| i32::try_from(n).unwrap_or(0);
        let stretch = (wide - w - 6).max(1);
        let from = stretch * part(n / row) / part(beside);
        let span = (stretch / part(beside)).max(1);
        let (x, right, walks) = stroll(self.now + late, span, 11, 420);
        let hop = i32::from(walks && x % 4 < 2);
        let how = How {
            flip: right,
            ..WHOLE
        };
        self.put(picture, (left + 3 + from + x, foot - h - hop), how);
    }

    /// The `n`th that walks about, `one`, at the time: its picture, where its
    /// top left is, whether it goes right, and how high it is over its feet.
    fn step(&self, n: u32, one: &Walker) -> Option<Step> {
        let at = usize::try_from(n).unwrap_or(0) % WALKS.len();
        let (from, span, foot) = WALKS[at];
        let now = self.now + u64::from(n) * 977;
        let (x, right, walks) = stroll(now, span, 6 + u64::from(n % 3), 300 + 90 * u64::from(n));
        let all = self.art.moves(&one.picture);
        // Two pictures: a step each while it walks, a breath each while it
        // rests.
        let turn = if walks {
            u64::from(x.unsigned_abs()) / 3
        } else {
            now / 48
        };
        let of = u64::try_from(all.len()).ok().filter(|&of| of > 0)?;
        let picture = *all.get(usize::try_from(turn % of).ok()?)?;
        let id = one.picture.split_once('.').map_or("", |(_, id)| id);
        let pets = self.kit.pets();
        let up = if pets.is_some_and(|pets| pets.flies(id)) {
            22 + motion::pulse(now, 130, 5)
        } else {
            i32::from(walks && x % 4 < 2)
        };
        Some(Step {
            picture,
            to: (from + x, foot - size(picture).1 - up),
            right,
            foot,
        })
    }

    /// The `YARD` hits of those that walk about: before the others, so that what
    /// they walk by is clicked and not they.
    fn walkers(&mut self, all: &[Walker]) {
        // cut: there is a walk for each that the view may have.
        for (n, one) in (0u32..).zip(all.iter().take(WALKS.len())) {
            let Some(step) = self.step(n, one) else {
                continue;
            };
            let ((x, y), (w, h)) = (self.at(step.to), size(step.picture));
            let at = self.inside(Rect::new(x, y, w * ZOOM, h * ZOOM));
            self.kit.buf.hit(at, widget::YARD, WALKER + n);
        }
    }

    /// The `n`th that walks about, `one`.
    fn walker(&mut self, n: u32, one: &Walker) {
        let Some(step) = self.step(n, one) else {
            return;
        };
        let how = How {
            flip: step.right,
            ..WHOLE
        };
        let wide = size(step.picture).0;
        let (left, low) = self.at((step.to.0 + 2, step.foot - 1));
        self.kit
            .fill(Rect::new(left, low, (wide - 4) * ZOOM, ZOOM), Ink::Shade);
        self.put(step.picture, step.to, how);
        self.glint(step.picture, step.to, WALKER + n, step.right);
    }
}

/// Every thing's icon in a tray over `r`, where the files have no yard: dim
/// what isn't there.
fn trays(kit: &mut Kit<'_>, view: &YardView, r: PxRect) {
    let (mut x, mut y) = (r.x + S3, r.y + 72);
    for (n, thing) in (0..).zip(&view.things) {
        if x + TRAY > r.x + r.w - S3 {
            (x, y) = (r.x + S3, y + TRAY + S1);
        }
        if y + TRAY > r.y + r.h {
            return;
        }
        let at = Rect::new(x, y, TRAY, TRAY);
        let absent = thing.picture.is_empty();
        let rim = if thing.selected {
            Rim::Picked
        } else if absent {
            Rim::Empty
        } else {
            Rim::Common
        };
        kit.item(&thing.icon.id, absent, at, rim);
        kit.buf.hit(at, widget::YARD, n);
        x += TRAY + S1;
    }
}

/// The name of what the pointer is over in the yard over `place`, on a tag above
/// it: over all that is painted there but the page's `title`, and beside the
/// `notices`, which come over it.
// check-text: not a data name, the view's words in the player's language
pub fn label(
    skin: &dyn Skin,
    (view, title): (&YardView, &str),
    (head, notices): (&Region, &[PxRect]),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let place = head.px();
    let Some(over) = look.over().filter(|o| o.widget == widget::YARD.0) else {
        return;
    };
    let at = buf.hits().iter().rev().find(|h| over.is(h)).map(|h| h.rect);
    let (Some(at), Some((name, note, _))) = (at, view.at(over.item)) else {
        return;
    };
    let mut kit = Kit::new(skin, look, buf);
    let room = place.w - 4 * S2;
    let (name, note) = (
        kit.fitted(Face::Body, name, room),
        kit.fitted(Face::Note, note, room),
    );
    let wide = kit
        .width(Face::Body, &name)
        .max(kit.width(Face::Note, &note));
    let first = kit.line_height(Face::Body);
    let second = if note.is_empty() {
        0
    } else {
        kit.line_height(Face::Note)
    };
    let (tag_w, tag_h) = (
        (wide + 2 * S3 + 1) / 2 * 2,
        (first + second + S2 + 1) / 2 * 2,
    );
    let x = at.x + (at.w - tag_w) / 2;
    let x = x.clamp(
        place.x + S1,
        (place.x + place.w - tag_w - S1).max(place.x + S1),
    ) / 2
        * 2;
    let up = at.y - tag_h - S3;
    let y = if up >= place.y { up } else { at.y + at.h + S1 };
    let y = y.min(place.y + place.h - tag_h).max(place.y) / 2 * 2;
    let under = |one: &&PxRect| one.intersect(&Rect::new(x, y, tag_w, tag_h)).is_some();
    let free = notices.iter().filter(under).map(|one| one.x - tag_w - S1);
    let x = free.fold(x, i32::min).max(place.x + S1) / 2 * 2;
    let title = super::header::title_in(&kit, title, head);
    let beside = x >= title.x + title.w || x + tag_w <= title.x;
    let y = if beside || y >= title.y + title.h || y + tag_h <= title.y {
        y
    } else {
        (title.y + title.h + S1 + 1) / 2 * 2
    };
    let tag = Rect::new(x, y, tag_w, tag_h);
    kit.fill(tag, Ink::Shade);
    kit.tag(tag, true);
    kit.text_center(Face::Body, &name, tag, y + 3, Ink::Parchment);
    if second > 0 {
        kit.text_center(Face::Note, &note, tag, y + 2 + first, Ink::Tan);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_built_falls_into_place_bounces_once_and_rests() {
        let up: Vec<i32> = (0..40).map(above).collect();
        assert!(up[0] > 15 && up[..14].windows(2).all(|w| w[0] >= w[1]));
        assert_eq!((up[14], up[20], up[26], up[39]), (0, 3, 0, 0), "{up:?}");
    }

    #[test]
    fn one_that_walks_goes_there_rests_and_comes_back() {
        let at = |now| stroll(now, 10, 5, 20);
        assert_eq!(at(0), (0, true, true));
        assert_eq!(at(25), (5, true, true));
        assert_eq!(at(60), (10, true, false));
        assert_eq!(at(70), (10, false, true));
        assert_eq!(at(95), (5, false, true));
        assert_eq!(at(139), (0, false, false));
        assert_eq!(at(140), at(0));
    }
}
