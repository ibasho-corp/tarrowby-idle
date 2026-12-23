---
id: "0382"
title: Place names, the basket and the carving knife
type: feature
milestone: M1 Vertical slice
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0380"]
nick_input: none
completed: 2026-12-23
---

# 0382 — Place names, the basket and the carving knife

## Context

Nick, after demo 14: too many foraging places are called "old", the hand puts
what it picks at the right of the basket, and "a carving knife should not be
considered Arms it is butchering effectively".

## Nick input

None. Defaults he may change: Cottage garden, Hillside orchard, Country lane
and Hop yard; a carving knife is no weapon at all any more.

## Scope

**In:** the four names, in the text only; what is picked, dug or cut drops
into the middle of the basket; Carving knife and Skinning knife on the Tools
page, under Butchering; a save with a carving knife in hand puts it away.

**Out (do not do):** knives made to fight with, which stay under Knives in
Arms.

## Acceptance criteria

- [x] No two places of a page start with the same word (`it/names.rs`).
- [x] What the hand holds falls down the middle of the basket
  (`glyph/work.rs`).
- [x] Arms lists no tool, and an old save with the knife in hand loads
  (`tests/saves`).
- [x] All gates in the `run-gates` skill pass.
