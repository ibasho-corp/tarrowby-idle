//! The work's motions (ticket 0516, `docs/design/look.md`, *Motion*): each
//! [`Motion`] is a small scene, 1 to 2 seconds long, made of props that are
//! set down by a point. A scene is worked out as a list of [`Bit`]s from
//! the time alone ([`scene`]), then painted ([`paint`]), nothing of it past
//! its window: so any moment of it can be drawn, and tested without a
//! picture.
//!
//! A scene counts in the art's pixels, two of the console's, from its
//! focus: where the hand closes, the spade goes in, the bobber floats.

mod bench;
mod gather;
mod road;

use shuyi::assets::image::Picture;
use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::live::{self, Swing};
use crate::pages::PlanView;
use crate::skin::{Ink, Kit, Look, Skin};
use crate::view::Motion;

/// Console pixels to an art pixel.
const ZOOM: i32 = 2;
/// The part of a pan or a pot that is behind its food.
// check-text: not player text, a picture's name
const BACK: &str = "back";
/// Far past any window.
const FAR: i32 = 1_000;
/// The angles there are pictures of the spade at.
const SPADE: [i32; 8] = [0, 15, 30, 45, 60, 75, 90, 105];

/// What the work is done with and on: icon ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Work<'a> {
    /// How it looks.
    pub motion: Motion,
    /// The tool held.
    tool: Option<&'a str>,
    /// What it may bring, a different one each time round.
    brings: Vec<&'a str>,
    /// What goes into it.
    takes: Vec<&'a str>,
    /// What it makes.
    makes: &'a str,
}

impl<'a> Work<'a> {
    /// The work of `plan`, which makes `makes`.
    pub fn of(plan: &'a PlanView, makes: &'a str) -> Work<'a> {
        let finds = plan.finds.iter().map(|f| f.icon.id.as_str());
        let mut brings: Vec<&str> = finds.collect();
        // What digging is for is what lies on the spade.
        let named = matches!(plan.motion, Motion::Dig | Motion::Grub);
        if brings.is_empty() || named {
            brings = vec![makes];
        }
        Work {
            motion: plan.motion,
            tool: plan.tool.as_ref().map(|t| t.icon.id.as_str()),
            brings,
            takes: plan.takes.iter().map(|t| t.icon.id.as_str()).collect(),
            makes,
        }
    }
}

impl<'a> Work<'a> {
    /// Work on the thing of icon `thing`, by `motion`, with a tool or some
    /// of a material.
    pub fn on(
        motion: Motion,
        tool: Option<&'a str>,
        stuff: Option<&'a str>,
        thing: &'a str,
    ) -> Work<'a> {
        Work {
            motion,
            tool,
            brings: vec![thing],
            takes: stuff.into_iter().chain([thing]).collect(),
            makes: thing,
        }
    }
}

#[cfg(any(test, feature = "tools"))]
impl<'a> Work<'a> {
    /// Each step of `profile` over the thing of icon `thing`, with the first
    /// thing there is to do it with.
    pub fn steps(
        content: &'a rules::Content,
        profile: &'a rules::content::kinds::improve::ImproveDef,
        thing: &'a str,
    ) -> Vec<Self> {
        use rules::state::ImproveStep::{Material, Tool};
        let first = |step| {
            let mut items = content.items.iter();
            let one = items.find(|(_, d)| match step {
                Tool(kind) => d.tool.as_ref().is_some_and(|t| t.kind == kind),
                Material(tag) => d.tags.contains(&tag),
            });
            one.map(|(_, d)| d.icon.as_str())
        };
        let steps = profile.steps.iter();
        let work = steps.map(|step| {
            let motion = Motion::of_step(&step.id);
            match step.uses {
                Tool(_) => Work::on(motion, first(step.uses), None, thing),
                Material(_) => Work::on(motion, None, first(step.uses), thing),
            }
        });
        work.collect()
    }

