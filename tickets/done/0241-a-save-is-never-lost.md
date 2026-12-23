---
id: "0241"
title: "A save is never lost"
type: bug
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0241 — A save is never lost

## Context

An audit of the saves on 2026-12-22 found ways to lose a game: a browser tab
closed just after work was started, two windows open on one save, New game over
a save this version cannot read, and a save file dropped on the window.

## Nick input

None.

## Scope

**In:** `session`, `session::saves`, `session::system`, the title, and the
shell's notices.

**Out (do not do):** the shape of the saved world.

## Acceptance criteria

- [x] Every command of the player's saves.
- [x] The newest window has the save; another stops and says so.
- [x] New game and an import ask before they replace a save, whatever its head file says.
- [x] A save that this version cannot read is kept as it was in `save_kept`.
- [x] A save that fails is said on screen until one works, and leaving then asks.
- [x] All gates in the `run-gates` skill pass.

## Completion notes

- `crates/game/tests/it/saving.rs` plays each case through the screens.
- A first save that fails (a full disk) is asked for again whole: it never reads as
  another window's game, and the game it replaces still becomes the previous save.
