---
id: "0738"
title: "The bank shows the names of what is in it"
type: feature
milestone: M2 All skills
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: done
completed: 2026-12-27
---

# 0738 — The bank shows the names of what is in it

## Context

A tray showed a picture, a count and a quality, so a thing was hard to find by its name, even with the bank sorted from
A to Z. Design: `docs/design/ui.md`, *Show*.

## Nick input

`None.` Asked for on 2026-12-27.

## Scope

- Each tray of the bank and of the pantry says the name of what is in it, or its quality as before.
- A button beside Select turns one into the other. The choice is kept with the player's other settings of the screens;
  the name is the default, also for settings kept before.
- A smaller size of the game's letters, two lines to a tray, a second line that slides if it is too long
  by more than three pixels.
- The hint row says the name and the quality of the tray under the pointer.

## Out of scope

Names in other grids, and tabs of the player's own.

## Acceptance criteria

- [x] The default, a click on the button, both pages, Select and the hint (`crates/game/tests/it/bank.rs`), what is
      kept and settings of an older build (`shell/prefs.rs`), the slide (`skin/motion.rs`), scenarios in `play.ron`.
- [x] Names and buttons stay in their boxes (`crates/game/tests/it/fits.rs`, with gallery states for each).