    /// The work of `def` with everything it could take and bring, held in
    /// the first tool of its kind there is, or the `last`.
    pub fn shown(
        content: &'a rules::Content,
        def: &'a rules::content::kinds::action::ActionDef,
        last: bool,
    ) -> Self {
        use rules::content::kinds::action::Input;
        let icon = |item| content.items.get(item).icon.as_str();
        let kind = def.tool.as_ref().map(|t| t.kind);
        let held = |d: &rules::content::kinds::item::ItemDef| {
            kind.is_some() && d.tool.as_ref().map(|t| t.kind) == kind
        };
        let mut tools = content.items.iter().filter(|(_, d)| held(d));
        let tool = if last { tools.last() } else { tools.next() };
        let first = |input: &Input| match input {
            Input::Item { item, .. } => Some(icon(*item)),
            Input::Tag { tag, .. } => {
                let mut items = content.items.iter();
                let one = items.find(|(_, d)| d.tags.contains(tag));
                one.map(|(_, d)| d.icon.as_str())
            }
        };
        let motion = Motion::of(content, def, tool.is_some());
        let mut brings: Vec<&str> = def.gives(content).map(icon).collect();
        if motion == Motion::Dig {
            brings.truncate(1);
        }
        Work {
            motion,
            tool: tool.map(|(_, d)| d.icon.as_str()),
            makes: brings.first().copied().unwrap_or("unknown"),
            brings,
            takes: def.inputs.iter().filter_map(first).collect(),
        }
    }
}

