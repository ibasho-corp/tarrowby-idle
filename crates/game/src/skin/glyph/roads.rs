//! The Roads tab's painter (ticket 0227, `docs/design/look.md`): at the left
//! the land in a copper window, painted where the files have it
//! ([`crate::skin::roadmap`]) or in flat shapes, the stretches laid on it in
//! their own surface, and at each place its tray and what its road gives
//! (`ROAD` hits from 0 on); at the right a sheet of vellum with the road
//! picked, its grades in studs and the stretch being laid, and under it the
//! leather to lay it on. The work's motion plays in a corner of the land.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use super::cards::{TAB_ROWS, tab_row, tip};
use super::live::{self, Hour};
use super::picks;
use super::work::{self, Work};
use crate::pages::roads::{GradeView, NeedView, RoadDetail, RoadTag, RoadsView, SpotView, item};
use crate::shell::layout::{Region, Size};
use crate::skin::roadmap::RoadMap;
use crate::skin::space::{BAR, GAP, METER, S1, S2, S3, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone, widget};

/// The map, in the console's pixels: two to one of its own.
const MAP: (i32, i32) = (640, 424);
/// The console's pixels to one of the map's.
const ZOOM: i32 = 2;
/// Where home is when the files have no map, in the map's pixels.
const HOME: (i32, i32) = (160, 128);
/// A place's tray.
const TRAY: i32 = 44;
/// The sheet's height, and from its edge to what is on it.
const SHEET: i32 = 262;
const PAD: i32 = 18;
/// A line of the sheet's grades, and of the leather's facts.
const ROW: i32 = 22;
/// The tray of a thing a stretch takes.
const NEED: i32 = 40;
/// The button.
const PRESS: (i32, i32) = (124, 40);
/// The window the work's motion plays in.
const WORK: (i32, i32) = (184, 112);

/// Paints `view` in the page's inside `region`.
pub fn paint(
    skin: &dyn Skin,
    view: &RoadsView,
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    tab_row(skin, &view.tabs, region, look, buf);
    let parts = region.split_rows(&[Size::Cells(TAB_ROWS), Size::Fill]);
    let Some(r) = parts.get(1).map(Region::px) else {
        return;
    };
    let map = Rect::new(r.x, r.y + 2, MAP.0.min(r.w), MAP.1.min(r.h));
    paint_map(skin, view, map, look, buf);
    let x = map.x + map.w + GAP;
    let side = Rect::new(x, map.y, (r.x + r.w - x).max(0), map.h);
    if view.detail.button.is_none() {
        // Nothing left to lay: the sheet alone.
        paint_sheet(&mut Kit::new(skin, look, buf), &view.detail, side);
        return;
    }
    let sheet = Rect::new(side.x, side.y, side.w, SHEET);
    let top = sheet.y + SHEET + GAP;
    let foot = Rect::new(side.x, top, side.w, side.y + side.h - top);
    paint_foot(skin, &view.detail, foot, look, buf);
    paint_sheet(&mut Kit::new(skin, look, buf), &view.detail, sheet);
    if let Some(pick) = &view.detail.pick {
        picks::menu(&mut Kit::new(skin, look, buf), pick, r);
    }
}

/// The grade that lies on top at stretch `n` of a road whose grades are
/// `grades`, if any does.
fn surface(grades: &[(u8, u8)], n: usize) -> Option<usize> {
    grades.iter().rposition(|&(done, _)| usize::from(done) > n)
}

/// The land over `r`: the roads, home and the places.
fn paint_map(skin: &dyn Skin, view: &RoadsView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let map = skin.art().and_then(|art| art.roads());
    let on = |(x, y): (i32, i32)| (r.x + x * ZOOM, r.y + y * ZOOM);
    if let Some(map) = map {
        let src = PxRect::from(map.land.rect);
        let dest = Rect::new(r.x, r.y, src.w * ZOOM, src.h * ZOOM);
        kit.picture(map.land, src, dest, r, false);
    } else {
        kit.fill(r, Ink::Hide);
    }
    for spot in &view.spots {
        match map {
            Some(map) => laid(&mut kit, map, spot, r),
            None => drawn(&mut kit, spot, r),
        }
    }
    kit.window(r);
    let home = on(map.map_or(HOME, |m| m.home));
    let at = Rect::new(home.0 - 60, home.1 + 22, 120, 20);
    if map.is_none() {
        // check-text: not player text, an icon's id
        let icon = Rect::new(home.0 - TRAY / 2, home.1 - TRAY / 2, TRAY, TRAY);
        kit.icon("page.homestead", false, icon);
    }
    centered(&mut kit, &view.home, at, Ink::Parchment);
    for (n, spot) in (0..).zip(&view.spots) {
        place(&mut kit, spot, on(spot.at), n);
    }
    if let (Some(plan), Some(_)) = (&view.detail.plan, view.detail.progress) {
        let (w, h) = WORK;
        let at = Rect::new(r.x + GAP, r.y + r.h - h - GAP, w, h);
        let id = view.detail.action.as_str();
        // check-text: not player text, the page's id
        let page = "roadbuilding";
        live::place(skin, (id, page, 0), at, Hour::Lit, look, buf);
        let makes = plan.takes.first().map_or("", |t| t.icon.id.as_str());
        work::paint(skin, &Work::of(plan, makes), at, look, buf);
        let mut kit = Kit::new(skin, look, buf);
        kit.window(at);
    }
}

