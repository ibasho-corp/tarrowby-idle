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
mod brook;
mod craft;
mod gather;
mod ranch;
mod road;
mod tree;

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
/// The shortest and the longest a scene that keeps a job's time is set.
const SHORTEST: i32 = 54;
const LONGEST: i32 = 3_600;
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
    /// The action whose card it is on.
    place: Option<&'a str>,
    /// How far the job is, of how long, in ticks.
    job: Option<(u32, u32)>,
    /// The tray over the window's corner, which what is found goes to.
    tray: Option<PxRect>,
}

impl<'a> Work<'a> {
    /// The work of `plan`, which makes `makes`.
    pub fn of(plan: &'a PlanView, makes: &'a str) -> Work<'a> {
        let finds = plan.finds.iter().map(|f| f.icon.id.as_str());
        let mut brings: Vec<&str> = finds.collect();
        if brings.is_empty() || plan.motion.is_for_one() {
            brings = vec![makes];
        }
        Work {
            motion: plan.motion,
            tool: plan.tool.as_ref().map(|t| t.icon.id.as_str()),
            brings,
            takes: plan.takes.iter().map(|t| t.icon.id.as_str()).collect(),
            makes,
            ..Work::default()
        }
    }

    /// The same on the card of `action`, with its tray at `tray`, its job so
    /// far on: work of one long sweep keeps the time of the job's bar.
    #[must_use]
    pub fn on_card(mut self, action: &'a str, job: Option<(u32, u32)>, tray: PxRect) -> Self {
        self.place = Some(action);
        self.job = job;
        self.tray = Some(tray);
        self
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
            ..Work::default()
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
        use rules::state::ImproveStep::{Inputs, Material, Tool};
        let first = |step| {
            let mut items = content.items.iter();
            let one = items.find(|(_, d)| match step {
                Tool(kind) => d.tool.as_ref().is_some_and(|t| t.kind == kind),
                Material(tag) => d.tags.contains(&tag),
                // The action's own: here any stone.
                Inputs => d.tags.contains(&profile.restore),
            });
            one.map(|(_, d)| d.icon.as_str())
        };
        let steps = profile.steps.iter();
        let work = steps.map(|step| {
            let motion = Motion::of_step(&step.id);
            match step.uses {
                Tool(_) => Work::on(motion, first(step.uses), None, thing),
                Material(_) | Inputs => Work::on(motion, None, first(step.uses), thing),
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
        // As on its card, whose icon stands for an action that gives nothing.
        let makes = crate::pages::action_icon_id(content, def);
        let mut brings: Vec<&str> = def.gives(content).map(icon).collect();
        if brings.is_empty() || motion.is_for_one() {
            brings = vec![makes];
        }
        Work {
            motion,
            tool: tool.map(|(_, d)| d.icon.as_str()),
            makes,
            brings,
            takes: def.inputs.iter().filter_map(first).collect(),
            place: Some(def.id.as_str()),
            ..Work::default()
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

/// The window a scene is set in, counted from the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stage {
    /// How wide what is worked on is.
    wide: i32,
    /// The middle of the tray.
    tray: (i32, i32),
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            wide: 20,
            tray: (46, 14),
        }
    }
}

/// A scene being set, at tick `t` of `long`, its `turn`th time round.
struct Set<'a> {
    work: &'a Work<'a>,
    stage: Stage,
    t: i32,
    long: i32,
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

    /// What is found, `id`, on its way from `(x, y)` to the middle of the
    /// tray, which it ends behind.
    fn found(&mut self, id: &'a str, from: i32, to: i32, (x, y): (i32, i32)) {
        if self.in_(from, to) {
            let (left, top) = self.stage.tray;
            let x = self.go(from, to, x, left);
            let y = self.go(from, to, y, top) - self.arc(from, to, 9);
            self.icon(id, x, y);
        }
    }

    /// A spark of light that opens and closes at `(x, y)` from tick `from`.
    fn glint(&mut self, from: i32, (x, y): (i32, i32)) {
        if self.in_(from, from + 14) {
            let long = 1 + self.arc(from, from + 14, 3) * 2;
            self.dot(Ink::HeatTip, x, y, long, 1);
            self.dot(Ink::HeatTip, x, y, 1, long);
        }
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
            Motion::Swing => (54, |_| {}),
            Motion::Fell => (54, tree::fell),
            Motion::Mine => (54, tree::mine),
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
            Motion::Knead => (108, bench::knead),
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
            Motion::Chisel => (98, bench::chisel),
            Motion::Sew => (96, bench::sew),
            Motion::Spin => (120, bench::spin),
            Motion::Twist => (120, bench::twist),
            Motion::Stir => (96, bench::stir),
            Motion::Shoot => (84, gather::shoot),
            Motion::Milk => (112, ranch::milk),
            Motion::Wash => (132, brook::wash),
            Motion::Sift => (132, brook::sift),
            Motion::Feed => (110, ranch::feed),
            Motion::Groom => (100, ranch::groom),
            Motion::Shear => (120, ranch::shear),
            Motion::Offer => (110, ranch::offer),
            Motion::Shoe => (90, ranch::shoe),
            Motion::Trim => (80, ranch::trim),
            Motion::Tap => (120, tree::tap),
            Motion::Peel => (110, tree::peel),
            Motion::Pluck => (96, tree::pluck),
            Motion::Lop => (110, tree::lop),
            Motion::Mix => (120, craft::mix),
            Motion::Weave => (112, craft::weave),
            Motion::Dip => (120, craft::dip),
            Motion::Scrape => (96, craft::scrape),
            Motion::Wall => (110, craft::wall),
            Motion::Treat => (104, craft::treat),
        }
    }

    /// Whether it brings only what it is for: that lies on the spade.
    const fn is_for_one(self) -> bool {
        matches!(self, Motion::Dig | Motion::Grub)
    }

    /// Whether it is one sweep from the job's start to its end, in time with
    /// the job's bar.
    pub const fn keeps_time(self) -> bool {
        matches!(self, Motion::Wash | Motion::Sift)
    }

    /// Whether it has to meet something its card's picture shows, so that the
    /// picture says where that is ([`crate::skin::art::Mark`]).
    #[cfg(test)]
    const fn has_a_mark(self) -> bool {
        matches!(
            self,
            Motion::Fell
                | Motion::Shoot
                | Motion::Milk
                | Motion::Wash
                | Motion::Sift
                | Motion::Feed
                | Motion::Groom
                | Motion::Shear
                | Motion::Offer
                | Motion::Shoe
                | Motion::Trim
                | Motion::Tap
                | Motion::Peel
                | Motion::Pluck
                | Motion::Lop
        )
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
                | Motion::Wash
                | Motion::Sift
                | Motion::Feed
                | Motion::Groom
                | Motion::Shear
                | Motion::Offer
                | Motion::Shoe
                | Motion::Trim
                | Motion::Tap
                | Motion::Peel
                | Motion::Pluck
                | Motion::Lop
        )
    }

    /// How much of the picture it needs under its focus, in the art's pixels:
    /// an animal's mouth or udder may be right at the picture's foot.
    const fn needs_under(self) -> i32 {
        match self {
            // The pail, and the udder over it still seen.
            Motion::Milk => 6,
            Motion::Offer => 9,
            _ => 0,
        }
    }

    /// Where its focus is across its window, a percent, on a picture that
    /// has no mark: left of the middle outdoors, clear of the tray in the
    /// window's corner.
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
fn scene<'a>(work: &'a Work<'a>, stage: Stage, now: u64) -> Vec<Bit<'a>> {
    let (length, script) = work.motion.script();
    let ticks = u64::try_from(length).unwrap_or(1);
    let mut set = Set {
        work,
        stage,
        t: i32::try_from(now % ticks).unwrap_or(0),
        long: length,
        turn: usize::try_from(now / ticks).unwrap_or(0),
        bits: Vec::new(),
    };
    if let Some((done, of)) = work.job.filter(|_| work.motion.keeps_time()) {
        // A very short job runs through it faster.
        let of = i32::try_from(of).unwrap_or(i32::MAX).max(1);
        set.long = of.clamp(SHORTEST, LONGEST);
        let done = i32::try_from(done).unwrap_or(of).clamp(0, of - 1);
        let t = i64::from(done) * i64::from(set.long) / i64::from(of);
        (set.t, set.turn) = (i32::try_from(t).unwrap_or(0), 0);
    }
    script(&mut set);
    set.bits
}

