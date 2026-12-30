//! The painter of the guide's note ([`crate::shell::guide`]): a slip of
//! vellum pinned to the sidebar's strap, where it lies on no page, with its
//! goal's picture, name and how, and how much of it is done. A click on it
//! goes there; its close mark puts it away. It comes up as it changes, and
//! a goal just met glints.

use shuyi::prelude::{GlyphBuffer, Rect};
use shuyi::ui::frame::PxRect;

use crate::shell::guide::item;
use crate::skin::space::{GAP, S1, S2};
use crate::skin::{Face, Ink, Kit, Look, Press, Rim, Skin, Tone, motion, widget};
use crate::view::GuideView;

/// Its picture's tray.
const TRAY: i32 = 44;
/// How far it comes up from, and the ticks it takes.
const RISE: (i32, u32) = (8, 14);
/// The height of the bar of a goal that is counted.
const BAR_H: i32 = 10;
/// Its close mark's side.
const CLOSE: i32 = 28;

/// Paints `view` over `r`, its sidebar's room for it.
pub fn paint(skin: &dyn Skin, view: &GuideView, r: PxRect, look: &Look, buf: &mut GlyphBuffer) {
    if r.h < 2 * TRAY {
        return;
    }
    let up = RISE.0 - motion::ease_out(view.age, RISE.1, RISE.0);
    let low = if view.done { 0 } else { up / 2 * 2 };
    let r = Rect::new(r.x, r.y + low, r.w, r.h - RISE.0);
    let mut kit = Kit::new(skin, look, buf);
    kit.vellum(r, false);
    kit.buf.hit(r, widget::GUIDE, item::GO);
    let tray = Rect::new(r.x + GAP, r.y + GAP, TRAY, TRAY);
    kit.item(&view.icon.id, false, tray, Rim::Common);
    let close = Rect::new(r.x + r.w - CLOSE - S2, r.y + S2, CLOSE, CLOSE);
    let (left, right) = (r.x + GAP, r.x + r.w - GAP);
    // The note's largest letters its name fits in.
    let room = right - left;
    let faces = [Face::Name, Face::Action];
    let fits = |face: &Face| kit.width(*face, &view.title) <= room;
    let face = faces.into_iter().find(fits).unwrap_or(Face::Action);
    let line = Rect::new(left, tray.y + TRAY + S1, room, kit.line_height(Face::Name));
    let title = kit.fitted(face, &view.title, room);
    kit.text(face, &title, left, kit.middle(face, line), Ink::Script);
    let beside = tray.x + TRAY + S2;
    let count = Rect::new(beside, tray.y, close.x - beside, TRAY);
    if view.done {
        kit.spark(tray.x + TRAY - S1, tray.y + S1);
        let y = kit.middle(Face::Action, count);
        kit.text(Face::Action, &view.how, beside, y, Ink::ScriptCoin);
    } else {
        let y = line.y + line.h;
        let how = Rect::new(left, y, room, r.y + r.h - y);
        let said = y + kit.measure().tall(Face::Note, &view.how, room);
        kit.text_wrapped(Face::Note, &view.how, how, Ink::ScriptDim);
        if view.progress.1 > 1 {
            let y = kit.middle(Face::Action, count);
            kit.text(Face::Action, &view.count, beside, y, Ink::ScriptCoin);
            let bar = Rect::new(left, r.y + r.h - S2 - BAR_H, room / 2 * 2, BAR_H);
            // The count says it too, where the words need its room.
            if said <= bar.y {
                kit.bar(bar, view.progress.0, view.progress.1, Tone::Kept);
            }
        }
    }
    kit.button(
        &view.close,
        close,
        Press::Quiet,
        (widget::GUIDE, item::CLOSE),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::guide::{Mark, goals};
    use crate::skin::glyph::GlyphSkin;
    use shuyi::prelude::{Cell, Rgb};

    /// Its room in the sidebar.
    const ROOM: PxRect = Rect::new(8, 100, 196, 158);

    #[test]
    fn every_goal_is_said_whole() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let look = Look::of(&ctx);
        let text = |key: &str| crate::text::Text::of(&ctx).get(key);
        let black = Rgb::new(0, 0, 0);
        for goal in goals() {
            let counted = matches!(
                goal.mark,
                Mark::Did(_, 2..) | Mark::Have(_, 2.., _) | Mark::Tool(_)
            );
            let title = text(&format!("guide.{}", goal.id));
            let mut said = vec![text(&format!("guide.{}.how", goal.id))];
            if matches!(goal.mark, Mark::Did(..) | Mark::Tool(_)) {
                said.push(text(&format!("guide.{}.again", goal.id)));
            }
            if goal.recipe == Some("improve_metal") {
                said.push(text("guide.lacks"));
            }
            if goal.recipe.is_some() {
                said.push(text("guide.sold"));
            }
            for how in said {
                let spec = crate::CONSOLE.sized(130, 29);
                let mut buf = GlyphBuffer::with_spec(spec, Cell::new(' ', black, black));
                let view = GuideView {
                    title: title.clone(),
                    how,
                    progress: (1, if counted { 9 } else { 1 }),
                    age: 1_000,
                    ..GuideView::default()
                };
                paint(GlyphSkin::game(), &view, ROOM, &look, &mut buf);
                buf.seal();
                let texts: Vec<&str> = buf.texts().iter().map(|run| run.text.trim()).collect();
                let shown = texts.join(" ");
                assert!(shown.contains(view.title.as_str()), "{title}: {texts:?}");
                assert!(shown.contains(view.how.as_str()), "{}: {texts:?}", view.how);
            }
        }
    }
}
