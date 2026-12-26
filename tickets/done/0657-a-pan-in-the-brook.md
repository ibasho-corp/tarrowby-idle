---
id: "0657"
title: "A pan in the brook"
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0516"]
nick_input: resolved
completed: 2026-12-25
---

# 0657 — A pan in the brook

## Context

"Pan the brook" showed an arm that plucked a nugget out of a pan as wide as the
card, lying in the grass.

## Nick input

"panning the brook animation looks ridiculous" (2026-12-25, after playing).

## Scope

**In:** the panning and the sifting scene, their two cards, the time they keep.

**Out (do not do):** what panning brings.

## Acceptance criteria

- [x] Two hands hold a pan of a believable size in running water, swirl it, and
      the gravel in it thins till something glints.
- [x] The scene is one sweep in time with the job's bar, and the last picture
      of a job is the first of the next.
- [x] What is found goes to the middle of the card's tray.
- [x] At rest, the pan lies at the water's edge.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `skin/glyph/work/tests.rs`: `panning_goes_with_the_jobs_bar`.

## Completion notes

- A card may have a second picture, `<action>.work`, shown while its job runs:
  the pan is painted in the one at rest and drawn by the scene in the other.
- `Work::on_card` gives a scene its job's time and its tray; only a scene that
  `keeps_time` reads the time.
