---
name: shuyi-animate
description: Use when something on screen should move, blink, walk or type out, or a test needs any moment of a motion. Covers motion the skin draws from the time alone (sprites from a sheet, a grid walk, typing text, idle motion, tweens, clips as data). Not for a stage moving in real time (shuyi-stage-field) or timed shots set to music (shuyi-cinematic).
license: MIT OR Apache-2.0
metadata:
  version: "1.0"
  waits_for: "2103"
---

# Animate

Motion is a skin's: how long the player watches a move, never what the
move does. The rules change only through their commands or steps, and a
skin shows the change over time. Every frame of a motion is worked out
from the time it has run, never stepped along from the frame before,
so a test can draw any moment and a faster or slower machine shows the
same thing.

**Not built yet:** particles (emitters as data, each particle worked out
from a seed and the time). When the engine has them, this skill gets
their steps. Until then, use what is below.

## When to use it

- Something on screen should move: a unit walking, a cursor blinking,
  a sprite's frames, text typing out, a picture panning.
- A test needs a motion at a given moment.

## When not to

- A world that moves in real time, with collisions: `shuyi-stage-field`.
- Timed shots over a length or a track of music: `shuyi-cinematic`.
- Pictures and sheets coming in from other tools: `shuyi-import-art`.

## What exists today

