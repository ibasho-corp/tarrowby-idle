//! The glyph skin's toasts, floaters and log page: the toasts stacked up
//! from the bottom of their corner in a quiet frame, each its own
//! `TOAST` hit, their ink by kind and dim as they end; the floaters rising
//! above them; and the log's lines down the log page.

use shuyi::prelude::{GlyphBuffer, Rect};

use super::shell::print_to;
use crate::shell::layout::Region;
use crate::skin::{FrameKind, Ink, Look, Skin, target, widget};
use crate::view::overlay::{FloaterView, LogView, ToastKind, ToastView};

/// The ticks before its end that a toast dims.
const FADE_TICKS: u32 = 30;
/// The rows a floater rises over its life.
const RISE_ROWS: u32 = 4;

/// The ink of a toast of `kind`.
fn ink(kind: ToastKind) -> Ink {
    match kind {
        ToastKind::Got => Ink::Parchment,
        ToastKind::Level | ToastKind::Coins => Ink::Ochre,
        ToastKind::Rare => Ink::QlGold,
        ToastKind::Broke | ToastKind::Stopped | ToastKind::Refused => Ink::Danger,
        ToastKind::Away => Ink::Moss,
    }
}

/// Paints `toasts` at the foot of `region`, the newest lowest.
pub fn paint(
    skin: &dyn Skin,
    toasts: &[ToastView],
    region: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let r = region.cells;
    let shown = usize::try_from((r.h - 2).max(0))
        .unwrap_or(0)
        .min(toasts.len());
    if shown == 0 || r.w < 4 {
        return;
    }
    let rows = i32::try_from(shown).unwrap_or(0);
    let frame = Region::new(
        Rect::new(r.x, r.y + r.h - rows - 2, r.w, rows + 2),
        region.cell,
    );
    skin.frame(FrameKind::Card, &frame, look, buf);
    let first = toasts.len() - shown;
    for (row, (i, toast)) in toasts.iter().enumerate().skip(first).enumerate() {
        let y = frame.cells.y + 1 + i32::try_from(row).unwrap_or(0);
        let ending = toast.age.saturating_add(FADE_TICKS) >= toast.life;
        let color = look.ink(if ending { Ink::Dim } else { ink(toast.kind) });
        print_to(buf, r.x + 1, y, r.x + r.w - 1, &toast.text, color);
        let line = Region::new(Rect::new(r.x, y, r.w, 1), region.cell);
        target(
            buf,
            &line,
            widget::TOAST,
            u32::try_from(i).unwrap_or(u32::MAX),
        );
    }
}

/// Paints `floaters` rising from the row above `below`, inside `page`.
pub fn floaters(
    floaters: &[FloaterView],
    page: &Region,
    below: &Region,
    look: &Look,
    buf: &mut GlyphBuffer,
) {
    let p = page.cells;
    let x = below.cells.x + 1;
    for floater in floaters {
        let risen = floater.age.saturating_mul(RISE_ROWS) / floater.life.max(1);
        let y = below.cells.y - 1 - i32::try_from(risen).unwrap_or(0);
        if y <= p.y || y >= p.y + p.h {
            continue;
        }
        print_to(buf, x, y, p.x + p.w - 1, &floater.text, look.ink(Ink::Moss));
    }
}

/// Paints the log page's `view` inside `region` (the page's frame).
pub fn log(view: &LogView, region: &Region, look: &Look, buf: &mut GlyphBuffer) {
    let inner = region.inset(1);
    let r = inner.cells;
    if r.h < 1 {
        return;
    }
    let right = r.x + r.w;
    print_to(
        buf,
        r.x + 1,
        r.y,
        right,
        &view.title,
        look.ink(Ink::Parchment),
    );
    if view.lines.is_empty() {
        print_to(
            buf,
            r.x + 1,
            r.y + 2,
            right,
            &view.empty,
            look.ink(Ink::Dim),
        );
        return;
    }
    for (line, y) in view.lines.iter().zip(r.y + 2..r.y + r.h) {
        print_to(buf, r.x + 1, y, right, line, look.ink(Ink::Text));
    }
}