/// How thick the frame of the picture of `motion` is: nothing is drawn over it.
fn edge(motion: Motion) -> i32 {
    if motion.outdoors() { 8 } else { 4 }
}

/// Paints `work` in the window `within`.
pub fn paint(skin: &dyn Skin, work: &Work<'_>, within: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let motion = work.motion;
    let how = match motion {
        Motion::Swing => Some((Ink::Vellum, false)),
        _ => None,
    };
    if let Some((chip, from_right)) = how {
        let mark = (within.x + within.w / 2 - 4, within.y + within.h * 2 / 3);
        let how = Swing { chip, from_right };
        live::strike(skin, work.tool, mark, within, how, look, buf);
        return;
    }
    let edge = edge(motion);
    let (w, h) = (within.w - 2 * edge, within.h - 2 * edge);
    let room = Rect::new(within.x + edge, within.y + edge, w, h);
    let (focus, stage) = set_in(skin, work, within, room);
    // A player who wants less movement sees one moment, not the job's.
    let calm = look.is_still().then(|| Work {
        job: None,
        ..work.clone()
    });
    let mut kit = Kit::new(skin, look, buf);
    for bit in scene(calm.as_ref().unwrap_or(work), stage, look.now()) {
        paint_bit(skin, &mut kit, &bit, focus, room);
    }
}

