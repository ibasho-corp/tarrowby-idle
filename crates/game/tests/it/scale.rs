//! The picture fills the window or the page's frame (ticket 0640): at every size
//! from 1280 by 720 to 3840 by 2160 and every pixel ratio a screen or a browser's
//! zoom has, no more than a tenth of the room is left empty in the direction the
//! picture fits. A frame of a browser at 175% used to show the game at 57%.

use game::pages::settings::FILL;
use game::shell::pause::PauseChoice;
use game::skin::widget;
use shuyi::prelude::Ctx;
use shuyi::ui::frame::console::{ScaleMode, frame_of, place};
use shuyi::ui::settings::SETTINGS_KEY;
use shuyi::ui::storage::{MemoryStorage, Storage};

use crate::{H, choose_in_menu, click_hit, in_the_world};

/// The pixel ratios looked at, in hundredths.
const RATIOS: [u32; 6] = [100, 125, 150, 175, 200, 300];

/// Every size of the window looked at, in its own pixels: 16:9, 16:10, 4:3 and
/// wider, a pixel less than whole too, as a scaled display rounds it.
fn windows() -> Vec<(u32, u32)> {
    let mut all = Vec::new();
    for w in (1280..=3840).step_by(40).chain([1366, 1536, 1707, 3839]) {
        for (across, down) in [(16, 9), (16, 10), (4, 3), (21, 9)] {
            let h = (w * down / across).clamp(720, 2160);
            all.extend([(w, h), (w, h - 1), (w - 1, h)]);
        }
    }
    all
}

/// The room `h`'s frame leaves empty, in the direction it fits, in thousandths, at
/// its worst, and where that is.
fn empty(h: &H) -> (u32, String) {
    let mode = h.scale().unwrap_or_else(|| panic!("no frame"));
    let frame = frame_of(h.ctx().console);
    let mut worst = (0, String::new());
    for (w, tall) in windows() {
        for ratio in RATIOS {
            let window = (w * ratio / 100, tall * ratio / 100);
            let at = place(mode, frame, window);
            let share = |side: u32, room: u32| side * 1000 / room;
            let used = share(at.w, window.0).max(share(at.h, window.1));
            let left = 1000_u32.saturating_sub(used);
            if left > worst.0 {
                worst = (left, format!("{w} by {tall} at {ratio}%: {at:?}"));
            }
            // Nothing is cut off, and the pointer finds each corner's pixel.
            assert!(at.w <= window.0 && at.h <= window.1, "{window:?} {at:?}");
            #[expect(clippy::cast_precision_loss, reason = "a window's pixels")]
            let find = |x: i32, y: i32| at.frame_px(frame, (x as f32 + 0.5, y as f32 + 0.5));
            let (right, foot) = (at.x + at.w.cast_signed(), at.y + at.h.cast_signed());
            assert_eq!(find(at.x, at.y), Some((0, 0)), "{window:?}");
            let last = find(right - 1, foot - 1);
            let corner = (frame.0.cast_signed() - 2, frame.1.cast_signed() - 2);
            assert!(
                last.is_some_and(|(x, y)| x >= corner.0 && y >= corner.1),
                "{last:?}"
            );
        }
    }
    worst
}

#[test]
fn the_picture_fills_every_window() {
    let mut h = game::game().harness();
    h.steps(1);
    let (left, place) = empty(&h);
    assert!(
        left <= 100,
        "the title leaves {left} of 1000 empty at {place}"
    );
    crate::click_key(&mut h, "title.new_game");
    let (left, place) = empty(&h);
    assert!(
        left <= 100,
        "the world leaves {left} of 1000 empty at {place}"
    );
}

/// What the tools check (`shuyi.ron`) is what the game asks for.
#[test]
fn every_target_has_the_games_scale() {
    let project = include_str!("../../../../shuyi.ron");
    assert_eq!(game::game().scale_mode(), ScaleMode::Fit);
    assert_eq!(project.matches("scale: fit").count(), 2);
    assert_eq!(project.matches("scale: integer").count(), 0);
}

#[test]
fn the_settings_choose_whole_pixels_and_keep_it() {
    let mut h = in_the_world();
    choose_in_menu(&mut h, PauseChoice::Settings);
    assert_eq!(h.scale(), Some(ScaleMode::Fit));
    click_hit(&mut h, widget::BUTTON, FILL);
    h.steps(1);
    assert_eq!(h.scale(), Some(ScaleMode::Integer));
    // It is in the storage: a start from it has it.
    let kept = h.ctx().storage.read(SETTINGS_KEY).unwrap().unwrap();
    assert_eq!(started_with(&kept).scale_mode(), ScaleMode::Integer);
    click_hit(&mut h, widget::BUTTON, FILL);
    h.steps(1);
    assert_eq!(h.scale(), Some(ScaleMode::Fit));
}

/// The game started from the player's settings `kept`.
fn started_with(kept: &str) -> Ctx<game::Data> {
    let mut storage = MemoryStorage::new();
    let key = format!("p1-{SETTINGS_KEY}");
    let kept = storage.write(&key, kept);
    assert!(kept.is_ok(), "{kept:?}");
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    ctx.with_storage(Box::new(storage))
}

/// Settings written before there was a pick: they hold, and the picture fills the
/// window.
#[test]
fn settings_from_before_still_load() {
    let old = "(text_speed:Normal,fullscreen:true,volumes:{\"music\":40},voices:true,\
               frame_cap:Fps(60),layout:None,language:None)";
    let ctx = started_with(old);
    assert!(ctx.settings().fullscreen);
    assert_eq!(ctx.volume("music"), 40);
    assert_eq!(ctx.settings().scale, None);
    assert_eq!(ctx.scale_mode(), ScaleMode::Fit);
}
