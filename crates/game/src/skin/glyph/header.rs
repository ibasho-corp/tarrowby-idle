//! The painters of the shell's strap and of a page's head
//! (`docs/design/look.md`, *The shell*).
//!
//! The strap is on every page: what runs, its bar of molten copper and
//! the time left; the coins and the bank's slots; the Menu
//! button; a copper rail under it. The whole header is one hit, `HEADER`,
//! and the button another (item [`MENU`]).
//!
//! The head is the page's own: the lamp, lit while something runs, the
//! page's name and, on a tall one, its lead skill to all six decimals with
//! the way to the next point, over the page's painted place, tall or low ([`Head`]).

use shuyi::prelude::{GlyphBuffer, Rect};

use super::workbench::ends_line;
use crate::pages::bank::Fact;
use crate::pages::in_use::ToolHead;
use crate::pages::yard::YardView;
use crate::shell::layout::{Head, Region};
use crate::skin::space::{BAR, BUTTON, S1, S2, S3, S4};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Skin, Tone, target, widget};
use crate::view::header::{self, ActiveStrip, MENU, SkillLine};
use crate::view::{HeaderView, Level};
use shuyi::ui::frame::PxRect;

/// The rail's height.
const RAIL: i32 = 16;
/// A low head's picture.
const PLAIN: i32 = 64;
/// The strip's bar.
const WORK_W: i32 = 200;
/// The shortest that bar gets to make room for when the work ends.
const SHORT_W: i32 = 120;
/// What the coins and the bank's slots keep free, so nothing beside them
/// moves as they grow.
const PURSE_W: i32 = 148;
/// The same for the bank's.
const BANK_W: i32 = 116;
/// The same for the meal: its picture and the time it lasts.
const MEAL_W: i32 = 96;
/// Rested's icon.
// check-text: not player text, an icon's id
const MOON: &str = "meter.rested";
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

    // From the right: the button, the bank, the coins.
    let w = kit.button_width(&view.menu);
    let button = Rect::new(r.x + r.w - S2 - w, r.y + S2, w, BUTTON);
    kit.button(&view.menu, button, Press::Quiet, (widget::HEADER, MENU));
    let y = kit.middle(Face::Body, strap);
    let full = view.bank.0 >= view.bank.1;
    let bank = if full { Ink::Danger } else { Ink::Tan };
    let right = button.x - S3;
    kit.text_right(Face::Body, &view.bank_text, right, y, bank);
    let right = right - BANK_W.max(kit.width(Face::Body, &view.bank_text) + S3);
    let coins = kit.coins_width(Face::Body, view.copper);
    kit.coins(Face::Body, view.copper, (right - coins, y), Ink::Ochre);
    let room = PURSE_W.max(coins + S3);
    let purse = Rect::new(right - coins - S1, strap.y + S2, coins + S2, BUTTON);
    kit.buf.hit(purse, widget::HEADER, header::COINS);
    let mut start = right - room;
    if let Some(rested) = &view.rested {
        let w = MEAL_W.max(kit.width(Face::Body, &rested.left) + 44);
        let at = Rect::new((start - w) / 2 * 2, strap.y + S2, w, BUTTON);
        let icon = Rect::new(at.x + 2, at.y, 32, 32);
        kit.icon(MOON, rested.kept, icon);
        let ink = if rested.kept { Ink::Dim } else { Ink::Moss };
        kit.text(Face::Body, &rested.left, at.x + 38, y, ink);
        kit.buf.hit(at, widget::HEADER, header::RESTED);
        start = at.x;
    }
    if let Some(meal) = &view.meal {
        let w = MEAL_W.max(kit.width(Face::Body, &meal.left) + 44);
        let at = Rect::new((start - w) / 2 * 2, strap.y + S2, w, BUTTON);
        kit.icon(&meal.icon.id, false, Rect::new(at.x + 2, at.y, 32, 32));
        kit.text(Face::Body, &meal.left, at.x + 38, y, Ink::Moss);
        kit.buf.hit(at, widget::HEADER, header::MEAL);
        start = at.x;
    }

    let x = r.x + S3;
    let room = start - S3 - x;
    if let Some(active) = &view.active {
        // When it stops may go as far as the coins, where nothing is before them.
        let free = view.rested.is_none() && view.meal.is_none();
        let end = if free { purse.x } else { start } - S3;
        strip(&mut kit, active, x, strap, (room, end));
    } else {
        let (words, ink) = match &view.stopped {
            Some(why) if view.finished => (why, Ink::Moss),
            Some(why) => (why, Ink::Danger),
            None => (&view.idle, Ink::Dim),
        };
        let lack = view.lack.as_ref().filter(|_| view.stopped.is_some());
        kit.need_line(lack, words, (Face::Body, ink), (x, y), room);
    }
}