/// How many stretches a road's longest grade has: what its way is cut into.
fn cuts(spot: &SpotView) -> usize {
    let most = spot.grades.iter().map(|&(_, of)| of).max();
    usize::from(most.unwrap_or(0))
}

/// The stretch being laid now, from home.
fn next(spot: &SpotView) -> usize {
    let going = spot.grades.iter().find(|&&(done, of)| done < of);
    going.map_or(0, |&(done, _)| usize::from(done))
}

/// The stretches of `spot`'s road on the painted land over `r`, and light
/// where one is being laid.
fn laid(kit: &mut Kit<'_>, map: &RoadMap, spot: &SpotView, r: PxRect) {
    for n in 0..cuts(spot) {
        let Some(grade) = surface(&spot.grades, n) else {
            continue;
        };
        if let Some(part) = map.stretch(&spot.id, grade, n) {
            let src = PxRect::from(part.picture.rect);
            let (x, y) = (r.x + part.to.0 * ZOOM, r.y + part.to.1 * ZOOM);
            let dest = Rect::new(x, y, src.w * ZOOM, src.h * ZOOM);
            kit.picture(part.picture, src, dest, r, false);
        }
    }
    let going = map.stretch(&spot.id, 0, next(spot));
    if let Some(part) = going.filter(|_| spot.running) {
        let half = |n: u32| i32::try_from(n).unwrap_or(0) / 2;
        let x = part.to.0 + half(part.picture.rect.w);
        let y = part.to.1 + half(part.picture.rect.h);
        kit.glow_in(r.x + x * ZOOM, r.y + y * ZOOM, 96, 210, r);
    }
}

/// The same with no painted land: a straight row of dots, each stretch in its
/// surface's colour.
fn drawn(kit: &mut Kit<'_>, spot: &SpotView, r: PxRect) {
    const DOTS: i32 = 4;
    const INKS: [Ink; 3] = [Ink::Ochre, Ink::Ash, Ink::Parchment];
    let cuts = i32::try_from(cuts(spot)).unwrap_or(0);
    for n in 0..cuts * DOTS {
        let of = cuts * DOTS;
        let along = |from: i32, to: i32| (from + (to - from) * (2 * n + 1) / (2 * of)) * ZOOM;
        let (x, y) = (along(HOME.0, spot.at.0), along(HOME.1, spot.at.1));
        let stretch = usize::try_from(n / DOTS).unwrap_or(0);
        let grade = surface(&spot.grades, stretch);
        let ink = grade.map_or(Ink::Edge, |g| INKS[g.min(INKS.len() - 1)]);
        let side = if grade.is_some() { 8 } else { 4 };
        let at = Rect::new(r.x + x - side / 2, r.y + y - side / 2, side, side);
        kit.fill(at, ink);
        if spot.running && stretch == next(spot) && n % DOTS == DOTS / 2 {
            kit.glow_in(r.x + x, r.y + y, 96, 210, r);
        }
    }
}

/// `words` in the middle of `r`, to be read over the land.
fn centered(kit: &mut Kit<'_>, words: &str, r: PxRect, ink: Ink) {
    let x = r.x + (r.w - kit.width(Face::Note, words)) / 2;
    kit.text_on_scene(Face::Note, words, x, r.y, ink);
}