/// Where the focus of `work` is over the window `within`, `room` inside its
/// frame, and what stage it has there.
fn set_in(skin: &dyn Skin, work: &Work<'_>, within: PxRect, room: PxRect) -> ((i32, i32), Stage) {
    let motion = work.motion;
    let mut stage = Stage::default();
    let mut focus = (
        room.x + room.w * motion.focus() / 200 * 2,
        room.y + room.h * if motion.outdoors() { 58 } else { 50 } / 200 * 2,
    );
    let place = work.place.filter(|_| motion.outdoors());
    let mark = place.and_then(|p| Some((p, skin.art()?.mark(p)?)));
    if let Some((place, mark)) = mark {
        focus = live::spot(skin, place, within, mark.at).unwrap_or(focus);
        if mark.wide > 0 {
            stage.wide = mark.wide;
        }
        let lowest = room.y + room.h - motion.needs_under() * ZOOM;
        focus.1 = focus.1.min(lowest);
    }
    if let Some(tray) = work.tray {
        let middle = (tray.x + tray.w / 2, tray.y + tray.h / 2);
        stage.tray = ((middle.0 - focus.0) / ZOOM, (middle.1 - focus.1) / ZOOM);
    }
    (focus, stage)
}

/// What `a` and `b` share.
fn both(a: PxRect, b: PxRect) -> PxRect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, foot) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect::new(x, y, (right - x).max(0), (foot - y).max(0))
}

/// The picture of the tool of icon `icon` in a pose, if one is drawn: its
/// own, or that of the plain tool it is of another metal
/// (`item.hatchet_sky_steel` is held as `item.hatchet`).
fn held(skin: &dyn Skin, icon: &str, part: &str, pose: i32) -> Option<Picture> {
    let art = skin.art()?;
    let by = |icon: &str| {
        if part.is_empty() {
            art.prop(&format!("{icon}.{pose}"))
        } else {
            let turned = art.prop(&format!("{icon}.{part}.{pose}"));
            turned.or_else(|| art.prop(&format!("{icon}.{part}")))
        }
    };
    let icons = std::iter::successors(Some(icon), |icon| Some(icon.rsplit_once('_')?.0));
    icons.into_iter().find_map(by)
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
