//! The combat painter: down the left the page's tabs, the path of places
//! ([`super::hunt::path`]) and the one shown, a strap with its
//! creatures' straps under it (every one a `CREATURE` hit,
//! `pages::combat::target`), and at the right the fight: the character and
//! the foe side by side on a patch each, a large portrait beside what each
//! can do, over its wounds (the character's flee line a mark on the bar)
//! and its swing. A blow shows where it lands: who swung leans in, who is
//! hit is knocked back, its wounds rise over the portrait and the part of
//! the bar they took stays pale a moment. In the foe's place, the fallen
//! one while the next comes, the rest, the time left while dead, what to do,
//! or the creature of the list the pointer is over. Under them the ways to
//! fight and what the character eats, then the fight's spoils in a drawer of trays, and its last blows
//! in words. Flee is a `BUTTON` hit on the character's patch.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::camps;
use super::hunt::{PLACE, path};
use super::traps;
use crate::pages::BarView;
use crate::pages::combat::{
    self, AreaRow, BESIDE, BetterView, BlowKind, BlowView, CombatView, ElsewhereView, FactView,
    FightView, FoeRow, FoeView, FoodView, GEAR, RestView, SpoilView, Threat, ThreatView, YouView,
};
use crate::shell::layout::{Region, Size};
use crate::skin::space::{BAR, BUTTON, GAP, LINE, METER, PAD, S1, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Portrait, Press, Rim, Skin, Tone, motion, widget};
use crate::view::{ButtonView, TabView};

/// The areas' column, in cells.
const AREAS_COLS: i32 = 38;
/// From one strap of the list to the next, an area's or a creature's: the
/// tallest and the lowest. The tallest that shows them all is taken.
const ROWS: [i32; 2] = [92, 42];
/// From this tall, a strap has a line more: what a creature leaves.
const ROOMY: i32 = 76;
/// How far a creature's strap is set in under its area's.
const INSET: i32 = 14;
/// A fighter's portrait: its tray, the icon in it 160 pixels square.
pub const PORTRAIT: i32 = 168;
/// A fighter's patch's height.
const FIGHTER_H: i32 = 326;
/// A line of a side's facts: closer than a page's, to fit by its portrait.
pub const FACT: i32 = 20;
/// The room for a side's facts, beside the rest of its portrait.
const FACTS: i32 = PORTRAIT - 40 + S2;
/// The spoils' trays, their icons at three times.
const TRAY: i32 = 56;
/// The spoils' heading.
const SPOILS_TOP: i32 = 20;
/// The blows told over the line of what goes on after the fight, and the least from
/// one to the next.
const BLOWS: i32 = 3;
const BLOW: i32 = 18;
/// The row of the ways to fight and of what the character eats.
const WAYS: i32 = 28;
/// The icon that stands in for the character's picture.
// check-text: not player text, an icon id
pub const YOU_ICON: &str = "page.character";
/// The widest time left of a swing: its room at the bar's end.
// check-text: not player text, a width to measure
const SWING_LEFT: &str = "00.0s";
/// The ticks a figure is white as a blow lands on it, and those the blow's
/// cut shows for.
const FLASH_TICKS: (u32, u32) = (6, 16);
/// The picture of no foe.
// check-text: not player text, an icon id
const NOBODY: &str = "page.combat";
/// The ticks a blow's wounds rise over who took them.
const RISE_TICKS: u32 = 50;
/// How far they rise.
const RISE: i32 = 24;
/// The ticks a swing leans and a hit knocks back.
const JOLT_TICKS: u32 = 14;
/// How far.
const JOLT: i32 = 10;
/// The ticks the part of a bar a blow took stays pale.
const FRESH_TICKS: u32 = 30;
/// The ticks a drop's count rises over its tray, and lights it.
const GAINED_TICKS: u32 = 90;

/// `n` as a count.
fn count(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// `n` as a place in a list.
fn nth(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX / ROWS[0])
}

/// From one of `all` straps to the next in a list `h` tall.
fn row(all: usize, h: i32) -> i32 {
    let [large, small] = ROWS;
    (h / i32::try_from(all.max(1)).unwrap_or(h.max(1)) / 2 * 2).clamp(small, large)
}

/// Paints `view` in `body` (the page's inside).
pub fn paint(
    skin: &dyn Skin,
    view: &CombatView,
    body: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let mut kit = Kit::new(skin, look, buf);
    let Some((mut left, r)) = beside(&mut kit, &view.tabs, body) else {
        return;
    };
    path(
        &mut kit,
        &view.path,
        Rect::new(left.x, left.y, left.w, PLACE),
    );
    let h = PLACE + S2;
    left = Rect::new(left.x, left.y + h, left.w, left.h - h);
    if let Some(strip) = view.camp.as_ref().and_then(|c| c.strip.as_ref()) {
        let h = camps::strip(&mut kit, strip, left);
        left = Rect::new(left.x, left.y + h, left.w, left.h - h);
    }
    match &view.camp {
        Some(camp) if !camp.defenders.is_empty() => camps::within(&mut kit, camp, left),
        _ => place(&mut kit, view, left),
    }
    match &view.elsewhere {
        Some(fight) => {
            let (mine, theirs) = sides(r);
            elsewhere(&mut kit, view, fight, mine);
            foe(&mut kit, view, theirs);
        }
        None => panels(&mut kit, view, r),
    }
}

/// The two columns of a page with a fight in `body`: the list's under `tabs`, and the
/// fight's.
pub fn beside(kit: &mut Kit<'_>, tabs: &[TabView], body: &Region) -> Option<(PxRect, PxRect)> {
    let parts = body.split_cols(&[Size::Cells(AREAS_COLS), Size::Cells(2), Size::Fill]);
    let (list, r) = (parts.first()?.px(), parts.get(2)?.px());
    kit.tabs(tabs, (list.x, list.y - 6), list.x + list.w);
    let top = if tabs.is_empty() { 0 } else { TAB };
    let left = Rect::new(list.x, list.y + top, list.w, list.h - top);
    // Clear of the page's stitches.
    Some((left, Rect::new(r.x, r.y + S1, r.w - S2, r.h - S1)))
}

/// Where the two fighters' patches go at the top of `r`.
fn sides(r: PxRect) -> (PxRect, PxRect) {
    let w = (r.w - S3) / 2 / 2 * 2;
    let mine = Rect::new(r.x, r.y, w, FIGHTER_H);
    (mine, Rect::new(r.x + r.w - w, r.y, w, FIGHTER_H))
}

/// The fight of `view` over `r`, on whichever tab has it: the two fighters, the ways
/// to fight and the food, the spoils and the last blows.
pub fn panels(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    let (mine, theirs) = sides(r);
    let w = mine.w;
    you(kit, view, mine);
    foe(kit, view, theirs);
    let y = r.y + FIGHTER_H + S2;
    ways(kit, &view.you.styles, Rect::new(r.x, y, w, WAYS));
    eats(kit, &view.you.food, Rect::new(theirs.x, y, w, WAYS));
    let y = y + WAYS + S1;
    let h = r.y + r.h - y;
    if view.tips.is_empty() {
        spoils(kit, view, Rect::new(r.x, y, w, h));
        blow_by_blow(kit, view, Rect::new(theirs.x, y, w, h));
    } else {
        tips(kit, view, Rect::new(r.x, y + S1, r.w, h - S2));
    }
    if let Some(slot) = &view.you.traps {
        traps::menus(kit, slot, r);
    }
    if let Some(menu) = &view.you.step_back.menu {
        traps::rest_menu(kit, menu, r);
    }
}

