---
id: "0514"
title: The game is silent while its window isn't in front
type: feature
milestone: M1 Vertical slice
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0514 — The game is silent while its window isn't in front

## Context

Nick, playing: "mute game in bg by default".

## Nick input

None: decided above.

## Scope

**In:** the engine's policy for a game without focus: keep running, muted.

**Out (do not do):** a switch in the settings to keep the sound on. A game on
the engine's short path has no settings of its own yet (engine ticket 4162).

## Acceptance criteria

- [x] Without focus the work goes on and nothing sounds.
- [x] The GDD needs no change: no game system changes.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `the_game_goes_on_in_silence_behind_other_windows`.

## Completion notes

One line in `crates/game/src/lib.rs`.
