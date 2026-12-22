//! The painters of the shell's strap and of a page's head
//! (`docs/design/look.md`, *The shell*).
//!
//! The strap is on every page: what runs, its bar of molten copper and
//! the time left; the meters, the coins and the bank's slots; the Menu
//! button; a copper rail under it. The whole header is one hit, `HEADER`,
//! and the button another (item [`MENU`]).
//!
//! The head is the page's own: the lamp, lit while something runs, the
//! page's name and its lead skill to all six decimals with the way to the
//! next point, over the page's painted place or on the bench ([`Head`]).

use shuyi::prelude::{GlyphBuffer, Rect};

use crate::shell::layout::{Head, Region};
use crate::skin::space::{BAR, BUTTON, METER, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Skin, Tone, target, widget};
use crate::view::header::{ActiveStrip, MENU, MeterView, SkillLine};
use crate::view::{HeaderView, Level};

/// The coins' icon id.
// check-text: not player text, an icon id
const COINS: &str = "coins";
/// The rail's height.
const RAIL: i32 = 16;
/// The strip's bar.
const WORK_W: i32 = 200;
/// A meter's bar.
const METER_W: i32 = 66;
/// The lamp's place in a head, and where the name starts past it.
const LAMP_X: i32 = 20;
/// Where a head's words start.
const NAME_X: i32 = 88;
/// A head's bar to the next point.
const SKILL_W: i32 = 240;

/// Paints `view`'s strap in `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &HeaderView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    if r.h <= RAIL {
        return;
    }
    target(buf, region, widget::HEADER, 0);
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(r);
    let strap = Rect::new(r.x, r.y, r.w, r.h - RAIL);
    kit.strap(strap);
    kit.rail(r.x, r.y + r.h - RAIL, r.w);

    // From the right: the button, the bank, the coins, the meters.
    let w = kit.button_width(&view.menu);
    let button = Rect::new(r.x + r.w - S2 - w, r.y + S2, w, BUTTON);
    kit.button(&view.menu, button, Press::Quiet, (widget::HEADER, MENU));
    let y = kit.middle(Face::Body, strap);
    let full = view.bank.0 >= view.bank.1;
    let bank = if full { Ink::Danger } else { Ink::Tan };
    let x = kit.text_right(Face::Body, &view.bank_text, button.x - S3, y, bank);
    let x = kit.text_right(Face::Body, &view.coins, x - S4, y, Ink::Ochre);
    kit.icon(COINS, false, Rect::new(x - 38, strap.y + S2, 32, 32));
    let step = METER_W + S3;
    let meters = i32::try_from(view.meters.len()).unwrap_or(0) * step;
    let start = x - 38 - S2 - meters;
    for (n, meter) in (0..).zip(&view.meters) {
        paint_meter(&mut kit, meter, start + n * step, strap.y);
    }

    let x = r.x + S3;
    let room = start - S3 - x;
    if let Some(active) = &view.active {
        strip(&mut kit, active, x, strap, room);
    } else {
        let idle = kit.fitted(Face::Body, &view.idle, room);
        kit.text(Face::Body, &idle, x, y, Ink::Dim);
    }
}

/// What runs: its name, its bar, the time left, the spark.
// check-text: not a data name, the view's words in the player's language
fn strip(kit: &mut Kit<'_>, active: &ActiveStrip, x: i32, strap: Rect, room: i32) {
    let left = kit.width(Face::Body, &active.left) + 2 * S2;
    let name = kit.fitted(Face::Name, &active.name, room - WORK_W - left - S4);
    let end = kit.text(
        Face::Name,
        &name,
        x,
        kit.middle(Face::Name, strap),
        Ink::Parchment,
    );
    let bar = Rect::new(end + S3, strap.y + (strap.h - BAR) / 2, WORK_W, BAR);
    let (done, of) = (u64::from(active.done), u64::from(active.total));
    kit.bar(bar, done, of, Tone::Work);
    let y = kit.middle(Face::Body, strap);
    let end = kit.text(Face::Body, &active.left, bar.x + bar.w + S2, y, Ink::Ochre);
    if active.spark {
        kit.spark(end + S3, strap.y + strap.h / 2);
    }
}

/// A meter: its label over its bar, from `x`.
fn paint_meter(kit: &mut Kit<'_>, meter: &MeterView, x: i32, top: i32) {
    kit.text(Face::Note, &meter.label, x, top + 6, Ink::Dim);
    let bar = Rect::new(x, top + 28, METER_W, METER);
    let (value, of) = (u64::from(meter.value), u64::from(meter.of));
    kit.bar(bar, value, of, Tone::Kept);
}

/// Paints the head of the page of `view` in `region`: its scene and the
/// rail under it, or the bench; the lamp; its name and skill.
pub fn head(
    skin: &dyn Skin,
    view: &HeaderView,
    kind: Head,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    if r.is_empty() {
        return;
    }
    let mut kit = Kit::new(skin, look, buf);
    let lit = view.active.is_some();
    let place = match kind {
        Head::Scene => Rect::new(r.x, r.y, r.w, r.h - RAIL),
        Head::Plain => r,
    };
    if kind == Head::Scene {
        kit.scene(&view.page, place);
        kit.rail(r.x, r.y + r.h - RAIL, r.w);
    }
    // The lamp hangs at the top of a scene, and over a bench's edge.
    let top = match kind {
        Head::Scene => place.y + S2,
        Head::Plain => place.y - S2,
    };
    // Its light stays in the head: the page under it has its own.
    kit.lamp(r.x + LAMP_X, top, lit, place);
    let x = r.x + NAME_X;
    let line = kit.line_height(Face::Display);
    let Some(skill) = &view.skill else {
        let y = place.y + (place.h - line) / 2;
        kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
        return;
    };
    match kind {
        Head::Scene => {
            let y = place.y + 12;
            kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
            paint_skill(&mut kit, skill, &view.title, x + 2, y + 58);
        }
        Head::Plain => {
            let y = place.y + (place.h - line) / 2;
            let end = kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
            paint_skill(&mut kit, skill, &view.title, end + S4, y + 14);
        }
    }
}

/// A page's lead skill from `(x, y)`: its name when it isn't the page's,
/// its whole points large, its decimals, and the way to the next point.
// check-text: not a data name, the view's words in the player's language
fn paint_skill(kit: &mut Kit<'_>, skill: &SkillLine, title: &str, x: i32, y: i32) {
    let low = y + 13;
    let mut at = x;
    if skill.name != title {
        at = kit.text_on_scene(Face::Body, &skill.name, at, low, Ink::Tan) + S2;
    }
    at = kit.text_on_scene(Face::Head, &skill.whole, at, y, Ink::Ochre) + 2;
    at = kit.text_on_scene(Face::Body, &skill.decimals, at, low, Ink::Tan);
    let bar = Rect::new(at + S3, low + 3, SKILL_W, BAR);
    let done = u64::from(skill.level.micro);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
}
