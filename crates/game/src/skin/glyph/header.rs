//! The painters of the shell's strap and of a page's head
//! (`docs/design/look.md`, *The shell*).
//!
//! The strap is on every page: what runs, its bar of molten copper and
//! the time left; the meters, the coins and the bank's slots; the Menu
//! button; a copper rail under it. The whole header is one hit, `HEADER`,
//! and the button another (item [`MENU`]).
//!
//! The head is the page's own: the lamp, lit while something runs, the
//! page's name and, on a tall one, its lead skill to all six decimals with
//! the way to the next point, over the page's painted place, tall or low ([`Head`]).

use shuyi::prelude::{GlyphBuffer, Rect};

use crate::shell::layout::{Head, Region};
use crate::skin::space::{BAR, BUTTON, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Press, Skin, Tone, target, widget};
use crate::view::header::{self, ActiveStrip, MENU, MeterView, SkillLine};
use crate::view::{HeaderView, Level};

/// The rail's height.
const RAIL: i32 = 16;
/// The strip's bar.
const WORK_W: i32 = 200;
/// A meter's bar, its icon before it, and from one meter to the next.
const METER_W: (i32, i32, i32) = (84, 32, 132);
/// From this percent a meter isn't spent yet.
const LOW_FROM: u64 = header::LOW as u64;
/// What the coins and the bank's slots keep free, so nothing beside them
/// moves as they grow.
const PURSE_W: i32 = 148;
/// The same for the bank's.
const BANK_W: i32 = 116;
/// The lamp's place in a head, and where the name starts past it.
const LAMP_X: i32 = 20;
/// Where a head's words start.
const NAME_X: i32 = 88;
/// Where a head's bar to the next point ends, from the head's left: the
/// gains rise past it, whatever the skill's name is.
pub const SKILL_END: i32 = 432;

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
    let right = button.x - S3;
    kit.text_right(Face::Body, &view.bank_text, right, y, bank);
    let right = right - BANK_W.max(kit.width(Face::Body, &view.bank_text) + S3);
    let coins = kit.coins_width(Face::Body, view.iron);
    kit.coins(Face::Body, view.iron, (right - coins, y), Ink::Ochre);
    let room = PURSE_W.max(coins + S3);
    let purse = Rect::new(right - coins - S1, strap.y + S2, coins + S2, BUTTON);
    kit.buf.hit(purse, widget::HEADER, header::COINS);
    let meters = i32::try_from(view.meters.len()).unwrap_or(0) * METER_W.2;
    let start = right - room - meters;
    for (n, meter) in (0..).zip(&view.meters) {
        paint_meter(&mut kit, meter, start + n * METER_W.2, strap.y);
    }

    let x = r.x + S3;
    let room = start - S3 - x;
    if let Some(active) = &view.active {
        strip(&mut kit, active, x, strap, room);
    } else {
        let (words, ink) = match &view.stopped {
            Some(why) => (why, Ink::Danger),
            None => (&view.idle, Ink::Dim),
        };
        let words = kit.fitted(Face::Body, words, room);
        kit.text(Face::Body, &words, x, y, ink);
    }
}

/// What runs: its name, its bar, the time left, its Stop button, the spark.
// check-text: not a data name, the view's words in the player's language
fn strip(kit: &mut Kit<'_>, active: &ActiveStrip, x: i32, strap: Rect, room: i32) {
    // The time left keeps its room, so the button doesn't move with it.
    let time = kit
        .width(Face::Body, &active.left)
        .max(kit.width(Face::Body, "00.0s"));
    let stop = active
        .stop
        .as_deref()
        .map_or(0, |s| kit.button_width(s) + S2);
    let left = time + 2 * S2 + stop;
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
    kit.text(Face::Body, &active.left, bar.x + bar.w + S2, y, Ink::Ochre);
    let mut end = bar.x + bar.w + S2 + time;
    if let Some(label) = &active.stop {
        let w = kit.button_width(label);
        let at = Rect::new((end + S2 + 1) / 2 * 2, strap.y + (strap.h - 28) / 2, w, 28);
        kit.button(label, at, Press::Quiet, (widget::HEADER, header::STOP));
        end = at.x + w;
    }
    if active.spark {
        kit.spark(end + S3, strap.y + strap.h / 2);
    }
}

/// A meter: its icon, and its label over its bar, from `x`. The bar's
/// colour is how it stands: green, low, spent.
fn paint_meter(kit: &mut Kit<'_>, meter: &MeterView, x: i32, top: i32) {
    let (wide, icon, _) = METER_W;
    // check-text: not player text, an icon id
    let id = format!("meter.{}", meter.id);
    kit.icon(&id, false, Rect::new(x, top + S2, icon, icon));
    let x = x + icon + 2;
    kit.text(Face::Note, &meter.label, x, top + 4, Ink::Tan);
    let bar = Rect::new(x, top + 25, wide, 16);
    let (value, of) = (u64::from(meter.value), u64::from(meter.of));
    let tone = match value * 100 / of.max(1) {
        40.. => Tone::Kept,
        LOW_FROM..40 => Tone::Low,
        _ => Tone::Wound,
    };
    // check-text: not player text, a meter's id
    if meter.id == "stamina" {
        let whole = Rect::new(x - icon, top + S1, icon + wide, 40);
        kit.buf.hit(whole, widget::HEADER, header::STAMINA);
    }
    kit.bar(bar, value, of, tone);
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
    let place = Rect::new(r.x, r.y, r.w, r.h - RAIL);
    kit.scene(&view.page, place);
    // The lamp hangs at the top of a scene, and over a bench's edge.
    let top = match kind {
        Head::Scene => place.y + S2,
        Head::Plain => place.y - S4,
    };
    // Its light stays in the head: the page under it has its own.
    kit.lamp(r.x + LAMP_X, top, lit, place);
    kit.rail(r.x, r.y + r.h - RAIL, r.w);
    let x = r.x + NAME_X;
    let line = kit.line_height(Face::Display);
    let Some(skill) = view.skill.as_ref().filter(|_| kind == Head::Scene) else {
        let y = place.y + (place.h - line) / 2;
        kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
        return;
    };
    let y = place.y + 12;
    kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
    let end = r.x + SKILL_END;
    paint_skill(&mut kit, skill, &view.title, (x + 2, y + 58), end);
}

/// A page's lead skill from `(x, y)`: its name when it isn't the page's,
/// its whole points large, its decimals, and the way to the next point, to
/// `end`.
// check-text: not a data name, the view's words in the player's language
fn paint_skill(kit: &mut Kit<'_>, skill: &SkillLine, title: &str, (x, y): (i32, i32), end: i32) {
    let low = y + 13;
    let mut at = x;
    if skill.name != title {
        at = kit.text_on_scene(Face::Body, &skill.name, at, low, Ink::Tan) + S2;
    }
    at = kit.text_on_scene(Face::Head, &skill.whole, at, y, Ink::Ochre) + 2;
    at = kit.text_on_scene(Face::Body, &skill.decimals, at, low, Ink::Tan);
    let from = (at + S3 + 1) & !1;
    let bar = Rect::new(from, low + 3, end - from, BAR);
    let done = u64::from(skill.level.micro);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
}