/// The slip under the meal while the pointer is on it: what it gives. Over
/// everything else, as it hangs over the page.
// check-text: not a data name, the view's words in the player's language
pub fn meal_slip(skin: &dyn Skin, view: &HeaderView, look: &Look, buf: &mut GlyphBuffer) {
    if let (Some(meal), Some(at)) = (&view.meal, pointed(header::MEAL, look, buf)) {
        slip(
            skin,
            (&meal.name, &meal.facts),
            (Side::Right, at),
            look,
            buf,
        );
    }
}

/// The slip under a page's skill while the pointer is on it: what adds to the
/// skill gained.
pub fn gain_slip(skin: &dyn Skin, view: &HeaderView, look: &Look, buf: &mut GlyphBuffer) {
    if let (Some(skill), Some(at)) = (&view.skill, pointed(header::SKILL, look, buf)) {
        slip(
            skin,
            (&view.gains, &skill.more),
            (Side::Left, at),
            look,
            buf,
        );
    }
}

/// Where the header's `item` is, while the pointer is on it.
fn pointed(item: u32, look: &Look, buf: &GlyphBuffer) -> Option<PxRect> {
    let over = look.over();
    over.filter(|o| o.widget == widget::HEADER.0 && o.item == item)?;
    let hits = buf.hits().iter();
    let at = hits.filter(|h| h.widget == widget::HEADER && h.item == item);
    at.map(|h| h.rect).next_back()
}

/// How wide a slip of facts is, if no line of it is longer.
const SLIP: i32 = 320;

/// The end that a slip shares with what it hangs under.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

/// A slip with a `name` and `facts` under `at`, wide enough for the longest of them:
/// a rare dish has a long name.
// check-text: not a data name, the view's words in the player's language
fn slip(
    skin: &dyn Skin,
    (name, facts): (&str, &[Fact]),
    (side, at): (Side, PxRect),
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    const LINE: i32 = 24;
    const EDGES: i32 = 2 * S3 + 4;
    let lines = i32::try_from(facts.len()).unwrap_or(0);
    let tall = (S3 + 32 + lines * LINE + S3 + 15) / 16 * 16;
    let mut kit = Kit::new(skin, look, buf);
    let line = |f: &Fact| kit.width(Face::Note, &f.label) + S3 + kit.width(Face::Body, &f.value);
    let longest = facts.iter().map(line).max().unwrap_or(0);
    let longest = longest.max(kit.width(Face::Name, name)) + EDGES;
    let wide = (longest.max(SLIP) + 15) / 16 * 16;
    let left = match side {
        Side::Left => at.x,
        Side::Right => at.x + at.w - wide,
    };
    let r = Rect::new(left / 8 * 8, (at.y + at.h + S4) / 16 * 16, wide, tall);
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    let (x, w) = (r.x + S3 + 2, r.w - EDGES);
    let name = kit.fitted(Face::Name, name, w);
    kit.text(Face::Name, &name, x, r.y + S3 - 2, Ink::Copper);
    let mut y = r.y + S3 + 30;
    for fact in facts {
        kit.fact(
            &fact.label,
            &fact.value,
            Rect::new(x, y, w, LINE),
            Ink::Parchment,
        );
        y += LINE;
    }
}

