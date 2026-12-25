---
id: "0352"
title: "Seasons and crop rotation"
type: feature
milestone: M2 Systems
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0351"]
nick_input: asked for 2026-12-24; defaults in docs/design/farming.md §10
completed: 2026-12-24
---

# 0352 — Seasons and crop rotation

## Context

Nick, 2026-12-24: "add logical crop rotation for soil quality, seasons for in
season crops (not based on real life seasons, probably 1 real month = 1 in game
year)".

## Scope

**In:** a year of four weeks by the game's own date; each crop's seasons; the
wheel of four families and what each harvest does to the soil; a rotation for
each field, *Plan it for me* and seed for all of it; six more crops, so that each
family has one in every season; the farm page, its picture and the plots by
season; the notice and the away report's line; a year on the farm played by bots
(`--example farm_year`).

**Out (do not do):** seasons for foraging, wild trees, the grove or the ranch.

## Acceptance criteria

- [x] A new game and an old save start on the first day of spring; an old save
  keeps its soil and its plans.
- [x] The date moves with time away past the cap, and nothing else does.
- [x] What grows when a season turns keeps its pace and its harvest.
- [x] No field gets worse than new, and none stands empty while there is seed for
  something in its rotation; a planned one, for anything.
- [x] The page says what good order gives, and digging up keeps the rotation.
- [x] No old crop teaches more than a new one, however often one looks in.
- [x] The page says before a crop is sown whether it is in season and what it
  does to the soil.
- [x] All gates in the `run-gates` skill pass.

## Tests required

- `crates/rules/tests/seasons.rs`: a whole year live, away and cut anywhere; a
  clock set forward; a season that turns while something grows; an old save; the
  soil's bounds; sowing and digging up again.
- `crates/game/tests/it/plots.rs`: every season has crops for every farmer and
  whatever a cook knows; one kind of seed at Farming 1 in each season; the skill of
  a week of eight looks a day; the page by clicks.
- `play.ron`: a field planned for the season.