/// The `n`th place, its middle at `(x, y)`: its tray, its name, and what its
/// road gives or the level it waits for.
// check-text: not a data name, the view's words in the player's language
fn place(kit: &mut Kit<'_>, spot: &SpotView, (x, y): (i32, i32), n: u32) {
    let tray = Rect::new(x - TRAY / 2, y - TRAY / 2, TRAY, TRAY);
    let rim = match (spot.picked, spot.locked) {
        (true, _) => Rim::Picked,
        (false, true) => Rim::Empty,
        (false, false) => Rim::Common,
    };
    kit.scrim((x, tray.y + TRAY + 18), 132, 56);
    kit.item(&spot.icon.id, spot.locked, tray, rim);
    if spot.locked {
        kit.padlock(tray.x + TRAY - 14, tray.y + TRAY - 18, 1);
    }
    let line = Rect::new(x - 66, tray.y + TRAY + 2, 132, 18);
    centered(kit, &spot.name, line, Ink::Parchment);
    let ink = if spot.locked { Ink::Tan } else { Ink::Moss };
    let under = Rect::new(line.x, line.y + 16, line.w, line.h);
    centered(kit, &spot.note, under, ink);
    let all = Rect::new(x - 40, tray.y, 80, TRAY + 38);
    kit.buf.hit(all, widget::ROAD, n);
}

/// The road picked over the sheet `r`: what it gives, its grades, and the
/// stretch being laid.
// check-text: not a data name, the view's words in the player's language
fn paint_sheet(kit: &mut Kit<'_>, d: &RoadDetail, r: PxRect) {
    kit.vellum(r, false);
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    let tray = Rect::new(x, r.y + 14, TRAY, TRAY);
    kit.item(&d.icon.id, false, tray, Rim::Common);
    let after = x + TRAY + GAP;
    let name = kit.fitted(Face::Head, &d.name, right - after);
    kit.text(Face::Head, &name, after, r.y + 8, Ink::Script);
    let ink = if d.begun {
        Ink::ScriptCoin
    } else {
        Ink::ScriptDim
    };
    // Two skills take a second line, and what is under it moves down.
    let gives = kit.lines(Face::Note, &d.gives, right - after);
    let (first, under) = if gives.len() > 1 { (36, 78) } else { (42, 68) };
    for (n, line) in (0..).zip(gives.iter().take(2)) {
        let y = r.y + first + n * kit.line_height(Face::Note);
        kit.text(Face::Note, line, after, y, ink);
    }
    let top = r.y + under;
    for (n, grade) in (0..).zip(&d.grades) {
        let line = Rect::new(x, top + n * ROW, right - x, ROW);
        paint_grade(kit, grade, line);
    }
    let y = top + 3 * ROW + S1;
    kit.fill(Rect::new(x, y, right - x, 2), Ink::ScriptRule);
    let Some(stretch) = &d.stretch else {
        if let Some(why) = &d.why {
            let at = Rect::new(x, y, right - x, r.y + r.h - y);
            let y = kit.middle(Face::Name, at);
            kit.text_center(Face::Name, why, at, y, Ink::Script);
        }
        return;
    };
    let line = Rect::new(x, y + S1, right - x, 20);
    kit.fact(&stretch.label, &stretch.yards, line, Ink::Script);
    let bar = Rect::new(x, line.y + 22, right - x, METER);
    let (part, of) = stretch.part;
    kit.bar(bar, part.into(), of.into(), Tone::Kept);
    let y = bar.y + METER + 6;
    kit.text(Face::Note, &stretch.takes, x, y, Ink::ScriptDim);
    if let Some(pick) = &d.pick {
        picks::button(kit, pick, (right, y - 4));
    }
    let count = i32::try_from(stretch.needs.len()).unwrap_or(1).max(2);
    let wide = (right - x) / count / 2 * 2;
    for (n, need) in (0..).zip(&stretch.needs) {
        let at = i32::try_from(n).unwrap_or(0) * wide;
        let at = Rect::new(x + at, y + 20, wide, NEED);
        paint_need(kit, need, at, item::NEED + n);
    }
}

/// A grade's line over `r`: its name, its studs, and the level it waits for.
// check-text: not a data name, the view's words in the player's language
fn paint_grade(kit: &mut Kit<'_>, grade: &GradeView, r: PxRect) {
    let y = kit.middle(Face::Body, r);
    let ink = if grade.needs.is_some() {
        Ink::ScriptDim
    } else {
        Ink::Script
    };
    kit.text(Face::Body, &grade.name, r.x, y, ink);
    let end = kit.pips(r.x + 72, r.y + 5, grade.done, grade.of);
    if let Some(needs) = &grade.needs {
        let words = kit.fitted(Face::Note, needs, r.x + r.w - end - S2);
        let y = kit.middle(Face::Note, r);
        kit.text_right(Face::Note, &words, r.x + r.w, y, Ink::ScriptDim);
    }
}

