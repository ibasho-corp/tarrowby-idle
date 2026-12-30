//! The kit's specimen, in tools builds: every primitive of
//! [`crate::skin::Kit`] on one frame, named, for whoever paints a page to
//! see what there is (`bash scripts/gallery.sh <folder> kit`).

use std::collections::BTreeMap;

use rules::Content;
use rules::content::kinds::page::{PageLayout, TabDef};
use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::WidgetKey;

use super::cards::AT_WORK;
use super::live::{self, Hour};
use super::work::{self, Work};
use crate::pages::bank::BANDS_FROM;
use crate::skin::space::{BAR, BUTTON, GAP, MARGIN, METER, S2, S3, S4, TAB};
use crate::skin::{Face, Ink, Kit, Look, Patch, Press, Rim, Skin, Tone};

/// Its buttons' hits: no game widget's.
const NONE: WidgetKey = WidgetKey(u16::MAX);
/// The icon it shows.
// check-text: not player text, an icon id
const ICON: &str = "coins";

/// Paints the specimen over all of `buf`.
/// The rims are named by `rims`, the game's words for each rarity.
pub fn paint(skin: &dyn Skin, rims: &[String; 4], look: &Look, buf: &mut GlyphBuffer) {
    let all = buf.pixel_bounds();
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(all);
    kit.bench(all);
    let left = Rect::new(MARGIN, MARGIN, 400, all.h - 2 * MARGIN);
    words(&mut kit, left);
    let x = left.x + left.w + S4;
    things(&mut kit, rims, x);
    sheets(
        &mut kit,
        Rect::new(x, 352, all.w - x - MARGIN, all.h - MARGIN - 352),
    );
}

/// Paints page `page` of the work's motions over all of `buf`: what each
/// gathering card shows (0 and 1), one of each such motion in a tall card's
/// window (2), and three recipes of each motion at the bench (3).
pub fn motions(
    skin: &dyn Skin,
    content: &Content,
    page: usize,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let all = buf.pixel_bounds();
    let mut kit = Kit::new(skin, look, buf);
    kit.clear(all);
    kit.bench(all);
    if page == STEPS {
        return steps(skin, content, look, buf);
    }
    if page > STEPS {
        return kinds(skin, content, page - STEPS - 1, look, buf);
    }
    let outdoors = page < 3;
    let mut seen = BTreeMap::new();
    let mut works = Vec::new();
    for (_, def) in content.actions.iter() {
        let work = Work::shown(content, def, seen.len() % 2 == 1);
        let times = seen.entry(format!("{:?}", work.motion)).or_insert(0);
        *times += 1;
        let most = [usize::MAX, usize::MAX, 1, 3][page.min(3)];
        if work.motion.outdoors() == outdoors && *times <= most {
            works.push((def, work));
        }
    }
    let (w, h, across) = match page {
        0 | 1 => (AT_WORK[0].0, AT_WORK[0].1, 5),
        2 => (AT_WORK[2].0, AT_WORK[2].1, 4),
        _ => (104, 104, 11),
    };
    let from = if page == 1 { 40 } else { 0 };
    for (n, (def, work)) in works.iter().skip(from).take(55).enumerate() {
        let step = |n: usize, by: i32| 8 + i32::try_from(n).unwrap_or(0) * (by + 4);
        let r = Rect::new(step(n % across, w), step(n / across, h), w, h);
        if r.y + h > all.h {
            break;
        }
        if outdoors {
            let place = (def.id.as_str(), Ink::Moss.name(), 0);
            live::place(skin, place, r, Hour::Lit, look, buf);
        } else {
            Kit::new(skin, look, buf).tray(r, Rim::Picked);
        }
        work::paint(skin, work, r, look, buf);
    }
}

/// The page of the upgrades' steps.
const STEPS: usize = 4;