/// What a bit of a scene is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What<'a> {
    /// A prop's picture, by its name.
    Prop(&'static str),
    /// The tool held (or the plain one of this icon), in a pose.
    Tool(&'a str, &'static str, i32),
    /// A thing's icon.
    Icon(&'a str),
    /// A crumb of a thing, in its own colours: the nth.
    Crumb(&'a str, i32),
    /// One of the four slices of a thing, from the left.
    Slice(&'a str, i32),
    /// A flat spot, so wide and tall.
    Dot(Ink, i32, i32),
    /// Light, so wide and so strong.
    Glow(i32, u8),
}

/// A bit of a scene, its middle at `(x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bit<'a> {
    what: What<'a>,
    x: i32,
    y: i32,
    /// Mirrored left to right.
    flip: bool,
    /// The part of the scene it shows in: left, top, right, foot.
    shown: [i32; 4],
}

/// A scene being set, at tick `t` of its `turn`th time round.
struct Set<'a> {
    work: &'a Work<'a>,
    t: i32,
    turn: usize,
    bits: Vec<Bit<'a>>,
}

impl<'a> Set<'a> {
    fn add(&mut self, what: What<'a>, x: i32, y: i32) -> &mut Bit<'a> {
        self.bits.push(Bit {
            what,
            x,
            y,
            flip: false,
            shown: [-FAR, -FAR, FAR, FAR],
        });
        let last = self.bits.len() - 1;
        &mut self.bits[last]
    }

    fn prop(&mut self, name: &'static str, x: i32, y: i32) -> &mut Bit<'a> {
        self.add(What::Prop(name), x, y)
    }

    /// The tool in `pose`, or without one the plain `other`.
    fn tool(&mut self, other: &'a str, part: &'static str, pose: i32, at: (i32, i32)) {
        let icon = self.work.tool.unwrap_or(other);
        self.add(What::Tool(icon, part, pose), at.0, at.1);
    }

    fn icon(&mut self, id: &'a str, x: i32, y: i32) -> &mut Bit<'a> {
        self.add(What::Icon(id), x, y)
    }

    fn dot(&mut self, ink: Ink, x: i32, y: i32, w: i32, h: i32) {
        self.add(What::Dot(ink, w, h), x, y);
    }

    /// What this time round brings.
    fn brought(&self) -> &'a str {
        let all = &self.work.brings;
        all.get(self.turn % all.len().max(1)).copied().unwrap_or("")
    }

    /// The `n`th thing that goes in, round and round; what it makes where
    /// nothing does.
    fn taken(&self, n: usize) -> &'a str {
        let all = &self.work.takes;
        let own = all.get(n % all.len().max(1)).copied();
        own.unwrap_or(self.work.makes)
    }

    /// From `a` to `b` while the time goes from `from` to `to`, slow at
    /// both ends.
    fn go(&self, from: i32, to: i32, a: i32, b: i32) -> i32 {
        let k = (self.t - from).clamp(0, to - from) * 256 / (to - from);
        let k = k * k / 256 * (768 - 2 * k) / 256;
        a + (b - a) * k / 256
    }

    /// The same, faster and faster: what falls.
    fn fall(&self, from: i32, to: i32, a: i32, b: i32) -> i32 {
        let k = (self.t - from).clamp(0, to - from) * 256 / (to - from);
        a + (b - a) * k / 256 * k / 256
    }

    /// How high an arc of `height` is between `from` and `to`.
    fn arc(&self, from: i32, to: i32, height: i32) -> i32 {
        let (at, of) = ((self.t - from).clamp(0, to - from), to - from);
        4 * height * at * (of - at) / (of * of)
    }

    /// Whether the time is in `from..to`.
    fn in_(&self, from: i32, to: i32) -> bool {
        (from..to).contains(&self.t)
    }

    /// Crumbs of `id` flying up and out from `(x, y)` at tick `from`.
    fn burst(&mut self, id: &'a str, from: i32, (x, y): (i32, i32), foot: i32) {
        self.spray(from, 24, |set, n, dx, dy| {
            if y + dy < foot {
                set.add(What::Crumb(id, n), x + dx, y + dy);
            }
        });
    }

    /// Spots of `inks` flying up and out from `(x, y)` at tick `from`.
    fn splash(&mut self, inks: [Ink; 2], from: i32, (x, y): (i32, i32)) {
        self.spray(from, 20, |set, n, dx, dy| {
            if dy <= 1 {
                let ink = inks[usize::from(n % 3 == 0)];
                set.dot(ink, x + dx, y + dy, 1 + n % 2, 1 + n % 2);
            }
        });
    }

    fn spray(&mut self, from: i32, life: i32, mut put: impl FnMut(&mut Self, i32, i32, i32)) {
        const OUT: [i32; 8] = [-5, 4, -9, 9, -2, 6, -6, 1];
        const UP: [i32; 8] = [11, 13, 8, 9, 15, 6, 5, 9];
        let age = self.t - from;
        if (0..life).contains(&age) {
            for (n, (dx, up)) in (0..).zip(OUT.into_iter().zip(UP)) {
                put(self, n, dx * age / 12, age * age / 14 - up * age / 8);
            }
        }
    }

    /// A ring on the water round `(x, y)`, `age` ticks old.
    fn ring(&mut self, x: i32, y: i32, age: i32) {
        if !(0..36).contains(&age) {
            return;
        }
        let r = 3 + age / 3;
        let ink = if age < 20 {
            Ink::Parchment
        } else {
            Ink::QlBlue
        };
        let h = 1 + r / 5;
        for (dx, dy, w) in [
            (-r, 0, 2),
            (r, 0, 2),
            (-r * 2 / 3, -h, 3),
            (r * 2 / 3, -h, 3),
            (-r / 2, h, 4),
            (r / 2, h, 4),
        ] {
            self.dot(ink, x + dx, y + dy, w, 1);
        }
    }

    /// Steam from `(x, y)`, three wisps of it.
    fn steam(&mut self, x: i32, y: i32) {
        for n in 0..3 {
            let age = (self.t + n * 13) % 40;
            let sway = [0, 1, 1, 0, -1, -1, 0, 0][usize::try_from(age / 5).unwrap_or(0)];
            let side = if age < 26 { 2 } else { 1 };
            let ink = if age < 20 { Ink::Parchment } else { Ink::Tan };
            self.dot(ink, x - 6 + n * 6 + sway, y - age / 3, side, side);
        }
    }

    /// A campfire whose logs lie at `y`.
    fn fire(&mut self, y: i32) {
        const FIRES: [&str; 3] = ["fire.0", "fire.1", "fire.2"];
        self.add(What::Glow(64, 120), 0, y);
        // All its frames as often in every scene's time.
        let n = usize::try_from(self.t / 7 % 3).unwrap_or(0);
        self.prop(FIRES[n], 0, y);
    }
}

/// What sets a scene.
type Script = fn(&mut Set<'_>);

impl Motion {
    /// Its scene, and how long that is in ticks: none for a swing, which is
    /// [`live::strike`]'s.
    const fn script(self) -> (i32, Script) {
        match self {
            Motion::Swing | Motion::Fell | Motion::Mine => (54, |_| {}),
            Motion::Pick => (96, gather::pick),
            Motion::Grub => (96, gather::grub),
            Motion::Cut => (110, gather::cut),
            Motion::Dig => (112, gather::dig),
            Motion::Rod => (132, gather::rod),
            Motion::Spear => (96, gather::spear),
            Motion::Trap => (120, gather::trap),
            Motion::Scoop => (100, gather::scoop),
            Motion::Pan => (100, bench::pan),
            Motion::Pot => (120, bench::pot),
            Motion::Roast => (96, bench::roast),
            Motion::Bake => (110, bench::bake),
            Motion::Knead => (72, bench::knead),
            Motion::Chop => (96, bench::chop),
            Motion::Pour => (104, bench::pour),
            Motion::Churn => (60, bench::churn),
            Motion::Mill => (96, bench::mill),
            Motion::Saw => (116, bench::saw),
            Motion::Carve => (96, bench::carve),
            Motion::Nail => (90, bench::nail),
            Motion::Forge => (90, bench::forge),
            Motion::Smelt => (90, bench::smelt),
            Motion::Fit => (100, bench::fit),
            Motion::Heat => (90, bench::heat),
            Motion::File => (80, bench::file),
            Motion::Quench => (108, bench::quench),
            Motion::Rub => (96, bench::rub),
            Motion::Lay => (110, road::lay),
            Motion::Break => (100, road::break_stone),
            Motion::Throw => (108, bench::throw),
            Motion::Chisel => (90, bench::chisel),
            Motion::Sew => (96, bench::sew),
            Motion::Twist => (72, bench::twist),
            Motion::Stir => (96, bench::stir),
            Motion::Shoot => (84, gather::shoot),
            Motion::Milk => (72, gather::milk),
            Motion::Stroke => (84, gather::stroke),
        }
    }

    /// Whether it is done at its place, not at the bench.
    pub const fn outdoors(self) -> bool {
        matches!(
            self,
            Motion::Fell
                | Motion::Mine
                | Motion::Pick
                | Motion::Cut
                | Motion::Dig
                | Motion::Grub
                | Motion::Rod
                | Motion::Spear
                | Motion::Trap
                | Motion::Scoop
                | Motion::Lay
                | Motion::Shoot
                | Motion::Milk
                | Motion::Stroke
        )
    }

    /// Where its focus is across its window, a percent: left of the middle
    /// outdoors, clear of the tray in the window's corner.
    const fn focus(self) -> i32 {
        match self {
            Motion::Dig => 34,
            Motion::Pick | Motion::Cut | Motion::Grub => 46,
            Motion::Rod | Motion::Spear | Motion::Trap | Motion::Scoop | Motion::Shoot => 45,
            _ => 50,
        }
    }
}

/// The scene of `work` at `now`, from the back to the front.
fn scene<'a>(work: &'a Work<'a>, now: u64) -> Vec<Bit<'a>> {
    let (length, script) = work.motion.script();
    let ticks = u64::try_from(length).unwrap_or(1);
    let mut set = Set {
        work,
        t: i32::try_from(now % ticks).unwrap_or(0),
        turn: usize::try_from(now / ticks).unwrap_or(0),
        bits: Vec::new(),
    };
    script(&mut set);
    set.bits
}

/// Paints `work` in the window `within`.
pub fn paint(skin: &dyn Skin, work: &Work<'_>, within: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let motion = work.motion;
    let how = match motion {
        Motion::Swing | Motion::Fell => Some((Ink::Vellum, false)),
        Motion::Mine => Some((Ink::Iron, true)),
        _ => None,
    };
    if let Some((chip, from_right)) = how {
        let mark = (within.x + within.w / 2 - 4, within.y + within.h * 2 / 3);
        let how = Swing { chip, from_right };
        live::strike(skin, work.tool, mark, within, how, look, buf);
        return;
    }
    // Inside its frame.
    let edge = if motion.outdoors() { 6 } else { 4 };
    let (w, h) = (within.w - 2 * edge, within.h - 2 * edge);
    let room = Rect::new(within.x + edge, within.y + edge, w, h);
    let focus = (
        room.x + w * motion.focus() / 200 * 2,
        room.y + h * if motion.outdoors() { 58 } else { 50 } / 200 * 2,
    );
    let mut kit = Kit::new(skin, look, buf);
    for bit in scene(work, look.now()) {
        paint_bit(skin, &mut kit, &bit, focus, room);
    }
}

/// What `a` and `b` share.
fn both(a: PxRect, b: PxRect) -> PxRect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, foot) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect::new(x, y, (right - x).max(0), (foot - y).max(0))
}

/// The picture of the tool of icon `icon` in a pose, if one is drawn.
fn held(skin: &dyn Skin, icon: &str, part: &str, pose: i32) -> Option<Picture> {
    let art = skin.art()?;
    let by = |name: String| art.prop(&name);
    if part.is_empty() {
        by(format!("{icon}.{pose}"))
    } else {
        by(format!("{icon}.{part}.{pose}")).or_else(|| by(format!("{icon}.{part}")))
    }
}

/// Paints `bit` round `focus`, no part of it out of `room`.
fn paint_bit(skin: &dyn Skin, kit: &mut Kit<'_>, bit: &Bit<'_>, focus: (i32, i32), room: PxRect) {
    let (x, y) = (focus.0 + bit.x * ZOOM, focus.1 + bit.y * ZOOM);
    let [left, top, right, foot] = bit.shown;
    let shown = Rect::new(
        focus.0 + left * ZOOM,
        focus.1 + top * ZOOM,
        (right - left) * ZOOM,
        (foot - top) * ZOOM,
    );
    let room = both(room, shown);
    let whole = |p: Picture| (p, PxRect::from(p.rect));
    // A quarter of an icon's width, or a crumb of it.
    let part = |icon: &str, dx: i32, dy: i32, w: i32, h: i32| {
        let (p, all) = whole(skin.picture_of(icon)?);
        Some((p, both(all, Rect::new(all.x + dx, all.y + dy, w, h))))
    };
    let (found, icon) = match bit.what {
        What::Dot(ink, w, h) => {
            let at = Rect::new(x - w / 2 * ZOOM, y - h / 2 * ZOOM, w * ZOOM, h * ZOOM);
            kit.fill(both(at, room), ink);
            return;
        }
        What::Glow(size, strength) => {
            kit.glow_in(x, y, size * ZOOM, strength, room);
            return;
        }
        What::Prop(name) => (skin.art().and_then(|a| a.prop(name)).map(whole), ""),
        What::Tool(icon, part, pose) => {
            let own = held(skin, icon, part, pose).map(whole);
            // A tool not drawn for the hand yet is its icon.
            let icon = if part == BACK { "" } else { icon };
            (own.or_else(|| skin.picture_of(icon).map(whole)), icon)
        }
        What::Icon(icon) => (skin.picture_of(icon).map(whole), icon),
        What::Crumb(icon, n) => {
            let (dx, dy) = ([7, 5, 9, 6, 8][at(n, 5)], [7, 9, 6, 10, 8][at(n, 5)]);
            let side = 1 + i32::from(n % 3 != 2);
            (part(icon, dx, dy, side, side), "")
        }
        What::Slice(icon, n) => (part(icon, n * 4, 0, 4, 16), ""),
    };
    if let Some((picture, src)) = found {
        let dest = Rect::new(x - src.w, y - src.h, src.w * ZOOM, src.h * ZOOM);
        kit.picture(picture, src, dest, room, bit.flip);
    } else if !icon.is_empty() {
        glyph(kit, icon, (x, y), room);
    } else if let What::Prop(name) = bit.what {
        // Without its picture a prop is a letter: `hand.open` is `prop.hand`.
        let kind = name.split('.').next().unwrap_or(name);
        glyph(kit, &format!("prop.{kind}"), (x, y), room);
    }
}

/// The glyph of `icon` at `(x, y)`, if it is well inside `room`.
fn glyph(kit: &mut Kit<'_>, icon: &str, (x, y): (i32, i32), room: PxRect) {
    let at = Rect::new(x - 16, y - 16, 32, 32);
    if both(at, room) == at {
        kit.icon(icon, false, at);
    }
}

/// `n` round and round in a list of `of`.
fn at(n: i32, of: usize) -> usize {
    usize::try_from(n.max(0)).unwrap_or(0) % of
}

#[cfg(test)]
mod tests;