/// A thing a stretch takes over `r`, a link to where it can be had: the
/// `ROAD` hit `hit`.
// check-text: not a data name, the view's words in the player's language
fn paint_need(kit: &mut Kit<'_>, need: &NeedView, r: PxRect, hit: u32) {
    let tray = Rect::new(r.x, r.y, NEED, NEED);
    let rim = if need.missing {
        Rim::Empty
    } else {
        Rim::Common
    };
    kit.item(&need.icon.id, need.missing, tray, rim);
    if need.missing {
        kit.lack(tray);
    }
    let (x, w) = (r.x + NEED + 6, r.w - NEED - 6 - S1);
    let name = kit.fitted(Face::Note, &need.name, w);
    kit.text(Face::Note, &name, x, r.y + 1, Ink::Script);
    let ink = match (need.missing, need.enough) {
        (true, _) => Ink::ScriptDanger,
        (false, true) => Ink::Script,
        (false, false) => Ink::ScriptDim,
    };
    let count = kit.fitted(Face::Note, &need.count, w);
    if need.source.is_none() {
        kit.text(Face::Note, &count, x, r.y + 19, ink);
        return;
    }
    kit.link(Face::Note, &count, (x, r.y + 19), ink);
    let all = Rect::new(r.x, r.y, r.w - S1, r.h);
    kit.link_to(all, (widget::ROAD, hit));
}

/// Where the road is laid, over `r`: its numbers, the button, and the bar of
/// the load or why it can't be laid.
// check-text: not a data name, the view's words in the player's language
fn paint_foot(skin: &dyn Skin, d: &RoadDetail, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    let mut kit = Kit::new(skin, look, buf);
    let Some(button) = &d.button else {
        return;
    };
    let patch = match (d.progress, button.enabled) {
        (Some(_), _) => Patch::Running,
        (None, true) => Patch::Rest,
        (None, false) => Patch::Locked,
    };
    kit.patch(r, patch);
    let (x, right) = (r.x + PAD, r.x + r.w - PAD);
    for (n, fact) in (0..).zip(&d.facts) {
        let line = Rect::new(x, r.y + 10 + n * ROW, right - x, ROW);
        kit.fact(&fact.label, &fact.value, line, Ink::Parchment);
    }
    let y = r.y + r.h - PRESS.1 - 10;
    let at = Rect::new(right - PRESS.0, y, PRESS.0, PRESS.1);
    let press = match (button.enabled, d.progress) {
        (false, _) => Press::Off,
        (true, Some(_)) => Press::Quiet,
        (true, None) => Press::Main,
    };
    kit.button(&button.label, at, press, (widget::ROAD, item::MAIN));
    let wide = at.x - S3 - x;
    if let Some((done, of)) = d.progress {
        let bar = Rect::new(x, y + (PRESS.1 - BAR) / 2, wide, BAR);
        kit.bar(bar, done.into(), of.into(), Tone::Work);
        if let Some(tip) = tip(bar, done, of) {
            live::embers(skin, tip, look, buf);
        }
    } else if let Some(why) = &d.why {
        let tall = kit.line_height(Face::Note);
        let lines = kit.lines(Face::Note, why, wide);
        let count = i32::try_from(lines.len().min(2)).unwrap_or(1);
        let top = y + (PRESS.1 - count * tall) / 2;
        let at = Rect::new(x, top, wide, 2 * tall);
        kit.text_wrapped(Face::Note, why, at, Ink::Danger);
    }
}

/// The tag `road` on its place's page, its right end at `right`, in a line of
/// tabs at `y`; says where it begins.
pub fn tag(kit: &mut Kit<'_>, road: &RoadTag, right: i32, y: i32) -> i32 {
    let w = kit.link_width(Face::Note, &road.label) + 2 * S2;
    let r = Rect::new(right - w, y, w, TAB);
    let top = kit.middle(Face::Note, r) - 1;
    kit.link(Face::Note, &road.label, (r.x + S2, top), Ink::Moss);
    kit.link_to(r, (widget::ROAD, item::TAG));
    r.x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_grade_laid_lies_on_top() {
        let grades = [(5, 5), (2, 5), (0, 5)];
        let top: Vec<_> = (0..5).map(|n| surface(&grades, n)).collect();
        assert_eq!(top, [Some(1), Some(1), Some(0), Some(0), Some(0)]);
        assert_eq!(surface(&[(1, 5), (0, 5)], 1), None);
    }
}