/// One action of each kind of work there is (its motion, its tab and its
/// tool), named: outdoors on the first two pages, then at the bench.
fn kinds(skin: &dyn Skin, content: &Content, page: usize, look: &Look, buf: &mut GlyphBuffer) {
    let outdoors = page < 2;
    let mut seen = Vec::new();
    let mut works = Vec::new();
    // The pages of the grove, the pens and the plots show no motion.
    let pages = content.pages.iter().flat_map(|(_, page)| {
        let layout = |tab: &TabDef| tab.layout.unwrap_or(page.layout);
        page.tabs.iter().map(move |tab| (&tab.id, layout(tab)))
    });
    let still: Vec<&String> = pages
        .filter(|(_, l)| matches!(l, PageLayout::Grove | PageLayout::Pens | PageLayout::Plots))
        .map(|(id, _)| id)
        .collect();
    for (_, def) in content.actions.iter() {
        if def.tab.as_ref().is_some_and(|tab| still.contains(&tab)) {
            continue;
        }
        let work = Work::shown(content, def, false);
        let kind = (
            work.motion,
            def.tab.clone(),
            def.tool.as_ref().map(|t| t.kind),
        );
        if work.motion.outdoors() == outdoors && !seen.contains(&kind) {
            seen.push(kind);
            works.push((def, work));
        }
    }
    let (w, h, across, down) = if outdoors {
        (218, 84, 5, 6)
    } else {
        (104, 104, 11, 5)
    };
    let from = page % 2 * across * down;
    for (n, (def, work)) in works.iter().skip(from).take(across * down).enumerate() {
        let step = |n: usize, by: i32| 8 + i32::try_from(n).unwrap_or(0) * by;
        let r = Rect::new(step(n % across, w + 4), step(n / across, h + 28), w, h);
        if outdoors {
            let place = (def.id.as_str(), Ink::Moss.name(), 0);
            live::place(skin, place, r, Hour::Lit, look, buf);
        } else {
            Kit::new(skin, look, buf).tray(r, Rim::Picked);
        }
        work::paint(skin, work, r, look, buf);
        let mut kit = Kit::new(skin, look, buf);
        let name = kit.fitted(Face::Note, &def.id, w);
        kit.text(Face::Note, &name, r.x, r.y + h + 2, Ink::Dim);
    }
}

/// Every step of every upgrade, in rows by the profile, on a few of the
/// things it is for.
fn steps(skin: &dyn Skin, content: &Content, look: &Look, buf: &mut GlyphBuffer) {
    let mut y = 8;
    for (id, profile) in content.improve.iter() {
        let mine = content.items.iter();
        let mine = mine.filter(|(_, d)| d.improve.is_some_and(|(p, _)| p == id));
        for (_, thing) in mine.step_by(4).take(3) {
            let mut x = 8;
            for work in Work::steps(content, profile, &thing.icon) {
                let r = Rect::new(x, y, 104, 104);
                Kit::new(skin, look, buf).tray(r, Rim::Picked);
                work::paint(skin, &work, r, look, buf);
                x += 108;
            }
            y += if x > 8 { 108 } else { 0 };
        }
    }
}

/// The letters, the inks, the bars and the marks, on a patch over `left`.
fn words(kit: &mut Kit<'_>, left: Rect) {
    kit.patch(left, Patch::Plain);
    let (x, right) = (left.x + S4, left.x + left.w - S4);
    let mut y = left.y + S3;
    for face in Face::ALL {
        // check-text: not player text, the face's letters
        // The figures too: they stand on the line, all one width.
        let sample = if face == Face::Title {
            "Aa"
        } else {
            "Aa 0123456789"
        };
        let sample = kit.fitted(face, sample, right - x);
        kit.text(face, &sample, x, y, Ink::Parchment);
        y += kit.line_height(face);
    }
    y += S2;
    y += kit.section(Ink::Dim.name(), x, y, right) + S2;
    let inks = [
        Ink::Parchment,
        Ink::Tan,
        Ink::Dim,
        Ink::Copper,
        Ink::Ochre,
        Ink::Moss,
        Ink::Danger,
    ];
    for ink in inks {
        kit.fact(ink.name(), ink.name(), Rect::new(x, y, right - x, 22), ink);
        y += 22;
    }
    y += S2;
    for tone in [Tone::Work, Tone::Kept, Tone::Wound] {
        kit.bar(Rect::new(x, y, right - x, BAR), 62, 100, tone);
        y += BAR + S2;
    }
    kit.bar(Rect::new(x, y, right - x, METER), 40, 100, Tone::Kept);
    y += METER + S2;
    kit.line(x, y, right - x, 40, 100);
    y += S2;
    kit.pips(x, y, 3, 5);
    kit.spark(x + 110, y + 6);
    y += S4;
    let mut at = x;
    for (band, from) in (0u8..).zip(BANDS_FROM) {
        let ink = Ink::QL_BANDS[usize::from(band)];
        let number = from.to_string();
        at = kit.quality(Face::Body, band, &number, at, y) + S2;
        kit.fill(Rect::new(at - S2, y, 1, 1), ink);
    }
    kit.arrow(Rect::new(right - 60, y, 20, 20), false, true);
    kit.arrow(Rect::new(right - 30, y, 20, 20), true, false);
}

