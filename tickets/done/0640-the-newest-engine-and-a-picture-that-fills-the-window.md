---
id: "0640"
title: The newest engine, and a picture that fills the window
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["engine#3240"]
nick_input: none
completed: 2026-12-24
---

# 0640 — The newest engine, and a picture that fills the window

## Context

At a browser's zoom of 175% the game filled 57% of the page's frame: the picture was
only ever a whole number of times its 1280 by 720 pixels, and a frame a hair too small for
two times showed it once. Ticket 0410 is the same on a scaled desktop. The engine has the
choice now (engine#3240), 117 commits past the game's pin.

## Nick input

None.

## Scope

**In:**
- The pin from `aec2415` to `8518315`, with what the engine's change feed says of it.
- The picture fills the window by default, on the desktop and the web; "Fill the window" in
  Settings turns to whole pixels.
- What the pin makes needless goes: the `quad-alsa-sys` patch, the game's own list of
  actions, the controller's buttons, four engine notes.

**Out (do not do):**
- A layout for another shape of window (0411).

## Acceptance criteria

- [x] No window from 1280 by 720 to 3840 by 2160, at pixel ratios of 1, 1.25, 1.5, 1.75, 2
  and 3, leaves more than a tenth of its room empty in the direction the picture fits.
- [x] Settings and saves from before load; the picture fills the window for them too.
- [x] The engine's skills, and every link that names the pin, are at the new one.
- [x] The GDD part this changes is updated (05).
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/scale.rs`: `the_picture_fills_every_window` (fails with whole scales only),
  `every_target_has_the_games_scale`, `the_settings_choose_whole_pixels_and_keep_it`,
  `settings_from_before_still_load`.

## Completion notes

- The engine now refuses a map with a key written twice (SH2009). `skin/glyphs.ron` had
  eight; the later of each was the one read, and it stays. Until they were gone the game ran
  without its pictures while `check` and `verify` passed: only the game's own tests said so.
- The game says it takes no controller (ADR-0011, point 7). Its title answered one before;
  the world never did.
- The cursor is a hand over what a click does something on, new with this engine.
- Where the window isn't a whole number of times the console, the engine draws the picture at
  the next whole scale and shrinks it: at 1920 by 1080 that is 2560 by 1440, four times
  the pixels of before.
- One more row made the settings page run over the seam at its foot. It is closer now, and
  `tests/it/fits.rs` fails when anything on any page lies across the seam at the page's
  sides or foot, as it did here.
- Done by this ticket: 0410.