// ---- the list

/// The strap of the place shown and those of its creatures in `r`.
fn place(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    let area = &view.place;
    let step = row(1 + area.foes.len(), r.h);
    let at = |n: usize, inset: i32| {
        let y = r.y + nth(n) * step;
        Rect::new(r.x + inset, y, r.w - inset, step - 6)
    };
    area_strap(kit, view, area, combat::target(view.row, 0), at(0, 0));
    for (n, foe) in area.foes.iter().enumerate() {
        let r = at(n + 1, INSET);
        let open = area.locked.is_none() && view.able;
        foe_strap(kit, foe, open, r);
        let hit = combat::target(view.row, n + 1);
        kit.buf.hit(r, widget::CREATURE, hit);
        kit.book(foe.icon.book, foe_tray(r));
    }
}

/// A padlock's room before a name.
const LOCK: i32 = 18;

/// The ways to fight along `r`, the one the character fights lit, a `BUTTON`
/// hit each.
fn ways(kit: &mut Kit<'_>, styles: &[ButtonView], r: PxRect) {
    let count = nth(styles.len());
    if count == 0 {
        return;
    }
    let w = (r.w - (count - 1) * S1) / count / 2 * 2;
    for ((n, item), style) in (0..).zip(combat::STYLE..).zip(styles) {
        let at = Rect::new(r.x + n * (w + S1), r.y, w, r.h);
        kit.tag(at, style.lit);
        let y = kit.middle(Face::Action, at) - 1;
        if style.enabled || style.lit {
            kit.words_in(&style.label, at, y, Ink::Parchment);
        } else {
            // One that can't be fought yet has a lock before its name.
            let faces = [Face::Action, Face::Note];
            let (face, label) = kit.fitted_in(&faces, &style.label, at.w - LOCK - S2);
            let x = at.x + (at.w - kit.width(face, &label) - LOCK) / 2;
            kit.padlock(x, at.y + (at.h - 18) / 2, 1);
            kit.text(face, &label, x + LOCK, y, Ink::Ash);
        }
        kit.buf.hit(at, widget::BUTTON, item);
    }
}

/// What the character eats along `r`: a `BUTTON` hit.
// check-text: not a data name, the view's words in the player's language
fn eats(kit: &mut Kit<'_>, food: &FoodView, r: PxRect) {
    kit.tag(r, false);
    let mut x = r.x + GAP;
    if let Some(icon) = &food.icon {
        kit.icon(&icon.id, false, Rect::new(x, r.y + 6, 16, 16));
        x += S4;
    }
    let y = kit.middle(Face::Note, r) - 1;
    let mut right = r.x + r.w - GAP;
    if let Some(left) = &food.left {
        right = kit.text_right(Face::Note, left, right, y, Ink::Parchment) - S2;
    }
    if let Some(need) = &food.lack {
        kit.need_words(
            need,
            &food.words,
            (Face::Note, Ink::Danger),
            (x, y),
            right - x,
        );
        kit.need_hit(need, r);
        return;
    }
    let words = kit.fitted(Face::Note, &food.words, right - x);
    kit.text(Face::Note, &words, x, y, Ink::Tan);
    kit.buf.hit(r, widget::BUTTON, combat::FOOD);
}

/// An area's strap: its picture, its name, and why it is locked or that a
/// click fights any of its creatures.
// check-text: not a data name, the view's words in the player's language
fn area_strap(kit: &mut Kit<'_>, view: &CombatView, area: &AreaRow, hit: u32, r: PxRect) {
    let (any, able) = (view.any.as_str(), view.able);
    let locked = area.locked.is_some();
    let side = if r.h > 50 { 56 } else { 40 };
    let picture = Rect::new(r.x, r.y + (r.h - side) / 2, side, side);
    kit.face(&area.id, &area.icon.id, locked, picture, Rim::Common);
    kit.buf.hit(r, widget::CREATURE, hit);
    kit.book(area.icon.book, picture);
    let x = picture.x + side + S2;
    let ink = match (locked, area.active) {
        (true, _) => Ink::Dim,
        (false, true) => Ink::Ochre,
        (false, false) => Ink::Parchment,
    };
    let right = r.x + r.w;
    if let Some(why) = &area.locked {
        let name = kit.fitted(Face::Name, &area.name, right - x);
        kit.text(Face::Name, &name, x, r.y + r.h / 2 - 25, ink);
        let why = kit.fitted(Face::Note, why, right - x);
        kit.text(Face::Note, &why, x, r.y + r.h / 2 + 2, Ink::Danger);
        return;
    }
    let w = kit.button_width(any);
    let button = Rect::new(right - w, r.y + (r.h - BUTTON) / 2, w, BUTTON);
    if area.any {
        kit.tag(button, true);
        let y = kit.middle(Face::Action, button) - 1;
        kit.text_center(Face::Action, any, button, y, Ink::Ochre);
    } else {
        let press = if able { Press::Quiet } else { Press::Off };
        kit.button(any, button, press, (widget::CREATURE, hit));
    }
    // A long name takes a smaller face before it is cut.
    let faces = [Face::Name, Face::Action, Face::Body, Face::Note];
    let (face, name) = kit.fitted_in(&faces, &area.name, button.x - S2 - x);
    let y = kit.middle(face, r) - 2;
    kit.text(face, &name, x, y, ink);
    if r.h >= ROOMY {
        // Over the creatures' shares.
        let y = r.y + r.h - kit.line_height(Face::Note) + 2;
        kit.text_right(Face::Note, &view.share_label, right, y, Ink::Dim);
    }
}

/// The ink of a threat's word: it is told by the word, never the colour
/// alone.
pub const fn threat_ink(level: Threat) -> Ink {
    match level {
        Threat::Easy => Ink::Tan,
        Threat::Fair => Ink::Parchment,
        Threat::Hard => Ink::Copper,
        Threat::Deadly => Ink::Danger,
    }
}

/// The word of `threat` from `(x, y)`, and the trap that makes it that beside it; says
/// where it ends.
// check-text: not a data name, the view's words in the player's language
pub fn threat_word(kit: &mut Kit<'_>, face: Face, threat: &ThreatView, (x, y): (i32, i32)) -> i32 {
    let end = kit.text(face, &threat.word, x, y, threat_ink(threat.level));
    let Some(trap) = &threat.trap else {
        return end;
    };
    let up = y + (kit.line_height(face) - S3) / 2;
    kit.icon(&trap.icon.id, false, Rect::new(end + S1, up, S3, S3));
    end + S1 + S3
}

/// The tray of a creature's picture on its strap `r`.
const fn foe_tray(r: PxRect) -> PxRect {
    let side = match r.h {
        h if h >= ROOMY => 72,
        h if h > 50 => 56,
        h if h >= 44 => 40,
        _ => 34,
    };
    Rect::new(r.x + S1 + 2, r.y + (r.h - side) / 2, side, side)
}

