---
id: "0335"
title: Stations of several grades, and the Homestead page
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0309"]
nick_input: none
completed: 2026-12-22
---

# 0335 — Stations of several grades, and the Homestead page

## Context

Stations were given and never got better, and the page to see them on was
empty.

## Nick input

Defaults built as said in `docs/design/open-questions.md`, Q25 and Q26.

## Scope

**In:** which station serves a piece of work, and what its grade gives it
(`crates/rules/src/fires.rs`); the grades of the hearth, forge, oven, smelter,
kiln, charcoal yard and storehouse; Masonry's Stations tab; the Homestead page
with trays, fire, loads and the next grade; notices, their switch and the away
report's rows; `docs/design/stations.md`.

**Out (do not do):** pictures of a station going up course by course; storage
and the notice board on the page.

## Acceptance criteria

- [x] With nothing built and no fire lit, work takes the time it did.
- [x] A grade under the one that stands is not offered, and building again
  never lowers the quality.
- [x] Building goes back to the work before (`tests/it/homestead.rs`).
- [x] What is short leads to where it is had, by the mouse.
- [x] All gates in the `run-gates` skill pass.
