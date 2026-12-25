---
id: "0410"
title: "Bug: fullscreen shrinks the picture on a scaled display"
type: bug
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: ["engine#3240"]
nick_input: none
completed: 2026-12-24
---

# 0410 — Bug: fullscreen shrinks the picture on a scaled display

## Context

Nick, playing the first build at 2560 × 1600 with Windows at 175 %: in a
window the picture nearly fills the screen, in fullscreen it is 1280 × 720
with black all round. The window's size is rounded down by a pixel or two on
a scaled display, so 2× no longer fits and whole scales fall to 1×. A 1080p
screen gets 1× too. `docs/architecture.md` planned `scale: fit` for this
console size.

A game on the short path can't ask for it: `BasicGame::scale` is in engine
ticket 3240.

## Nick input

None.

## Scope

**In:**
- Move the pin past 3240; `.scale(ScaleMode::Fit)` on the game
  (`crates/game/src/lib.rs`); both targets' `scale: fit` in `shuyi.ron`.
- A Harness test that the game's frame asks for `Fit`.

**Out (do not do):**
- Filling a screen of another shape (0411).

Estimated size: about 30 changed lines, and what the pin's move asks.

## Acceptance criteria

- [x] At 2560 × 1600 and 175 %, fullscreen fills the screen's width.
- [x] At 1920 × 1080 the picture fills the screen.
- [x] The GDD needs no change: no game system changes.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- The Harness test above.

## Completion notes

Done by ticket 0640, whose test looks at both sizes and at a window a pixel or two too small.