/// A creature's strap: its picture in a tray, its name, how it measures up
/// and how often it comes; quiet when it can't be fought.
// check-text: not a data name, the view's words in the player's language
fn foe_strap(kit: &mut Kit<'_>, foe: &FoeRow, open: bool, r: PxRect) {
    kit.tag(r, foe.active);
    let tray = foe_tray(r);
    let side = tray.w;
    let rim = if foe.active { Rim::Picked } else { Rim::Common };
    kit.face(&foe.id, &foe.icon.id, !open, tray, rim);
    let x = tray.x + side + S2;
    let right = r.x + r.w - S3;
    let roomy = r.h >= ROOMY;
    let y = if roomy {
        r.y + S2
    } else if open && foe.threat.is_some() {
        // Beside the name: the line under it is the threat's and the skill's.
        r.y + r.h / 2 - 19
    } else {
        kit.middle(Face::Note, r)
    };
    let share = kit.text_right(Face::Note, &foe.share, right, y, Ink::Tan);
    let ink = match (open, foe.active) {
        (false, _) => Ink::Dim,
        (true, true) => Ink::Ochre,
        (true, false) => Ink::Parchment,
    };
    let name = kit.fitted(Face::Body, &foe.name, share - S2 - x);
    if roomy {
        // Its name and threat, then what it leaves.
        kit.text(Face::Body, &name, x, r.y + 7, ink);
        let (mut y, mut end) = (r.y + 27, x);
        if let Some(threat) = &foe.threat {
            end = if open {
                threat_word(kit, Face::Note, threat, (x, y))
            } else {
                kit.text(Face::Note, &threat.word, x, y, Ink::Dim)
            } + S2;
        }
        end = hour(kit, foe, open, (end, y), right);
        let line = kit.line_height(Face::Note);
        let left = usize::try_from((r.y + r.h - 2 - y - 19) / line).unwrap_or(0);
        let mut drops = foe.drops.as_str();
        if kit.lines(Face::Note, drops, right - x).len() > left {
            // Too much for the lines under the threat: it begins beside it.
            let first = kit.lines(Face::Note, drops, right - end).swap_remove(0);
            kit.text(Face::Note, &first, end, y, Ink::Dim);
            drops = drops[first.len()..].trim_start();
        }
        y += 19;
        let room = Rect::new(x, y, right - x, r.y + r.h - 2 - y);
        kit.text_wrapped(Face::Note, drops, room, Ink::Dim);
    } else if let Some(threat) = foe.threat.as_ref().filter(|_| open) {
        kit.text(Face::Body, &name, x, r.y + r.h / 2 - 20, ink);
        let end = threat_word(kit, Face::Note, threat, (x, r.y + r.h / 2)) + S2;
        hour(kit, foe, open, (end, r.y + r.h / 2), right);
    } else {
        let y = kit.middle(Face::Body, r);
        kit.text(Face::Body, &name, x, y, ink);
    }
}

/// The skill an hour of `foe` from `(x, y)` to `right`, the best of its place lit
/// and called so; says where it ends.
// check-text: not a data name, the view's words in the player's language
fn hour(kit: &mut Kit<'_>, foe: &FoeRow, open: bool, (x, y): (i32, i32), right: i32) -> i32 {
    let Some(hour) = foe.hour.as_ref().filter(|_| open) else {
        return x;
    };
    let gain = kit.width(Face::Note, &hour.gain);
    let (words, dim) = match &hour.best {
        Some(best) => (best, Ink::Lit),
        None => (&hour.label, Ink::Dim),
    };
    let label = kit.width(Face::Note, words) + S1;
    if x + gain > right {
        return x;
    }
    let mut end = x;
    // The number alone where its label has no room.
    if x + label + gain <= right {
        end = kit.text(Face::Note, words, x, y, dim) + S1;
    }
    let ink = match (&hour.low, &hour.best) {
        (Some(_), _) => Ink::Dim,
        (_, Some(_)) => Ink::Lit,
        _ => Ink::Tan,
    };
    kit.text(Face::Note, &hour.gain, end, y, ink) + S2
}

/// The way to a creature that brings more, in the middle of `r` in as many lines as
/// it takes: a click shows its place.
fn better(kit: &mut Kit<'_>, view: &BetterView, r: PxRect) {
    let arrow = kit.link_width(Face::Note, "");
    let lines = kit.lines(Face::Note, &view.words, r.w - arrow);
    let mut y = r.y;
    for (n, line) in lines.iter().enumerate() {
        if n + 1 < lines.len() {
            kit.text_center(Face::Note, line, r, y, Ink::Copper);
        } else {
            let x = r.x + (r.w - kit.link_width(Face::Note, line)) / 2;
            kit.link(Face::Note, line, (x, y), Ink::Copper);
        }
        y += kit.line_height(Face::Note);
    }
    let all = Rect::new(r.x, r.y, r.w, y - r.y);
    kit.link_to(all, (widget::PLACE, view.row));
}

// ---- the fighters

/// The latest blow of a side, the character's if `mine`, if it is younger
/// than `ticks`.
fn latest(view: &CombatView, mine: bool, ticks: u32) -> Option<&BlowView> {
    let mut blows = view.blows.iter().filter(|b| match b.kind {
        BlowKind::Cure => false,
        // Spikes are seen to wound; the others are a word on the foe.
        BlowKind::Trap => b.hit,
        BlowKind::Blow | BlowKind::Beast => true,
    });
    let blow = blows.find(|b| b.mine == mine)?;
    (blow.age < ticks).then_some(blow)
}

/// How far a side's portrait is from its place, towards the other: in as
/// it swings, back as it is hit.
fn jolt(view: &CombatView, mine: bool) -> i32 {
    // There and back over the ticks, sharp first.
    let push = |blow: &BlowView, far: i32| far - motion::ease_out(blow.age, JOLT_TICKS, far);
    // The beast's strike moves the foe, not the character.
    let own = latest(view, mine, JOLT_TICKS).filter(|b| b.kind == BlowKind::Blow);
    let lean = own.map_or(0, |b| push(b, JOLT));
    let hit = latest(view, !mine, JOLT_TICKS).filter(|b| b.hit);
    let back = hit.map_or(0, |b| push(b, if b.crit { 2 * JOLT } else { JOLT }));
    let to = if mine { 1 } else { -1 };
    // Whole art pixels.
    to * (lean - back) / 2 * 2
}

/// The portrait of `id` (`icon` stands in for it) at `(x, y)` before the
/// place `behind` it, `off` its own, dimmed when `spent`; white as `blow` lands on it,
/// its cut across it.
pub fn portrait(
    kit: &mut Kit<'_>,
    behind: &str,
    (id, icon): (&str, &str),
    spent: bool,
    (x, y): (i32, i32),
    off: i32,
    blow: Option<&BlowView>,
) {
    let r = Rect::new(x, y, PORTRAIT, PORTRAIT);
    // With less movement the numbers alone tell of a blow.
    let still = kit.is_still();
    let off = if still { 0 } else { off };
    let hit = blow.filter(|b| b.hit && !still);
    kit.portrait(
        Portrait {
            id,
            place: behind,
            icon,
            off,
            struck: hit.is_some_and(|b| b.age < FLASH_TICKS.0),
            spent,
        },
        r,
    );
    if let Some(blow) = hit.filter(|b| b.age < FLASH_TICKS.1) {
        cut(kit, blow, r);
    }
}