/// The patches, the trays and the buttons, from `x`.
fn things(kit: &mut Kit<'_>, named: &[String; 4], x: i32) {
    let mut at = x;
    for patch in [Patch::Rest, Patch::Running, Patch::Locked] {
        let r = Rect::new(at, S4, 190, 120);
        kit.patch(r, patch);
        let name = format!("{patch:?}");
        kit.text_center(Face::Name, &name, r, r.y + 44, Ink::Parchment);
        at += r.w + GAP;
    }
    let mut y = S4 + 120 + S4;
    let mut at = x;
    let rims = [
        Rim::Common,
        Rim::Rare,
        Rim::Masterwork,
        Rim::Fabled,
        Rim::Picked,
        Rim::Empty,
    ];
    for (n, rim) in rims.into_iter().enumerate() {
        kit.item(ICON, rim == Rim::Empty, Rect::new(at, y, 72, 72), rim);
        let name = named.get(n).cloned();
        let name = name.unwrap_or_else(|| format!("{rim:?}"));
        kit.text(Face::Note, &name, at, y + 74, Ink::Dim);
        at += 72 + S4;
    }
    kit.shutter(at, y);
    y += 72 + S4 + S3;
    let mut at = x;
    for (item, press) in (0..).zip([Press::Main, Press::Banked, Press::Quiet, Press::Off]) {
        let name = format!("{press:?}");
        let w = kit.button_width(&name);
        kit.button(&name, Rect::new(at, y, w, BUTTON), press, (NONE, item));
        at += w + S2;
    }
    for lit in [true, false] {
        let r = Rect::new(at + S3, y, 110, TAB);
        kit.tag(r, lit);
        let top = kit.middle(Face::Action, r) - 1;
        kit.text_center(Face::Action, Ink::Tag.name(), r, top, Ink::Parchment);
        at += r.w + S2;
    }
    kit.scroller(Rect::new(at + S4, y - S2, 16, 48), S2, S3);
}

/// The vellum, the drawer, the scene, the lamp and the rail, over `r`.
fn sheets(kit: &mut Kit<'_>, r: Rect) {
    let (x, y) = (r.x, r.y);
    let paper = Rect::new(x, y, 290, r.h);
    kit.vellum(paper, true);
    kit.item(
        ICON,
        false,
        Rect::new(x + 87, y + 44, 116, 116),
        Rim::Common,
    );
    let name = Ink::Vellum.name();
    kit.text_center(Face::Head, name, paper, y + 166, Ink::Script);
    let mut line = y + 214;
    for ink in [Ink::ScriptDim, Ink::ScriptCoin, Ink::ScriptDanger] {
        kit.fact(
            ink.name(),
            ink.name(),
            Rect::new(x + S4, line, 242, 24),
            ink,
        );
        line += 24;
    }
    let drawer = Rect::new(x + 290 + S3, y, 380, 180);
    kit.drawer(drawer);
    for n in 0..4 {
        kit.tray(
            Rect::new(drawer.x + S3 + n * 80, y + S3, 72, 72),
            Rim::Empty,
        );
    }
    let place = Rect::new(drawer.x, y + 200, 500, 128);
    kit.scene(Ink::Moss.name(), place);
    kit.window(place);
    kit.lamp(place.x + S3, place.y + S3, true, place);
    kit.lamp(drawer.x + 400, y, false, drawer);
    kit.rail(drawer.x, y + 340, 500);
}