/// The slip by the coins or a price while the pointer is on them: how many of
/// each coin, by name, and what each is worth.
// check-text: not a data name, the view's words in the player's language
pub fn coin_slip(skin: &dyn Skin, view: &HeaderView, look: &Look, buf: &mut GlyphBuffer) {
    const LINE: i32 = 22;
    let over = look.over().filter(|o| o.widget == widget::HEADER.0);
    let Some(over) = over.filter(|o| o.item == header::COINS || o.item >= header::PRICE) else {
        return;
    };
    let mut hits = buf.hits().iter().rev();
    let Some(at) = hits.find(|h| over.is(h)).map(|h| h.rect) else {
        return;
    };
    let copper = match over.item {
        header::COINS => view.copper,
        item => u64::from(item - header::PRICE),
    };
    let step = crate::fmt::COIN_STEP;
    let counts = [copper / (step * step), copper / step % step, copper % step];
    let named = counts.iter().zip(&view.coin_names);
    let named: Vec<String> = named
        .filter(|(n, _)| **n > 0)
        .map(|(n, name)| format!("{n} {name}"))
        .collect();
    let named = if named.is_empty() {
        format!("0 {}", view.coin_names[2])
    } else {
        named.join(", ")
    };
    let mut kit = Kit::new(skin, look, buf);
    let words = view.coin_worth.iter().map(|w| kit.width(Face::Note, w));
    let words = words.max().unwrap_or(0).max(kit.width(Face::Body, &named));
    let (cw, ch) = kit.buf.spec().cell_px();
    let page = kit.buf.pixel_bounds();
    let (wide, high) = (page.w, page.h);
    let w = (words + 2 * S3 + cw + 3) / cw * cw;
    let tall = (S3 + 3 * LINE + S3 + ch - 1) / ch * ch;
    let x = (at.x + at.w - w).clamp(0, (wide - w).max(0)) / cw * cw;
    let under = (at.y + at.h + S2 + ch - 1) / ch * ch;
    let y = if under + tall > high {
        (at.y - S2 - tall) / ch * ch
    } else {
        under
    };
    let r = Rect::new(x, y, w, tall);
    kit.clear(r);
    kit.patch(r, Patch::Rest);
    let x = r.x + S3;
    kit.text(Face::Body, &named, x, r.y + S3 - 2, Ink::Parchment);
    for (n, line) in (1..).zip(&view.coin_worth) {
        kit.text(Face::Note, line, x, r.y + S3 + n * LINE, Ink::Tan);
    }
}