/// The cut of `blow` across the portrait `r`: a bright stroke that runs
/// down it and thins out, two when it hit hard.
fn cut(kit: &mut Kit<'_>, blow: &BlowView, r: PxRect) {
    let whole = 44;
    let to = motion::ease_out(blow.age, FLASH_TICKS.1 / 2, whole);
    let from = motion::ease_out(blow.age.saturating_sub(5), FLASH_TICKS.1, whole);
    let way = if blow.mine { 1 } else { -1 };
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
    for stroke in 0..if blow.crit { 2 } else { 1 } {
        for step in from..to {
            // It bows, and is thickest in its middle.
            let curve = (step - whole / 2) * (step - whole / 2) / 40;
            let thick = (6 - (step - whole / 2).abs() / 4).max(2) / 2 * 2;
            let x = cx + way * ((step - whole / 2) * 2 - curve) + stroke * 18;
            let y = cy + (step - whole / 2) * 2 - stroke * 10;
            let at = Rect::new(x / 2 * 2, y / 2 * 2, thick + 2, thick);
            let ink = if step % 5 == 0 {
                Ink::Heat1
            } else {
                Ink::HeatTip
            };
            kit.fill(at, ink);
        }
    }
}

/// The wounds of `blow` rising over the portrait at `(x, y)`: large when
/// it hit hard, a quiet word when it missed.
fn mark(kit: &mut Kit<'_>, blow: Option<&BlowView>, (x, y): (i32, i32)) {
    let Some(blow) = blow else { return };
    let (face, ink) = match (blow.hit, blow.crit) {
        (false, _) => (Face::Name, Ink::Tan),
        (true, false) => (Face::Head, Ink::Parchment),
        (true, true) => (Face::Display, Ink::Copper),
    };
    let risen = motion::ease_out(blow.age, RISE_TICKS, RISE);
    let w = kit.width(face, &blow.mark);
    let left = x + (PORTRAIT - w) / 2;
    // Up from the wound, over a soft shade and never a plaque: the blow is
    // seen as it lands.
    let h = kit.line_height(face);
    let top = y + PORTRAIT / 2 - h / 2 - risen;
    kit.scrim((left + w / 2, top + h / 2), w + 2 * S4, h + S3);
    for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
        kit.text(face, &blow.mark, left + dx, top + dy, Ink::Shade);
    }
    kit.text_on_scene(face, &blow.mark, left, top, ink);
}

/// The room of the mark before a fact that is good or bad.
const MARK: i32 = 12;

/// `fact` along `line`: with a mark before it where it is good or bad for the
/// player, pointing up or down, so that no color has to tell it.
// check-text: not a data name, the view's words in the player's language
pub fn fact_line(kit: &mut Kit<'_>, fact: &FactView, line: PxRect) {
    let Some(good) = fact.helps else {
        kit.fact(&fact.label, &fact.value, line, Ink::Parchment);
        return;
    };
    let ink = if good { Ink::Moss } else { Ink::Danger };
    let top = line.y + line.h / 2 - 3;
    for n in 0..4 {
        let inset = if good { 3 - n } else { n };
        let bar = Rect::new(line.x + inset, top + 2 * n, 8 - 2 * inset, 2);
        kit.fill(bar, ink);
    }
    let words = Rect::new(line.x + MARK, line.y, line.w - MARK, line.h);
    kit.fact(&fact.label, &fact.value, words, ink);
}

/// A side's `facts` down from `(x, y)` to `right`, closer where there are many, so
/// that they end within `room`, over the bars; says where they end.
// check-text: not a data name, the view's words in the player's language
fn facts(
    kit: &mut Kit<'_>,
    facts: &[FactView],
    (x, y): (i32, i32),
    (right, room): (i32, i32),
) -> i32 {
    // One too long for the column has its value under its name.
    let long = |kit: &Kit<'_>, fact: &FactView| {
        let words = kit.width(Face::Note, &fact.label) + kit.width(Face::Note, &fact.value);
        !fact.value.is_empty() && fact.helps.is_none() && words + S1 > right - x
    };
    let lines = facts.len() + facts.iter().filter(|fact| long(kit, fact)).count();
    // More than eight begin close under what is over them.
    let up = if lines > 8 { S2 } else { 0 };
    let mut y = y - up;
    let step = ((room + up) / nth(lines.max(1))).min(FACT);
    for fact in facts {
        let line = Rect::new(x, y, right - x, step);
        if long(kit, fact) {
            kit.fact(&fact.label, "", line, Ink::Parchment);
            y += step;
            let under = Rect::new(x, y, right - x, step);
            kit.fact("", &fact.value, under, Ink::Parchment);
            y += step;
            continue;
        }
        if fact.value.is_empty() && fact.need.is_none() {
            // A heading over the lines after it.
            let top = kit.middle(Face::Note, line);
            kit.text(Face::Note, &fact.label, x, top, Ink::Tan);
            y += step;
            continue;
        }
        fact_line(kit, fact, line);
        if let Some(need) = &fact.need {
            let from = x + kit.width(Face::Note, &fact.label);
            let ink = (Face::Note, Ink::Tan);
            kit.need_words(need, "", ink, (from, line.y + 1), 20);
            kit.need_hit(need, line);
        }
        y += step;
    }
    y
}

/// What a side's wounds are: how many, of how many, as text, and those the
/// latest blow dealt with its age.
struct Wounds<'a> {
    /// How many.
    now: u32,
    /// Of how many.
    of: u32,
    /// As text.
    text: &'a str,
    /// The latest blow on it.
    fresh: Option<&'a BlowView>,
    /// Where the character flees.
    flee_at: Option<u32>,
    /// The wounds up to which they heal at one pace.
    bands: &'a [u32],
}