- **Sprites from a sheet.** A screen draws a picture as a `Sprite` on
  its `GlyphBuffer` (`add_sprite`): an image of the game's image table,
  the part of it shown (`src`, in the image's pixels) and where
  (`dest`). A sheet's frames are rectangles of one image, so a frame of
  a motion is a choice of `src`.
- **A walk on a grid map.** The grid kit's skins show a unit's step
  over time at `WalkSpeeds` (tiles a second: `normal`, with the
  player's fast animations, and while a key hurries another side's
  turn; in a `const`, `WalkSpeeds::of(6.0).with_fast(8.0).with_held(12.0)`).
  The move itself happened at once, in the rules.
- **Moving tiles and unit frames on a grid map.** A sprite skin's
  ground plays clips on the scene's clock (`MapScene::clock_ms`):
  `TileMotion::from_set(&set, "anim", tiles_image, TilePhase::Together)`
  moves each still picture that is a clip's first frame, and
  `SpriteSkin::new(..).with_motion(motion)` paints it (`TilePhase::ByTile`
  starts each tile at an offset of its own). A unit painter picks its
  frames from `UnitClips` (an idle clip and a walk clip of frame
  numbers, from a RON file of the game's): `clips.idle_frame(clock_ms)`
  and `clips.gait(path, tiles, pace)`. A screen leaves its scene's
  clock where it is while idle motion doesn't show, so a test sees the same
  tiles a moment later.
- **Text typing out.** The dialogue text box types a page at the
  player's text speed and shows it whole on a press (`shuyi-dialogue`).
- **The hurry clock.** `HurryClock`: the time of something the player
  can hurry by holding a key and finish with a press (a tally counting
  up, a fight played back). `tick(dt, held)` gives the time passing
  this frame.
- **Idle motion.** `ctx.shows_idle_motion()` says whether a screen left
  alone may move its decoration: the platform's switch
  (`ctx.idle_motion`, `IdleMotion::On` or `Off`, off in every test) is
  on and the player's `settings.motion` is `Motion::Full`, not
  `Reduced`. A screen that sways or twinkles on its own checks it first.
- **Shake and flash.** `ctx.shake(Shake::new(trauma))` and
  `ctx.flash(Flash::new(color, ms))` (both in the prelude), asked in
  `update` like a sound, move and veil the whole
  frame. The engine applies the player's shake strength, `Reduced`
  motion and flashing settings and at most three flashes a second; with
  idle motion off (every test) both are dropped, so read them with
  `frame-png`, or in a test with idle motion on from the snapshot's
  `--- shake: dx,dy ---` and `--- veil: … ---` lines.
- **The graphics tier.** `ctx.platform.graphics` (`GraphicsTier`:
  `Minimal`, `Reduced` or `Full`, from the target's profile) says how
  much a game moves there. A moving look (a tile that loops, particles,
  an effect over the screen) says the lowest tier it plays at, and a
  skin draws its still below that: `tier.plays(lowest)`. The Playdate is
  `Reduced`. A debug build shows another tier with
  `SHUYI_GRAPHICS=reduced`. Write the look's tier and stills as a
  `Motion` in its data file (`motion: (lowest: Reduced, stills: {
  Minimal: (show: FirstFrame) })`, `shuyi::assets::target`), draw what
  `motion.drawn(tier)` says, and hand every moving look to
  `target::check` in a content test: a tier with no still fails it.
- **Animation clips.** `AnimationClip`, `AnimationSet` and
  `frame_at`, in `shuyi::prelude`: a sheet's frames, each
  with its time, played forward, backward or back and forth, looped,
  once or a number of times, read from a set file beside the picture
  (below).
- **Ease curves and tweens.** `shuyi::core::ease`: a value from one
  end to another over a time, along a named curve (below).
- **Pans.** The cinematic player's `Pan` (a picture moved across the
  frame's backdrop) works outside a cinematic too (`shuyi-cinematic`).

## Animation clips

A clip is frames (a rectangle of a picture and how many milliseconds it
shows), a `Direction` (`Forward`, `Reverse`, `PingPong`) and a `Repeat`
(`Loop`, `Once`, `Times(n)`). The frame shown is worked out from the
time since the clip started alone: `frame_at(&clip, elapsed_ms)`.

A set of clips is a RON file beside its picture, `files/anim/water.ron`
beside `files/anim/water.png`:

```ron
(
    image: "water.png",
    clips: {
        "waves": (frames: [
            (show: (x: 0, y: 0, w: 16, h: 16), ms: 250),
            (show: (x: 16, y: 0, w: 16, h: 16), ms: 250),
        ]),
        "splash": (frames: [
            (show: (x: 0, y: 16, w: 16, h: 16), ms: 100),
        ], repeat: Once),
    },
)
```

- **Read it** through the game's formats, as every file:
  `formats.load::<AnimationSet>(bundle, "anim/water")`. A set with no
  clip, a clip with no frame, a frame of 0 ms, `Times(0)`, a rectangle
  outside the picture, a missing picture or a misspelt field is an
  error naming the file (and the clip, or the line).
- **`image`** is the picture's path from the set's folder, as written.
  `set.image_path("anim")` is its path in the files,
  `anim/water.png`: what the image table's `id` takes for a `Sprite`.
- **Draw it:** keep `ctx.clock_ms()` when the clip started (in the
  screen, as step 1 below says), pass the milliseconds since to
  `frame_at`, and draw the rectangle it gives as a sprite's `src`,
  `Rect::from(*shown)` (`None` only for a missing clip or one with no
  frame):

  ```rust
  let elapsed = ctx.clock_ms() - self.waves_started_ms;
  if let Some(shown) = set.clip("waves").and_then(|c| frame_at(c, elapsed)) {
      let src = Rect::from(*shown);
      buf.add_sprite(Sprite::new(water, src, dest, Layer::Under));
  }
  ```

  A picture's rectangle is an `ImageRect` everywhere (a clip's frame, a
  tile, a nine-slice, a font's glyph), and `Rect::from` is the one way to
  a sprite's `src`.
- **When it ends:** `Once` and `Times(n)` hold an end frame from
  `clip.length_ms()` on (`Forward` its last frame, `Reverse` and
  `PingPong` the first), and `clip.ended(elapsed)` turns true there: stop
  drawing a burst then. A `Loop` never ends.
- **A tick game whose rules read a clip** (an attack that lasts its
  clip, a state that waits for `ended`, ADR-0004 §3) keeps each thing's
  clip name and the step it started on in the rules' own state, and
  passes `shuyi_core::timer::ms_from_steps(step - start_step)`: the
  engine's one rule from steps to milliseconds. Only those two are rules
  state; the frame shown is still the skin's. A clip the rules never read
  (a blink, a flag waving) keeps its start in the screen, as step 1 says.
- **A clip in code:** `AnimationClip::new(frames)`, then
  `with_direction` and `with_repeat`. What a frame shows is generic: a
  tile id or a frame number works too (`AnimationClip<u16>`).
- **Look at it:** `cargo shuyi import anim/water.ron` names its clips,
  and `--print` writes it back as RON.

## Ease curves and tweens

A `Tween` is a value going from `from` to `to` over `duration`, along
an `Ease`, drawn from the time since it started alone: it stores no
progress, so nothing updates it.

```rust
use shuyi_core::prelude::{Ease, Family, Tween};

// A score that pops: 6 pixels up in 300 ms, a little past, and back.
const POP: Tween<i32> = Tween::new(0, -6, 300).with_ease(Ease::Out(Family::Back));
let y = POP.value_at(ms_since_the_score_changed);
```

- **The curves** are easings.net's and Godot's names: `Linear`,
  `Smooth`, `Steps(n)`, and a `Family` (`Sine`, `Quad`, `Cubic`,
  `Quart`, `Quint`, `Expo`, `Circ`, `Back`, `Elastic`, `Bounce`) eased
  `In`, `Out`, `InOut` or `OutIn`. `easeInOutCubic` is
  `Ease::InOut(Family::Cubic)`, and in RON `InOut(Cubic)`. `Back` and
  `Elastic` overshoot. The module docs name each beside Godot's,
  Bevy's and Defold's.
- **The time is a `u32` in your unit:** whole milliseconds in a screen
  (keep the `ctx.clock_ms()` it started at), steps or turns in the
  rules. The clock is a `u64`, so a screen narrows the time since:
  `u32::try_from(ctx.clock_ms() - started_ms).unwrap_or(u32::MAX)`. Past
  `u32::MAX` (49 days) the tween holds its end, as it does from its
  `duration` on.
  The curves are integers, so the rules can tween too: store the tween
  and the step it started on.
- **More of it:** `with_delay`, `with_repeat(Repeat::Times(3))` or
  `Repeat::Loop` (`shuyi::core::ease::Repeat`), and `with_yoyo(true)` to
  come back each second play.
- **"It landed"**: `tween.finished_between(prev, now)`, given the last
  frame's time and this one's, is true once. Keep no flag.
- **What it can move** is any `Lerp` type: `i32`, `i64`, `u8`, `u16`,
  `u32`, `(i32, i32)` and a colour, `Rgb`. A type of your own
  implements `Lerp::mix`.
- **A skin in floats** eases a fraction through
  `shuyi::ui::ease::ease_f32(&Ease::Smooth, p)`, the same curve.
- **Tweens are data:** `(from: 0, to: 10, duration: 300, ease:
  Out(Back))` in a game's RON file reads into a `Tween<i32>`; left-out
  fields take their defaults.

## Steps

1. **Keep the time in the screen, not the rules.** A screen reads
   `ctx.clock_ms()`, the milliseconds the game has run (standing still
   while the debug pause holds), and keeps the value a motion started
   at; the time since is the difference, with no unit to convert. A
   grid screen puts it in its scene's `clock_ms`. `ctx.clock_s` is the
   same clock in seconds, for a tween in floats, and `input.dt()` a
   frame's step, for what moves by adding it up (a glide). That time is
   view state: never sent to the rules, never saved, never part of a
   state hash.
2. **Work the frame out from the time.** A sheet's frames are a clip:
   `frame_at(&clip, ctx.clock_ms() - started_ms)` gives the rectangle
   shown, `Some` for any clip with a frame, and `Rect::from` it is the
   sprite's `src` (above).
   Never add one frame per update: a frame rate that changes would
   change the motion.
3. **Respect the player.** Decoration moves only while
   `ctx.shows_idle_motion()`; a walk's speed is `WalkSpeeds`'; text
   types at the player's text speed. A setting that turns motion off
   leaves the screen readable, standing still. Below a look's lowest
   tier (`ctx.platform.graphics`) the skin draws the look's still.
4. **Test a moment, not a run.** Give the screen's draw a time and read
   what it built: the view, the cells, or the buffer's `sprites()` for
   a look. `cargo shuyi frame-png` draws a frame after a script with
   waits (`--wait 0.5`), to look at. To see the motion itself, draw a
   sheet of frames at known times: `--every 0.05 --count 8` (or the MCP
   `frame_png` with `every` and `count`), each frame under its time.

## Particles

Particles are to come: emitters as data, painted by the skin, each
particle worked out from the emitter's seed and the time so it never
depends on the frames drawn before. Until then a game draws a few
sparks itself, by the steps above, with their places worked out from a
seed and the time.

## When it fails

Branch on the answer's `code`, never its message, and read its page
with `cargo shuyi explain <code>`:

- `SH2103`: the rules read a float or a clock: a motion's time belongs
  to the screen, and the rules count turns or steps.
- `SH2003`: a picture the game names isn't in its files.
- A set file's errors name the file and the clip: `clip "waves": frame
  1 (16 × 16 pixels at 20, 0) lies outside the picture's 32 × 32`.

## Worked example

None yet: ticket 3759 writes it, a set file read and played by a stage.
