---
id: "0535"
title: What stands still is painted once
type: bug
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0535 — What stands still is painted once

## Context

On a laptop's integrated graphics chip the game took 36 to 59% of the chip at
60 frames a second and 2560 × 1600. It drew every small sprite of a page again
in each frame.

## Nick input

None.

## Scope

**In:** what a frame asks of the graphics chip, counted by a test with a budget;
the still part of a page painted once (ADR-0016).

**Out:** the engine's part (`engine-notes.md`): two samples a pixel, the flat
rectangle under every frame, equal frames, part of a picture uploaded, a frame
rate to see, the choice of chip.

## Acceptance criteria

- [x] A test counts draw calls, blended pixels and uploaded bytes a frame, and fails over a budget.
- [x] Every picture of `scripts/gallery.sh` is the same to the pixel, at scale 1 and 2.
- [x] At least 8 frames of 10 upload nothing while a bar moves.
- [x] The frame limit of 60 was checked against a 240 Hz display.
- [x] The GDD part this changes is updated, or the ticket changes no game system.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `tests/it/gpu.rs`. All of the gallery:
  `TARROWBY_GALLERY=all cargo test -p tarrowby-idle --test it gallery_is_the_same`.

## Completion notes

A frame before and after, by the test:

| Page | Draw calls | Times a pixel is blended | Quads |
|---|---|---|---|
| Woodcutting | 235 → 98 | 4.62 → 2.46 | 10,400 → 710 |
| Bank, full | 417 → 174 | 6.28 → 2.35 | 11,070 → 660 |
| Combat | 250 → 94 | 4.88 → 2.30 | 10,490 → 465 |
| Farming | 209 → 79 | 4.76 → 2.21 | 9,970 → 390 |
| Collection | 194 → 72 | 4.55 → 2.15 | 9,880 → 280 |

- Uploaded: nothing in most frames, 3 to 26 KB a frame on average. Opening a
  page uploads up to 3.7 MB twice, half a second apart.
- Timed on the chip itself, in a target never shown: 2.0 to 3.0 times less a
  frame. With the engine's two samples a pixel gone too, 3.3 to 5.3 times.
- The limit of 60 holds: the engine's pacer on a model of the clock gives 60.0
  frames a second at 60, 165 and 240 Hz, and 30 without the focus.
- The aim was 4 times less. The game's part alone doesn't reach it in blended
  pixels: the flat rectangle and the ground are two of what is left.

GDD: no system change.

### For the next playtest

The game looks as it did. In Task Manager its share of the graphics chip is
about half of what it was.