/// The wounds' line and bar under a portrait, over `r`, and the swing's
/// under them, or the words `instead`.
fn bars(
    kit: &mut Kit<'_>,
    view: &CombatView,
    wounds: &Wounds<'_>,
    swing: Option<(&BarView, Tone)>,
    instead: Option<&str>,
    r: PxRect,
) {
    let line = Rect::new(r.x, r.y, r.w, 20);
    kit.fact(&view.wounds_label, wounds.text, line, Ink::Parchment);
    let bar = Rect::new(r.x, r.y + 22, r.w, BAR);
    let (now, of) = (u64::from(wounds.now), u64::from(wounds.of));
    kit.bar(bar, now, of, Tone::Wound);
    // From a bar's edge to its groove's inside.
    let inside = Rect::new(bar.x + 4, bar.y + 4, bar.w - 6, bar.h - 6);
    let along = |n: u32| {
        let px = i64::from(inside.w) * i64::from(n.min(wounds.of)) / i64::from(wounds.of.max(1));
        i32::try_from(px).unwrap_or(0) / 2 * 2
    };
    if let Some(blow) = wounds.fresh.filter(|b| b.hit) {
        // What the blow took closes up on the bar's end.
        let left = i64::from(FRESH_TICKS - blow.age.min(FRESH_TICKS));
        let taken = i64::from(blow.wounds) * left / i64::from(FRESH_TICKS);
        let from = i64::from(wounds.now) - taken;
        let from = along(u32::try_from(from).unwrap_or(0));
        let pale = Rect::new(
            inside.x + from,
            inside.y,
            along(wounds.now) - from,
            inside.h,
        );
        kit.fill(pale, Ink::HeatTip);
    }
    // Under the bar: where they heal fast, slower and slowest.
    let mut from = 0;
    for (band, ink) in wounds
        .bands
        .iter()
        .zip([Ink::Moss, Ink::Ochre, Ink::Danger])
    {
        let to = along(*band);
        kit.fill(
            Rect::new(inside.x + from, bar.y + bar.h + 2, to - from - 2, 2),
            ink,
        );
        from = to;
    }
    if !wounds.bands.is_empty() {
        let all = Rect::new(r.x, r.y, r.w, 22 + BAR + S1);
        kit.buf.hit(all, widget::BUTTON, combat::HEALING);
    }
    if let Some(flee) = wounds.flee_at {
        let x = inside.x + along(flee);
        kit.fill(Rect::new(x, bar.y - 2, 2, bar.h + 4), Ink::Copper);
    }
    let y = bar.y + BAR + S2;
    let quiet = kit.middle(Face::Note, Rect::new(r.x, y, r.w, BAR));
    if let Some(words) = instead {
        let words = kit.fitted(Face::Note, words, r.w);
        kit.text(Face::Note, &words, r.x, quiet, Ink::Tan);
        return;
    }
    let from = kit.text(Face::Note, &view.swing_label, r.x, quiet, Ink::Dim) + S2;
    // The time left keeps its room, so the bar doesn't move with it.
    let room = kit.width(Face::Body, SWING_LEFT);
    let w = (r.x + r.w - room - S2 - from) / 2 * 2;
    let at = Rect::new(from, y + 2, w, BAR - 4);
    let Some((swing, tone)) = swing else {
        // Its groove stays, so nothing moves as a foe comes.
        kit.bar(at, 0, 1, Tone::Kept);
        return;
    };
    kit.bar(at, u64::from(swing.done), u64::from(swing.total), tone);
    let top = kit.middle(Face::Body, Rect::new(r.x, y, r.w, BAR));
    kit.text_right(Face::Body, &swing.left, r.x + r.w, top, Ink::Parchment);
}

/// A fighter's patch over `r` with its name at its head; says where its
/// portrait goes and what is inside the patch.
fn fighter(kit: &mut Kit<'_>, name: &str, patch: Patch, r: PxRect) -> ((i32, i32), PxRect) {
    fighter_beside(kit, name, patch, r, 0)
}

/// The same, with `kept` pixels kept free after the name for what stands at the
/// head's right.
fn fighter_beside(
    kit: &mut Kit<'_>,
    name: &str,
    patch: Patch,
    r: PxRect,
    kept: i32,
) -> ((i32, i32), PxRect) {
    kit.patch(r, patch);
    let inside = Rect::new(r.x + PAD, r.y + PAD, r.w - 2 * PAD, r.h - 2 * PAD);
    let faces = [Face::Name, Face::Action];
    let (face, name) = kit.fitted_in(&faces, name, inside.w - kept);
    kit.text(face, &name, inside.x, inside.y - S1, Ink::Parchment);
    ((inside.x, inside.y + 30), inside)
}

/// Where a fighter's bars go, under its portrait at `y`.
fn under(inside: PxRect, y: i32) -> PxRect {
    let top = y + PORTRAIT + S1;
    Rect::new(inside.x, top, inside.w, inside.y + inside.h - top)
}

/// The character's patch over `r`: its portrait, its weapon and what it
/// can do, Flee; its wounds and its swing.
// check-text: not a data name, the view's words in the player's language
fn you(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    let you: &YouView = &view.you;
    let fighting = view.fight.is_some();
    let patch = if fighting {
        Patch::Running
    } else {
        Patch::Rest
    };
    let (at, inside) = fighter(kit, &you.title, patch, r);
    let struck = latest(view, false, FLASH_TICKS.1);
    portrait(
        kit,
        &behind(view),
        (&you.figure, YOU_ICON),
        view.dead.is_some(),
        at,
        jolt(view, true),
        struck,
    );
    let picture = Rect::new(at.0, at.1, PORTRAIT, PORTRAIT);
    if you.gear.is_some() {
        kit.buf.hit(picture, widget::BUTTON, GEAR);
    }
    traps::step_back(kit, &you.step_back, picture);
    let (x, right) = (at.0 + PORTRAIT + GAP, inside.x + inside.w);
    let mut y = at.1;
    if let Some(weapon) = &you.weapon {
        let tray = Rect::new(x, y, 40, 40);
        kit.item(&weapon.icon.id, false, tray, Rim::of_rarity(weapon.rarity));
        // Its name and its quality in the patch's head, where there is room
        // for a long one.
        let head = inside.y - S1 + 6;
        let from = right - kit.width(Face::Note, &weapon.ql) - 22;
        kit.quality(Face::Note, weapon.band, &weapon.ql, from, head);
        let after = at.0 + kit.width(Face::Name, &you.title) + S3;
        let names = kit.some_lines(Face::Note, &weapon.name, from - S2 - after, 2);
        // Two lines stand over the trays, from the patch's top.
        let step = kit.line_height(Face::Note);
        let mut line = if names.len() > 1 {
            at.1 - 2 * step
        } else {
            head
        };
        for name in &names {
            kit.text_right(Face::Note, name, from - S1, line, Ink::Tan);
            line += step;
        }
        if let Some(shield) = &you.shield {
            let tray = Rect::new(x + 40 + S2, y, 40, 40);
            kit.item(&shield.icon.id, false, tray, Rim::of_rarity(shield.rarity));
        }
        if let Some(beast) = &you.beside {
            let tray = Rect::new(right - 40, y, 40, 40);
            kit.item(&beast.icon.id, false, tray, Rim::Common);
            kit.buf.hit(tray, widget::BUTTON, BESIDE);
        }
    } else {
        let room = Rect::new(x, y, right - x, 40);
        let used = kit.text_wrapped(Face::Note, &you.no_weapon, room, Ink::Danger);
        if let Some(arms) = &you.arms {
            // Under why, the page one is had on.
            let under = (x, y + used);
            let ink = (Face::Note, Ink::Parchment);
            kit.need_words(arms, &arms.from, ink, under, room.w);
            let tall = used + kit.line_height(Face::Note);
            kit.need_hit(arms, Rect::new(x, y, room.w, tall));
            y += tall - 40;
        }
    }
    y += 40 + S1;
    // Flee stands under them.
    let room = if view.flee.enabled { 5 * FACT } else { FACTS };
    let y = facts(kit, &you.facts, (x, y), (right, room));
    if view.flee.enabled {
        let low = (at.1 + PORTRAIT - BUTTON + S1).max(y);
        let button = Rect::new(x, low, right - x, BUTTON - 4);
        let hit = (widget::BUTTON, combat::FLEE);
        kit.button(&view.flee.label, button, Press::Quiet, hit);
    }
    let wounds = Wounds {
        now: you.wounds,
        of: you.of,
        text: &you.wounds_text,
        fresh: latest(view, false, FRESH_TICKS),
        flee_at: Some(you.flee_at),
        bands: &you.bands,
    };
    let swing = you.swing.as_ref().map(|s| (s, Tone::Work));
    let low = under(inside, at.1);
    bars(kit, view, &wounds, swing, None, low);
    if let Some(slot) = &you.traps {
        let y = low.y + 22 + 2 * BAR + S2 + S1;
        traps::slot(
            kit,
            slot,
            Rect::new(low.x - S1, y, low.w + 2 * S1, traps::TALL),
        );
    }
    mark(kit, latest(view, false, RISE_TICKS), at);
}