/// What runs: its name, its bar, the time left, its Stop button.
// check-text: not a data name, the view's words in the player's language
fn strip(kit: &mut Kit<'_>, active: &ActiveStrip, x: i32, strap: Rect, (room, last): (i32, i32)) {
    // Its bar gives way where the meal and Rested take the room.
    let bar_w = WORK_W.min(room / 3).max(80) / 2 * 2;
    // The time left keeps its room, so the button doesn't move with it.
    let time = kit
        .width(Face::Body, &active.left)
        .max(kit.width(Face::Body, "00.0s"));
    let stop = active
        .stop
        .as_deref()
        .map_or(0, |s| kit.button_width(s) + S2);
    let left = time + 2 * S2 + stop;
    // And to when the work ends, said the shortest way.
    let ends = active.ends.as_ref().filter(|_| active.stop.is_some());
    let ends = ends.map_or(0, |ends| kit.width(Face::Note, &ends.short) + S3);
    let start = x + kit.width(Face::Name, &active.name) + S3;
    let spare = last - ends - start - left - 1;
    let bar_w = bar_w.min(spare.max(SHORT_W)) / 2 * 2;
    let name = kit.fitted(Face::Name, &active.name, room - bar_w - left - S4);
    let end = kit.text(
        Face::Name,
        &name,
        x,
        kit.middle(Face::Name, strap),
        Ink::Parchment,
    );
    let bar = Rect::new(end + S3, strap.y + (strap.h - BAR) / 2, bar_w, BAR);
    let (done, of) = (u64::from(active.done), u64::from(active.total));
    kit.bar(bar, done, of, Tone::Work);
    let y = kit.middle(Face::Body, strap);
    kit.text(Face::Body, &active.left, bar.x + bar.w + S2, y, Ink::Ochre);
    let end = bar.x + bar.w + S2 + time;
    if let Some(label) = &active.stop {
        let w = kit.button_width(label);
        let at = Rect::new((end + S2 + 1) / 2 * 2, strap.y + (strap.h - 28) / 2, w, 28);
        kit.button(label, at, Press::Quiet, (widget::HEADER, header::STOP));
        // When it stops by itself, as much of it as there is room for.
        let from = at.x + at.w + S3;
        let room = last - from;
        let (ends, then) = (active.ends.as_ref(), active.then.as_deref());
        if ends.is_some() || then.is_some() {
            let cut = ends.filter(|ends| kit.width(Face::Note, &ends.text) > room);
            let short = cut.map(|ends| ends.short.clone());
            let words = short.or_else(|| ends_line(kit, (ends, then), room));
            if let Some(words) = words.filter(|way| kit.width(Face::Note, way) <= room) {
                let y = kit.middle(Face::Note, strap);
                kit.text(Face::Note, &words, from, y, Ink::Tan);
            }
        }
    }
}

/// Where the page's name stands in the head `region` without a skill's line
/// under it: over the yard, in the sky.
pub fn title_in(kit: &Kit<'_>, title: &str, region: &Region) -> PxRect {
    let r = region.px();
    let line = kit.line_height(Face::Display);
    let y = r.y + ((r.h - RAIL).min(PLAIN) - line) / 2;
    Rect::new(r.x + NAME_X, y, kit.width(Face::Display, title), line)
}

/// Paints the head of the page of `view` in `region`: its scene, or the
/// homestead's `yard`, and the rail under it; the lamp; its name and skill.
pub fn head(
    skin: &dyn Skin,
    (view, yard): (&HeaderView, Option<&YardView>),
    kind: Head,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.px();
    if r.is_empty() {
        return;
    }
    let lit = view.active.is_some();
    let place = Rect::new(r.x, r.y, r.w, r.h - RAIL);
    match yard {
        Some(yard) => {
            super::yard::paint(skin, yard, place, look, buf);
        }
        None => Kit::new(skin, look, buf).scene(&view.scene, place),
    }
    let mut kit = Kit::new(skin, look, buf);
    // The lamp hangs at the top of a scene, and over a bench's edge.
    let top = match kind {
        Head::Scene => place.y + S2,
        Head::Plain | Head::Yard => place.y - S4,
    };
    // Its light stays in the head: the page under it has its own.
    kit.lamp(r.x + LAMP_X, top, lit, place);
    kit.rail(r.x, r.y + r.h - RAIL, r.w);
    // In the yard it walks about.
    if let Some(pet) = view.pet.as_ref().filter(|_| yard.is_none()) {
        super::pet::beside(&mut kit, pet, &view.page, place, look.now());
    }
    let x = r.x + NAME_X;
    let Some(skill) = view.skill.as_ref().filter(|_| kind == Head::Scene) else {
        // Over the yard it is in the sky.
        let at = title_in(&kit, &view.title, region);
        kit.text_on_scene(Face::Display, &view.title, at.x, at.y, Ink::Parchment);
        return;
    };
    let y = place.y + 12;
    let after = kit.text_on_scene(Face::Display, &view.title, x, y, Ink::Parchment);
    kit.book_after(skill.book, (after + S1, y), Face::Display);
    let end = r.x + SKILL_END;
    let under = (x + 2, place.y + place.h - TOOL_H - 2);
    let after = view.tool.as_ref().map_or(x, |tool| {
        paint_tool(&mut kit, tool, under, r.x + TOOL_END) + S3
    });
    paint_skill(&mut kit, skill, &view.title, (x + 2, y + 58), (end, after));
}

