//! The pet beside the work: it stands on the rail of a page's head, in the
//! page's painted place, and moves by the look's time alone
//! ([`Pose::at`](crate::skin::pets::Pose::at)).

use shuyi::prelude::Rect;
use shuyi::ui::frame::PxRect;

use crate::pages::collection::item;
use crate::skin::{Kit, motion, widget};
use crate::view::header::PetView;

/// How wide and tall it stands: twice its size.
pub const SIDE: i32 = 64;
/// How high it hops for a level gained, and for how long, in ticks.
const HOP: (i32, u32) = (6, 24);
/// The least room a head needs for it.
const LEAST: i32 = 760;

/// How high above its place it is, `age` ticks after a level was gained.
fn hop(age: u32) -> i32 {
    let (height, time) = HOP;
    if age >= time {
        return 0;
    }
    motion::pulse(u64::from(age), u64::from(time), height) / 2 * 2
}

/// Paints `view` at the foot of `place`, the painted place of page `page`:
/// a `PET` hit.
pub fn beside(kit: &mut Kit<'_>, view: &PetView, page: &str, place: PxRect, now: u64) {
    if place.w < LEAST || place.h < SIDE {
        return;
    }
    let x = place.x + kit.pet_spot(page).clamp(0, place.w - SIDE) / 2 * 2;
    let at = Rect::new(x, place.y + place.h - SIDE, SIDE, SIDE);
    kit.buf.hit(at, widget::PET, item::IN_HEAD);
    let pose = kit.pose_of(&view.id, now, view.awake);
    let up = view.cheer.map_or(0, hop);
    let top = (at.y - up).max(place.y);
    kit.pet(&view.id, pose, false, Rect::new(at.x, top, SIDE, SIDE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hops_once_and_lands() {
        let up: Vec<i32> = (0..40).map(hop).collect();
        assert_eq!((up[0], up[12], up[24], up[39]), (0, 6, 0, 0));
        assert!(up.iter().all(|h| h % 2 == 0 && (0..=6).contains(h)));
    }
}