/// The picture of the place the fight is in, else of the one shown.
// check-text: not player text, a portrait's id
fn behind(view: &CombatView) -> String {
    if view.camp.as_ref().is_some_and(|c| !c.defenders.is_empty()) {
        return "place.camp".to_owned();
    }
    let fought = view.path.iter().find(|p| p.fought);
    let id = fought.map_or(view.place.id.as_str(), |p| p.id.as_str());
    format!("place.{id}")
}

/// The foe's patch over `r`: the creature the pointer is over, which the view
/// names only while no fight runs; the foe standing; the rest; the fallen one while the next comes; the time left
/// while dead; or what to do.
fn foe(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    if let Some(foe) = &view.preview {
        standing(kit, view, foe, r);
        return;
    }
    let fight = view.fight.as_ref().filter(|_| view.dead.is_none());
    match (fight, fight.and_then(|f| f.foe.as_ref())) {
        (Some(_), Some(foe)) => standing(kit, view, foe, r),
        (Some(fight), None) => match &fight.rest {
            Some(rest) => resting(kit, view, fight, rest, r),
            None => between(kit, view, fight, r),
        },
        (None, _) => alone(kit, view, r),
    }
}

/// The `fight` another tab shows, over `r`: who it is with, and the way there.
// check-text: not a data name, the view's words in the player's language
fn elsewhere(kit: &mut Kit<'_>, view: &CombatView, fight: &ElsewhereView, r: PxRect) {
    let (at, inside) = fighter(kit, &fight.name, Patch::Running, r);
    let who = (fight.id.as_str(), fight.icon.id.as_str());
    portrait(kit, &behind(view), who, false, at, 0, None);
    let x = at.0 + PORTRAIT + GAP;
    let words = Rect::new(x, at.1 + S1, inside.x + inside.w - x, PORTRAIT);
    kit.text_wrapped(Face::Body, &fight.words, words, Ink::Tan);
    let low = under(inside, at.1);
    let button = Rect::new(low.x, low.y + S3, low.w, BUTTON);
    let hit = (widget::BUTTON, combat::SHOW);
    kit.button(&fight.button.label, button, Press::Main, hit);
}

/// Who `fight` is with while it doesn't stand: its id and its icon.
fn awaited(fight: &FightView) -> (&str, &str) {
    let foe = fight.awaited.as_ref();
    foe.map_or(("", NOBODY), |foe| (foe.id.as_str(), foe.icon.id.as_str()))
}

/// The wounds of the great beast `fight` waits for under the wait's bar, which is at
/// the top of `r`.
fn kept_wounds(kit: &mut Kit<'_>, view: &CombatView, fight: &FightView, r: PxRect) {
    let Some(foe) = &fight.awaited else { return };
    let y = r.y + LINE + METER + S1;
    let line = Rect::new(r.x, y, r.w, FACT);
    kit.fact(&view.wounds_label, &foe.wounds_text, line, Ink::Parchment);
    let bar = Rect::new(r.x, y + FACT, r.w, BAR);
    kit.bar(bar, foe.wounds.into(), foe.of.into(), Tone::Wound);
}

/// The character's rest from `fight`, over `r`.
// check-text: not a data name, the view's words in the player's language
fn resting(kit: &mut Kit<'_>, view: &CombatView, fight: &FightView, rest: &RestView, r: PxRect) {
    let (at, inside) = fighter(kit, &rest.title, Patch::Locked, r);
    portrait(kit, &behind(view), awaited(fight), false, at, 0, None);
    let x = at.0 + PORTRAIT + GAP;
    let words = Rect::new(x, at.1 + S1, inside.x + inside.w - x, PORTRAIT);
    let tall = kit.text_wrapped(Face::Body, &rest.words, words, Ink::Tan) + S1;
    // What is done meanwhile: the bar is the rest's.
    if let Some(cutting) = &fight.cutting {
        let below = Rect::new(words.x, words.y + tall, words.w, words.h - tall);
        kit.text_wrapped(Face::Note, cutting, below, Ink::Parchment);
    }
    let low = under(inside, at.1);
    let said = match &fight.awaited {
        Some(_) => &fight.next_text,
        None => &rest.title,
    };
    waiting(kit, said, &rest.bar, low);
    kept_wounds(kit, view, fight, low);
}

