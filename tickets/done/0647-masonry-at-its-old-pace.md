---
id: "0647"
title: Masonry is learned about as fast as before what is outgrown taught less
type: tuning
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0647 — Masonry is learned about as fast as before what is outgrown taught less

## Context

Since what is far below a skill teaches little (0620), Masonry took nine hours longer to 50:
its later recipes taught less than the first ones, and nobody had to make them.

## Nick input

None: a defect of what was decided before.

## Scope

**In:** `base_gain` of what Masonry makes from difficulty 22: 0.115 (was 0.104) up to 39, and 0.145 (was 0.13) from 52.

**Out (do not do):** the taper, the stations, Stone cutting.

## Acceptance criteria

- [x] The masonry bot reaches 50 and 60 about when it did before 0620.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/game/tests/lessons.rs` holds as it is.

## Completion notes

The pacing bot (median of 10), Masonry 50, 60 and 70:

| | 50 | 60 | 70 |
|---|---|---|---|
| Before 0620 | 1d16h | 3d01h | 5d08h |
| After 0620 | 2d02h | 3d03h | later than seven days in most |
| Now | 1d18h | 3d01h | 5d12h |