/// The line of the tool at a head's foot, and the farthest it goes, from the
/// head's left: short of where a notice of two lines comes down.
const TOOL_H: i32 = 22;
const TOOL_END: i32 = 500;

/// The tool of the work the page shows from `(x, y)`, no farther than `end`: its
/// picture, its name and its quality, or that one is needed. All of it is a link.
/// Says where it ends.
// check-text: not a data name, the view's words in the player's language
fn paint_tool(kit: &mut Kit<'_>, tool: &ToolHead, (x, y): (i32, i32), end: i32) -> i32 {
    let lacks = tool.need.short;
    let ql = if lacks {
        0
    } else {
        S2 + 22 + kit.width(Face::Note, &tool.ql)
    };
    let arrow = if tool.need.source.is_some() {
        kit.link_width(Face::Note, "")
    } else {
        0
    };
    let from = x + ICON + S2;
    let words = kit.fitted(Face::Note, &tool.words, end - from - ql - arrow - S2);
    let wide = kit.width(Face::Note, &words) + ql + arrow;
    let plate = Rect::new(x - S1, y, (from - x + wide + 2 * S1 + 1) / 2 * 2, TOOL_H);
    kit.plate(plate, if tool.stops { Ink::Danger } else { Ink::Edge });
    let icon = Rect::new(x, y + (TOOL_H - ICON) / 2, ICON, ICON);
    kit.icon(&tool.need.icon.id, lacks, icon);
    let line = kit.middle(Face::Note, plate);
    let ink = if tool.stops {
        Ink::Danger
    } else {
        Ink::Parchment
    };
    let mut at = kit.text(Face::Note, &words, from, line, ink);
    if !lacks {
        at = kit.quality_in(Face::Note, tool.band, &tool.ql, (at + S2, line), Ink::Tan);
    }
    if arrow > 0 {
        kit.link(Face::Note, "", (at, line), ink);
    }
    kit.need_hit(&tool.need, plate);
    plate.x + plate.w
}

/// The tool's picture.
const ICON: i32 = 16;

/// A page's lead skill from `(x, y)`: its name when it isn't the page's,
/// its whole points large, its decimals, and the way to the next point, to
/// `end`; the draught that helps it stands under the bar, past `after`.
// check-text: not a data name, the view's words in the player's language
fn paint_skill(
    kit: &mut Kit<'_>,
    skill: &SkillLine,
    title: &str,
    (x, y): (i32, i32),
    (end, after): (i32, i32),
) {
    let low = y + 13;
    let mut at = x;
    let own = Rect::new(x - S1, y, end - x + 2 * S1, low + 3 + BAR - y);
    kit.buf.hit(own, widget::HEADER, header::SKILL);
    if skill.name != title {
        at = kit.text_on_scene(Face::Body, &skill.name, at, low, Ink::Tan) + S2;
    }
    at = kit.text_on_scene(Face::Head, &skill.whole, at, y, Ink::Ochre) + 2;
    at = kit.text_on_scene(Face::Body, &skill.decimals, at, low, Ink::Tan);
    let from = (at + S3 + 1) & !1;
    let bar = Rect::new(from, low + 3, end - from, BAR);
    let done = u64::from(skill.level.micro);
    kit.bar(bar, done, u64::from(Level::SCALE), Tone::Kept);
    if let Some(next) = &skill.next {
        kit.text_on_scene(Face::Note, next, bar.x + 2, bar.y - 20, Ink::Parchment);
    }
    if let Some(draught) = &skill.draught {
        kit.text_on_scene(
            Face::Note,
            draught,
            after.max(bar.x + 2),
            bar.y + BAR + 1,
            Ink::Parchment,
        );
    }
}