/// The foe `foe` standing, or one the pointer is over.
// check-text: not a data name, the view's words in the player's language
fn standing(kit: &mut Kit<'_>, view: &CombatView, foe: &FoeView, r: PxRect) {
    let sign = if foe.prefix.is_some() { 20 } else { 0 };
    let kept = foe.prefix_word.as_ref();
    let kept = kept.map_or(0, |word| kit.width(Face::Note, word) + sign + S2);
    let (at, inside) = fighter_beside(kit, &foe.name, Patch::Rest, r, kept);
    if let Some(prefix) = &foe.prefix_word {
        let y = inside.y - S1 + 6;
        let right = inside.x + inside.w;
        let mut from = kit.text_right(Face::Note, prefix, right, y, Ink::Tan);
        if let Some(id) = &foe.prefix {
            from -= 20;
            let sign = Rect::new(from, y, 16, 16);
            kit.icon(&format!("prefix.{id}"), false, sign);
        }
        let word = Rect::new(from, y, right - from, kit.line_height(Face::Note));
        kit.buf.hit(word, widget::BUTTON, combat::CONDITION);
    }
    // One the pointer is over takes no blows.
    let here = foe.swing.is_some();
    let struck = latest(view, true, FLASH_TICKS.1).filter(|_| here);
    let off = if here { jolt(view, false) } else { 0 };
    let who = (foe.id.as_str(), foe.icon.id.as_str());
    portrait(kit, &behind(view), who, false, at, off, struck);
    let picture = Rect::new(at.0, at.1, PORTRAIT, PORTRAIT);
    kit.book(foe.icon.book, picture);
    if let Some(trap) = foe.caught.as_ref().filter(|_| here) {
        traps::caught(kit, trap, picture);
    }
    let (x, right) = (at.0 + PORTRAIT + GAP, inside.x + inside.w);
    let mut y = at.1;
    if let Some(threat) = &foe.threat {
        let end = threat_word(kit, Face::Head, threat, (x, y - S1));
        if threat.trap.is_some() {
            let word = Rect::new(x, y - S1, end - x, kit.line_height(Face::Head));
            kit.buf.hit(word, widget::BUTTON, combat::THREAT);
        }
    }
    y += 40 - S1;
    facts(kit, &foe.facts, (x, y), (right, FACTS));
    let wounds = Wounds {
        now: foe.wounds,
        of: foe.of,
        text: &foe.wounds_text,
        fresh: latest(view, true, FRESH_TICKS).filter(|_| here),
        flee_at: None,
        bands: &[],
    };
    let low = under(inside, at.1);
    let swing = foe.swing.as_ref().map(|s| (s, Tone::Flat(Ink::Iron)));
    let leaves = foe.drops.as_deref();
    bars(kit, view, &wounds, swing, leaves, low);
    // Under its swing's bar.
    let line = Rect::new(low.x, low.y + 24 + 2 * BAR + S2, low.w, BAR);
    let y = kit.middle(Face::Note, line);
    if let Some(yours) = &foe.yours {
        weapon_line(kit, foe, yours, line);
    } else if let Some(hour) = &foe.hour {
        let end = kit.text(Face::Note, &hour.label, line.x, y, Ink::Tan) + S1;
        let end = kit.text(Face::Note, &hour.gain, end, y, Ink::Parchment) + S2;
        let right = line.x + line.w;
        match (&hour.low, &foe.better) {
            // The way to a creature that brings more; its hint names it.
            (Some(low), Some(_)) => {
                let arrow = kit.link_width(Face::Note, "");
                let low = kit.fitted(Face::Note, low, right - end - arrow);
                let x = right - kit.link_width(Face::Note, &low);
                kit.link(Face::Note, &low, (x, y), Ink::Copper);
                let at = Rect::new(x, y, right - x, kit.line_height(Face::Note));
                kit.link_hit(at, combat::BETTER);
            }
            (Some(low), None) => {
                let low = kit.fitted(Face::Note, low, right - end);
                kit.text_right(Face::Note, &low, right, y, Ink::Copper);
            }
            _ => {}
        }
    }
    mark(kit, latest(view, true, RISE_TICKS).filter(|_| here), at);
}

/// What the weapon held does to `foe` at the end of `line`, and before it the skill it
/// brings, as its row in the list says it.
// check-text: not a data name, the view's words in the player's language
fn weapon_line(kit: &mut Kit<'_>, foe: &FoeView, yours: &FactView, line: PxRect) {
    let words = kit.width(Face::Note, &yours.label) + kit.width(Face::Note, &yours.value);
    let from = line.x + line.w - (MARK + words + S1);
    fact_line(
        kit,
        yours,
        Rect::new(from, line.y, line.x + line.w - from, line.h),
    );
    let Some(hour) = &foe.hour else { return };
    let y = kit.middle(Face::Note, line);
    let right = from - S2;
    let end = match (&hour.low, &foe.better) {
        (Some(low), Some(_)) => {
            let low = kit.fitted(
                Face::Note,
                low,
                right - line.x - kit.link_width(Face::Note, ""),
            );
            let end = kit.link(Face::Note, &low, (line.x, y), Ink::Copper);
            let at = Rect::new(line.x, y, end - line.x, kit.line_height(Face::Note));
            kit.link_hit(at, combat::BETTER);
            end
        }
        (Some(low), None) => {
            let low = kit.fitted(Face::Note, low, right - line.x);
            kit.text(Face::Note, &low, line.x, y, Ink::Copper)
        }
        _ => kit.text(Face::Note, &hour.label, line.x, y, Ink::Tan),
    } + S1;
    if end + kit.width(Face::Note, &hour.gain) <= right {
        kit.text(Face::Note, &hour.gain, end, y, Ink::Parchment);
    }
}

/// The wait for the next foe of `fight`, the last one fallen.
// check-text: not a data name, the view's words in the player's language
fn between(kit: &mut Kit<'_>, view: &CombatView, fight: &FightView, r: PxRect) {
    let fallen = fight.fallen.as_ref();
    let name = fallen.map_or(fight.area.as_str(), |f| f.name.as_str());
    let (at, inside) = fighter(kit, name, Patch::Locked, r);
    let who = fallen.map_or(awaited(fight), |f| (f.id.as_str(), f.icon.id.as_str()));
    let struck = latest(view, true, FLASH_TICKS.1);
    portrait(kit, &behind(view), who, fallen.is_some(), at, 0, struck);
    if fallen.is_some() {
        let x = at.0 + PORTRAIT + GAP;
        kit.text(Face::Head, &view.slain, x, at.1 - S1, Ink::Tan);
    }
    if let Some(next) = &fight.next {
        let words = fight.cutting.as_ref().unwrap_or(&fight.next_text);
        let low = under(inside, at.1);
        waiting(kit, words, next, low);
        kept_wounds(kit, view, fight, low);
    }
    mark(kit, latest(view, true, RISE_TICKS), at);
}

/// `words` over the bar of `wait` in `r`.
fn waiting(kit: &mut Kit<'_>, words: &str, wait: &BarView, r: PxRect) {
    let end = kit.text_right(Face::Body, &wait.left, r.x + r.w, r.y, Ink::Parchment);
    let faces = [Face::Body, Face::Note];
    let (face, words) = kit.fitted_in(&faces, words, end - S2 - r.x);
    kit.text(face, &words, r.x, r.y, Ink::Tan);
    let bar = Rect::new(r.x, r.y + LINE, r.w, METER);
    let tone = Tone::Flat(Ink::Iron);
    kit.bar(bar, u64::from(wait.done), u64::from(wait.total), tone);
}

/// No foe: the time left while dead, or what to do.
// check-text: not a data name, the view's words in the player's language
fn alone(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    kit.patch(r, Patch::Locked);
    let inside = Rect::new(r.x + PAD, r.y + PAD, r.w - 2 * PAD, r.h - 2 * PAD);
    let x = inside.x + (inside.w - PORTRAIT) / 2;
    let tray = Rect::new(x, inside.y + S2, PORTRAIT, PORTRAIT);
    let at = (tray.x, tray.y);
    portrait(kit, &behind(view), ("", NOBODY), false, at, 0, None);
    let low = Rect::new(
        inside.x,
        tray.y + PORTRAIT + S3,
        inside.w,
        inside.y + inside.h - tray.y - PORTRAIT - S3,
    );
    if let Some(dead) = &view.dead {
        waiting(kit, &view.dead_text, dead, low);
        return;
    }
    let mut y = low.y;
    for line in kit.lines(Face::Body, &view.idle, low.w) {
        kit.text_center(Face::Body, &line, low, y, Ink::Tan);
        y += kit.line_height(Face::Body);
    }
    if let Some(most) = &view.most {
        better(kit, most, Rect::new(low.x, y + S1, low.w, low.h));
    }
}

// ---- what came of it

/// How a fight goes, side by side on a sheet over `r`: until the first one
/// fills its place with spoils and blows.
fn tips(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    kit.vellum(r, false);
    let each = (r.w - 2 * S3) / nth(view.tips.len()).max(1);
    for (n, (icon, words)) in view.tips.iter().enumerate() {
        let x = r.x + S3 + nth(n) * each;
        let tray = Rect::new(x, r.y + (r.h - TRAY) / 2, TRAY, TRAY);
        kit.item(&icon.id, false, tray, Rim::Common);
        let room = each - TRAY - GAP - S2;
        let line = kit.line_height(Face::Body);
        let tall = nth(kit.lines(Face::Body, words, room).len()) * line;
        let at = Rect::new(tray.x + TRAY + GAP, r.y + (r.h - tall) / 2, room, r.h);
        kit.text_wrapped(Face::Body, words, at, Ink::Script);
    }
}

/// The spoils in `r`: everything the fight brought in, laid out in a drawer.
// check-text: not a data name, the view's words in the player's language
fn spoils(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    let right = r.x + r.w;
    let cut = view.fight.as_ref().and_then(|f| f.butchered.as_deref());
    let room = cut.map_or(0, |words| kit.width(Face::Note, words) + S2);
    kit.section(&view.spoils.title, r.x, r.y, right - room);
    if let Some(words) = cut {
        kit.text_right(Face::Note, words, right, r.y, Ink::Tan);
    }
    let drawer = Rect::new(r.x, r.y + SPOILS_TOP, r.w, TRAY + 16);
    kit.drawer(drawer);
    if view.spoils.items.is_empty() {
        let y = kit.middle(Face::Body, drawer);
        kit.text_center(Face::Body, &view.spoils.empty, drawer, y, Ink::Dim);
        return;
    }
    let step = TRAY + S2;
    let fit = (drawer.w - 24 + S2) / step;
    let row = fit * step - S2;
    let left = drawer.x + (drawer.w - row) / 4 * 2;
    for n in 0..count(fit) {
        let at = Rect::new(left + nth(n) * step, drawer.y + 8, TRAY, TRAY);
        match view.spoils.items.get(n) {
            Some(spoil) => spoil_tray(kit, spoil, at),
            None => kit.tray(at, Rim::Empty),
        }
    }
}

/// An item of the spoils in its tray over `r`; what the last kill added
/// rises from it, and it glints.
fn spoil_tray(kit: &mut Kit<'_>, spoil: &SpoilView, r: PxRect) {
    let fresh = spoil.age < GAINED_TICKS;
    // It drops into its tray.
    let fall = 12 - motion::ease_out(spoil.age, 12, 12);
    kit.tray(r, Rim::Common);
    let side = TRAY - 8;
    let icon = Rect::new(r.x + 4, r.y + 4 - fall / 2 * 2, side, side);
    kit.icon(&spoil.icon.id, false, icon);
    let w = kit.width(Face::Body, &spoil.count);
    let at = (r.x + r.w - w - S1, r.y + r.h - 22);
    kit.text_on_scene(Face::Body, &spoil.count, at.0, at.1, Ink::Parchment);
    let Some(gained) = spoil.gained.as_deref().filter(|_| fresh) else {
        return;
    };
    if spoil.age < GAINED_TICKS / 2 {
        kit.spark(r.x + r.w - S2, r.y + S2);
    }
    let up = motion::ease_out(spoil.age, GAINED_TICKS, 26);
    kit.text_on_scene(Face::Name, gained, r.x + S1, r.y + 2 - up, Ink::Moss);
}

/// The last blows in words in `r`, newest first and brightest, and the
/// kills so far.
// check-text: not a data name, the view's words in the player's language
fn blow_by_blow(kit: &mut Kit<'_>, view: &CombatView, r: PxRect) {
    let right = r.x + r.w;
    let kills = kit.width(Face::Note, &view.kills);
    kit.section(&view.blows_title, r.x, r.y, right - kills - S2);
    kit.text_right(Face::Note, &view.kills, right, r.y, Ink::Tan);
    let mut step = kit.line_height(Face::Body);
    let mut room = r.h - 20;
    if let Some(then) = &view.then {
        // What goes on after the fight is the last line; the blows stand closer.
        room -= kit.line_height(Face::Note);
        step = (room / BLOWS).clamp(BLOW, step.max(BLOW));
        let then = kit.fitted(Face::Note, then, r.w);
        kit.text(Face::Note, &then, r.x, r.y + 20 + room, Ink::Ochre);
    }
    let fit = count(room / step.max(1));
    // cut: the latest blows; the log has the fight.
    for (n, blow) in view.blows.iter().take(fit).enumerate() {
        let ink = match (n, blow.mine, blow.crit) {
            (_, true, true) => Ink::Copper,
            (0, true, _) => Ink::Parchment,
            (_, true, _) => Ink::Tan,
            (0, false, _) if blow.hit => Ink::Danger,
            _ => Ink::Dim,
        };
        let y = r.y + 20 + nth(n) * step;
        let (face, words) = kit.fitted_in(&[Face::Body, Face::Note], &blow.words, r.w);
        kit.text(face, &words, r.x, y, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::glyph::GlyphSkin;
    use shuyi::prelude::{Cell, Rgb};

    #[test]
    fn every_place_and_creature_is_a_click_away() {
        let area = AreaRow {
            foes: vec![FoeRow::default(); 6],
            ..AreaRow::default()
        };
        let view = CombatView {
            tabs: vec![crate::view::TabView::default(); 2],
            path: vec![crate::pages::hunt::PlaceView::default(); 6],
            row: 2,
            place: area,
            ..CombatView::default()
        };
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let look = Look::of(&ctx);
        let black = Rgb::new(0, 0, 0);
        let spec = crate::CONSOLE.sized(130, 29);
        let mut buf = GlyphBuffer::with_spec(spec, Cell::new(' ', black, black));
        let body = Region::whole(&buf);
        paint(GlyphSkin::game(), &view, &body, &look, &mut buf);
        buf.seal();
        let of = |on| {
            let hits = buf.hits().iter().filter(|h| h.widget == on);
            let items = hits.map(|h| {
                assert!(h.rect.y >= 0 && h.rect.y + h.rect.h <= 464, "{h:?}");
                h.item
            });
            // The place is reached by its strap and by the button on it.
            let mut items: Vec<u32> = items.collect();
            items.dedup();
            items
        };
        assert_eq!(of(widget::PLACE), [0, 1, 2, 3, 4, 5]);
        let all: Vec<u32> = (0..=6).map(|slot| combat::target(2, slot)).collect();
        assert_eq!(of(widget::CREATURE), all);
    }

    #[test]
    fn who_swings_leans_in_and_who_is_hit_is_knocked_back() {
        let blow = |mine, hit, age| BlowView {
            mine,
            hit,
            age,
            ..BlowView::default()
        };
        let view = |blows| CombatView {
            blows,
            ..CombatView::default()
        };
        let struck = view(vec![blow(true, true, 0)]);
        assert_eq!((jolt(&struck, true), jolt(&struck, false)), (10, 10));
        // A miss moves only who swung.
        let missed = view(vec![blow(false, false, 0)]);
        assert_eq!((jolt(&missed, true), jolt(&missed, false)), (0, -10));
        // Both are back in their places once it is over.
        let over = view(vec![blow(true, true, JOLT_TICKS)]);
        assert_eq!((jolt(&over, true), jolt(&over, false)), (0, 0));
    }
}
